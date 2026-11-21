# Arc01 — Recognizable saves and safe selection

Version: 1.12 — 2026-11-21. Status: independently verified local composition `41d4abf`. The household witness and hosted matrix remain open.
Project: [Project02](../project-plan.md). Depends on: accepted parser and application/session boundaries. Blocks: observation/atlas identity consumers. Related: [save/account experience](../artifacts/save-account-ux.md).

## Capability and first useful result

Duncan's kickoff authorizes opening the FIRST capability arc in the reconciled six-arc project. Make the household's saves recognizable, selectable and safely switchable across CLI, REPL and MCP, without a catalog. First deliver a readable, read-only `nms saves` inventory, including malformed/unavailable sources rather than abandoning the whole list. Then add durable identity/aliases, explicit shared resolution, a native chooser and coherent session switching. Each increment includes its user documentation and behavior checks.

## Baseline and delivery ownership

Inspected source checkout: `/Users/oubiwann/lab/oxur/nms-copilot`, clean at `8ff160bd4054612f8f72c99dc980ae29fc0232c4`, branch `codex/watcher-warning-determinism`. Planning baseline: `28dc43e68b5aad8265ec2ad08fe54c9a13447e8a`, orphan `planning` worktree. An unrelated untracked Project01 Slice49 directory exists; preserve it.

Accepted Project01 revision `01b601f49253987b1b9c596ad0fb1e01cb757dda` is NOT an ancestor of this checkout. Its corresponding map repair is present as `9b1363f`; the actual tree comparison differs only in later user documentation and the watcher warning/test correction. The first-slice parser/locator/CLI inputs are unchanged by that diff. This is source inspection, not a fresh Project01 test pass. Local `main` is `57da638`; do not reset to it or infer remote integration from it. No network state was checked.

Implement on a dedicated `codex/project02-arc01-inventory` branch from the inspected source after checking checkout ownership and drift. Source delivery initially promises a reviewable candidate. CDC owns independent review and later integration coordination with Duncan; merge/rebase/publication authority remains separate. Any eventual PR targets `main`, with repository rebase-only policy. No source branch was created by this planning kickoff.

## Autonomous execution

Duncan authorized Autonomous Mode on 2026-11-20 for Project02 Arc01, through its independent composition review and retrospective. Two contributors: Sofie (CDC) coordinates, reviews CC work independently and owns the planning tree/index. CC implements and runs checks on the dedicated source branch and owns its source tree/index while assigned. Require `cdc-verification.md` and `cdc-retrospective.md` at slice close. The arc retains the native chooser/switch witness and a fresh independent or Duncan-attributed composition check. Later arcs require separate scope authority.

| Role | Approved model settings | Runtime evidence |
|---|---|---|
| CDC, this Codex chat | OpenAI GPT-6.2 Sol, High | Active turn context reports `gpt-6.2-sol`, `high`. |
| CC, implementation contributor | OpenAI GPT-6 Luna, High | Codex accepted explicit `gpt-6-luna`, `high` dispatch to `/root/cc_inventory`. Separate backend identity is unreported. |

