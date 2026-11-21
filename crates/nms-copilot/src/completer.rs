//! Tab completion for the NMS Copilot REPL.
//!
//! The completer combines fixed command, target, flag, biome, and galaxy
//! reference knowledge with owned base and system name vectors supplied by the
//! caller. The model names are a snapshot: constructing the completer consumes
//! those vectors, and it does not observe later model updates. The current REPL
//! builds a new completer when the active save generation changes.
//!
//! Suggestions are context heuristics, not parser validation. For example,
//! list completion omits the parseable `terrain-types` target, and route target
//! names are not offered. Context matching is case-insensitive, but preceding
//! flag recognition in find and route contexts compares the original spelling;
//! parser acceptance and completion context can therefore differ. Candidate
//! order, casing, and duplicates are preserved. Named candidates are limited
//! to the first 20 matches, including galaxy-name matches. Galaxy completion
//! searches the 256 reference names in index order, removes one leading double
//! quote for matching, and replaces the complete value-tail span. Names with
//! spaces are wrapped in double quotes, but embedded quotes are not generally
//! escaped. Static command, flag, and biome lists are prefix-filtered without
//! the named-candidate cap. Ordinary contexts use `split_whitespace` and detect
//! a trailing ASCII space; they are not quote-aware shell contexts. This code
//! does not read standard input, a terminal, files, or the model.
//!
//! Provides context-aware completions:
//! - Command names (find, show, stats, convert, info, last, saves, use, help, exit, quit)
//! - Subcommand names (show system, show base)
//! - Flag names (--biome, --nearest, etc.)
//! - Biome names from the Biome enum
//! - Base names from the loaded model
//! - System names from the loaded model
//! - Galaxy reference names for the `galaxy` command

use nms_core::galaxy::Galaxy;
use reedline::{Completer, Span, Suggestion};

/// Owned base and system name snapshot supplied to the REPL completer.
#[derive(Clone)]
pub struct ModelCompletions {
    /// Known base names (original casing).
    pub base_names: Vec<String>,
    /// Known system names (original casing).
    pub system_names: Vec<String>,
}

/// REPL tab completer with static command knowledge and an owned model-name snapshot.
///
/// Its [`Completer::complete`] implementation treats `pos` as a UTF-8 byte
/// offset and slices `line[..pos]`; callers must supply an in-range byte offset
/// at a character boundary.
///
/// # Panics
///
/// Panics when `pos` is outside `line` or is not a UTF-8 character boundary.
pub struct CopilotCompleter {
    model_data: ModelCompletions,
}

