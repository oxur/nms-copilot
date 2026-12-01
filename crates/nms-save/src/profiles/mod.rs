//! Durable local roots, replicas, profiles, aliases, and explicit links.
//!
//! The registry records observations without inferring identity from names,
//! slots, accounts, timestamps, or a native key shared across locations.

pub mod selection;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::num::NonZeroU64;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize, de};
use tempfile::NamedTempFile;
use thiserror::Error;
use uuid::Uuid;

use crate::inventory::{
    FileStatus, InventoryAccountScan, InventorySave, PhysicalSave,
    RootStatus as InventoryRootStatus, scan_inventory_with_accounts,
};
use crate::profile_identity::{
    NativeSaveEncoding, NativeSaveEvidence, NativeSaveIdentityStatus, NativeSaveKey,
};

const SCHEMA_VERSION: u32 = 1;
const MAX_REGISTRY_BYTES: usize = 16 * 1024 * 1024;

macro_rules! id_type {
    ($name:ident, $kind:literal) => {
        /// Opaque typed UUID-v4 identifier.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        impl $name {
            fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Parse the exact lowercase hyphenated UUID-v4 CLI/registry form.
            pub fn parse(value: &str) -> Result<Self, ProfileError> {
                let uuid = Uuid::parse_str(value).map_err(|_| ProfileError::InvalidId($kind))?;
                if uuid.get_version_num() != 4 || uuid.hyphenated().to_string() != value {
                    return Err(ProfileError::InvalidId($kind));
                }
                Ok(Self(uuid))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0.hyphenated().to_string())
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, concat!($kind, "Id("))?;
                fmt::Display::fmt(self, formatter)?;
                formatter.write_str(")")
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_str(&self.to_string())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::parse(&value).map_err(de::Error::custom)
            }
        }
    };
}

id_type!(RootId, "root");
id_type!(AccountId, "account");
id_type!(ReplicaId, "replica");
id_type!(ProfileId, "profile");

/// Recoverable profile-registry, validation, and mutation failures.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ProfileError {
    /// A path or registry operation failed. The display deliberately omits
    /// raw user-controlled paths and filesystem error strings.
    #[error("{operation} failed ({kind})")]
    Io {
        operation: &'static str,
        kind: io::ErrorKind,
        #[source]
        source: io::Error,
    },
    /// Another process owns the stable registry lock.
    #[error("profile registry is busy; retry after the other command finishes")]
    Busy,
    /// The default application directory could not be resolved.
    #[error("could not resolve the default application directory")]
    AppDirectoryUnavailable,
    /// Root does not exist or cannot be canonicalized.
    #[error("save root is unavailable")]
    RootUnavailable,
    /// Root is not a directory.
    #[error("save root is not a directory")]
    RootNotDirectory,
    /// Canonical root cannot be represented as UTF-8.
    #[error("save root path is not valid UTF-8")]
    NonUtf8Root,
    /// Root enumeration failed and yielded no registrable scan.
    #[error("save root could not be enumerated")]
    RootScanFailed,
    /// Registry data exceeds the bounded input size.
    #[error("profile registry exceeds the 16 MiB input limit")]
    RegistryTooLarge,
    /// Registry file is not a regular file.
    #[error("profile registry path is not a regular file")]
    RegistryFileType,
    /// Registry content is invalid or violates a schema-v1 invariant.
    #[error("profile registry is corrupt or fails validation ({0})")]
    Corrupt(&'static str),
    /// Registry version is not supported by this executable.
    #[error("profile registry schema version {0} is unsupported")]
    UnsupportedVersion(u64),
    /// Supplied ID is not an exact lowercase UUID-v4 of the required kind.
    #[error("invalid {0} ID; expected a lowercase hyphenated UUID-v4")]
    InvalidId(&'static str),
    /// Target ID was not found in the required entity collection.
    #[error("{0} ID was not found")]
    NotFound(&'static str),
    /// Mutations require a non-retired live replica.
    #[error("replica is retired and cannot be changed")]
    RetiredReplica,
    /// A link target must have a non-retired effective member.
    #[error("target profile has no live replicas")]
    EmptyLinkTarget,
    /// Alias is outside the permitted normalized label shape.
    #[error("alias must be 1 to 120 trimmed Unicode characters without controls")]
    InvalidAlias,
    /// A mutation's input scan was not suitable for root registration.
    #[error("save root did not produce a complete or partial inventory")]
    InvalidRegistrationScan,
    /// Replacement failed before the new registry was committed.
    #[error("could not atomically replace profile registry")]
    ReplaceFailed(#[source] io::Error),
    /// Replace committed, but syncing the parent directory failed afterward.
    #[error("profile registry was committed, but directory durability sync failed")]
    CommittedDirectorySyncFailed(#[source] io::Error),
    /// Serialization failed without replacing the prior registry.
    #[error("could not serialize profile registry")]
    Serialize(#[source] serde_json::Error),
    /// A selector did not resolve to an available, currently corroborated save.
    #[error("save selection failed: {0}")]
    Selection(String),
    /// No deliberate choice exists and the available domain has multiple candidates.
    #[error("save selection is ambiguous: {0}")]
    SelectionAmbiguous(String),
    /// No deliberate choice exists and no usable candidate was found.
    #[error("save selection required: {0}")]
    SelectionRequired(String),
}

fn io_error(operation: &'static str, source: io::Error) -> ProfileError {
    ProfileError::Io {
        operation,
        kind: source.kind(),
        source,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RootAvailability {
    Current,
    Partial,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ObservationStatus {
    Current,
    Provisional,
    Conflict,
    Unverified,
    Unavailable,
    Unresolved,
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AssociationChoice {
    Home,
    Linked,
    Separated,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum StoredNativeEvidence {
    Missing,
    Invalid,
    Zero,
    Known {
        value: NonZeroU64,
        representation: String,
        encoding: NativeSaveEncoding,
    },
}

impl fmt::Debug for StoredNativeEvidence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Known { .. } => formatter.write_str("Known(<redacted>)"),
            Self::Missing => formatter.write_str("Missing"),
            Self::Invalid => formatter.write_str("Invalid"),
            Self::Zero => formatter.write_str("Zero"),
        }
    }
}

impl StoredNativeEvidence {
    fn from_evidence(evidence: &NativeSaveEvidence) -> Self {
        match evidence.status() {
            NativeSaveIdentityStatus::Missing => Self::Missing,
            NativeSaveIdentityStatus::Invalid => Self::Invalid,
            NativeSaveIdentityStatus::Zero => Self::Zero,
            NativeSaveIdentityStatus::Known => {
                let Some(key) = evidence.key() else {
                    return Self::Invalid;
                };
                Self::Known {
                    value: key.value(),
                    representation: key.representation().to_owned(),
                    encoding: key.encoding(),
                }
            }
        }
    }

    fn value(&self) -> Option<NonZeroU64> {
        match self {
            Self::Known { value, .. } => Some(*value),
            _ => None,
        }
    }

    fn valid(&self) -> bool {
        let Self::Known {
            value,
            representation,
            encoding,
        } = self
        else {
            return true;
        };
        let parsed = match encoding {
            NativeSaveEncoding::JsonUnsignedInteger => representation
                .parse::<u64>()
                .ok()
                .filter(|_| representation.bytes().all(|byte| byte.is_ascii_digit())),
            NativeSaveEncoding::DecimalString => representation.parse::<u64>().ok().filter(|_| {
                (1..=20).contains(&representation.len())
                    && representation.bytes().all(|byte| byte.is_ascii_digit())
            }),
            NativeSaveEncoding::HexString => representation
                .strip_prefix("0x")
                .or_else(|| representation.strip_prefix("0X"))
                .filter(|digits| {
                    (1..=16).contains(&digits.len())
                        && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
                .and_then(|digits| u64::from_str_radix(digits, 16).ok()),
        };
        parsed == Some(value.get())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredNativeSlot {
    manual: Option<StoredNativeEvidence>,
    auto: Option<StoredNativeEvidence>,
    manual_file_status: Option<String>,
    auto_file_status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RootRecord {
    id: RootId,
    canonical_path: String,
    status: RootAvailability,
    diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AccountRecord {
    id: AccountId,
    root_id: RootId,
    relative_path: String,
    alias: Option<String>,
    status: ObservationStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ReplicaRecord {
    id: ReplicaId,
    account_id: AccountId,
    slot: u8,
    home_profile_id: ProfileId,
    effective_profile_id: ProfileId,
    association: AssociationChoice,
    retired: bool,
    status: ObservationStatus,
    /// True only while a profile without a known native key has uninterrupted
    /// readable provisional observations. Once false, unknown reads cannot
    /// repair the gap; decisive evidence creates a new incarnation.
    promotion_eligible: bool,
    decisive_key: Option<StoredNativeEvidence>,
    native: StoredNativeSlot,
    last_display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ProfileRecord {
    id: ProfileId,
    alias: Option<String>,
    display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SlotRecord {
    account_id: AccountId,
    slot: u8,
    replica_id: Option<ReplicaId>,
    status: ObservationStatus,
    native: StoredNativeSlot,
    last_display_name: Option<String>,
    diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ProfileRegistry {
    schema_version: u32,
    roots: Vec<RootRecord>,
    accounts: Vec<AccountRecord>,
    replicas: Vec<ReplicaRecord>,
    profiles: Vec<ProfileRecord>,
    slots: Vec<SlotRecord>,
    #[serde(default)]
    selection: Option<StoredSelection>,
    #[serde(default)]
    legacy_migration: Option<LegacyMigrationReceipt>,
}

/// Original save path keys from legacy configuration, before environment overlays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LegacySaveSettings {
    /// Historical `save.path` value.
    pub path: Option<String>,
    /// Scoped `save.dir` value.
    pub dir: Option<String>,
    /// Explicit `save.file` value.
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct LegacyMigrationReceipt {
    settings: LegacySaveSettings,
    resolved_path: String,
    selection: StoredSelection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredSelection {
    Replica { replica_id: ReplicaId },
    ExactPath { path: String },
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            roots: Vec::new(),
            accounts: Vec::new(),
            replicas: Vec::new(),
            profiles: Vec::new(),
            slots: Vec::new(),
            selection: None,
            legacy_migration: None,
        }
    }
}

/// Path to the local profile registry and its stable lock file.
#[derive(Debug, Clone)]
pub struct RegistryStore {
    app_dir: PathBuf,
}

/// Inputs for an exact registered account/profile save selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SelectionRequest {
    /// Exact profile name, alias, profile ID, or replica ID.
    pub profile: Option<String>,
    /// Exact account alias or account ID.
    pub account: Option<String>,
    /// One-based NMS slot number.
    pub slot: Option<u8>,
}

/// A currently resolved physical save and its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSelection {
    /// Exact physical file to parse.
    pub path: PathBuf,
    /// Safe friendly label for diagnostics and startup status.
    pub display_label: String,
    /// Checked in-game active-context token when available.
    pub active_context: Option<String>,
    /// How the selection was obtained.
    pub origin: SelectionOrigin,
    /// Stable physical replica identity when registered.
    pub replica_id: Option<ReplicaId>,
    /// One-based conventional account slot when known.
    pub slot: Option<u8>,
    /// Physical observation to compare if a chooser commits this displayed item.
    pub observation: Option<SelectionObservation>,
    /// Warning when the new registry was atomically replaced but its directory
    /// durability sync failed.
    pub durability_warning: Option<&'static str>,
}

/// Privacy-safe result of a fresh bounded observation of one registered replica.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentReplicaObservation {
    /// Stable registered replica identity.
    pub replica_id: ReplicaId,
    /// Name read from the current checked save, when readable.
    pub in_game_name: Option<String>,
    /// Checked active-context token from the same slot observation.
    pub game_context: Option<String>,
    /// Current safe state: `available`, `conflict`, or `unavailable`.
    pub state: &'static str,
}

/// Minimal physical snapshot attached to a displayed selection candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionObservation {
    path: PathBuf,
    length: u64,
    modified: Option<std::time::SystemTime>,
    replica_id: Option<ReplicaId>,
    native_value: Option<NonZeroU64>,
}

impl ResolvedSelection {
    /// Return normalized native identity evidence when the checked physical
    /// observation supplied a known nonzero key.
    pub fn known_native_identity(&self) -> Option<crate::KnownNativeSaveIdentity> {
        self.observation
            .as_ref()?
            .native_value
            .map(crate::KnownNativeSaveIdentity::new)
    }

    /// Check whether a path's current basic stat observation matches the
    /// observation used when this registered selection was resolved.
    pub fn matches_file_observation(&self, path: &Path, metadata: &std::fs::Metadata) -> bool {
        self.observation.as_ref().is_some_and(|observation| {
            observation.path == path
                && observation.length == metadata.len()
                && observation.modified == metadata.modified().ok()
        })
    }

    /// Build explicit exact-path metadata without changing or validating the path.
    pub fn exact_path(path: PathBuf, origin: SelectionOrigin) -> Self {
        let observation = std::fs::metadata(&path)
            .ok()
            .map(|metadata| SelectionObservation {
                path: path.clone(),
                length: metadata.len(),
                modified: metadata.modified().ok(),
                replica_id: None,
                native_value: None,
            });
        Self {
            display_label: sanitize_display_text(
                path.file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("save"),
            ),
            active_context: None,
            path,
            origin,
            replica_id: None,
            slot: None,
            observation,
            durability_warning: None,
        }
    }
}

pub(super) fn sanitize_display_text(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect()
}

/// Provenance for a resolved save choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionOrigin {
    /// User explicitly identified a registered profile or account/slot.
    Explicit,
    /// Reopened the last deliberate selection.
    Remembered,
    /// Only one registered candidate was available.
    SoleCandidate,
    /// User provided an exact physical path.
    ExactPath,
}

impl fmt::Display for SelectionOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Explicit => "explicit selector",
            Self::Remembered => "remembered selection",
            Self::SoleCandidate => "sole available candidate",
            Self::ExactPath => "exact physical path",
        })
    }
}

/// Summary from registration or refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutationSummary {
    /// Number of registered roots.
    pub roots: usize,
    /// Number of current account directories.
    pub accounts: usize,
    /// Number of active profile replicas.
    pub replicas: usize,
    /// Number of unresolved or conflicting slot observations.
    pub ambiguous_slots: usize,
}

/// Schema-versioned, raw-key-free listing for CLI and machine consumers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfilesReport {
    /// Version of the JSON projection.
    pub schema_version: u32,
    /// Registered canonical save roots.
    pub roots: Vec<RootView>,
    /// Registered account directories.
    pub accounts: Vec<AccountView>,
    /// Current and retired physical replicas.
    pub replicas: Vec<ReplicaView>,
    /// Durable profile identities.
    pub profiles: Vec<ProfileView>,
    /// Unresolved and conflicting slot observations.
    pub slots: Vec<SlotView>,
    /// Equal-key cross-coordinate associations that require user choice.
    pub candidate_associations: Vec<CandidateAssociation>,
}

/// Public root projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RootView {
    pub id: RootId,
    pub canonical_path: String,
    pub status: String,
    pub diagnostic: Option<String>,
}

/// Public account projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountView {
    pub id: AccountId,
    pub root_id: RootId,
    pub relative_path: String,
    pub alias: Option<String>,
    pub status: String,
}

/// Public physical replica projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplicaView {
    pub id: ReplicaId,
    pub account_id: AccountId,
    pub slot: u8,
    pub home_profile_id: ProfileId,
    pub effective_profile_id: ProfileId,
    pub association: String,
    pub retired: bool,
    pub status: String,
    pub promotion_eligible: bool,
    pub display_name: String,
    pub in_game_name: String,
}

/// Public profile projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileView {
    pub id: ProfileId,
    pub alias: Option<String>,
    pub display_name: String,
    pub live_replica_ids: Vec<ReplicaId>,
}

/// Public slot projection; raw identity keys are intentionally omitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlotView {
    pub account_id: AccountId,
    pub slot: u8,
    pub replica_id: Option<ReplicaId>,
    pub status: String,
    pub manual_identity: Option<String>,
    pub auto_identity: Option<String>,
    pub manual_file_status: Option<String>,
    pub auto_file_status: Option<String>,
    pub display_name: Option<String>,
    pub diagnostic: Option<String>,
}

