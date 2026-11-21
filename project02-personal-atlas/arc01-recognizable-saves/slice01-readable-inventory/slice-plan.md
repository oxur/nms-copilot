# Slice01 — Readable save inventory

Version: 1.2 — 2026-11-20. Status: independently accepted locally at `8f6725b`. Parent: [Arc01](../arc-plan.md); acceptance: [ledger](ledger.md). Final assignment: `cc-prompt-iteration02.md`.

## Goal, scope and delivery

Let Duncan run `nms saves` and recognize saves by their in-game names, even when another file is corrupt or unavailable. Deliver a shared, read-only inventory in `nms-save` and actual CLI human/details/JSON consumers. Retain physical manual/auto presence, most-recent ordering with manual ties, slot numbering and filename acceptance. Include names, active context, recorded platform, file-updated time and explicit file errors; no galaxy graph construction.

Source baseline is clean `8ff160bd4054612f8f72c99dc980ae29fc0232c4`; see the arc plan for Project01 history/tree reconciliation and stale local-main warning. Recheck before implementation. Dedicated source branch `codex/project02-arc01-inventory` from that baseline, created only in the implementing context after ownership/drift checks. Reviewable candidate is the slice delivery state; CDC owns review and integration coordination with Duncan. Autonomous Mode authorizes a local source commit limited to the named implementation paths. Preserve the existing external action boundaries and unrelated index entries.

Autonomous Mode uses two contributors. Sofie is CDC on GPT-6.2 Sol High, and the CC assignment requires GPT-6 Luna High. See the arc plan for the source and planning ownership split. Completion remains attested pending CDC reproduction.

## Binding design and exclusions

The preserved initial prompt supplies exact result/error shapes, decoder bounds, root semantics, flags, ordering, failure policies and test cases. It is the current slice's implementation contract; report contradictions before affected changes. Read-only per-file results do not establish logical save identity. Slot/name equality must not merge rows. Do not add registry, aliases, automatic startup selection, `--profile`, REPL/MCP commands, database, ownership enrichment or native-ID interpretation here. These remain explicitly owned by later slices/arcs.

Duncan’s startup preference applies to Slice03. This inventory reports save files without selecting them. The inventory metadata fields already exist in checked parser output; no field-stability investigation or external-data acquisition is authorized. The decoder limit plumbing is the minimum needed for bounded inventory; it does not independently close B03/P02-25, move its required platform proof, or authorize a general parser redesign.

## Verification and return

Use the real library and CLI with synthetic four-save/two-account fixtures; independent literal expected names/contexts/platforms/statuses; deterministic FileTimes; manual ties; bad newest plus valid older; duplicate/empty/non-ASCII names and roots; repeat/symlink roots; missing/empty/unreadable roots; size boundaries and compressed aggregate output limits. Demonstrate unchanged game/config bytes and no graph/cache/registry creation. Both JSON and human consumers must agree; plain/piped and JSON inventory have no ANSI or prompts. Adapt old layout-bound tests while retaining their physical-file assertions.

Run `make format`, `make lint`, then `cargo test -p nms-save -p nms-cli`; record exact exits and test denominators. Run `cargo test --workspace` after affected gates pass because parser/CLI wiring is shared; do not repeat passing suites without a reason. Preserve supported CI/MSRV obligations; local runs are not hosted matrix evidence. New public library symbols require rustdoc; no dependency or lockfile change expected. No tests run in this planning kickoff.

CC records intake coverage, source-cited contract readback, commands/results, per-row proposed dispositions and unresolved findings in `closing-report.md` at return. No supporting artifact files anticipated; use the owning slice's `artifacts/` only for a concrete unmet reproducibility/evidence need described in that report. Do not pre-create a successful closing or independent-verification record. Shared refinement limit five actual passes, currently zero; retain issued prompt and all subsequent attempts.

## Author readiness

CDC inspected current `locate.rs` account/slot/file APIs, `parser.rs`, checked byte decode flow in `validated.rs`, decoder/error types, `model.rs` metadata, CLI Saves dispatch, and multi-save integration fixtures. Existing fields are `CommonStateData.save_name`, root `platform` and `active_context`. Existing parser does not retain `SaveUniversalId`; this assignment therefore makes no native-ID or player-name claim.

The recipe keeps extraction in nms-save and rendering in nms-cli, returns owned metadata and typed failure states (Rust AP-02/03/06/09, EH-01/04), and bounds sequential file work without a new async worker/crate/dependency. The prompt contains discriminating test cases and a bounded intake manifest; malformed newest must remain failed instead of borrowing an older valid name. Byte caps bound raw/decoded buffers, not exact RSS. Internal factoring must retain existing parser semantics. Relevant guidance read for these decisions: rust-guidelines anti-pattern sections AP-02/03/06/09 and error sections EH-01/04; engineering-methods implementation-prompt authoring. No claim of a full Rust audit.

Readiness: ready for this inventory assignment; startup/replica identity decisions are held outside its scope. Public observation/failure policy is prescribed, private helper organization is local discretion. CDC review checks both the code and behavioral evidence, not reading receipts alone.

## Assignment history

| Assignment | Issued | Predecessor | Scope and disposition |
|---|---|---|---|
| cc-prompt.md | 2026-10-28 | None | Initial readable-inventory implementation; issued to Duncan for relay, never executed or dispatched and superseded for assignment authority |
| cc-prompt-iteration01.md | 2026-11-20 | cc-prompt.md | Autonomous Mode handoff for the same inventory contract. Dispatched to `/root/cc_inventory` with a clean dedicated checkout. The earlier assignment never ran, so no executed refinement is charged. |
| cc-prompt-iteration02.md | 2026-11-20 | cc-prompt-iteration01.md | Correct the discrepancy between locator ordering and metadata observed after enumeration in `61ea35d`. First executed refinement, independently accepted. |

## Closure

Seven ledger rows accepted at `8f6725b64b36997f7c1a2b14902fa061f3057897`. See [CDC verification](cdc-verification.md) and the [retrospective](cdc-retrospective.md). The earlier `61ea35d` candidate and correction preserve their own evidence. Actual refinement count: one. This is a local candidate on the dedicated Arc01 branch.
