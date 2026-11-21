//! Bounded, read-only inventory of physical NMS save files.
//!
//! Results retain observations per physical file. Equal names, slots, and
//! platform tokens do not establish logical save identity.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::error::SaveError;
use crate::locate::{
    LocateError, SaveFile, SaveSlot, SaveType, group_into_slots, list_accounts, list_saves,
};
use crate::profile_identity::NativeSaveEvidence;
use crate::validated::parse_validated_save_bytes_bounded;

/// Default maximum raw input bytes per physical file (64 MiB).
pub const DEFAULT_MAX_RAW_BYTES: usize = 64 * 1024 * 1024;
/// Default maximum aggregate decoded bytes per physical file (256 MiB).
pub const DEFAULT_MAX_DECODED_BYTES: usize = 256 * 1024 * 1024;

/// Injectable byte limits for one inventory scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InventoryLimits {
    /// Maximum raw bytes read from each physical file.
    pub max_raw_bytes: usize,
    /// Maximum aggregate decoded bytes produced for each physical file.
    pub max_decoded_bytes: usize,
}

impl Default for InventoryLimits {
    fn default() -> Self {
        Self {
            max_raw_bytes: DEFAULT_MAX_RAW_BYTES,
            max_decoded_bytes: DEFAULT_MAX_DECODED_BYTES,
        }
    }
}

/// Complete inventory report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventoryReport {
    /// Version of the serialized inventory shape.
    pub schema_version: u8,
    /// Input roots in caller order, including duplicate and failed roots.
    pub roots: Vec<InventoryRoot>,
    /// Flat save rows in root, account, then numeric slot order.
    pub saves: Vec<InventorySave>,
}

impl InventoryReport {
    /// Number of distinct root scans that completed, including empty roots.
    #[must_use]
    pub fn completed_root_count(&self) -> usize {
        self.roots
            .iter()
            .filter(|root| matches!(root.status, RootStatus::Complete | RootStatus::Partial))
            .count()
    }
}

/// Result for one requested root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventoryRoot {
    /// Path as supplied by the caller, rendered lossily for JSON.
    pub input_path: String,
    /// Canonical path when the root could be resolved.
    pub canonical_path: Option<String>,
    /// Completion outcome.
    pub status: RootStatus,
    /// Root-level diagnostics, including account enumeration failures.
    pub diagnostics: Vec<InventoryDiagnostic>,
    /// Earlier input path with the same canonical root, for duplicates.
    pub duplicate_of: Option<String>,
}

/// Root scan outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RootStatus {
    /// Root was scanned without enumeration errors.
    Complete,
    /// Root scan completed but one or more accounts failed.
    Partial,
    /// Root could not be scanned.
    Failed,
    /// Input canonicalized to an earlier requested root.
    Duplicate,
}

/// One occupied account/slot observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventorySave {
    /// Original root input used for this scan.
    pub root_input: String,
    /// Canonical root path.
    pub root_canonical: String,
    /// Original account directory name.
    pub account_name: String,
    /// Deterministic scan-local label, not a persistent ID.
    pub account_label: String,
    /// Account directory path.
    pub account_path: String,
    /// Slot number in the account.
    pub slot: u8,
    /// Human-facing label from the preferred physical observation.
    pub display_name: String,
    /// Preferred physical type by mtime and manual tie preference.
    pub preferred_type: Option<PhysicalType>,
    /// Manual physical observation, or null when absent.
    pub manual: Option<PhysicalSave>,
    /// Auto physical observation, or null when absent.
    pub auto: Option<PhysicalSave>,
}

/// Manual or auto physical save kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicalType {
    /// Manual save.
    Manual,
    /// Automatic save.
    Auto,
}

impl From<SaveType> for PhysicalType {
    fn from(value: SaveType) -> Self {
        match value {
            SaveType::Manual => Self::Manual,
            SaveType::Auto => Self::Auto,
        }
    }
}

