//! NMS Copilot -- interactive galactic REPL for No Man's Sky.
//!
//! Modes:
//! - **Normal** (default): REPL, with an MCP HTTP observer when the `http` feature is enabled
//! - **Headless** (`--headless`): MCP server only; stdio is available in every build

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, IsTerminal, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(feature = "http")]
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use clap::{Parser, Subcommand};
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use reedline::{
    ColumnarMenu, Emacs, FileBackedHistory, Keybindings, MenuBuilder, Reedline, ReedlineEvent,
    ReedlineMenu, Signal, default_emacs_keybindings,
};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::RwLock;

use nms_copilot::banner;
use nms_copilot::completer::{CopilotCompleter, ModelCompletions};
use nms_copilot::config::Config;
use nms_copilot::coordinator::LiveSaveCoordinator;
use nms_copilot::map::{self, MapSnapshot};
use nms_copilot::mcp;
use nms_copilot::prompt::{CopilotPrompt, PromptState};
use nms_copilot::session::SessionState;
use nms_copilot::watch::drain_applied_notifications;
use nms_copilot::{commands, dispatch, paths};
use nms_graph::GalaxyModel;
use nms_save::profiles::{RegistryStore, ResolvedSelection, SelectionRequest};
use nms_watch::WatchConfig;

#[cfg(feature = "http")]
const DEFAULT_MCP_HTTP_ADDR: &str = "127.0.0.1:5099";

fn capture_map_snapshot(model: &RwLock<GalaxyModel>, session: &mut SessionState) -> MapSnapshot {
    let guard = model.blocking_read();
    session.sync_from_model(&guard);
    MapSnapshot::from_model(&guard, session)
}

#[derive(Debug, Parser)]
#[command(
    name = "nms-copilot",
    about = "Interactive NMS galactic copilot REPL with MCP server support",
    version
)]
struct Cli {
    /// Path to a specific NMS save file.
    #[arg(long)]
    save: Option<PathBuf>,

    /// Select an exact profile name, alias, profile ID, or replica ID.
    #[arg(long, value_name = "SELECTOR")]
    profile: Option<String>,

    /// Select an exact account alias or ID (requires --slot).
    #[arg(long, value_name = "SELECTOR")]
    account: Option<String>,

    /// Select one-based slot 1-15.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=15))]
    slot: Option<u8>,

    /// Disable the rkyv cache and rebuild from the save file.
    #[arg(long)]
    no_cache: bool,

    /// Run only the MCP server without starting the REPL.
    #[arg(long)]
    headless: bool,

    /// Run the interactive setup questionnaire before loading the save file.
    #[arg(long)]
    setup: bool,

    /// Use MCP HTTP transport, optionally bound to ADDR.
    ///
    /// In normal REPL mode, HTTP is always enabled; this option overrides the
    /// configured bind address. In headless mode, omitting this option uses
    /// stdio transport for MCP clients.
    #[cfg(feature = "http")]
    #[arg(long, value_name = "ADDR", num_args = 0..=1, default_missing_value = DEFAULT_MCP_HTTP_ADDR)]
    http: Option<Option<SocketAddr>>,

    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// Verify an HTTP MCP endpoint with initialize and tools/list.
    McpSmoke {
        /// MCP endpoint URL. Defaults to the configured /mcp endpoint.
        #[arg(long)]
        url: Option<String>,

        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    let config = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            if cli.save.is_some() || cli.command.is_some() {
                eprintln!(
                    "Warning: could not load config (explicit recovery or standalone command bypasses save selection): {e}"
                );
                Config::default()
            } else {
                eprintln!(
                    "Error loading config: {e}; repair ~/.nms-copilot/config.toml or use --save PATH for explicit recovery"
                );
                std::process::exit(1);
            }
        }
    };

    if let Some(CliCommand::McpSmoke { url, json }) = &cli.command {
        let url = url
            .clone()
            .unwrap_or_else(|| mcp_http_url(config.mcp_http_addr(), "/mcp"));
        match run_mcp_smoke(&url, *json) {
            Ok(()) => return,
            Err(e) => {
                eprintln!("MCP smoke failed: {e}");
                std::process::exit(1);
            }
        }
    }

    // In headless mode, initialize logging for the MCP server
    if cli.headless {
        let mut mcp_config = mcp::config::McpConfig::load();
        mcp_config.logging.output = "stderr".into();
        if let Err(e) = twyg::setup(mcp_config.logging.to_twyg_opts()) {
            eprintln!("Warning: Failed to initialize logging: {e}");
        }
    }

    // Art banner (skip in headless mode)
    if !cli.headless {
        banner::print_banner(
            config.display.banner.as_deref(),
            config.display.show_banner,
            config.display.color,
        );
    }

    let selection = match resolve_save_path(&cli, &config) {
        Ok(Some(selection)) => selection,
        Ok(None) => return,
        Err(error) => {
            eprintln!("Save selection failed: {error}");
            std::process::exit(1);
        }
    };
    // Resolve mutable symlinks once before cache freshness checks or parsing.
    // The selection remains the cache namespace and user-facing selector; the
    // physical pin is the source identity used for load, watch, and MCP scope.
    let active_source_path = pin_physical_source(&selection.path);
    if config.watch_enabled() && active_source_path.is_none() {
        eprintln!("Warning: could not pin the selected save path; live watching is unavailable");
    }
    let model_source_path = active_source_path
        .clone()
        .unwrap_or_else(|| selection.path.clone());
    let save_path = Some(model_source_path.clone());
    let requested_no_cache = cli.no_cache || !config.cache_enabled();
    let bypass_cache = requested_no_cache || active_source_path.is_none();
    let cache_path = effective_cache_path(&config, &selection, active_source_path.as_deref());

    let (model, was_cached, _save_version) =
        match load_model(save_path.clone(), &cache_path, bypass_cache) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("Error loading save: {e}");
                std::process::exit(1);
            }
        };

    let watch_config = configured_watcher(&config, active_source_path.as_deref());
    eprintln!(
        "Using save: {} ({})",
        selection.display_label, selection.origin
    );

    // ── Headless mode: MCP server only ──────────────────────────
    if cli.headless {
        let transport = parse_mcp_transport(&cli, &config);
        let model = Arc::new(RwLock::new(model));
        eprintln!(
            "NMS Copilot MCP server (headless) — {} systems, {} planets, {} bases",
            model.blocking_read().system_count(),
            model.blocking_read().planet_count(),
            model.blocking_read().bases.len(),
        );
        let coordinator = watch_config.and_then(|watch| {
            let live_cache =
                (!requested_no_cache && active_source_path.is_some()).then(|| cache_path.clone());
            match start_coordinator(Arc::clone(&model), watch, live_cache, &selection) {
                Ok(coordinator) => Some(coordinator),
                Err(error) => {
                    eprintln!("Warning: live save coordinator unavailable: {error}");
                    None
                }
            }
        });
        let updates = coordinator.as_ref().map(LiveSaveCoordinator::subscribe);
        let save_scope = RegistryStore::new(None)
            .map(mcp::SaveScopeContext::new)
            .unwrap_or_else(|_| mcp::SaveScopeContext::unavailable());
        mcp::run_headless_with_updates_and_save_scope(
            model,
            transport,
            updates,
            save_scope,
            selection.replica_id.map(|id| id.to_string()),
            active_source_path.clone(),
        );
        drop(coordinator);
        return;
    }

    // ── REPL mode ───────────────────────────────────────────────
    #[cfg(feature = "http")]
    let mcp_addr = Some(mcp_http_addr(&cli, &config));
    #[cfg(not(feature = "http"))]
    let mcp_addr = None;
    if let Err(error) = run_repl(
        model,
        config,
        selection,
        ReplStartOptions {
            was_cached,
            watch_config,
            cache_path,
            no_cache: requested_no_cache,
            active_source_path,
            mcp_addr,
        },
    ) {
        eprintln!("MCP server failed: {error}");
        std::process::exit(1);
    }
}

