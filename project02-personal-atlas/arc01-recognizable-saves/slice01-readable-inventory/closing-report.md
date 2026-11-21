# CC return — Project02 / Arc01 / Slice01

Status: CC implementation and local gates complete; proposed-done only. CDC independent verification and disposition remain pending.

## Assignment and intake

- Active assignment: `cc-prompt-iteration01.md`, carried original behavior contract `cc-prompt.md`.
- Source checkout: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`, branch `codex/project02-arc01-inventory`, initial HEAD `8ff160bd4054612f8f72c99dc980ae29fc0232c4`. Initial status was clean.
- Planning checkout: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/planning/project02-personal-atlas`, current local Project02 planning state. This report is the only planned write there.
- Model evidence: the runtime context available to CC did not expose a model-name label. CDC's handoff reports the assigned checkout, but no explicit CC model mismatch was reported.

### Required text and query coverage

- Required-full: repository `AGENTS.md` supplied in task context; active iteration prompt (9 lines); original prompt (74 lines); slice plan (40 lines); slice ledger (13 lines); arc plan (61 lines); arc ledger (14 lines). Loaded complete file contents.
- Required-section: `project-plan.md` sections “Purpose and finish line” (9–14), “Accepted starting point” (15–22), “In scope and bounded data coverage” (23–40), “Acceptance journeys” (41–54), “Six-arc roadmap” (55–84 including table and following paragraph), and “Definition of done and authority” (105–114). Loaded the full requested ranges; unrelated design and history sections were not required.
- Required-section: `artifacts/save-account-ux.md` ownership notice and sections “What the user sees,” “Identity rules,” “Selection contract,” and “Scanning, configuration, and switching” (lines 1–84). Loaded complete requested content.
- Guidance: collaboration-framework entrypoint; work-verification ledger discipline; engineering-methods implementation prompt authoring sections “Required reading and CC intake” and “Review readiness before issuing”; Rust guidelines entrypoint and AP-02/03/06/09 and EH-01/04. CLI-specific guidance to be loaded before CLI edits.
- Required-data at source HEAD: queried definitions/usages for locator account/save/slot methods, `SaveRoot`/`CommonStateData`, checked parser/decode stages and errors, CLI `Commands::Saves`, saves handler and completion tests, and `test_saves_*` integration cases. Full relevant definition and caller bodies for locator (`list_accounts`, `list_saves`, `group_into_slots`, `SaveSlot::most_recent`), checked decode/parser, CLI dispatch/handler and test fixtures were inspected. The matched CLI saves tests are `test_saves_command_reports_exact_accounts_slots_and_recent_types` and `test_saves_lists_all_thirty_canonical_fake_files_without_parsing_payloads`; the latter preserves physical filename/slot assertions but its old no-parse/table-output expectations conflict intentionally with the new inventory contract.
- Conditional decoder material: triggered because the contract requires shared bounded decoder plumbing. Before decoder edits, inspect complete affected helpers, callers, relevant error definitions and LZ4 dependency API. Completion expectations are inspected; changing their root grammar expectations is not currently triggered because options are nested under `saves`.
- Conditional parser changes are limited to factoring the existing validated pipeline for bounded decode; no project-wide parser redesign or unsafe code is authorized.

### Contract readback before source edits

Arc01's first increment is a shared, read-only physical-file inventory and usable `nms saves` CLI output. Scope is limited to `nms-save` scanning/metadata, the saves command, focused behavior tests and user documentation. No persistent IDs, identity merging, aliases, selection/startup behavior, database, graph, REPL/MCP selection, console containers, or changes to other command resolution are in scope (arc plan “Slice breakdown” and “Decisions and held work”; slice plan “Binding design and exclusions”).

