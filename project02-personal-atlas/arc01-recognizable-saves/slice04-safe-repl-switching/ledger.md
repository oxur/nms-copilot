# Slice04 acceptance ledger

Parent A01-04 with recovery and race controls consumed by A01-07. Local fixtures are synthetic.

| ID | Criterion | Verify | Significance | Origin | Status | Evidence | Notes |
|---|---|---|---|---|---|---|---|
| SW-01 | REPL `saves` is a read-only shared inventory with understandable current, ambiguous, unavailable and active rows | Native REPL inventory versus CLI values; duplicate names and exact replica choice; known empty/tombstone; unchanged registry and game bytes | correctness-grade | A01-04/P02-23 | open | — | Keep private identity evidence out of ordinary output |
| SW-02 | `use` supports deliberate exact selector and account/slot, and chooser cancellation is normal | Actual REPL parser/dispatcher, Tab command discovery, quoted Unicode, invalid selector mixes, Escape/Ctrl-C, old prompt and unchanged state | correctness-grade | A01-04 | open | — | Preserve existing startup flags |
| SW-03 | Successful switch changes one complete active generation and persists it | Independent per-save model reference/base/galaxy/count and old/new prompt; configured default and transient query/position/filter reset; restart; completion and same editor history | correctness-grade | A01-04 | open | — | Private candidate and explicit publication |
| SW-04 | Unusable and uncommittable candidates leave the previous session and choice usable | Actual malformed/missing or changed save, lock contention and failed atomic replacement; watch setup/candidate bracketing proof; old same-port read and exact registry/config/game/cache bytes | serious | A01-04/A01-07 | open | — | No precommit candidate cache write |
| SW-05 | Watcher, notifications and distinct cache identities move together | Controlled old event held across switch plus accepted new update, same-generation subscribers and equality markers; configured-path/default/off cases | serious | A01-04/A01-07 | open | — | No state locks held across joins |
| SW-06 | Existing HTTP MCP server reads the active generation after publication | Same bound endpoint, before/after direct resource and tool, existing active resource invalidations, in-flight old read and new default independent | correctness-grade | A01-04 | open | — | Explicit read-only scopes owned by Slice05 |
| SW-07 | Eligible build/test paths and user discoverability remain usable | Format/lint, affected and workspace suites, no-default-features Copilot route, actual terminal help and docs pass | correctness-grade | A01-04 | open | — | Household participation belongs to A01-06 |
