//! Durable local profile registry commands.

use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;

use nms_save::profiles::{ProfilesReport, RegistryStore};

use crate::ProfilesCommand;

/// Execute one registry operation without reading or modifying legacy config.
pub fn run(app_dir: Option<PathBuf>, action: ProfilesCommand) -> Result<(), Box<dyn Error>> {
    let store = RegistryStore::new(app_dir)?;
    match action {
        ProfilesCommand::Register { path } => {
            let result = store.register(&path)?;
            println!(
                "Registered root {} ({} account(s), {} replica(s), {} ambiguous slot(s))",
                result.root_id,
                result.summary.accounts,
                result.summary.replicas,
                result.summary.ambiguous_slots
            );
        }
        ProfilesCommand::Refresh => {
            let result = store.refresh()?;
            println!(
                "Refreshed {} root(s): {} account(s), {} replica(s), {} ambiguous slot(s)",
                result.roots, result.accounts, result.replicas, result.ambiguous_slots
            );
        }
        ProfilesCommand::List { json } => {
            let report = store.list()?;
            if json {
                let stdout = io::stdout();
                let mut output = stdout.lock();
                serde_json::to_writer(&mut output, &report)?;
                output.write_all(b"\n")?;
            } else {
                print_human(&report);
            }
        }
        ProfilesCommand::Alias { profile_id, label } => {
            store.set_profile_alias(&profile_id, Some(&label))?;
            println!("Updated profile alias for {profile_id}");
        }
        ProfilesCommand::Unalias { profile_id } => {
            store.set_profile_alias(&profile_id, None)?;
            println!("Removed profile alias for {profile_id}");
        }
        ProfilesCommand::AccountAlias { account_id, label } => {
            store.set_account_alias(&account_id, Some(&label))?;
            println!("Updated account alias for {account_id}");
        }
        ProfilesCommand::AccountUnalias { account_id } => {
            store.set_account_alias(&account_id, None)?;
            println!("Removed account alias for {account_id}");
        }
        ProfilesCommand::Link {
            replica_id,
            profile_id,
        } => {
            store.link(&replica_id, &profile_id)?;
            println!("Linked replica {replica_id} to profile {profile_id}");
        }
        ProfilesCommand::Separate { replica_id } => {
            store.separate(&replica_id)?;
            println!("Separated replica {replica_id} to its home profile");
        }
        ProfilesCommand::Use { selector, save } => {
            let selected = match (selector, save) {
                (Some(selector), None) => store.use_selection(&selector, None)?,
                (None, Some(path)) => store.use_selection("", Some(&path))?,
                _ => return Err("provide exactly one profile selector or --save PATH".into()),
            };
            println!(
                "Using {} ({})",
                selected.display_label,
                selected.path.display()
            );
            if let Some(warning) = selected.durability_warning {
                eprintln!("Warning: {warning}");
            }
        }
    }
    Ok(())
}

fn print_human(report: &ProfilesReport) {
    println!("Save profiles (local IDs; shared native IDs are never shown)");
    println!("Roots:");
    for root in &report.roots {
        println!(
            "  {}  {}  {}{}",
            root.id,
            root.status,
            safe_text(&root.canonical_path),
            root.diagnostic
                .as_ref()
                .map(|diagnostic| format!("  [{}]", safe_text(diagnostic)))
                .unwrap_or_default()
        );
    }
    println!("Accounts:");
    for account in &report.accounts {
        println!(
            "  {}  {}  {}  {}  {}",
            account.id,
            safe_text(account.alias.as_deref().unwrap_or(&account.relative_path)),
            account.status,
            account.root_id,
            safe_text(&account.relative_path)
        );
    }
    println!("Profiles and replicas:");
    for profile in &report.profiles {
        println!(
            "  Profile {}  {}  ({} live replica(s))",
            profile.id,
            safe_text(&profile.display_name),
            profile.live_replica_ids.len()
        );
        for replica_id in &profile.live_replica_ids {
            if let Some(replica) = report
                .replicas
                .iter()
                .find(|replica| replica.id == *replica_id)
            {
                println!(
                    "    Replica {}  {}  account {} slot {}  {}  {}",
                    replica.id,
                    safe_text(&replica.in_game_name),
                    replica.account_id,
                    replica.slot,
                    replica.status,
                    replica.association
                );
            }
        }
    }
    for replica in report.replicas.iter().filter(|replica| replica.retired) {
        println!(
            "  Retired replica {}  {}  account {} slot {}",
            replica.id,
            safe_text(&replica.in_game_name),
            replica.account_id,
            replica.slot
        );
    }
    println!("Unresolved and conflicting slots:");
    for slot in &report.slots {
        if matches!(
            slot.status.as_str(),
            "unresolved" | "conflict" | "unavailable" | "unverified"
        ) {
            println!(
                "  account {} slot {}  {}  {}{}",
                slot.account_id,
                slot.slot,
                slot.status,
                slot.display_name
                    .as_deref()
                    .map(safe_text)
                    .unwrap_or_else(|| "(no readable name)".to_owned()),
                slot.diagnostic
                    .as_ref()
                    .map(|diagnostic| format!("  [{}]", safe_text(diagnostic)))
                    .unwrap_or_default()
            );
        }
    }
    println!("Possible copy associations (choose explicitly with `link`):");
    for candidate in &report.candidate_associations {
        println!(
            "  {} ({}) ↔ {} ({})",
            candidate.first_replica_id,
            safe_text(&candidate.first_display_name),
            candidate.second_replica_id,
            safe_text(&candidate.second_display_name)
        );
    }
}

fn safe_text(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                format!("\\u{{{:x}}}", u32::from(character))
            } else {
                character.to_string()
            }
        })
        .collect()
}
