# Arc01 composition and closing report

## Verdict

The initial local composed candidate passed its recorded synthetic journey and suites. Fresh independent review returned four additional deficiencies before arc acceptance. Household and hosted gates remain open.

The capability is recognizable saves and safe selection across the one-shot CLI, native REPL and MCP. The local candidate includes durable identity/aliases, deliberate startup and migration, an active-session switch, and isolated read-only MCP scopes. Local source `1331141b0c99d4caa751f8f60f432fa65fd08863` on `codex/project02-arc01-inventory` and local integration `7fbbe494486eb3de3559139bc2a90589101e1c22` on `codex/project02-arc01` are separate receipts. The integration base is `57da638330749ccbc88597da2b476c0962fda5a0`.

## Slice walk

| Slice | Independently accepted evidence |
|---|---|
| 01 Readable inventory | [CDC verification](slice01-readable-inventory/cdc-verification.md), source `8f6725b` |
| 02 Durable profiles and aliases | [CDC verification](slice02-durable-profiles/cdc-verification.md), source `a54ad56` |
| 03 Shared selection and startup | [CDC verification](slice03-save-selection/cdc-verification.md), source `24aa097` |
| 04 Safe native REPL switching | [CDC verification](slice04-safe-repl-switching/cdc-verification.md), source `38ea7f2` |
| 05 Scoped MCP | [CDC verification](slice05-scoped-mcp/cdc-verification.md), source `1331141` |

## Four-save composition

The composed fixture seeds four logical saves on two registered accounts, with independent player voxels 101, 202, 303 and 404 and unique bases. Two in-game names are identical, one uses Unicode, and one is unnamed. CLI queries and a real native REPL recover the intended rows and preserve exact identities. In the same session, default MCP resource and tool reads report the active save. Explicit reads return independent alternate positions and bases, including two requests in flight. The default follows a deliberate REPL switch on the same HTTP session.

An equal-native-key synced copy has a different profile and selectable origin until an explicit registry link. A request directed at the newly multi-replica profile gets ambiguity, while each exact replica still yields its own position. The wire fixture additionally covers lost/changed occupants, conflict with no resolved replica, opaque private paths/accounts, an unregistered conventional installation and a cold empty inventory. [Native four-save replay](slice05-scoped-mcp/artifacts/scope.py).

## Preservation and failure controls

Independent process tests retained exact registry/config and game bytes across read-only queries, lock and atomic replace failures, corrupt targets and cancellation. Intentional synthetic changes were bracketed. An unavailable remembered replica stayed actionable. The native watcher rejected foreign replacement at its watched path, preserved the previous cache, and resumed matching identity. The current generation received only its own forwarded events. A newly preferred autosave read its own warm or cold atlas. [Startup controls](slice03-save-selection/cdc-verification.md) and [switch/watch/cache controls](slice04-safe-repl-switching/cdc-verification.md).

## Integrated validation and independent check

The seven-commit range comparison reported seven equivalent patches with no merges. Runtime source, lockfile and user docs match the reviewed source tree. Upstream main was confirmed by Git read before composing. Independent lint/format passed on arm64 macOS with Rust 1.99.1. Locked all-feature native workspace: 55 suites, 1,329 passed, 0 failed, 0 ignored. Locked no-HTTP Copilot: 13 suites, 320 passed, 0 failed, 0 ignored. The upstream build helper passed 23 planning-worktree fixtures. No hosted platform result is asserted.

**Returned for correction.** The fresh `arc_review` context verified both Git pins and equivalent patches, checked 1,329 workspace and 320 no-HTTP receipts, and replayed all six MCP groups plus switch, watched identity, CLI command families and replica identity. Additional controls exposed stale in-game names and conflict status, a missing active marker for an exact conventional file, and a visible registry replacement with the old active MCP model when directory sync failed. [The native fault replay](slice05-scoped-mcp/artifacts/durability-replay.py) preserves that observation. Source inspection found in-flight old notifications could continue emitting after model replacement. The [corrective assignment](slice05-scoped-mcp/cc-prompt-iteration02.md) records the requirements. The existing positive receipts are retained for the initial revision.

## Remaining arc and project dispositions

- A01-06 retains the joint native chooser/switch witness on Duncan’s actual household saves. The synthetic fixture exercises the same app and branches with generated inputs.
- A01-08 retains the supported hosted platform matrix, including declared Rust 1.91, after explicit authority to deliver this exact composed revision.
- Project02 P02-01 and the other project-scope consumer rows remain in their governing acceptance ledger. No later-arc work was opened.

[Arc plan](arc-plan.md) versions preserve authorization and the current slice history. [Arc ledger](ledger.md) records the evidence and status for each criterion. The only changes that bubbled into runtime design are recorded under Slice04’s watched-identity and physical-file cache corrections and the exact load rules carried by Slice05. Project-level acceptance uses the project’s existing rows and authority.
