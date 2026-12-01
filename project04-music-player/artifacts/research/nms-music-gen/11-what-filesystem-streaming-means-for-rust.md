## 11. What filesystem streaming means for Rust

### 11.1 What has already been demonstrated

The early short renderer assembled full mix PCM in memory. Later renderers read sources in chunks and use file-backed NumPy accumulators; run0013 uses 24,000-frame chunks (0.5s at 48 kHz). Per-family `.f64` streams and the final `.f64` accumulator are memory-mapped derived files.

That demonstrates a way to avoid explicitly loading the entire decoded library or final mix into a Python array. It is **offline disk-backed rendering**, not a realtime music player, and no controlled resident-memory benchmark was recorded. An mmap’s virtual size, resident pages and OS page cache are different quantities. Realtime page faults can still stall work.

The desired player need not generate an eight-hour WAV first. It can schedule ahead, decode a bounded amount of source audio, mix ready buffers, and keep only current/near-future state. Its playlist can be a generative session/timeline rather than eight hours of pre-rendered PCM.

### 11.2 Three separate streaming problems

| Layer | What streams | What mmap does and does not solve |
|---|---|---|
| Asset access | Compressed WEM bytes, possibly extracted from an archive | Mapping exposes bytes; it does not decode Wwise Vorbis or interpret event graphs |
| Decode/cache | PCM windows and decoder state | Mapped decoded files can help reuse; live decoding still needs bounded buffers and seek/loop handling |
| Audio output | Mixed PCM frames at the device deadline | Callback must have ready samples; file mapping alone cannot guarantee timely delivery |

WEM is not simply a filename extension that any generic Ogg/Vorbis API necessarily understands. The exact retained assets already decode with vgmstream. Replacing that boundary requires testing the actual formats, metadata, seeking and loop behavior, not assuming a Rust decoder’s general Vorbis support is sufficient.

### 11.3 Candidate responsibilities, not settled package choices

A useful decomposition for brainstorming is:

```text
local asset catalog and provenance
 -> Pulse scheduler and resumable state
 -> Wwise/container selection policy
 -> lookahead, decode workers and bounded PCM cache
 -> voice mixer, resampling and gain envelopes
 -> output device callback

album/day journey controller -> family selection, control paths and crossings
timeline/checkpoint recorder <- decisions and state changes
```

