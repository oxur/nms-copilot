//! Read-only profile inventory and bounded per-request save reads.

use std::path::Path;
use std::sync::Arc;

use nms_graph::GalaxyModel;
use nms_save::profiles::{RegistryStore, SelectionRequest};
use serde_json::{Value, json};
use tokio::sync::{OwnedSemaphorePermit, RwLock, Semaphore};

const MAX_SCOPED_READS: usize = 2;

/// Shared read-only inventory and explicit-scope service for normal Copilot MCP.
#[derive(Clone)]
pub struct SaveScopeContext {
    store: Option<RegistryStore>,
    permits: Arc<Semaphore>,
}

/// A request-local checked graph and the permit that bounds its full lifetime.
pub struct ScopedModel {
    /// Model built from the exact registered physical save selected by request.
    pub model: Arc<RwLock<GalaxyModel>>,
    _permit: OwnedSemaphorePermit,
}

impl SaveScopeContext {
    /// Create a bounded read-only scope service over the shared profile store.
    pub fn new(store: RegistryStore) -> Self {
        Self {
            store: Some(store),
            permits: Arc::new(Semaphore::new(MAX_SCOPED_READS)),
        }
    }

    /// Create a context that reports scoping unavailable because no user
    /// application directory could be resolved.
    pub fn unavailable() -> Self {
        Self {
            store: None,
            permits: Arc::new(Semaphore::new(MAX_SCOPED_READS)),
        }
    }

    /// Resolve and build one explicit registered save on Tokio's blocking pool.
    ///
    /// The permit enters the blocking closure so cancellation cannot release
    /// capacity while filesystem reading or graph construction is still active.
    pub async fn load(&self, selector: String) -> Result<ScopedModel, &'static str> {
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| "save scope is unavailable")?;
        let Some(store) = self.store.clone() else {
            return Err("save scoping is unavailable in this server configuration");
        };
        let (model, permit) = tokio::task::spawn_blocking(move || {
            let selection = match store.resolve_selection(&SelectionRequest {
                    profile: Some(selector),
                    ..SelectionRequest::default()
                }) {
                Ok(selection) => selection,
                Err(nms_save::profiles::ProfileError::SelectionAmbiguous(_)) => {
                    return Err("save selector is ambiguous; use list_saves and choose a profile or replica ID");
                }
                Err(_) => return Err("save selector did not resolve to one available registered save"),
            };
            let checked = nms_save::parse_validated_save_file_bounded(
                &selection.path,
                nms_save::InventoryLimits::default(),
            )
            .map_err(|_| "selected save could not be read and checked")?;
            if let Some(identity) = selection.known_native_identity()
                && !identity.matches(checked.native_save_evidence())
            {
                return Err("selected save occupant changed; list saves and choose again");
            }
            let mut model = GalaxyModel::from_validated_save(&checked);
            let system_count = model.system_count();
            model.ensure_player_system();
            if model.system_count() != system_count {
                model.build_edges(nms_graph::EdgeStrategy::default());
            }
            let metadata = std::fs::metadata(&selection.path)
                .map_err(|_| "selected save became unavailable during the read")?;
            if !selection.matches_file_observation(&selection.path, &metadata) {
                return Err("selected save changed during the read; list saves and choose again");
            }
            Ok((Arc::new(RwLock::new(model)), permit))
        })
        .await
        .map_err(|_| "save read worker failed")??;
        Ok(ScopedModel {
            model,
            _permit: permit,
        })
    }

    /// Return a safe JSON projection of registered and conventional saves.
    pub async fn list_saves(
        &self,
        active_replica: Option<String>,
        active_path: Option<std::path::PathBuf>,
    ) -> Result<Value, &'static str> {
        let Some(store) = self.store.clone() else {
            return Err("save inventory is unavailable");
        };
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| "save inventory is unavailable")?;
        tokio::task::spawn_blocking(move || {
            let result =
                project_inventory(&store, active_replica.as_deref(), active_path.as_deref());
            drop(permit);
            result
        })
        .await
        .map_err(|_| "save inventory worker failed")?
    }
}