/// Metadata and status for one physical save file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhysicalSave {
    /// Physical file path.
    pub path: String,
    /// Physical type.
    #[serde(rename = "type")]
    pub physical_type: PhysicalType,
    /// File timestamp as Unix seconds/nanoseconds, or null if unknown.
    pub file_updated: Option<FileUpdated>,
    /// Read/parse result.
    pub status: FileStatus,
    /// Metadata extracted from the checked parser, when available.
    pub metadata: Option<SaveMetadata>,
    /// Stable diagnostic and bounded message, when unavailable.
    pub diagnostic: Option<InventoryDiagnostic>,
    /// Private identity evidence from the same checked bytes; omitted from
    /// inventory JSON and ordinary debugging output redacts its raw value.
    #[serde(skip)]
    pub(crate) native_evidence: Option<NativeSaveEvidence>,
}

/// File update time represented without losing subsecond precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FileUpdated {
    /// Whole seconds after Unix epoch.
    pub seconds: u64,
    /// Nanoseconds within the second.
    pub nanoseconds: u32,
}

/// Metadata fields retained by the inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SaveMetadata {
    /// In-game save name, including an empty source value.
    pub save_name: String,
    /// Active context token, preserved verbatim.
    pub active_context: String,
    /// Last-recorded platform token, not necessarily platform of origin.
    pub recorded_platform: String,
}

/// Physical file result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    /// Checked parsing succeeded and metadata is available.
    MetadataReady,
    /// The file could not be read.
    Unreadable,
    /// File bytes or typed save were invalid.
    Invalid,
    /// Raw or decoded byte limit was exceeded.
    TooLarge,
    /// Length or modification time changed during the bounded read.
    Changing,
}

/// Stable diagnostic code and user-facing explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventoryDiagnostic {
    /// Stable snake_case category suitable for programmatic handling.
    pub code: String,
    /// Human-readable explanation; never contains save payload bytes.
    pub message: String,
}

/// Scan account-container roots once each, in first-seen order.
///
/// Account and file discovery reuse the checked locator's directory and
/// filename rules. Files are read and parsed sequentially.
///
/// Root and file failures are retained in the report. Use
/// [`InventoryReport::completed_root_count`] to determine whether any root
/// completed.
pub fn scan_inventory(roots: &[PathBuf], limits: InventoryLimits) -> InventoryReport {
    scan_inventory_with_accounts(roots, limits).0
}

/// One account directory's enumeration outcome from the same root scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InventoryAccountScan {
    pub(crate) root_canonical: String,
    pub(crate) account_name: String,
    pub(crate) account_path: PathBuf,
    pub(crate) has_save_files: bool,
    pub(crate) complete: bool,
}

