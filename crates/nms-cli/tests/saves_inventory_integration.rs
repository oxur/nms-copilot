//! End-to-end checks for read-only save inventory output.

use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::ffi::OsString;
use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, UNIX_EPOCH};
use tempfile::TempDir;

fn literal_save(name: &str, context: &str, platform: &str) -> Value {
    let mut value: Value =
        serde_json::from_str(include_str!("../../../data/test/save56_minimal.json")).unwrap();
    value["CommonStateData"]["SaveName"] = Value::String(name.to_owned());
    value["ActiveContext"] = Value::String(context.to_owned());
    value["Platform"] = Value::String(platform.to_owned());
    value
}

fn write_save(account: &Path, filename: &str, value: &Value, seconds: u64) -> PathBuf {
    let path = account.join(filename);
    fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
        .unwrap();
    path
}

fn cli(home: &Path, args: &[OsString]) -> Output {
    let mut command = cargo_bin_cmd!("nms");
    command
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .timeout(Duration::from_secs(10));
    command.output().unwrap()
}

fn root_args(root: &Path, flags: &[&str]) -> Vec<OsString> {
    let mut args = vec!["saves".into(), "--root".into(), root.as_os_str().to_owned()];
    args.extend(flags.iter().map(OsString::from));
    args
}

#[test]
fn test_saves_inventory_json_retains_four_physical_rows_and_metadata() {
    let temp = TempDir::new().unwrap();
    let root_one = temp.path().join("NMS one");
    let root_two = temp.path().join("NMS two");
    let default_one = root_one.join("DefaultUser");
    let steam_one = root_one.join("st_76561198025707979");
    let default_two = root_two.join("DefaultUser");
    for account in [&default_one, &steam_one, &default_two] {
        fs::create_dir_all(account).unwrap();
    }

    let files = [
        write_save(
            &default_one,
            "save.hg",
            &literal_save("main - Xbox", "Main", "XBX|Final"),
            100,
        ),
        write_save(
            &default_one,
            "save2.hg",
            &literal_save("main - Steam", "Expedition", "Steam"),
            101,
        ),
        write_save(
            &default_one,
            "save3.hg",
            &literal_save("", "Main", "XBX|Final"),
            200,
        ),
        write_save(
            &default_one,
            "save4.hg",
            &literal_save("Ignored auto label", "Main", "Steam"),
            200,
        ),
        write_save(
            &steam_one,
            "save.hg",
            &literal_save("Voyager\n\u{1b}[31m", "Main", "Steam"),
            300,
        ),
        write_save(
            &default_two,
            "save.hg",
            &literal_save("Voyager\n\u{1b}[31m", "Main", "Steam"),
            300,
        ),
    ];
    let original: Vec<_> = files
        .iter()
        .map(|path| {
            (
                fs::read(path).unwrap(),
                fs::metadata(path).unwrap().modified().unwrap(),
            )
        })
        .collect();

    let mut args = vec!["saves".into(), "--json".into(), "--details".into()];
    args.extend(["--root".into(), root_one.as_os_str().to_owned()]);
    args.extend(["--root".into(), root_two.as_os_str().to_owned()]);
    let output = cli(temp.path(), &args);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!text.contains('\u{1b}'));
    let report: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["roots"].as_array().unwrap().len(), 2);
    assert_eq!(report["roots"][0]["status"], "complete");
    assert_eq!(report["roots"][1]["status"], "complete");
    assert_eq!(report["saves"].as_array().unwrap().len(), 4);

    let rows = report["saves"].as_array().unwrap();
    assert_eq!(rows[0]["display_name"], "main - Steam");
    assert_eq!(rows[0]["preferred_type"], "auto");
    assert_eq!(
        rows[0]["manual"]["metadata"]["recorded_platform"],
        "XBX|Final"
    );
    assert_eq!(rows[0]["auto"]["metadata"]["active_context"], "Expedition");
    assert_eq!(rows[1]["display_name"], "Unnamed save · slot 2");
    assert_eq!(rows[1]["preferred_type"], "manual");
    assert_eq!(
        rows[1]["auto"]["metadata"]["save_name"],
        "Ignored auto label"
    );
    assert_eq!(rows[2]["display_name"], "Voyager\n\u{1b}[31m");
    assert_eq!(rows[3]["display_name"], "Voyager\n\u{1b}[31m");
    assert_ne!(rows[2]["root_canonical"], rows[3]["root_canonical"]);
    for row in rows {
        for key in [
            "root_input",
            "root_canonical",
            "account_label",
            "slot",
            "manual",
            "auto",
        ] {
            assert!(row.get(key).is_some(), "missing {key}: {row}");
        }
    }

    let mut human_args = vec!["saves".into()];
    human_args.extend(["--root".into(), root_one.as_os_str().to_owned()]);
    human_args.extend(["--root".into(), root_two.as_os_str().to_owned()]);
    let human = cli(temp.path(), &human_args);
    assert_eq!(human.status.code(), Some(0));
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains("Voyager��[31m — Local account 2, slot 1"));
    assert!(human.contains("Voyager��[31m — Local account 3, slot 1"));
    assert!(!human.contains("st_76561198025707979"));
    assert!(!human.contains("NMS one"));
    assert!(!human.contains('\u{1b}'));

    for (path, (bytes, modified)) in files.iter().zip(original) {
        assert_eq!(fs::read(path).unwrap(), bytes);
        assert_eq!(fs::metadata(path).unwrap().modified().unwrap(), modified);
    }
}