/// Own normal-mode resources in a scope that unwinds on startup errors.
fn run_repl(
    model: GalaxyModel,
    config: Config,
    selection: ResolvedSelection,
    options: ReplStartOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let ReplStartOptions {
        was_cached,
        watch_config,
        cache_path,
        no_cache,
        active_source_path,
        mcp_addr,
    } = options;
    #[cfg(not(feature = "http"))]
    let _ = mcp_addr;

    let source = if was_cached {
        "from cache"
    } else {
        "from save file"
    };

    banner::print_system_banner(
        config.display.show_system_banner,
        model.systems.len(),
        model.planets.len(),
        model.bases.len(),
        source,
    );

    // Wrap model in Arc<RwLock> for sharing with MCP server
    let model = Arc::new(RwLock::new(model));
    let active_model = mcp::ActiveModel::new(Arc::clone(&model)).with_selection(
        selection.replica_id.map(|id| id.to_string()),
        active_source_path.clone(),
    );
    #[cfg(feature = "http")]
    let save_scope = RegistryStore::new(None)
        .map(mcp::SaveScopeContext::new)
        .unwrap_or_else(|_| mcp::SaveScopeContext::unavailable());

    // One coordinator owns watching, full-state apply and serialized cache
    // persistence. REPL and MCP receive read-only observer subscriptions.
    let coordinator = watch_config.as_ref().and_then(|watch| {
        let live_cache = (!no_cache).then(|| cache_path.clone());
        match start_coordinator(Arc::clone(&model), watch.clone(), live_cache, &selection) {
            Ok(coordinator) => Some(coordinator),
            Err(error) => {
                eprintln!("Warning: live save coordinator unavailable: {error}");
                None
            }
        }
    });
    let repl_updates = coordinator.as_ref().map(LiveSaveCoordinator::subscribe);
    #[cfg(feature = "http")]
    let (mut mcp_update_owner, mcp_updates) = {
        let (mut owner, receiver) = McpUpdateOwner::new();
        if let Some(active) = coordinator.as_ref() {
            let prepared = owner.prepare(active.subscribe(), 0)?;
            owner.install(prepared);
        }
        (owner, receiver)
    };
    if coordinator.is_some() {
        println!("Watching save file for live updates.\n");
    } else {
        println!();
    }

    #[cfg(feature = "http")]
    let mcp_server = {
        let address = mcp_addr.expect("HTTP-enabled REPL has a bind address");
        let server = mcp::spawn_mcp_background_with_routed_updates_and_save_scope(
            active_model.clone(),
            address,
            Some(mcp_updates),
            save_scope.clone(),
        )?;
        let address = server.local_addr();
        let base = format!("http://{address}");
        eprintln!("MCP server listening on {base}");
        eprintln!("MCP endpoint: {base}/mcp");
        eprintln!("Health check: {base}/health");
        eprintln!("MCP info: {base}/mcp-info");
        server
    };

    let completions = build_model_completions(&model.blocking_read());
    let completer = Box::new(CopilotCompleter::new(completions));
    let editor = build_editor(completer);
    let mut session = SessionState::from_model(&model.blocking_read());
    session.sync_from_model(&model.blocking_read());
    if let Some(warp_range) = config.defaults.warp_range {
        session.set_warp_range(warp_range);
    }
    let mut generation = ReplGeneration {
        model,
        active_model,
        selection,
        coordinator,
        updates: repl_updates,
        session,
        editor,
    };
    let mut prompt = CopilotPrompt::new(prompt_state(&generation.session, &generation.selection));

    loop {
        if let Some(ref receiver) = generation.updates {
            for note in drain_applied_notifications(receiver) {
                println!("{note}");
            }
        }

        sync_session_before_prompt(&generation.model, &mut generation.session);
        prompt.update(prompt_state(&generation.session, &generation.selection));
        match generation.editor.read_line(&prompt) {
            Ok(Signal::Success(line)) => match commands::parse_line(&line) {
                Ok(Some(action)) => {
                    if matches!(action, commands::Action::Exit | commands::Action::Quit) {
                        break;
                    }
                    if matches!(action, commands::Action::Map) {
                        let snapshot =
                            capture_map_snapshot(&generation.model, &mut generation.session);
                        if let Err(e) = map::run_map_snapshot(snapshot) {
                            eprintln!("Map error: {e}");
                        }
                        continue;
                    }
                    if let commands::Action::Saves = action {
                        print!("{}", format_saves(&generation.selection));
                        continue;
                    }
                    if let commands::Action::Use {
                        selector,
                        account,
                        slot,
                    } = &action
                    {
                        let store = RegistryStore::new(None).map_err(|e| e.to_string());
                        match store.and_then(|store| {
                            let resolved =
                                if selector.is_none() && account.is_none() && slot.is_none() {
                                    choose_selection(&store).map_err(|e| e.to_string())?
                                } else {
                                    store
                                        .resolve_selection(&SelectionRequest {
                                            profile: selector.clone(),
                                            account: account.clone(),
                                            slot: *slot,
                                        })
                                        .map_err(|e| e.to_string())
                                        .map(Some)?
                                };
                            let Some(resolved) = resolved else {
                                return Ok(None);
                            };
                            generation
                                .prepare_and_switch(
                                    &store,
                                    resolved,
                                    &config,
                                    no_cache,
                                    &watch_config,
                                    #[cfg(feature = "http")]
                                    &mut mcp_update_owner,
                                )
                                .map(Some)
                        }) {
                            Ok(Some((_new_selection, message))) => {
                                println!("{message}");
                            }
                            Ok(None) => println!(
                                "Save selection cancelled; {} remains active.",
                                generation.selection.display_label
                            ),
                            Err(error) => eprintln!("Could not switch saves: {error}"),
                        }
                        continue;
                    }
                    if matches!(action, commands::Action::Status) {
                        let reference = generation
                            .session
                            .position
                            .as_ref()
                            .map(|position| position.label())
                            .unwrap_or_else(|| "unavailable".into());
                        let context = generation
                            .selection
                            .active_context
                            .as_deref()
                            .unwrap_or("unavailable");
                        println!(
                            "Active save: {} | in-game context: {} | galaxy/reference: {} / {}\n{}",
                            generation.selection.display_label,
                            context,
                            generation.session.galaxy.name,
                            reference,
                            generation.session.format_status()
                        );
                        continue;
                    }
                    let result = {
                        let mut guard = generation.model.blocking_write();
                        dispatch_repl_action(&action, &mut guard, &mut generation.session)
                    };
                    match result {
                        Ok(output) if !output.is_empty() => print!("{output}"),
                        Ok(_) => {}
                        Err(error) => eprintln!("Error: {error}"),
                    }
                }
                Ok(None) => {}
                Err(e) => eprintln!("{e}"),
            },
            Ok(Signal::CtrlD | Signal::CtrlC) => {
                break;
            }
            Err(e) => {
                eprintln!("Input error: {e}");
                break;
            }
        }
    }

    #[cfg(feature = "http")]
    if let Err(error) = mcp_server.shutdown() {
        let _ = writeln!(io::stderr().lock(), "Warning: MCP shutdown failed: {error}");
    }
    drop(generation.coordinator);
    println!("Goodbye!");
    Ok(())
}

fn dispatch_repl_action(
    action: &commands::Action,
    model: &mut GalaxyModel,
    session: &mut SessionState,
) -> Result<String, String> {
    session.sync_from_model(model);
    dispatch::dispatch(action, model, session)
}

fn prompt_state(session: &SessionState, selection: &ResolvedSelection) -> PromptState {
    let mut state = PromptState::from_session(session);
    state.active_save_label = Some(selection.display_label.clone());
    state
}

fn sync_session_before_prompt(model: &RwLock<GalaxyModel>, session: &mut SessionState) {
    let guard = model.blocking_read();
    session.sync_from_model(&guard);
}

const COMPLETION_MENU_NAME: &str = "completion_menu";

fn completion_keybindings() -> Keybindings {
    let mut keybindings = default_emacs_keybindings();
    keybindings.add_binding(
        KeyModifiers::NONE,
        KeyCode::Tab,
        ReedlineEvent::UntilFound(vec![
            ReedlineEvent::Menu(COMPLETION_MENU_NAME.to_string()),
            ReedlineEvent::MenuNext,
        ]),
    );
    keybindings
}

fn build_editor(completer: Box<CopilotCompleter>) -> Reedline {
    let editor = Reedline::create()
        .with_completer(completer)
        .with_menu(ReedlineMenu::EngineCompleter(Box::new(
            ColumnarMenu::default().with_name(COMPLETION_MENU_NAME),
        )))
        .with_edit_mode(Box::new(Emacs::new(completion_keybindings())))
        .with_quick_completions(true);

    if let Err(e) = paths::ensure_data_dir() {
        eprintln!("Warning: could not create data directory: {e}");
        return editor;
    }

    let history = match FileBackedHistory::with_file(1000, paths::history_path()) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("Warning: could not load history: {e}");
            return editor;
        }
    };

    editor.with_history(Box::new(history))
}

fn build_model_completions(model: &GalaxyModel) -> ModelCompletions {
    let base_names: Vec<String> = model.bases.values().map(|b| b.name.clone()).collect();
    let system_names: Vec<String> = model
        .systems
        .values()
        .filter_map(|s| s.name.clone())
        .collect();

    ModelCompletions {
        base_names,
        system_names,
    }
}

fn resolve_save_path(
    cli: &Cli,
    config: &Config,
) -> Result<Option<nms_save::profiles::ResolvedSelection>, Box<dyn std::error::Error>> {
    use nms_save::profiles::{RegistryStore, SelectionOrigin, SelectionRequest};

    if cli.save.is_some() && (cli.profile.is_some() || cli.account.is_some()) {
        return Err("--save cannot be combined with --profile or --account".into());
    }
    if cli.profile.is_some() && (cli.account.is_some() || cli.slot.is_some()) {
        return Err("--profile cannot be combined with --account or --slot".into());
    }
    if cli.setup && (cli.profile.is_some() || cli.account.is_some() || cli.slot.is_some()) {
        return Err("--setup cannot be combined with --profile, --account, or --slot".into());
    }
    // 1. CLI arg (explicit, highest priority)
    if let Some(p) = cli.save.clone() {
        return Ok(Some(nms_save::profiles::ResolvedSelection::exact_path(
            p,
            SelectionOrigin::ExactPath,
        )));
    }

    if cli.account.is_some() && cli.slot.is_none() {
        return Err("--account requires --slot 1-15".into());
    }
    let store = RegistryStore::new(None)?;

    if cli.profile.is_some() || cli.account.is_some() || cli.slot.is_some() {
        return Ok(Some(store.resolve_selection(&SelectionRequest {
            profile: cli.profile.clone(),
            account: cli.account.clone(),
            slot: cli.slot,
        })?));
    }

    // 2. Explicit interactive setup
    if cli.setup {
        if cli.headless || !io::stdin().is_terminal() {
            eprintln!(
                "Interactive setup requires a non-headless terminal. Configure manually in ~/.nms-copilot/config.toml or use: nms-copilot --save /path/to/save.hg"
            );
            std::process::exit(1);
        }
        return choose_and_remember(&store);
    }

    // 3. Environment selectors are exact one-shot overrides and are never migrated.
    if let Some(p) = environment_save_path()? {
        return Ok(Some(nms_save::profiles::ResolvedSelection::exact_path(
            p,
            SelectionOrigin::ExactPath,
        )));
    }

    // 4. Legacy TOML selection is migrated with its receipt in one registry transaction.
    let legacy = nms_save::profiles::LegacySaveSettings {
        path: config
            .save
            .path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        dir: config
            .save
            .dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        file: config
            .save
            .file
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
    };
    if legacy.path.is_some() || legacy.dir.is_some() || legacy.file.is_some() {
        return Ok(store.resolve_legacy_selection(&legacy, || {
            nms_save::profiles::selection::resolve_legacy_target(&legacy)
        })?);
    }

    // 5. Reopen a deliberate choice or accept a sole current candidate.
    match store.resolve_selection(&SelectionRequest::default()) {
        Ok(selection) => Ok(Some(selection)),
        Err(
            error @ (nms_save::profiles::ProfileError::SelectionAmbiguous(_)
            | nms_save::profiles::ProfileError::SelectionRequired(_)),
        ) if !cli.headless && io::stdin().is_terminal() => {
            let choices = store.available_selections()?;
            if choices.len() > 1 {
                choose_and_remember(&store)
            } else if choices.len() == 1
                && matches!(
                    error,
                    nms_save::profiles::ProfileError::SelectionAmbiguous(_)
                )
            {
                Err("save selection changed while opening the chooser; retry startup".into())
            } else {
                Err(error.into())
            }
        }
        Err(error) => Err(error.into()),
    }
}