impl CopilotCompleter {
    /// Create a completer that owns the supplied model-name snapshot.
    ///
    /// The vectors are consumed as provided; they are not sorted, deduplicated,
    /// or refreshed when the model changes. The REPL constructs a new completer
    /// snapshot when it publishes a different active save generation.
    ///
    /// # Examples
    ///
    /// This checks whole ordered suggestion projections, including replacement
    /// spans, whitespace behavior, optional metadata, the fixed command lists,
    /// galaxy quoting, and the first-20 named-candidate limit.
    ///
    /// ```
    /// use nms_copilot::completer::{CopilotCompleter, ModelCompletions};
    /// use reedline::{Completer, Suggestion};
    ///
    /// fn projection(items: Vec<Suggestion>) -> Vec<(String, usize, usize, bool, bool, bool, bool, bool, bool)> {
    ///     items.into_iter().map(|item| (
    ///         item.value, item.span.start, item.span.end, item.append_whitespace,
    ///         item.display_override.is_none(), item.description.is_none(),
    ///         item.style.is_none(), item.extra.is_none(), item.match_indices.is_none(),
    ///     )).collect()
    /// }
    /// fn completer(base_names: Vec<String>, system_names: Vec<String>) -> CopilotCompleter {
    ///     CopilotCompleter::new(ModelCompletions { base_names, system_names })
    /// }
    /// let mut c = completer(
    ///     vec!["Alpha Base".into(), "Alpine".into(), "ALPHA BASE".into(), "Beta".into()],
    ///     vec![],
    /// );
    /// assert_eq!(projection(c.complete("show base al", 12)), vec![
    ///     ("\"Alpha Base\"".into(), 10, 12, true, true, true, true, true, true),
    ///     ("Alpine".into(), 10, 12, true, true, true, true, true, true),
    ///     ("\"ALPHA BASE\"".into(), 10, 12, true, true, true, true, true, true),
    /// ]);
    /// assert_eq!(
    ///     c.complete("", 0).into_iter().map(|s| s.value).collect::<Vec<_>>(),
    ///     vec!["convert", "exit", "find", "galaxy", "help", "info", "last", "list", "map", "quit", "reset", "route", "saves", "set", "show", "stats", "status", "use"],
    /// );
    /// assert_eq!(
    ///     c.complete("list ", 5).into_iter().map(|s| s.value).collect::<Vec<_>>(),
    ///     vec!["bases", "biomes", "galaxies", "glyphs", "systems"],
    /// );
    /// assert!(c.complete("nonsense ", 9).is_empty());
    /// assert_eq!(projection(c.complete("galaxy \"hilb", 12)), vec![
    ///     ("\"Hilbert Dimension\"".into(), 7, 12, true, true, true, true, true, true),
    /// ]);
    /// let names = (0..21).map(|i| format!("Base-{i:02}")).collect::<Vec<_>>();
    /// let mut capped = completer(names, vec![]);
    /// assert_eq!(
    ///     capped.complete("show base ", 10).into_iter().map(|s| s.value).collect::<Vec<_>>(),
    ///     vec!["Base-00", "Base-01", "Base-02", "Base-03", "Base-04", "Base-05", "Base-06", "Base-07", "Base-08", "Base-09", "Base-10", "Base-11", "Base-12", "Base-13", "Base-14", "Base-15", "Base-16", "Base-17", "Base-18", "Base-19"],
    /// );
    /// ```
    pub fn new(model_data: ModelCompletions) -> Self {
        Self { model_data }
    }
}

const COMMANDS: &[&str] = &[
    "convert", "exit", "find", "galaxy", "help", "info", "last", "list", "map", "quit", "reset",
    "route", "saves", "set", "show", "stats", "status", "use",
];

const SHOW_SUBCOMMANDS: &[&str] = &["system", "base"];

const LIST_SUBCOMMANDS: &[&str] = &["bases", "biomes", "galaxies", "glyphs", "systems"];

const FIND_FLAGS: &[&str] = &[
    "--biome",
    "--infested",
    "--within",
    "--nearest",
    "--named",
    "--discoverer",
    "--from",
];

const STATS_FLAGS: &[&str] = &["--biomes", "--discoveries"];

const CONVERT_FLAGS: &[&str] = &[
    "--glyphs", "--coords", "--ga", "--voxel", "--ssi", "--planet", "--galaxy",
];

const ROUTE_FLAGS: &[&str] = &[
    "--algo",
    "--biome",
    "--from",
    "--max-targets",
    "--round-trip",
    "--target",
    "--warp-range",
    "--within",
];

const SET_SUBCOMMANDS: &[&str] = &["position", "biome", "warp-range"];

const RESET_TARGETS: &[&str] = &["position", "biome", "warp-range", "all"];

const BIOME_NAMES: &[&str] = &[
    "Lush",
    "Toxic",
    "Scorched",
    "Radioactive",
    "Frozen",
    "Barren",
    "Dead",
    "Weird",
    "Red",
    "Green",
    "Blue",
    "Swamp",
    "Lava",
    "Waterworld",
];