/// A possible association that must be confirmed by explicit user action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CandidateAssociation {
    pub first_replica_id: ReplicaId,
    pub first_profile_id: ProfileId,
    pub first_display_name: String,
    pub second_replica_id: ReplicaId,
    pub second_profile_id: ProfileId,
    pub second_display_name: String,
}

/// Registration result, including the stable root identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterResult {
    pub root_id: RootId,
    pub summary: MutationSummary,
}

impl RegistryStore {
    /// Open the user application directory or an explicit test/operator path.
    /// This constructor does not create the directory.
    pub fn new(app_dir: Option<PathBuf>) -> Result<Self, ProfileError> {
        let app_dir = match app_dir {
            Some(path) => path,
            None => dirs::home_dir()
                .ok_or(ProfileError::AppDirectoryUnavailable)?
                .join(".nms-copilot"),
        };
        Ok(Self { app_dir })
    }

    /// Register a canonicalizable account-container directory and scan it.
    /// Repeated canonical or symlink paths retain the original root ID.
    pub fn register(&self, path: &Path) -> Result<RegisterResult, ProfileError> {
        self.mutate(|registry| Self::register_in_registry(registry, path))
    }

    fn register_in_registry(
        registry: &mut ProfileRegistry,
        path: &Path,
    ) -> Result<RegisterResult, ProfileError> {
        let canonical = canonical_root(path)?;
        let canonical_text = canonical
            .to_str()
            .ok_or(ProfileError::NonUtf8Root)?
            .to_owned();
        let existing = registry
            .roots
            .iter()
            .find(|root| root.canonical_path == canonical_text)
            .map(|root| root.id);
        let root_id = existing.unwrap_or_else(RootId::new);
        if existing.is_none() {
            registry.roots.push(RootRecord {
                id: root_id,
                canonical_path: canonical_text.clone(),
                status: RootAvailability::Unavailable,
                diagnostic: None,
            });
        }
        let (report, accounts) =
            scan_inventory_with_accounts(std::slice::from_ref(&canonical), Default::default());
        if report.roots.first().is_none_or(|root| {
            !matches!(
                root.status,
                InventoryRootStatus::Complete | InventoryRootStatus::Partial
            )
        }) {
            return Err(ProfileError::RootScanFailed);
        }
        let outcome = apply_root_scan(registry, root_id, &canonical, &report, &accounts)?;
        Ok(RegisterResult {
            root_id,
            summary: outcome,
        })
    }