fn project_inventory(
    store: &RegistryStore,
    active_replica: Option<&str>,
    active_path: Option<&Path>,
) -> Result<Value, &'static str> {
    project_inventory_with_root(
        store,
        active_replica,
        active_path,
        nms_save::locate::nms_save_dir().ok(),
    )
}

fn project_inventory_with_root(
    store: &RegistryStore,
    active_replica: Option<&str>,
    active_path: Option<&Path>,
    conventional_root: Option<std::path::PathBuf>,
) -> Result<Value, &'static str> {
    let report = store.list().map_err(|_| "save inventory is unavailable")?;
    let current = if report.replicas.is_empty() {
        Vec::new()
    } else {
        store
            .current_replica_observations()
            .map_err(|_| "save inventory is unavailable")?
    };
    project_inventory_report(
        &report,
        &current,
        active_replica,
        active_path,
        conventional_root,
    )
}

fn project_inventory_report(
    report: &nms_save::profiles::ProfilesReport,
    current: &[nms_save::profiles::CurrentReplicaObservation],
    active_replica: Option<&str>,
    active_path: Option<&Path>,
    conventional_root: Option<std::path::PathBuf>,
) -> Result<Value, &'static str> {
    let account_label = |account_id| {
        if let Some(account) = report
            .accounts
            .iter()
            .find(|account| account.id == account_id)
            && let Some(alias) = account.alias.as_deref()
        {
            return safe_text(alias);
        }
        report
            .accounts
            .iter()
            .position(|account| account.id == account_id)
            .map(|index| format!("Local account {}", index + 1))
            .unwrap_or_else(|| "Local account".to_owned())
    };
    let saves: Vec<_> = report
        .replicas
        .iter()
        .map(|replica| {
            let observed = current
                .iter()
                .find(|entry| entry.replica_id == replica.id);
            let profile = report
                .profiles
                .iter()
                .find(|profile| profile.id == replica.effective_profile_id);
            let current_name = observed
                .and_then(|entry| entry.in_game_name.as_deref())
                .unwrap_or(&replica.in_game_name);
            let name = profile
                .and_then(|profile| profile.alias.as_deref())
                .unwrap_or(current_name);
            let name = if name.is_empty() { "Unnamed save" } else { name };
            let account = account_label(replica.account_id);
            let label = format!("{} · {} · slot {}", safe_text(name), account, replica.slot);
            let replica_id = replica.id.to_string();
            let state = if replica.retired {
                "tombstone"
            } else {
                observed
                    .map(|entry| entry.state)
                    .unwrap_or_else(|| safe_status(&replica.status))
            };
            json!({
                "label": label,
                "in_game_name": safe_text(current_name),
                "profile_id": replica.effective_profile_id.to_string(),
                "replica_id": replica_id,
                "selector": replica_id,
                "account": account,
                "account_id": replica.account_id.to_string(),
                "slot": replica.slot,
                "availability": state,
                "active": active_replica == Some(replica_id.as_str()),
                "provenance": "registered replica",
                "qualification": if replica.status == "provisional" { "provisional identity" } else { "registered identity" },
                "game_context": observed.and_then(|entry| entry.game_context.as_deref()).map(safe_text),
            })
        })
        .collect();
    let partial = report.roots.iter().any(|root| root.status != "current");
    let (unregistered, conventional_partial) =
        conventional_inventory_candidates(report, active_path, conventional_root);
    let mut saves = saves;
    saves.extend(unresolved_slots(report, &account_label));
    saves.extend(unregistered);
    Ok(json!({
        "schema_version": 1,
        "selection": "Pass the returned selector (Replica ID) or an exact registered alias/in-game name as the `save` argument to a model-backed tool. Use the Replica ID when names are ambiguous. Register a conventional unregistered save before pinning it.",
        "inventory": if partial || conventional_partial { "partial" } else { "complete" },
        "saves": saves,
    }))
}

