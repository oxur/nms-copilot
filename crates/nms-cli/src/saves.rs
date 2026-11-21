//! Read-only save metadata inventory.
//!
//! The command reports physical file observations. Temporary account labels
//! are scan-local and do not persist identity or selection.

use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;

use nms_query::table::{Builder, build_table, nms_theme_no_color};
use nms_save::inventory::{
    FileStatus, InventoryReport, InventorySave, PhysicalSave, PhysicalType, RootStatus,
};
use nms_save::locate::{LocateError, nms_save_dir_checked};

/// Print an inventory over explicit roots or the existing platform root.
pub fn run(mut roots: Vec<PathBuf>, details: bool, json: bool) -> Result<(), Box<dyn Error>> {
    if roots.is_empty() {
        match nms_save_dir_checked() {
            Ok(root) => roots.push(root),
            Err(LocateError::SaveDirNotFound(root)) => roots.push(root),
            Err(error) => return Err(Box::new(error)),
        }
    }

    let report = nms_save::scan_inventory(&roots, nms_save::InventoryLimits::default());
    if json {
        let stdout = io::stdout();
        let mut output = stdout.lock();
        serde_json::to_writer(&mut output, &report)?;
        output.write_all(b"\n")?;
    } else {
        print_human(&report, details);
    }

    if report.completed_root_count() == 0 {
        return Err("no requested save root could be scanned".into());
    }
    Ok(())
}

fn print_human(report: &InventoryReport, details: bool) {
    let mut names = std::collections::HashMap::<String, usize>::new();
    for save in &report.saves {
        *names.entry(safe_cell(&save.display_name)).or_default() += 1;
    }

    let mut table = Builder::default();
    table.push_record([
        "Save",
        "Account",
        "Slot",
        "Manual",
        "Auto",
        "Preferred",
        "Context",
        "Last recorded platform",
        "File updated",
        "Status",
    ]);
    for save in &report.saves {
        let visible_name = safe_cell(&save.display_name);
        let display_name = if names.get(&visible_name).copied().unwrap_or(0) > 1 {
            format!(
                "{} — {}, slot {}",
                visible_name,
                safe_cell(&save.account_label),
                save.slot
            )
        } else {
            visible_name
        };
        let preferred = preferred_file(save);
        let metadata = preferred.and_then(|file| file.metadata.as_ref());
        table.push_record([
            display_name,
            save.account_label.clone(),
            save.slot.to_string(),
            file_cell(save.manual.as_ref()),
            file_cell(save.auto.as_ref()),
            save.preferred_type.map(type_name).unwrap_or("—").to_owned(),
            metadata
                .map(|metadata| safe_cell(&metadata.active_context))
                .unwrap_or_else(|| "—".to_owned()),
            metadata
                .map(|metadata| safe_cell(&metadata.recorded_platform))
                .unwrap_or_else(|| "—".to_owned()),
            preferred
                .and_then(|file| file.file_updated)
                .map(|updated| format!("{}.{:09} UTC", updated.seconds, updated.nanoseconds))
                .unwrap_or_else(|| "unknown".to_owned()),
            preferred
                .map(|file| status_name(file.status).to_owned())
                .unwrap_or_else(|| "missing".to_owned()),
        ]);
    }
    table.push_record(["", "", "", "", "", "", "", "", "", ""]);
    println!("Save inventory (file updated, not last played)");
    println!("Temporary account labels are scan-local and are not persistent IDs.");
    let rendered = build_table(table, &["SAVE INVENTORY"], &nms_theme_no_color(), "Saves");
    println!("{}", strip_ansi(&rendered));

    for (index, root) in report.roots.iter().enumerate() {
        if root.status == RootStatus::Complete && root.diagnostics.is_empty() {
            continue;
        }
        println!("Root {}: {}", index + 1, root_status_name(root.status));
        for diagnostic in &root.diagnostics {
            println!(
                "  [{}] {}",
                safe_cell(&diagnostic.code),
                safe_cell(&diagnostic.message)
            );
        }
    }

    if details {
        for save in &report.saves {
            println!(
                "\n{} — {} — slot {}",
                safe_cell(&save.display_name),
                safe_cell(&save.account_label),
                save.slot
            );
            for file in [save.manual.as_ref(), save.auto.as_ref()]
                .into_iter()
                .flatten()
            {
                print_file_details(file);
            }
        }
        for (index, root) in report.roots.iter().enumerate() {
            println!(
                "\nRoot {} input: {}",
                index + 1,
                safe_cell(&root.input_path)
            );
            if let Some(path) = &root.canonical_path {
                println!("  canonical: {}", safe_cell(path));
            }
            if let Some(duplicate_of) = &root.duplicate_of {
                println!("  duplicate of input: {}", safe_cell(duplicate_of));
            }
        }
    }
}

fn print_file_details(file: &PhysicalSave) {
    println!(
        "  {}: {} | {} | {}",
        type_name(file.physical_type),
        safe_cell(&file.path),
        status_name(file.status),
        file.file_updated
            .map(|time| format!("{}.{:09} UTC", time.seconds, time.nanoseconds))
            .unwrap_or_else(|| "time unknown".to_owned())
    );
    if let Some(metadata) = &file.metadata {
        println!(
            "    save_name={:?}; active_context={:?}; recorded_platform={:?}",
            safe_cell(&metadata.save_name),
            safe_cell(&metadata.active_context),
            safe_cell(&metadata.recorded_platform)
        );
    }
    if let Some(diagnostic) = &file.diagnostic {
        println!(
            "    [{}] {}",
            safe_cell(&diagnostic.code),
            safe_cell(&diagnostic.message)
        );
    }
}

fn preferred_file(save: &InventorySave) -> Option<&PhysicalSave> {
    match save.preferred_type {
        Some(PhysicalType::Manual) => save.manual.as_ref(),
        Some(PhysicalType::Auto) => save.auto.as_ref(),
        None => None,
    }
}

fn file_cell(file: Option<&PhysicalSave>) -> String {
    match file {
        Some(file) => format!(
            "{} ({})",
            status_name(file.status),
            type_name(file.physical_type)
        ),
        None => "—".to_owned(),
    }
}

fn type_name(value: PhysicalType) -> &'static str {
    match value {
        PhysicalType::Manual => "Manual",
        PhysicalType::Auto => "Auto",
    }
}

fn status_name(value: FileStatus) -> &'static str {
    match value {
        FileStatus::MetadataReady => "metadata ready",
        FileStatus::Unreadable => "unreadable",
        FileStatus::Invalid => "invalid",
        FileStatus::TooLarge => "too large",
        FileStatus::Changing => "changing",
    }
}

fn root_status_name(value: RootStatus) -> &'static str {
    match value {
        RootStatus::Complete => "complete",
        RootStatus::Partial => "partial",
        RootStatus::Failed => "failed",
        RootStatus::Duplicate => "duplicate",
    }
}

fn safe_cell(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                '�'
            } else {
                character
            }
        })
        .collect()
}

fn strip_ansi(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' && characters.clone().next() == Some('[') {
            characters.next();
            for control in characters.by_ref() {
                if ('@'..='~').contains(&control) {
                    break;
                }
            }
        } else {
            output.push(character);
        }
    }
    output
}
