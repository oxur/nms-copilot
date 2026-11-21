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

## Iteration 02 correction and source handoff

On 2026-11-21 I resolved the fresh composition findings against the same dedicated source worktree and kept the integrated branch and planning index untouched. Source is now committed as `ab010f4cba8134ad15a8fc28fbdee18ca2b4187e` on `codex/project02-arc01-inventory`, atop the recorded source base `1331141b0c99d4caa751f8f60f432fa65fd08863`. The commit changes only the seven scoped Rust files listed by Git and includes both contiguous co-author trailers.

- Save-name and alias resolution now derives both alias and exact current-name matches from one bounded checked observation per candidate. Exact IDs keep their single-target revalidation path. Current-name plus alias collisions are ambiguous across the combined candidate set; unavailable historical names are diagnostic-only and cannot trigger a second scan that may select restored or changed content. Fresh conflict and unavailable states remain distinct, and the duplicate/rename regression confirms selection queries do not mutate registry bytes.
- The active physical path is carried with the captured model/replica/generation snapshot. Conventional inventory compares canonical paths internally against both physical file variants and emits no locator. Explicit `--save` continues to support an older autosave or a checked file outside the inventory.
- Post-rename directory-sync failure now returns a visible-commit durability warning to the selection caller, which publishes the new generation. Generic registry mutations preserve `CommittedDirectorySyncFailed` rather than dropping the diagnostic. Focused pre- and post-replace fault tests passed.
- Dynamic and ordinary `AppliedSaveUpdate` delivery share one ordered notification projection and delivery helper. Routed delivery checks generation cancellation at each awaited emission boundary without holding the route/model lock; a deterministic in-flight gate test passed.

### Iteration 02 verification and replay receipt

- `make format`, `make lint`, `git diff --check`, `cargo check -p nms-save -p nms-mcp -p nms-copilot -p nms-cli --offline`, and `cargo check -p nms-mcp --no-default-features --offline` — passed. The no-default check initially found an HTTP-only `std::io::Write` import warning; that import is now feature-gated and the final no-default check is clean.
- `cargo test -p nms-save --lib --offline` — passed, 142/142. Focused current rename/conflict, lost-duplicate, visible-commit durability and generic-mutation diagnostic tests passed.
- `cargo test -p nms-mcp --lib --offline` — 54/55 passed; the sole failure was the existing five-second `watcher_lifecycle_tests::test_retained_watcher_receives_later_write_and_owner_drop_disconnects` timeout. The new deterministic in-flight-generation notification and conventional exact-active-path tests each passed in isolation. No repeated restricted watcher retries were run.
- `cargo test -p nms-save --doc --offline`, `cargo test -p nms-mcp --doc --offline`, and `cargo test -p nms-copilot --doc --offline` — passed, 38 + 8 + 25 doctests. Default debug builds for `nms-copilot` and `nms-cli` passed; both exact committed binaries were copied for independent review to `/tmp/nms-arc01-app.HBptjvGZ/corrected-source-binary-review` with a digest manifest.
- CDC reported that its corrected native replay passed the requested rename, missing/unreadable, duplicate and alias, CLI/REPL/MCP, conventional active marker, preferred/symlink/older-autosave/outside-path, and directory-sync fault controls. In the injected post-rename sync-failure control, selection succeeded with a warning, the live MCP and a new CLI both used B (voxel 202), and config/game bytes stayed unchanged. CDC did not fingerprint that earlier scratch pre-commit binary.
- I rebuilt the exact committed binaries and attempted `/tmp/nms-arc-fsync.wzqaGs/replay.py` once against them. The restricted sandbox denied its local HTTP bind at `127.0.0.1:0` (`Operation not permitted`), so that exact-commit rerun is recorded as blocked. CDC has copied the exact committed binaries and will run the composed exact-tip native gate; this report does not represent that pending gate as passed.

This remains CC proposed-done pending CDC's exact-tip native verification and fresh independent disposition. The earlier Slice05 intake and replay history above is preserved verbatim as prior evidence; this section records the correction round rather than replacing it.

## Iteration 03 correction — pin loaded physical source

Source correction committed as `8c722a338e778268cc35d2571c4ddc4b5e9dab1b` on `codex/project02-arc01-inventory`, directly after `ab010f4cba8134ad15a8fc28fbdee18ca2b4187e`. The commit changes only `crates/nms-copilot/src/main.rs` and `crates/nms-mcp/src/save_scope.rs` and includes both contiguous co-author trailers.

