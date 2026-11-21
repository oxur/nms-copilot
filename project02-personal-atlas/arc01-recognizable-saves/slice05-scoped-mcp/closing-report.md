# CC closing report — Arc01 Slice05

Client date: 2026-11-20 America/Chicago
Contributor: CC, GPT-6 Luna High
Disposition: **CC proposes done; CDC independent acceptance pending.**
Source worktree: `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory`
Branch: `codex/project02-arc01-inventory`
Accepted base: `38ea7f2dca8f0c5cafc67fb0dd3e95e1cc17fc0e`
Canonical plan revision: `b437ece`

## Intake and contract readback

Before editing source, I read the canonical Slice05 assignment, plan and ledger; Arc01 plan and ledger; the save/account UX design; Slice03 and Slice04 CDC verification; repository `AGENTS.md`; and the collaboration-framework/project-management, engineering-methods, work-verification, and Rust concurrency/error/anti-pattern guidance required by the assignment. I inspected the accepted Slice04 source worktree, selection and inventory APIs, validated save parser, graph builder, active generation, MCP registrations, Copilot transport call sites, and the MCP live/owned integration test surfaces. Source was clean at the exact accepted base. Slice04 is independently accepted; no Slice05 source change or Cargo command had occurred at intake.

Contract readback: `list_saves` is a read-only privacy-safe projection of the shared registered inventory plus supported conventional candidates, and its active marker must come from the actual published Copilot generation. Each model-backed MCP tool may take one optional exact `save` selector; omitted scope captures the active model once, while explicit scope resolves one registered live replica and builds a bounded temporary checked model without cache, watcher, registry mutation, or active-route publication. `convert_coordinates` remains stateless, resource defaults remain unchanged, and neither STDIO nor HTTP gets a second server or altered listener/notification lifecycle. Rejections are stable safe invalid-params diagnostics, with no path/native/private identity leakage or fallback. Slice05 is single-save only; household acceptance, arc composition, hosted CI, and external delivery remain separate gates.

## Source reconnaissance

- `nms-save::RegistryStore::{list,available_selections,resolve_selection}` provides read-only listing, current availability, and exact case-sensitive aliases/names/Profile IDs/Replica IDs. `use_selection` is mutating and excluded from this route. `ProfilesReport` includes absolute paths, diagnostics, and slot identity labels; the MCP response must be explicitly projected and sanitized.
- The normal server has one composition point in `nms-mcp/src/lib.rs::run_mcp_server`: `NmsTools`, health, and `NmsResources`. Headless STDIO enters through `run_headless_with_updates`; interactive HTTP enters through `spawn_mcp_background_with_routed_updates`. Both already receive the active route and updates. Add profile-aware application paths while preserving public fixed-scope wrappers. Resources remain on `ActiveModel`.
- Tool schemas and dispatch live in `nms-mcp/src/tools.rs`. The seven model-backed tools are `search_planets`, `plan_route`, `where_am_i`, `whats_nearby`, `show_system`, `show_base`, and `galaxy_stats`; converter scope is deliberately excluded. Existing model capture is per call via `ActiveModel::current()`.
- `parse_validated_save_file` uses an unbounded `std::fs::read`; inventory scanning instead applies raw/decoded limits and obtains native evidence from those bytes, but does not expose a graph model. The implementation must provide a bounded checked read/build route and compare the opaque registered native identity to the parsed evidence from those exact bytes, followed by source observation recheck. `GalaxyModel::from_validated_save` supplies the established graph/player/edge construction. The cache-backed `load_model` path is unsuitable for scoped reads.
- Existing normal-scope tests are in `nms-copilot/tests/mcp_live_integration.rs` and `owned_mcp_integration.rs`; MCP registry/schema/handler tests are colocated in `nms-mcp/src/tools.rs` and `resources.rs` (no separate `nms-mcp/tests` directory was present).

## Verification and disposition

Intake disposition was pending implementation, and no acceptance ledger row was closed at that point. CDC owns independent reproduction and final ledger status.

## Implementation and CC verification

