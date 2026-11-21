//! REPL command parsing -- reuses clap derive for consistent argument handling.
//!
//! This parser accepts one interactive command line after the model is loaded;
//! it is separate from the one-shot `nms` CLI. Its commands are `find`, `show`,
//! `stats`, `convert`, `route`, `galaxy`, `set`, `reset`, `list`, `map`,
//! `status`, `info`, `saves`, `use`, `help`, `exit`, and `quit`.
//!
//! `find` accepts optional `--biome`, `--infested`, `--within`, `--nearest`,
//! `--named`, `--discoverer`, and `--from` values; omitted options are `None`
//! or `false`. `show` has the `system` and `base` targets, each with a required
//! name. `stats` has the `--biomes` and `--discoveries` switches, both false
//! when omitted. `convert` has an optional input group allowing at most one of
//! `--glyphs`, `--coords`, `--ga`, or `--voxel`; the parser does not require an
//! input. `--ssi` is a separate optional value; whether a voxel input needs it
//! is handled later. `--planet` defaults to `0` and `--galaxy` to `"0"`.
//! `route` accepts repeated `--target` names and
//! optional `--biome`, `--from`, `--warp-range`, `--within`, `--max-targets`,
//! `--algo`, and `--round-trip` values; optional values are absent and the
//! switch is false when omitted. `galaxy` takes an optional index or exact
//! name. `set` has `position`, `biome`, and `warp-range` targets, each requiring
//! a value. `reset` has a string target defaulting to `all`; command handling interprets
//! `position`, `biome`, `warp-range`, or `all`. `list` has `galaxies` (optional
//! `--type`), `biomes`, `glyphs`, `bases` (limit defaults to `0`, `--all` false),
//! `systems` (limit defaults to `50`, `--all` false), and `terrain-types`.
//! These are syntax/default descriptions; command-specific domain checks are
//! performed later by command handling.
//!
//! Input is trimmed, then split by a small local word splitter: ASCII spaces
//! delimit words outside double quotes, and double quotes are removed. It does
//! not implement escapes, single-quoted strings, or general shell syntax;
//! unmatched double quotes are tolerated, empty quoted words are omitted, and
//! tabs within input are not separators. Clap then parses case-sensitive
//! command and option names. This is not a validator for all later domain rules.

use clap::{Parser, Subcommand};

/// Top-level REPL command parser.
///
/// This is separate from the CLI parser because:
/// - No `--save` flag (the model is already loaded)
/// - Extra REPL-only commands (exit, help, status, set, reset)
/// - Parsed from user input line, not process args
#[derive(Parser, Debug)]
#[command(
    name = "",
    no_binary_name = true,
    disable_help_subcommand = true,
    disable_version_flag = true
)]
pub struct ReplCommand {
    #[command(subcommand)]
    /// Parsed interactive command, or `None` when no action was supplied.
    pub action: Option<Action>,
}

/// Commands available in the interactive REPL.
#[derive(Subcommand, Debug)]
pub enum Action {
    /// Search planets by biome, distance, name.
    Find {
        /// Filter by biome (e.g., Lush, Toxic, Scorched).
        #[arg(long)]
        biome: Option<String>,

        /// Only show infested planets.
        #[arg(long)]
        infested: bool,

        /// Only within this radius in light-years.
        #[arg(long)]
        within: Option<f64>,

        /// Show only the N nearest results.
        #[arg(long)]
        nearest: Option<usize>,

        /// Only show named planets/systems.
        #[arg(long)]
        named: bool,

        /// Filter by discoverer username (substring match).
        #[arg(long)]
        discoverer: Option<String>,

        /// Distance from this base name (default: current position).
        #[arg(long)]
        from: Option<String>,
    },

    /// Show detailed information about a system or base.
    Show {
        #[command(subcommand)]
        /// Required nested ShowTarget command.
        target: ShowTarget,
    },

    /// Display aggregate galaxy statistics.
    Stats {
        /// Show biome distribution table.
        #[arg(long)]
        biomes: bool,

        /// Show discovery counts by type.
        #[arg(long)]
        discoveries: bool,
    },