An audio callback should consume prepared audio and perform bounded work. Avoid allocation/deallocation, disk or console I/O, mutex waits and other operations with unbounded latency there. The official PortAudio callback guidance explicitly describes these hazards; the principle informs our design even if PortAudio is not selected. [PortAudio callback guidance](https://portaudio.com/docs/v19-doxydocs/writing_a_callback.html).

CPAL is a candidate Rust device-I/O boundary, not a WEM decoder, voice mixer or music scheduler. Its inspected documentation reported version 0.18.2 and describes hosts, devices and streams. No backend was commissioned here. [CPAL documentation](https://docs.rs/cpal/latest/cpal/).

Decoder choices still need a concrete comparison:

- vgmstream CLI as an external preparation/decoding tool: already works for these assets; process startup, piping, seeking and packaging need investigation.
- A supported vgmstream library/FFI boundary: potentially avoids per-decode processes, but the exact API, ABI, thread model, ownership and build/license requirements must be inspected before choosing it.
- A verified Rust-native decode path: attractive if it handles the actual Wwise codec variants and loop metadata; support has not been established.
- Predecoded local PCM cache: simple playback and seeking at the cost of disk space, preparation time and cache lifecycle. Partial caches and bounded eviction are possible.

No recommendation here establishes that rodio, Symphonia, soundlog or another crate directly implements the needed WEM/TXTP behavior. The successful local decoder remains the reference boundary until replacements pass real-asset comparisons.

### 11.4 Memory and storage arithmetic

At 48 kHz stereo, one second of decoded PCM requires:

| Format | Bytes/second | Eight hours | Approximate GiB |
|---|---:|---:|---:|
| PCM16 | 192,000 | 5,529,600,000 | 5.15 |
| f32 | 384,000 | 11,059,200,000 | 10.30 |
| f64 | 768,000 | 22,118,400,000 | 20.60 |

These are arithmetic for one continuous stereo stream, excluding headers and cache overhead. They are not measured process RSS. Several concurrent decoded voices multiply active throughput, but a few seconds of bounded PCM need not occupy hours of storage in RAM. Ordinary overlap means voice count cannot be capped at the XML’s Polyphony=1.

An eight-hour PCM16 export exceeds ordinary RIFF’s roughly 4 GiB size field; at this format the limit is around 6h13m, and f32 around 3h06m. Use a suitable large-file format or segmented export if exporting that much uncompressed audio. FFmpeg documents RF64 support and the ordinary RIFF size limitation. Routine realtime listening does not require a monolithic export. [FFmpeg WAV/RF64 options](https://ffmpeg.org/ffmpeg-formats.html#wav-1).

### 11.5 Timing, tails and transitions

Use an audio/sample-frame clock for rendering decisions, with explicit conversion from Pulse beat ticks. Current prototypes calculate onsets using `round(tick * 60 / BPM * 48000)`. A Rust port should specify rounding and float precision or use a documented phase accumulator; otherwise cross-language frame differences can accumulate. The inspected game uses a frame-driven float accumulator, so exact game-frame emulation and an ideal sample scheduler are separate modes.

Natural tails must remain alive when another event triggers. Leaving a family requires a deliberate choice about what fades, what continues silently, and whether its clock pauses, advances or restarts. Run0013 pauses/resumes cumulative local time and crossfades the visit outputs; it is a valuable accepted reference, not the only permissible lifecycle policy.

Preparing the next family requires enough lead time for decoding and for its desired musical age. The demonstrated 45s preroll is not necessarily 45s of mandatory wall-clock startup; a future system may advance control state and reconstruct currently sounding voices offline. Doing that correctly needs source offsets, gain history and container state. It must not cut all warmup voices at the audible entry point.

Six-second equal-power crossings are the first proven recipe. Other lengths, harmonic states, tail densities or correlations may need different handling. A whole-file -3 dBFS peak calculation cannot be copied directly into an infinite stream. Headroom, optional limiting, lookahead and continuous loudness policy remain design questions; preserve ambient dynamics rather than silently installing AGC.

### 11.6 Determinism, checkpointing and observability

A seed alone is insufficient to resume a running session. A useful checkpoint would need at least:

- Catalog/build fingerprint and behavior/format version.
- Full Pulse RNG state, counters, gate phases, scene state, beat phase and current scene volume/fade state.
- Explicit generator order and initialization lifecycle.
- Media-picker state and per-container avoid/repeat history.
- Sounding voices, selected media, source-frame offsets, loop iteration/region and decoder-resume information.
- Latched gains for non-continuous parts and current control point/path phase for continuous parts.
- Family offstage policy and cumulative source clocks.
- Global sample-frame clock, transition envelopes and any resampling state.
- Album/song/day controller state, planned duration, movement pressure, energy-cluster history and home identity.

Some decoder state may be more practical to reconstruct from a verified seek point than serialize directly. That is an implementation decision, not a recovered requirement. A replayable decision timeline plus selected checkpoints can make bugs and listener feedback much easier to reproduce.

Preserve separate IDs for **generation calls**, **source voices**, **rendered pieces**, **visits** and **global crossings**. Run0013’s 542 calls versus 597 pieces shows why one undifferentiated “event count” is insufficient.

### 11.7 Rust representation and nms-copilot integration

Potential representations to discuss include unsigned 64-bit Pulse state and sample-frame positions; signed authored integer parameters and countdowns; validated finite normalized coordinates; explicit units for milliseconds, seconds, beat ticks, raw pitch and cents; and stable media/event IDs. A negative startup countdown is legitimate and must not be forced into an unsigned counter. Checked parameter conversion is preferable to relying on wraparound for malformed XML.

Exact field widths and instruction-level semantics should be preserved where compatibility matters. All-zero pitch, one-voice cases must not conceal incomplete support for the nonzero-pitch library. A behavior version should distinguish the accepted prototype ordering from a future more faithful loaded-list ordering.

The inspected nms-copilot repository is `/Users/oubiwann/lab/oxur/nms-copilot`. Its AGENTS instructions specify ODM-managed design documents, Reedline for REPL work, `twyg` logging and `confyg` configuration. This research handoff stays in the lab rather than creating an unmanaged repository design document. Later formal design work should use the repository’s current ODM workflow. No nms-copilot source, dependency, CLI, REPL or MCP behavior was changed during this research consolidation.

UI and integration choices remain open. The existing read-only atlas/MCP scope should not be casually reinterpreted as authorization to expose playback controls through every interface. We can design that explicitly when selecting the feature surface.

### 11.8 Operational questions still to measure

Before claiming all-day operation, measure bounded memory and cache growth, sustained decode/mix CPU and I/O, device underruns, startup/preroll latency, multiple-family overlap, source/loop seeking, and failure recovery. Exercise device changes, sample-rate negotiation, sleep/wake, pause/resume, missing/corrupted assets, disk exhaustion and game updates. The exact acceptance thresholds are not yet agreed.

Keep extracted game recordings local. Shipping code and schemas does not imply shipping the copyrighted asset cache; decoder/tool licensing and any distribution model need review when packaging is chosen. This is an implementation concern, not a claim that the present personal listening experiment needs an additional approval flow.
