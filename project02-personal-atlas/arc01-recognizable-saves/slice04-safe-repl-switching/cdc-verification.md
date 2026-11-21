# CDC verification — Arc01 Slice04

Reviewed source from independently accepted Slice03 `24aa09797857fb1e971cf6234bef173a080b76dc` to `38ea7f2dca8f0c5cafc67fb0dd3e95e1cc17fc0e` on the local Arc01 branch. Sofie used GPT-6.2 Sol High as CDC and dispatched GPT-6 Luna High for implementation. Checked only isolated synthetic application and game files. The household witness remains an arc-level gate.

## Row walk

| Row | Independent evidence |
|---|---|
| SW-01 | A real terminal opened `saves` with Tab, showed the two account choices and the current save, and preserved the registry. A removed replica was shown unavailable immediately. Its restored name appeared on the next read-only list, and unsafe control bytes in a Unicode game label were replaced in the display. |
| SW-02 | The REPL accepted quoted alias and account/slot forms. The native chooser received Ctrl-C and kept the current model and preference. Source/parser controls cover the mutually exclusive spellings and Escape. |
| SW-03 | A moved to B while the same listener returned voxel 202 in Eissentam. The reference followed the new player, the configured range returned to 1942, the old query result was empty, and B’s base completed with Tab. History held pre- and post-switch commands. A→B→A, the in-slot manual→autosave reselect and a subsequent remembered restart each returned their independently expected coordinates. |
| SW-04 | A held writer lock, failed temp creation/atomic replacement, and corrupt B kept A’s model, anchor/biome/range and persisted choice. The exact-file fixture preserved game data beyond the intended test mutations, and the warm-cache fixture checked both bytes and file population before and after a rejected switch. Source shows the pending coordinator remains paused until after durable commit. |
| SW-05 | The controlled source regressions kept a prepared watcher from writing before activation and dropped an already queued old event. Native scripts observed a different native occupant being rejected, an unchanged cache, and subsequent same-ID restoration across encodings. Legacy exact-path replacement remained observable. Both cache layouts returned voxel 132 on warm and cold restart after the preferred file changed from manual to autosave and retained the manual cache. |
| SW-06 | The same initialized localhost HTTP MCP session served before/after data and emitted location, statistics and bases invalidations for the switch. The new physical watcher then moved B from 202 to 222. The model pointer and route revision publish under one write guard and the receiving observer rejects the old generation before it can send. |
| SW-07 | Scope, committed trailers, lint, format, workspace suite, no-HTTP suite, real terminal and user docs were checked against the same committed source. Counts are listed below. |

## Reproduction and limitations

- `make format`, `make lint`, clean diff and parsed author trailers passed. `cargo test --workspace --offline`: 55 suites, 1,324 passed, 0 failed, 0 ignored. `cargo test -p nms-copilot --no-default-features --offline`: 13 suites, 320 passed, 0 failed, 0 ignored. Native-capable execution was used for the watcher and localhost transport.
- From the source checkout, run `python3 <this-slice>/artifacts/switch.py` and `python3 <this-slice>/artifacts/watch_identity.py` against the default-feature bins. All five groups passed. Early terminal harness attempts missed crossterm’s Device Status Report response or advanced on input echo. The final harness answers cursor queries and waits for the real prompt before issuing input.
- The previous flat registered cache returned 101 under the autosave label while the cold build produced 132. [Iteration 03](cc-prompt-iteration03.md) records the negative and its repair. The earlier active watcher identity negative 101→411 is in [iteration 02](cc-prompt-iteration02.md). The first proposed candidate stopped its full native run on the stale completer doctest and independently showed a removed replica as current. [Iteration 04](cc-prompt-iteration04.md) preserves both receipts.

The native replay artifacts use a disposable HOME, an actual PTY/MCP transport and distinct tested coordinates from the supplied fixture construction. The cutoff and controlled-event tests establish ordering at publication; filesystem size/mtime remain observational hints. No supported-target hosted claims come from the local native tests.

## Disposition

All seven Slice04 rows independently pass on the local candidate. Startup and explicit switching use cache namespaces tied to registered replica plus physical file. Old events stay with their retired source and cancelled/failed preparation leaves the previous session usable. The next assignment gives MCP read-only explicit scope without changing the active selection. Arc composition and hosted/household gates retain their own verification requirements.

## Corrected composition

The reopened criteria SW-04, SW-05, SW-06 are independently verified on local composition `41d4abfbca9f838d7faf2e397ed84f2d277bf8e2`. The [Arc01 report](../closing-report.md#verified-local-candidate) carries the exact source pins, process replays, fault injection and native suite counts. The prior receipts above remain evidence for their own revisions.