The scanner accepts repeatable account-container `--root` paths and otherwise uses the existing checked host root. Canonical-equivalent roots are scanned once in first-seen order and retained as duplicate diagnostics. It scans only immediate account directories and accepted physical save filenames, sorted deterministically. Each slot keeps distinct manual and auto observations. The locator's newest timestamp chooses the preferred file and manual wins an exact timestamp tie. A failed newest physical file stays the preferred failure; an older readable partner cannot supply its displayed label. Save names, slot equality, paths and platform tokens are metadata, not identity; platform is the last recorded value. Empty valid names use `Unnamed save · slot N`.

Each file observation preserves path, physical type, timestamp (or explicit unknown), status, stable diagnostic code and bounded diagnostic text; metadata is copied from the checked parser's `CommonStateData.save_name`, `ActiveContext`, and `Platform` only. Failures remain per-file/per-root so successful rows survive. A complete empty root succeeds; command exit is 0 if any root scan completes (even with file failures), 1 if none complete, while JSON still emits the full report for report-bearing exit 1. Avoid save-payload output and do not mutate files or app state.

Raw file reads must enforce 64 MiB with a `limit + 1` sentinel and decoded output 256 MiB aggregate with checked arithmetic before appending, including plaintext and all compressed blocks. Existing per-block validation and the same key mapping/address validation must remain shared with normal parsing; bound actual decoder destination buffers, not just headers. Compare file size/mtime before and after one read/parse and label detected changes `changing`; there is no retry. Work is sequential and retains no full parsed save after metadata extraction. These byte limits do not claim an RSS or CPU-time bound.

Human output is one flat table, scan-local account labels in deterministic order, duplicate-name disambiguators and no raw account IDs/paths by default; details adds paths, both physical metadata/timestamps and diagnostics. JSON is one schema-version-1 object with `roots` and flat `saves`, preserving equivalent status/metadata and stable snake_case diagnostic codes. Both modes are plain, prompt-free stdout without ANSI. Document fields, temporary labels and partial-success exit policy.

Acceptance remains proposed until CDC independently reproduces the ledger: four literal saves across accounts/roots; manual/auto timestamp order and ties; failed newest vs older; canonical filename controls; duplicates, missing/empty roots and partial errors; non-ASCII/empty/duplicate labels; injected raw/decoded exact and plus-one limits across plaintext and multi-block LZ4; real CLI human/details/JSON parity and exit policy; unchanged input/config bytes; retained unrelated `info --save`, static command and completion behavior. Required gate order is format, lint, package tests, workspace tests. Local tests do not prove supported-target/MSRV, native chooser, whole-arc or hosted CI acceptance. CC will report per-row proposed disposition only; CDC owns independent verification and planning index.

## Implementation and verification

### Candidate implementation

- `nms-save` now exposes a versioned, read-only physical-save inventory. It canonicalizes/deduplicates roots, scans accepted immediate account/file layout deterministically, groups manual/auto files by locator slot, retains per-root/per-file errors, and extracts only validated save-name/context/platform metadata. It uses stable diagnostic categories and safe human-facing detail text.
- The scanner opens each regular file once, performs bounded reads, compares metadata on that handle around the read/parse and performs a final path metadata check to detect observable replacement/disappearance. This detects some concurrent changes; it does not provide atomic snapshots or a retry.
- Shared decoding now supports the contract's 64 MiB raw and 256 MiB aggregate decoded-output ceilings, including plaintext and compressed blocks. Decoded-size arithmetic is checked before writes. Existing per-block checks and shared parser validation/key mapping/address validation remain in the same parse path. No manifest/dependency changes were needed.
- `nms saves` accepts repeatable `--root`, `--details`, and `--json`, uses checked default-root resolution, renders safe flat no-color human output or schema-version-1 JSON, and returns partial-success status as specified. README links the new `docs/saves.md` reference.
- Focused integration coverage preserves 30 canonical physical-file observations, all 15 slot/type/preferred-auto expectations, explicit and isolated-HOME default-root behavior, partial/all-root errors, canonical duplicate roots, control/non-ASCII/empty labels, JSON, source immutability, and corrupt-newest behavior. Parent CDC reports a preliminary synthetic CLI witness passed against an available binary; it is CDC evidence, not a CC gate or acceptance.