fn conventional_inventory_candidates(
    report: &nms_save::profiles::ProfilesReport,
    active_path: Option<&Path>,
    root: Option<std::path::PathBuf>,
) -> (Vec<Value>, bool) {
    let Some(root) = root else {
        return (Vec::new(), false);
    };
    match std::fs::metadata(&root) {
        Ok(metadata) if metadata.is_dir() => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Vec::new(), false);
        }
        Ok(_) => return (Vec::new(), false),
        Err(_) => return (Vec::new(), true),
    }
    let scan = nms_save::scan_inventory(&[root], nms_save::InventoryLimits::default());
    let partial = scan
        .roots
        .iter()
        .any(|root| !matches!(root.status, nms_save::RootStatus::Complete));
    let registered_roots: Vec<_> = report
        .roots
        .iter()
        .map(|root| std::path::PathBuf::from(&root.canonical_path))
        .collect();
    let mut rows = Vec::new();
    for save in scan.saves {
        let physical = match save.preferred_type {
            Some(nms_save::PhysicalType::Manual) => save.manual.as_ref(),
            Some(nms_save::PhysicalType::Auto) => save.auto.as_ref(),
            None => None,
        };
        if let Some(physical) = physical {
            let path = Path::new(&physical.path);
            if registered_roots.iter().any(|root| path.starts_with(root)) {
                continue;
            }
            let availability = match physical.status {
                nms_save::FileStatus::MetadataReady => "available",
                nms_save::FileStatus::TooLarge => "too_large",
                nms_save::FileStatus::Changing => "changing",
                nms_save::FileStatus::Unreadable => "unavailable",
                _ => "invalid",
            };
            let name = if save.display_name.is_empty() {
                "Unnamed save"
            } else {
                &save.display_name
            };
            let label = format!("{} · Local account · slot {}", safe_text(name), save.slot);
            let active = active_path.is_some_and(|path| {
                [&save.manual, &save.auto]
                    .into_iter()
                    .flatten()
                    .any(|physical| same_physical_source(path, Path::new(&physical.path)))
            });
            rows.push(json!({
                "label": safe_text(&label),
                "in_game_name": safe_text(&save.display_name),
                "account": "Unregistered conventional save",
                "slot": save.slot,
                "availability": availability,
                "active": active,
                "provenance": "conventional location",
                "qualification": "register before explicit MCP scope",
                "game_context": physical.metadata.as_ref().map(|metadata| safe_text(&metadata.active_context)),
            }));
        }
    }
    (rows, partial)
}

fn same_physical_source(first: &Path, second: &Path) -> bool {
    // `first` is the physical source pinned when the active model was loaded.
    // Never resolve it again: it must not follow a retargeted selector symlink.
    match std::fs::canonicalize(second) {
        Ok(second) => first == second,
        Err(_) => first == second,
    }
}

fn unresolved_slots(
    report: &nms_save::profiles::ProfilesReport,
    account_label: &impl Fn(nms_save::profiles::AccountId) -> String,
) -> Vec<Value> {
    report
        .slots
        .iter()
        .filter(|slot| slot.replica_id.is_none())
        .filter_map(|slot| {
            let availability = match slot.status.as_str() {
                status if status.contains("conflict") => "conflict",
                "unresolved" | "provisional" => "unresolved",
                _ => return None,
            };
            let account = account_label(slot.account_id);
            let name = slot
                .display_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or("Unresolved save");
            Some(json!({
                "label": format!("{} · {} · slot {}", safe_text(name), account, slot.slot),
                "in_game_name": safe_text(name),
                "account": account,
                "account_id": slot.account_id.to_string(),
                "slot": slot.slot,
                "availability": availability,
                "active": false,
                "provenance": "registered slot observation",
                "qualification": "resolve this slot before explicit MCP scope",
                "game_context": Value::Null,
            }))
        })
        .collect()
}