    /// Refresh all registered roots in persisted order in one locked mutation.
    pub fn refresh(&self) -> Result<MutationSummary, ProfileError> {
        self.mutate(|registry| {
            let roots = registry.roots.clone();
            for root in roots {
                let path = PathBuf::from(&root.canonical_path);
                let canonical = match canonical_root(&path) {
                    Ok(canonical) => canonical,
                    Err(_) => {
                        mark_root_unavailable(registry, root.id, "root_unavailable");
                        continue;
                    }
                };
                if canonical.to_str() != Some(root.canonical_path.as_str()) {
                    mark_root_unavailable(registry, root.id, "root_path_changed");
                    continue;
                }
                let (report, accounts) = scan_inventory_with_accounts(
                    std::slice::from_ref(&canonical),
                    Default::default(),
                );
                apply_root_scan(registry, root.id, &canonical, &report, &accounts)?;
            }
            Ok(summary(registry))
        })
    }

    /// Load the last atomically replaced registry and return its safe listing.
    /// A missing file is an empty registry and creates no directories.
    pub fn list(&self) -> Result<ProfilesReport, ProfileError> {
        let registry = load_registry(&self.app_dir)?;
        validate_registry(&registry)?;
        Ok(project_registry(&registry))
    }

    /// Resolve one-shot selectors without changing the registry.
    pub fn resolve_selection(
        &self,
        request: &SelectionRequest,
    ) -> Result<ResolvedSelection, ProfileError> {
        selection::resolve(self, request)
    }

    /// Deliberately select and remember one profile, replica, or exact path.
    pub fn use_selection(
        &self,
        selector: &str,
        exact_path: Option<&Path>,
    ) -> Result<ResolvedSelection, ProfileError> {
        selection::remember(self, selector, exact_path)
    }

    /// Commit a chooser item only if its displayed physical observation is unchanged.
    pub fn use_observed_selection(
        &self,
        observed: &ResolvedSelection,
    ) -> Result<ResolvedSelection, ProfileError> {
        selection::remember_observed(self, observed)
    }

    /// Apply a changed, deliberate legacy TOML save target and receipt atomically.
    pub fn resolve_legacy_selection(
        &self,
        settings: &LegacySaveSettings,
        resolve_target: impl FnOnce() -> Result<Option<PathBuf>, ProfileError>,
    ) -> Result<Option<ResolvedSelection>, ProfileError> {
        selection::resolve_legacy(self, settings, resolve_target)
    }

    /// Resolve the previously deliberate selection, validating its current occupant.
    pub fn remembered_selection(&self) -> Result<Option<ResolvedSelection>, ProfileError> {
        selection::remembered(self)
    }

    /// List currently readable exact choices for an interactive frontend.
    pub fn available_selections(&self) -> Result<Vec<ResolvedSelection>, ProfileError> {
        selection::available(self)
    }

    /// Recheck every registered physical replica without changing registry state.
    pub fn current_replica_observations(
        &self,
    ) -> Result<Vec<CurrentReplicaObservation>, ProfileError> {
        selection::observe_all(self)
    }

    /// Set or clear a profile alias by exact profile UUID.
    pub fn set_profile_alias(&self, id: &str, label: Option<&str>) -> Result<(), ProfileError> {
        let id = ProfileId::parse(id)?;
        let label = label.map(validate_alias).transpose()?;
        self.mutate(|registry| {
            let profile = registry
                .profiles
                .iter_mut()
                .find(|profile| profile.id == id)
                .ok_or(ProfileError::NotFound("profile"))?;
            profile.alias = label;
            Ok(())
        })
    }

    /// Set or clear an account alias by exact account UUID.
    pub fn set_account_alias(&self, id: &str, label: Option<&str>) -> Result<(), ProfileError> {
        let id = AccountId::parse(id)?;
        let label = label.map(validate_alias).transpose()?;
        self.mutate(|registry| {
            let account = registry
                .accounts
                .iter_mut()
                .find(|account| account.id == id)
                .ok_or(ProfileError::NotFound("account"))?;
            account.alias = label;
            Ok(())
        })
    }

    /// Link one live replica to a profile having a live effective member.
    pub fn link(&self, replica_id: &str, profile_id: &str) -> Result<(), ProfileError> {
        let replica_id = ReplicaId::parse(replica_id)?;
        let profile_id = ProfileId::parse(profile_id)?;
        self.mutate(|registry| {
            let target_exists = registry
                .profiles
                .iter()
                .any(|profile| profile.id == profile_id);
            if !target_exists {
                return Err(ProfileError::NotFound("profile"));
            }
            let replica_index = registry
                .replicas
                .iter()
                .position(|replica| replica.id == replica_id)
                .ok_or(ProfileError::NotFound("replica"))?;
            if registry.replicas[replica_index].retired {
                return Err(ProfileError::RetiredReplica);
            }
            if !registry
                .replicas
                .iter()
                .any(|replica| !replica.retired && replica.effective_profile_id == profile_id)
            {
                return Err(ProfileError::EmptyLinkTarget);
            }
            let replica = &mut registry.replicas[replica_index];
            replica.effective_profile_id = profile_id;
            replica.association = AssociationChoice::Linked;
            Ok(())
        })
    }

    /// Restore one live replica to its immutable home profile and suppress
    /// candidates until the user explicitly links it again.
    pub fn separate(&self, replica_id: &str) -> Result<(), ProfileError> {
        let replica_id = ReplicaId::parse(replica_id)?;
        self.mutate(|registry| {
            let replica = registry
                .replicas
                .iter_mut()
                .find(|replica| replica.id == replica_id)
                .ok_or(ProfileError::NotFound("replica"))?;
            if replica.retired {
                return Err(ProfileError::RetiredReplica);
            }
            replica.effective_profile_id = replica.home_profile_id;
            replica.association = AssociationChoice::Separated;
            Ok(())
        })
    }

    fn mutate<R>(
        &self,
        operation: impl FnOnce(&mut ProfileRegistry) -> Result<R, ProfileError>,
    ) -> Result<R, ProfileError> {
        self.mutate_with_writer(operation, write_registry_atomic, false)
            .map(|(result, _)| result)
    }

    fn mutate_with_durability<R>(
        &self,
        operation: impl FnOnce(&mut ProfileRegistry) -> Result<R, ProfileError>,
    ) -> Result<(R, Option<&'static str>), ProfileError> {
        self.mutate_with_writer(operation, write_registry_atomic, true)
    }

    fn mutate_with_writer<R>(
        &self,
        operation: impl FnOnce(&mut ProfileRegistry) -> Result<R, ProfileError>,
        write: impl FnOnce(&Path, &ProfileRegistry) -> Result<(), ProfileError>,
        report_committed_sync_warning: bool,
    ) -> Result<(R, Option<&'static str>), ProfileError> {
        fs::create_dir_all(&self.app_dir)
            .map_err(|error| io_error("create application directory", error))?;
        let lock_path = self.app_dir.join("profiles.lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|error| io_error("open profile registry lock", error))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Err(ProfileError::Busy),
            Err(error) => return Err(io_error("lock profile registry", error.into())),
        }
        let mut registry = load_registry(&self.app_dir)?;
        validate_registry(&registry)?;
        let before = registry.clone();
        let result = operation(&mut registry)?;
        validate_registry(&registry)?;
        let warning = if registry != before {
            match write(&self.app_dir, &registry) {
                Ok(()) => None,
                Err(ProfileError::CommittedDirectorySyncFailed(_))
                    if report_committed_sync_warning =>
                {
                    Some(COMMIT_SYNC_WARNING)
                }
                Err(error) => return Err(error),
            }
        } else {
            None
        };
        Ok((result, warning))
    }
}

const COMMIT_SYNC_WARNING: &str = "The selected save is active and visible, but the registry directory durability sync failed; it may not survive a sudden power loss.";

fn canonical_root(path: &Path) -> Result<PathBuf, ProfileError> {
    let canonical = fs::canonicalize(path).map_err(|_| ProfileError::RootUnavailable)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ProfileError::RootUnavailable)?;
    if !metadata.is_dir() {
        return Err(ProfileError::RootNotDirectory);
    }
    if canonical.to_str().is_none() {
        return Err(ProfileError::NonUtf8Root);
    }
    Ok(canonical)
}

