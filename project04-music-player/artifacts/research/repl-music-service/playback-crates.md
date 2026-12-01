# WAV/PCM playback crate comparison

Date: **2026-11-30**. Evidence: primary documentation/source review, not compiled or measured performance. Consumer: the [REPL music-service design](README.md). This is the separately requested check for libraries that can save implementation work.

## Shortlist

| Candidate | Inspected documentation | Reusable capability | Work still ours / decision |
|---|---|---|---|
| **Rodio** | 0.23.0 docs/package metadata | Device output, ordinary audio decoding, custom PCM `Source`, sequential player, mixing and source filters | **Recommended first output adapter.** Song/album policy, reliable live reconfiguration, Pulse/Wwise behavior and recording boundaries remain ours. |
| **Kira** | Primarily 0.12.6; some search pages reported 0.12.4 | Static/streaming sounds, handles, mixer tracks, tweens and clocks | **Strong alternative** if we delegate individual-voice playback to an engine. Must verify whole-session clock/voice pause coordination, envelope semantics and streaming/preparation behavior. |
| **CPAL** | 0.18.2 release docs/manifest | Cross-platform device and PCM callback boundary | **Fallback for direct output/control.** More sample-format/device/error plumbing; no song/album player supplied. |
| **SoLoud Rust bindings** | 1.1.1 | Audio engine, WAV streaming, voice controls/faders; several backends | Viable native-engine alternative; adds a C++/CMake build and FFI dependency. No demonstrated benefit here sufficient to prefer it over the Rust shortlist. |
| **oddio** | 0.7.4 | Lightweight PCM signals, dynamic mixer, fader and external stream primitives | Worth retaining as a lower-level mixing alternative. Device/file decoding and the service remain additional work. |
| **miniaudio Rust bindings** | 0.10.0 | Device, decoder, conversion/resampling and ring-buffer facilities | Useful native toolkit; inspected Rust surface is not a ready song/album service. Do not assume every feature of upstream miniaudio's C engine is exposed by this binding. |

