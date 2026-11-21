//! Real child-process witnesses for the durable profile CLI.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};
use tempfile::TempDir;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_nms"))
}

fn profiles(app_dir: &Path, args: &[&str]) -> Output {
    cli()
        .arg("profiles")
        .arg("--app-dir")
        .arg(app_dir)
        .args(args)
        .output()
        .expect("run nms profiles")
}

fn json_report(app_dir: &Path) -> Value {
    let output = profiles(app_dir, &["list", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn write_save(account: &Path, filename: &str, name: &str, native_id: Value) -> Vec<u8> {
    let mut save: Value =
        serde_json::from_slice(include_bytes!("../../../data/test/save56_minimal.json")).unwrap();
    save["CommonStateData"]["SaveName"] = Value::String(name.to_owned());
    save["CommonStateData"]["SaveUniversalId"] = native_id;
    let bytes = serde_json::to_vec_pretty(&save).unwrap();
    fs::write(account.join(filename), &bytes).unwrap();
    bytes
}

fn ids_for_slot(report: &Value, account_name: &str, slot: u64) -> (String, String, String) {
    let account = report["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["relative_path"] == account_name)
        .unwrap();
    let replica = report["replicas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|replica| {
            replica["account_id"] == account["id"]
                && replica["slot"] == slot
                && !replica["retired"].as_bool().unwrap()
        })
        .unwrap();
    (
        account["id"].as_str().unwrap().to_owned(),
        replica["id"].as_str().unwrap().to_owned(),
        replica["home_profile_id"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn test_profiles_registry_ids_aliases_links_and_recovery_survive_child_processes() {
    let temporary = TempDir::new().unwrap();
    let app_dir = temporary.path().join("app");
    fs::create_dir_all(&app_dir).unwrap();
    let legacy_config = app_dir.join("config.toml");
    fs::write(&legacy_config, b"save.dir = \"leave this alone\"\n").unwrap();
    let original_config = fs::read(&legacy_config).unwrap();

    let first_root = temporary.path().join("root-one");
    let first_account = first_root.join("st_100");
    let second_root = temporary.path().join("root-two");
    let second_account = second_root.join("DefaultUser");
    fs::create_dir_all(&first_account).unwrap();
    fs::create_dir_all(&second_account).unwrap();
    let original_saves = vec![
        (
            first_account.join("save.hg"),
            write_save(&first_account, "save.hg", "same-name", json!("0x2a")),
        ),
        (
            first_account.join("save3.hg"),
            write_save(&first_account, "save3.hg", "same-name", json!("99")),
        ),
        (
            second_account.join("save.hg"),
            write_save(&second_account, "save.hg", "same-name", json!(42)),
        ),
        (
            second_account.join("save3.hg"),
            write_save(&second_account, "save3.hg", "copy candidate", json!("0x7b")),
        ),
    ];

    let first_registered = profiles(&app_dir, &["register", first_root.to_str().unwrap()]);
    assert!(
        first_registered.status.success(),
        "{}",
        String::from_utf8_lossy(&first_registered.stderr)
    );
    let first_id = String::from_utf8_lossy(&first_registered.stdout)
        .split_whitespace()
        .nth(2)
        .unwrap()
        .to_owned();
    let second_registered = profiles(&app_dir, &["register", second_root.to_str().unwrap()]);
    assert!(
        second_registered.status.success(),
        "{}",
        String::from_utf8_lossy(&second_registered.stderr)
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let symlink_root = temporary.path().join("root-one-alias");
        symlink(&first_root, &symlink_root).unwrap();
        let duplicate = profiles(&app_dir, &["register", symlink_root.to_str().unwrap()]);
        assert!(
            duplicate.status.success(),
            "{}",
            String::from_utf8_lossy(&duplicate.stderr)
        );
        assert!(String::from_utf8_lossy(&duplicate.stdout).contains(&first_id));
    }

    let initial = json_report(&app_dir);
    assert_eq!(initial["schema_version"], 1);
    assert_eq!(initial["roots"].as_array().unwrap().len(), 2);
    assert_eq!(initial["accounts"].as_array().unwrap().len(), 2);
    assert_eq!(initial["replicas"].as_array().unwrap().len(), 4);
    assert_eq!(initial["profiles"].as_array().unwrap().len(), 4);
    assert_eq!(
        initial["candidate_associations"].as_array().unwrap().len(),
        1
    );
    let serialized = serde_json::to_string(&initial).unwrap();
    assert!(!serialized.contains("0x2a"));
    assert!(!serialized.contains("0x7b"));
    let (account_a, replica_a, profile_a) = ids_for_slot(&initial, "st_100", 1);
    let (_account_b, replica_b, profile_b) = ids_for_slot(&initial, "DefaultUser", 1);
    let (_account_a2, replica_a2, profile_a2) = ids_for_slot(&initial, "st_100", 2);
    assert_ne!(
        profile_a, profile_a2,
        "same-account slots remain independent"
    );
    assert_ne!(
        profile_a, profile_b,
        "matching native evidence does not merge profiles"
    );

    assert!(
        profiles(&app_dir, &["alias", &profile_a, "Home copy"])
            .status
            .success()
    );
    assert!(
        profiles(&app_dir, &["account-alias", &account_a, "Console saves"])
            .status
            .success()
    );
    let renamed_bytes = write_save(&first_account, "save.hg", "renamed in game", json!(42));
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let renamed = json_report(&app_dir);
    let replica_after_rename = renamed["replicas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|replica| replica["id"] == replica_a)
        .unwrap();
    assert_eq!(replica_after_rename["in_game_name"], "renamed in game");
    assert_eq!(replica_after_rename["display_name"], "Home copy");
    assert_eq!(replica_after_rename["account_id"], account_a);
    assert_eq!(replica_after_rename["home_profile_id"], profile_a);
    assert_eq!(
        renamed["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|account| account["id"] == account_a)
            .unwrap()["alias"],
        "Console saves"
    );

    assert!(
        profiles(&app_dir, &["link", &replica_b, &profile_a])
            .status
            .success()
    );
    let linked = json_report(&app_dir);
    let linked_replica = linked["replicas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|replica| replica["id"] == replica_b)
        .unwrap();
    assert_eq!(linked_replica["home_profile_id"], profile_b);
    assert_eq!(linked_replica["effective_profile_id"], profile_a);
    assert_eq!(linked_replica["association"], "linked");
    assert!(
        profiles(&app_dir, &["separate", &replica_b])
            .status
            .success()
    );
    let separated = json_report(&app_dir);
    let separated_replica = separated["replicas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|replica| replica["id"] == replica_b)
        .unwrap();
    assert_eq!(separated_replica["effective_profile_id"], profile_b);
    assert_eq!(separated_replica["association"], "separated");
    assert!(
        separated["candidate_associations"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let slot_path = first_account.join("save3.hg");
    let slot_bytes = fs::read(&slot_path).unwrap();
    fs::remove_file(&slot_path).unwrap();
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let missing_slot = json_report(&app_dir);
    let missing_replica = missing_slot["replicas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|replica| replica["id"] == replica_a2)
        .unwrap();
    assert_eq!(missing_replica["status"], "unavailable");
    fs::write(&slot_path, &slot_bytes).unwrap();
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let restored = json_report(&app_dir);
    assert!(
        restored["replicas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|replica| { replica["id"] == replica_a2 && replica["status"] == "current" })
    );

    let corrupt_partner = first_account.join("save2.hg");
    fs::write(&corrupt_partner, b"corrupt").unwrap();
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let unverified = json_report(&app_dir);
    let unverified_replica = unverified["replicas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|replica| replica["id"] == replica_a)
        .unwrap();
    assert_eq!(unverified_replica["status"], "unverified");
    assert_eq!(unverified_replica["in_game_name"], "renamed in game");
    assert_eq!(unverified_replica["home_profile_id"], profile_a);
    let changed_bytes = write_save(&first_account, "save.hg", "new identity", json!("0x2b"));
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    assert_eq!(
        json_report(&app_dir)["replicas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|replica| replica["id"] == replica_a)
            .unwrap()["status"],
        "unverified"
    );
    fs::remove_file(&corrupt_partner).unwrap();
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let replaced = json_report(&app_dir);
    assert!(
        replaced["replicas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|replica| { replica["id"] == replica_a && replica["retired"] == true })
    );
    let new_a = ids_for_slot(&replaced, "st_100", 1);
    assert_ne!(new_a.1, replica_a);
    assert_ne!(new_a.2, profile_a);
    assert!(
        replaced["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|profile| { profile["id"] == profile_a && profile["alias"] == "Home copy" })
    );

    let moved = temporary.path().join("root-two-moved");
    fs::rename(&second_root, &moved).unwrap();
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let unavailable = json_report(&app_dir);
    let old_account_b = unavailable["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["relative_path"] == "DefaultUser")
        .unwrap()
        .clone();
    assert_eq!(old_account_b["status"], "unavailable");
    fs::rename(&moved, &second_root).unwrap();
    assert!(profiles(&app_dir, &["refresh"]).status.success());
    let returned = json_report(&app_dir);
    assert!(
        returned["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|account| {
                account["id"] == old_account_b["id"] && account["status"] == "current"
            })
    );

    assert_eq!(fs::read(&legacy_config).unwrap(), original_config);
    for (path, original) in original_saves {
        if path == first_account.join("save.hg") {
            assert_eq!(fs::read(&path).unwrap(), changed_bytes);
            assert_ne!(changed_bytes, renamed_bytes);
        } else {
            assert_eq!(fs::read(path).unwrap(), original);
        }
    }
}

#[test]
fn test_profiles_lock_busy_from_an_independent_child_preserves_registry_bytes() {
    let temporary = TempDir::new().unwrap();
    let app_dir = temporary.path().join("app");
    fs::create_dir_all(&app_dir).unwrap();
    let root = temporary.path().join("root");
    let account = root.join("DefaultUser");
    fs::create_dir_all(&account).unwrap();
    write_save(&account, "save.hg", "Busy witness", json!("42"));
    assert!(
        profiles(&app_dir, &["register", root.to_str().unwrap()])
            .status
            .success()
    );
    let registry_path = app_dir.join("profiles.json");
    let before = fs::read(&registry_path).unwrap();
    let lock = File::options()
        .read(true)
        .write(true)
        .open(app_dir.join("profiles.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    let attempt = profiles(&app_dir, &["refresh"]);
    assert!(!attempt.status.success());
    assert!(String::from_utf8_lossy(&attempt.stderr).contains("profile registry is busy"));
    assert_eq!(fs::read(&registry_path).unwrap(), before);
    drop(lock);
    assert!(profiles(&app_dir, &["refresh"]).status.success());
}

#[test]
fn test_profiles_human_output_escapes_save_controls_and_alias_controls_fail() {
    let temporary = TempDir::new().unwrap();
    let app_dir = temporary.path().join("app");
    let root = temporary.path().join("root");
    let account = root.join("DefaultUser");
    fs::create_dir_all(&account).unwrap();
    write_save(&account, "save.hg", "bad\u{1b}\nname", json!("42"));
    assert!(
        profiles(&app_dir, &["register", root.to_str().unwrap()])
            .status
            .success()
    );
    let list = profiles(&app_dir, &["list"]);
    assert!(list.status.success());
    assert!(!list.stdout.contains(&0x1b));
    assert!(String::from_utf8_lossy(&list.stdout).contains("\\u{1b}\\u{a}"));
    let report = json_report(&app_dir);
    let profile_id = report["profiles"][0]["id"].as_str().unwrap();
    let invalid = profiles(&app_dir, &["alias", profile_id, "bad\nlabel"]);
    assert!(!invalid.status.success());
    assert_eq!(json_report(&app_dir)["profiles"][0]["alias"], Value::Null);
}

#[test]
fn test_profiles_default_read_only_list_does_not_create_application_state() {
    let temporary = TempDir::new().unwrap();
    let home = temporary.path().join("home");
    fs::create_dir(&home).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nms"))
        .env("HOME", &home)
        .args(["profiles", "list", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["roots"], json!([]));
    assert!(!home.join(".nms-copilot").exists());
}

#[test]
fn test_profiles_native_sidecar_does_not_change_saves_json_v1() {
    let temporary = TempDir::new().unwrap();
    let root = temporary.path().join("root");
    let account = root.join("DefaultUser");
    fs::create_dir_all(&account).unwrap();
    write_save(
        &account,
        "save.hg",
        "Inventory compatible",
        json!("0x1234abcd"),
    );
    let output = cli()
        .args(["saves", "--root"])
        .arg(&root)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["saves"][0]["display_name"], "Inventory compatible");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("1234abcd"));
    assert_eq!(report["saves"][0]["manual"]["status"], "metadata_ready");
}

#[test]
fn test_profiles_use_and_one_shot_profile_selector_share_the_cli_resolver() {
    let temporary = TempDir::new().unwrap();
    let home = temporary.path().join("home");
    fs::create_dir(&home).unwrap();
    let app_dir = home.join(".nms-copilot");
    let root = temporary.path().join("root");
    let first = root.join("DefaultUser");
    let second = root.join("st_100");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    write_save(&first, "save.hg", "Remembered A", json!(101));
    write_save(&second, "save.hg", "Override B", json!(202));

    let registered = Command::new(env!("CARGO_BIN_EXE_nms"))
        .env("HOME", &home)
        .args(["profiles", "register"])
        .arg(&root)
        .output()
        .unwrap();
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    let report = json_report(&app_dir);
    let profiles = report["profiles"].as_array().unwrap();
    let first_profile = profiles
        .iter()
        .find(|profile| profile["display_name"] == "Remembered A")
        .unwrap();
    let first_id = first_profile["id"].as_str().unwrap();
    let second_profile = profiles
        .iter()
        .find(|profile| profile["display_name"] == "Override B")
        .unwrap();
    let second_id = second_profile["id"].as_str().unwrap();

    let use_first = Command::new(env!("CARGO_BIN_EXE_nms"))
        .env("HOME", &home)
        .args(["profiles", "use", "Remembered A"])
        .output()
        .unwrap();
    assert!(
        use_first.status.success(),
        "{}",
        String::from_utf8_lossy(&use_first.stderr)
    );

    let override_b = Command::new(env!("CARGO_BIN_EXE_nms"))
        .env("HOME", &home)
        .args(["info", "--profile", second_id])
        .output()
        .unwrap();
    assert!(
        override_b.status.success(),
        "{}",
        String::from_utf8_lossy(&override_b.stderr)
    );
    assert!(String::from_utf8_lossy(&override_b.stdout).contains("Override B"));

    let reopened = Command::new(env!("CARGO_BIN_EXE_nms"))
        .env("HOME", &home)
        .arg("info")
        .output()
        .unwrap();
    assert!(
        reopened.status.success(),
        "{}",
        String::from_utf8_lossy(&reopened.stderr)
    );
    assert!(String::from_utf8_lossy(&reopened.stdout).contains("Remembered A"));
    assert!(!String::from_utf8_lossy(&reopened.stdout).contains("Override B"));
    assert_ne!(first_id, second_id);
}