Implemented the normal Copilot save inventory and request-local exact scope in source commit `1331141b0c99d4caa751f8f60f432fa65fd08863`. The normal headless STDIO and interactive HTTP application factories share a `SaveScopeContext`; existing public fixed-scope server wrappers remain available. `list_saves` safely projects registered replicas, unresolved/conflicting slots, and supported conventional candidates, reports active identity from the captured published generation, and shares the bounded read permit. Empty registered state skips selection resolution and falls through to the bounded conventional scan, so an absent conventional root produces an empty complete inventory. Model-backed tools accept optional `save`; explicit reads use a bounded checked parse, native occupant comparison and source recheck, then build a temporary graph with the normal player-system/default-edge preparation. Scoped reads do not publish a generation, change selection, use cache, or start a watcher. `convert_coordinates` and resource defaults remain unchanged. User documentation covers selector syntax, ambiguity, errors, and privacy/side-effect boundaries.

### Commands run and results

- `make format` — passed.
- `make lint` — passed (Clippy and formatting checks). An earlier run first failed because the new test module was placed before later module items; it was moved to the end of the file. The next lint run caught `too_many_arguments` in the server runner; the runner now receives a private options struct. The final run passed.
- `cargo check -p nms-copilot --no-default-features --offline` — passed for the no-HTTP/STDIO build.
- `cargo build -p nms-copilot --offline` — passed; refreshed default debug artifact is `target/debug/nms-copilot`.
- `cargo test -p nms-save -p nms-mcp -p nms-copilot --lib --offline` — passed: 407 total, comprising 138 `nms-save`, 52 `nms-mcp`, and 217 `nms-copilot` tests.
- CDC's later six-group process replay found the no-registry/no-conventional-root control still errored; the first five groups and conflict assertions passed. The empty-state branch was corrected and `cargo test -p nms-mcp --lib test_empty_registry_without_conventional_root_returns_empty_inventory --offline` passed (1 test).
- After that correction, `cargo test -p nms-mcp --lib --offline` ran 53 tests: 52 passed and the existing `watcher_lifecycle_tests::test_retained_watcher_receives_later_write_and_owner_drop_disconnects` timed out after 5 seconds waiting for the replacement notification. The focused command `cargo test -p nms-mcp --lib test_retained_watcher_receives_later_write_and_owner_drop_disconnects --offline -- --exact` selected 0 tests because the filter omitted its module path. The corrected filtered command without `--exact` ran that one test and passed in 0.87 seconds. This is retained as a transient watcher timing failure plus isolated pass; no repeated watcher retries were run.
- `cargo test -p nms-copilot --bin nms-copilot --offline` — passed: 20 tests.
- `cargo test -p nms-save -p nms-mcp --doc --offline` — passed: 46 doctests, comprising 38 `nms-save` and 8 `nms-mcp`.
- Final post-correction `cargo check -p nms-copilot --no-default-features --offline` and `cargo build -p nms-copilot --offline` — passed; the rebuilt debug artifact is `target/debug/nms-copilot`.
- `git diff --check` — passed after formatting and the final build.

Cargo emitted the existing future-incompatibility notice for `proc-macro-error2 v2.0.1`. CC did not run the native workspace suites or process replay; CDC owns those gates. CDC independently reran the six-group replay against `/Users/oubiwann/lab/oxur/nms-copilot/.worktrees/project02-arc01-inventory/target/debug/nms-copilot`, built from source commit `1331141b0c99d4caa751f8f60f432fa65fd08863`. All six groups passed, including valid empty inventory when both registered and conventional roots are absent, explicit conflict projection, and the prior STDIO/HTTP scope, privacy, identity, and default-preservation controls. The exact process replay receipt and composed native workspace/no-HTTP validation remain CDC-owned.

### Ledger disposition

CC proposes done, pending CDC independent verification, for each acceptance row:

- MCP-01 — implementation and focused schema/scope unit evidence are present; normal-process inventory/default/privacy and write-state acceptance remains CDC-owned.
- MCP-02 — optional exact scope is wired to all seven model-backed tools; focused scoped dispatch/schema tests passed. The complete transport/query oracle remains CDC-owned.
- MCP-03 — model/identity capture is per request and scoped models are request-local; process concurrency/active-after checks remain CDC-owned.
- MCP-04 — selector validation and stable safe error branches are implemented; detailed wire cases for invalid, missing, changed, unavailable and ambiguous targets remain CDC-owned.
- MCP-05 — normal STDIO and HTTP factories are connected while legacy wrappers/resources are preserved; native workspace and exact-artifact process gates remain CDC-owned.

No acceptance row is closed by this report. Household acceptance, hosted platform matrix, Arc01 composition, and external delivery remain open at their owning gates. No external actions or real household data were used.
