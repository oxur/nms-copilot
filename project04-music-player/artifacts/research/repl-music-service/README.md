# REPL music service: lifecycle, live controls and configuration

Date: **2026-11-30, America/Chicago**. Author: Sofie, with Duncan. Status: **source research and technical recommendation; no playback implementation or runtime experiment**.

## Recommendation

Build an application-owned music service with a dedicated control thread, a bounded render pipeline and **Rodio as the initial WAV/PCM playback adapter**. Keep the generative musical engine independent of the playback library. Use an explicit command protocol for transport, song/album navigation and validated configuration changes. Apply musical settings at declared musical boundaries.

This is my engineering recommendation, not a selected project architecture or an independently accepted implementation. The [playback-crate comparison](playback-crates.md) explains the reuse decision and alternatives. [Song/album recording](recording.md) extends the same pipeline with background file writers.

Contents:

1. [Question, method and evidence boundary](#question-method-and-evidence-boundary)
2. [Confirmed requirements](#confirmed-requirements)
3. [What the existing REPL gives us](#what-the-existing-repl-gives-us)
4. [Thread and ownership design](#thread-and-ownership-design)
5. [Commands and lifecycle](#commands-and-lifecycle)
6. [Clocks, buffering and pause](#clocks-buffering-and-pause)
7. [Live configuration](#live-configuration)
8. [Generalizing the musical engine](#generalizing-the-musical-engine)
9. [Proposed verification](#proposed-verification)
10. [Remaining decisions and limits](#remaining-decisions-and-limits)

## Question, method and evidence boundary

**Decision:** how to host a controllable, continuously generating music player inside the synchronous Reedline application, reusing suitable Rust libraries and supporting recording by song and album.

The inquiry compares documented capabilities against lifecycle, streaming, concurrent control, boundary-based reconfiguration and recording requirements. It uses primary library documentation/source and bounded inspection of the current application. It is an architectural source review, not a controlled performance comparison. No crate was added, player compiled, audio device opened, game asset decoded, timing measured or listening trial performed here.

Duncan authorized the research and the additional WAV/PCM-library and recording checks in this chat. The stopping point for this pass is an implementable architecture recommendation, a comparison of plausible playback libraries and explicit remaining verification work. A prototype, benchmark or extended fidelity investigation is a subsequent assignment, with its own agreed scope and budget.

Source inspected: application checkout `8ff160bd4054612f8f72c99dc980ae29fc0232c4`, branch `codex/watcher-warning-determinism`; planning input `cfd809d`, branch `planning`. The application checkout is not asserted to be the eventual integration baseline. Read the actual source again at implementation kickoff, including concurrent Project02 changes.

The supplied [generative-music handoff](../nms-music-gen/README.md), especially [listening requirements](../nms-music-gen/02-what-we-are-trying-to-build.md), [streaming considerations](../nms-music-gen/11-what-filesystem-streaming-means-for-rust.md) and [unresolved specification](../nms-music-gen/12-missing-specification-and-unresolved-questions.md), provides the musical context. This pass did not rerun its experiments or independently accept its results.

## Confirmed requirements

| Requirement | Authority and meaning |
|---|---|
| Music service runs inside the REPL app | Duncan's request; an embedded service is sufficient. Outliving the REPL is not requested. |
| Start, pause and stop are separately controllable | Pause preserves a running service; stop shuts down its playback work. |
| Pause freezes musical time | Explicit Duncan answer: resume from the same musical point, rather than evolve silently. |
| Next generated song and next generated album | Domain operations, independent of a library's file queue. |
| Change overlap, album-opening fade and other defined settings | Validate updates and change future behavior without restarting the entire REPL. |
| Settings take effect at the next suitable musical boundary | Explicit Duncan answer; not an instruction to reshape an already audible crossfade. |
| General solution | The accepted short routes are fixtures, not a hard-coded playlist or a limit to four families. |
| Save streams by song and album | Duncan's later request. Standalone-song versus exact-album-track exports is explained in the recording note; selection remains open. |

## What the existing REPL gives us

The current [main.rs](/Users/oubiwann/lab/oxur/nms-copilot/crates/nms-copilot/src/main.rs:201) owns background resources in `run_repl`, then blocks in `editor.read_line`. Its [ordinary dispatch path](/Users/oubiwann/lab/oxur/nms-copilot/crates/nms-copilot/src/main.rs:295) holds a galaxy-model write guard while calling query dispatch. The existing [live-save coordinator](/Users/oubiwann/lab/oxur/nms-copilot/crates/nms-copilot/src/coordinator.rs:1) supplies an ownership/lifecycle example, though its unbounded subscriber queues and blocking shutdown should not become the music contract by copying them.

Route music commands to a separate application-owned handle **before acquiring the galaxy-model lock**. Music should continue while Reedline waits, while an atlas query runs and while the map owns the terminal. Do not put the music service inside save-specific session state; a save switch should not accidentally recreate or stop playback. MCP playback control is a separate surface decision.

The actual [configuration module](/Users/oubiwann/lab/oxur/nms-copilot/crates/nms-copilot/src/config.rs:303) uses `fs`, `toml` and serde; it loads at startup and does not implement a live music configuration protocol. Its documented unknown-key/default behavior is too permissive to reuse blindly for music reload validation. Repository instructions mention `confyg`; this finding does not authorize a repository-wide configuration migration. Keep existing `twyg`/`log` conventions.

The inspected lockfile contains Reedline **0.46.0** for this application and Tokio **1.50.0**. Reedline 0.46.0's locally inspected `src/external_printer.rs` and `src/engine.rs` expose feature-gated `ExternalPrinter` and `with_external_printer`. Its convenience `print()` blocks on a bounded queue. For asynchronous music notifications, enable the existing version's feature and send from a non-audio relay using nonblocking enqueue/coalescing. Do not let terminal output stall rendering. Polling status at each prompt is an even simpler first UI, but delays unsolicited notifications while the user is typing. Latest online Reedline documentation reports another version; it is not evidence that an upgrade is necessary.

## Thread and ownership design

```mermaid
flowchart LR
  R[Reedline commands] --> C[Music service owner thread]
  F[Config file] --> V[Parse and validate candidate]
  V --> C
  C --> W[Music render worker]
  D[Bounded decode/cache workers] --> W
  W --> Q[Bounded ready-PCM FIFO]
  Q --> S[One continuous Rodio Source]
  S --> O[Rodio device output / CPAL]
  W --> T[Song and album recording taps]
  T --> B[Bounded recording queue]
  B --> E[Background writer]
  W --> C
  C --> N[Status and notification relay]
  N --> R
```

Ownership is explicit:

- **REPL:** owns a `MusicService` lifecycle handle. It submits requests and formats responses; it does not borrow live audio state.
- **Service owner:** owns the device/output handle, player handle, service generation, worker handles and transport lifecycle. It handles commands while audio and rendering proceed elsewhere.
- **Render worker:** exclusively owns musical state: validated desired settings, active song/album/transition snapshots, Pulse state, media choices, voices, envelopes and render cursor. It handles render/control messages between bounded render quanta. No shared mutable engine is exposed to the REPL.
- **Decode/cache workers:** perform file access, decoding and preparation. Their bounded work queues and results carry service generation/request identity. Slow preparation never blocks the callback or monopolizes the command owner.
- **Audio side:** owns the PCM consumer. It obtains ready interleaved samples, tracks consumption, and reports compact counters/fault state. It does not parse commands, read files, decode WEM, wait on a channel or format log messages.
- **Recorder:** owns file writers. Its separate lifecycle and errors are covered in the recording note.

Use ordinary dedicated threads for long-lived blocking workers. Rust ownership and message passing fit this directly; an actor crate or async conversion of the REPL is not required. Tokio specifically distinguishes long-lived threads from bounded `spawn_blocking` jobs, and a started blocking task cannot be stopped with `abort()`. [Tokio `spawn_blocking`](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html).

For the synchronous REPL, a bounded `std::sync::mpsc::sync_channel` plus bounded replies is sufficient. Use `try_send` on the interactive side and reject/report a full queue rather than hang it indefinitely. If an async consumer is later authorized, Tokio's already installed bounded channel and per-request replies can bridge the boundary. A latest-value channel is suitable for status, but not for ordered actions. [Standard bounded channels](https://doc.rust-lang.org/std/sync/mpsc/fn.sync_channel.html), [Tokio 1.50 sync/async channel guidance](https://docs.rs/tokio/1.50.0/tokio/sync/mpsc/index.html), [watch retains only the latest value](https://docs.rs/tokio/latest/tokio/sync/watch/index.html).

Use a realtime-oriented SPSC FIFO such as **rtrb** for ready PCM. Its fixed-capacity, nonblocking operations suit this boundary. Store scalar samples or fixed-size trivial frames; sending heap-owning payloads does not make their destruction realtime-safe. Never spin indefinitely on an empty/full queue. The producer waits outside the audio side and remains able to handle shutdown. [rtrb contract](https://docs.rs/rtrb/latest/rtrb/).

## Commands and lifecycle

Illustrative command vocabulary, not a frozen CLI contract:

```text
music start
music pause
music resume
music stop
music next song
music next album
music status
music config show
music config set transition.overlap 12s
music config set album.initial_fade_in 30s
music config reload
```

| State/operation | Recommended behavior |
|---|---|
| Stopped → start | Spawn workers, open output, validate/prepare assets, prefill a bounded amount, then begin. Report `Starting` until ready. |
| Playing → pause | Stop consuming musical frames at a defined boundary; suspend generation after bounded in-flight work. Preserve queued PCM, song/album clocks, RNG state, voices and transition progress. |
| Paused → resume | Continue the retained stream. Do not reseed, select a new song or count paused wall time. |
| Playing/paused → stop | Stop new work, silence/end playback, cancel preparation, release the device and join workers. Success means the owned service work has ended. |
| Stopped → stop | Idempotent success. |
| Playing → next song | Prepare the successor, then commit an orderly transition using the applicable overlap settings. Preserve the current song if preparation fails. |
| Playing → next album | Prepare a new album opening, with its own settings snapshot. Advance the album identity without accidentally erasing whole-day history. |
| Paused → next song/album | Prepare/select the successor but stay paused. The precise interruption/transition rule is a product decision. |
| Any → failure | Publish a useful `Faulted`/`Stopping` state; keep the atlas usable. Do not report resources stopped merely because a timeout expired. |

Use explicit transient states such as `Starting`, `Pausing`, `Transitioning` and `Stopping` where observable operations are incomplete. An accepted request, a scheduled musical change and a completed change are separate acknowledgments. Include request ID, service generation and the applicable boundary/frame in replies or follow-up events. A reply timeout does not undo an already accepted command; status can reconcile it before a retry.

A concrete protocol shape is an owned `ControlRequest { request_id, service_generation, command, reply_to }`. Its command enum covers transport, `NextSong`, `NextAlbum`, `ReplaceConfig`, status and recording operations. A configuration replacement also carries its expected base revision so a stale file/UI edit cannot silently overwrite a newer change. Replies distinguish rejected, accepted/pending and applied outcomes. This is a proposed data contract, not compiled Rust or an issued implementation assignment.

Do not map `music next song` onto Rodio's `skip_one()`: in this design the one continuous source contains many songs. Likewise, emptying the player queue is not service shutdown. Dropping the owned device sink ends output, but decoder/render/recording work still needs explicit termination. [Player operations](https://docs.rs/rodio/latest/rodio/struct.Player.html), [device sink ownership](https://docs.rs/rodio/latest/rodio/stream/struct.MixerDeviceSink.html).

Keep a shutdown signal independent of ordinary queue capacity, wake blocked workers, and check cancellation between bounded work units. Retain and join handles. Child decoder processes need explicit cancellation, termination when required and reaping. A native decoder stuck in an uninterruptible call cannot be given a truthful hard shutdown guarantee just by timing out a join; prefer a cancellable boundary or process isolation when that requirement matters. Never wait for shutdown while holding an atlas/model guard. All normal REPL exit paths should run the same explicit music shutdown sequence; `Drop` is a recovery backstop, not the only place errors are reported.

Shutdown intentionally preempts ordinary pending work: resolve its outstanding requests as cancelled rather than silently dropping them or executing a queued `start` after stop. Rapid pause/resume/skip commands need the same explicit in-flight-operation policy; a bounded queue alone does not decide which transitions supersede one another.

## Clocks, buffering and pause

Keep **device time**, **consumed musical frames** and **rendered/planned frames** distinct. Pause and underrun silence may advance device time without advancing music. Rendering can be ahead by a small bounded amount; retain that speculative future rather than silently treating it as already heard.

The custom PCM source reports its actual fixed channel/rate layout and an unknown/infinite duration. Empty FIFO is temporary starvation: output silence and increment underrun counters, rather than return `None` and permanently end the source. Publish the consumed cursor in complete musical frames, not individual channel samples. Conversion/resampling can introduce downstream buffering, so this cursor is not a measurement of sound reaching the listener. [Rodio `Source` contract](https://docs.rs/rodio/latest/rodio/source/trait.Source.html).

Rodio's pause wrapper returns silence without advancing its inner source. That supports freezing PCM consumption. Still coordinate the render worker's own pause and preserve its pending buffers. The inspected player checks controls periodically, and device buffers already submitted cannot be recalled: promise a defined musical pause point, not zero physical latency. A short click-prevention ramp is an optional transport policy; if used, define whether the freeze point is after that ramp. [Pause-wrapper source](https://docs.rs/rodio/latest/src/rodio/source/pausable.rs.html), [player implementation](https://docs.rs/rodio/latest/src/rodio/player.rs.html).

A modest ready-audio horizon bounds interactive latency; hundreds of milliseconds are a candidate to measure, not an accepted target. Longer asset preparation can happen ahead without committing final PCM or immutable transitions. Define a commit frontier: samples and transition plans beyond it remain replaceable; committed PCM is not rewritten during ordinary reconfiguration. An overlap edit that arrives after a transition is locked waits for the following eligible transition, even if the locked one has not yet become audible.

For the initial underrun policy, recommend holding the musical cursor and resuming sequential content when ready, with a recorded discontinuity in device time. Catching up by discarding music is a different policy requiring an explicit choice. Device loss, sleep/wake and output-rate changes need recovery outside the callback; do not let a new device's frame count reset album progress.

Our audio-facing code should avoid allocation/deallocation, file/console I/O and blocking synchronization. This is an engineering constraint, not proof that Rodio's whole implementation is hard-realtime: its inspected player code contains internal control mutexes. If observed behavior fails the agreed performance criteria, the same prepared-PCM boundary can feed a small direct CPAL adapter. [Callback hazards](https://portaudio.com/docs/v19-doxydocs/writing_a_callback.html), [Rodio implementation](https://docs.rs/rodio/latest/src/rodio/player.rs.html).

## Live configuration

Reload data into a running state machine; Rust code hot-loading is unnecessary. Use one validated update path for REPL edits and file reloads:

```text
candidate input → parse typed values → validate whole candidate
 → serialize update with other music commands → stage desired revision
 → capture settings at eligible planning boundary → report effective revision
```

Keep a desired configuration plus explicit **active album**, **active song** and **committed transition** snapshots. A single global `config_version` cannot accurately describe all three when updates have different musical boundaries. Store source revisions on each snapshot and show pending fields in `music config show/status`.

| Setting class | Proposed activation boundary |
|---|---|
| Song-to-song overlap/curve | Next transition whose plan is not yet committed. Finish an active transition with its original envelope. |
| First-song album fade-in | Next album opening; do not re-fade a song already in progress. |
| Song duration/development policy | Next song, retaining the active song's declared duration. |
| Album duration/home/energy policy | Next album; preserve any distinct whole-day history contract. |
| Within-song movement policy | A defined next path/phrase segment if supported; otherwise next song. |
| Gain/output policy | Next agreed block/ramp boundary, if exposed as a live setting. |
| Device, sample layout or backend | A coordinated output rebuild/restart with visible status, or an explicit stopped-only requirement. Never silently ignore the edit. |
| Recording format/path/scope | Next applicable file boundary; preserve the format of files already being written. |

This is a proposed classification implementing Duncan's boundary preference. Each eventual setting needs an explicit activation rule; do not claim arbitrary values can safely change immediately.

For example, change overlap from 6s to 12s during a locked 6s crossing: accept desired revision 8, finish this crossing with its original revision, and use 12s at the next eligible crossing. If album-opening fade also changes, its revision becomes effective only at the next album opening. Show that distinction rather than report that everything has already applied.

Validate finite/range constraints, units, checked duration-to-frame conversion, cache/worker limits and interactions such as overlap versus available song duration/preparation. Define zero-overlap behavior. Reject an invalid candidate atomically and retain the last good desired/effective states. An editor's partial file write must not reset playback to defaults. Repeated valid edits can supersede pending values explicitly; command order must remain deterministic, especially `set` followed by `next album`. Send both through the same ordered owner path rather than racing a separate latest-value config channel.

Recommend session-only changes initially, with explicit persistence if desired. File reload and saving are separate operations. If a watcher is added, debounce/re-read a complete candidate outside the audio pipeline and track the file revision. Do not reload unrelated atlas settings as a side effect of a music update.

## Generalizing the musical engine

Represent a listening session as versioned musical state and decisions, rather than a queue of finished audio files. Separate the album/day navigator, song/visit plan, Pulse scheduling, media selection, voice mixing and output/recording adapters. The same deterministic render core should accept prepared assets and produce bounded PCM blocks for both live output and finite offline export.

Preserve independent RNG streams/contracts where intended; frame/beat/voice offsets; generator ordering/behavior version; source offsets and loop regions; onset-latched versus continuous gains; natural tails; and per-song/per-album IDs. Freeze transition age alongside voices during pause. A seed alone is not a full resume checkpoint. The old four-family route can be a golden fixture without becoming the implementation's only graph.

The library cannot supply our meaning of a generated song, album or musical home, nor recover unresolved Wwise/Pulse semantics. Ordinary WAV/Vorbis support does not establish WEM compatibility. Retain the demonstrated local decoder/prepared-PCM route until any replacement passes real-asset checks. Six-second equal-power crossings are a useful reference, not a fixed general setting; implement envelopes in linear gain with an explicit curve, rather than assume any library's fade helper reproduces them. [Existing streaming and determinism boundaries](../nms-music-gen/11-what-filesystem-streaming-means-for-rust.md).

## Proposed verification

These checks are **not executed** and are not an issued slice. They identify the next evidence that would support or overturn the recommendation. Fix the engine behavior version, assets, seeds, output rate and scripted command trace when comparing adapters.

| Check | Observable result to collect |
|---|---|
| Idle REPL and atlas commands | Continuous output while typing, querying and using the map; command owner remains responsive. |
| Pause mid-song and mid-crossfade | Record freeze/resume cursors and state. After transport-ramp treatment, subsequent musical PCM matches the corresponding uninterrupted reference; paused wall time does not age RNG/clocks/envelopes. |
| Config edit around commit boundaries | Earlier active snapshot stays unchanged, next eligible snapshot uses the new revision; invalid reload changes neither. Include `set` then `next`, and edits while paused. |
| Next song/album | Domain IDs and transition policy advance correctly; failed preparation retains usable playback. No hard-coded dependence on the demonstrated route. |
| Stop/restart/exit | Output resource released, workers/children joined, fresh service generation rejects late old results; no audio worker survives successful stop. |
| Backpressure/faults | Saturate commands, decode, PCM, terminal and recording queues independently; no indefinite audio-side waits, silent command loss or successful-recording claims after data loss. |
| Timing/performance | Measure command acceptance and audible-action latency separately; queue occupancy, render cost, allocations in our audio-facing code, underruns, RSS/cache growth and device recovery. Agree numeric gates before a performance trial. |
| Recorded outputs | Independent decoding, exact frame counts, timeline association, overlap placement and explicit completion/partial status; see recording note. |

Use small deterministic fixtures before the full local asset library. Add a native-device witness and a separately budgeted long-running trial before claiming eight-hour reliability. A successful source review, unit test or offline file does not substitute for those observations. Kira's mock backend is useful if comparing that alternative without a device. [Kira mock backend](https://docs.rs/kira/latest/kira/backend/mock/struct.MockBackend.html).

## Remaining decisions and limits

- Choose the initial backend after a small implementation check against Rust 1.91 and the intended platforms; no dependency/MSRV compatibility has been compiled here.
- Agree skip behavior during an active crossfade, clicks/transport ramps, stop/restart session identity and exact config scope/precedence.
- Select saved-song semantics, recording format and capture-start/truncation policy; the later request is included in the linked recording note.
- Set latency/resource thresholds and an experiment budget before native/long-running validation.
- Further Wwise fidelity and global musical navigation remain separate questions in the handoff; lifecycle research does not resolve them.

Source access was imperfect: several exact-version/generated Rustdoc paths failed while navigated or `latest` paths succeeded; source headers and package metadata were used to qualify versions. `latest`, GitHub default branches and cached pages are not one pinned dependency graph. The crates.io API could not be read successfully (web access failures, sandbox DNS failure, Python trust-store failure, then system curl HTTP403); no download totals or usage ranking were invented. See the crate note for the limited popularity observations that were available.

## Record history

- **2026-11-30:** Source review of REPL ownership, Rust concurrency, playback engines and live configuration. Duncan confirms frozen pause and boundary-based updates; adds WAV/PCM reuse and song/album recording to the research. Recommendation shifts from direct CPAL toward Rodio reuse after that comparison. No production implementation or experiment acceptance follows.
