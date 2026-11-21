//! Shared exact save selection over the durable profile registry.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::{
    AccountRecord, LegacyMigrationReceipt, LegacySaveSettings, ObservationStatus, ProfileError,
    ProfileRecord, ProfileRegistry, RegistryStore, ReplicaId, ReplicaRecord, ResolvedSelection,
    RootRecord, SelectionObservation, SelectionOrigin, SelectionRequest, StoredSelection,
    load_registry, validate_registry,
};
use crate::inventory::{FileStatus, PhysicalType, scan_inventory};

#[derive(Clone, Copy)]
struct Candidate<'a> {
    replica: &'a ReplicaRecord,
    profile: &'a ProfileRecord,
    account: &'a AccountRecord,
    root: &'a RootRecord,
}

pub(super) fn resolve(
    store: &RegistryStore,
    request: &SelectionRequest,
) -> Result<ResolvedSelection, ProfileError> {
    validate_request(request)?;
    let registry = load_registry(&store.app_dir)?;
    validate_registry(&registry)?;

    let candidates = candidates(&registry);
    let chosen = if let Some(selector) = request.profile.as_deref() {
        return resolve_profile_selector(selector, &registry, &candidates);
    } else if let Some(account_selector) = request.account.as_deref() {
        let account = find_account(account_selector, &registry)?;
        let slot = request
            .slot
            .ok_or_else(|| ProfileError::Selection("--account requires --slot 1-15".to_owned()))?;
        choose(
            candidates
                .into_iter()
                .filter(|candidate| {
                    candidate.account.id == account.id && candidate.replica.slot == slot
                })
                .collect(),
            &format!("account {} slot {slot}", account.id),
        )?
    } else if let Some(slot) = request.slot {
        let remembered_account =
            registry
                .selection
                .as_ref()
                .and_then(|selection| match selection {
                    StoredSelection::Replica { replica_id } => registry
                        .replicas
                        .iter()
                        .find(|replica| replica.id == *replica_id)
                        .map(|replica| replica.account_id),
                    StoredSelection::ExactPath { .. } => None,
                });
        let scoped: Vec<_> = candidates
            .into_iter()
            .filter(|candidate| candidate.replica.slot == slot)
            .collect();
        if registry.roots.is_empty() && remembered_account.is_none() {
            return resolve_host_inventory(Some(slot));
        }
        if remembered_account.is_none() {
            require_complete_population(&registry)?;
        }
        let scoped = if let Some(account_id) = remembered_account {
            scoped
                .iter()
                .copied()
                .filter(|candidate| candidate.account.id == account_id)
                .collect::<Vec<_>>()
        } else {
            scoped
        };
        choose(scoped, &format!("slot {slot}"))?
    } else if let Some(selection) = registry.selection.as_ref() {
        match selection {
            StoredSelection::Replica { replica_id } => {
                let candidate = candidate_by_replica(*replica_id, &candidates)?;
                return revalidate(candidate, SelectionOrigin::Remembered);
            }
            StoredSelection::ExactPath { path } => {
                let path = PathBuf::from(path);
                validate_exact_path(&path)?;
                return Ok(ResolvedSelection::exact_path(
                    path,
                    SelectionOrigin::Remembered,
                ));
            }
        }
    } else {
        if registry.roots.is_empty() {
            return resolve_host_inventory(None);
        }
        require_complete_population(&registry)?;
        choose(candidates, "available saves")?
    };
    revalidate(
        chosen,
        if request == &SelectionRequest::default() {
            SelectionOrigin::SoleCandidate
        } else {
            SelectionOrigin::Explicit
        },
    )
}