### Gate evidence

Source worktree: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`, branch `codex/project02-arc01-inventory`, initial HEAD `8ff160bd4054612f8f72c99dc980ae29fc0232c4`. Test commands ran with no custom environment variables.

- `make format && make lint` passed after final edits. Clippy emitted the existing future-incompatibility notice for `proc-macro-error2 v2.0.1`.
- `cargo test -p nms-save -p nms-cli` passed, including their unit/integration/doctests. A preceding run caught and led to correction of two new-test expectation mistakes; the final package run passed.
- A full `cargo test --workspace` invocation previously exited 0 while another filtered workspace test sequence may still have been running. Its scheduling was not cleanly isolated, so it is not relied on as the definitive workspace result.
- Serialized workspace command `set -o pipefail; cargo test --workspace --quiet -- --test-threads=1 2>&1 | tail -n 90` exited 101. Workspace suites before `nms-copilot --lib` passed; that crate reported 207 passed and these six failures:
  - `coordinator::additional_tests::test_failed_cache_write_does_not_stop_later_update_or_observers`: `crates/nms-copilot/src/coordinator.rs:520:14`, `coordinator publishes watched update: Timeout`.
  - `coordinator::additional_tests::test_no_cache_path_never_invokes_writer`: same location/message.
  - `coordinator::observer_and_drop_tests::test_drop_waits_for_inflight_cache_writer_and_update_publication`: `:1139:14`, `first writer entered barrier: Timeout`.
  - `coordinator::observer_and_drop_tests::test_observers_receive_order_without_backpressure_or_history`: `:520:14`, `coordinator publishes watched update: Timeout`.
  - `coordinator::tests::test_blocked_writer_releases_model_and_preserves_update_order`: `:743:61`, `called Result::unwrap() on an Err value: Timeout`.
  - `coordinator::tests::test_real_watcher_applies_complete_state_and_persists_matching_version`: `:520:14`, `coordinator publishes watched update: Timeout`.
- Exact workspace command environment: no custom env vars; `set -o pipefail` was set in the shell. An earlier filtered invocation used the same cargo args and piped through `rg` and had the same six failure names. The tests appear timing-sensitive, but CC does not assign cause from this evidence.
- Isolated reproduction command `cargo test -p nms-copilot --lib -- --test-threads=1 --nocapture` exited 0: 213 passed, 0 failed, 3.39 seconds. This separates the observed workspace-only failure from a repeatable isolated package failure; no pristine-base comparison was run by CC.
- After the CC candidate tests, parent CDC reported that pristine baseline `8ff160b` independently reproduced the same six coordinator timeout names and assertion locations in default `cargo test --workspace` (207 passed/6 failed in that suite; exit 101). This is recorded as CDC-reported evidence, not a CC-run baseline gate. CDC plans to rerun the candidate with the native file-notification permissions needed for an exact workspace verification.
- `git diff --check` passed on the final candidate before commit.

### Scope and recovery notes

- A README edit was initially applied to the original root checkout by using the wrong path. I copied the exact two-line change into the dedicated checkout, confirmed that the root checkout's README diff/status returned empty, and left its index unstaged. `git restore -- README.md` in the root checkout was denied because Git could not create `.git/index.lock`; I then reversed exactly my own two edits with a targeted patch. Parent confirmed the dedicated README change is present. This was a path-placement correction, not a source change in the root checkout.
- Local lint/test correction attempts included an early duplicate-export Clippy finding, a needless borrow, an unused import, and two mistaken test expectations; each was corrected before the final focused package pass. No changes were made to plans, parent ledgers, or the source root checkout.
- The source candidate is scoped to README/docs and the `nms-save`/`nms-cli` implementation and tests. Local commit `61ea35d3691f754b22036d631d967cb2e91217c5` (`feat: inventory readable NMS saves`) covers the 11 named paths, was created using `git add --` and `git commit --only`, and includes both required co-author trailers. The dedicated source checkout is clean at this commit. No push, PR, merge, or publication is authorized or performed.

## Proposed ledger dispositions

| Criterion | CC proposed disposition | Evidence boundary |
|---|---|---|
| INV-01 bounded physical scan and metadata extraction | Proposed done | Implementation plus focused `nms-save` tests; CDC must reproduce. |
| INV-02 roots, deterministic rows, slots, physical types and preferred-file rules | Proposed done | Migrated 30-file/15-slot JSON expectations and locator-focused tests; CDC must reproduce. |
| INV-03 stable diagnostics, partial roots and corrupt-newest semantics | Proposed done | `saves_inventory_integration` cases; CDC's independent temp-root CLI reproduction remains due. |
| INV-04 human/details/JSON parity and safe labels/diagnostics | Proposed done | Focused CLI integration tests including control characters; CDC must reproduce. |
| INV-05 raw/decoded limits and shared validation | Proposed done | Bounded-decoder and scanner package tests; no RSS/CPU-time bound is claimed. |
| INV-06 no mutation and retained command behavior | Proposed done | Source byte/mtime tests, isolated-HOME default-root witness, and package suite; CDC must reproduce. |
| INV-07 documentation and full candidate validation | Proposed done with workspace exception recorded | README/docs and gates above. Full workspace serialized run has six timeouts; isolated `nms-copilot` lib and target packages pass. CDC owns comparison and final disposition. |

Candidate commit: `61ea35d3691f754b22036d631d967cb2e91217c`. CC proposed-done is not independent acceptance; parent CDC owns the separate review, candidate pin, reproduction ledger, planning index, and next-turn routing.

### Corrected per-row evidence mapping (supersedes the table above)

The preceding table is retained as the first-pass observation, but its INV-04/INV-05 mapping was transposed and its row labels do not match the active ledger. Use this corrected mapping for CDC review:

| Criterion | CC proposed disposition | Candidate evidence |
|---|---|---|
| INV-01 four-save inventory | Proposed done | Inventory scanner tests and CLI integration fixture assert four literal save observations across accounts/roots, deterministic paths and metadata. CDC to independently reproduce. |
| INV-02 versions, ties, corrupt newest | Proposed done | Manual/auto ordering, exact timestamp tie behavior, and failed newest without older metadata substitution covered in inventory tests. CDC to independently reproduce. |
| INV-03 roots and partial errors | Proposed done | Explicit and default root, duplicate canonical roots, missing/empty roots, per-root/per-file failures, partial/all failure outcomes covered in CLI integration tests. CDC to independently reproduce. |
| INV-04 input/decode limits | Proposed done | Raw 64 MiB and aggregate decoded 256 MiB limits, including plaintext/compressed decoding and checked bounded buffers, covered by focused save/parser tests. CDC to independently reproduce exact and plus-one boundaries. |
| INV-05 actual CLI metadata parity | Proposed done | Human/details/JSON output, schema/status metadata, safe control characters, visible duplicate-name labels and command exit policy covered by actual CLI integration tests. Parent's preliminary synthetic CLI witness is CDC-reported and remains independently owned. |
| INV-06 preservation | Proposed done | 30 canonical file/15 slot expectations, default-root isolated-HOME witness, read-only source bytes/timestamps, and retained package behavior covered by focused tests. CDC to independently reproduce. |
| INV-07 gates and docs | Proposed done with workspace exception | Format/lint and target package tests passed; serialized full workspace had six coordinator timeout failures, also reported on pristine baseline by CDC. README and `docs/saves.md` updated. CDC owns final gate disposition. |

This correction changes only the planning return's evidence mapping; it does not change candidate source commit `61ea35d3691f754b22036d631d967cb2e91217c`.

## 2026-11-20 correction return — INV-02/03 mtime reconciliation

Assignment: `cc-prompt-iteration02.md`, following CDC's correction request on candidate `61ea35d3691f754b22036d631d967cb2e91217c`. Active slice plan, ledger, CDC review, predecessor prompt, and this correction prompt were read in full and reconciled with the prior intake; the prior candidate and its failure/baseline evidence above remain intact. The assignment specifies GPT-6 Luna High for CC; the local runtime exposes no model-name label to independently verify. No mismatch was reported to me. Source checkout remained the dedicated `codex/project02-arc01-inventory` worktree; no original/root checkout files were edited.

### Correction

`inspect_file` now compares the opened regular file's `modified()` time to the `SaveFile` timestamp captured during locator enumeration before reading/parsing. An observable mismatch returns `FileStatus::Changing` / `file_changed_during_read`; `failed_file` retains the original enumerated timestamp and leaves metadata absent. Preference and display label continue to use the locator's deterministic slot ordering for this scan. The existing same-handle post-read metadata comparison and final path metadata check remain for files whose opened timestamp matches enumeration. If the opened metadata cannot provide `modified()`, this new comparison does not manufacture a mismatch; existing unavailable-time behavior is preserved. Equal timestamps remain only an observable-change hint, not a snapshot guarantee.

Added `test_build_save_row_keeps_enumerated_preference_when_auto_changes_before_open` with real temporary files and `FileTimes`: it enumerates manual at 300 and auto at 200, rewrites auto at 400 before calling the actual `build_save_row` path, and asserts manual preference at 300 plus auto `changing`, enumerated timestamp 200, absent metadata and `file_changed_during_read`. A subsequent fresh `scan_inventory` asserts auto ready at 400 is preferred. Under the previous implementation, the exact `Changing` assertion would fail because auto would be marked metadata-ready using its post-enumeration timestamp.

### Correction checks and attempts

Commands ran in `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`; no custom environment variables:

- `make format` — exit 0.
- `make lint` — exit 0; Clippy and format checks passed. Existing `proc-macro-error2 v2.0.1` future-incompatibility warning remains.
- `cargo test -p nms-save -p nms-cli` — exit 0; package suites and doctests passed. Concise confirmation command `set -o pipefail; cargo test -p nms-save -p nms-cli --quiet 2>&1 | rg '^(running [0-9]+ tests|test result:|error:)'` also exited 0. Summaries: nms-cli 66 unit, its integration suites 3, 34, 2, 4, 7, 2, 2, 1, 6, 29, 5, 6, 5, 3, 2 passed; nms-save 117 unit, 8 address-decode, 4 parser-interface, 17 validated-save, and 38 doctests passed (all zero failures).
- `cargo test -p nms-save test_build_save_row_keeps_enumerated_preference_when_auto_changes_before_open -- --nocapture` — exit 0, 1 passed, 116 filtered out.
- A first targeted invocation mistakenly added `--exact` without the module-qualified test name: `cargo test -p nms-save test_build_save_row_keeps_enumerated_preference_when_auto_changes_before_open -- --exact --nocapture`. It exited 0 but selected zero tests (117 filtered). This was immediately corrected with the non-exact targeted command above, which ran and passed the regression.
- No workspace test was launched during this correction, per the prompt and CDC's request to serialize native-capable workspace reruns after handoff. The six matching baseline/candidate coordinator timeouts from the earlier pass remain recorded above; CDC owns workspace rerun and final review.
- `git diff --check` and scoped status/review remain to be recorded at the commit boundary below.

### Correction disposition

This is a scoped correction for INV-02/03 only. No changes to B03, legacy parser behavior, other acceptance criteria, original worktree, dependency files, plans, or prior evidence. Proposed done for the correction-specific discrepancy; CDC must independently review/reproduce. Source correction commit `8f6725b64b36997f7c1a2b14902fa061f3057897` (`fix: detect save timestamp changes after enumeration`) contains only `crates/nms-save/src/inventory.rs`, includes both required co-author trailers, and leaves the dedicated source checkout clean at that commit. No workspace tests were launched during this correction; CDC owns that serialized gate.