fn environment_save_path() -> Result<Option<PathBuf>, Box<dyn std::error::Error>> {
    use std::io;

    if let Ok(path) = std::env::var("NMS_SAVE_FILE") {
        return Ok(Some(PathBuf::from(path)));
    }
    if let Ok(directory) = std::env::var("NMS_SAVE_DIR") {
        let directory = PathBuf::from(directory);
        return nms_save::locate::find_most_recent_save_in(&directory)
            .map(|save| Some(save.path().to_path_buf()))
            .map_err(|error| io::Error::new(io::ErrorKind::NotFound, format!("NMS_SAVE_DIR could not resolve a save in its account directory; repair the path or use --save PATH ({error})")).into());
    }
    Ok(None)
}

fn choose_and_remember(
    store: &nms_save::profiles::RegistryStore,
) -> Result<Option<nms_save::profiles::ResolvedSelection>, Box<dyn std::error::Error>> {
    choose_selection(store)?
        .map(|choice| {
            let mut selected = store.use_observed_selection(&choice)?;
            if let Some(warning) = selected.durability_warning {
                eprintln!("Warning: {warning}");
            }
            selected.durability_warning = None;
            Ok(selected)
        })
        .transpose()
}

fn choose_selection(
    store: &nms_save::profiles::RegistryStore,
) -> Result<Option<nms_save::profiles::ResolvedSelection>, Box<dyn std::error::Error>> {
    let choices = store.available_selections()?;
    if choices.is_empty() {
        return Err(
            "no readable local saves are available; register a save root or use --save PATH".into(),
        );
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("the save chooser requires interactive stdin and stderr terminals; provide --profile, --account/--slot, or --save PATH".into());
    }
    eprintln!("Choose a save (Up/Down, Enter to confirm, Esc or Ctrl-C to cancel):");
    for (index, choice) in choices.iter().enumerate() {
        eprintln!("  {}. {}", index + 1, choice.display_label);
    }
    eprint!("Use ↑/↓, then Enter: ");
    io::stderr().flush()?;
    let _raw_mode = RawModeGuard::enable()?;
    let mut selected = None;
    loop {
        match event::read()? {
            Event::Key(key) if key.kind == crossterm::event::KeyEventKind::Press => {
                if key.code == KeyCode::Esc
                    || (key.code == KeyCode::Char('c')
                        && key.modifiers.contains(KeyModifiers::CONTROL))
                {
                    eprintln!();
                    return Ok(None);
                }
                match key.code {
                    KeyCode::Up => {
                        selected = Some(selected.map_or(choices.len() - 1, |index| {
                            (index + choices.len() - 1) % choices.len()
                        }))
                    }
                    KeyCode::Down => {
                        selected = Some(selected.map_or(0, |index| (index + 1) % choices.len()))
                    }
                    KeyCode::Enter if selected.is_some() => break,
                    _ => {}
                }
                if let Some(index) = selected {
                    eprint!(
                        "\rSelected: {}. {}  ",
                        index + 1,
                        choices[index].display_label
                    );
                } else {
                    eprint!("\rNo save selected yet; use Up/Down.  ");
                }
                io::stderr().flush()?;
            }
            _ => {}
        }
    }
    let index = selected.ok_or("no save selected")?;
    eprintln!();
    drop(_raw_mode);
    Ok(Some(choices[index].clone()))
}

struct RawModeGuard;

