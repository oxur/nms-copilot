# Slice04 CC closing report

- Client date: 2026-11-20 America/Chicago
- Contributor: CC
- Disposition: **Proposed done; CDC verification and acceptance pending.**
- Source worktree: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`
- Branch: `codex/project02-arc01-inventory`
- Accepted base: `24aa09797857fb1e971cf6234bef173a080b76dc`
Source commit: `031d981aca657f14b1a0554ee7528d266c71826d`

## Implemented

- Added the native REPL `saves` inventory and `use` selector/account-slot/chooser actions. Listing is read-only, shared selection resolution is reused, selectors and chooser cancellation preserve the old selection, and the existing editor is retained while its completion model changes.
- A switch now cold-loads a candidate model, rechecks its file observation, prepares a candidate watcher/coordinator in a paused state, prepares its MCP event bridge, and only then commits the observed selection. Publication moves model, session, selection, editor completion and observer ownership together. The old coordinator is joined outside route locks before candidate processing/cache writes are activated. The same HTTP listener remains active.
- Registered watcher generations carry an opaque expected native identity. The watcher checks the identity parsed from its existing checked observation before applying a delta or advancing baseline. A replacement occupant is rejected with a local warning that does not include the raw identity, and valid normalized decimal/hex/native representations resume. Legacy exact-path watchers remain unrestricted.
- Registered cache paths now include both replica ID and physical filename. This avoids treating `save.hg` and `save2.hg` within one replica as the same cached atlas. Configured cache roots use the same namespace; unregistered exact paths retain the existing layout.
- Added active save/context prompt and status labels, switch-reset messaging, help/completion, and configuration/REPL documentation.

## CC verification

| Check | Result |
|---|---|
| `make format` | Passed |
| `make lint` | Passed; Clippy and format check |
| `cargo check -p nms-copilot --no-default-features --offline` | Passed |
| `cargo build -p nms-copilot --offline` | Passed; latest default-feature debug binary rebuilt after the cache-path change |
| `cargo test -p nms-save -p nms-watch -p nms-mcp -p nms-copilot --lib --offline --quiet` | Passed: 136 save, 41 watch, 50 MCP, 217 Copilot tests |
| Focused source controls | Passed: normalized watcher identity reject/restore and unpinned legacy control; queued retired-generation event rejection; paused coordinator does not apply/update/write before activation; distinct registered physical-file cache paths |
| `git diff --check` | Passed |

The tests use temporary directories and synthetic save fixtures. The no-default-features Copilot route was checked separately. No live household save, user configuration, or external service was read or modified.

## Native replay reported by CDC

CDC reported successful replay against the default-feature debug binary using temporary app state and isolated registered fixtures. The `watch_identity.py` control verified replacement-occupant rejection, the previous cache remaining unchanged, restoration, and unrestricted exact-path behavior. The `switch.py` replay verified terminal command completion and inventory, chooser cancellation, lock and atomic-replacement/corrupt-candidate retention, same-session MCP reads and three resource invalidations, session reset/history retention/new model completion, rapid A→B→A and same-slot manual→autosave watching, configured-cache isolation, and restart selection.

That replay exposed an additional same-replica physical-file cache collision: an autosave could be selected while a warm cache returned the manual save's model. CC changed the registered namespace to include the concrete filename and added a path regression. CDC's follow-up process replay confirmed that the preferred autosave returned voxel 132 from both normal cache-enabled and cold startup, the manual cache remained intact, and config/registry bytes were unchanged. SW-05's alternate-file cache control therefore passed after the correction.

CDC's final replay rerun added explicit prompt-readiness synchronization. CDC reports that all four independent native replay groups now pass reliably on the latest binary: switched session with same socket/SSE, configured cache rollback/isolation, preferred autosave exact restart under both cache layouts, and guarded watched identity with cache/restore controls.

## Acceptance disposition

CC proposes that SW-01 through SW-07 are implemented. The native process replay is strong evidence for SW-01–SW-04 and SW-06, and the source controls cover retired-event filtering, paused candidate work, and watcher identity. SW-05's alternate-file warm/cold/restart replay passed after the latest cache correction. Workspace-wide tests were not run here; the native workspace baseline has known sandbox-sensitive watcher integration failures, while the affected crate library suites above passed. CDC owns remaining replay, evidence reconciliation, ledger updates and final acceptance.

## Correction round — 2026-11-20

- Correction source pin: `031d981aca657f14b1a0554ee7528d266c71826d`
- Correction commit: `38ea7f2dca8f0c5cafc67fb0dd3e95e1cc17fc0e`
Committed source paths: `crates/nms-copilot/src/main.rs`, `crates/nms-copilot/src/completer.rs`.

CDC reproduced two narrow failures. First, after a registered save file was removed without refreshing the registry, `saves` printed the stored historical `current` status and marked it active as though it were still selectable. The corrected projection uses fresh `available_selections` for current availability, uses checked display labels once, preserves the active marker for the model still loaded while reporting `unavailable` or conflict separately, and retains non-registry available rows. Fallback save/account labels replace control characters; regression tests cover a removed active row, current checked label, and terminal-safe output.

Second, `cargo test --workspace --offline` failed only the `CopilotCompleter::new` doctest because its expected fixed command list omitted `saves` and `use`. That failure is preserved here as the independently reported full-suite flag. The expected list now contains both commands, and completer documentation reflects that a new model snapshot is built when the active generation changes.

Correction receipts: `make format` passed; `make lint` passed; `cargo test -p nms-copilot --lib --bin nms-copilot --offline` passed (217 library and 20 binary tests); focused registered-inventory tests passed (2); `cargo test -p nms-copilot --doc --offline completer::CopilotCompleter::new` passed (1 doctest); `git diff --check HEAD^ HEAD` passed. Both required trailers were confirmed with `git interpret-trailers --parse`; the source worktree is clean at the correction commit.

CC did not rerun the full workspace suite or no-default-feature route in this correction round. CDC owns those repeat gates and the corresponding native verification; Slice04 remains proposed done pending CDC reconciliation and acceptance.