/// Scan inventory while retaining private account-directory outcomes for
/// registry reconciliation. The public inventory shape remains unchanged.
pub(crate) fn scan_inventory_with_accounts(
    roots: &[PathBuf],
    limits: InventoryLimits,
) -> (InventoryReport, Vec<InventoryAccountScan>) {
    let mut report = InventoryReport {
        schema_version: 1,
        roots: Vec::with_capacity(roots.len()),
        saves: Vec::new(),
    };
    let mut account_scans = Vec::new();
    let mut canonical_roots = Vec::<(PathBuf, String)>::new();
    let mut account_number = 0usize;

    for root in roots {
        let input_path = path_text(root);
        let canonical = match fs::canonicalize(root) {
            Ok(path) => path,
            Err(error) => {
                report.roots.push(InventoryRoot {
                    input_path,
                    canonical_path: None,
                    status: RootStatus::Failed,
                    diagnostics: vec![diagnostic(
                        "root_unavailable",
                        format!("root directory unavailable ({:?})", error.kind()),
                    )],
                    duplicate_of: None,
                });
                continue;
            }
        };
        let canonical_text = path_text(&canonical);
        if let Some((_, previous_input)) =
            canonical_roots.iter().find(|(path, _)| path == &canonical)
        {
            report.roots.push(InventoryRoot {
                input_path,
                canonical_path: Some(canonical_text),
                status: RootStatus::Duplicate,
                diagnostics: Vec::new(),
                duplicate_of: Some(previous_input.clone()),
            });
            continue;
        }
        canonical_roots.push((canonical.clone(), input_path.clone()));

        let root_index = report.roots.len();
        report.roots.push(InventoryRoot {
            input_path: input_path.clone(),
            canonical_path: Some(canonical_text.clone()),
            status: RootStatus::Complete,
            diagnostics: Vec::new(),
            duplicate_of: None,
        });

        let accounts = match list_accounts(&canonical) {
            Ok(accounts) => accounts,
            Err(LocateError::NoAccountDirs(_)) => continue,
            Err(error) => {
                report.roots[root_index].status = RootStatus::Failed;
                report.roots[root_index].diagnostics.push(diagnostic(
                    "account_enumeration_failed",
                    format!("account enumeration failed ({})", locate_code(&error)),
                ));
                continue;
            }
        };

        for account in accounts {
            account_number += 1;
            let account_label = format!("Local account {account_number}");
            let listed_saves = match list_saves(account.path()) {
                Ok(saves) => {
                    account_scans.push(InventoryAccountScan {
                        root_canonical: canonical_text.clone(),
                        account_name: account.name().to_owned(),
                        account_path: account.path().to_path_buf(),
                        has_save_files: true,
                        complete: true,
                    });
                    saves
                }
                Err(LocateError::NoSaveFiles(_)) => {
                    account_scans.push(InventoryAccountScan {
                        root_canonical: canonical_text.clone(),
                        account_name: account.name().to_owned(),
                        account_path: account.path().to_path_buf(),
                        has_save_files: false,
                        complete: true,
                    });
                    continue;
                }
                Err(_error) => {
                    account_scans.push(InventoryAccountScan {
                        root_canonical: canonical_text.clone(),
                        account_name: account.name().to_owned(),
                        account_path: account.path().to_path_buf(),
                        has_save_files: false,
                        complete: false,
                    });
                    let root_result = &mut report.roots[root_index];
                    root_result.status = RootStatus::Partial;
                    root_result.diagnostics.push(diagnostic(
                        "account_scan_failed",
                        "save-file enumeration failed for one account".to_owned(),
                    ));
                    continue;
                }
            };

            for slot in group_into_slots(&listed_saves) {
                report.saves.push(build_save_row(
                    root,
                    &canonical,
                    account.name(),
                    &account_label,
                    account.path(),
                    &slot,
                    limits,
                ));
            }
        }
    }

    (report, account_scans)
}

pub(crate) fn build_save_row(
    root_input: &Path,
    root_canonical: &Path,
    account_name: &str,
    account_label: &str,
    account_path: &Path,
    slot: &SaveSlot,
    limits: InventoryLimits,
) -> InventorySave {
    let manual = slot.manual().map(|file| inspect_file(file, limits));
    let auto = slot.auto().map(|file| inspect_file(file, limits));
    let preferred = slot.most_recent();
    let preferred_type = preferred.map(|file| file.save_type().into());
    let display_name = preferred
        .and_then(|file| match file.save_type() {
            SaveType::Manual => manual.as_ref(),
            SaveType::Auto => auto.as_ref(),
        })
        .and_then(|physical| {
            physical
                .metadata
                .as_ref()
                .map(|metadata| metadata.save_name.as_str())
        })
        .map(|name| {
            if name.is_empty() {
                format!("Unnamed save · slot {}", slot.slot())
            } else {
                name.to_owned()
            }
        })
        .unwrap_or_else(|| format!("Unavailable save · slot {}", slot.slot()));

    InventorySave {
        root_input: path_text(root_input),
        root_canonical: path_text(root_canonical),
        account_name: account_name.to_owned(),
        account_label: account_label.to_owned(),
        account_path: path_text(account_path),
        slot: slot.slot(),
        display_name,
        preferred_type,
        manual,
        auto,
    }
}

/// Inspect just one registered account/slot for current-selection validation.
/// The account directory must remain a direct, nonsymlink child of the
/// already-canonical registered root.
pub(crate) fn scan_registered_slot(
    canonical_root: &Path,
    account_folder: &str,
    slot_number: u8,
    limits: InventoryLimits,
) -> Result<Option<InventorySave>, LocateError> {
    let account_path = canonical_root.join(account_folder);
    if fs::canonicalize(&account_path).ok().as_deref() != Some(account_path.as_path())
        || !account_path.is_dir()
    {
        return Ok(None);
    }
    let saves = match list_saves(&account_path) {
        Ok(saves) => saves,
        Err(LocateError::NoSaveFiles(_)) => return Ok(None),
        Err(error) => return Err(error),
    };
    let Some(slot) = group_into_slots(&saves)
        .into_iter()
        .find(|slot| slot.slot() == slot_number)
    else {
        return Ok(None);
    };
    let account_name = account_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| LocateError::NoAccountDirs(account_path.clone()))?;
    Ok(Some(build_save_row(
        canonical_root,
        canonical_root,
        account_name,
        account_name,
        &account_path,
        &slot,
        limits,
    )))
}

