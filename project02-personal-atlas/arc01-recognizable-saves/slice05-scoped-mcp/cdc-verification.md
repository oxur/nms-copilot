# CDC verification — Arc01 Slice05

Sofie, GPT-6.2 Sol High, independently verified the Slice05 source `1331141b0c99d4caa751f8f60f432fa65fd08863` from accepted Slice04 `38ea7f2dca8f0c5cafc67fb0dd3e95e1cc17fc0e`. Implementation CC ran GPT-6 Luna High. All inputs were synthetic saves and an isolated application directory. The same checked Rust tree was composed locally against current main at `7fbbe494486eb3de3559139bc2a90589101e1c22`, as shown by the zero source diff and range comparison in the arc report.

## Evidence by criterion

| Row | Independent reproduction |
|---|---|
| MCP-01 | Actual tools/list advertises `list_saves` and the normal app projects active identity from the session, even after another CLI changes its own remembered choice. Wire inventory carries opaque replica/account/profile IDs, available/current and unavailable states, conventional rows, recognized conflicts, helpful selectors and safe labels. Replays cover absent config roots and no conventional registry, with no physical paths or platform-account directory codes in the payload. |
| MCP-02 | Every model-backed tool declares optional `save` while the coordinate converter stays stateless. Independent inputs give four different player coordinates, named bases and coherent default versus explicit-A statistics/nearby. Exact IDs, Unicode names and copied-root links agree with CLI and REPL and resolve the intended physical model. |
| MCP-03 | One stdio process returns distinct results for two pending request IDs and leaves default data and persisted selection unchanged. Normal HTTP readers keep the same connection, with per-request scopes isolated before and after a deliberate REPL switch; only the human switch changes its preference. Scoped reads leave app config, cache, registry and save files at their expected bytes. Source and focused tests confirm the permit and selected model survive through request processing, with bounded checked source reads. |
| MCP-04 | Request-local null/numeric/empty/wrong-case/unknown selectors fail with appropriate scoped diagnostics; ambiguous exact names and linked multi-replica profiles require disambiguation. A disappeared or replaced occupant rejects explicit reads while the existing default remains available. The caller cannot supply an arbitrary path, and rejected path arguments are scrubbed from response diagnostics. |
| MCP-05 | A real headless stdio connection, the existing REPL HTTP listener and standalone headless HTTP all advertise/request scope. Resource default, request routing and smoke/health work through the normal factories. Independent `make format` and `make lint` passed. The composed locked all-feature workspace passed 55 suites, 1,329 passed, 0 failed, 0 ignored. The separately compiled no-HTTP Copilot passed 13 suites, 320 passed, 0 failed, 0 ignored. |

## Reproduction

Run `python3 <this-slice>/artifacts/scope.py` from the source checkout with the built default-feature CLI and Copilot binaries. The script uses the earlier Slice04 PTY and MCP readers and derives expected coordinates, base names, key relationships and file state directly from its generated inputs. Native HTTP needs the approved localhost execution substrate. On the original source build and on the composed binary, all six scope groups passed. A previous candidate returned a generic error for an empty registry with no conventional root. The scoped inventory repair returned a complete report with zero rows. The first restricted MCP package run timed out in one pre-existing watcher integration-style unit. Its isolated retry passed and the native composed suite reproduced the final result.

## Disposition

Local Slice05 evidence supports the scoped inventory and query capability. Local integration, the independent arc review and remaining household/hosted gates are recorded in the [arc assembly](../closing-report.md).

## Corrected composition

The reopened criteria MCP-01, MCP-02 are independently verified on local composition `41d4abfbca9f838d7faf2e397ed84f2d277bf8e2`. The [Arc01 report](../closing-report.md#verified-local-candidate) carries the exact source pins, process replays, fault injection and native suite counts. The prior receipts above remain evidence for their own revisions.