Startup now canonicalizes an exact selector once before cache freshness/source load. The original selection remains the display and cache namespace; the pinned physical path is used for model loading, watcher setup, and the captured active MCP route. If canonicalization cannot establish identity, checked exact-file loading can still proceed, but no active inventory match is projected and watching is unavailable with a local warning. REPL switch preparation uses its own pre-load physical pin for source recheck, watcher, and route publication. MCP inventory compares each candidate to the already-pinned active path and never re-resolves a live alias.

- `make format`, `make lint`, and `git diff --check` — passed.
- `cargo test -p nms-copilot --bin nms-copilot test_pinned_symlink_source_survives_retarget_for_load_and_watch --offline` — passed. It proves a load still reads physical A (voxel 101) after selector L is retargeted to B, while the watcher path remains A.
- `cargo test -p nms-mcp --lib test_conventional_inventory_uses_pinned_source_after_alias_retarget --offline` — passed. The inventory marks A active and B inactive after L is retargeted, and emits no selector path.
- `cargo check -p nms-copilot --no-default-features --offline` and `cargo build -p nms-copilot --offline` — passed.
- CDC's native replay on the rebuilt debug binary reported that watcher-disabled L→A startup stayed at voxel 101 and marked A after L→B retarget. With watching enabled, writes to B/222 and physical A/121 resulted only in A/121; A remained active and the original config stayed unchanged. CDC also reproduced the prior `ab010f4` binary following B/222 under that watcher control. The rebuilt source tree was subsequently committed unchanged as `8c722a338e778268cc35d2571c4ddc4b5e9dab1b`; a binary digest was not captured for this replay.

CC proposes this corrective iteration done pending CDC's exact composed-tip replay and fresh disposition. No planning ledger row is closed by this receipt. No external publication or real household save was used.

## Iteration 04 correction — isolate aliased source caches

Source correction committed as `4ae4198d63cf38343dbb188fbda86b3bd732bd84` on `codex/project02-arc01-inventory`, directly after `8c722a338e778268cc35d2571c4ddc4b5e9dab1b`. The commit is limited to the Copilot cache selection/dependency, the MCP active-path test fixture, and cache documentation. Both contiguous co-author trailers are present.

For an unregistered exact selector with a user-selected symlink in its path, cache reuse and watcher writes now use a separate `physical-source/<SHA-256 full canonical path>/galaxy.rkyv` namespace beneath the existing per-save or configured cache anchor. File aliases and parent-directory aliases both participate. Direct exact paths and registered replica/physical-filename cache paths retain their prior namespaces; the versioned cache envelope and registry are unchanged. Standard macOS `/tmp` and `/var` aliases remain ordinary prefixes so system and temporary paths keep the direct-path behavior. If the physical path cannot be pinned, startup bypasses cache reads and writes and leaves the inventory active identity unset; this source-specific bypass is not carried into a later REPL source selection.

- `make format`, `make lint`, `git diff --check`, and `cargo check -p nms-copilot --no-default-features --offline` — passed.
- `cargo test -p nms-copilot --bin nms-copilot test_exact_alias_cache_uses_physical_source_digest_and_configured_anchor --offline` — passed. It checks stable default file-alias reuse, separation after retarget to a same-tail physical path, parent-directory aliases under a configured anchor, and unchanged direct/registered cache namespaces.
- `cargo test -p nms-mcp --lib test_conventional_inventory_marks_active_exact_path_without_emitting_it --offline` — passed with the fixture's active source canonicalized as required by the pinned-path contract.
- `cargo test -p nms-mcp --offline` — 55/56 tests passed. The only failure was the existing five-second watcher lifecycle timeout `watcher_lifecycle_tests::test_retained_watcher_receives_later_write_and_owner_drop_disconnects`; cache and inventory tests passed.
- CDC reports `canonical-warm-alias-cache.py` passed on the rebuilt Copilot binary for both the default file alias and configured directory alias to same-tail targets. Warm and cold restart after retarget returned B (voxel 202); a stable A warm restart reused its unchanged cache; the two physical caches stayed distinct; `--no-cache` left cache bytes unchanged. This native receipt was run before the source commit but after the source tree was complete; no binary digest was recorded. Exact composed-tip replay remains CDC-owned.

CC proposes this iteration done pending CDC's exact composed-tip replay and fresh disposition. No planning ledger row is closed by this receipt. No external delivery or real household save was used.