impl RawModeGuard {
    fn enable() -> std::io::Result<Self> {
        enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

fn load_model(
    save_path: Option<PathBuf>,
    cache_path: &Path,
    no_cache: bool,
) -> Result<(GalaxyModel, bool, u32), Box<dyn std::error::Error>> {
    let save = save_path.ok_or("no save file path resolved")?;
    let result = nms_cache::load_or_rebuild(cache_path, &save, no_cache)?;
    Ok((result.model, result.was_cached, result.save_version))
}

/// Pin an existing source path to its physical target before loading it.
///
/// A symlink selector is allowed for user-facing selection, but it is mutable
/// and therefore must not be retained as the identity of an already-loaded
/// model. `None` means the caller may still attempt checked exact-file loading,
/// but must not project an active inventory match from that unverified path.
fn pin_physical_source(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

fn configured_watcher(config: &Config, save_path: Option<&Path>) -> Option<WatchConfig> {
    if !config.watch_enabled() {
        return None;
    }

    Some(WatchConfig {
        save_path: save_path?.to_path_buf(),
        debounce: config.watch_debounce(),
    })
}

fn effective_cache_path(
    config: &Config,
    selection: &ResolvedSelection,
    physical_source: Option<&Path>,
) -> PathBuf {
    let existing_path = if let Some(replica_id) = selection.replica_id {
        if let Some(configured) = config.cache.path.as_ref() {
            return configured
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("profiles-cache")
                .join(replica_id.to_string())
                .join(save_cache_namespace(&selection.path))
                .join("galaxy.rkyv");
        }
        return paths::cache_path_for_replica(
            &replica_id.to_string(),
            save_cache_namespace(&selection.path),
        );
    } else {
        config.cache_path_for(Some(&selection.path))
    };

    if !path_has_symlink_component(&selection.path) {
        return existing_path;
    }
    let Some(physical_source) = physical_source else {
        // Callers disable cache I/O when the physical source cannot be pinned.
        return existing_path;
    };
    let anchor = existing_path.parent().unwrap_or_else(|| Path::new("."));
    anchor
        .join("physical-source")
        .join(physical_path_digest(physical_source))
        .join("galaxy.rkyv")
}

fn path_has_symlink_component(path: &Path) -> bool {
    let mut current = if path.is_absolute() {
        PathBuf::new()
    } else {
        std::env::current_dir().unwrap_or_default()
    };
    for component in path.components() {
        match component {
            std::path::Component::Prefix(prefix) => {
                current.push(prefix.as_os_str());
                continue;
            }
            std::path::Component::RootDir => {
                current.push(component.as_os_str());
                continue;
            }
            std::path::Component::CurDir => continue,
            std::path::Component::ParentDir => {
                current.push(component.as_os_str());
                continue;
            }
            std::path::Component::Normal(name) => current.push(name),
        }
        if is_platform_path_alias(&current) {
            continue;
        }
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => return true,
            Ok(_) => {}
            Err(_) => return true,
        }
    }
    false
}

fn is_platform_path_alias(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    if path == Path::new("/var") || path == Path::new("/tmp") {
        return true;
    }
    let _ = path;
    false
}

fn physical_path_digest(path: &Path) -> String {
    use sha2::{Digest, Sha256};

    let digest = Sha256::digest(path.as_os_str().as_encoded_bytes());
    format!("{:x}", digest)
}

fn save_cache_namespace(save_path: &Path) -> &std::ffi::OsStr {
    save_path
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("save"))
}

fn start_coordinator(
    model: Arc<RwLock<GalaxyModel>>,
    watch: WatchConfig,
    cache: Option<PathBuf>,
    selection: &ResolvedSelection,
) -> Result<LiveSaveCoordinator, nms_copilot::coordinator::CoordinatorStartError> {
    LiveSaveCoordinator::start_registered(model, watch, cache, selection.known_native_identity())
}

fn observed_file_hint(path: &Path) -> std::io::Result<(u64, Option<std::time::SystemTime>)> {
    let metadata = std::fs::metadata(path)?;
    Ok((metadata.len(), metadata.modified().ok()))
}

struct ReplStartOptions {
    was_cached: bool,
    watch_config: Option<WatchConfig>,
    cache_path: PathBuf,
    no_cache: bool,
    active_source_path: Option<PathBuf>,
    mcp_addr: Option<SocketAddr>,
}

struct ReplGeneration {
    model: Arc<RwLock<GalaxyModel>>,
    active_model: mcp::ActiveModel,
    selection: ResolvedSelection,
    coordinator: Option<LiveSaveCoordinator>,
    updates: Option<std::sync::mpsc::Receiver<nms_mcp::AppliedSaveUpdate>>,
    session: SessionState,
    editor: Reedline,
}

impl ReplGeneration {
    fn prepare_and_switch(
        &mut self,
        store: &RegistryStore,
        resolved: ResolvedSelection,
        config: &Config,
        no_cache: bool,
        watch_template: &Option<WatchConfig>,
        #[cfg(feature = "http")] mcp_update_owner: &mut McpUpdateOwner,
    ) -> Result<(ResolvedSelection, String), String> {
        let pinned_source_path = pin_physical_source(&resolved.path);
        if watch_template.is_some() && pinned_source_path.is_none() {
            return Err(
                "could not identify the selected save's physical path; the current save remains active".into(),
            );
        }
        let model_source_path = pinned_source_path
            .clone()
            .unwrap_or_else(|| resolved.path.clone());
        let before = observed_file_hint(&model_source_path)
            .map_err(|e| format!("could not inspect selected save: {e}"))?;
        let cache_path = effective_cache_path(config, &resolved, pinned_source_path.as_deref());
        // Candidate construction is deliberately cold: load_or_rebuild otherwise
        // writes a cache before the selection transaction can commit.
        let (candidate, _, _) = load_model(Some(model_source_path.clone()), &cache_path, true)
            .map_err(|e| format!("could not parse selected save: {e}"))?;
        if observed_file_hint(&model_source_path)
            .map_err(|e| format!("could not recheck selected save: {e}"))?
            != before
        {
            return Err("selected save changed while preparing it; retry `use`".into());
        }

        let candidate_model = Arc::new(RwLock::new(candidate));
        let mut candidate_session = SessionState::from_model(&candidate_model.blocking_read());
        if let Some(warp_range) = config.defaults.warp_range {
            candidate_session.set_warp_range(warp_range);
        }
        let completer = Box::new(CopilotCompleter::new(build_model_completions(
            &candidate_model.blocking_read(),
        )));
        let candidate_watch = watch_template.as_ref().map(|watch| WatchConfig {
            save_path: model_source_path.clone(),
            debounce: watch.debounce,
        });
        let candidate_coordinator = candidate_watch.and_then(|watch| {
            let live_cache =
                (!no_cache && pinned_source_path.is_some()).then(|| cache_path.clone());
            match LiveSaveCoordinator::start_registered_paused(
                Arc::clone(&candidate_model),
                watch,
                live_cache,
                resolved.known_native_identity(),
            ) {
                Ok(coordinator) => Some(coordinator),
                Err(error) => {
                    eprintln!("Could not start watcher for selected save: {error}");
                    None
                }
            }
        });
        if watch_template.is_some() && candidate_coordinator.is_none() {
            return Err(
                "could not start the selected save watcher; the current save remains active".into(),
            );
        }
        let candidate_updates = candidate_coordinator
            .as_ref()
            .map(LiveSaveCoordinator::subscribe);
        #[cfg(feature = "http")]
        let candidate_mcp_updates = candidate_coordinator
            .as_ref()
            .map(LiveSaveCoordinator::subscribe);
        #[cfg(feature = "http")]
        let prepared_mcp_bridge = candidate_mcp_updates
            .map(|receiver| mcp_update_owner.prepare(receiver, mcp_update_owner.next_generation()))
            .transpose()
            .map_err(|e| format!("could not prepare MCP update routing: {e}"))?;

        // This is the only durable mutation. The selected physical observation is
        // revalidated under the registry lock before it replaces the remembered
        // choice. No fallible work follows publication.
        let committed = store
            .use_observed_selection(&resolved)
            .map_err(|e| format!("could not remember selected save: {e}"))?;
        #[cfg(feature = "http")]
        let retired_mcp_bridge = mcp_update_owner.invalidate();
        self.active_model.replace_with_selection(
            Arc::clone(&candidate_model),
            committed.replica_id.map(|id| id.to_string()),
            pinned_source_path.clone(),
        );
        self.model = candidate_model;
        self.session = candidate_session;
        let old_editor = std::mem::replace(&mut self.editor, Reedline::create());
        self.editor = old_editor.with_completer(completer);
        let old_coordinator = std::mem::replace(&mut self.coordinator, candidate_coordinator);
        self.updates = candidate_updates;
        drop(old_coordinator);
        #[cfg(feature = "http")]
        {
            if let Some(bridge) = retired_mcp_bridge {
                let _ = bridge.join();
            }
            if let Some(bridge) = prepared_mcp_bridge {
                mcp_update_owner.install(bridge);
            }
        }
        if let Some(active) = self.coordinator.as_ref() {
            active.activate();
        }

        let position = if self.session.position.is_some() {
            "followed its player position"
        } else {
            "has no player position"
        };
        let bases = self.model.blocking_read().bases.len();
        self.selection = committed.clone();
        let durability_warning = committed
            .durability_warning
            .map(|warning| format!("\nWarning: {warning}"))
            .unwrap_or_default();
        Ok((
            committed.clone(),
            format!(
                "Now using {} — {} systems, {} planets, {} bases; {position}. Save-dependent query results and manual position, biome, galaxy, and range overrides were reset; configured range defaults were reapplied.{durability_warning}\n",
                committed.display_label,
                self.session.system_count,
                self.session.planet_count,
                bases,
            ),
        ))
    }
}

#[cfg(feature = "http")]
struct McpUpdateOwner {
    sender: std::sync::mpsc::Sender<nms_mcp::RoutedAppliedSaveUpdate>,
    generation: Arc<AtomicU64>,
    forwarder: Option<std::thread::JoinHandle<()>>,
}

#[cfg(feature = "http")]
struct PreparedMcpBridge {
    token: u64,
    worker: Option<std::thread::JoinHandle<()>>,
}

#[cfg(feature = "http")]
impl McpUpdateOwner {
    fn new() -> (
        Self,
        std::sync::mpsc::Receiver<nms_mcp::RoutedAppliedSaveUpdate>,
    ) {
        let (sender, receiver) = std::sync::mpsc::channel();
        (
            Self {
                sender,
                generation: Arc::new(AtomicU64::new(0)),
                forwarder: None,
            },
            receiver,
        )
    }

    fn invalidate(&mut self) -> Option<std::thread::JoinHandle<()>> {
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.forwarder.take()
    }