#[test]
fn test_saves_inventory_human_details_sanitizes_control_characters_and_hides_paths() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("Private root path");
    let account = root.join("st_123456789012345");
    fs::create_dir_all(&account).unwrap();
    write_save(
        &account,
        "save.hg",
        &literal_save("Voyager\n\u{1b}[31m", "Main", "Steam"),
        100,
    );

    let output = cli(temp.path(), &root_args(&root, &[]));
    assert_eq!(output.status.code(), Some(0));
    let human = String::from_utf8(output.stdout).unwrap();
    assert!(!human.contains('\u{1b}'), "{human:?}");
    assert!(human.contains("Voyager�"));
    assert!(!human.contains("Private root path"));
    assert!(!human.contains("st_123456789012345"));

    let output = cli(temp.path(), &root_args(&root, &["--details"]));
    assert_eq!(output.status.code(), Some(0));
    let details = String::from_utf8(output.stdout).unwrap();
    assert!(!details.contains('\u{1b}'));
    assert!(details.contains("Private root path"));
    assert!(details.contains("st_123456789012345"));
    assert!(details.contains("recorded_platform"));
}

#[test]
fn test_saves_inventory_preserves_non_ascii_name_and_account_path() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("root");
    let account = root.join("旅行者");
    fs::create_dir_all(&account).unwrap();
    write_save(
        &account,
        "save.hg",
        &literal_save("星の旅 🚀", "Main", "Steam"),
        100,
    );

    let output = cli(temp.path(), &root_args(&root, &["--json"]));
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["saves"][0]["display_name"], "星の旅 🚀");
    assert_eq!(report["saves"][0]["account_name"], "旅行者");
    assert!(
        report["saves"][0]["account_path"]
            .as_str()
            .unwrap()
            .contains("旅行者")
    );
}