    /// Convert between NMS coordinate formats.
    Convert {
        /// Portal glyphs as 12 hex digits or emoji.
        #[arg(long, group = "input")]
        glyphs: Option<String>,

        /// Signal booster coordinates (XXXX:YYYY:ZZZZ:SSSS).
        #[arg(long, group = "input")]
        coords: Option<String>,

        /// Galactic address as hex (0x...).
        #[arg(long, group = "input")]
        ga: Option<String>,

        /// Voxel position as X,Y,Z (requires --ssi).
        #[arg(long, group = "input")]
        voxel: Option<String>,

        /// Solar system index (required with --voxel).
        #[arg(long)]
        ssi: Option<u16>,

        /// Planet index (0-15, defaults to 0).
        #[arg(long, default_value = "0")]
        planet: u8,

        /// Galaxy index (0-255) or name.
        #[arg(long, default_value = "0")]
        galaxy: String,
    },

    /// Plan a route through discovered systems.
    Route {
        /// Filter targets by biome (e.g., Lush, Toxic).
        #[arg(long)]
        biome: Option<String>,

        /// Named targets (bases or systems) to visit.
        #[arg(long = "target", num_args = 1)]
        targets: Vec<String>,

        /// Start from this base name (default: current position).
        #[arg(long)]
        from: Option<String>,

        /// Ship warp range in light-years (for hop constraints).
        #[arg(long)]
        warp_range: Option<f64>,

        /// Only consider targets within this radius in light-years.
        #[arg(long)]
        within: Option<f64>,

        /// Maximum number of targets to visit.
        #[arg(long)]
        max_targets: Option<usize>,

        /// Routing algorithm: nn, nearest-neighbor, 2opt, two-opt.
        #[arg(long)]
        algo: Option<String>,

        /// Return to starting system at the end.
        #[arg(long)]
        round_trip: bool,
    },

    /// Inspect or switch the selected galaxy view without moving the player.
    Galaxy {
        /// Galaxy index (0-255) or exact galaxy name; omit to show discovered galaxies.
        selection: Option<String>,
    },

    /// Set session context (position, biome filter, warp range).
    Set {
        #[command(subcommand)]
        /// Required nested SetTarget command.
        target: SetTarget,
    },

    /// Reset session state.
    Reset {
        /// What to reset (position, biome, warp-range, all).
        #[arg(default_value = "all")]
        target: String,
    },

    /// List reference data or model collections.
    List {
        #[command(subcommand)]
        /// Required nested ListTarget command.
        target: ListTarget,
    },

    /// Open interactive galaxy map.
    Map,

    /// Show current session state.
    Status,

    /// Show the most recent successful query result in this session.
    Last,

    /// Display save file summary.
    Info,

    /// List registered saves without changing the active selection.
    Saves,

    /// Deliberately switch the active save, or open the native chooser.
    Use {
        /// Exact alias, save name, profile ID, or replica ID.
        selector: Option<String>,
        /// Exact registered account alias or ID (requires --slot).
        #[arg(
            long,
            value_name = "ACCOUNT",
            requires = "slot",
            conflicts_with = "selector"
        )]
        account: Option<String>,
        /// One-based registered slot (requires --account).
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=15), requires = "account", conflicts_with = "selector")]
        slot: Option<u8>,
    },

    /// Show help for REPL commands.
    Help,

    /// Exit the REPL.
    Exit,

    /// Exit the REPL.
    Quit,
}

/// Session context settings accepted by the REPL.
#[derive(Subcommand, Debug)]
pub enum SetTarget {
    /// Set reference position to a base name.
    Position {
        /// Base name or address.
        name: String,
    },
    /// Set active biome filter.
    Biome {
        /// Biome name (e.g., Lush, Toxic).
        name: String,
    },
    /// Set default warp range.
    #[command(name = "warp-range")]
    WarpRange {
        /// Range in light-years.
        ly: f64,
    },
}

/// Reference data and model collections available to list.
#[derive(Subcommand, Debug)]
pub enum ListTarget {
    /// List all 256 galaxies.
    Galaxies {
        /// Filter by galaxy type (Normal, Lush, Harsh, Empty).
        #[arg(long = "type")]
        galaxy_type: Option<String>,
    },
    /// List biome types and their variants.
    Biomes,
    /// List portal glyphs.
    Glyphs,
    /// List player bases.
    Bases {
        /// Maximum number of bases to display (0 for all).
        #[arg(long, default_value = "0")]
        limit: usize,

        /// Show all bases (equivalent to --limit 0).
        #[arg(long)]
        all: bool,
    },
    /// List discovered systems.
    Systems {
        /// Maximum number of systems to display (0 for all).
        #[arg(long, default_value = "50")]
        limit: usize,

        /// Show all systems (equivalent to --limit 0).
        #[arg(long)]
        all: bool,
    },
    /// List terrain generation types (GcBiomeSubType).
    #[command(name = "terrain-types")]
    TerrainTypes,
}