    fn next_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire).wrapping_add(1)
    }

    fn prepare(
        &self,
        receiver: std::sync::mpsc::Receiver<nms_mcp::AppliedSaveUpdate>,
        token: u64,
    ) -> std::io::Result<PreparedMcpBridge> {
        let sender = self.sender.clone();
        let generation = Arc::clone(&self.generation);
        let worker = std::thread::Builder::new()
            .name("nms-mcp-active-updates".into())
            .spawn(move || {
                while let Ok(update) = receiver.recv() {
                    if generation.load(Ordering::Acquire) == token
                        && sender
                            .send(nms_mcp::RoutedAppliedSaveUpdate {
                                generation: token,
                                update,
                            })
                            .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(PreparedMcpBridge {
            token,
            worker: Some(worker),
        })
    }

    fn install(&mut self, mut bridge: PreparedMcpBridge) {
        self.generation.store(bridge.token, Ordering::Release);
        self.forwarder = bridge.worker.take();
    }
}

fn format_saves(active: &ResolvedSelection) -> String {
    let store = match RegistryStore::new(None) {
        Ok(store) => store,
        Err(error) => return format!("Save inventory unavailable: {error}"),
    };
    let (report, choices) = match (store.list(), store.available_selections()) {
        (Ok(report), Ok(choices)) => (report, choices),
        (Err(error), _) | (_, Err(error)) => return format!("Save inventory unavailable: {error}"),
    };
    format_saves_inventory(&report, &choices, active)
}

fn format_saves_inventory(
    report: &nms_save::profiles::ProfilesReport,
    choices: &[ResolvedSelection],
    active: &ResolvedSelection,
) -> String {
    if report.replicas.is_empty() {
        return if choices.is_empty() {
            "No readable registered or host saves are available.\n".into()
        } else {
            choices
                .iter()
                .map(|choice| {
                    format!(
                        "{}  {}\n",
                        if choice.path == active.path { "*" } else { " " },
                        sanitize_terminal_label(&choice.display_label)
                    )
                })
                .collect()
        };
    }
    let mut rows = Vec::new();
    for replica in &report.replicas {
        let available = choices
            .iter()
            .find(|choice| choice.replica_id == Some(replica.id));
        let profile = report
            .profiles
            .iter()
            .find(|row| row.id == replica.effective_profile_id);
        let label = if let Some(available) = available {
            available.display_label.as_str()
        } else {
            let label = profile
                .and_then(|row| row.alias.as_deref())
                .or_else(|| profile.map(|row| row.display_name.as_str()))
                .unwrap_or(&replica.in_game_name);
            if label.is_empty() {
                profile
                    .map(|row| row.display_name.as_str())
                    .unwrap_or("Unnamed save")
            } else {
                label
            }
        };
        let label = sanitize_terminal_label(label);
        let profile_id = profile
            .map(|row| row.id.to_string())
            .unwrap_or_else(|| "unknown".into());
        let account = report
            .accounts
            .iter()
            .find(|row| row.id == replica.account_id)
            .and_then(|row| row.alias.as_deref().or(Some(row.relative_path.as_str())))
            .unwrap_or("local account");
        let account = sanitize_terminal_label(account);
        let slot = available
            .and_then(|choice| choice.slot)
            .unwrap_or(replica.slot);
        let unresolved_slot = report.slots.iter().find(|slot| {
            slot.replica_id == Some(replica.id)
                && slot.status.to_ascii_lowercase().contains("conflict")
        });
        let state = if replica.retired {
            "retired"
        } else if available.is_some() {
            replica.status.as_str()
        } else if let Some(slot) = unresolved_slot {
            slot.status.as_str()
        } else {
            "unavailable"
        };
        let is_active = active.replica_id == Some(replica.id);
        let row = if available.is_some() {
            format!(
                "{} {} [{}; profile {}; replica {}]",
                if is_active { "*" } else { " " },
                label,
                state,
                profile_id,
                replica.id
            )
        } else {
            format!(
                "{} {} — {} slot {} [{}; profile {}; replica {}]",
                if is_active { "*" } else { " " },
                label,
                account,
                slot,
                state,
                profile_id,
                replica.id
            )
        };
        rows.push(row);
    }
    for choice in choices.iter().filter(|choice| {
        choice.replica_id.is_none()
            || !report
                .replicas
                .iter()
                .any(|replica| Some(replica.id) == choice.replica_id)
    }) {
        rows.push(format!(
            "{} {} [available host save]",
            if choice.path == active.path { "*" } else { " " },
            sanitize_terminal_label(&choice.display_label)
        ));
    }
    rows.extend(
        report
            .slots
            .iter()
            .filter(|slot| slot.replica_id.is_none())
            .map(|slot| {
                format!(
                    "  slot {} [{}]",
                    slot.slot,
                    sanitize_terminal_label(&slot.status)
                )
            }),
    );
    for account in report.accounts.iter().filter(|account| {
        !report
            .replicas
            .iter()
            .any(|replica| replica.account_id == account.id)
    }) {
        rows.push(format!(
            "  {} [empty]",
            sanitize_terminal_label(account.alias.as_deref().unwrap_or(&account.relative_path))
        ));
    }
    rows.join("\n") + "\n"
}

fn sanitize_terminal_label(value: &str) -> String {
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

/// Parse MCP transport for headless mode.
///
/// If `--http <addr>` is specified, uses HTTP. Otherwise defaults to stdio.
fn parse_mcp_transport(cli: &Cli, config: &Config) -> mcp::Transport {
    #[cfg(feature = "http")]
    if cli.http.is_some() {
        mcp::Transport::Http(mcp_http_addr(cli, config))
    } else {
        mcp::Transport::Stdio
    }
    #[cfg(not(feature = "http"))]
    {
        let _ = (cli, config);
        mcp::Transport::Stdio
    }
}

#[cfg(feature = "http")]
fn mcp_http_addr(cli: &Cli, config: &Config) -> SocketAddr {
    match cli.http {
        Some(Some(addr)) => addr,
        Some(None) => DEFAULT_MCP_HTTP_ADDR
            .parse()
            .expect("default MCP HTTP address is valid"),
        None => config.mcp_http_addr(),
    }
}

fn mcp_http_url(addr: SocketAddr, path: &str) -> String {
    format!("http://{addr}{path}")
}

#[derive(Debug, Serialize)]
struct SmokeReport {
    url: String,
    health_url: String,
    health_status: u16,
    server_name: String,
    server_version: String,
    session_id: String,
    tool_count: usize,
    tools: Vec<String>,
}

fn run_mcp_smoke(url: &str, json: bool) -> Result<(), SmokeError> {
    let endpoint = HttpEndpoint::parse(url)?;
    let health_endpoint = endpoint.with_path("/health");
    let health = http_request(&health_endpoint, HttpMethod::Get, &[], None)?;
    if health.status != 200 {
        return Err(SmokeError::UnexpectedStatus {
            context: "health check",
            status: health.status,
            body: health.body_text(),
        });
    }

    let init_body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": {
                "name": "nms-copilot-smoke",
                "version": env!("CARGO_PKG_VERSION")
            }
        }
    })
    .to_string();
    let init = mcp_post(&endpoint, None, &init_body)?;
    if init.status != 200 {
        return Err(SmokeError::UnexpectedStatus {
            context: "initialize",
            status: init.status,
            body: init.body_text(),
        });
    }
    let session_id = init
        .header("mcp-session-id")
        .ok_or(SmokeError::MissingSessionId)?
        .to_string();
    let init_messages = sse_json_messages(&init.body_text())?;
    let init_result = init_messages
        .iter()
        .find(|message| message.get("id").and_then(Value::as_i64) == Some(1))
        .and_then(|message| message.get("result"))
        .ok_or(SmokeError::MissingJsonRpcResult("initialize"))?;
    let server_info = init_result
        .get("serverInfo")
        .ok_or(SmokeError::MissingField("serverInfo"))?;
    let server_name = json_string_field(server_info, "name")?.to_string();
    let server_version = json_string_field(server_info, "version")?.to_string();

    let initialized_body = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized",
        "params": {}
    })
    .to_string();
    let initialized = mcp_post(&endpoint, Some(&session_id), &initialized_body)?;
    if initialized.status != 202 {
        return Err(SmokeError::UnexpectedStatus {
            context: "notifications/initialized",
            status: initialized.status,
            body: initialized.body_text(),
        });
    }

    let tools_body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    })
    .to_string();
    let tools_response = mcp_post(&endpoint, Some(&session_id), &tools_body)?;
    if tools_response.status != 200 {
        return Err(SmokeError::UnexpectedStatus {
            context: "tools/list",
            status: tools_response.status,
            body: tools_response.body_text(),
        });
    }
    let tools_messages = sse_json_messages(&tools_response.body_text())?;
    let tools_result = tools_messages
        .iter()
        .find(|message| message.get("id").and_then(Value::as_i64) == Some(2))
        .and_then(|message| message.get("result"))
        .ok_or(SmokeError::MissingJsonRpcResult("tools/list"))?;
    let tools = tools_result
        .get("tools")
        .and_then(Value::as_array)
        .ok_or(SmokeError::MissingField("tools"))?
        .iter()
        .map(|tool| json_string_field(tool, "name").map(str::to_string))
        .collect::<Result<Vec<_>, _>>()?;

    let report = SmokeReport {
        url: endpoint.to_url(),
        health_url: health_endpoint.to_url(),
        health_status: health.status,
        server_name,
        server_version,
        session_id,
        tool_count: tools.len(),
        tools,
    };

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(SmokeError::Json)?
        );
    } else {
        println!(
            "MCP HTTP smoke passed: {} v{}",
            report.server_name, report.server_version
        );
        println!("Health: {} ({})", report.health_status, report.health_url);
        println!("Endpoint: {}", report.url);
        println!("Session: {}", report.session_id);
        println!("Tools: {}", report.tool_count);
        for tool in &report.tools {
            println!("  - {tool}");
        }
    }

    Ok(())
}

fn json_string_field<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, SmokeError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(SmokeError::MissingField(field))
}

fn mcp_post(
    endpoint: &HttpEndpoint,
    session_id: Option<&str>,
    body: &str,
) -> Result<HttpResponse, SmokeError> {
    let mut headers = vec![
        ("Content-Type", "application/json"),
        ("Accept", "application/json, text/event-stream"),
    ];
    if let Some(session_id) = session_id {
        headers.push(("Mcp-Session-Id", session_id));
    }
    http_request(endpoint, HttpMethod::Post, &headers, Some(body))
}

#[derive(Debug, Clone, Copy)]
enum HttpMethod {
    Get,
    Post,
}

impl HttpMethod {
    fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct HttpEndpoint {
    host: String,
    port: u16,
    path: String,
}

impl HttpEndpoint {
    fn parse(url: &str) -> Result<Self, SmokeError> {
        let rest = url
            .strip_prefix("http://")
            .ok_or_else(|| SmokeError::InvalidUrl(url.to_string()))?;
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        if authority.is_empty() {
            return Err(SmokeError::InvalidUrl(url.to_string()));
        }
        let (host, port) = authority
            .rsplit_once(':')
            .map(|(host, port)| {
                let port = port
                    .parse::<u16>()
                    .map_err(|_| SmokeError::InvalidUrl(url.to_string()))?;
                Ok((host, port))
            })
            .unwrap_or_else(|| Ok((authority, 80)))?;
        if host.is_empty() {
            return Err(SmokeError::InvalidUrl(url.to_string()));
        }
        Ok(Self {
            host: host.to_string(),
            port,
            path: format!("/{path}"),
        })
    }