fn inspect_file(file: &SaveFile, limits: InventoryLimits) -> PhysicalSave {
    let path = file.path();
    let mut opened = match File::open(path) {
        Ok(file) => file,
        Err(error) => {
            return failed_file(
                file,
                FileStatus::Unreadable,
                "file_unreadable",
                io_message(&error),
            );
        }
    };
    let initial = match opened.metadata() {
        Ok(metadata) => metadata,
        Err(error) => {
            return failed_file(
                file,
                FileStatus::Unreadable,
                "file_unreadable",
                io_message(&error),
            );
        }
    };
    if let Ok(opened_modified) = initial.modified()
        && opened_modified != file.modified()
    {
        return failed_file(
            file,
            FileStatus::Changing,
            "file_changed_during_read",
            "file modification time changed after it was enumerated".to_owned(),
        );
    }
    let mut raw = Vec::new();
    let read_limit = u64::try_from(limits.max_raw_bytes)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let read_result = opened.by_ref().take(read_limit).read_to_end(&mut raw);
    let after_read = opened.metadata();
    let final_path_metadata = fs::metadata(path);

    let changed_while_reading = match &after_read {
        Ok(after) => changed(&initial, after),
        Err(_) => true,
    };
    let path_replaced_or_missing = match &final_path_metadata {
        Ok(after) => changed(&initial, after),
        Err(_) => true,
    };
    if changed_while_reading || path_replaced_or_missing {
        return failed_file(
            file,
            FileStatus::Changing,
            "file_changed_during_read",
            "file length or modification time changed while it was read".to_owned(),
        );
    }
    if let Err(error) = read_result {
        return failed_file(
            file,
            FileStatus::Unreadable,
            "file_unreadable",
            io_message(&error),
        );
    }
    if raw.len() > limits.max_raw_bytes {
        return failed_file(
            file,
            FileStatus::TooLarge,
            "raw_size_limit_exceeded",
            format!("raw file exceeds {} bytes", limits.max_raw_bytes),
        );
    }
    match parse_validated_save_bytes_bounded(&raw, limits.max_decoded_bytes) {
        Ok(save) => PhysicalSave {
            path: path_text(path),
            physical_type: file.save_type().into(),
            file_updated: file_updated(&initial),
            status: FileStatus::MetadataReady,
            metadata: Some(SaveMetadata {
                save_name: save.root().common_state_data.save_name.clone(),
                active_context: save.root().active_context.clone(),
                recorded_platform: save.root().platform.clone(),
            }),
            diagnostic: None,
            native_evidence: Some(save.native_save_evidence().clone()),
        },
        Err(error) => {
            let (status, code, message) = match error {
                SaveError::DecodedLimitExceeded { .. } => (
                    FileStatus::TooLarge,
                    "decoded_size_limit_exceeded",
                    format!("decoded output exceeds {} bytes", limits.max_decoded_bytes),
                ),
                SaveError::Io(_) => (
                    FileStatus::Unreadable,
                    "file_unreadable",
                    "save file could not be read".to_owned(),
                ),
                SaveError::InvalidMagic { .. }
                | SaveError::DecompressionFailed { .. }
                | SaveError::UnexpectedEof { .. }
                | SaveError::ChunkTooLarge { .. } => (
                    FileStatus::Invalid,
                    "invalid_compressed_save",
                    "compressed save data is invalid".to_owned(),
                ),
                _ => (
                    FileStatus::Invalid,
                    "invalid_save",
                    "save could not be parsed or validated".to_owned(),
                ),
            };
            failed_file(file, status, code, message)
        }
    }
}