impl Completer for CopilotCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let line_to_pos = &line[..pos];
        let words: Vec<&str> = line_to_pos.split_whitespace().collect();
        // Lowercase words for case-insensitive context matching
        let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
        let lower_refs: Vec<&str> = lower.iter().map(|s| s.as_str()).collect();
        let trailing_space = line_to_pos.ends_with(' ');

        let (partial, candidates) = match lower_refs.as_slice() {
            [] => ("", COMMANDS.to_vec()),
            [_] if !trailing_space => (words[0], COMMANDS.to_vec()),

            ["galaxy", ..] => return self.complete_galaxy_context(line_to_pos, pos),

            ["list"] if trailing_space => ("", LIST_SUBCOMMANDS.to_vec()),
            ["list", _] if !trailing_space => (words[1], LIST_SUBCOMMANDS.to_vec()),

            ["show"] if trailing_space => ("", SHOW_SUBCOMMANDS.to_vec()),
            ["show", _] if !trailing_space => (words[1], SHOW_SUBCOMMANDS.to_vec()),

            ["show", "base"] if trailing_space => {
                return self.complete_names("", &self.model_data.base_names, pos);
            }
            ["show", "base", _] if !trailing_space => {
                return self.complete_names(words[2], &self.model_data.base_names, pos);
            }

            ["show", "system"] if trailing_space => {
                return self.complete_names("", &self.model_data.system_names, pos);
            }
            ["show", "system", _] if !trailing_space => {
                return self.complete_names(words[2], &self.model_data.system_names, pos);
            }

            ["set"] if trailing_space => ("", SET_SUBCOMMANDS.to_vec()),
            ["set", _] if !trailing_space => (words[1], SET_SUBCOMMANDS.to_vec()),

            ["set", "biome"] if trailing_space => {
                return self.filter_suggestions("", BIOME_NAMES, pos);
            }
            ["set", "biome", _] if !trailing_space => {
                return self.filter_suggestions(words[2], BIOME_NAMES, pos);
            }

            ["set", "position"] if trailing_space => {
                return self.complete_names("", &self.model_data.base_names, pos);
            }
            ["set", "position", _] if !trailing_space => {
                return self.complete_names(words[2], &self.model_data.base_names, pos);
            }

            ["reset"] if trailing_space => ("", RESET_TARGETS.to_vec()),
            ["reset", _] if !trailing_space => (words[1], RESET_TARGETS.to_vec()),

            [cmd, ..] if *cmd == "find" => {
                return self.complete_find_context(line_to_pos, &words, pos);
            }

            [cmd, ..] if *cmd == "route" => {
                return self.complete_route_context(line_to_pos, &words, pos);
            }

            [cmd, ..] if *cmd == "stats" => {
                let partial = if trailing_space {
                    ""
                } else {
                    words.last().copied().unwrap_or("")
                };
                (partial, STATS_FLAGS.to_vec())
            }

            [cmd, ..] if *cmd == "convert" => {
                let partial = if trailing_space {
                    ""
                } else {
                    words.last().copied().unwrap_or("")
                };
                (partial, CONVERT_FLAGS.to_vec())
            }

            _ => return vec![],
        };

        self.filter_suggestions(partial, &candidates, pos)
    }
}

impl CopilotCompleter {
    fn complete_galaxy_context(&self, line_to_pos: &str, pos: usize) -> Vec<Suggestion> {
        let Some((_, value_tail)) = line_to_pos.split_once(char::is_whitespace) else {
            return vec![];
        };
        let value_tail = value_tail.trim_start();
        let start = pos.saturating_sub(value_tail.len());
        let opening_quote = value_tail.starts_with('"');
        let partial = if opening_quote {
            &value_tail[1..]
        } else {
            value_tail
        };
        let names: Vec<String> = (0..=u8::MAX)
            .map(|index| Galaxy::by_index(index).name.to_string())
            .collect();
        self.complete_names_at(partial, &names, start, pos)
    }

    fn complete_find_context(
        &self,
        line_to_pos: &str,
        words: &[&str],
        pos: usize,
    ) -> Vec<Suggestion> {
        let last = if line_to_pos.ends_with(' ') {
            ""
        } else {
            words.last().copied().unwrap_or("")
        };

        let prev = if line_to_pos.ends_with(' ') {
            words.last().copied()
        } else if words.len() >= 2 {
            Some(words[words.len() - 2])
        } else {
            None
        };

        if prev == Some("--biome") {
            return self.filter_suggestions(last, BIOME_NAMES, pos);
        }

        if prev == Some("--from") {
            return self.complete_names(last, &self.model_data.base_names, pos);
        }

        self.filter_suggestions(last, FIND_FLAGS, pos)
    }