fn load_registry(app_dir: &Path) -> Result<ProfileRegistry, ProfileError> {
    let path = app_dir.join("profiles.json");
    let file_type = match fs::symlink_metadata(&path) {
        Ok(metadata) => Some(metadata.file_type()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(io_error("inspect profile registry", error)),
    };
    let Some(file_type) = file_type else {
        return Ok(ProfileRegistry::default());
    };
    if !file_type.is_file() {
        return Err(ProfileError::RegistryFileType);
    }
    let mut file = File::open(&path).map_err(|error| io_error("read profile registry", error))?;
    let max_plus_one = u64::try_from(MAX_REGISTRY_BYTES)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(max_plus_one)
        .read_to_end(&mut bytes)
        .map_err(|error| io_error("read profile registry", error))?;
    if bytes.len() > MAX_REGISTRY_BYTES {
        return Err(ProfileError::RegistryTooLarge);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| ProfileError::Corrupt("invalid_json"))?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(ProfileError::Corrupt("missing_schema_version"))?;
    if version != u64::from(SCHEMA_VERSION) {
        return Err(ProfileError::UnsupportedVersion(version));
    }
    let registry: ProfileRegistry =
        serde_json::from_value(value).map_err(|_| ProfileError::Corrupt("invalid_fields"))?;
    validate_registry(&registry)?;
    Ok(registry)
}

fn write_registry_atomic(app_dir: &Path, registry: &ProfileRegistry) -> Result<(), ProfileError> {
    write_registry_atomic_with(app_dir, registry, || Ok(()))
}

fn write_registry_atomic_with(
    app_dir: &Path,
    registry: &ProfileRegistry,
    before_replace: impl FnOnce() -> io::Result<()>,
) -> Result<(), ProfileError> {
    write_registry_atomic_with_hooks(app_dir, registry, before_replace, sync_parent_directory)
}

fn write_registry_atomic_with_hooks(
    app_dir: &Path,
    registry: &ProfileRegistry,
    before_replace: impl FnOnce() -> io::Result<()>,
    sync_parent: impl FnOnce(&Path) -> Result<(), ProfileError>,
) -> Result<(), ProfileError> {
    let bytes = serde_json::to_vec_pretty(registry).map_err(ProfileError::Serialize)?;
    if bytes.len() > MAX_REGISTRY_BYTES {
        return Err(ProfileError::RegistryTooLarge);
    }
    let mut temporary = NamedTempFile::new_in(app_dir)
        .map_err(|error| io_error("create registry temporary file", error))?;
    temporary
        .write_all(&bytes)
        .map_err(|error| io_error("write registry temporary file", error))?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| io_error("sync registry temporary file", error))?;
    before_replace().map_err(ProfileError::ReplaceFailed)?;
    let data_path = app_dir.join("profiles.json");
    temporary
        .persist(&data_path)
        .map_err(|error| ProfileError::ReplaceFailed(error.error))?;
    sync_parent(app_dir)?;
    Ok(())
}

#[cfg(unix)]
fn sync_parent_directory(app_dir: &Path) -> Result<(), ProfileError> {
    File::open(app_dir)
        .and_then(|directory| directory.sync_all())
        .map_err(ProfileError::CommittedDirectorySyncFailed)
}

#[cfg(not(unix))]
fn sync_parent_directory(_app_dir: &Path) -> Result<(), ProfileError> {
    Ok(())
}

fn apply_root_scan(
    registry: &mut ProfileRegistry,
    root_id: RootId,
    canonical: &Path,
    report: &crate::inventory::InventoryReport,
    account_scans: &[InventoryAccountScan],
) -> Result<MutationSummary, ProfileError> {
    let canonical_text = canonical.to_str().ok_or(ProfileError::NonUtf8Root)?;
    let root_status = report.roots.first().map(|root| root.status);
    if !matches!(
        root_status,
        Some(InventoryRootStatus::Complete | InventoryRootStatus::Partial)
    ) {
        mark_root_unavailable(registry, root_id, "root_unavailable");
        return Ok(summary(registry));
    }
    let root = registry
        .roots
        .iter_mut()
        .find(|root| root.id == root_id)
        .ok_or(ProfileError::NotFound("root"))?;
    root.status = if root_status == Some(InventoryRootStatus::Partial) {
        RootAvailability::Partial
    } else {
        RootAvailability::Current
    };
    root.diagnostic = report
        .roots
        .first()
        .and_then(|root| root.diagnostics.first())
        .map(|diagnostic| diagnostic.code.clone());

    let mut scanned_accounts = HashMap::<String, (AccountId, bool)>::new();
    for scan in account_scans {
        let relative_path = account_relative_path(canonical, &scan.account_path)?;
        let existing = registry.accounts.iter().position(|account| {
            account.root_id == root_id && account.relative_path == relative_path
        });
        if !scan.has_save_files && existing.is_none() {
            // An empty immediate child is not positive evidence of an account.
            continue;
        }
        let account_id = if let Some(index) = existing {
            registry.accounts[index].status = if scan.complete {
                ObservationStatus::Current
            } else {
                ObservationStatus::Unverified
            };
            registry.accounts[index].id
        } else {
            let id = AccountId::new();
            registry.accounts.push(AccountRecord {
                id,
                root_id,
                relative_path: relative_path.clone(),
                alias: None,
                status: if scan.complete {
                    ObservationStatus::Current
                } else {
                    ObservationStatus::Unverified
                },
            });
            id
        };
        scanned_accounts.insert(relative_path, (account_id, scan.complete));
        if !scan.complete {
            mark_account_slots(registry, account_id, ObservationStatus::Unverified);
        }
    }

    let mut seen_slots = HashSet::<(AccountId, u8)>::new();
    for row in &report.saves {
        if row.root_canonical != canonical_text {
            continue;
        }
        let account_path = PathBuf::from(&row.account_path);
        let relative_path = account_relative_path(canonical, &account_path)?;
        let Some((account_id, account_complete)) = scanned_accounts.get(&relative_path).copied()
        else {
            continue;
        };
        if !account_complete {
            continue;
        }
        seen_slots.insert((account_id, row.slot));
        reconcile_row(registry, account_id, row);
    }

    let root_complete = root_status == Some(InventoryRootStatus::Complete);
    let root_account_ids: Vec<_> = registry
        .accounts
        .iter()
        .filter(|account| account.root_id == root_id)
        .map(|account| account.id)
        .collect();
    for account_id in root_account_ids {
        let is_scanned = scanned_accounts.values().any(|(id, _)| *id == account_id);
        let is_complete = scanned_accounts
            .values()
            .any(|(id, complete)| *id == account_id && *complete);
        if let Some(account) = registry
            .accounts
            .iter_mut()
            .find(|account| account.id == account_id)
            && !is_scanned
        {
            account.status = if root_complete {
                ObservationStatus::Unavailable
            } else {
                ObservationStatus::Unverified
            };
        }
        if !is_scanned {
            mark_account_slots(
                registry,
                account_id,
                if root_complete {
                    ObservationStatus::Unavailable
                } else {
                    ObservationStatus::Unverified
                },
            );
            continue;
        }
        if !is_complete {
            mark_account_slots(registry, account_id, ObservationStatus::Unverified);
            continue;
        }
        let mut known_slots: Vec<_> = registry
            .replicas
            .iter()
            .filter(|replica| !replica.retired && replica.account_id == account_id)
            .map(|replica| replica.slot)
            .chain(
                registry
                    .slots
                    .iter()
                    .filter(|record| record.account_id == account_id)
                    .map(|record| record.slot),
            )
            .collect();
        known_slots.sort_unstable();
        known_slots.dedup();
        for slot in known_slots {
            if !seen_slots.contains(&(account_id, slot)) {
                mark_slot(
                    registry,
                    account_id,
                    slot,
                    if root_complete {
                        ObservationStatus::Unavailable
                    } else {
                        ObservationStatus::Unverified
                    },
                );
            }
        }
    }
    Ok(summary(registry))
}

fn account_relative_path(root: &Path, account_path: &Path) -> Result<String, ProfileError> {
    let relative = account_path
        .strip_prefix(root)
        .map_err(|_| ProfileError::Corrupt("account_path_outside_root"))?;
    let mut components = relative.components();
    let Some(Component::Normal(folder)) = components.next() else {
        return Err(ProfileError::Corrupt("invalid_account_path"));
    };
    if components.next().is_some() {
        return Err(ProfileError::Corrupt("invalid_account_path"));
    }
    folder
        .to_str()
        .map(str::to_owned)
        .ok_or(ProfileError::Corrupt("non_utf8_account_path"))
}

fn mark_root_unavailable(registry: &mut ProfileRegistry, root_id: RootId, code: &str) {
    if let Some(root) = registry.roots.iter_mut().find(|root| root.id == root_id) {
        root.status = RootAvailability::Unavailable;
        root.diagnostic = Some(code.to_owned());
    }
    let account_ids: HashSet<_> = registry
        .accounts
        .iter_mut()
        .filter(|account| account.root_id == root_id)
        .map(|account| {
            account.status = ObservationStatus::Unavailable;
            account.id
        })
        .collect();
    for replica in registry
        .replicas
        .iter_mut()
        .filter(|replica| !replica.retired && account_ids.contains(&replica.account_id))
    {
        replica.status = ObservationStatus::Unavailable;
        replica.promotion_eligible = false;
    }
    for slot in registry
        .slots
        .iter_mut()
        .filter(|slot| account_ids.contains(&slot.account_id))
    {
        slot.status = ObservationStatus::Unavailable;
        slot.diagnostic = Some(code.to_owned());
    }
}

