# Slice05 acceptance ledger

Parent A01-05. Composition also supplies evidence to A01-06/07/08, which have distinct final gates.

| ID | Criterion | Verify | Significance | Origin | Status | Evidence | Notes |
|---|---|---|---|---|---|---|---|
| MCP-01 | Normal MCP application exposes safe read-only shared save inventory | Real process tools/list + list_saves; verify exact schema, states, labels, opaque IDs, defaults and absent path/raw data; compare CLI/REPL inventory and absence of state writes | correctness-grade | A01-05/P02-01 | open | — | Client active state comes from actual generation |
| MCP-02 | Request-local one-save selector is supported in every model-backed tool and agrees with the shared resolver | Discoverable schemas; independently expected alternate location and second family; exact duplicate/Unicode/profile/replica disambiguation; CLI/REPL equivalents | correctness-grade | A01-05/P02-17 | open | — | Converter and resource defaults retained |
| MCP-03 | Explicit reads preserve active scope even amid concurrent operations | Active default before/during/after two different simultaneous scopes; live watcher or REPL switch; no per-request cache/watcher/durable selection; bytes preserved | serious | A01-05/P02-17 | open | — | Bounded isolated cold reads |
| MCP-04 | Unsupported, malformed, stale or ambiguous scope fails safely and usefully | Wire invalid type, wrong spelling, opaque missing, duplicate/linked replica, corrupt/removed and changed occupant, absolute guessed path; exact typed class and scrubbed payload | correctness-grade | A01-05/P02-01 | open | — | No implicit fallback |
| MCP-05 | STDIO and HTTP entry points retain normal behavior | Real processes across transports including no-default-features; same endpoint, unchanged default resource, probe/health and original query results; format/lint/relevant and native workspace gates | correctness-grade | A01-05/A01-08 | open | — | Hosted supported matrix distinct |
