# Arc01 composition and closing report

## Verdict

Independent review returned the initial composition for four corrections. Later candidates passed the checked selector, durable live switch and in-session symlink retarget controls. An aliased warm-restart cache mismatch still requires correction. Household and hosted gates remain open.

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

## First correction composition

Source `ab010f4cba8134ad15a8fc28fbdee18ca2b4187e` was rebased on the verified main as `5c0c1dad7c12b2e75cb308bbc9085aaf944388bc`, tree `0a1e16658013c923e8c5251c4c1f822a290d612d`. CDC and `arc_review` confirmed eight matching patch IDs and zero merges. Two early rebased commit messages now put both co-authors in one Git-parsed trailer paragraph. The original commits and original composition are retained. Local arm64 macOS Rust 1.91.0 passed `cargo check --locked --workspace --all-targets --all-features --offline`.

On the exact source binaries, independent native replay passed each fresh-name, missing duplicate, unreadable source, alias ambiguity, immediate conflict and recovery control, plus conventional preferred/older autosave, stable symlink, and unlisted exact file. The directory-only fault left the live connection and fresh CLI on B at voxel 202 and reported the failed durability sync. Config and save bytes matched. All six original MCP groups, four REPL switch groups and the watcher identity replay passed. CC's restricted native fault replay failed at localhost bind. CDC's first composed run reached the archived Slice03 cache-name check; the archived witness expected the old per-replica layout. The repeat selected the explicit Slice04 per-file layout and asserted exactly two `save.hg` caches in distinct replica namespaces. The original layout remains the witness default for Slice03.

**Returned for physical identity correction.** With watch disabled, atomically retargeting the startup symlink from A to B left the model at voxel 101 and made B the inventory's active row. CDC independently reproduced this on the fingerprinted exact `ab010f4` build. The [native replay](slice05-scoped-mcp/artifacts/composition-corrections.py) preserves the previous behavior with `--expect-retarget-disagreement`. The [next assignment](slice05-scoped-mcp/cc-prompt-iteration03.md) pins the loaded path in the generation.

The routed notification test establishes that a held application send is cancelled before transport handoff and subsequent sends from that generation stop. rmcp may deliver a notification after a switch if its transport queue already accepted it before the switch. This is the delivery boundary of a prior observation. The native same-listener tests continue to exercise the active generation's resource invalidations.

The first correction composition's native arm64 macOS Rust 1.99.1 rerun passed 55 suites and 1,335 tests with all workspace features, and 13 suites and 320 tests without the default Copilot HTTP feature. Both runs had zero failures or ignored tests. Their passing fixture population predates the warm-cache alias negative below.

## Physical source composition

Source `8c722a338e778268cc35d2571c4ddc4b5e9dab1b` was composed as `17e9eb63757831e6451c2f3de6eddbcbe7a30452`, tree `029f9fed39c48fe63c73064716abaf249d6bebee`. CDC and `arc_review` confirmed nine equivalent patches, zero merges and both parsed co-author trailers on all nine commits. Native Rust 1.91.0, format, lint and 23 planning tooling fixtures passed. Exact-process replay passed both new live retarget controls. With watching off, A's voxel 101 and active row agreed. With watching on, the next A write advanced the same active model to voxel 121 despite the alias and a separate write to B at voxel 222. The archived preceding binary previously followed B in this second control. Both qualified source paths stayed private on the wire. The all-feature workspace run stopped with one MCP fixture failure. That fixture provided the uncanonicalized macOS temporary path to an API whose caller now supplies the pinned physical path; the next correction also fixes its fixture input.

**Returned for aliased warm startup.** Independent review found that all in-session controls could pass while restarting against a retargeted alias loads the cache for the former physical save. CDC's [warm-start replay](slice05-scoped-mcp/artifacts/warm-alias-cache.py) reproduced A at voxel 101 on warm restart and B at 202 cold, for both the default file alias and a configured cache with a directory alias to a same-tail target. The [cache assignment](slice05-scoped-mcp/cc-prompt-iteration04.md) pins cache reuse to the same physical identity as the model and watcher.

## Remaining arc and project dispositions

- A01-06 retains the joint native chooser/switch witness on Duncan’s actual household saves. The synthetic fixture exercises the same app and branches with generated inputs.
- A01-08 retains the supported hosted platform matrix, including declared Rust 1.91, after explicit authority to deliver this exact composed revision.
- Project02 P02-01 and the other project-scope consumer rows remain in their governing acceptance ledger. No later-arc work was opened.

[Arc plan](arc-plan.md) versions preserve authorization and the current slice history. [Arc ledger](ledger.md) records the evidence and status for each criterion. The only changes that bubbled into runtime design are recorded under Slice04’s watched-identity and physical-file cache corrections and the exact load rules carried by Slice05. Project-level acceptance uses the project’s existing rows and authority.