    fn complete_route_context(
        &self,
        line_to_pos: &str,
        words: &[&str],
        pos: usize,
    ) -> Vec<Suggestion> {
        let last = if line_to_pos.ends_with(' ') {
            ""
        } else {
            words.last().copied().unwrap_or("")
        };

        let prev = if line_to_pos.ends_with(' ') {
            words.last().copied()
        } else if words.len() >= 2 {
            Some(words[words.len() - 2])
        } else {
            None
        };

        if prev == Some("--biome") {
            return self.filter_suggestions(last, BIOME_NAMES, pos);
        }

        if prev == Some("--from") {
            return self.complete_names(last, &self.model_data.base_names, pos);
        }

        self.filter_suggestions(last, ROUTE_FLAGS, pos)
    }

    fn complete_names(&self, partial: &str, names: &[String], pos: usize) -> Vec<Suggestion> {
        self.complete_names_at(partial, names, pos - partial.len(), pos)
    }

    fn complete_names_at(
        &self,
        partial: &str,
        names: &[String],
        start: usize,
        pos: usize,
    ) -> Vec<Suggestion> {
        let lower = partial.to_lowercase();
        names
            .iter()
            .filter(|n| n.to_lowercase().starts_with(&lower))
            .take(20)
            .map(|n| {
                let value = if n.contains(' ') {
                    format!("\"{n}\"")
                } else {
                    n.clone()
                };
                Suggestion {
                    value,
                    display_override: None,
                    description: None,
                    style: None,
                    extra: None,
                    span: Span::new(start, pos),
                    append_whitespace: true,
                    match_indices: None,
                }
            })
            .collect()
    }