    fn socket_addr(&self) -> Result<SocketAddr, SmokeError> {
        (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(SmokeError::Io)?
            .next()
            .ok_or_else(|| SmokeError::InvalidUrl(self.to_url()))
    }

    fn host_header(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    fn to_url(&self) -> String {
        format!("http://{}:{}{}", self.host, self.port, self.path)
    }

    fn with_path(&self, path: &str) -> Self {
        Self {
            host: self.host.clone(),
            port: self.port,
            path: path.to_string(),
        }
    }
}

#[derive(Debug)]
struct HttpResponse {
    status: u16,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

impl HttpResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn http_request(
    endpoint: &HttpEndpoint,
    method: HttpMethod,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> Result<HttpResponse, SmokeError> {
    let mut stream = TcpStream::connect_timeout(&endpoint.socket_addr()?, Duration::from_secs(5))
        .map_err(SmokeError::Io)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(SmokeError::Io)?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(SmokeError::Io)?;

    let body = body.unwrap_or("");
    let mut request = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        method.as_str(),
        endpoint.path,
        endpoint.host_header()
    );
    for (name, value) in headers {
        request.push_str(name);
        request.push_str(": ");
        request.push_str(value);
        request.push_str("\r\n");
    }
    if !body.is_empty() {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    request.push_str(body);

    stream
        .write_all(request.as_bytes())
        .map_err(SmokeError::Io)?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(SmokeError::Io)?;
    parse_http_response(&response)
}

fn parse_http_response(response: &[u8]) -> Result<HttpResponse, SmokeError> {
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or(SmokeError::InvalidHttpResponse)?;
    let (head, body) = response.split_at(split + 4);
    let head = std::str::from_utf8(head).map_err(|_| SmokeError::InvalidHttpResponse)?;
    let mut lines = head.lines();
    let status_line = lines.next().ok_or(SmokeError::InvalidHttpResponse)?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .ok_or(SmokeError::InvalidHttpResponse)?
        .parse::<u16>()
        .map_err(|_| SmokeError::InvalidHttpResponse)?;

    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let body = if headers
        .get("transfer-encoding")
        .is_some_and(|value| value.eq_ignore_ascii_case("chunked"))
    {
        decode_chunked(body)?
    } else {
        body.to_vec()
    };

    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

fn decode_chunked(mut body: &[u8]) -> Result<Vec<u8>, SmokeError> {
    let mut decoded = Vec::new();
    loop {
        let line_end = body
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or(SmokeError::InvalidChunkedResponse)?;
        let size_line = std::str::from_utf8(&body[..line_end])
            .map_err(|_| SmokeError::InvalidChunkedResponse)?;
        let size_hex = size_line.split(';').next().unwrap_or(size_line);
        let size = usize::from_str_radix(size_hex.trim(), 16)
            .map_err(|_| SmokeError::InvalidChunkedResponse)?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Ok(decoded);
        }
        if body.len() < size + 2 || &body[size..size + 2] != b"\r\n" {
            return Err(SmokeError::InvalidChunkedResponse);
        }
        decoded.extend_from_slice(&body[..size]);
        body = &body[size + 2..];
    }
}

fn sse_json_messages(body: &str) -> Result<Vec<Value>, SmokeError> {
    let mut messages = Vec::new();
    for event in body.split("\n\n") {
        let mut data = String::new();
        for line in event.lines() {
            if let Some(value) = line.strip_prefix("data:") {
                data.push_str(value.trim_start());
            }
        }
        let trimmed = data.trim();
        if trimmed.starts_with('{') {
            messages.push(serde_json::from_str(trimmed).map_err(SmokeError::Json)?);
        }
    }
    Ok(messages)
}

#[derive(Debug)]
enum SmokeError {
    InvalidUrl(String),
    Io(std::io::Error),
    InvalidHttpResponse,
    InvalidChunkedResponse,
    Json(serde_json::Error),
    MissingSessionId,
    MissingJsonRpcResult(&'static str),
    MissingField(&'static str),
    UnexpectedStatus {
        context: &'static str,
        status: u16,
        body: String,
    },
}

impl fmt::Display for SmokeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(url) => write!(f, "invalid HTTP URL: {url}"),
            Self::Io(e) => write!(f, "{e}"),
            Self::InvalidHttpResponse => write!(f, "invalid HTTP response"),
            Self::InvalidChunkedResponse => write!(f, "invalid chunked HTTP response"),
            Self::Json(e) => write!(f, "invalid JSON: {e}"),
            Self::MissingSessionId => {
                write!(f, "initialize response did not include Mcp-Session-Id")
            }
            Self::MissingJsonRpcResult(method) => {
                write!(f, "{method} response did not include a JSON-RPC result")
            }
            Self::MissingField(field) => write!(f, "response is missing {field}"),
            Self::UnexpectedStatus {
                context,
                status,
                body,
            } => {
                write!(f, "{context} returned HTTP {status}")?;
                if !body.trim().is_empty() {
                    write!(f, ": {}", body.trim())?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for SmokeError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{Event, KeyEvent};
    use nms_copilot::session::PositionContext;
    use nms_core::address::GalacticAddress;
    use nms_core::biome::Biome;
    use nms_core::player::{BaseType, PlayerBase, PlayerState};
    use nms_core::system::{Planet, System};
    use reedline::{EditMode, ReedlineRawEvent};

    fn inventory_fixture() -> (
        nms_save::profiles::ProfilesReport,
        ResolvedSelection,
        nms_save::profiles::ReplicaId,
    ) {
        use nms_save::profiles::{
            AccountId, AccountView, ProfileId, ProfileView, ReplicaId, ReplicaView, RootId,
        };

        let root_id = RootId::parse("00000000-0000-4000-8000-000000000001").unwrap();
        let account_id = AccountId::parse("00000000-0000-4000-8000-000000000002").unwrap();
        let replica_id = ReplicaId::parse("00000000-0000-4000-8000-000000000003").unwrap();
        let profile_id = ProfileId::parse("00000000-0000-4000-8000-000000000004").unwrap();
        let mut active = ResolvedSelection::exact_path(
            PathBuf::from("/tmp/st_100/save.hg"),
            nms_save::profiles::SelectionOrigin::ExactPath,
        );
        active.replica_id = Some(replica_id);
        active.slot = Some(3);
        (
            nms_save::profiles::ProfilesReport {
                schema_version: 1,
                roots: Vec::new(),
                accounts: vec![AccountView {
                    id: account_id,
                    root_id,
                    relative_path: "st_100\naccount".into(),
                    alias: Some("Main\u{1b}[31m".into()),
                    status: "current".into(),
                }],
                replicas: vec![ReplicaView {
                    id: replica_id,
                    account_id,
                    slot: 3,
                    home_profile_id: profile_id,
                    effective_profile_id: profile_id,
                    association: "current".into(),
                    retired: false,
                    status: "current".into(),
                    promotion_eligible: false,
                    display_name: "Stored\nName".into(),
                    in_game_name: "Stale\nName".into(),
                }],
                profiles: vec![ProfileView {
                    id: profile_id,
                    alias: None,
                    display_name: "Stored\nName".into(),
                    live_replica_ids: vec![replica_id],
                }],
                slots: Vec::new(),
                candidate_associations: Vec::new(),
            },
            active,
            replica_id,
        )
    }

    #[test]
    fn test_saves_inventory_does_not_mark_removed_current_and_sanitizes_fallbacks() {
        let (report, active, _) = inventory_fixture();
        let output = format_saves_inventory(&report, &[], &active);
        assert!(output.contains("[unavailable;"));
        assert!(output.contains("* Stored�Name — Main�[31m slot 3 [unavailable;"));
        assert!(output.contains("Main�[31m"));
        assert!(
            output
                .chars()
                .all(|character| !character.is_control() || character == '\n')
        );
    }

    #[test]
    fn test_saves_inventory_uses_checked_label_for_available_active_replica() {
        let (report, active, replica_id) = inventory_fixture();
        let mut checked = ResolvedSelection::exact_path(
            active.path.clone(),
            nms_save::profiles::SelectionOrigin::Remembered,
        );
        checked.replica_id = Some(replica_id);
        checked.slot = Some(3);
        checked.display_label = "Fresh\nName — Main slot 3 (manual)".into();
        let output = format_saves_inventory(&report, &[checked], &active);
        assert!(output.contains("* Fresh�Name — Main slot 3 (manual) [current;"));
        assert!(!output.contains("(manual) — Main"));
        assert!(
            output
                .chars()
                .all(|character| !character.is_control() || character == '\n')
        );
    }

    fn parse_emacs_key(mode: &mut Emacs, key_code: KeyCode) -> ReedlineEvent {
        let event =
            ReedlineRawEvent::try_from(Event::Key(KeyEvent::new(key_code, KeyModifiers::NONE)))
                .expect("a pressed key event is valid");
        mode.parse_event(event)
    }

    #[test]
    fn test_completion_keybindings_add_tab_and_preserve_emacs_navigation() {
        let mut default = Emacs::new(default_emacs_keybindings());
        let mut configured = Emacs::new(completion_keybindings());

        assert_eq!(
            parse_emacs_key(&mut default, KeyCode::Tab),
            ReedlineEvent::None
        );
        assert_eq!(
            parse_emacs_key(&mut configured, KeyCode::Tab),
            ReedlineEvent::UntilFound(vec![
                ReedlineEvent::Menu(COMPLETION_MENU_NAME.to_string()),
                ReedlineEvent::MenuNext,
            ])
        );
        assert_eq!(
            parse_emacs_key(&mut configured, KeyCode::Up),
            ReedlineEvent::UntilFound(vec![ReedlineEvent::MenuUp, ReedlineEvent::Up])
        );
        assert_eq!(
            parse_emacs_key(&mut configured, KeyCode::Esc),
            ReedlineEvent::Esc
        );
        assert_eq!(
            parse_emacs_key(&mut configured, KeyCode::Enter),
            ReedlineEvent::Enter
        );
        assert_eq!(
            parse_emacs_key(&mut default, KeyCode::Up),
            parse_emacs_key(&mut configured, KeyCode::Up)
        );
        assert_eq!(
            parse_emacs_key(&mut default, KeyCode::Esc),
            parse_emacs_key(&mut configured, KeyCode::Esc)
        );
        assert_eq!(
            parse_emacs_key(&mut default, KeyCode::Enter),
            parse_emacs_key(&mut configured, KeyCode::Enter)
        );
    }

    #[test]
    fn test_production_map_capture_releases_model_lock() {
        let model = RwLock::new(GalaxyModel::new());
        let mut session = SessionState::from_model(&model.blocking_read());

        let _snapshot = capture_map_snapshot(&model, &mut session);

        let mut guard = model
            .try_write()
            .expect("production capture must drop its read guard before returning");
        guard.insert_system(System::new(
            GalacticAddress::new(0, 0, 0, 1, 0, 0),
            Some("Added after capture".into()),
            None,
            None,
            vec![],
        ));
        assert_eq!(guard.system_count(), 1);
    }

    #[test]
    fn test_configured_watcher_missing_path_returns_none() {
        assert!(configured_watcher(&Config::default(), None).is_none());
    }

    #[test]
    fn test_configured_watcher_disabled_ignores_present_path_without_io() {
        let mut config = Config::default();
        config.watch.enabled = false;
        let path = Path::new("a/path/that/does/not/exist/save.hg");

        assert!(configured_watcher(&config, Some(path)).is_none());
    }

    #[test]
    fn test_configured_watcher_default_preserves_exact_path_and_debounce() {
        let config = Config::default();
        let path = Path::new("relative/../save.hg");

        let watch = configured_watcher(&config, Some(path)).expect("default watch enabled");

        assert_eq!(watch.save_path, path);
        assert_eq!(watch.debounce, Duration::from_millis(500));
    }

    #[cfg(unix)]
    #[test]
    fn test_pinned_symlink_source_survives_retarget_for_load_and_watch() {
        use serde_json::Value;
        use std::os::unix::fs::symlink;

        let temporary = tempfile::tempdir().unwrap();
        let first = temporary.path().join("first.json");
        let second = temporary.path().join("second.json");
        let alias = temporary.path().join("selected.json");
        let mut first_save: Value =
            serde_json::from_slice(include_bytes!("../../../data/test/save56_minimal.json"))
                .unwrap();
        first_save["BaseContext"]["PlayerStateData"]["UniverseAddress"]["GalacticAddress"]["VoxelX"] =
            serde_json::json!(101);
        let mut second_save = first_save.clone();
        second_save["BaseContext"]["PlayerStateData"]["UniverseAddress"]["GalacticAddress"]["VoxelX"] =
            serde_json::json!(202);
        std::fs::write(&first, serde_json::to_vec(&first_save).unwrap()).unwrap();
        std::fs::write(&second, serde_json::to_vec(&second_save).unwrap()).unwrap();
        symlink(&first, &alias).unwrap();

        let pinned = pin_physical_source(&alias).expect("resolve physical target");
        assert_eq!(pinned, std::fs::canonicalize(&first).unwrap());
        let mut config = Config::default();
        config.cache.enabled = false;
        let watch = configured_watcher(&config, Some(&pinned)).expect("watch enabled");
        std::fs::remove_file(&alias).unwrap();
        symlink(&second, &alias).unwrap();

        let (model, _, _) = load_model(
            Some(pinned.clone()),
            &temporary.path().join("unused-cache"),
            true,
        )
        .unwrap();
        assert_eq!(model.player_position().unwrap().voxel_x(), 101);
        assert_eq!(watch.save_path, pinned);
        assert_eq!(
            pin_physical_source(&alias),
            Some(std::fs::canonicalize(&second).unwrap())
        );
    }

    #[test]
    fn test_configured_watcher_nondefault_and_zero_debounce_are_literal() {
        let path = Path::new("relative/../save.hg");
        for (debounce_ms, expected) in [(137, 137), (0, 0)] {
            let mut config = Config::default();
            config.watch.debounce_ms = debounce_ms;

            let watch = configured_watcher(&config, Some(path)).expect("watch enabled");

            assert_eq!(watch.save_path, path);
            assert_eq!(watch.debounce, Duration::from_millis(expected));
        }
    }

    #[cfg(unix)]
    #[test]
    fn test_exact_alias_cache_uses_physical_source_digest_and_configured_anchor() {
        use std::os::unix::fs::symlink;

        let temporary = tempfile::tempdir().unwrap();
        let first_root = temporary.path().join("physical-a");
        let second_root = temporary.path().join("physical-b");
        let first_account = first_root.join("same-account");
        let second_account = second_root.join("same-account");
        std::fs::create_dir_all(&first_account).unwrap();
        std::fs::create_dir_all(&second_account).unwrap();
        let first = first_account.join("save.hg");
        let second = second_account.join("save.hg");
        std::fs::write(&first, b"a").unwrap();
        std::fs::write(&second, b"b").unwrap();
        let file_alias = temporary.path().join("file-alias.hg");
        symlink(&first, &file_alias).unwrap();

        let selection = ResolvedSelection::exact_path(
            file_alias.clone(),
            nms_save::profiles::SelectionOrigin::ExactPath,
        );
        let default = Config::default();
        let first_pin = pin_physical_source(&file_alias).unwrap();
        let first_cache = effective_cache_path(&default, &selection, Some(&first_pin));
        assert!(
            first_cache.ends_with(
                Path::new("physical-source")
                    .join(physical_path_digest(&first_pin))
                    .join("galaxy.rkyv")
            )
        );
        assert_eq!(
            first_cache,
            effective_cache_path(&default, &selection, Some(&first_pin))
        );

        std::fs::remove_file(&file_alias).unwrap();
        symlink(&second, &file_alias).unwrap();
        let second_pin = pin_physical_source(&file_alias).unwrap();
        let second_cache = effective_cache_path(&default, &selection, Some(&second_pin));
        assert_ne!(first_cache, second_cache);

        let direct = ResolvedSelection::exact_path(
            first.clone(),
            nms_save::profiles::SelectionOrigin::ExactPath,
        );
        assert_eq!(
            effective_cache_path(&default, &direct, Some(&first)),
            paths::cache_path_for_save(&first)
        );

        let first_directory_alias = temporary.path().join("directory-alias-a");
        let second_directory_alias = temporary.path().join("directory-alias-b");
        symlink(&first_root, &first_directory_alias).unwrap();
        symlink(&second_root, &second_directory_alias).unwrap();
        let first_aliased_source = first_directory_alias.join("same-account/save.hg");
        let second_aliased_source = second_directory_alias.join("same-account/save.hg");
        let first_directory_pin = pin_physical_source(&first_aliased_source).unwrap();
        let second_directory_pin = pin_physical_source(&second_aliased_source).unwrap();
        let mut configured = Config::default();
        let configured_path = temporary.path().join("configured/cache.rkyv");
        configured.cache.path = Some(configured_path.clone());
        let first_aliased_directory_selection = ResolvedSelection::exact_path(
            first_aliased_source,
            nms_save::profiles::SelectionOrigin::ExactPath,
        );
        let second_aliased_directory_selection = ResolvedSelection::exact_path(
            second_aliased_source,
            nms_save::profiles::SelectionOrigin::ExactPath,
        );
        let first_configured_cache = effective_cache_path(
            &configured,
            &first_aliased_directory_selection,
            Some(&first_directory_pin),
        );
        let second_configured_cache = effective_cache_path(
            &configured,
            &second_aliased_directory_selection,
            Some(&second_directory_pin),
        );
        assert!(first_configured_cache.starts_with(configured_path.parent().unwrap()));
        assert_ne!(first_configured_cache, second_configured_cache);
        assert_ne!(first_configured_cache, configured_path);
        assert_eq!(
            second_configured_cache,
            configured_path
                .parent()
                .unwrap()
                .join("physical-source")
                .join(physical_path_digest(&second_directory_pin))
                .join("galaxy.rkyv")
        );

        assert_eq!(
            effective_cache_path(&configured, &direct, Some(&first)),
            configured_path
        );
        let mut registered = direct.clone();
        registered.replica_id = Some(
            nms_save::profiles::ReplicaId::parse("00000000-0000-4000-8000-000000000003").unwrap(),
        );
        assert_eq!(
            effective_cache_path(&configured, &registered, Some(&first)),
            configured
                .cache
                .path
                .as_ref()
                .unwrap()
                .parent()
                .unwrap()
                .join("profiles-cache")
                .join(registered.replica_id.unwrap().to_string())
                .join("save.hg")
                .join("galaxy.rkyv")
        );
    }

    #[test]
    fn test_cli_help_parses_before_startup() {
        let err = Cli::try_parse_from(["nms-copilot", "--help"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn test_setup_flag_parses() {
        let cli = Cli::try_parse_from(["nms-copilot", "--setup"]).unwrap();
        assert!(cli.setup);
    }

    #[test]
    fn test_mcp_smoke_command_parses() {
        let cli = Cli::try_parse_from([
            "nms-copilot",
            "mcp-smoke",
            "--url",
            "http://127.0.0.1:5055/mcp",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Some(CliCommand::McpSmoke { json: true, .. })
        ));
    }

    #[cfg(feature = "http")]
    #[test]
    fn test_mcp_addr_defaults_to_config() {
        let cli = Cli::try_parse_from(["nms-copilot"]).unwrap();
        let mut config = Config::default();
        config.mcp.port = 5055;

        assert_eq!(mcp_http_addr(&cli, &config).to_string(), "127.0.0.1:5055");
    }

    #[cfg(feature = "http")]
    #[test]
    fn test_mcp_addr_http_flag_uses_default() {
        let cli = Cli::try_parse_from(["nms-copilot", "--http"]).unwrap();

        assert_eq!(
            mcp_http_addr(&cli, &Config::default()).to_string(),
            DEFAULT_MCP_HTTP_ADDR
        );
    }

    #[cfg(feature = "http")]
    #[test]
    fn test_mcp_addr_http_arg_overrides_config() {
        let cli = Cli::try_parse_from(["nms-copilot", "--http", "127.0.0.1:5055"]).unwrap();
        let config = Config::default();

        assert_eq!(mcp_http_addr(&cli, &config).to_string(), "127.0.0.1:5055");
    }

    #[test]
    fn test_mcp_http_url_uses_configured_addr() {
        let mut config = Config::default();
        config.mcp.port = 5055;

        assert_eq!(
            mcp_http_url(config.mcp_http_addr(), "/mcp"),
            "http://127.0.0.1:5055/mcp"
        );
    }

    fn repl_live_model() -> GalaxyModel {
        let mut model = GalaxyModel::new();
        for (reality, system_name, biome, planet_name) in [
            (0, "Origin-0", Biome::Lush, "Leaf-0"),
            (9, "Imported-9", Biome::Toxic, "Leaf-9"),
        ] {
            let address = GalacticAddress::new(0, 0, 0, 1, 0, reality);
            model.insert_system(System::new(
                address,
                Some(system_name.into()),
                None,
                None,
                vec![Planet::new(
                    0,
                    Some(biome),
                    None,
                    false,
                    Some(planet_name.into()),
                    None,
                )],
            ));
            model.insert_base(PlayerBase::new(
                format!("Base-{reality}"),
                BaseType::HomePlanetBase,
                address,
                [0.0; 3],
                Some("fixture-owner".into()),
            ));
        }
        model.player_state = Some(PlayerState::new(
            GalacticAddress::new(0, 0, 0, 1, 0, 0),
            0,
            None,
            None,
            7,
            8,
            9,
        ));
        model.set_active_galaxy(7);
        model
    }

    #[test]
    fn test_dispatch_repl_action_refreshes_stale_session_and_preserves_manual_anchor() {
        let mut model = repl_live_model();
        let mut anchored = SessionState::from_model(&model);
        anchored.set_position_address(GalacticAddress::new(0, 0, 0, 1, 0, 0));
        anchored.set_biome_filter(Biome::Toxic);
        anchored.set_warp_range(2500.0);

        model.player_state = Some(PlayerState::new(
            GalacticAddress::new(0, 0, 0, 1, 0, 9),
            9,
            Some(GalacticAddress::new(3, 3, 4, 1, 1, 9)),
            None,
            700,
            800,
            900,
        ));
        model.set_active_galaxy(9);

        let status = dispatch_repl_action(&commands::Action::Status, &mut model, &mut anchored)
            .expect("status after idle sync");
        assert_eq!(
            status,
            "Galaxy:      Eissentam (9; Lush)\nModel:       2 systems, 2 planets\nPosition:    0x000100000000 (Euclid, galaxy 0)\nBiome:       Toxic\nWarp range:  2500 ly\n"
        );
        assert!(matches!(
            anchored.position,
            Some(PositionContext::Address(address))
                if address == GalacticAddress::new(0, 0, 0, 1, 0, 0)
        ));
        assert_eq!(
            (
                anchored.galaxy.index,
                anchored.system_count,
                anchored.planet_count
            ),
            (9, 2, 2)
        );
        assert_eq!(
            model.player_state,
            Some(PlayerState::new(
                GalacticAddress::new(0, 0, 0, 1, 0, 9),
                9,
                Some(GalacticAddress::new(3, 3, 4, 1, 1, 9)),
                None,
                700,
                800,
                900,
            ))
        );

        let mut base_control = SessionState::from_model(&repl_live_model());
        base_control.set_position_base("Base-0", &model).unwrap();
        base_control.set_biome_filter(Biome::Toxic);
        base_control.set_warp_range(2500.0);
        let base_status =
            dispatch_repl_action(&commands::Action::Status, &mut model, &mut base_control)
                .expect("Base anchor remains supported");
        assert_eq!(
            base_status,
            "Galaxy:      Eissentam (9; Lush)\nModel:       2 systems, 2 planets\nPosition:    Base-0 (Euclid, galaxy 0)\nBiome:       Toxic\nWarp range:  2500 ly\n"
        );
        assert!(matches!(
            base_control.position,
            Some(PositionContext::Base { ref name, address })
                if name == "Base-0" && address == GalacticAddress::new(0, 0, 0, 1, 0, 0)
        ));
        assert_eq!(
            (
                base_control.galaxy.index,
                base_control.system_count,
                base_control.planet_count
            ),
            (9, 2, 2)
        );
        assert_eq!(base_control.biome_filter, Some(Biome::Toxic));
        assert_eq!(base_control.warp_range, Some(2500.0));

        let mut following = SessionState::from_model(&repl_live_model());
        following.set_biome_filter(Biome::Toxic);
        let find = commands::Action::Find {
            biome: None,
            infested: false,
            within: None,
            nearest: None,
            named: true,
            discoverer: None,
            from: None,
        };
        let found = dispatch_repl_action(&find, &mut model, &mut following)
            .expect("current-position find uses the refreshed galaxy and position");
        assert!(found.contains("Leaf-9"));
        assert!(!found.contains("Leaf-0"));
        assert_eq!(following.galaxy.index, 9);
        assert_eq!(
            *following.position.unwrap().address(),
            GalacticAddress::new(0, 0, 0, 1, 0, 9)
        );
    }

    #[test]
    fn test_prompt_sync_includes_new_named_galaxy_and_latest_player_state() {
        let model = tokio::sync::RwLock::new(repl_live_model());
        let mut manual = SessionState::from_model(&model.blocking_read());
        manual
            .set_position_base("Base-0", &model.blocking_read())
            .unwrap();
        manual.set_biome_filter(Biome::Toxic);
        manual.set_warp_range(2500.0);
        let mut following = SessionState::from_model(&model.blocking_read());
        {
            let mut latest = model.blocking_write();
            latest.insert_system(System::new(
                GalacticAddress::new(12, 13, 14, 5, 0, 9),
                Some("Third-9".into()),
                None,
                None,
                vec![Planet::new(
                    0,
                    Some(Biome::Frozen),
                    None,
                    false,
                    Some("Frost-9".into()),
                    None,
                )],
            ));
            latest.player_state = Some(PlayerState::new(
                GalacticAddress::new(12, 13, 14, 5, 0, 9),
                9,
                None,
                None,
                70,
                80,
                90,
            ));
            latest.set_active_galaxy(9);
        }

        sync_session_before_prompt(&model, &mut manual);
        sync_session_before_prompt(&model, &mut following);
        let manual_prompt = PromptState::from_session(&manual);
        let following_prompt = PromptState::from_session(&following);
        assert_eq!(manual_prompt.galaxy_name, "Eissentam");
        assert_eq!(manual_prompt.biome_filter, Some("Toxic".to_owned()));
        assert_eq!(manual_prompt.planet_count, 3);
        assert_eq!(following_prompt.galaxy_name, "Eissentam");
        assert_eq!(following_prompt.planet_count, 3);
        assert_eq!(
            (
                manual.system_count,
                manual.planet_count,
                manual.galaxy.index
            ),
            (3, 3, 9)
        );
        assert!(
            matches!(manual.position, Some(PositionContext::Base { ref name, address })
            if name == "Base-0" && address == GalacticAddress::new(0, 0, 0, 1, 0, 0))
        );
        assert_eq!(manual.biome_filter, Some(Biome::Toxic));
        assert_eq!(manual.warp_range, Some(2500.0));
        assert_eq!(
            (
                following.system_count,
                following.planet_count,
                following.galaxy.index
            ),
            (3, 3, 9)
        );
        assert!(matches!(
            following.position,
            Some(PositionContext::PlayerPosition(address))
                if address == GalacticAddress::new(12, 13, 14, 5, 0, 9)
        ));
        assert_eq!(
            model.blocking_read().player_state,
            Some(PlayerState::new(
                GalacticAddress::new(12, 13, 14, 5, 0, 9),
                9,
                None,
                None,
                70,
                80,
                90,
            ))
        );
    }

    #[test]
    fn test_prompt_sync_preserves_typed_address_anchor() {
        let model = tokio::sync::RwLock::new(repl_live_model());
        let mut session = SessionState::from_model(&model.blocking_read());
        let anchor = GalacticAddress::new(-8, 12, 4, 3, 1, 9);
        session.set_position_address(anchor);
        {
            let mut latest = model.blocking_write();
            latest.player_state = Some(PlayerState::new(
                GalacticAddress::new(1, 2, 3, 4, 0, 0),
                0,
                None,
                None,
                70,
                80,
                90,
            ));
            latest.set_active_galaxy(0);
        }

        sync_session_before_prompt(&model, &mut session);
        assert!(
            matches!(session.position, Some(PositionContext::Address(address)) if address == anchor)
        );
        assert_eq!(session.galaxy.index, 0);
        assert_eq!(session.system_count, 2);
    }

    #[test]
    fn test_http_endpoint_parse() {
        let endpoint = HttpEndpoint::parse("http://127.0.0.1:5055/mcp").unwrap();

        assert_eq!(endpoint.host, "127.0.0.1");
        assert_eq!(endpoint.port, 5055);
        assert_eq!(endpoint.path, "/mcp");
        assert_eq!(endpoint.to_url(), "http://127.0.0.1:5055/mcp");
        assert_eq!(
            endpoint.with_path("/health").to_url(),
            "http://127.0.0.1:5055/health"
        );
    }

    #[test]
    fn test_sse_json_messages_extracts_json_rpc_events() {
        let body = r#"data: 
id: 0
retry: 3000

data: {"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"health"}]}}
id: 0/0

"#;

        let messages = sse_json_messages(body).unwrap();

        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["id"], 2);
        assert_eq!(messages[0]["result"]["tools"][0]["name"], "health");
    }
}