/// Detailed system and base views available in the REPL.
#[derive(Subcommand, Debug)]
pub enum ShowTarget {
    /// Show system details.
    System {
        /// System name or hex address.
        name: String,
    },
    /// Show base details.
    Base {
        /// Base name (case-insensitive).
        name: String,
    },
}

/// Parse a REPL input line into a command.
///
/// Surrounding whitespace is trimmed; a blank line returns `Ok(None)`. The
/// input is split on ASCII spaces outside double quotes, with quote characters
/// removed. This small splitter has no escape or single-quote syntax, accepts
/// an unmatched double quote, drops empty quoted words, and does not split on
/// interior tabs. Clap then parses the resulting case-sensitive command and
/// option words; semantic validation that belongs to command handling is not
/// performed here.
///
/// When there are at least two words and the final word is exactly `help`, it
/// is rewritten to `--help` before parsing. Clap's rendered help is printed to
/// standard output and yields `Ok(None)`. The plain `help` command instead
/// yields `Some(Action::Help)`. Invalid command syntax returns `Err(String)`
/// containing Clap's rendered diagnostic and does not dispatch a command.
///
/// # Examples
///
/// This example uses a small error wrapper so parser errors can be propagated
/// from a fallible doctest without discarding their text.
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use clap::{Command, CommandFactory, Subcommand};
/// use nms_copilot::commands::{parse_line, Action, ListTarget, ReplCommand, SetTarget, ShowTarget};
///
/// #[derive(Debug)]
/// struct ExampleError(String);
/// impl std::fmt::Display for ExampleError {
///     fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         formatter.write_str(&self.0)
///     }
/// }
/// impl std::error::Error for ExampleError {}
/// fn parse(input: &str) -> Result<Option<Action>, Box<dyn std::error::Error>> {
///     parse_line(input).map_err(|message| Box::new(ExampleError(message)) as Box<dyn std::error::Error>)
/// }
///
/// let parsed_find = parse("find --biome Toxic --infested --within 800 --nearest 2 --named --discoverer \"Explorer One\" --from \"Alpha Base\"")?;
/// let find = match &parsed_find {
///     Some(Action::Find { biome, infested, within, nearest, named, discoverer, from }) => (
///         biome.as_deref(), *infested, *within, *nearest, *named,
///         discoverer.as_deref(), from.as_deref(),
///     ),
///     other => return Err(Box::new(ExampleError(format!("expected find action, got {other:?}")))),
/// };
/// assert_eq!(find, (Some("Toxic"), true, Some(800.0), Some(2), true, Some("Explorer One"), Some("Alpha Base")));
///
/// assert!(matches!(parse("galaxy \"Hilbert Dimension\"")?, Some(Action::Galaxy { selection: Some(name) }) if name == "Hilbert Dimension"));
/// assert!(matches!(parse("list systems")?, Some(Action::List { target: ListTarget::Systems { limit: 50, all: false } })));
/// assert!(parse("  \t ")?.is_none());
/// assert!(matches!(parse("help")?, Some(Action::Help)));
/// let error = match parse_line("find --definitely-nope") {
///     Err(error) => error,
///     Ok(other) => return Err(Box::new(ExampleError(format!("expected parse error, got {other:?}")))),
/// };
/// assert!(error.contains("unexpected argument '--definitely-nope' found"));
///
/// let root = ReplCommand::command();
/// let wrapper_about = (
///     root.get_about().map(ToString::to_string),
///     root.find_subcommand("set").and_then(|c| c.get_about()).map(ToString::to_string),
///     root.find_subcommand("list").and_then(|c| c.get_about()).map(ToString::to_string),
///     root.find_subcommand("show").and_then(|c| c.get_about()).map(ToString::to_string),
/// );
/// assert_eq!(wrapper_about, (
///     Some("Top-level REPL command parser".to_owned()),
///     Some("Set session context (position, biome filter, warp range)".to_owned()),
///     Some("List reference data or model collections".to_owned()),
///     Some("Show detailed information about a system or base".to_owned()),
/// ));
/// let direct_about = (
///     Action::augment_subcommands(Command::new("direct")).get_about().map(ToString::to_string),
///     SetTarget::augment_subcommands(Command::new("direct")).get_about().map(ToString::to_string),
///     ListTarget::augment_subcommands(Command::new("direct")).get_about().map(ToString::to_string),
///     ShowTarget::augment_subcommands(Command::new("direct")).get_about().map(ToString::to_string),
/// );
/// assert_eq!(direct_about, (
///     Some("Commands available in the interactive REPL".to_owned()),
///     Some("Session context settings accepted by the REPL".to_owned()),
///     Some("Reference data and model collections available to list".to_owned()),
///     Some("Detailed system and base views available in the REPL".to_owned()),
/// ));
/// # Ok(())
/// # }
/// ```
/// # Errors
///
/// Returns the rendered Clap diagnostic for an unknown command, unknown or
/// malformed option, missing required value, or other parse failure.
///
/// # Panics
///
/// Panics if writing rendered help to standard output fails.
///
pub fn parse_line(line: &str) -> Result<Option<Action>, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }

    let mut args = shell_words(line);

    // Rewrite "<command> help" to "<command> --help" so clap generates
    // per-command help even though the top-level help subcommand is disabled.
    if args.len() >= 2 && args.last().map(|s| s.as_str()) == Some("help") {
        // Don't rewrite "show help" or "set help" — those have subcommands
        // that could legitimately be named "help". But for top-level commands
        // like "find help", "route help", etc., rewrite to --help.
        let last = args.len() - 1;
        args[last] = "--help".to_string();
    }

    match ReplCommand::try_parse_from(args) {
        Ok(cmd) => Ok(cmd.action),
        Err(e) => {
            let rendered = e.render().to_string();
            if e.use_stderr() {
                Err(rendered)
            } else {
                // Help text -- print it and return None
                print!("{rendered}");
                Ok(None)
            }
        }
    }
}