fn require_complete_population(registry: &ProfileRegistry) -> Result<(), ProfileError> {
    let incomplete = registry.roots.iter().any(|root| {
        root.status != super::RootAvailability::Current
            || fs::canonicalize(&root.canonical_path)
                .ok()
                .and_then(|path| path.to_str().map(str::to_owned))
                .as_deref()
                != Some(root.canonical_path.as_str())
    });
    if incomplete {
        return Err(ProfileError::SelectionRequired(
            "the registered save inventory is incomplete or a root is unavailable; refresh/register roots, choose an exact profile/account, or provide --save PATH".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn remembered(store: &RegistryStore) -> Result<Option<ResolvedSelection>, ProfileError> {
    let registry = load_registry(&store.app_dir)?;
    validate_registry(&registry)?;
    let Some(selection) = registry.selection.clone() else {
        return Ok(None);
    };
    let resolved = match selection {
        StoredSelection::Replica { replica_id } => {
            let candidate = candidate_by_replica(replica_id, &candidates(&registry))?;
            revalidate(candidate, SelectionOrigin::Remembered)?
        }
        StoredSelection::ExactPath { path } => {
            let path = PathBuf::from(path);
            validate_exact_path(&path)?;
            ResolvedSelection::exact_path(path, SelectionOrigin::Remembered)
        }
    };
    Ok(Some(resolved))
}

pub(super) fn available(store: &RegistryStore) -> Result<Vec<ResolvedSelection>, ProfileError> {
    let registry = load_registry(&store.app_dir)?;
    validate_registry(&registry)?;
    let mut choices = if registry.roots.is_empty() {
        host_candidates()?
    } else {
        candidates(&registry)
            .into_iter()
            .filter_map(|candidate| revalidate(candidate, SelectionOrigin::SoleCandidate).ok())
            .collect()
    };
    choices.sort_by(|left, right| {
        left.display_label
            .cmp(&right.display_label)
            .then_with(|| left.replica_id.cmp(&right.replica_id))
    });
    Ok(choices)
}

pub(super) fn remember(
    store: &RegistryStore,
    selector: &str,
    exact_path: Option<&Path>,
) -> Result<ResolvedSelection, ProfileError> {
    if let Some(path) = exact_path {
        validate_exact_path(path)?;
        let canonical = fs::canonicalize(path).map_err(|_| ProfileError::Selection(
            "the requested exact save path is unavailable; check the path or use --save PATH for a one-shot read".to_owned(),
        ))?;
        let text = canonical
            .to_str()
            .ok_or_else(|| {
                ProfileError::Selection("the exact save path is not valid UTF-8".to_owned())
            })?
            .to_owned();
        let (mut selected, durability_warning) = store.mutate_with_durability(|registry| {
            validate_exact_path(&canonical)?;
            let resolved =
                ResolvedSelection::exact_path(canonical.clone(), SelectionOrigin::Explicit);
            registry.selection = Some(StoredSelection::ExactPath { path: text.clone() });
            Ok(resolved)
        })?;
        selected.durability_warning = durability_warning;
        return Ok(selected);
    }

    let request = SelectionRequest {
        profile: Some(selector.to_owned()),
        ..SelectionRequest::default()
    };
    let resolved = resolve(store, &request)?;
    let replica_id = resolved.replica_id.ok_or_else(|| {
        ProfileError::Selection(
            "the selector does not name a registered replica; provide --save PATH".to_owned(),
        )
    })?;
    let (mut committed, durability_warning) = store.mutate_with_durability(|registry| {
        let replica = registry.replicas.iter().find(|replica| replica.id == replica_id)
            .ok_or(ProfileError::NotFound("replica"))?;
        if replica.retired {
            return Err(ProfileError::Selection(format!("replica {replica_id} is retired; refresh or register the correct save root, then choose an available replica")));
        }
        // Revalidate after acquiring the write lock so a concurrent registry update
        // cannot turn this deliberate action into a stale identity commit.
        let current = candidate_by_replica(replica_id, &candidates(registry))?;
        let mut current = revalidate(current, SelectionOrigin::Explicit)?;
        registry.selection = Some(StoredSelection::Replica { replica_id });
        current.origin = SelectionOrigin::Explicit;
        Ok(current)
    })?;
    committed.durability_warning = durability_warning;
    Ok(committed)
}

pub(super) fn remember_observed(
    store: &RegistryStore,
    observed: &ResolvedSelection,
) -> Result<ResolvedSelection, ProfileError> {
    let (mut committed, durability_warning) = store.mutate_with_durability(|registry| {
        let current = if let Some(replica_id) = observed.replica_id {
            let candidate = candidate_by_replica(replica_id, &candidates(registry))?;
            revalidate(candidate, SelectionOrigin::Explicit)?
        } else {
            validate_exact_path(&observed.path)?;
            let canonical = fs::canonicalize(&observed.path)
                .map_err(|_| ProfileError::Selection("the chosen save path changed while the chooser was open; list saves again and retry".to_owned()))?;
            let host_root = crate::locate::nms_save_dir()
                .ok()
                .and_then(|root| fs::canonicalize(root).ok())
                .filter(|root| canonical.strip_prefix(root).is_ok_and(|relative| relative.components().count() == 2));
            if let (Some(root), Some(slot)) = (host_root, observed.slot) {
                RegistryStore::register_in_registry(registry, &root)?;
                candidates(registry).into_iter().find_map(|candidate| {
                    revalidate(candidate, SelectionOrigin::Explicit)
                        .ok()
                        .filter(|resolved| resolved.path == canonical && candidate.replica.slot == slot)
                }).ok_or_else(|| ProfileError::Selection("the conventional save changed while the chooser was open; register and list saves again".to_owned()))?
            } else {
                ResolvedSelection::exact_path(canonical, SelectionOrigin::Explicit)
            }
        };
        let same_host_snapshot = current.replica_id.is_some()
            && observed.replica_id.is_none()
            && current.observation.as_ref().zip(observed.observation.as_ref()).is_some_and(|(now, then)| {
                now.path == then.path && now.length == then.length && now.modified == then.modified
                    && now.native_value == then.native_value
            });
        if current.observation != observed.observation && !same_host_snapshot {
            return Err(ProfileError::Selection("the chosen save changed while the chooser was open; list saves again and retry".to_owned()));
        }
        registry.selection = match current.replica_id {
            Some(replica_id) => Some(StoredSelection::Replica { replica_id }),
            None => Some(StoredSelection::ExactPath {
                path: current.path.to_str().ok_or_else(|| ProfileError::Selection("the chosen save path is not valid UTF-8".to_owned()))?.to_owned(),
            }),
        };
        Ok(current)
    })?;
    committed.durability_warning = durability_warning;
    Ok(committed)
}

pub(super) fn resolve_legacy(
    store: &RegistryStore,
    settings: &LegacySaveSettings,
    resolve_target: impl FnOnce() -> Result<Option<PathBuf>, ProfileError>,
) -> Result<Option<ResolvedSelection>, ProfileError> {
    let has_values = settings.path.is_some() || settings.dir.is_some() || settings.file.is_some();
    let registry = load_registry(&store.app_dir)?;
    validate_registry(&registry)?;
    if !has_values
        || registry
            .legacy_migration
            .as_ref()
            .is_some_and(|receipt| receipt.settings == *settings)
    {
        return stored_selection(&registry);
    }
    let target = resolve_target()?.ok_or_else(|| ProfileError::Selection(
        "legacy save settings are present but no target is resolvable; repair config.toml or use --save PATH".to_owned(),
    ))?;

    store.mutate(|registry| {
        if registry
            .legacy_migration
            .as_ref()
            .is_some_and(|receipt| receipt.settings == *settings)
        {
            return stored_selection(registry);
        }
        validate_exact_path(&target)?;
        let canonical = fs::canonicalize(&target).map_err(|_| ProfileError::Selection(
            "the configured legacy save path is unavailable; repair config.toml or use --save PATH".to_owned(),
        ))?;
        let text = canonical.to_str().ok_or_else(|| {
            ProfileError::Selection("the configured legacy save path is not valid UTF-8".to_owned())
        })?.to_owned();

        let conventional_root = crate::locate::nms_save_dir()
            .ok()
            .and_then(|root| fs::canonicalize(root).ok())
            .filter(|root| canonical.strip_prefix(root).is_ok_and(|relative| relative.components().count() == 2));
        if let Some(root) = conventional_root.as_ref()
            && !registry.roots.iter().any(|registered| registered.canonical_path == root.to_string_lossy())
        {
            RegistryStore::register_in_registry(registry, root)?;
        }

        let matching = candidates(registry).into_iter().find_map(|candidate| {
            revalidate(candidate, SelectionOrigin::Explicit)
                .ok()
                .filter(|resolved| resolved.path == canonical)
        });
        let resolved = matching.unwrap_or_else(|| {
            ResolvedSelection::exact_path(canonical.clone(), SelectionOrigin::Explicit)
        });
        let selection = match resolved.replica_id {
            Some(replica_id) => StoredSelection::Replica { replica_id },
            None => StoredSelection::ExactPath { path: text.clone() },
        };
        registry.selection = Some(selection.clone());
        registry.legacy_migration = Some(LegacyMigrationReceipt {
            settings: settings.clone(),
            resolved_path: text,
            selection,
        });
        Ok(Some(resolved))
    })
}

/// Parse only the legacy save keys through the shared TOML value parser.
pub fn parse_legacy_save_settings(content: &str) -> Result<LegacySaveSettings, ProfileError> {
    let value = toml::from_str::<toml::Table>(content)
        .map(toml::Value::Table)
        .or_else(|_| content.parse::<toml::Value>())
        .map_err(|_| {
            ProfileError::Selection(
                "config.toml is malformed; repair it or use --save PATH for explicit recovery"
                    .to_owned(),
            )
        })?;
    let Some(save_value) = value.get("save") else {
        return Ok(LegacySaveSettings::default());
    };
    let save = save_value.as_table().ok_or_else(|| {
        ProfileError::Selection(
            "config.toml save must be a table; repair it or use --save PATH".to_owned(),
        )
    })?;
    let value = |key: &str| -> Result<Option<String>, ProfileError> {
        match save.get(key) {
            None => Ok(None),
            Some(toml::Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(ProfileError::Selection(format!(
                "config.toml save.{key} must be a string path; repair it or use --save PATH"
            ))),
        }
    };
    Ok(LegacySaveSettings {
        path: value("path")?,
        dir: value("dir")?,
        file: value("file")?,
    })
}

/// Resolve legacy file/directory keys with their historical scoped precedence.
pub fn resolve_legacy_target(
    settings: &LegacySaveSettings,
) -> Result<Option<PathBuf>, ProfileError> {
    if let Some(file) = &settings.file {
        return Ok(Some(PathBuf::from(file)));
    }
    let legacy_path = settings.path.as_deref().map(PathBuf::from);
    if let Some(path) = &legacy_path
        && path.is_file()
    {
        return Ok(Some(path.clone()));
    }
    if let Some(directory) = &settings.dir {
        return crate::locate::find_most_recent_save_in(Path::new(directory))
            .map(|save| Some(save.path().to_path_buf()))
            .map_err(|_| ProfileError::Selection("configured save.dir has no readable candidate in its account directory; repair config.toml or use --save PATH".to_owned()));
    }
    if let Some(path) = legacy_path {
        if path.is_dir() {
            return crate::locate::find_most_recent_save_in(&path)
                .map(|save| Some(save.path().to_path_buf()))
                .map_err(|_| ProfileError::Selection("configured save.path directory has no candidate; repair config.toml or use --save PATH".to_owned()));
        }
        return Ok(Some(path));
    }
    Ok(None)
}

fn stored_selection(registry: &ProfileRegistry) -> Result<Option<ResolvedSelection>, ProfileError> {
    match registry.selection.as_ref() {
        Some(StoredSelection::Replica { replica_id }) => {
            let candidate = candidate_by_replica(*replica_id, &candidates(registry))?;
            revalidate(candidate, SelectionOrigin::Remembered).map(Some)
        }
        Some(StoredSelection::ExactPath { path }) => {
            let path = PathBuf::from(path);
            validate_exact_path(&path)?;
            Ok(Some(ResolvedSelection::exact_path(
                path,
                SelectionOrigin::Remembered,
            )))
        }
        None => Ok(None),
    }
}

fn validate_request(request: &SelectionRequest) -> Result<(), ProfileError> {
    if request.profile.is_some() && (request.account.is_some() || request.slot.is_some()) {
        return Err(ProfileError::Selection(
            "--profile cannot be combined with --account or --slot".to_owned(),
        ));
    }
    if request.account.is_some() && request.slot.is_none() {
        return Err(ProfileError::Selection(
            "--account requires --slot 1-15".to_owned(),
        ));
    }
    Ok(())
}

fn candidates(registry: &ProfileRegistry) -> Vec<Candidate<'_>> {
    registry
        .replicas
        .iter()
        .filter(|replica| !replica.retired)
        .filter_map(|replica| {
            let account = registry
                .accounts
                .iter()
                .find(|account| account.id == replica.account_id)?;
            let root = registry
                .roots
                .iter()
                .find(|root| root.id == account.root_id)?;
            let profile = registry
                .profiles
                .iter()
                .find(|profile| profile.id == replica.effective_profile_id)?;
            Some(Candidate {
                replica,
                profile,
                account,
                root,
            })
        })
        .collect()
}

struct FreshCandidate<'a> {
    candidate: Candidate<'a>,
    in_game_name: Option<String>,
    matchable_name: Option<String>,
    game_context: Option<String>,
    state: &'static str,
    selection: Option<ResolvedSelection>,
}

fn resolve_profile_selector(
    selector: &str,
    registry: &ProfileRegistry,
    candidates: &[Candidate<'_>],
) -> Result<ResolvedSelection, ProfileError> {
    if let Ok(id) = ReplicaId::parse(selector)
        && registry.replicas.iter().any(|replica| replica.id == id)
    {
        let candidate = candidate_by_replica(id, candidates)?;
        return revalidate(candidate, SelectionOrigin::Explicit);
    }
    if let Ok(id) = super::ProfileId::parse(selector)
        && registry.profiles.iter().any(|profile| profile.id == id)
    {
        let candidate = choose(
            candidates
                .iter()
                .copied()
                .filter(|candidate| candidate.profile.id == id)
                .collect(),
            &format!("profile ID {id}"),
        )?;
        return revalidate(candidate, SelectionOrigin::Explicit);
    }
    let aliases = registry
        .profiles
        .iter()
        .filter(|profile| profile.alias.as_deref() == Some(selector))
        .map(|profile| profile.id)
        .collect::<HashSet<_>>();
    let observed = candidates
        .iter()
        .copied()
        .map(|candidate| observe_candidate(candidate, SelectionOrigin::Explicit))
        .collect::<Vec<_>>();
    let matching = observed
        .iter()
        .filter(|entry| {
            aliases.contains(&entry.candidate.profile.id)
                || entry.matchable_name.as_deref() == Some(selector)
        })
        .collect::<Vec<_>>();
    match matching.as_slice() {
        [entry] => {
            if let Some(selection) = &entry.selection {
                return Ok(selection.clone());
            }
            return Err(ProfileError::Selection(format!(
                "replica {} matched the selector but is {}; use its exact replica ID only after resolving the current save state",
                entry.candidate.replica.id, entry.state
            )));
        }
        many if !many.is_empty() => {
            let ids = many
                .iter()
                .map(|entry| entry.candidate.replica.id.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(ProfileError::SelectionAmbiguous(format!(
                "selector matches registered replicas {ids}; use an exact replica ID"
            )));
        }
        _ => {}
    }
    let historical = observed
        .iter()
        .filter(|entry| {
            entry.matchable_name.is_none()
                && entry.state == "unavailable"
                && entry.in_game_name.as_deref() == Some(selector)
        })
        .collect::<Vec<_>>();
    match historical.as_slice() {
        [entry] => {
            return Err(ProfileError::Selection(format!(
                "historical save name {selector:?} belongs to unavailable replica {}; recover the save or select by exact path",
                entry.candidate.replica.id
            )));
        }
        many if !many.is_empty() => {
            let ids = many
                .iter()
                .map(|entry| entry.candidate.replica.id.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(ProfileError::SelectionAmbiguous(format!(
                "historical save name {selector:?} belongs to unavailable replicas {ids}; use an exact replica ID or save path"
            )));
        }
        _ => {}
    }
    Err(ProfileError::SelectionRequired(
        "exact save name, profile alias, or ID did not resolve to one current registered save; use the current inventory and choose a replica ID if names are ambiguous".to_owned(),
    ))
}

pub(super) fn observe_all(
    store: &RegistryStore,
) -> Result<Vec<super::CurrentReplicaObservation>, ProfileError> {
    let registry = load_registry(&store.app_dir)?;
    validate_registry(&registry)?;
    Ok(candidates(&registry)
        .into_iter()
        .map(|candidate| {
            let entry = observe_candidate(candidate, SelectionOrigin::Explicit);
            super::CurrentReplicaObservation {
                replica_id: candidate.replica.id,
                in_game_name: entry.in_game_name,
                game_context: entry.game_context,
                state: entry.state,
            }
        })
        .collect())
}

fn observe_candidate(candidate: Candidate<'_>, origin: SelectionOrigin) -> FreshCandidate<'_> {
    let unavailable = |in_game_name| FreshCandidate {
        candidate,
        in_game_name,
        matchable_name: None,
        game_context: None,
        state: "unavailable",
        selection: None,
    };
    let root_path = PathBuf::from(&candidate.root.canonical_path);
    let Ok(canonical) = fs::canonicalize(&root_path) else {
        return unavailable(Some(candidate.replica.last_display_name.clone()));
    };
    if canonical != root_path {
        return unavailable(Some(candidate.replica.last_display_name.clone()));
    }
    let Ok(Some(row)) = crate::inventory::scan_registered_slot(
        &canonical,
        &candidate.account.relative_path,
        candidate.replica.slot,
        Default::default(),
    ) else {
        return unavailable(Some(candidate.replica.last_display_name.clone()));
    };
    let classified = super::classify_row(&row);
    let in_game_name = classified.readable_name.clone();
    let game_context = match row.preferred_type {
        Some(PhysicalType::Manual) => row.manual.as_ref(),
        Some(PhysicalType::Auto) => row.auto.as_ref(),
        None => None,
    }
    .and_then(|physical| physical.metadata.as_ref())
    .map(|metadata| super::sanitize_display_text(&metadata.active_context));
    if classified.status == ObservationStatus::Conflict {
        return FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "conflict",
            selection: None,
        };
    }
    if !matches!(
        candidate.replica.status,
        ObservationStatus::Current | ObservationStatus::Provisional
    ) {
        return FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "unavailable",
            selection: None,
        };
    }
    let provisional = candidate.replica.status == ObservationStatus::Provisional
        && candidate.replica.promotion_eligible
        && classified.status == ObservationStatus::Provisional
        && classified.readable;
    if classified.status != ObservationStatus::Current && !provisional {
        return FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "unavailable",
            selection: None,
        };
    }
    let decisive_matches = candidate
        .replica
        .decisive_key
        .as_ref()
        .and_then(super::StoredNativeEvidence::value)
        == classified
            .decisive
            .as_ref()
            .and_then(super::StoredNativeEvidence::value);
    if !decisive_matches && !provisional {
        return FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "conflict",
            selection: None,
        };
    }
    let preferred = match row.preferred_type {
        Some(PhysicalType::Manual) => row.manual.as_ref(),
        Some(PhysicalType::Auto) => row.auto.as_ref(),
        None => None,
    };
    if preferred.is_none_or(|physical| physical.status != FileStatus::MetadataReady) {
        return FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "unavailable",
            selection: None,
        };
    }
    match revalidate_row(candidate, origin, &row) {
        Ok(selection) => FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "available",
            selection: Some(selection),
        },
        Err(_) => FreshCandidate {
            candidate,
            in_game_name: in_game_name
                .clone()
                .or_else(|| Some(candidate.replica.last_display_name.clone())),
            matchable_name: in_game_name,
            game_context,
            state: "unavailable",
            selection: None,
        },
    }
}

fn find_account<'a>(
    selector: &str,
    registry: &'a ProfileRegistry,
) -> Result<&'a AccountRecord, ProfileError> {
    if let Ok(id) = super::AccountId::parse(selector)
        && let Some(account) = registry.accounts.iter().find(|account| account.id == id)
    {
        return Ok(account);
    }
    let found = registry
        .accounts
        .iter()
        .filter(|account| {
            account.id.to_string() == selector
                || account.alias.as_deref() == Some(selector)
                || account.relative_path == selector
        })
        .collect::<Vec<_>>();
    match found.as_slice() {
        [account] => Ok(account),
        [] => Err(ProfileError::Selection(format!(
            "account {selector:?} was not found; use `nms profiles list` to inspect exact account IDs and aliases"
        ))),
        many => Err(ProfileError::Selection(format!(
            "account selector {selector:?} is ambiguous: {}. Use an exact account ID from `nms profiles list`",
            many.iter()
                .map(|account| account.id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

fn choose<'a>(matches: Vec<Candidate<'a>>, what: &str) -> Result<Candidate<'a>, ProfileError> {
    match matches.as_slice() {
        [candidate] => Ok(*candidate),
        [] => Err(ProfileError::SelectionRequired(format!(
            "{what} did not resolve to an available registered save; use `nms saves` and `nms profiles list`, register the save root, or provide --save PATH"
        ))),
        many => {
            let choices = many
                .iter()
                .map(|candidate| {
                    format!(
                        "{} (profile {}, replica {}, account {}, slot {})",
                        candidate
                            .profile
                            .alias
                            .as_deref()
                            .unwrap_or(&candidate.profile.display_name),
                        candidate.profile.id,
                        candidate.replica.id,
                        candidate
                            .account
                            .alias
                            .as_deref()
                            .unwrap_or(&candidate.account.relative_path),
                        candidate.replica.slot
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            Err(ProfileError::SelectionAmbiguous(format!(
                "{what} is ambiguous: {choices}. Use --profile with an exact replica ID, or --account ACCOUNT --slot SLOT"
            )))
        }
    }
}

fn candidate_by_replica<'a>(
    id: ReplicaId,
    candidates: &[Candidate<'a>],
) -> Result<Candidate<'a>, ProfileError> {
    candidates.iter().copied().find(|candidate| candidate.replica.id == id).ok_or_else(|| {
        ProfileError::Selection(format!("remembered replica {id} is retired or unavailable; refresh/register its root and select an available replica, or recover with --save PATH"))
    })
}

fn revalidate(
    candidate: Candidate<'_>,
    origin: SelectionOrigin,
) -> Result<ResolvedSelection, ProfileError> {
    if !matches!(
        candidate.replica.status,
        ObservationStatus::Current | ObservationStatus::Provisional
    ) {
        return Err(ProfileError::Selection(format!(
            "replica {} is {:?}; refresh/register its save root or recover with --save PATH",
            candidate.replica.id, candidate.replica.status
        )));
    }
    let root_path = PathBuf::from(&candidate.root.canonical_path);
    let canonical = fs::canonicalize(&root_path).map_err(|_| ProfileError::Selection(format!("registered save root for replica {} is unavailable; restore/register the root or recover with --save PATH", candidate.replica.id)))?;
    if canonical != root_path {
        return Err(ProfileError::Selection(format!(
            "registered save root for replica {} changed its canonical path; register the current root or recover with --save PATH",
            candidate.replica.id
        )));
    }
    let row = crate::inventory::scan_registered_slot(
        &canonical,
        &candidate.account.relative_path,
        candidate.replica.slot,
        Default::default(),
    )
    .map_err(|_| ProfileError::Selection(format!(
        "replica {} current slot could not be read; refresh the registered root or recover with --save PATH",
        candidate.replica.id
    )))?
    .ok_or_else(|| ProfileError::Selection(format!(
        "remembered replica {} has no current slot files or its account path changed; restore the account/files or recover with --save PATH",
        candidate.replica.id
    )))?;
    revalidate_row(candidate, origin, &row)
}

fn revalidate_row(
    candidate: Candidate<'_>,
    origin: SelectionOrigin,
    row: &crate::inventory::InventorySave,
) -> Result<ResolvedSelection, ProfileError> {
    let current = super::classify_row(row);
    let provisional = candidate.replica.status == ObservationStatus::Provisional
        && candidate.replica.promotion_eligible
        && current.status == ObservationStatus::Provisional
        && current.readable;
    let decisive_matches = candidate
        .replica
        .decisive_key
        .as_ref()
        .and_then(super::StoredNativeEvidence::value)
        == current
            .decisive
            .as_ref()
            .and_then(super::StoredNativeEvidence::value);
    if current.status != ObservationStatus::Current && !provisional {
        return Err(ProfileError::Selection(format!(
            "replica {} current slot evidence is {:?}; refresh/register after checking both save files, or recover with --save PATH",
            candidate.replica.id, current.status
        )));
    }
    if !decisive_matches && !provisional {
        return Err(ProfileError::Selection(format!(
            "replica {} current native evidence changed or is incomplete; refresh/register the intended occupant, or recover with --save PATH",
            candidate.replica.id
        )));
    }
    let physical = match row.preferred_type {
        Some(PhysicalType::Manual) => row.manual.as_ref(),
        Some(PhysicalType::Auto) => row.auto.as_ref(),
        None => None,
    }
    .ok_or_else(|| {
        ProfileError::Selection(format!(
            "replica {} has no preferred physical save; recover with --save PATH",
            candidate.replica.id
        ))
    })?;
    if physical.status != FileStatus::MetadataReady {
        return Err(ProfileError::Selection(format!(
            "replica {} preferred save is {}; refresh or restore that file, or recover with --save PATH",
            candidate.replica.id,
            status_label(physical.status)
        )));
    }
    let metadata = fs::metadata(&physical.path).map_err(|_| ProfileError::Selection(format!(
        "replica {} preferred save became unavailable; refresh the root or recover with --save PATH",
        candidate.replica.id
    )))?;
    let observed = SelectionObservation {
        path: PathBuf::from(&physical.path),
        length: metadata.len(),
        modified: metadata.modified().ok(),
        replica_id: Some(candidate.replica.id),
        native_value: physical
            .native_evidence
            .as_ref()
            .and_then(|evidence| evidence.key())
            .map(|key| key.value()),
    };
    let current_name = row.display_name.as_str();
    let label = super::sanitize_display_text(&format!(
        "{} — {} slot {}{}",
        candidate.profile.alias.as_deref().unwrap_or(current_name),
        candidate
            .account
            .alias
            .as_deref()
            .unwrap_or(&candidate.account.relative_path),
        candidate.replica.slot,
        if provisional {
            " (provisional identity)"
        } else {
            ""
        }
    ));
    Ok(ResolvedSelection {
        path: PathBuf::from(&physical.path),
        display_label: label,
        active_context: physical
            .metadata
            .as_ref()
            .map(|metadata| super::sanitize_display_text(&metadata.active_context)),
        origin,
        replica_id: Some(candidate.replica.id),
        slot: Some(candidate.replica.slot),
        observation: Some(observed),
        durability_warning: None,
    })
}

fn validate_exact_path(path: &Path) -> Result<(), ProfileError> {
    crate::parse_validated_save_file(path).map(|_| ()).map_err(|_| {
        ProfileError::Selection("the selected save file is unavailable or invalid; check it or use a valid --save PATH".to_owned())
    })
}

fn resolve_host_inventory(slot: Option<u8>) -> Result<ResolvedSelection, ProfileError> {
    choose_host(host_candidates()?, slot)
}

fn host_candidates() -> Result<Vec<ResolvedSelection>, ProfileError> {
    let root = crate::locate::nms_save_dir().map_err(|_| {
        ProfileError::Selection(
            "no registered save roots are available; register a save root or provide --save PATH"
                .to_owned(),
        )
    })?;
    let report = scan_inventory(std::slice::from_ref(&root), Default::default());
    let root_status = report.roots.first();
    if root_status.is_none_or(|root| root.status != crate::inventory::RootStatus::Complete) {
        let cause = root_status
            .and_then(|root| root.diagnostics.first())
            .map(|diagnostic| diagnostic.message.as_str())
            .unwrap_or("the conventional root could not be enumerated");
        return Err(ProfileError::Selection(format!(
            "the conventional save inventory could not be scanned ({cause}); register a root or provide an exact save file, for example `--save /path/to/save.hg`"
        )));
    }
    if report.saves.iter().any(|row| {
        let Some(preferred) = row.preferred_type else {
            return true;
        };
        let selected = match preferred {
            PhysicalType::Manual => row.manual.as_ref(),
            PhysicalType::Auto => row.auto.as_ref(),
        };
        selected.is_none_or(|physical| physical.status != FileStatus::MetadataReady)
    }) {
        return Err(ProfileError::Selection("the conventional save inventory is incomplete, so a sole candidate cannot be established; register a root and refresh, or provide --save PATH".to_owned()));
    }
    let mut available = report
        .saves
        .iter()
        .filter_map(|row| {
            let (kind, physical) = match row.preferred_type? {
                PhysicalType::Manual => ("manual", row.manual.as_ref()?),
                PhysicalType::Auto => ("auto", row.auto.as_ref()?),
            };
            (physical.status == FileStatus::MetadataReady).then(|| {
                let label = super::sanitize_display_text(&format!(
                    "{} — {} slot {} ({kind})",
                    row.display_name, row.account_name, row.slot
                ));
                ResolvedSelection {
                    path: PathBuf::from(&physical.path),
                    display_label: label,
                    active_context: physical
                        .metadata
                        .as_ref()
                        .map(|metadata| super::sanitize_display_text(&metadata.active_context)),
                    origin: SelectionOrigin::SoleCandidate,
                    replica_id: None,
                    slot: Some(row.slot),
                    observation: observation(
                        &physical.path,
                        None,
                        physical
                            .native_evidence
                            .as_ref()
                            .and_then(|evidence| evidence.key())
                            .map(|key| key.value()),
                    ),
                    durability_warning: None,
                }
            })
        })
        .collect::<Vec<_>>();
    available.sort_by(|left, right| left.display_label.cmp(&right.display_label));
    Ok(available)
}

fn choose_host(
    available: Vec<ResolvedSelection>,
    slot: Option<u8>,
) -> Result<ResolvedSelection, ProfileError> {
    let available = available
        .into_iter()
        .filter(|choice| slot.is_none_or(|slot| choice.slot == Some(slot)))
        .collect::<Vec<_>>();
    match available.as_slice() {
        [choice] => Ok(choice.clone()),
        [] => Err(ProfileError::SelectionRequired(format!(
            "no readable save candidate{} was found in the conventional inventory; register the save root or provide --save PATH",
            slot.map(|slot| format!(" for slot {slot}"))
                .unwrap_or_default()
        ))),
        many => Err(ProfileError::SelectionAmbiguous(format!(
            "{} save candidates are available: {}. Register a root and select with --profile or --account ACCOUNT --slot SLOT",
            many.len(),
            many.iter()
                .map(|choice| choice.display_label.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ))),
    }
}

fn observation(
    path: &str,
    replica_id: Option<ReplicaId>,
    native_value: Option<std::num::NonZeroU64>,
) -> Option<SelectionObservation> {
    let path = PathBuf::from(path);
    let metadata = fs::metadata(&path).ok()?;
    Some(SelectionObservation {
        path,
        length: metadata.len(),
        modified: metadata.modified().ok(),
        replica_id,
        native_value,
    })
}

fn status_label(status: FileStatus) -> &'static str {
    match status {
        FileStatus::MetadataReady => "readable",
        FileStatus::Unreadable => "unreadable",
        FileStatus::Invalid => "invalid",
        FileStatus::TooLarge => "too large",
        FileStatus::Changing => "changing",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn write_save(path: &Path, id: u64) {
        write_named_save(path, id, "Selection fixture");
    }

    fn write_named_save(path: &Path, id: u64, name: &str) {
        let mut save: Value =
            serde_json::from_slice(include_bytes!("../../../../data/test/save56_minimal.json"))
                .unwrap();
        save["CommonStateData"]["SaveName"] = json!(name);
        save["CommonStateData"]["SaveUniversalId"] = json!(id);
        fs::write(path, serde_json::to_vec(&save).unwrap()).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
            ))
            .unwrap();
    }

    #[test]
    fn test_legacy_parser_accepts_ordinary_document_and_inline_root_but_rejects_malformed_save() {
        let ordinary = "[display]\nshow_banner=false\nshow_system_banner=false\n[mcp]\nport=0\n[watch]\nenabled=false\n";
        assert_eq!(
            parse_legacy_save_settings(ordinary).unwrap(),
            LegacySaveSettings::default()
        );
        let inline = r#"{ save = { file = "/tmp/save.hg" }, unknown = 8 }"#;
        assert_eq!(
            parse_legacy_save_settings(inline).unwrap().file.as_deref(),
            Some("/tmp/save.hg")
        );
        for malformed in ["save = 42", "[save]\nfile = 42"] {
            assert!(
                parse_legacy_save_settings(malformed).is_err(),
                "{malformed}"
            );
        }
    }

    #[test]
    fn test_display_label_sanitization_preserves_unicode_and_replaces_controls() {
        let label = super::super::sanitize_display_text("セーブ\nA\u{1b}[31m");
        assert_eq!(label, "セーブ�A�[31m");
        assert!(!label.chars().any(char::is_control));
    }

    #[test]
    fn test_retired_replica_id_does_not_fall_through_to_alias_match() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        let account = root.join("DefaultUser");
        fs::create_dir_all(&account).unwrap();
        write_save(&account.join("save.hg"), 101);
        write_save(&account.join("save3.hg"), 202);
        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();
        store.register(&root).unwrap();
        let report = store.list().unwrap();
        let replicas = report
            .replicas
            .iter()
            .filter(|replica| !replica.retired)
            .collect::<Vec<_>>();
        let retired_id = replicas[0].id;
        let other_profile = replicas[1].effective_profile_id;
        fs::remove_file(account.join("save.hg")).unwrap();
        store.refresh().unwrap();
        store
            .mutate(|registry| {
                registry
                    .profiles
                    .iter_mut()
                    .find(|profile| profile.id == other_profile)
                    .unwrap()
                    .alias = Some(retired_id.to_string());
                Ok(())
            })
            .unwrap();
        let result = store.resolve_selection(&SelectionRequest {
            profile: Some(retired_id.to_string()),
            ..SelectionRequest::default()
        });
        assert!(
            matches!(result, Err(ProfileError::Selection(_))),
            "{result:?}"
        );
    }

    #[test]
    fn test_automatic_choice_refuses_a_missing_registered_root_but_exact_replica_works() {
        let temporary = tempfile::tempdir().unwrap();
        let first_root = temporary.path().join("first");
        let first_account = first_root.join("DefaultUser");
        fs::create_dir_all(&first_account).unwrap();
        write_save(&first_account.join("save.hg"), 101);
        let second_root = temporary.path().join("second");
        fs::create_dir_all(&second_root).unwrap();
        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();
        store.register(&first_root).unwrap();
        store.register(&second_root).unwrap();
        let replica_id = store.list().unwrap().replicas[0].id;
        fs::remove_dir_all(&second_root).unwrap();

        let automatic = store.resolve_selection(&SelectionRequest::default());
        assert!(matches!(automatic, Err(ProfileError::SelectionRequired(_))));
        let explicit = store
            .resolve_selection(&SelectionRequest {
                profile: Some(replica_id.to_string()),
                ..SelectionRequest::default()
            })
            .unwrap();
        assert_eq!(explicit.replica_id, Some(replica_id));
    }

    #[test]
    fn test_remembered_replica_rejects_replaced_content_without_refresh() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        let account = root.join("DefaultUser");
        fs::create_dir_all(&account).unwrap();
        write_save(&account.join("save.hg"), 101);
        write_save(&account.join("save2.hg"), 101);

        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();
        store.register(&root).unwrap();
        let report = store.list().unwrap();
        let replica_id = report
            .replicas
            .iter()
            .find(|replica| replica.slot == 1 && !replica.retired)
            .unwrap()
            .id;
        let remembered = store.use_selection(&replica_id.to_string(), None).unwrap();
        assert!(remembered.path.ends_with("save.hg"));

        // Replace the selected manual file while leaving the registered auto
        // partner readable. No refresh is run between replacement and resolve.
        write_save(&account.join("save.hg"), 202);
        let error = store.remembered_selection().unwrap_err().to_string();
        assert!(
            error.contains("current slot evidence") || error.contains("native evidence changed"),
            "{error}"
        );
        assert!(
            !error.contains("save2.hg"),
            "an alternate must not be substituted: {error}"
        );
    }

    #[test]
    fn test_exact_names_follow_checked_current_name_and_fresh_conflict() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        let first_account = root.join("AccountOne");
        let second_account = root.join("AccountTwo");
        fs::create_dir_all(&first_account).unwrap();
        fs::create_dir_all(&second_account).unwrap();
        write_named_save(&first_account.join("save.hg"), 101, "Shared");
        write_named_save(&second_account.join("save.hg"), 202, "Shared");

        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();
        store.register(&root).unwrap();
        let report = store.list().unwrap();
        let first = report
            .replicas
            .iter()
            .find(|replica| {
                !replica.retired
                    && report.accounts.iter().any(|account| {
                        account.id == replica.account_id && account.relative_path == "AccountOne"
                    })
            })
            .unwrap();
        let first_replica = first.id;
        let second_replica = report
            .replicas
            .iter()
            .find(|replica| !replica.retired && replica.id != first_replica)
            .unwrap()
            .id;
        assert!(matches!(
            store.resolve_selection(&SelectionRequest {
                profile: Some("Shared".to_owned()),
                ..SelectionRequest::default()
            }),
            Err(ProfileError::SelectionAmbiguous(_))
        ));
        write_named_save(&first_account.join("save.hg"), 101, "Renamed");
        let renamed = store
            .resolve_selection(&SelectionRequest {
                profile: Some("Renamed".to_owned()),
                ..SelectionRequest::default()
            })
            .unwrap();
        assert_eq!(renamed.replica_id, Some(first_replica));
        let former = store
            .resolve_selection(&SelectionRequest {
                profile: Some("Shared".to_owned()),
                ..SelectionRequest::default()
            })
            .unwrap();
        assert_eq!(former.replica_id, Some(second_replica));
        let exact_id = store
            .resolve_selection(&SelectionRequest {
                profile: Some(first_replica.to_string()),
                ..SelectionRequest::default()
            })
            .unwrap();
        assert_eq!(exact_id.replica_id, Some(first_replica));

        let second_profile = report
            .replicas
            .iter()
            .find(|replica| replica.id == second_replica)
            .unwrap()
            .effective_profile_id;
        store
            .set_profile_alias(&second_profile.to_string(), Some("Renamed"))
            .unwrap();
        let registry_before = fs::read(temporary.path().join("app/profiles.json")).unwrap();
        assert!(matches!(
            store.resolve_selection(&SelectionRequest {
                profile: Some("Renamed".to_owned()),
                ..SelectionRequest::default()
            }),
            Err(ProfileError::SelectionAmbiguous(_))
        ));
        assert_eq!(
            fs::read(temporary.path().join("app/profiles.json")).unwrap(),
            registry_before
        );
        store
            .set_profile_alias(&second_profile.to_string(), None)
            .unwrap();
        let registry_before = fs::read(temporary.path().join("app/profiles.json")).unwrap();

        write_named_save(&first_account.join("save2.hg"), 303, "Renamed");
        let observations = store.current_replica_observations().unwrap();
        let first_observation = observations
            .iter()
            .find(|observation| observation.replica_id == first_replica)
            .unwrap();
        assert_eq!(first_observation.state, "conflict");
        assert_eq!(first_observation.in_game_name.as_deref(), Some("Renamed"));
        assert!(matches!(
            store.resolve_selection(&SelectionRequest {
                profile: Some("Renamed".to_owned()),
                ..SelectionRequest::default()
            }),
            Err(ProfileError::Selection(_))
        ));
        assert_eq!(
            fs::read(temporary.path().join("app/profiles.json")).unwrap(),
            registry_before
        );
    }

    #[test]
    fn test_lost_duplicate_name_resolves_only_the_remaining_current_replica() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        let first_account = root.join("AccountOne");
        let second_account = root.join("AccountTwo");
        fs::create_dir_all(&first_account).unwrap();
        fs::create_dir_all(&second_account).unwrap();
        write_named_save(&first_account.join("save.hg"), 101, "Twin name");
        write_named_save(&second_account.join("save.hg"), 202, "Twin name");
        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();
        store.register(&root).unwrap();
        let report = store.list().unwrap();
        let remaining = report
            .replicas
            .iter()
            .find(|replica| {
                !replica.retired
                    && report.accounts.iter().any(|account| {
                        account.id == replica.account_id && account.relative_path == "AccountTwo"
                    })
            })
            .unwrap()
            .id;
        fs::remove_file(first_account.join("save.hg")).unwrap();
        let registry_before = fs::read(temporary.path().join("app/profiles.json")).unwrap();

        let selected = store
            .resolve_selection(&SelectionRequest {
                profile: Some("Twin name".to_owned()),
                ..SelectionRequest::default()
            })
            .unwrap();

        assert_eq!(selected.replica_id, Some(remaining));
        assert_eq!(
            fs::read(temporary.path().join("app/profiles.json")).unwrap(),
            registry_before
        );
    }

    #[test]
    fn test_legacy_receipt_ignores_unchanged_unavailable_path_after_deliberate_use() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        let first = root.join("DefaultUser");
        let second = root.join("st_100");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        let legacy_path = first.join("save.hg");
        let preferred_path = second.join("save.hg");
        write_save(&legacy_path, 101);
        write_save(&preferred_path, 202);

        let store = RegistryStore::new(Some(temporary.path().join("app"))).unwrap();
        store.register(&root).unwrap();
        let settings = LegacySaveSettings {
            file: Some(legacy_path.to_string_lossy().into_owned()),
            ..LegacySaveSettings::default()
        };
        let first_resolution = store
            .resolve_legacy_selection(&settings, || Ok(Some(legacy_path.clone())))
            .unwrap()
            .unwrap();
        assert_eq!(
            first_resolution.path,
            fs::canonicalize(&legacy_path).unwrap()
        );

        let report = store.list().unwrap();
        let second_account_id = report
            .accounts
            .iter()
            .find(|account| account.relative_path == "st_100")
            .unwrap()
            .id;
        let second_profile_id = report
            .replicas
            .iter()
            .find(|replica| replica.account_id == second_account_id && !replica.retired)
            .unwrap()
            .effective_profile_id;
        let selected = store
            .use_selection(&second_profile_id.to_string(), None)
            .unwrap();
        assert_eq!(selected.path, fs::canonicalize(&preferred_path).unwrap());
        fs::remove_file(&legacy_path).unwrap();

        let reopened = store
            .resolve_legacy_selection(&settings, || {
                panic!("unchanged receipt must not resolve the old path")
            })
            .unwrap()
            .unwrap();
        assert_eq!(reopened.path, fs::canonicalize(&preferred_path).unwrap());
        assert_eq!(reopened.origin, SelectionOrigin::Remembered);
    }
}