fn safe_status(status: &str) -> &'static str {
    match status {
        "current" | "available" | "readable" => "available",
        "provisional" => "provisional",
        "conflict" | "identity_conflict" | "native_identity_conflict" => "conflict",
        "unavailable" | "retired" => "unavailable",
        "partial" | "incomplete" => "partial",
        _ => "unknown",
    }
}

fn safe_text(value: &str) -> String {
    value
        .chars()
        .take(160)
        .map(|character| {
            if character.is_control() {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::project_inventory_with_root;
    use nms_save::profiles::RegistryStore;
    use serde_json::{Value, json};
    use std::path::PathBuf;

    #[test]
    fn test_empty_registry_without_conventional_root_returns_empty_inventory() {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let store = RegistryStore::new(Some(temporary.path().join("app"))).expect("registry store");

        let inventory =
            project_inventory_with_root(&store, None, None, None).expect("empty inventory");

        assert_eq!(inventory["schema_version"], 1);
        assert_eq!(inventory["inventory"], "complete");
        assert_eq!(inventory["saves"], serde_json::json!([]));
    }

    #[test]
    fn test_conventional_inventory_marks_active_exact_path_without_emitting_it() {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let root = temporary.path().join("saves");
        let account = root.join("LocalAccount");
        std::fs::create_dir_all(&account).expect("account directory");
        let active_path = account.join("save.hg");
        let mut save: Value =
            serde_json::from_slice(include_bytes!("../../../data/test/save56_minimal.json"))
                .expect("fixture JSON");
        save["CommonStateData"]["SaveName"] = json!("Conventional active");
        std::fs::write(&active_path, serde_json::to_vec(&save).unwrap()).unwrap();
        let active_source = std::fs::canonicalize(&active_path).unwrap();
        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();

        let inventory = project_inventory_with_root(
            &store,
            None,
            Some(&active_source),
            Some(PathBuf::from(&root)),
        )
        .unwrap();

        assert_eq!(inventory["saves"].as_array().unwrap().len(), 1);
        assert_eq!(inventory["saves"][0]["active"], true);
        assert!(
            !inventory
                .to_string()
                .contains(active_path.to_str().unwrap())
        );
    }

    #[cfg(unix)]
    #[test]
    fn test_conventional_inventory_uses_pinned_source_after_alias_retarget() {
        use std::os::unix::fs::symlink;

        let temporary = tempfile::tempdir().expect("temporary directory");
        let root = temporary.path().join("saves");
        let first_account = root.join("AccountA");
        let second_account = root.join("AccountB");
        std::fs::create_dir_all(&first_account).unwrap();
        std::fs::create_dir_all(&second_account).unwrap();
        let first = first_account.join("save.hg");
        let second = second_account.join("save.hg");
        let alias = temporary.path().join("selected.hg");
        for (path, name) in [(&first, "Physical A"), (&second, "Physical B")] {
            let mut save: Value =
                serde_json::from_slice(include_bytes!("../../../data/test/save56_minimal.json"))
                    .unwrap();
            save["CommonStateData"]["SaveName"] = json!(name);
            std::fs::write(path, serde_json::to_vec(&save).unwrap()).unwrap();
        }
        symlink(&first, &alias).unwrap();
        let pinned = std::fs::canonicalize(&alias).unwrap();
        std::fs::remove_file(&alias).unwrap();
        symlink(&second, &alias).unwrap();
        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();

        let inventory =
            project_inventory_with_root(&store, None, Some(&pinned), Some(root)).unwrap();
        let saves = inventory["saves"].as_array().unwrap();
        let first_row = saves
            .iter()
            .find(|row| row["in_game_name"] == "Physical A")
            .unwrap();
        let second_row = saves
            .iter()
            .find(|row| row["in_game_name"] == "Physical B")
            .unwrap();
        assert_eq!(first_row["active"], true);
        assert_eq!(second_row["active"], false);
        assert!(!inventory.to_string().contains(alias.to_str().unwrap()));
    }
}