/// Simple shell-like word splitting that respects double quotes.
fn shell_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' if !in_quotes => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }

    if !current.is_empty() {
        words.push(current);
    }

    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_empty_line() {
        assert!(parse_line("").unwrap().is_none());
        assert!(parse_line("   ").unwrap().is_none());
    }

    #[test]
    fn test_parse_exit() {
        let action = parse_line("exit").unwrap().unwrap();
        assert!(matches!(action, Action::Exit));
    }

    #[test]
    fn test_parse_quit() {
        let action = parse_line("quit").unwrap().unwrap();
        assert!(matches!(action, Action::Quit));
    }

    #[test]
    fn test_parse_help() {
        let action = parse_line("help").unwrap().unwrap();
        assert!(matches!(action, Action::Help));
    }

    #[test]
    fn test_parse_find_with_biome() {
        let action = parse_line("find --biome Lush --nearest 5")
            .unwrap()
            .unwrap();
        match action {
            Action::Find { biome, nearest, .. } => {
                assert_eq!(biome.as_deref(), Some("Lush"));
                assert_eq!(nearest, Some(5));
            }
            _ => panic!("Expected Find"),
        }
    }

    #[test]
    fn test_parse_show_base_quoted() {
        let action = parse_line("show base \"Acadia National Park\"")
            .unwrap()
            .unwrap();
        match action {
            Action::Show {
                target: ShowTarget::Base { name },
            } => {
                assert_eq!(name, "Acadia National Park");
            }
            _ => panic!("Expected Show Base"),
        }
    }

    #[test]
    fn test_parse_use_accepts_quoted_unicode_and_exact_account_slot() {
        assert!(
            matches!(parse_line("use \"Étoile bleue\"").unwrap(), Some(Action::Use { selector: Some(value), account: None, slot: None }) if value == "Étoile bleue")
        );
        assert!(
            matches!(parse_line("use --account \"Mes sauvegardes\" --slot 3").unwrap(), Some(Action::Use { selector: None, account: Some(account), slot: Some(3) }) if account == "Mes sauvegardes")
        );
        assert!(matches!(
            parse_line("use").unwrap(),
            Some(Action::Use {
                selector: None,
                account: None,
                slot: None
            })
        ));
        assert!(matches!(parse_line("saves").unwrap(), Some(Action::Saves)));
    }

    #[test]
    fn test_parse_use_rejects_incomplete_or_mixed_account_selector() {
        assert!(parse_line("use --account Xbox").is_err());
        assert!(parse_line("use --slot 3").is_err());
        assert!(parse_line("use main --account Xbox --slot 3").is_err());
    }

    #[test]
    fn test_parse_unknown_command() {
        assert!(parse_line("foobar").is_err());
    }

    #[test]
    fn test_shell_words_basic() {
        let words = shell_words("find --biome Lush");
        assert_eq!(words, vec!["find", "--biome", "Lush"]);
    }

    #[test]
    fn test_shell_words_quoted() {
        let words = shell_words("show base \"My Base Name\"");
        assert_eq!(words, vec!["show", "base", "My Base Name"]);
    }

    #[test]
    fn test_parse_stats_flags() {
        let action = parse_line("stats --biomes").unwrap().unwrap();
        match action {
            Action::Stats {
                biomes,
                discoveries,
            } => {
                assert!(biomes);
                assert!(!discoveries);
            }
            _ => panic!("Expected Stats"),
        }
    }

    #[test]
    fn test_parse_info() {
        let action = parse_line("info").unwrap().unwrap();
        assert!(matches!(action, Action::Info));
    }

    #[test]
    fn test_parse_status() {
        let action = parse_line("status").unwrap().unwrap();
        assert!(matches!(action, Action::Status));
    }

    #[test]
    fn test_parse_last() {
        assert!(matches!(parse_line("last").unwrap(), Some(Action::Last)));
    }

    #[test]
    fn test_parse_set_biome() {
        let action = parse_line("set biome Lush").unwrap().unwrap();
        match action {
            Action::Set {
                target: SetTarget::Biome { name },
            } => assert_eq!(name, "Lush"),
            _ => panic!("Expected Set Biome"),
        }
    }

    #[test]
    fn test_parse_set_position() {
        let action = parse_line("set position \"Home Base\"").unwrap().unwrap();
        match action {
            Action::Set {
                target: SetTarget::Position { name },
            } => assert_eq!(name, "Home Base"),
            _ => panic!("Expected Set Position"),
        }
    }

    #[test]
    fn test_parse_set_warp_range() {
        let action = parse_line("set warp-range 2500").unwrap().unwrap();
        match action {
            Action::Set {
                target: SetTarget::WarpRange { ly },
            } => assert_eq!(ly, 2500.0),
            _ => panic!("Expected Set WarpRange"),
        }
    }

    #[test]
    fn test_parse_reset_default() {
        let action = parse_line("reset").unwrap().unwrap();
        match action {
            Action::Reset { target } => assert_eq!(target, "all"),
            _ => panic!("Expected Reset"),
        }
    }

    #[test]
    fn test_parse_route_with_biome_and_warp_range() {
        let action = parse_line("route --biome Lush --warp-range 2500")
            .unwrap()
            .unwrap();
        match action {
            Action::Route {
                biome, warp_range, ..
            } => {
                assert_eq!(biome.as_deref(), Some("Lush"));
                assert_eq!(warp_range, Some(2500.0));
            }
            _ => panic!("Expected Route"),
        }
    }

    #[test]
    fn test_parse_route_with_targets() {
        let action = parse_line("route --target \"Alpha Base\" --target \"Beta Base\"")
            .unwrap()
            .unwrap();
        match action {
            Action::Route { targets, .. } => {
                assert_eq!(targets.len(), 2);
                assert_eq!(targets[0], "Alpha Base");
                assert_eq!(targets[1], "Beta Base");
            }
            _ => panic!("Expected Route"),
        }
    }

    #[test]
    fn test_parse_route_round_trip() {
        let action = parse_line("route --biome Lush --round-trip")
            .unwrap()
            .unwrap();
        match action {
            Action::Route { round_trip, .. } => {
                assert!(round_trip);
            }
            _ => panic!("Expected Route"),
        }
    }

    #[test]
    fn test_parse_reset_biome() {
        let action = parse_line("reset biome").unwrap().unwrap();
        match action {
            Action::Reset { target } => assert_eq!(target, "biome"),
            _ => panic!("Expected Reset"),
        }
    }

    #[test]
    fn test_parse_list_galaxies() {
        let action = parse_line("list galaxies").unwrap().unwrap();
        match action {
            Action::List {
                target: ListTarget::Galaxies { galaxy_type },
            } => assert!(galaxy_type.is_none()),
            _ => panic!("Expected List Galaxies"),
        }
    }

    #[test]
    fn test_parse_list_galaxies_with_type() {
        let action = parse_line("list galaxies --type Lush").unwrap().unwrap();
        match action {
            Action::List {
                target: ListTarget::Galaxies { galaxy_type },
            } => assert_eq!(galaxy_type.as_deref(), Some("Lush")),
            _ => panic!("Expected List Galaxies"),
        }
    }

    #[test]
    fn test_parse_list_biomes() {
        let action = parse_line("list biomes").unwrap().unwrap();
        assert!(matches!(
            action,
            Action::List {
                target: ListTarget::Biomes
            }
        ));
    }

    #[test]
    fn test_parse_list_glyphs() {
        let action = parse_line("list glyphs").unwrap().unwrap();
        assert!(matches!(
            action,
            Action::List {
                target: ListTarget::Glyphs
            }
        ));
    }

    #[test]
    fn test_parse_list_bases() {
        let action = parse_line("list bases").unwrap().unwrap();
        assert!(matches!(
            action,
            Action::List {
                target: ListTarget::Bases { .. }
            }
        ));
    }

    #[test]
    fn test_parse_list_bases_with_all() {
        let action = parse_line("list bases --all").unwrap().unwrap();
        match action {
            Action::List {
                target: ListTarget::Bases { all, .. },
            } => assert!(all),
            _ => panic!("Expected List Bases"),
        }
    }

    #[test]
    fn test_parse_list_systems() {
        let action = parse_line("list systems").unwrap().unwrap();
        match action {
            Action::List {
                target: ListTarget::Systems { limit, all },
            } => {
                assert_eq!(limit, 50);
                assert!(!all);
            }
            _ => panic!("Expected List Systems"),
        }
    }

    #[test]
    fn test_parse_list_systems_with_all() {
        let action = parse_line("list systems --all").unwrap().unwrap();
        match action {
            Action::List {
                target: ListTarget::Systems { all, .. },
            } => assert!(all),
            _ => panic!("Expected List Systems"),
        }
    }

    #[test]
    fn test_parse_list_systems_with_limit() {
        let action = parse_line("list systems --limit 10").unwrap().unwrap();
        match action {
            Action::List {
                target: ListTarget::Systems { limit, .. },
            } => assert_eq!(limit, 10),
            _ => panic!("Expected List Systems"),
        }
    }

    #[test]
    fn test_parse_list_terrain_types() {
        let action = parse_line("list terrain-types").unwrap().unwrap();
        assert!(matches!(
            action,
            Action::List {
                target: ListTarget::TerrainTypes
            }
        ));
    }

    #[test]
    fn test_parse_map() {
        let action = parse_line("map").unwrap().unwrap();
        assert!(matches!(action, Action::Map));
    }

    #[test]
    fn test_parse_galaxy_optional_selection() {
        assert!(matches!(
            parse_line("galaxy").unwrap(),
            Some(Action::Galaxy { selection: None })
        ));
        assert!(
            matches!(parse_line("galaxy 9").unwrap(), Some(Action::Galaxy { selection: Some(selection) }) if selection == "9")
        );
        assert!(
            matches!(parse_line("galaxy \"Hilbert Dimension\"").unwrap(), Some(Action::Galaxy { selection: Some(selection) }) if selection == "Hilbert Dimension")
        );
        assert!(parse_line("galaxy 9 extra").is_err());
        assert!(parse_line("galaxy -1").is_err());
    }

    #[test]
    fn test_parse_command_help_shows_subcommand_help() {
        // "find help" should be rewritten to "find --help" and produce help output
        let result = parse_line("find help");
        // clap prints help text and parse_line returns Ok(None)
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_command_dash_help_shows_subcommand_help() {
        let result = parse_line("find --help");
        assert!(result.unwrap().is_none());
    }
}