Completed assignment: [Slice02 durable profiles and aliases](slice02-durable-profiles/cc-prompt.md) with CC `/root/cc_inventory`, source base `8f6725b`, independently accepted at `a54ad56`. [Slice02 verification](slice02-durable-profiles/cdc-verification.md) records the registry evidence. Completed assignment: [Slice01 correction](slice01-readable-inventory/cc-prompt-iteration02.md), independently accepted at `8f6725b`. [Slice01 verification](slice01-readable-inventory/cdc-verification.md) records the first inventory gate. Source preflight on 2026-11-20 confirmed the clean `8ff160b` checkout and a cached remote counterpart with an identical tree. Current local and cached remote `main` are `57da638`. Target source branch remains `codex/project02-arc01-inventory`. Dedicated source checkout: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`, created clean at `8ff160bd4054612f8f72c99dc980ae29fc0232c4`. The first sandboxed branch creation was denied for the Git ref lock; the approved scoped retry succeeded. Planning remains in the existing orphan `planning` worktree at `28dc43e` plus local Project02 planning changes. Preserve Project01 Slice49. Local commits are in scope. Push, PR, merge, publication and hosted CI effects require separate authorization. Duncan’s startup choice is recorded below for Slice03.


## Slice breakdown

| Slice | Usable increment | Inputs and stop boundary |
|---|---|---|
| 01 — [Readable inventory](slice01-readable-inventory/slice-plan.md) | Shared bounded file inventory plus `nms saves`, details and JSON across explicit roots; names, context, last-recorded platform, file state and pairing are visible | Existing checked parser/locator. No registry, persistent IDs, merging or selection changes. |
| 02 — [Durable profiles and aliases](slice02-durable-profiles/slice-plan.md) | Register roots/accounts/physical replicas; stable local save IDs; aliases and explicit link/separate operations through CLI; retain unavailable registrations | Accepted Slice01; settle native-ID representation/path support and replica rules before issuing. Lock/atomic-replace/restart/error checks land here. No inference from shared names/UID alone. |
| 03 — [Shared selection and native startup](slice03-save-selection/slice-plan.md) | Exact path/profile/account-slot resolution, deliberate remembered selection, legacy migration, chooser/cancel and named status across save-consuming CLI/startup entrypoints | Accepted registry and Duncan's startup choice. Freeze clap grammar and precedence before issuing. Real native chooser with Duncan belongs here, not only final acceptance. |
| 04 — [Safe REPL switching](slice04-safe-repl-switching/slice-plan.md) | REPL `saves`/`use` with complete candidate-session construction; atomic model/reference/completion/cache/watcher generation handover | Accepted selection and current coordinator; failed/cancelled switch preserves prior session and late old events cannot overwrite it. Reset and explain save-dependent filters. |
| 05 — [Scoped MCP and arc composition](slice05-scoped-mcp/slice-plan.md) | MCP inventory/explicit read scope through the same service; four-save cross-interface journey, migration/registry contention/recovery and native switch witness | Accepted relevant child capabilities. No implicit mutation of human selection, journal authorship or catalog requirement. This slice includes remaining product wiring, not an evidence-only substitute. |

Slices01–04 are independently accepted on the local branch. [Slice03](slice03-save-selection/cdc-verification.md) pinned shared selection, migration and native startup at `24aa097`. [Slice04](slice04-safe-repl-switching/cdc-verification.md) independently accepted coherent session switching at `38ea7f2`. [Slice05](slice05-scoped-mcp/cdc-verification.md) is independently accepted at `1331141`. [Arc assembly](closing-report.md) holds the composition and remaining gates. Later names and boundaries are a roadmap; detail them near execution with context/iteration headroom. If they do not fit, propose a traceable re-slice rather than silently adding work. All arc obligations remain in [the ledger](ledger.md).

## Decisions and held work

- **Binding now:** preserve exact physical `--save` behavior; inventory reads supported synced `save.hg`/numbered files, never native console containers. No online identity lookup, automatic cross-root merge or claim attribution from record popularity. Inventory labels are not persistent IDs.
- **Binding Slice01:** `nms saves [--root PATH ...] [--details] [--json]`; no new friendly selection flags yet. Explicit roots contain account directories; default remains the existing host root. The current slice's complete behavior is in its preserved prompt.
- **Startup default approved by Duncan on 2026-11-20:** reopen the last deliberately selected save. Explicit selectors take precedence. An unavailable remembered selection produces an actionable error. Preserve the chooser and noninteractive behavior described in the save/account UX design for cases without a remembered selection.
- **Slice02 decisions:** Native key representation, root registration identity, and copy/slot-reuse/conflict/link rules are settled in the [slice plan](slice02-durable-profiles/slice-plan.md). Define final selection grammar and legacy migration before Slice03. Existing design papers are proposals where labelled; do not ask CC to invent the missing policy.
- **Retained:** supported Linux/macOS/Windows populations and Rust 1.91 MSRV, existing logging/config location, graph/cache/parser/coordinator contracts. B03 remains assigned to Arc03; incidental decoder bounds work here does not accept that project criterion without its dedicated proof.
- No research trial is commissioned. Source inspection needed to author/execute this assignment is ordinary implementation work. A new field-stability inquiry requires agreed usefulness, applicability, budget and stop conditions.

## Acceptance and evidence

The arc ledger covers closed children AND composition: four saves across two accounts; missing/duplicate/non-ASCII labels; conflicts, copied/synced roots and unavailable sources; all save-consuming entrypoints; failed migration/lock/replacement; watcher race and scoped MCP; actual native chooser/switch. Preserve source game bytes. Later project rows for Chili/history/attribution stay open until their consumers land.

Each child runs format, lint, then relevant behavior checks and records actual coverage/limits. Whole supported-target and project gates remain required; a local inventory pass cannot establish Windows/native chooser/whole-arc acceptance. There are no close/verification records at kickoff because nothing has been implemented or independently reviewed.

## Version History

- **1.0 — 2026-10-28:** Duncan kicks off Project02. Open the first capability arc and first implementation assignment under the existing layout; record source-history drift, default contributor separation and pending startup preference. No source edit, research trial, dispatch, commit, push or implementation acceptance.

- **1.1 — 2026-11-20:** Record Duncan’s Autonomous Mode authorization and role models. Preserve the original Slice01 prompt and issue a successor to carry the same implementation under the new execution authority.

- **1.2 — 2026-11-20:** Accept Slice01 at `8f6725b`. The follow-up made preferred-file ordering consistent with the reported metadata during a concurrent save. The approved native-capable workspace replay passed. Arc composition, remaining slices and their gates stay open.

- **1.3 — 2026-11-20:** Duncan continues in the same Autonomous Mode setup for Slice02. Inspect the existing two local slot pairs for encoding only and bind conservative pairing. Open the durable profiles and aliases assignment.

- **1.4 — 2026-11-20:** Accept Slice02 at `a54ad56`. The native-ID format observation supports conservative slot pairing. Durable profiles, aliases, explicit links and recovery were reproduced locally. This continuation stops at Slice02.

- **1.5 — 2026-11-20:** Duncan explicitly authorizes continuation through the entire arc with the already approved CDC and CC settings. Open Slice03 from accepted a54ad56 and advance through remaining slices and independent arc composition within authorization.

- **1.6 — 2026-11-20:** Independently accept Slice03 at `24aa097` after the native chooser, deliberate reopen and historical TOML checks. Open Slice04 from that exact local revision for coherent REPL switching.

- **1.7 — 2026-11-20:** Independently accept Slice04 at `38ea7f2`. Reproduced and repaired watched-path occupant replacement and per-file cache identity in the same runtime contract. Open Slice05 from that exact candidate, preserving the household and hosted exit gates.

- **1.8 — 2026-11-21:** Independently accept scoped MCP at `1331141`. Compose the reviewed seven source commits on current main at `7fbbe49` and reproduce native validation before the fresh arc gate.

- **1.9 — 2026-11-21:** Preserve initial composition `7fbbe49` and its passing tests. Fresh review reproduced stale names/fresh conflict and conventional active-row gaps, a post-replace durability split, and an in-flight notification ordering gap in source. [Issue a corrective iteration](slice05-scoped-mcp/cc-prompt-iteration02.md) and reopen affected runtime/inventory checks. External approval remains specific to the eventual reviewed revision.

- **1.10 — 2026-11-21:** Compose the first correction at `5c0c1da`. Independent replay confirms live-name resolution, fresh conflicts and a coherent live/reopened selection after directory-sync failure. The same review reproduces an active path alias retargeting mismatch. Open the narrow [physical source correction](slice05-scoped-mcp/cc-prompt-iteration03.md) and retain the earlier equivalent compositions and positive and negative receipts.

- **1.11 — 2026-11-21:** At `17e9eb6`, independent retarget controls pass both with and without the watcher. A warm restart still reuses the previous alias target's atlas while marking the newly resolved save active. Open the [aliased cache correction](slice05-scoped-mcp/cc-prompt-iteration04.md) with warm/cold and same-filename controls.

- **1.12 — 2026-11-21:** Accept the corrected local composition at `41d4abf`. Native replays verify that aliased cold and warm startup, inventory, and watcher all refer to the same physical save. Preserve the previous positive and negative receipts. The [verified composition](closing-report.md#verified-local-candidate) records the exact Rust, fixture and independent review evidence. A01-06 and A01-08 await their remaining witnesses.