fn failed_file(file: &SaveFile, status: FileStatus, code: &str, message: String) -> PhysicalSave {
    PhysicalSave {
        path: path_text(file.path()),
        physical_type: file.save_type().into(),
        file_updated: file
            .modified()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|time| FileUpdated {
                seconds: time.as_secs(),
                nanoseconds: time.subsec_nanos(),
            }),
        status,
        metadata: None,
        diagnostic: Some(diagnostic(code, message)),
        native_evidence: None,
    }
}

fn changed(before: &fs::Metadata, after: &fs::Metadata) -> bool {
    before.len() != after.len() || before.modified().ok() != after.modified().ok()
}

fn file_updated(metadata: &fs::Metadata) -> Option<FileUpdated> {
    let elapsed = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(FileUpdated {
        seconds: elapsed.as_secs(),
        nanoseconds: elapsed.subsec_nanos(),
    })
}

fn diagnostic(code: &str, message: String) -> InventoryDiagnostic {
    const MAX_DIAGNOSTIC_CHARS: usize = 512;
    let safe_message = message
        .chars()
        .filter(|character| !character.is_control())
        .collect::<String>();
    let bounded_message = if safe_message.chars().count() > MAX_DIAGNOSTIC_CHARS {
        let mut message = safe_message
            .chars()
            .take(MAX_DIAGNOSTIC_CHARS)
            .collect::<String>();
        message.push('…');
        message
    } else {
        safe_message
    };
    InventoryDiagnostic {
        code: code.to_owned(),
        message: bounded_message,
    }
}

fn io_message(error: &std::io::Error) -> String {
    format!("file I/O failed ({:?})", error.kind())
}