#[test]
fn test_saves_inventory_partial_success_and_all_root_failure_exit_policy() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("valid-root");
    let account = root.join("DefaultUser");
    fs::create_dir_all(&account).unwrap();
    write_save(
        &account,
        "save.hg",
        &literal_save("Readable", "Main", "Steam"),
        100,
    );
    let missing = temp.path().join("missing-root");

    let mut args = root_args(&root, &["--json"]);
    args.extend(["--root".into(), missing.as_os_str().to_owned()]);
    let output = cli(temp.path(), &args);
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["roots"][0]["status"], "complete");
    assert_eq!(report["roots"][1]["status"], "failed");
    assert_eq!(
        report["roots"][1]["diagnostics"][0]["code"],
        "root_unavailable"
    );
    assert_eq!(report["saves"].as_array().unwrap().len(), 1);

    let output = cli(
        temp.path(),
        &[
            "saves".into(),
            "--json".into(),
            "--root".into(),
            missing.as_os_str().to_owned(),
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no requested save root"));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["roots"][0]["status"], "failed");
    assert!(report["saves"].as_array().unwrap().is_empty());

    let empty = temp.path().join("empty-root");
    fs::create_dir(&empty).unwrap();
    let output = cli(temp.path(), &root_args(&empty, &["--json"]));
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["roots"][0]["status"], "complete");
    assert!(report["saves"].as_array().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn test_saves_inventory_canonical_duplicate_root_is_reported_once() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new().unwrap();
    let root = temp.path().join("root");
    let account = root.join("DefaultUser");
    let alias = temp.path().join("root-alias");
    fs::create_dir_all(&account).unwrap();
    write_save(
        &account,
        "save.hg",
        &literal_save("Only row", "Main", "Steam"),
        100,
    );
    symlink(&root, &alias).unwrap();

    let mut args = vec!["saves".into(), "--json".into()];
    args.extend(["--root".into(), root.as_os_str().to_owned()]);
    args.extend(["--root".into(), alias.as_os_str().to_owned()]);
    let output = cli(temp.path(), &args);
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["roots"].as_array().unwrap().len(), 2);
    assert_eq!(report["roots"][0]["status"], "complete");
    assert_eq!(report["roots"][1]["status"], "duplicate");
    assert_eq!(
        report["roots"][1]["duplicate_of"],
        root.to_string_lossy().as_ref()
    );
    assert_eq!(report["saves"].as_array().unwrap().len(), 1);
}

#[test]
fn test_saves_inventory_failed_newest_keeps_older_metadata_only_under_older_file() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("root");
    let account = root.join("DefaultUser");
    fs::create_dir_all(&account).unwrap();
    write_save(
        &account,
        "save.hg",
        &literal_save("Older readable label", "Main", "Steam"),
        100,
    );
    fs::write(account.join("save2.hg"), b"malformed").unwrap();
    File::options()
        .write(true)
        .open(account.join("save2.hg"))
        .unwrap()
        .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(101)))
        .unwrap();

    let output = cli(temp.path(), &root_args(&root, &["--json", "--details"]));
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let row = &report["saves"][0];
    assert_eq!(row["display_name"], "Unavailable save · slot 1");
    assert_eq!(row["preferred_type"], "auto");
    assert_eq!(row["auto"]["status"], "invalid");
    assert!(row["auto"]["metadata"].is_null());
    assert_eq!(
        row["manual"]["metadata"]["save_name"],
        "Older readable label"
    );
    assert_eq!(row["manual"]["status"], "metadata_ready");

    let output = cli(temp.path(), &root_args(&root, &["--details"]));
    assert_eq!(output.status.code(), Some(0));
    let details = String::from_utf8(output.stdout).unwrap();
    assert!(details.contains("Unavailable save · slot 1"));
    let lines = details.lines().collect::<Vec<_>>();
    let manual = lines
        .iter()
        .position(|line| line.contains("Manual:") && line.contains("metadata ready"))
        .unwrap();
    let older_name = lines
        .iter()
        .position(|line| line.contains("save_name=\"Older readable label\""))
        .unwrap();
    let auto = lines
        .iter()
        .position(|line| line.contains("Auto:") && line.contains("invalid"))
        .unwrap();
    assert!(manual < older_name && older_name < auto, "{details}");
    assert!(details.contains("invalid_compressed_save"));
}