fn mark_account_slots(
    registry: &mut ProfileRegistry,
    account_id: AccountId,
    status: ObservationStatus,
) {
    let mut slots: Vec<_> = registry
        .replicas
        .iter_mut()
        .filter(|replica| !replica.retired && replica.account_id == account_id)
        .map(|replica| {
            replica.status = status;
            replica.promotion_eligible = false;
            replica.slot
        })
        .collect();
    slots.extend(
        registry
            .slots
            .iter()
            .filter(|record| record.account_id == account_id)
            .map(|record| record.slot),
    );
    slots.sort_unstable();
    slots.dedup();
    for slot in slots {
        mark_slot(registry, account_id, slot, status);
    }
}

fn mark_slot(
    registry: &mut ProfileRegistry,
    account_id: AccountId,
    slot_number: u8,
    status: ObservationStatus,
) {
    for replica in registry.replicas.iter_mut().filter(|replica| {
        !replica.retired && replica.account_id == account_id && replica.slot == slot_number
    }) {
        replica.status = status;
        replica.promotion_eligible = false;
    }
    if let Some(record) = registry
        .slots
        .iter_mut()
        .find(|record| record.account_id == account_id && record.slot == slot_number)
    {
        record.status = status;
        record.diagnostic = Some(
            match status {
                ObservationStatus::Unavailable => "slot_unavailable",
                _ => "slot_unverified",
            }
            .to_owned(),
        );
    } else {
        registry.slots.push(SlotRecord {
            account_id,
            slot: slot_number,
            replica_id: None,
            status,
            native: StoredNativeSlot {
                manual: None,
                auto: None,
                manual_file_status: None,
                auto_file_status: None,
            },
            last_display_name: None,
            diagnostic: Some(
                match status {
                    ObservationStatus::Unavailable => "slot_unavailable",
                    _ => "slot_unverified",
                }
                .to_owned(),
            ),
        });
    }
}

#[derive(Debug)]
struct ClassifiedSlot {
    status: ObservationStatus,
    decisive: Option<StoredNativeEvidence>,
    native: StoredNativeSlot,
    readable_name: Option<String>,
    readable: bool,
}

fn classify_row(row: &InventorySave) -> ClassifiedSlot {
    let manual = row.manual.as_ref();
    let auto = row.auto.as_ref();
    let native = StoredNativeSlot {
        manual: manual
            .and_then(|file| file.native_evidence.as_ref())
            .map(StoredNativeEvidence::from_evidence),
        auto: auto
            .and_then(|file| file.native_evidence.as_ref())
            .map(StoredNativeEvidence::from_evidence),
        manual_file_status: manual.map(|file| file_status_text(file.status)),
        auto_file_status: auto.map(|file| file_status_text(file.status)),
    };
    let manual_key = usable_key(manual);
    let auto_key = usable_key(auto);
    let both_present = manual.is_some() && auto.is_some();
    let manual_ready = is_readable(manual);
    let auto_ready = is_readable(auto);
    let readable = manual_ready || auto_ready;
    let preferred = match row.preferred_type {
        Some(crate::inventory::PhysicalType::Manual) => [manual, auto],
        Some(crate::inventory::PhysicalType::Auto) => [auto, manual],
        None => [manual, auto],
    };
    let readable_name = preferred
        .into_iter()
        .flatten()
        .filter(|file| file.status == FileStatus::MetadataReady)
        .filter_map(|file| file.metadata.as_ref())
        .map(|metadata| metadata.save_name.clone())
        .next();

    let (status, decisive) = if both_present
        && manual_ready
        && auto_ready
        && let (Some(manual_key), Some(auto_key)) = (manual_key, auto_key)
    {
        if manual_key.value() != auto_key.value() {
            (ObservationStatus::Conflict, None)
        } else {
            let decisive = manual
                .and_then(|file| file.native_evidence.as_ref())
                .map(StoredNativeEvidence::from_evidence);
            (ObservationStatus::Current, decisive)
        }
    } else if !both_present {
        let key = if manual.is_some() {
            manual_key
        } else {
            auto_key
        };
        if key.is_some() {
            let evidence = if manual.is_some() {
                manual.and_then(|file| file.native_evidence.as_ref())
            } else {
                auto.and_then(|file| file.native_evidence.as_ref())
            };
            (
                ObservationStatus::Current,
                evidence.map(StoredNativeEvidence::from_evidence),
            )
        } else if readable {
            (ObservationStatus::Provisional, None)
        } else {
            (ObservationStatus::Unresolved, None)
        }
    } else if readable {
        (ObservationStatus::Provisional, None)
    } else {
        (ObservationStatus::Unresolved, None)
    };
    ClassifiedSlot {
        status,
        decisive,
        native,
        readable_name,
        readable,
    }
}

fn is_readable(file: Option<&PhysicalSave>) -> bool {
    file.is_some_and(|file| file.status == FileStatus::MetadataReady && file.metadata.is_some())
}

fn usable_key(file: Option<&PhysicalSave>) -> Option<&NativeSaveKey> {
    file.filter(|file| file.status == FileStatus::MetadataReady)
        .and_then(|file| file.native_evidence.as_ref())
        .and_then(NativeSaveEvidence::key)
}

fn reconcile_row(registry: &mut ProfileRegistry, account_id: AccountId, row: &InventorySave) {
    let classified = classify_row(row);
    let slot_index = registry
        .slots
        .iter()
        .position(|slot| slot.account_id == account_id && slot.slot == row.slot);
    let active_index = registry.replicas.iter().position(|replica| {
        !replica.retired && replica.account_id == account_id && replica.slot == row.slot
    });
    let mut active_id = active_index.map(|index| registry.replicas[index].id);

    match active_index {
        None => {
            if matches!(classified.status, ObservationStatus::Current)
                || (classified.status == ObservationStatus::Provisional && classified.readable)
            {
                active_id = Some(create_replica(registry, account_id, row.slot, &classified));
            }
        }
        Some(index) => {
            let prior_key = registry.replicas[index].decisive_key.clone();
            match classified.status {
                ObservationStatus::Current => {
                    let Some(new_key) = classified.decisive.as_ref() else {
                        // A malformed internal scan result is treated as an
                        // uncertain observation and cannot mutate identity.
                        registry.replicas[index].status = ObservationStatus::Unverified;
                        registry.replicas[index].promotion_eligible = false;
                        return;
                    };
                    let same_known = match (&prior_key, new_key) {
                        (Some(old), StoredNativeEvidence::Known { value: new, .. }) => {
                            old.value() == Some(*new)
                        }
                        _ => false,
                    };
                    if prior_key.is_none()
                        && registry.replicas[index].promotion_eligible
                        && registry.replicas[index].status == ObservationStatus::Provisional
                    {
                        let replica = &mut registry.replicas[index];
                        replica.decisive_key = Some(new_key.clone());
                        replica.native = classified.native.clone();
                        replica.status = ObservationStatus::Current;
                        replica.promotion_eligible = false;
                        update_replica_name(registry, index, &classified);
                    } else if same_known {
                        let replica = &mut registry.replicas[index];
                        replica.native = classified.native.clone();
                        replica.status = ObservationStatus::Current;
                        update_replica_name(registry, index, &classified);
                    } else {
                        registry.replicas[index].retired = true;
                        registry.replicas[index].status = ObservationStatus::Retired;
                        registry.replicas[index].promotion_eligible = false;
                        active_id =
                            Some(create_replica(registry, account_id, row.slot, &classified));
                    }
                }
                ObservationStatus::Conflict => {
                    registry.replicas[index].status = ObservationStatus::Conflict;
                    registry.replicas[index].promotion_eligible = false;
                }
                ObservationStatus::Provisional => {
                    if prior_key.is_some() {
                        registry.replicas[index].status = ObservationStatus::Unverified;
                        registry.replicas[index].promotion_eligible = false;
                    } else if registry.replicas[index].promotion_eligible
                        && registry.replicas[index].status == ObservationStatus::Provisional
                        && classified.readable
                    {
                        registry.replicas[index].native = classified.native.clone();
                        update_replica_name(registry, index, &classified);
                    } else {
                        registry.replicas[index].status = ObservationStatus::Unverified;
                        registry.replicas[index].promotion_eligible = false;
                    }
                }
                _ => {
                    registry.replicas[index].status = ObservationStatus::Unverified;
                    registry.replicas[index].promotion_eligible = false;
                }
            }
        }
    }

    let status = if active_id.is_some() {
        registry
            .replicas
            .iter()
            .find(|replica| Some(replica.id) == active_id && !replica.retired)
            .map(|replica| replica.status)
            .unwrap_or(ObservationStatus::Unresolved)
    } else {
        classified.status
    };
    let last_name = active_id
        .and_then(|id| registry.replicas.iter().find(|replica| replica.id == id))
        .map(|replica| replica.last_display_name.clone())
        .or_else(|| {
            (status != ObservationStatus::Conflict)
                .then(|| classified.readable_name.clone())
                .flatten()
        });
    let slot = SlotRecord {
        account_id,
        slot: row.slot,
        replica_id: active_id,
        status,
        native: classified.native,
        last_display_name: last_name,
        diagnostic: (status == ObservationStatus::Conflict)
            .then(|| "native_identity_conflict".to_owned()),
    };
    if let Some(index) = slot_index {
        registry.slots[index] = slot;
    } else {
        registry.slots.push(slot);
    }
}