fn locate_code(error: &LocateError) -> &'static str {
    match error {
        LocateError::NoHomeDir => "home_directory_unavailable",
        LocateError::SaveDirNotFound(_) => "root_not_found",
        LocateError::NoAccountDirs(_) => "no_account_directories",
        LocateError::NoSaveFiles(_) => "no_save_files",
        LocateError::UnsupportedPlatform => "unsupported_platform",
        LocateError::Io(error) => match error.kind() {
            std::io::ErrorKind::PermissionDenied => "permission_denied",
            std::io::ErrorKind::NotFound => "not_found",
            std::io::ErrorKind::NotADirectory => "not_a_directory",
            _ => "io_error",
        },
    }
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File, FileTimes};
    use std::time::Duration;
    use tempfile::TempDir;

    fn valid_json(name: &str, context: &str, platform: &str) -> Vec<u8> {
        let mut value: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/test/save56_minimal.json")).unwrap();
        value["CommonStateData"]["SaveName"] = serde_json::Value::String(name.to_owned());
        value["ActiveContext"] = serde_json::Value::String(context.to_owned());
        value["Platform"] = serde_json::Value::String(platform.to_owned());
        serde_json::to_vec(&value).unwrap()
    }

    fn write_save(account: &Path, filename: &str, json: &[u8], seconds: u64) {
        let path = account.join(filename);
        fs::write(&path, json).unwrap();
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
            .unwrap();
    }

    #[test]
    fn test_scan_inventory_extracts_metadata_and_keeps_roots_separate() {
        let first = TempDir::new().unwrap();
        let second = TempDir::new().unwrap();
        let first_account = first.path().join("DefaultUser");
        let second_account = second.path().join("DefaultUser");
        fs::create_dir(&first_account).unwrap();
        fs::create_dir(&second_account).unwrap();
        write_save(
            &first_account,
            "save.hg",
            &valid_json("main - Xbox", "Main", "XBX"),
            10,
        );
        write_save(
            &first_account,
            "save2.hg",
            &valid_json("main - Steam", "Expedition", "Steam"),
            20,
        );
        write_save(
            &second_account,
            "save.hg",
            &valid_json("main - Xbox", "Main", "XBX"),
            10,
        );

        let report = scan_inventory(
            &[first.path().to_path_buf(), second.path().to_path_buf()],
            InventoryLimits::default(),
        );
        assert_eq!(report.completed_root_count(), 2);
        assert_eq!(report.saves.len(), 2);
        assert_eq!(report.saves[0].display_name, "main - Steam");
        assert_eq!(
            report.saves[0].manual.as_ref().unwrap().status,
            FileStatus::MetadataReady
        );
        assert_eq!(
            report.saves[0]
                .manual
                .as_ref()
                .unwrap()
                .metadata
                .as_ref()
                .unwrap()
                .recorded_platform,
            "XBX"
        );
        assert_ne!(
            report.saves[0].root_canonical,
            report.saves[1].root_canonical
        );
    }

    #[test]
    fn test_scan_inventory_uses_manual_on_equal_mtime_and_newer_auto_otherwise() {
        let root = TempDir::new().unwrap();
        let account = root.path().join("DefaultUser");
        fs::create_dir(&account).unwrap();
        write_save(
            &account,
            "save.hg",
            &valid_json("Manual", "Main", "XBX"),
            10,
        );
        write_save(&account, "save2.hg", &valid_json("Auto", "Main", "XBX"), 10);
        let tie = scan_inventory(&[root.path().to_path_buf()], InventoryLimits::default());
        assert_eq!(tie.saves[0].preferred_type, Some(PhysicalType::Manual));

        write_save(&account, "save2.hg", &valid_json("Auto", "Main", "XBX"), 11);
        let newer = scan_inventory(&[root.path().to_path_buf()], InventoryLimits::default());
        assert_eq!(newer.saves[0].display_name, "Auto");
        assert_eq!(newer.saves[0].preferred_type, Some(PhysicalType::Auto));
    }

    #[test]
    fn test_build_save_row_keeps_enumerated_preference_when_auto_changes_before_open() {
        let root = TempDir::new().unwrap();
        let account = root.path().join("DefaultUser");
        fs::create_dir(&account).unwrap();
        write_save(
            &account,
            "save.hg",
            &valid_json("Manual 300", "Main", "XBX"),
            300,
        );
        write_save(
            &account,
            "save2.hg",
            &valid_json("Auto 200", "Main", "XBX"),
            200,
        );

        let enumerated = list_saves(&account).unwrap();
        let slot = group_into_slots(&enumerated).remove(0);
        write_save(
            &account,
            "save2.hg",
            &valid_json("Auto 400", "Main", "XBX"),
            400,
        );

        let canonical = fs::canonicalize(root.path()).unwrap();
        let row = build_save_row(
            root.path(),
            &canonical,
            "DefaultUser",
            "Local account 1",
            &account,
            &slot,
            InventoryLimits::default(),
        );
        assert_eq!(row.preferred_type, Some(PhysicalType::Manual));
        assert_eq!(row.display_name, "Manual 300");
        assert_eq!(
            row.manual.as_ref().unwrap().file_updated,
            Some(FileUpdated {
                seconds: 300,
                nanoseconds: 0,
            })
        );
        let auto = row.auto.as_ref().unwrap();
        assert_eq!(auto.status, FileStatus::Changing);
        assert_eq!(
            auto.file_updated,
            Some(FileUpdated {
                seconds: 200,
                nanoseconds: 0,
            })
        );
        assert_eq!(auto.metadata, None);
        assert_eq!(
            auto.diagnostic.as_ref().unwrap().code,
            "file_changed_during_read"
        );

        let fresh = scan_inventory(&[root.path().to_path_buf()], InventoryLimits::default());
        assert_eq!(fresh.saves[0].preferred_type, Some(PhysicalType::Auto));
        assert_eq!(fresh.saves[0].display_name, "Auto 400");
        assert_eq!(
            fresh.saves[0].auto.as_ref().unwrap().status,
            FileStatus::MetadataReady
        );
        assert_eq!(
            fresh.saves[0].auto.as_ref().unwrap().file_updated,
            Some(FileUpdated {
                seconds: 400,
                nanoseconds: 0,
            })
        );
    }

    #[test]
    fn test_scan_inventory_does_not_fallback_from_corrupt_newest_file() {
        let root = TempDir::new().unwrap();
        let account = root.path().join("DefaultUser");
        fs::create_dir(&account).unwrap();
        write_save(
            &account,
            "save.hg",
            &valid_json("Readable", "Main", "XBX"),
            10,
        );
        write_save(&account, "save2.hg", b"not json", 11);
        let report = scan_inventory(&[root.path().to_path_buf()], InventoryLimits::default());
        assert_eq!(report.saves[0].display_name, "Unavailable save · slot 1");
        assert_eq!(
            report.saves[0].auto.as_ref().unwrap().status,
            FileStatus::Invalid
        );
        assert_eq!(
            report.saves[0]
                .manual
                .as_ref()
                .unwrap()
                .metadata
                .as_ref()
                .unwrap()
                .save_name,
            "Readable"
        );
    }

    #[test]
    fn test_scan_inventory_reports_roots_and_file_limits() {
        let root = TempDir::new().unwrap();
        let account = root.path().join("DefaultUser");
        fs::create_dir(&account).unwrap();
        write_save(&account, "save.hg", &valid_json("ok", "Main", "XBX"), 10);
        write_save(&account, "save2.hg", b"{} ", 11);
        let missing = root.path().join("missing");
        let report = scan_inventory(
            &[root.path().to_path_buf(), missing],
            InventoryLimits {
                max_raw_bytes: 2,
                max_decoded_bytes: 2,
            },
        );
        assert_eq!(report.completed_root_count(), 1);
        assert_eq!(report.roots[1].status, RootStatus::Failed);
        assert!(
            report
                .saves
                .iter()
                .all(|save| save.manual.as_ref().unwrap().status == FileStatus::TooLarge)
        );
    }

    #[test]
    fn test_scan_inventory_reports_empty_root_as_completed() {
        let root = TempDir::new().unwrap();
        let report = scan_inventory(&[root.path().to_path_buf()], InventoryLimits::default());
        assert_eq!(report.completed_root_count(), 1);
        assert!(report.saves.is_empty());
    }

    #[test]
    fn test_scan_inventory_raw_and_decoded_exact_boundaries_and_plus_one() {
        let root = TempDir::new().unwrap();
        let account = root.path().join("DefaultUser");
        fs::create_dir(&account).unwrap();

        fs::write(account.join("save.hg"), b"{}").unwrap();
        let exact_raw = scan_inventory(
            &[root.path().to_path_buf()],
            InventoryLimits {
                max_raw_bytes: 2,
                max_decoded_bytes: 2,
            },
        );
        assert_eq!(
            exact_raw.saves[0].manual.as_ref().unwrap().status,
            FileStatus::Invalid
        );
        let excess_raw = scan_inventory(
            &[root.path().to_path_buf()],
            InventoryLimits {
                max_raw_bytes: 1,
                max_decoded_bytes: 2,
            },
        );
        assert_eq!(
            excess_raw.saves[0].manual.as_ref().unwrap().status,
            FileStatus::TooLarge
        );

        let json = valid_json("bounded", "Main", "Steam");
        fs::write(account.join("save.hg"), &json).unwrap();
        let exact_decoded = scan_inventory(
            &[root.path().to_path_buf()],
            InventoryLimits {
                max_raw_bytes: json.len(),
                max_decoded_bytes: json.len(),
            },
        );
        assert_eq!(
            exact_decoded.saves[0].manual.as_ref().unwrap().status,
            FileStatus::MetadataReady
        );
        let excess_decoded = scan_inventory(
            &[root.path().to_path_buf()],
            InventoryLimits {
                max_raw_bytes: json.len(),
                max_decoded_bytes: json.len() - 1,
            },
        );
        assert_eq!(
            excess_decoded.saves[0].manual.as_ref().unwrap().status,
            FileStatus::TooLarge
        );
    }

    #[test]
    fn test_inspect_file_reports_disappeared_candidate_as_unreadable() {
        let root = TempDir::new().unwrap();
        let account = root.path().join("DefaultUser");
        fs::create_dir(&account).unwrap();
        let path = account.join("save.hg");
        fs::write(&path, valid_json("gone", "Main", "Steam")).unwrap();
        let candidate = list_saves(&account).unwrap().remove(0);
        fs::remove_file(&path).unwrap();
        let result = inspect_file(&candidate, InventoryLimits::default());
        assert_eq!(result.status, FileStatus::Unreadable);
        assert_eq!(result.diagnostic.as_ref().unwrap().code, "file_unreadable");
    }
}