Capability sources: [Rodio](https://docs.rs/rodio/latest/rodio/), [Kira](https://docs.rs/kira/latest/kira/), [CPAL](https://docs.rs/cpal/0.18.2/cpal/), [SoLoud binding/build requirements](https://docs.rs/soloud/latest/soloud/), [SoLoud voice controls](https://docs.rs/soloud/latest/soloud/struct.Soloud.html), [WavStream](https://docs.rs/soloud/latest/soloud/audio/struct.WavStream.html), [oddio](https://docs.rs/oddio/latest/oddio/), [miniaudio binding surface](https://docs.rs/miniaudio/latest/miniaudio/).

## Why Rodio first

The PCM boundary preserves control over our generative engine while reusing standard playback facilities. Use one long-lived `Source` for the mixed music session; the adapter reads a bounded FIFO prepared by a worker. Rodio's `Player::append` requires a source that is `Send + 'static`; it does not require sharing the engine itself with every thread. `SamplesBuffer` is also available for finite prepared PCM, but repeatedly appending tiny heap-owning buffers is not the proposed streaming architecture. [Source interface](https://docs.rs/rodio/latest/rodio/source/trait.Source.html), [player source and bounds](https://docs.rs/rodio/latest/src/rodio/player.rs.html), [finite PCM buffer](https://docs.rs/rodio/latest/rodio/buffer/struct.SamplesBuffer.html).

This reuses ordinary mixing and conversion where useful; it does not eliminate our music renderer. Spatially varying layers, natural tails, versioned Pulse scheduling and exact song/album bus taps still need a coherent domain model. Keep that core independent so finite export and live playback use the same decisions.

Do not put a file reader or decoder behind the custom source's `next()` and then claim that the audio side cannot stall. Prepare samples elsewhere. Also, Rodio's control implementation contains mutexes; the recommendation is for a personal generative player subject to measured acceptance, not a formal hard-realtime guarantee. [Player implementation](https://docs.rs/rodio/latest/src/rodio/player.rs.html).

Rodio has fade/mix helpers, but `take_crossfade_with` returns only the overlap portion, not a complete two-song album arrangement. Its inspected implementation uses the normal fade helpers, not our explicitly specified equal-power formula. Verify curves before substituting it for accepted handoff behavior. [Crossfade implementation](https://docs.rs/rodio/latest/src/rodio/source/crossfade.rs.html).

Current docs use names such as `Player` and `DeviceSinkBuilder`; older examples often use `Sink` and `OutputStream`. The upstream default branch also carries a core-engine rewrite notice and warns that examples can differ from releases. Choose a published release and its matching documentation/examples; do not adopt default-branch code accidentally. [Released package](https://docs.rs/crate/rodio/0.23.0), [upstream notice](https://github.com/RustAudio/rodio).

## When Kira would be better

Kira is closer to an expressive multi-layer music engine. Tracks can contain children, apply shared volume and pause/resume their sound tree; sound settings support clocked starts, loop regions, playback rate and fade-in. That can save more work if our chosen architecture schedules individual prepared voices into the engine. [Track behavior/source](https://docs.rs/kira/latest/src/kira/track.rs.html), [streaming settings](https://docs.rs/kira/latest/kira/sound/streaming/struct.StreamingSoundData.html).

Pausing a track is not by itself proof that separately managed clocks, our external scheduler and future events all freeze together. Kira exposes clock pause and reset separately. Its documentation notes possible streaming start/seek delays. Those are testable integration issues, not reasons to dismiss it. [ClockHandle](https://docs.rs/kira/latest/kira/clock/struct.ClockHandle.html), [streaming tradeoffs](https://docs.rs/kira/latest/kira/sound/streaming/index.html).

It also supports custom `Sound` and `Decoder` interfaces and a mock backend. A generated infinite stream is better represented by a custom sound than forced into a decoder contract requiring a finite frame count and seeking. Custom sound processing must avoid allocation/deallocation. A Kira wrapper around already mixed PCM is feasible, but may add little versus Rodio unless we use its tracks/effects. [Sound](https://docs.rs/kira/latest/kira/sound/trait.Sound.html), [Decoder](https://docs.rs/kira/latest/kira/sound/streaming/trait.Decoder.html), [mock backend](https://docs.rs/kira/latest/kira/backend/mock/struct.MockBackend.html).

## Rust difficulty and dependency checks

The service can own its backend on a dedicated thread and exchange plain owned messages. This avoids needing to share a device/engine object freely or invent `unsafe impl Send/Sync`. CPAL's changelog records native stream `Send` improvements in 0.17.0; blanket advice that CPAL streams can never cross threads is outdated and target/version-dependent. Verify the actual selected backend's traits rather than generalize from Linux Rustdoc. [CPAL changelog](https://docs.rs/crate/cpal/0.18.2/source/CHANGELOG.md).

CPAL 0.18.2 declares Rust 1.85 in the inspected manifest, below this repository's 1.91 floor. That is a declaration, not a successful build of transitive/platform dependencies. Kira's retrieved manifest references CPAL 0.18.1 and lacks a package `rust-version`; its complete MSRV is unverified. rtrb's docs reported 0.4.1 while a retrieved `latest` manifest reported 0.4.0. Resolve actual published artifacts and lock features before an implementation comparison. [CPAL manifest](https://docs.rs/crate/cpal/0.18.2/source/Cargo.toml), [Kira manifest](https://docs.rs/crate/kira/latest/source/Cargo.toml), [rtrb docs](https://docs.rs/rtrb/latest/rtrb/), [retrieved rtrb manifest](https://docs.rs/crate/rtrb/latest/source/Cargo.toml).

WAV/PCM support is independently useful even though none of these inspections establish NMS WEM/Wwise fidelity. Keep the local demonstrated decode route until real assets show a replacement is correct.

## Popularity and maintenance observations

The retrieved primary GitHub pages displayed approximately **2.5k stars for Rodio** and **1.1k for Kira**. These are rounded interest signals from page snapshots, not unique-user/download counts, current activity rates or reliability measurements. [Rodio repository](https://github.com/RustAudio/rodio), [Kira repository](https://github.com/tesselode/kira).

The crates.io pages exposed only a JavaScript shell through the browsing tool. Public API attempts failed; the system curl attempt returned HTTP403 after earlier DNS/certificate failures. Accordingly, no crates.io download totals, reverse-dependency counts or quantified high-use ranking were obtained. The source review supports these two as serious reuse candidates; it does not establish which has the most production users.

**Selection rule:** begin with Rodio if it passes the small streaming/lifecycle checks. Prefer Kira if a voice-level implementation demonstrably removes more mixer/envelope/scheduling work while preserving required behavior. Move to direct CPAL only for a concrete limitation or failed criterion. No benchmark or adoption decision has occurred in this research.
