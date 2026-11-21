# CC return — Project02 / Arc01 / Slice02

Status: CC proposed-done and handed to CDC; independent acceptance is not claimed.

## Assignment and intake (before edits)

- Active assignment: `cc-prompt.md` in this slice. Operator continued Arc01 Autonomous Mode and assigned the OpenAI GPT-6 Luna High CC / GPT-6.2 Sol High CDC arrangement. Local runtime identity does not expose an independently inspectable model label; no mismatch was reported.
- Source checkout: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`, branch `codex/project02-arc01-inventory`, clean at `8f6725b64b36997f7c1a2b14902fa061f3057897` before edits. Original checkout and planning index are out of scope. Planning writes are limited to this return.
- Required-full loaded: active assignment, Slice02 slice plan and ledger, Arc01 plan, repository `AGENTS.md`, Slice01 CDC verification and UX design sections “What the user sees,” “Identity rules,” “Selection contract,” and “Scanning, configuration, and switching.” The Slice01 report confirms acceptance at `8f6725b`; native-capable full workspace gate passed there (1,289 tests), and temporary/default sandbox failures are retained as distinct evidence.
- Guidance loaded: collaboration-framework, project-management wayfinder and relevant Autonomous Mode/handoff rules, engineering-methods “Required reading and CC intake,” work-verification, Rust AP-06/AP-09/EH-04, and Rust CLI argument/output guidance. Also reviewed the current source `AGENTS.md`.
- Required source reads/queries: `crates/nms-save/src/validated.rs` (`ValidatedSave`, checked file pipeline, `validated_from_value` and construction); `inventory.rs` (`PhysicalSave`, bounded scan and parse/extraction); `mapping.rs` and `data/mapping_mbincompiler.json` (machine query confirms bundled `WmU -> SaveUniversalId`; required `<h0` is from legacy mapping); `decompress.rs` compressed-block tests/helpers; `model.rs` (legacy model projection boundary); `lib.rs` exports; `locate.rs` enumeration/root path semantics; `crates/nms-cli/src/main.rs` full command enum/dispatch/tests; `saves.rs` and completions integration surface; workspace and crate manifests plus lock entries for `tempfile 3.26.0` and `uuid 1.22.0`. `nms-save` has tempfile only as a dev dependency; adding runtime usage requires moving/adding it under dependencies. Rust MSRV is 1.91, so `std::fs::File::try_lock` is available.
- Observed input limitation: this checkout does not have top-level `data/mapping.json`; actual bundled key mapping is in `crates/nms-save/data/mapping_mbincompiler.json`, `mapping_legacy.json`, and `mapping_savewizard.json`. Slice plan identifies the accepted private native evidence and prohibits retaining real-save bytes or IDs. Synthetic fixtures are authorized and sufficient.

## Contract readback before source edits

Implement the shared profile registry and actual `nms profiles` CLI, using native `SaveUniversalId` only as conservative per-replica correlation evidence. Capture it from the one already-deobfuscated `serde_json::Value` inside `validated_from_value` before the value is consumed by typed `SaveRoot` deserialization. Keep it out of legacy serialization, ordinary output, `Debug`, and Slice01 JSON. Preserve representation and losslessly normalize supported nonzero unsigned hex/decimal/integer forms; malformed/missing/zero identity is non-decisive and must not invalidate an otherwise checked save.

Use independent UUID-v4 wrapper types for roots/accounts/replicas/profiles; persist schema v1, canonical UTF-8 roots, relative account keys, slot occupants, immutable home/effective profiles, aliases, typed hidden evidence/status, and unresolved/conflict observations. Validate schema, IDs and all referential/uniqueness rules before mutation. Duplicate alias text is allowed; trimmed labels are 1–120 Unicode scalars with no controls. Mutating IDs resolve exactly by the expected kind.

Register canonicalizes and validates an existing root; complete-empty is valid and partial may keep known rows. Re-registering a canonical or symlink spelling is identity-idempotent and refreshes. Refresh roots in stored order under one serialized registry mutation, refuse implicit path rebinding, and distinguish unavailable from unverified. Existing identities survive scan gaps. New ambiguous observations do not invent profiles; conflicts do not pick a key or replace the last accepted label. Decisive evidence can promote only an uninterrupted provisional identity; after an uncertain gap with no previous known key, create a fresh incarnation. Different decisive key retires and replaces an existing occupant without inheriting aliases/links. Equal keys in other coordinates are candidates only. Link/separate actions mutate only a named live replica and preserve immutable home identity and aliases.

`RegistryStore` uses read-only empty-on-missing list behavior, bounded 16 MiB JSON input, distinct stable lock file, nonblocking `File::try_lock`, lock held across load/validation/mutation/temp write+sync+atomic persist, and no delete-first fallback. Busy/corrupt/unsupported schema errors preserve bytes. Skip replacement for no-op state. Report any parent sync failure after a successful replace as committed-with-durability-warning rather than failed mutation. Test lock contention with an independent process/handle and test pre-replace failures deterministically.

Expose `nms profiles [--app-dir DIR]` with the exact requested register/refresh/list/alias/account-alias/link/separate grammar; list has human and schema-versioned JSON projections with stable ordering, no native keys or temporary paths in JSON and safe human text. Preserve `nms saves` JSON v1, existing command routes and completions. Add README-linked `docs/profiles.md`. No remembered selection, one-shot selectors, migration, REPL/MCP, database, real save access, or external delivery.

Required evidence is organized by exact ledger IDs PROF-01 through PROF-08. Run format, lint, then `cargo test -p nms-save -p nms-cli --offline`; do not run full workspace tests during this assignment because CDC will run them serially with native file-notification and loopback permissions. Candidate is proposed-done until CDC replays it independently.

## Implementation and verification

### Implementation

- Added `NativeSaveEvidence` extraction from the already checked, deobfuscated snapshot, including integer-token/string/hex representation preservation, redacted debug output, and nonfatal malformed evidence. The inventory carries this only through a serde-skipped sidecar; `nms saves` JSON v1 remains unchanged.
- Added a versioned `RegistryStore` and typed UUID-v4 IDs for roots, accounts, replicas and profiles. Registry validation, bounded input, stable lock file, nonblocking lock, same-directory synced tempfile replacement, and post-replace directory-sync warning are implemented. Missing read-only state returns empty without creating files.
- Added account/slot reconciliation, durable aliases, explicit link/separate markers, candidates based on currently corroborated replicas, safe list projections, and `nms profiles` commands. Empty in-game names remain raw in JSON and receive the display fallback `Unnamed save · slot N`.
- Reconciliation now marks conflict-only slot records and replica promotion eligibility through the same marker. Complete scans mark unseen known slots unavailable; partial roots mark all unseen known slots unverified, including an account that was individually enumerated. A first conflict removed from disk is covered by a synthetic control. CDC independently replayed the rebuilt CLI through conflict-only disappearance successfully.
- Added user documentation at `docs/profiles.md`, linked from README. Updated the completions integration manifest for the new root command.

### Evidence and attempts

- `make format` — exit 0.
- `make lint` — first attempt failed on `clippy::collapsible_if` in `crates/nms-save/src/profiles/mod.rs`; collapsed the condition and reran. Final exit 0, Clippy and format checks passed. The existing `proc-macro-error2 v2.0.1` future-incompatibility warning remains.
- `cargo test -p nms-save -p nms-cli --offline` — first full package attempt failed only `test_completions_all_shells_generate_scoped_manifests_and_reject_mutants` because expected root commands omitted the new `profiles` command. Added that expected command; final run exited 0. Population: nms-cli 182 tests across unit/integration binaries; nms-save 197 tests including 38 doctests; 379 total, zero failures.
- Focused earlier attempts: the first `cargo check -p nms-save -p nms-cli --offline` exposed compile issues that were corrected before subsequent successful build/check and package tests. The first native-evidence focused run exposed an incorrect fixture path and a test-only `FileUpdated` ordering assumption; both were corrected. Its next run found the debug-redaction assertion wrongly expected a malformed value to be redacted; corrected to assert safe `Invalid` status with no raw input. Final focused native evidence and profile unit tests passed before the final package suite.
- Independent CDC replay on the rebuilt CLI passed the temporary-root registration, alias/link/recovery/lock/corrupt-version checks, and the conflict-only slot disappearance case. This is CDC-reported evidence, not a claim of ledger acceptance. CDC owns serial full-workspace verification.
- No real saves were read or modified by this assignment. No full workspace suite was run by CC, as directed.

### Mapping receipt correction (append-only)

The source-read receipt above initially attributed `<h0` to the legacy mapping. A later structured query corrected that observation: both `<h0 -> CommonStateData` and `WmU -> SaveUniversalId` are in `crates/nms-save/data/mapping_mbincompiler.json`; neither is in the legacy or savewizard mapping. Retain the earlier line as the superseded observation; this paragraph is the correction.

### Proposed ledger outcomes and handoff

| Ledger ID | CC evidence and proposed outcome |
| --- | --- |
| PROF-01 | Mapped compressed witness, token-kind and normalization controls, invalid/missing/zero controls, redacted debug, and unchanged inventory JSON are covered; package suite passes. Proposed done. |
| PROF-02 | Synthetic actual-CLI two-root/four-slot witness, repeat/symlink registration, rename continuity and aliases across child invocations pass. Proposed done. |
| PROF-03 | Unit and actual-CLI transitions cover same-slot equality/conflict, unknown partner, decisive replacement, provisional promotion and missing/unverified gap; CDC replay confirmed conflict-only disappearance fix. Proposed done. |
| PROF-04 | CLI child-process link/separate and candidate behavior pass; candidates require current corroboration and explicit-separate suppresses that replica's suggestions. Proposed done. |
| PROF-05 | Root/slot unavailable/restore and partial-root synthetic controls preserve identity and distinguish status. Proposed done. |
| PROF-06 | Busy cross-process lock, corrupt/unsupported registry preservation, no-op/read-only behavior and deterministic pre-replace failure coverage pass. Proposed done. |
| PROF-07 | Human/JSON safety, exact CLI behavior, `nms saves` JSON v1 preservation and game/config non-mutation witnesses pass. Proposed done. |
| PROF-08 | README-linked docs, `make format`, `make lint` and scoped package suite pass. Independent full workspace verification remains CDC-owned. Proposed done pending independent disposition. |

Source candidate: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`, branch `codex/project02-arc01-inventory`, clean at `a54ad569fa23cce57c277f54b50ad717093e22c1`. Local scoped commit `a54ad569fa23cce57c277f54b50ad717093e22c1` (`Add durable save profiles and aliases`) includes the required Codex and Billo AI trailers. No pushes or external actions were performed.

## Proposed ledger outcomes

See the per-row evidence mapping above. These are CC proposed outcomes only; CDC/CRC retains independent disposition authority.

## CDC disposition

The independent review accepted all eight rows at `a54ad56`. The [verification](cdc-verification.md) records the full row walk, local gates and bubble-up. The [CLI replay](artifacts/verify-profiles-cli.py) is the sole supporting artifact. See the [CDC retrospective](cdc-retrospective.md). The CC handoff and earlier attempts remain above.
