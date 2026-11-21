# Slice01 acceptance ledger

Version: 1.0 — 2026-10-28. All rows open; parent A01-01. CC reports proposed disposition; CDC independently accepts.

| ID | Criterion | Verify | Significance | Origin | Status | Evidence | Notes |
|---|---|---|---|---|---|---|---|
| INV-01 | Shared metadata inventory lists four saves across two accounts without graph construction or cross-root merging | Library fixture with four literal names/context/platform values; duplicate/missing labels; same-slot roots remain separate | correctness-grade | Arc01 first increment | open | — | Scan-local keys are not logical SaveIds |
| INV-02 | Paired physical versions retain presence, newest-file/manual-tie semantics and failures | Exact timestamp fixture, corrupt newest/readable older and canonical 30-file coverage; assert both physical results | correctness-grade | Existing locate contract; honest UX | open | — | No silent older-file fallback |
| INV-03 | Explicit/default roots and per-root/file errors compose into deterministic partial results | Repeated/canonical-equivalent roots, missing/empty/unreadable directory, bad file beside valid row, unrelated directory controls | serious | Friendly inventory robustness | open | — | Scripts never prompt or choose a save |
| INV-04 | Raw and decoded size limits reject excess before unbounded accumulation | Exact-limit/limit-plus-one tests with small injected limits, plaintext and multiple compressed blocks; giant declared length regression | serious | Bounded inventory | open | — | Not an RSS guarantee or P02-25 platform acceptance |
| INV-05 | Actual nms saves human/details/JSON consumers expose equivalent metadata and errors | assert_cmd --root fixtures; JSON literal field checks, duplicate disambiguation, no IDs in default human view, no ANSI/prompts under pipes | correctness-grade | First usable consumer | open | — | Structured stdout contains one schema-versioned report |
| INV-06 | Inventory preserves original bytes and existing unrelated consumer behavior | Fixture tree before/after; explicit info --save and static convert/list/completions regressions; no app state created | correctness-grade | Queryable atlas; preservation | open | — | Old presentation assertions may change, physical assertions retained |
| INV-07 | Documentation, required checks and return evidence describe actual delivered scope | Format→lint→affected tests→workspace tests; docs/rustdoc and per-row/denominator/source-state return | correctness-grade | Framework and project gates | open | — | Hosted/native/whole-arc checks remain pending unless actually performed |