    fn filter_suggestions(
        &self,
        partial: &str,
        candidates: &[&str],
        pos: usize,
    ) -> Vec<Suggestion> {
        let lower = partial.to_lowercase();
        candidates
            .iter()
            .filter(|c| c.to_lowercase().starts_with(&lower))
            .map(|c| Suggestion {
                value: c.to_string(),
                display_override: None,
                description: None,
                style: None,
                extra: None,
                span: Span::new(pos - partial.len(), pos),
                append_whitespace: true,
                match_indices: None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_completer() -> CopilotCompleter {
        CopilotCompleter::new(ModelCompletions {
            base_names: vec![
                "Acadia National Park".into(),
                "Alpha Base".into(),
                "Beta Station".into(),
            ],
            system_names: vec!["Gugestor Colony".into(), "Esurad".into()],
        })
    }

    #[test]
    fn test_complete_empty_line_shows_commands() {
        let mut c = test_completer();
        let results = c.complete("", 0);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"find"));
        assert!(values.contains(&"show"));
        assert!(values.contains(&"exit"));
        assert!(values.contains(&"galaxy"));
    }

    #[test]
    fn test_complete_partial_command() {
        let mut c = test_completer();
        let results = c.complete("fi", 2);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].value, "find");
    }

    #[test]
    fn test_complete_show_subcommands() {
        let mut c = test_completer();
        let results = c.complete("show ", 5);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"system"));
        assert!(values.contains(&"base"));
    }

    #[test]
    fn test_complete_show_base_names() {
        let mut c = test_completer();
        let results = c.complete("show base A", 11);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.iter().any(|v| v.contains("Acadia")));
        assert!(values.iter().any(|v| v.contains("Alpha")));
    }

    #[test]
    fn test_complete_base_name_with_spaces_is_quoted() {
        let mut c = test_completer();
        let results = c.complete("show base Aca", 13);
        assert!(!results.is_empty());
        assert!(results[0].value.starts_with('"'));
    }

    #[test]
    fn test_complete_find_flags() {
        let mut c = test_completer();
        let results = c.complete("find --b", 8);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"--biome"));
    }

    #[test]
    fn test_complete_biome_after_flag() {
        let mut c = test_completer();
        let results = c.complete("find --biome L", 14);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"Lush"));
        assert!(values.contains(&"Lava"));
    }

    #[test]
    fn test_complete_from_base_names() {
        let mut c = test_completer();
        let results = c.complete("find --from B", 13);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.iter().any(|v| v.contains("Beta")));
    }

    #[test]
    fn test_complete_show_system_names() {
        let mut c = test_completer();
        let results = c.complete("show system G", 13);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.iter().any(|v| v.contains("Gugestor")));
    }

    #[test]
    fn test_complete_stats_flags() {
        let mut c = test_completer();
        let results = c.complete("stats --b", 9);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"--biomes"));
    }

    #[test]
    fn test_complete_convert_flags() {
        let mut c = test_completer();
        let results = c.complete("convert --g", 11);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"--glyphs"));
        assert!(values.contains(&"--ga"));
        assert!(values.contains(&"--galaxy"));
    }

    #[test]
    fn test_complete_case_insensitive_command() {
        let mut c = test_completer();
        // Typing "FI" should still match "find"
        let results = c.complete("FI", 2);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].value, "find");
    }

    #[test]
    fn test_complete_last_command() {
        let mut c = test_completer();
        let results = c.complete("la", 2);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].value, "last");
    }

    #[test]
    fn test_complete_case_insensitive_show_subcommand() {
        let mut c = test_completer();
        let results = c.complete("SHOW ", 5);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"system"));
        assert!(values.contains(&"base"));
    }

    #[test]
    fn test_complete_case_insensitive_show_base() {
        let mut c = test_completer();
        let results = c.complete("Show Base a", 11);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.iter().any(|v| v.contains("Acadia")));
    }

    #[test]
    fn test_complete_route_flags() {
        let mut c = test_completer();
        let results = c.complete("route --b", 9);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"--biome"));
    }

    #[test]
    fn test_complete_route_biome_after_flag() {
        let mut c = test_completer();
        let results = c.complete("route --biome L", 15);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"Lush"));
        assert!(values.contains(&"Lava"));
    }

    #[test]
    fn test_complete_route_from_base_names() {
        let mut c = test_completer();
        let results = c.complete("route --from A", 14);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.iter().any(|v| v.contains("Alpha")));
    }

    #[test]
    fn test_complete_route_all_flags() {
        let mut c = test_completer();
        let results = c.complete("route ", 6);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"--algo"));
        assert!(values.contains(&"--biome"));
        assert!(values.contains(&"--from"));
        assert!(values.contains(&"--target"));
        assert!(values.contains(&"--warp-range"));
        assert!(values.contains(&"--within"));
        assert!(values.contains(&"--round-trip"));
        assert!(values.contains(&"--max-targets"));
    }

    #[test]
    fn test_complete_route_in_command_list() {
        let mut c = test_completer();
        let results = c.complete("r", 1);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"route"));
        assert!(values.contains(&"reset"));
    }

    #[test]
    fn test_complete_list_subcommands() {
        let mut c = test_completer();
        let results = c.complete("list ", 5);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"galaxies"));
        assert!(values.contains(&"biomes"));
        assert!(values.contains(&"glyphs"));
        assert!(values.contains(&"bases"));
        assert!(values.contains(&"systems"));
    }

    #[test]
    fn test_complete_list_partial() {
        let mut c = test_completer();
        let results = c.complete("list g", 6);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"galaxies"));
        assert!(values.contains(&"glyphs"));
        assert!(!values.contains(&"biomes"));
    }

    #[test]
    fn test_complete_case_insensitive_find_flags() {
        let mut c = test_completer();
        let results = c.complete("FIND --b", 8);
        let values: Vec<&str> = results.iter().map(|s| s.value.as_str()).collect();
        assert!(values.contains(&"--biome"));
    }

    #[test]
    fn test_complete_galaxy_name_prefixes_and_quoted_value_span() {
        let mut c = test_completer();
        let cases = [
            ("gal", "galaxy"),
            ("galaxy Ei", "Eissentam"),
            ("galaxy H", "\"Hilbert Dimension\""),
        ];
        for (line, expected) in cases {
            let results = c.complete(line, line.len());
            let suggestion = results
                .iter()
                .find(|suggestion| suggestion.value == expected)
                .unwrap_or_else(|| panic!("missing {expected} for {line}"));
            if line == "galaxy Ei" {
                assert_eq!(suggestion.span, Span::new("galaxy ".len(), line.len()));
            }
        }

        let line = "galaxy \"Hilbert D";
        let results = c.complete(line, line.len());
        let suggestion = results
            .iter()
            .find(|suggestion| suggestion.value == "\"Hilbert Dimension\"")
            .expect("quoted multi-word galaxy completion");
        assert_eq!(suggestion.span, Span::new("galaxy ".len(), line.len()));
        assert!(matches!(
            crate::commands::parse_line(&format!("galaxy {}", suggestion.value)).unwrap(),
            Some(crate::commands::Action::Galaxy { selection: Some(name) }) if name == "Hilbert Dimension"
        ));
    }

    #[test]
    fn test_complete_galaxy_values_reconstruct_and_parse_exactly() {
        let cases = [
            (
                "galaxy ",
                7,
                "galaxy \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            (
                "galaxy   ",
                9,
                "galaxy   \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            (
                "galaxy Hilbert ",
                7,
                "galaxy \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            (
                "galaxy \"Hilbert ",
                7,
                "galaxy \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            (
                "galaxy Hilbert D",
                7,
                "galaxy \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            (
                "galaxy \"Hilbert D",
                7,
                "galaxy \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            (
                "galaxy \"hIlBeRt ",
                7,
                "galaxy \"Hilbert Dimension\"",
                "Hilbert Dimension",
            ),
            ("galaxy Ei", 7, "galaxy Eissentam", "Eissentam"),
        ];

        for (line, expected_start, expected_line, expected_selection) in cases {
            let mut c = test_completer();
            let suggestion = c
                .complete(line, line.len())
                .into_iter()
                .find(|suggestion| {
                    suggestion.value
                        == if expected_selection == "Hilbert Dimension" {
                            "\"Hilbert Dimension\""
                        } else {
                            "Eissentam"
                        }
                })
                .unwrap_or_else(|| panic!("missing completion for {line:?}"));

            assert_eq!(
                suggestion.span,
                Span::new(expected_start, line.len()),
                "{line:?}"
            );
            let reconstructed = format!(
                "{}{}{}",
                &line[..suggestion.span.start],
                suggestion.value,
                &line[suggestion.span.end..]
            );
            assert_eq!(reconstructed, expected_line, "{line:?}");
            assert!(matches!(
                crate::commands::parse_line(&reconstructed).unwrap(),
                Some(crate::commands::Action::Galaxy { selection: Some(name) })
                    if name == expected_selection
            ));
        }
    }

    #[test]
    fn test_complete_galaxy_prefix_negative_and_cap_controls() {
        let mut c = test_completer();
        assert!(c.complete("galaxy NotARealGalaxy ", 22).is_empty());

        let hilbert = c.complete("galaxy Hilbert", 14);
        assert!(!hilbert.is_empty());
        assert!(hilbert.iter().all(|suggestion| {
            suggestion
                .value
                .trim_matches('"')
                .to_lowercase()
                .starts_with("hilbert")
        }));
        assert!(
            !hilbert
                .iter()
                .any(|suggestion| suggestion.value == "Euclid")
        );

        let all = c.complete("galaxy ", 7);
        assert_eq!(all.len(), 20);
        assert!(all.iter().any(|suggestion| {
            suggestion.value == "\"Hilbert Dimension\"" && suggestion.span == Span::new(7, 7)
        }));
    }
}