fn create_replica(
    registry: &mut ProfileRegistry,
    account_id: AccountId,
    slot: u8,
    classified: &ClassifiedSlot,
) -> ReplicaId {
    let replica_id = ReplicaId::new();
    let profile_id = ProfileId::new();
    let in_game_name = classified
        .readable_name
        .clone()
        .unwrap_or_else(|| format!("Unnamed save · slot {slot}"));
    let display_name = profile_fallback_name(&in_game_name, slot);
    registry.profiles.push(ProfileRecord {
        id: profile_id,
        alias: None,
        display_name: display_name.clone(),
    });
    registry.replicas.push(ReplicaRecord {
        id: replica_id,
        account_id,
        slot,
        home_profile_id: profile_id,
        effective_profile_id: profile_id,
        association: AssociationChoice::Home,
        retired: false,
        status: classified.status,
        promotion_eligible: classified.status == ObservationStatus::Provisional,
        decisive_key: classified.decisive.clone(),
        native: classified.native.clone(),
        last_display_name: in_game_name,
    });
    replica_id
}

fn update_replica_name(registry: &mut ProfileRegistry, index: usize, classified: &ClassifiedSlot) {
    if let Some(name) = &classified.readable_name {
        registry.replicas[index].last_display_name = name.clone();
        let home_profile_id = registry.replicas[index].home_profile_id;
        let display_name = profile_fallback_name(name, registry.replicas[index].slot);
        if let Some(profile) = registry
            .profiles
            .iter_mut()
            .find(|profile| profile.id == home_profile_id)
        {
            profile.display_name = display_name;
        }
    }
}

fn validate_alias(value: &str) -> Result<String, ProfileError> {
    let label = value.trim();
    let characters = label.chars().count();
    if !(1..=120).contains(&characters) || label.chars().any(char::is_control) {
        return Err(ProfileError::InvalidAlias);
    }
    Ok(label.to_owned())
}

fn stored_alias_is_valid(value: &str) -> bool {
    validate_alias(value).is_ok_and(|normalized| normalized == value)
}

fn profile_fallback_name(in_game_name: &str, slot: u8) -> String {
    if in_game_name.is_empty() {
        format!("Unnamed save · slot {slot}")
    } else {
        in_game_name.to_owned()
    }
}

fn validate_registry(registry: &ProfileRegistry) -> Result<(), ProfileError> {
    if registry.schema_version != SCHEMA_VERSION {
        return Err(ProfileError::UnsupportedVersion(u64::from(
            registry.schema_version,
        )));
    }
    let mut root_ids = HashSet::new();
    let mut root_paths = HashSet::new();
    for root in &registry.roots {
        if !root_ids.insert(root.id) || !root_paths.insert(&root.canonical_path) {
            return Err(ProfileError::Corrupt("duplicate_root"));
        }
        let path = Path::new(&root.canonical_path);
        if !path.is_absolute() || path.to_str().is_none() {
            return Err(ProfileError::Corrupt("invalid_root_path"));
        }
    }

    let mut account_ids = HashSet::new();
    let mut account_keys = HashSet::new();
    for account in &registry.accounts {
        if !account_ids.insert(account.id) || !root_ids.contains(&account.root_id) {
            return Err(ProfileError::Corrupt("account_reference_or_id"));
        }
        if !valid_relative_folder(&account.relative_path)
            || !account_keys.insert((account.root_id, &account.relative_path))
            || account
                .alias
                .as_deref()
                .is_some_and(|label| !stored_alias_is_valid(label))
        {
            return Err(ProfileError::Corrupt("account_fields"));
        }
    }

    let mut profile_ids = HashSet::new();
    for profile in &registry.profiles {
        if !profile_ids.insert(profile.id)
            || profile.display_name.is_empty()
            || profile
                .alias
                .as_deref()
                .is_some_and(|label| !stored_alias_is_valid(label))
        {
            return Err(ProfileError::Corrupt("profile_fields"));
        }
    }

    let mut replica_ids = HashSet::new();
    let mut home_profiles = HashSet::new();
    let mut active_slots = HashSet::new();
    for replica in &registry.replicas {
        if !replica_ids.insert(replica.id)
            || !account_ids.contains(&replica.account_id)
            || !profile_ids.contains(&replica.home_profile_id)
            || !profile_ids.contains(&replica.effective_profile_id)
            || !home_profiles.insert(replica.home_profile_id)
            || !(1..=15).contains(&replica.slot)
            || (replica.retired != (replica.status == ObservationStatus::Retired))
            || (!replica.retired && !active_slots.insert((replica.account_id, replica.slot)))
        {
            return Err(ProfileError::Corrupt("replica_reference_or_id"));
        }
        if matches!(
            replica.association,
            AssociationChoice::Home | AssociationChoice::Separated
        ) && replica.effective_profile_id != replica.home_profile_id
        {
            return Err(ProfileError::Corrupt("replica_home_relation"));
        }
        if replica
            .decisive_key
            .as_ref()
            .is_some_and(|key| !matches!(key, StoredNativeEvidence::Known { .. }) || !key.valid())
            || !stored_slot_valid(&replica.native)
        {
            return Err(ProfileError::Corrupt("replica_native_evidence"));
        }
    }
    for replica in registry
        .replicas
        .iter()
        .filter(|replica| !replica.retired && replica.association == AssociationChoice::Linked)
    {
        if !registry.replicas.iter().any(|member| {
            !member.retired && member.effective_profile_id == replica.effective_profile_id
        }) {
            return Err(ProfileError::Corrupt("empty_link_target"));
        }
    }

    let mut slots = HashSet::new();
    for slot in &registry.slots {
        if !account_ids.contains(&slot.account_id)
            || !(1..=15).contains(&slot.slot)
            || !slots.insert((slot.account_id, slot.slot))
            || slot.replica_id.is_some_and(|id| {
                !registry.replicas.iter().any(|replica| {
                    replica.id == id
                        && !replica.retired
                        && replica.account_id == slot.account_id
                        && replica.slot == slot.slot
                })
            })
            || !stored_slot_valid(&slot.native)
        {
            return Err(ProfileError::Corrupt("slot_reference_or_id"));
        }
    }
    if let Some(selection) = &registry.selection {
        match selection {
            StoredSelection::Replica { replica_id }
                if !registry
                    .replicas
                    .iter()
                    .any(|replica| replica.id == *replica_id) =>
            {
                return Err(ProfileError::Corrupt("selection_replica_reference"));
            }
            StoredSelection::ExactPath { path }
                if !Path::new(path).is_absolute() || Path::new(path).to_str().is_none() =>
            {
                return Err(ProfileError::Corrupt("selection_path"));
            }
            _ => {}
        }
    }
    if let Some(receipt) = &registry.legacy_migration {
        if !Path::new(&receipt.resolved_path).is_absolute()
            || Path::new(&receipt.resolved_path).to_str().is_none()
        {
            return Err(ProfileError::Corrupt("legacy_receipt_path"));
        }
        match &receipt.selection {
            StoredSelection::Replica { replica_id }
                if !registry
                    .replicas
                    .iter()
                    .any(|replica| replica.id == *replica_id) =>
            {
                return Err(ProfileError::Corrupt("legacy_receipt_replica_reference"));
            }
            StoredSelection::ExactPath { path }
                if !Path::new(path).is_absolute() || Path::new(path).to_str().is_none() =>
            {
                return Err(ProfileError::Corrupt("legacy_receipt_selection_path"));
            }
            _ => {}
        }
    }
    Ok(())
}

fn stored_slot_valid(slot: &StoredNativeSlot) -> bool {
    slot.manual.as_ref().is_none_or(StoredNativeEvidence::valid)
        && slot.auto.as_ref().is_none_or(StoredNativeEvidence::valid)
}

