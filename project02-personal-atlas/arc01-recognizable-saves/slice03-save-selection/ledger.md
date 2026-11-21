# Slice03 acceptance ledger

Parent A01-03. Eight rows open at assignment. Local proof uses synthetic saves and isolated application folders.

| ID | Criterion | Verify | Significance | Origin | Status | Evidence | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SEL-01 | All save-consuming CLI routes share precedence and preserve exact legacy physical flag behavior | Actual command-family witness with opposing save data, global profile/account-slot, exact paths and static commands | correctness-grade | Arc01 | open | — | Includes import, export and model-backed list |
| SEL-02 | Profile or account-slot resolves exactly and reports ambiguity | Duplicate/case-sensitive aliases and IDs, same ID across two replicas, account mismatch, linked copies, invalid combinations | correctness-grade | UX | open | — | No automatic cross-account choice |
| SEL-03 | Deliberate selection persists as stable replica or exact legacy path. One-shot inputs do not persist | use/reopen, changed preferred version within slot, corrupted/retired/missing remembered occupant, no global fallback | correctness-grade | Duncan | open | — | Remembered state bound to identity |
| SEL-04 | Legacy TOML semantics migrate once, preserve source bytes and unrelated config, detect later changed paths | Valid file/dir/path variants, env override removal, malformed config, changed/unchanged marker, failed/busy transaction and retry | correctness-grade | UX | open | — | Source original is retained |
| SEL-05 | Copilot chooses only when interactive and safely exits on cancellation | Native PTY include confirm and Escape; no candidate/headless or noninteractive, stdout and no state mutation on cancel | correctness-grade | UX | open | — | Household-native witness remains arc-level |
| SEL-06 | Selection guards reflect current physical evidence and honor committed replica association | Actual replacement, conflict and corrupt newest cases, tied manual/auto, path rebinding and scoped pending/unavailable errors | correctness-grade | Slice02 contract | open | — | Neither timestamps nor stale alias authorize another save |
| SEL-07 | Copilot startup uses correct model and reports its selection | Actual stdio/headless observe selected save via tool/resource, interactive status, cache namespace controls and one-shot override | correctness-grade | Arc01 | open | — | Runtime switching remains Slice04 |
| SEL-08 | Candidate docs and required gates cover exact final revision | Source scope, format/lint, focused and full workspace checks, independent row walk | correctness-grade | Autonomous workflow | open | — | No claim of hosted/composition proof |