fn valid_relative_folder(path: &str) -> bool {
    if path.is_empty() || Path::new(path).is_absolute() {
        return false;
    }
    let mut components = Path::new(path).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn project_registry(registry: &ProfileRegistry) -> ProfilesReport {
    let roots = registry
        .roots
        .iter()
        .map(|root| RootView {
            id: root.id,
            canonical_path: root.canonical_path.clone(),
            status: status_text(root.status),
            diagnostic: root.diagnostic.clone(),
        })
        .collect();
    let accounts = registry
        .accounts
        .iter()
        .map(|account| AccountView {
            id: account.id,
            root_id: account.root_id,
            relative_path: account.relative_path.clone(),
            alias: account.alias.clone(),
            status: status_text(account.status),
        })
        .collect();
    let profiles = registry
        .profiles
        .iter()
        .map(|profile| ProfileView {
            id: profile.id,
            alias: profile.alias.clone(),
            display_name: profile
                .alias
                .clone()
                .unwrap_or_else(|| profile.display_name.clone()),
            live_replica_ids: registry
                .replicas
                .iter()
                .filter(|replica| !replica.retired && replica.effective_profile_id == profile.id)
                .map(|replica| replica.id)
                .collect(),
        })
        .collect();
    let replicas = registry
        .replicas
        .iter()
        .map(|replica| {
            let profile_name = registry
                .profiles
                .iter()
                .find(|profile| profile.id == replica.effective_profile_id)
                .map(|profile| profile.alias.as_deref().unwrap_or(&profile.display_name))
                .unwrap_or(&replica.last_display_name);
            ReplicaView {
                id: replica.id,
                account_id: replica.account_id,
                slot: replica.slot,
                home_profile_id: replica.home_profile_id,
                effective_profile_id: replica.effective_profile_id,
                association: status_text(replica.association),
                retired: replica.retired,
                status: status_text(replica.status),
                promotion_eligible: replica.promotion_eligible,
                display_name: profile_name.to_owned(),
                in_game_name: replica.last_display_name.clone(),
            }
        })
        .collect();
    let slots = registry
        .slots
        .iter()
        .map(|slot| SlotView {
            account_id: slot.account_id,
            slot: slot.slot,
            replica_id: slot.replica_id,
            status: status_text(slot.status),
            manual_identity: slot.native.manual.as_ref().map(native_status_text),
            auto_identity: slot.native.auto.as_ref().map(native_status_text),
            manual_file_status: slot.native.manual_file_status.clone(),
            auto_file_status: slot.native.auto_file_status.clone(),
            display_name: slot.last_display_name.clone(),
            diagnostic: slot.diagnostic.clone(),
        })
        .collect();
    ProfilesReport {
        schema_version: SCHEMA_VERSION,
        roots,
        accounts,
        replicas,
        profiles,
        slots,
        candidate_associations: candidate_associations(registry),
    }
}

fn candidate_associations(registry: &ProfileRegistry) -> Vec<CandidateAssociation> {
    let mut candidates = Vec::new();
    for first_index in 0..registry.replicas.len() {
        let first = &registry.replicas[first_index];
        if first.retired
            || first.status != ObservationStatus::Current
            || first.association == AssociationChoice::Separated
        {
            continue;
        }
        let Some(first_key) = first
            .decisive_key
            .as_ref()
            .and_then(StoredNativeEvidence::value)
        else {
            continue;
        };
        for second in registry.replicas.iter().skip(first_index + 1) {
            if second.retired
                || second.status != ObservationStatus::Current
                || second.association == AssociationChoice::Separated
                || second.effective_profile_id == first.effective_profile_id
                || second
                    .decisive_key
                    .as_ref()
                    .and_then(StoredNativeEvidence::value)
                    != Some(first_key)
            {
                continue;
            }
            let first_profile = registry
                .profiles
                .iter()
                .find(|p| p.id == first.effective_profile_id);
            let second_profile = registry
                .profiles
                .iter()
                .find(|p| p.id == second.effective_profile_id);
            candidates.push(CandidateAssociation {
                first_replica_id: first.id,
                first_profile_id: first.effective_profile_id,
                first_display_name: first_profile
                    .map(|p| p.alias.as_deref().unwrap_or(&p.display_name).to_owned())
                    .unwrap_or_else(|| first.last_display_name.clone()),
                second_replica_id: second.id,
                second_profile_id: second.effective_profile_id,
                second_display_name: second_profile
                    .map(|p| p.alias.as_deref().unwrap_or(&p.display_name).to_owned())
                    .unwrap_or_else(|| second.last_display_name.clone()),
            });
        }
    }
    candidates
}

fn native_status_text(evidence: &StoredNativeEvidence) -> String {
    match evidence {
        StoredNativeEvidence::Missing => "missing",
        StoredNativeEvidence::Invalid => "invalid",
        StoredNativeEvidence::Zero => "zero",
        StoredNativeEvidence::Known { .. } => "known",
    }
    .to_owned()
}

fn file_status_text(status: FileStatus) -> String {
    match status {
        FileStatus::MetadataReady => "metadata_ready",
        FileStatus::Unreadable => "unreadable",
        FileStatus::Invalid => "invalid",
        FileStatus::TooLarge => "too_large",
        FileStatus::Changing => "changing",
    }
    .to_owned()
}

fn status_text(value: impl fmt::Debug) -> String {
    format!("{value:?}").to_ascii_lowercase()
}

fn summary(registry: &ProfileRegistry) -> MutationSummary {
    MutationSummary {
        roots: registry.roots.len(),
        accounts: registry
            .accounts
            .iter()
            .filter(|account| account.status != ObservationStatus::Unavailable)
            .count(),
        replicas: registry
            .replicas
            .iter()
            .filter(|replica| !replica.retired)
            .count(),
        ambiguous_slots: registry
            .slots
            .iter()
            .filter(|slot| {
                matches!(
                    slot.status,
                    ObservationStatus::Conflict | ObservationStatus::Unresolved
                )
            })
            .count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{FileUpdated, PhysicalType, SaveMetadata};
    use tempfile::TempDir;

    fn evidence(value: serde_json::Value) -> NativeSaveEvidence {
        let common = serde_json::json!({"SaveUniversalId": value});
        NativeSaveEvidence::from_common_state(Some(&common))
    }

    fn physical(
        kind: PhysicalType,
        name: &str,
        identity: Option<NativeSaveEvidence>,
        status: FileStatus,
    ) -> PhysicalSave {
        PhysicalSave {
            path: format!(
                "/synthetic/{}",
                match kind {
                    PhysicalType::Manual => "save.hg",
                    PhysicalType::Auto => "save2.hg",
                }
            ),
            physical_type: kind,
            file_updated: Some(FileUpdated {
                seconds: 10,
                nanoseconds: 0,
            }),
            status,
            metadata: (status == FileStatus::MetadataReady).then(|| SaveMetadata {
                save_name: name.to_owned(),
                active_context: "Main".to_owned(),
                recorded_platform: "Synthetic".to_owned(),
            }),
            diagnostic: None,
            native_evidence: identity,
        }
    }

    fn row(
        slot_number: u8,
        manual: Option<PhysicalSave>,
        auto: Option<PhysicalSave>,
    ) -> InventorySave {
        let preferred_type = match (&manual, &auto) {
            (Some(manual), Some(auto)) => {
                let manual_time = manual
                    .file_updated
                    .map(|time| (time.seconds, time.nanoseconds));
                let auto_time = auto
                    .file_updated
                    .map(|time| (time.seconds, time.nanoseconds));
                Some(if manual_time >= auto_time {
                    PhysicalType::Manual
                } else {
                    PhysicalType::Auto
                })
            }
            (Some(_), None) => Some(PhysicalType::Manual),
            (None, Some(_)) => Some(PhysicalType::Auto),
            (None, None) => None,
        };
        let display_name = preferred_type
            .and_then(|kind| match kind {
                PhysicalType::Manual => manual.as_ref(),
                PhysicalType::Auto => auto.as_ref(),
            })
            .and_then(|file| file.metadata.as_ref())
            .map(|metadata| metadata.save_name.clone())
            .unwrap_or_else(|| format!("Unavailable save · slot {slot_number}"));
        InventorySave {
            root_input: "/synthetic".to_owned(),
            root_canonical: "/synthetic".to_owned(),
            account_name: "Test".to_owned(),
            account_label: "Local account 1".to_owned(),
            account_path: "/synthetic/Test".to_owned(),
            slot: slot_number,
            display_name,
            preferred_type,
            manual,
            auto,
        }
    }

    fn registry_with_account() -> (ProfileRegistry, AccountId) {
        let root_id = RootId::new();
        let account_id = AccountId::new();
        let mut registry = ProfileRegistry::default();
        registry.roots.push(RootRecord {
            id: root_id,
            canonical_path: "/synthetic".to_owned(),
            status: RootAvailability::Current,
            diagnostic: None,
        });
        registry.accounts.push(AccountRecord {
            id: account_id,
            root_id,
            relative_path: "Test".to_owned(),
            alias: None,
            status: ObservationStatus::Current,
        });
        (registry, account_id)
    }

    #[test]
    fn test_registry_list_missing_is_read_only_and_empty_roots_are_valid() {
        let temporary = TempDir::new().unwrap();
        let app_dir = temporary.path().join("not-created");
        let store = RegistryStore::new(Some(app_dir.clone())).unwrap();
        let empty = store.list().unwrap();
        assert!(empty.roots.is_empty());
        assert!(!app_dir.exists());

        let root = temporary.path().join("empty-root");
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("unrelated-empty-child")).unwrap();
        let registered = store.register(&root).unwrap();
        assert_eq!(registered.summary.roots, 1);
        assert_eq!(registered.summary.accounts, 0);
        assert!(store.list().unwrap().accounts.is_empty());
    }

    #[test]
    fn test_first_conflict_without_replica_becomes_unavailable_when_absent() {
        let (mut registry, account_id) = registry_with_account();
        let conflict = row(
            1,
            Some(physical(
                PhysicalType::Manual,
                "left",
                Some(evidence(serde_json::Value::String("10".to_owned()))),
                FileStatus::MetadataReady,
            )),
            Some(physical(
                PhysicalType::Auto,
                "right",
                Some(evidence(serde_json::Value::String("11".to_owned()))),
                FileStatus::MetadataReady,
            )),
        );
        reconcile_row(&mut registry, account_id, &conflict);
        assert!(registry.replicas.is_empty());
        assert_eq!(registry.slots[0].status, ObservationStatus::Conflict);
        mark_slot(&mut registry, account_id, 1, ObservationStatus::Unavailable);
        assert_eq!(registry.slots[0].status, ObservationStatus::Unavailable);
        assert!(registry.slots[0].replica_id.is_none());
    }

    #[test]
    fn test_partial_root_marks_all_unseen_slots_unverified_including_conflict_only() {
        let (mut registry, account_id) = registry_with_account();
        let known = row(
            1,
            Some(physical(
                PhysicalType::Manual,
                "known",
                Some(evidence(serde_json::Value::String("42".to_owned()))),
                FileStatus::MetadataReady,
            )),
            None,
        );
        reconcile_row(&mut registry, account_id, &known);
        let conflict = row(
            2,
            Some(physical(
                PhysicalType::Manual,
                "left",
                Some(evidence(serde_json::Value::String("43".to_owned()))),
                FileStatus::MetadataReady,
            )),
            Some(physical(
                PhysicalType::Auto,
                "right",
                Some(evidence(serde_json::Value::String("44".to_owned()))),
                FileStatus::MetadataReady,
            )),
        );
        reconcile_row(&mut registry, account_id, &conflict);
        assert_eq!(registry.slots[1].status, ObservationStatus::Conflict);
        assert!(registry.slots[1].replica_id.is_none());

        let report = crate::inventory::InventoryReport {
            schema_version: 1,
            roots: vec![crate::inventory::InventoryRoot {
                input_path: "/synthetic".to_owned(),
                canonical_path: Some("/synthetic".to_owned()),
                status: InventoryRootStatus::Partial,
                diagnostics: Vec::new(),
                duplicate_of: None,
            }],
            saves: Vec::new(),
        };
        let account_scans = [InventoryAccountScan {
            root_canonical: "/synthetic".to_owned(),
            account_name: "Test".to_owned(),
            account_path: PathBuf::from("/synthetic/Test"),
            has_save_files: true,
            complete: true,
        }];
        let root_id = registry.roots[0].id;
        apply_root_scan(
            &mut registry,
            root_id,
            Path::new("/synthetic"),
            &report,
            &account_scans,
        )
        .unwrap();
        assert_eq!(registry.replicas[0].status, ObservationStatus::Unverified);
        assert!(!registry.replicas[0].promotion_eligible);
        assert_eq!(registry.slots[0].status, ObservationStatus::Unverified);
        assert_eq!(registry.slots[1].status, ObservationStatus::Unverified);
        assert!(registry.slots[1].replica_id.is_none());
    }

    #[test]
    fn test_provisional_identity_does_not_heal_after_missing_unknown_gap() {
        let (mut registry, account_id) = registry_with_account();
        let provisional = row(
            1,
            Some(physical(
                PhysicalType::Manual,
                "first name",
                Some(evidence(serde_json::Value::Null)),
                FileStatus::MetadataReady,
            )),
            None,
        );
        reconcile_row(&mut registry, account_id, &provisional);
        let first_replica = registry.replicas[0].id;
        let first_profile = registry.replicas[0].home_profile_id;
        assert!(registry.replicas[0].promotion_eligible);

        mark_slot(&mut registry, account_id, 1, ObservationStatus::Unavailable);
        assert!(!registry.replicas[0].promotion_eligible);
        let unknown_again = row(
            1,
            Some(physical(
                PhysicalType::Manual,
                "renamed but unknown",
                Some(evidence(serde_json::Value::Null)),
                FileStatus::MetadataReady,
            )),
            None,
        );
        reconcile_row(&mut registry, account_id, &unknown_again);
        assert_eq!(registry.replicas[0].id, first_replica);
        assert_eq!(registry.replicas[0].status, ObservationStatus::Unverified);
        assert!(!registry.replicas[0].promotion_eligible);

        let decisive = row(
            1,
            Some(physical(
                PhysicalType::Manual,
                "decisive new save",
                Some(evidence(serde_json::Value::String("0x2a".to_owned()))),
                FileStatus::MetadataReady,
            )),
            None,
        );
        reconcile_row(&mut registry, account_id, &decisive);
        assert!(registry.replicas[0].retired);
        assert_ne!(registry.replicas[1].id, first_replica);
        assert_ne!(registry.replicas[1].home_profile_id, first_profile);
        assert_eq!(registry.replicas[1].status, ObservationStatus::Current);
    }

    #[test]
    fn test_empty_source_save_name_has_display_fallback_and_raw_empty_name() {
        let (mut registry, account_id) = registry_with_account();
        let empty_name = row(
            3,
            Some(physical(
                PhysicalType::Manual,
                "",
                Some(evidence(serde_json::Value::String("42".to_owned()))),
                FileStatus::MetadataReady,
            )),
            None,
        );
        reconcile_row(&mut registry, account_id, &empty_name);
        assert_eq!(registry.profiles[0].display_name, "Unnamed save · slot 3");
        assert_eq!(registry.replicas[0].last_display_name, "");
        validate_registry(&registry).unwrap();
        assert_eq!(project_registry(&registry).replicas[0].in_game_name, "");
    }

    #[test]
    fn test_candidate_associations_require_current_corrobated_observations() {
        let (mut registry, first_account) = registry_with_account();
        let second_root = RootId::new();
        let second_account = AccountId::new();
        registry.roots.push(RootRecord {
            id: second_root,
            canonical_path: "/synthetic-copy".to_owned(),
            status: RootAvailability::Current,
            diagnostic: None,
        });
        registry.accounts.push(AccountRecord {
            id: second_account,
            root_id: second_root,
            relative_path: "Test".to_owned(),
            alias: None,
            status: ObservationStatus::Current,
        });
        let known = || {
            row(
                1,
                Some(physical(
                    PhysicalType::Manual,
                    "same name",
                    Some(evidence(serde_json::Value::String("42".to_owned()))),
                    FileStatus::MetadataReady,
                )),
                None,
            )
        };
        reconcile_row(&mut registry, first_account, &known());
        let mut copied_row = known();
        copied_row.root_canonical = "/synthetic-copy".to_owned();
        reconcile_row(&mut registry, second_account, &copied_row);
        assert_eq!(candidate_associations(&registry).len(), 1);
        mark_slot(&mut registry, first_account, 1, ObservationStatus::Conflict);
        assert!(candidate_associations(&registry).is_empty());
    }

    #[test]
    fn test_registry_write_failure_before_replace_preserves_prior_bytes() {
        let app = TempDir::new().unwrap();
        let path = app.path().join("profiles.json");
        let prior = b"{\"schema_version\": 1, \"sentinel\": true}\n";
        fs::write(&path, prior).unwrap();
        let error = write_registry_atomic_with(app.path(), &ProfileRegistry::default(), || {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "injected"))
        })
        .unwrap_err();
        assert!(matches!(error, ProfileError::ReplaceFailed(_)));
        assert_eq!(fs::read(path).unwrap(), prior);
    }

    #[test]
    fn test_post_replace_directory_sync_failure_returns_visible_commit_warning() {
        let app = TempDir::new().unwrap();
        let store = RegistryStore::new(Some(app.path().to_path_buf())).unwrap();
        let (selection, warning) = store
            .mutate_with_writer(
                |registry| {
                    let selection = StoredSelection::ExactPath {
                        path: "/synthetic/save.hg".to_owned(),
                    };
                    registry.selection = Some(selection.clone());
                    Ok(selection)
                },
                |directory, registry| {
                    write_registry_atomic_with_hooks(
                        directory,
                        registry,
                        || Ok(()),
                        |_| {
                            Err(ProfileError::CommittedDirectorySyncFailed(io::Error::new(
                                io::ErrorKind::PermissionDenied,
                                "injected directory sync failure",
                            )))
                        },
                    )
                },
                true,
            )
            .unwrap();

        assert!(matches!(selection, StoredSelection::ExactPath { .. }));
        assert_eq!(warning, Some(COMMIT_SYNC_WARNING));
        let persisted = load_registry(app.path()).unwrap();
        assert_eq!(persisted.selection, Some(selection));
    }

    #[test]
    fn test_generic_mutation_preserves_committed_sync_failure_diagnostic() {
        let app = TempDir::new().unwrap();
        let store = RegistryStore::new(Some(app.path().to_path_buf())).unwrap();
        let error = store
            .mutate_with_writer(
                |registry| {
                    registry.selection = Some(StoredSelection::ExactPath {
                        path: "/synthetic/save.hg".to_owned(),
                    });
                    Ok(())
                },
                |directory, registry| {
                    write_registry_atomic_with_hooks(
                        directory,
                        registry,
                        || Ok(()),
                        |_| {
                            Err(ProfileError::CommittedDirectorySyncFailed(io::Error::new(
                                io::ErrorKind::PermissionDenied,
                                "injected directory sync failure",
                            )))
                        },
                    )
                },
                false,
            )
            .unwrap_err();

        assert!(matches!(
            error,
            ProfileError::CommittedDirectorySyncFailed(_)
        ));
        assert!(load_registry(app.path()).unwrap().selection.is_some());
    }

    #[test]
    fn test_registry_rejects_unsupported_version_without_rewriting_bytes() {
        let app = TempDir::new().unwrap();
        let path = app.path().join("profiles.json");
        let bytes = br#"{"schema_version":2}"#;
        fs::write(&path, bytes).unwrap();
        let error = RegistryStore::new(Some(app.path().to_path_buf()))
            .unwrap()
            .list()
            .unwrap_err();
        assert!(matches!(error, ProfileError::UnsupportedVersion(2)));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
