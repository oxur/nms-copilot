# No Man’s Sky generative music: research handoff for the nms-copilot player

**Research cut-off:** 30 November 2026, America/Chicago. Some retained records have 1 December UTC timestamps because the session continued into that UTC date.

**Prepared for:** Duncan and the future nms-copilot music feature, by Sofie. **Document status:** detailed research synthesis and implementation reference; no Rust audio player has been implemented or selected by this document.

**Canonical location:** `/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/NMS-MUSIC-RESEARCH-HANDOFF.md`.

**Outcome:** the musical proof of concept succeeded. Duncan accepted the Planet previews, the eight-minute within-family journey, six directed crossfades, and the new eighteen-minute outward-and-return composition. His latest report calls the composition “absolutely perfect” while listening at **17:33 of 18:00**. That is strong acceptance of the demonstrated experience; it does not manufacture an explicit review of the remaining 27 seconds. The complete audio and event timeline are retained.

The research recovered a substantial, executable-tested core of Hello Games’ **Pulse scheduler**, its instrument/index relationships, and its two-dimensional layer attenuation. It also established a practical way to resolve, decode and mix the game’s recordings, including Map’s looping layers. The long listening example uses recovered rules together with disclosed playback and composition choices. The remaining uncertainties are sufficiently specific to investigate or make deliberate design decisions about.

## Contents

1. [How to read the evidence](#1-how-to-read-the-evidence)
2. [What we are trying to build](#2-what-we-are-trying-to-build)
3. [The system we found](#3-the-system-we-found)
4. [Assets, extraction and tools](#4-assets-extraction-and-tools)
5. [Pulse data and inventory](#5-pulse-data-and-inventory)
6. [Recovered scheduler and randomness](#6-recovered-scheduler-and-randomness)
7. [The authored spatial music field](#7-the-authored-spatial-music-field)
8. [Wwise playback and the approximation boundary](#8-wwise-playback-and-the-approximation-boundary)
9. [Similarity research and the approved listening map](#9-similarity-research-and-the-approved-listening-map)
10. [The accepted eighteen-minute composition](#10-the-accepted-eighteen-minute-composition)
11. [What filesystem streaming means for Rust](#11-what-filesystem-streaming-means-for-rust)
12. [Missing specification and unresolved questions](#12-missing-specification-and-unresolved-questions)
13. [Experiment history and validation limits](#13-experiment-history-and-validation-limits)
14. [Reconstruction and preservation](#14-reconstruction-and-preservation)
15. [Binary reference and field offsets](#15-binary-reference-and-field-offsets)
16. [Public references and their limits](#16-public-references-and-their-limits)
17. [Complete populated-family census](#17-complete-populated-family-census)
18. [The four demonstrated route families](#18-the-four-demonstrated-route-families)

## 1. How to read the evidence

This report is self-contained about the operating rules we recovered. Its links lead to exact inputs, code, measurements and listening records when more detail or reconstruction is needed. Relative links resolve from the canonical lab-root file; this collection must travel with the document if those links are to remain usable elsewhere.

| Evidence category | Meaning here | Example |
|---|---|---|
| Shipped data | Direct observation of retained XML, banks, names and media references | 85 populated soundscapes; 364 generator chains |
| Static implementation | Instructions inspected in the identified Mac executable | Shared beat clock; no automatic stop at the next ordinary trigger |
| Isolated execution | Extracted, unmodified ARM64 function bytes executed in Unicorn with explicit synthetic memory and stubs | Countdown and gate comparisons; captured generated voice arguments |
| Render validation | Checks of our own schedules, files and sample sums | Duration, hashes, finite PCM, additive reconstruction |
| Listening acceptance | Duncan’s expressed musical judgments | Six approved crossfades and the long journey |
| Prototype choice | A behavior we selected to make a useful listening system | Independent family streams paused while offstage |
| Open specification | Information not yet recovered or validated | Game seed initialization; Wwise’s exact random state |

These categories support different claims. A correct asset hash does not prove correct scheduling. A matching scheduler trace does not prove Wwise DSP equivalence. A satisfying musical result does establish that the demonstrated approach is worth developing. We have not captured a live game’s event trace or measured an eight-hour realtime player.

The emulation checks were developed in the same assistant-led research session as the model. They are useful comparisons against compiled code, **not independent reviewer acceptance**. Distance, audio creation and other boundaries were stubbed differently in different experiments; those distinctions matter below.

The lab preserves earlier reports as historical observations. Some still say “listening pending”; later entries in [LISTENING.md](LISTENING.md) and the linked assessment records supersede those pending labels. Do not rewrite a failed or superseded attempt to look as though it always contained the final result.

## 2. What we are trying to build

### 2.1 The intended listening experience

Duncan wants to listen all day: **eight hours or longer without needing to change the music**. The reference experience is spending a day with several ambient albums by one artist—Erik Wøllo, Jeff Pearce, Azure State and similar listening—where identity remains recognizable while individual stretches differ.

The proposed music controller should balance floating continuity with departure, discovery and return. These are the user’s preferences and design hypotheses, not established psychological limits:

| Timescale or concern | Desired behavior |
|---|---|
| Whole day | Visit many or most suitable ambient territories; remain coherent and unattended |
| Album | Roughly 40–80 minutes of grouped music, with its own beginning, development and settling |
| Album opening | Low movement at first; allow 5–10 minutes to warm up |
| Song | Choose its intended duration at song start so later movement can be planned |
| Typical local residence | About 2–3 minutes in a planet/family/seed context before a meaningful variation becomes attractive |
| Warmed-up exploration | Seed or other changes may become possible after 20–30 seconds; this is an opportunity, not a compulsory reset timer |
| Song development | Increasing exploration toward roughly the two-thirds point |
| Song ending | Reduce the rate of change after roughly three quarters; settle toward a handoff |
| Next song | Could remain in the family with a changed state, or move to a perceptually adjacent family |
| Home | Periodically recover a familiar identity, rather than only accumulating novelty |
| Map | Potential clearing or centre, usually zero or one visits per album, very rarely two |

The suggested random walk has memory. Pressure for movement increases when audible territory has changed little for a long time. A substantial audible move relieves more pressure than a small one, and a recent large shift should suppress another immediate large shift. Reseeding alone is not evidence of audible distance: it can produce a familiar palette in another order.

Battle/Wanted material should be rare in the ambient experience. Occasional clusters of two or three higher-energy songs, possibly interleaved with ambient material, are acceptable. After a cluster, further battle material in that album should become unlikely. A cluster in the following album should be very unlikely, and even its individual battle-song probability should be reduced before recovering later. This is **not** a request to alternate ambient and battle songs regularly. Whole-day coverage must not force battle playback merely because a battle family remains unvisited.

There are no accepted numeric probability curves, song-length distribution, pressure equations or global controller yet. The eighteen-minute demonstration was a deliberately composed route, not an implementation of this stochastic album/day policy.

### 2.2 Two different maps

The useful emerging design has two spatial scales:

1. **Inside a family:** HG’s authored two-dimensional field controls the prominence of its layers. We recovered the attenuation equation.
2. **Between families:** a listener-informed graph relates musical territories and approved transitions. Its positions and edges are ours; the game did not supply the global similarity map.

A circular display could make the overall journey understandable. It should not imply that numeric index order is musical adjacency, that Map is equally close to everything, or that a two-dimensional projection preserves all relationships. “Home” can be the opening family and balance; it need not always mean Map.

### 2.3 Scope of this handoff

The eventual player should generate and stream from local files, retain inspectable event timelines, support long development and smooth transitions, and fit into nms-copilot. The current work provides research evidence and fixtures for that design. Backend choice, package boundaries, user interface, persistence format, realtime acceptance criteria and implementation sequencing belong to subsequent brainstorming and planning.

## 3. The system we found

The music is not one fixed soundtrack recording or a single algorithm that synthesizes every sound. In the inspected paths, Pulse schedules authored instruments whose notes refer to Wwise events; those events select or loop recordings. Our experimental renderer then turns the resulting choices into stereo audio.

```mermaid
flowchart TD
  A["Game context and initial state — partly unresolved"] --> B["Pulse soundscape type and index"]
  B --> C["Scene beat clock, generators and shared Pulse RNG"]
  P["2D Pulse control point"] --> C
  C --> D["Matching instrument index and note event"]
  D --> E["Wwise event/container graph"]
  E --> F["WEM recordings, loops and playback rules"]
  F --> G["Voices, gains, routing and effects"]
  G --> H["Audible music"]
```

There are two useful reproducibility boundaries: **Pulse event generation** and **downstream recording selection/playback**. We recovered the former much more deeply than the latter. The same Pulse state can schedule the same calls while a different Wwise random state chooses different media.

The proposed album/day navigator is a further layer above this chain. It decides how to travel among musical states; it is not something we have recovered from HG’s code.

Terminology used throughout:

| Term | Meaning |
|---|---|
| Soundscape type/context | Map, Planet, Space, Wanted or AmbientMode |
| Family | Convenient research term for one populated soundscape index, such as Planet_Index_22 |
| Index/variant | An authored ordinal within a context and its corresponding instrument indexes |
| Generator/part | One scheduler entry referring to an instrument and supplying timing, volume and geometry |
| Instrument note | Pulse-side event reference, not necessarily a single musical pitch or WEM |
| Event | Wwise entry point; may resolve through containers to many recordings |
| WEM/media | Encoded recording asset |
| Voice | A created playback instance; may overlap earlier instances of the same generator |
| Pulse seed | Our chosen initial 64-bit Pulse RNG state; not a recovered planet/world seed |
| Control point | Normalized x/y position in the authored Pulse influence field |
| Event timeline | Record of generation/playback decisions, not merely a list of completed audio files |

## 4. Assets, extraction and tools

### 4.1 Installed game and archive layout

The inspected Mac installation is under:

```text
/Users/oubiwann/Library/Application Support/Steam/steamapps/common/No Man's Sky/
  No Man's Sky.app/Contents/
    MacOS/No Man's Sky
    Resources/GAMEDATA/MACOSBANKS/
      NMSARC.AudioBNK.pak
      NMSARC.Audio.pak
```

| Archive | Recorded bytes | Inventory |
|---|---:|---|
| NMSARC.AudioBNK.pak | 70,398,416 | 396 BNK files |
| NMSARC.Audio.pak | 2,657,876,912 | 28,635 entries: 470 XML, 396 TXT, 27,769 WEM |

These counts describe the inspected archives, not the whole current game across every platform. Archive headers identify **HGPAK**. Do not assume an older PSARC toolchain applies simply because the suffix is `.pak`.

Relevant entries include:

```text
music/pulse.xml
music/instrument/*.xml
music/soundscape/planet.xml
music/soundscape/space.xml
music/soundscape/wanted.xml
music/soundscape/map.xml
music/soundscape/ambientmode.xml
audio/mac/init.bnk
audio/mac/pulseinstrument_*.bnk
audio/mac/*.xml
audio/mac/*.txt
audio/mac/soundbanksinfo.xml
audio/mac/media/<numeric-media-id>.wem
```

Companion data provides readable event names, bank names, original source filenames and numeric media IDs. Original filenames contain Windows backslashes; extracted archive paths are normalized to lowercase in the retained workflows. Resolve actual retained paths rather than constructing case-sensitive names from display strings.

The first archive-name regex search found only a few obvious names, including “musicbox.” It was not a complete music census. The meaningful count came from following the exported Pulse references: **309 distinct referenced events/banks** across the populated chains.

Archive identities and the actual tool checkouts are recorded in [run0001 provenance](runs/run0001/raw/provenance.json) and [archive summary](runs/run0001/raw/archive-summary.json). The latter identity record includes archive paths, sizes, mtimes and header bytes; do not mistake it for a recorded full-archive SHA-256. Later runs retain hashes of extracted inputs and selected assets, and run0013 rechecks the recorded archive identity in [archive-identity-check.json](runs/run0013/raw/archive-identity-check.json).

### 4.2 Tool roles and recorded identities

| Component | Role in this work | Recorded identity |
|---|---|---|
| HGPAKtool | Inventory and selectively unpack installed archives | Git `8f04bfa4b1d9785dbf545d39041932e687048332` |
| wwiser | Parse Wwise BNKs, resolve names and expose event/container playback descriptions as TXTP | v20260808; Git `24eb88f3b2a99d54c1062d8438a7bd04be88335d` |
| vgmstream-cli | Decode selected WEM/TXTP-supported game audio | r2168, reported Nov 28 2026 |
| Python | Analysis, capture harnesses, control paths and offline rendering | 3.11.2 |
| NumPy | Numeric analysis, chunked mixing and memory maps | 2.3.5 |
| Capstone | ARM64 disassembly | 5.0.6 |
| Unicorn | Execute selected original ARM64 functions in synthetic memory | 2.1.4 |
| FFmpeg / ffprobe | PCM conversion, loudness measurement, encoding and format checks | 7.1.1 in the recorded environment |
| lz4 / zstandard | Archive tooling dependencies | 4.4.5 / 0.25.0 |

Local tool paths:

```text
/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/tools/HGPAKtool
/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/tools/wwiser
/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/.venv/bin/python
/Users/oubiwann/Dropbox/bin/vgmstream-cli
/opt/homebrew/bin/ffmpeg
/opt/homebrew/bin/ffprobe
```

The recorded vgmstream executable SHA-256 is:

```text
288f885be503d492a66bf4b82393868332d0aa53b7a3baf801d1b61c8f75fa25
```

The working Python environment was managed through `uv`; it did not have the `pip` module. An early `pip` attempt failed and was replaced by `uv` installation. Do not interpret that retained error as a later experiment failure.

The user also opened wwiser’s UI on the extracted bank directory. Its complaint about missing `tools/wwiser/wwnames.db3` was about an optional external names database. The companion XML/TXT names loaded and decoding succeeded. The tool was not secretly running Wwise Authoring or a game audio engine.

### 4.3 Extraction and decoding strategy

The working extraction interface was `HGPAKFile(path, platform="mac").unpack(destination, filters=[...])`. Inspect the checked-out implementation and prior scripts before expanding the filter set. We extracted bounded banks/companions and selected recordings; there was no need to decode all 27,769 WEM files.

The practical mapping chain is:

```text
soundscape index
 -> generator.Instrument
 -> same ordinal InstrumentIndex
 -> InstrumentNote.EventName
 -> Wwise Play event and numeric event ID
 -> bank graph / containers
 -> numeric media IDs
 -> archive media paths and original names
 -> selected WEM bytes
 -> decoded WAV and derived PCM
```

The original guitar commissioning decoded a 26.835-second, 48 kHz stereo preview. Duncan verified it in the app and with `afplay`. Later decodes used vgmstream with `-i` to ignore source looping for one-shot PCM preparation; Map looping was reconstructed separately under the stated approximation. Some scripts also use `-W 4` before FFmpeg converts to 48 kHz stereo f32. Preserve the exact command from the corresponding decode log instead of assuming every run used identical flags.

Checksums exist at several boundaries: WEM input, decoded WAV, raw PCM, code and final audio. Reuse a cache entry only when its identity matches, not because its filename happens to match a numeric media ID.

### 4.4 soundlog versus vgmstream

The user suggested Rust’s `soundlog` and its `VgmStream`. The inspected `soundlog` documentation describes **retro sound-chip register-write logs**, including VGM parsing and MDX conversion. Its stream yields timed commands, rather than decoding the Wwise WEM recordings used here. The inspected latest documentation reported version 0.15.0. It is not the Rust version of the similarly named **vgmstream** decoder. Its bounded command-stream design can be an architectural reference, but it does not supply this project’s missing Wwise/Pulse playback layer. [soundlog documentation](https://docs.rs/soundlog/latest/soundlog/).

The specific `VgmStream` deep link supplied by the user failed on the final retrieval; the crate-level documentation was available and supports that distinction. We did not test the crate in the lab.

## 5. Pulse data and inventory

### 5.1 Contexts, families and matching indexes

The loader’s context enumeration is Map=0, Planet=1, Space=2, Wanted=3, AmbientMode=4. This differs from the alphabetical order in `pulse.xml`; do not infer enum values from that list’s position.

| Context | Exported slots | Populated families |
|---|---:|---:|
| Planet | 30 | 28 |
| Space | 30 | 28 |
| Wanted | 30 | 28 |
| Map | 30 | 1 |
| AmbientMode | 30 | 0 |
| Total | 150 | **85** |

There are **65 instrument exports**, of which **64 are referenced by the 364 populated generator chains** in this audit. `MAP_Zone01` is the unreferenced export; this does not prove the game never accesses it by another route. The 364 chains resolve to **309 distinct events/banks** and **5,054 distinct referenced media IDs**. Shared IDs count once in that last total.

The same numeric suffix belongs together within an authored family: scene ordinal `i` selects instrument index ordinal `i`. Static inspection agrees with the complete resource audit, which found no unresolved populated chains. Preparation first links the instrument by name, then compiled generation uses the scene ordinal and a `0x320` instrument-index stride. This is stronger evidence than filename resemblance alone. [Index audit](runs/run0002/derived/index-audit.json).

“Planet index” is therefore useful as an authored musical family identifier. It is **not established as a physical planet class, biome, save address, or planet seed**. We have not recovered the full controller selecting these variants from game state. The 28 populated Planet indexes are not the complete set of perceptual categories: one family can have several spatial balances, while two different families can sound close.

### 5.2 Scene, instrument and generator schemas

`ProjectExport` in `pulse.xml` lists soundscape names, instrument names and vocabulary such as keys. A `SoundScapeExport` supplies `SoundScapeIndexes`; each populated index has:

| Field | Observed/recovered role |
|---|---|
| Name | Stable exported family label |
| Key, Mood | Authoring annotations; runtime harmonic enforcement not established |
| Volume | Target scene volume value |
| InitialVolume | Starting scene volume value |
| FadeTimeMs | Scene fade duration in milliseconds, converted to seconds |
| BPM | Beat period is `60 / BPM` seconds |
| Signature | Beats used in the quantization gate’s bar period |
| EventGenerators | Parts for this family |

Each `InstrumentExport` has `Name` and `InstrumentIndexes`. An index carries `Name`, `Key`, `SoundGroup`, `Mood`, `Looping`, `DrumLoop`, and an `InstrumentNotes` list. Notes carry `EventName`, `Note`, `Octave` and associated event information after preparation. Empty note lists occur; the ordinary scheduler has early returns for unusable instruments. General multi-note traversal has not been fully recovered.

Each generator’s schema and the current knowledge about it:

| Field(s) | Role / unit / status |
|---|---|
| Name, Instrument | Part identity and instrument reference |
| Bus | Parsed bus label and routing selection; downstream gain/effect response incomplete |
| GeneratorType | All 364 populated entries are `Simple`; no broader generator type implementation established |
| GridXpos, GridYpos | Authoring coordinates divided by 100 |
| Oval_Ratio_X, Oval_Ratio_Y | Elliptical axis scale factors divided by 100 |
| Min_Influence_Dist, Max_Influence_Dist | Sorted inner/outer radii, divided by 100; not a random range |
| SlewRate | Loaded and used as a countdown in the non-active/stop branch; not proved to be a general gain-smoothing rate |
| Qbeat, Qbar | Gate phase/period parameters; see exact rules below |
| ContinuousVolume | Follow control-space attenuation during a sounding voice, versus latch onset attenuation |
| StartImmediately | Ordinary countdown initialization flag; not an unconditional immediate sound |
| Min/Max_Volume | Inclusive integer event-volume range |
| Min/Max_Beat | Inclusive integer interval in scene beat ticks |
| Min/Max_Events | Number of subevents generated per trigger |
| Min/Max_Stagger | Per-voice delay counter in beats |
| Min/Max_Cluster_Shape | Parsed; all current populated values are 1; active semantics not established |
| Min/Max_Pan_LR | Sampled left/right parameter; prototype stereo balance only approximates Wwise response |
| Min/Max_Pan_FR | Sampled front/rear parameter; retained in traces, omitted in stereo prototype playback |
| Min/Max_Polyphony | Voices per generated subevent, not a cap on total concurrent voices |
| Min/Max_Pitch_Range | Sampled value multiplied by 100 at the voice argument boundary; treated as cents there; actual Wwise response/DSP needs validation |
| Min/Max_Note_Vol_Scale | Parsed; all current populated values are 0; active semantics not established |
| ModulatorLinks | Parsed list; complete modulation behavior not reconstructed |

Keep unknown fields when importing. A successful parser that silently discards them would make later recovery and update compatibility harder.

### 5.3 Distribution and important coverage gaps

Across generator occurrences, signatures are 4:327, 7:19, 3:11, 5:7. Across distinct families, the counts are 4:77, 7:4, 3:2, 5:2. This distinction prevents apparently conflicting census numbers.

All populated generators currently specify Events=1, Polyphony=1, Stagger=0, ClusterShape=1 and NoteVolScale=0 at both endpoints. ContinuousVolume is true in 178 and false in 186. StartImmediately is true in 42 and false in 322. Qbeat is 0 in 242 and 1 in 122. Qbar counts are: 1:240, 2:9, 4:43, 5:1, 6:3, 7:3, 8:25, 12:28, 16:10, 24:2.

**67 generators in 41 families specify nonzero pitch offsets.** Their Min/Max pitch endpoints happen to be equal in the inspected data, but that does not make the transposition optional. Our demonstrated route deliberately exercised zero-pitch parts. A player that simply decoded every source at its recorded pitch would not yet implement all 85 families correctly. Nonzero values range from -24 to +12 in the raw field; do not assert whether the intended transformation is resampling, time-preserving pitch shift or a particular Wwise effect until verified.

Only three of the 85 families have a populated key annotation: Planet_01 D_Min, Planet_02 B_Min and Planet_03 D_Min. Most fields are `-----`. Source names sometimes contain key hints and composition labels, but these are neither a complete key catalog nor proof of harmonic compatibility. The generated census below preserves declared keys without inventing the missing ones.

### 5.4 Possibilities and duration

There is no defensible single number for “how many songs.” We can count 85 populated configurations and 5,054 referenced media IDs. We cannot turn the 64-bit state space into a count of musically distinct pieces. State collisions, identical outcomes, Wwise histories, control paths, parameters and arbitrarily long sequences complicate that question. Numeric seed proximity does not imply musical similarity.

Duration is not constrained to an album-length source file. Ordinary generators keep scheduling against the beat clock, natural tails overlap, and looping containers can continue. The 30-second, two-minute, eight-minute and eighteen-minute render boundaries were our choices. Extending that into an eight-hour player requires bounded streaming and stable state management, not inventing eight hours of new source assets.

## 6. Recovered scheduler and randomness

### 6.1 Source and scope

The installed universal executable retained useful named ARM64 functions. We read it without modifying the game or attaching a debugger. It is 221,516,304 bytes and has SHA-256:

```text
e1978ee6f93b01c44a6e9a47178a5e145ca1bd3143682a4c432a597e49b48e57
```

Findings tied to instruction addresses apply to this exact build. We have not assigned a verified semantic game-version label to that hash. The research parsed Mach-O sections and symbols, then used Capstone to extract/disassemble 66 selected functions totaling 20,044 bytes. Annotated assembly is a reading aid, not a complete control-flow-aware decompiler.

The first timing model was independently expressed in Python and compared with extracted function execution in Unicorn. Later previews captured calls by running InitializeBeat, UpdateBeat, GenerateSubEvents and SetPulseEvent directly; distance was first stubbed and later executed too. AudioEventCreate was stubbed to capture the requested voices. This is not the Wwise runtime or a running game frame loop.

### 6.2 Beat clock and event timing

Each active soundscape index has a shared beat period:

```text
beat_period_seconds = 60.0 / BPM
```

The inspected frame update adds elapsed time to a floating accumulator. If a beat is due it subtracts **one** period and updates the parts. It does not use an unlimited catch-up `while` loop. Our offline examples use an ideal beat clock, with the first ordinary tick at one beat period and initial residual phase zero. Frame-stall behavior is therefore not reproduced by those examples.

The beat interval is independent of previous clip completion. Each ordinary generator owns its interval countdown and gate state. Several parts receive the same scene tick, but their counter values, ranges and quantization phases differ.

### 6.3 Inclusive range draws and the Pulse RNG

The recovered state is unsigned 64-bit. Its recurrence is:

```text
lo = state & 0xffffffff
hi = state >> 32
state = (lo * 0x5a76f899 + hi) & 0xffffffffffffffff
```

Multiplier `0x5a76f899` is decimal 1,517,746,329. An integer range draw then uses the new low 32 bits:

```text
low = min(a, b)
width = abs(b - a) + 1
result = low + (((state & 0xffffffff) * width) >> 32)
```

This is an inclusive draw and sorts reversed endpoints. **Even a fixed range advances the state.** Substituting a library RNG or optimizing fixed values by skipping draws changes later results.

The nominal internal-state domain is `0 .. 18446744073709551615`. Zero is absorbing. The recurrence also has the algebraic fixed point `1517746329 * 2^32 - 1 = 6518670846679056383`. We did not establish its period, statistical quality or a one-to-one mapping from inputs to songs. Our Python helper does not itself enforce a bounded unsigned seed at its entry point; a future public API should define input validation explicitly.

The prototype’s “seed 108” or “seed 6502” means a selected starting **Pulse state**. We have not recovered how the actual game initializes that storage or relates it to planet/save/session seeds. The code uses shared Pulse RNG storage at unslid address `0x103ff26f8`; the experiments create a bounded synthetic instance of that storage. Separate family streams in the long composition are our policy, not proof that the game allocates one independent seed per family.

### 6.4 Ordinary generator initialization

For the supported active, populated, non-looping path:

```text
if StartImmediately:
    interval_count = 0
else:
    interval_count = draw(Min_Beat, Max_Beat)

gate_count = 0
gate_period = 0

if Qbeat >= 1:
    gate_count = (Qbar - 1) * Signature + Qbeat
    gate_period = Qbar * Signature
else if Qbeat == 0 and Qbar == 1 and not StartImmediately:
    if raw Max_Beat >= 11:
        interval_count = truncate_toward_zero(interval_count / 2)
    if raw Max_Beat >= 21:
        interval_count -= draw(1, 10)
```

The thresholds use **raw Max_Beat**, even though range draws sort their endpoints. Startup shortening can produce a negative countdown. Do not clamp it to zero: that would alter the recovered behavior. These shortening rules apply at initialization, not to each later interval.

StartImmediately on this path means “countdown zero.” It still waits for a scene beat, and a gate may delay it further. Looping parts use the different frame path described below.

### 6.5 Ordinary beat update

Readable pseudocode for the tested path:

```text
old_interval = interval_count
interval_count -= 1

if gate_period >= 1:
    gate_count -= 1
    if gate_count > 0:
        return
    gate_count = gate_period

if old_interval > 1:
    return

interval_count = draw(Min_Beat, Max_Beat)
attenuation = distance_attenuation(current_control_point)

if attenuation == 0 and not ContinuousVolume:
    return

GenerateSubEvents(...)
```

This deliberately omits inactive/transition-state and empty/looping-instrument returns; those must remain explicit when generalizing. The counter continues decreasing while a gate is closed. Qbeat=0 disables the gate even if Qbar is populated. Qbar=1 by itself does not round events onto bar boundaries.

A discriminating example: interval 32, Qbeat 1, Qbar 8, signature 4, StartImmediately false produces triggers at ticks **61, 93, 125**. The first gate opens at tick 29 while the interval is still pending; the next opens at 61. With StartImmediately true, the triggers begin at **29, 61, 93**.

At zero attenuation a non-continuous generator has already reset its interval, but it skips downstream generation and its random draws. Consequently **the control path can change later RNG state and event timing**. Spatial movement cannot always be treated as a post-render volume envelope over an otherwise invariant schedule. ContinuousVolume parts still enter generation at zero attenuation.

### 6.6 Generation and exact draw order

The observed draw sequence around an ordinary trigger is:

1. Reset the next interval with the Beat draw in UpdateBeat.
2. Draw Events.
3. For each subevent, SetPulseEvent draws Pan_LR, Pan_FR, Volume and Pitch_Range, in that order.
4. Draw Polyphony for that subevent.
5. For each voice, draw Stagger and then Pitch_Range; the latter is passed multiplied by 100.
6. Create the requested audio event.

The earlier property-pitch draw is consumed even though the per-voice pitch draw later supplies the output value. Keeping only the “useful” draw would be wrong. Repeated Events and Polyphony nest; Polyphony is a **multiplicity**, not a hard limit on how many natural tails can coexist.

### 6.7 Voice lifetime and stagger

An ordinary voice is not unconditionally stopped at the next trigger. Wwise’s completion callback clears an active flag; a subsequent generator update releases that finished voice. Event graphs can impose their own additional policies. The first preview’s interpretation of Polyphony=1 as “cut the previous clip” was corrected.

Positive Stagger postpones the post through a beat countdown. Static code checks the old counter before decrementing; if it is already nonpositive, it calls Play, and then decrements. AudioEventCreate calls Play initially; Play defers when the counter is at least 1. The scene update invokes generator UpdateBeat followed by its frame Update in the same iteration, and that frame path processes newly created deferred voices on a beat. Under that inspected ordering, creation-beat decrementing matters. The lab’s synthetic checks verified the stagger **argument**, not a complete audible delayed-post trace. All 364 current populated data entries have stagger zero, so this gap did not affect the listening examples. Preserve a positive-stagger golden trace before implementing a generalized delay formula.

### 6.8 Loops, continuous layers and scene states

Preparation marks a generator when the selected instrument has `Looping` **or** `DrumLoop`. Ordinary UpdateBeat then returns without normal retriggering. In the inspected frame path, ContinuousVolume plus an empty voice list and the loop flag causes generation. Wwise/container behavior determines how the posted event continues.

This invalidated an early proposed witness using Wanted_02 drums: their apparent fixed eight-beat interval is not an ordinary eight-beat retrigger period because the part is looping. A better unexecuted witness is Wanted_02’s non-looping guitar: 128 BPM, signature 4, interval 32, Qbeat 1, Qbar 8, StartImmediately false, stagger zero. After startup, generated calls should be separated by 32 ticks, nominally 15 seconds. Entry latency and wall-clock frame variation need separate measurement.

Scene state values seen in the inspected functions include initializing/active 4→3, transition 2→1, and 1→0 when no active work remains. This is not a complete recovered state machine. SlewRate initializes a countdown; the non-active branch decrements it before stopping/releasing relevant work. The loop stop branch posts the instrument note’s stop event. Do not infer a universal gain-interpolation law from the word “Slew.”

Scene volume fades convert FadeTimeMs to seconds, advance normalized progress by dt/duration, and use squared progress when interpolating InitialVolume toward Volume. The inspected and exercised cases support the reported shape; arbitrary descending fades, reentry, interruption and state changes still need dedicated traces. Most demonstrated scenes had equal initial/target values and zero fade time.

### 6.9 Handoff review finding: generator traversal order

The documentation review inspected an additional detail that must not disappear into the earlier “matching ensemble” language. `EventGeneratorList::newItem` at `0x10019e3a0` **prepends** new nodes: the new node’s `+0x3e0` points to the previous head. The XML loader requests child indexes 0, 1, 2… and calls that allocator. The scene Update starts from its list-head field at `+0x238` and follows `+0x3e0`.

Together, those static instructions indicate **reverse XML generator traversal** for the loaded list. The retained prototype capture/model scripts iterate their `family['parts']` list in exported order, and initialize all parts before their ideal beat loop. Actual scene Update can initialize, beat-update and frame-update each node in one pass when its state is 4. The earlier ensemble comparisons drove the functions in the prototype’s chosen order; they did not execute the complete loader/scene lifecycle and therefore do not close these ordering questions.

This matters because parts share RNG state: changing visit or initialization order redistributes random draws. The accepted recordings remain deterministic under their recorded prototype order. **Do not silently reverse that order and overwrite them.** For game-faithful sequencing, confirm the loaded list and full Prepare/scene-entry order in a fresh named comparison and version the behavior separately. This is a concrete fidelity gap identified during the handoff review, not evidence that the accepted listening experiment failed.

## 7. The authored spatial music field

### 7.1 Equation

The exported 2D positions and elliptical influence regions are operational controls over layer attenuation. For a normalized control point `(x, y)`, define:

```text
gx = GridXpos / 100
gy = GridYpos / 100
ox = Oval_Ratio_X / 100
oy = Oval_Ratio_Y / 100

r = sqrt(((gx - x) / ox)^2 + ((gy - y) / oy)^2)
inner = min(Min_Influence_Dist, Max_Influence_Dist) / 100
outer = max(Min_Influence_Dist, Max_Influence_Dist) / 100
width = max(outer - inner, 0.01)

attenuation = 1 - clamp((r - inner) / width, 0, 1)
```

Inside the inner ellipse the attenuation is 1. It falls linearly in elliptical radius across the annulus and reaches 0 at the outer ellipse. The width floor is important when endpoints coincide. It is a linear radial attenuation, not an inverse-square acoustic propagation law or an area-weighted probability.

This formula matched the extracted function with maximum errors around 1.94e-7 in Map and 1.79e-7 in the eight-minute Planet_17 path; run0013’s selected sample points compared exactly in its recorded checks. Those tolerances reflect single-precision arithmetic and the tested positions. They do not establish behavior for malformed parameters such as zero oval axes.

The coordinates are **Pulse control space**, not stereo pan positions, physical planetary coordinates or positions recovered from the game’s actual input controller. That controller’s mapping remains open. The authored shapes nevertheless provide a useful musical terrain for our own navigator.

### 7.2 Continuous versus onset-latched gain

For ContinuousVolume=true, active voices follow the field as the point moves. For false, the attenuation is sampled at onset and retained for the voice. The prototype’s basic linear gain is approximately:

```text
(scene_volume / 100) * (event_volume / 100) * attenuation
```

The real code sends volume values to Wwise runtime controls. The actual RTPC curve, interpolation, routing and effects are not fully modeled by the above multiplication. The distinction between following and latching is recovered; the final acoustic transfer function remains partly approximate.

### 7.3 The eight-minute Planet_17 experiment

Planet_17 has four parts. Its broad Keys and Texture fields leave a persistent identity while High and Soft change more strongly along the tested path:

| Part | Centre | Oval scales | Influence radii | Event volume | Beat interval | Continuous |
|---|---|---|---|---|---|---|
| High | (0.48, 0.97) | (1.00, 0.46) | 0.53–0.83 | 20–30 | 4–8 | true |
| Keys | (0.49, 0.48) | (1.00, 1.00) | 0.75–0.82 | 50–70 | 9–24 | false |
| Soft | (0.48, 0.51) | (1.00, 0.45) | 0.40–0.79 | 30 | 6–9 | false |
| Texture | (0.50, 0.47) | (1.00, 1.00) | 0.78–0.89 | 10–22 | 16–22 | false |

Seed 108 ran continuously for 480 seconds. The point stayed home at (0.48,0.50) until 60s, reached (0.28,0.72) at 180s, reached (0.82,0.95) at 320s, held to 360s, returned home by 420s, and held to 480s. Between knots it used quintic smoothstep:

```text
s(u) = 10u^3 - 15u^4 + 6u^5, for 0 <= u <= 1
```

This gives zero first and second derivatives at segment endpoints. It was our path choice, not a recovered HG path-planning rule. There were 182 events, 112 distinct selected clips, 15 skipped Soft triggers outside its field, up to seven active source voices including silent High instances, and 87 tails extending beyond the next same-part trigger. All 479 ordinary beat updates and generated arguments matched the bounded compiled-code capture, and sample/gain checks passed. Duncan explicitly called the experiment a success. [Run0009 report](runs/run0009/report.md), [assessment](runs/run0009/listening-assessment.md).

### 7.4 The legacy Planet_02 balance

The accepted D exemplar and the long journey’s D visits use **attenuation forced to 1 for all five parts**, continuing the earlier preview’s full-layer balance. This is an explicit artistic anchor. It is not equivalent to placing the control point at (0.5,0.5): that position would suppress some Mallet/Juno material in this family.

A future faithful mode and a listener-preferred full-layer mode should be distinguishable in state and provenance. Retaining the approved sound is a valid product choice; labeling it as an exact consequence of a centre point would lose important knowledge.

## 8. Wwise playback and the approximation boundary

### 8.1 What wwiser supplied

wwiser exposed the event graphs and generated TXTP descriptions for vgmstream. In the initial commissioning, 63 fixed TXTP alternatives from six banks were enough to resolve and decode a selected guitar asset. This demonstrated bank/media support; it did not recreate the high-level Pulse scheduler.

The retained bank descriptions also expose avoid-repeat windows, container looping and transition hints. These descriptions are inputs to our renderer. We did not launch the proprietary Wwise runtime to perform the experiments.

### 8.2 Deterministic media choice in the prototypes

Each generator has its own media-choice RNG, separate from Pulse’s RNG. For ordinary families it is initialized using:

```text
digest = SHA256(UTF8(f"{seed}:media:{generator_name}"))
media_rng = Python_random_Random(integer_from_big_endian(digest))
```

Map uses the domain string `map-media` instead of `media`. Media candidates are sorted by integer media ID. The picker uniformly chooses among candidates not in the recent avoid window; the window is clamped to at most pool-size minus one. This respects inspected repeat counts while ensuring a remaining eligible choice. It is a **declared approximation**, not recovered Wwise random-container code.

Portability matters: Rust’s default RNG, even with the same integer seed, will not reproduce Python `random.Random` plus `choice` semantics. Either specify a portable replacement and version the changed output, implement compatibility precisely, or replay the retained media decisions from timelines. SHA-256 seeding alone does not guarantee cross-language equivalence. Preserve ordering, domains, avoidance history and selection algorithm as well as the initial number.

The real Wwise implementation may add weights, shuffle behavior, history shared at other scopes, nested container decisions, state/switch routing, delays, concurrency limits or other effects not captured by this picker. A flat media list is not generally equivalent to the complete event graph.

### 8.3 Map is a special and useful case

Map_Index_01 is 60 BPM, scene volume 60, with ten parts. Nine have looping behavior and one uses the ordinary beat scheduler. Its bounded extraction included 11 banks with init and 48 media files.

The inspected Map paths include six direct infinite loops, three continuous random containers with avoid-last-3 behavior and SampleAccurate transitions, plus the ordinary one-shot pool. The prototype repeats whole decoded sources for direct loops and concatenates eligible random-container clips on exact sample boundaries. Internal loop-region equivalence has **not** been verified. Source decoder delay, embedded loop markers and transitions inside the Wwise graph may require more exact treatment.

The 30-second Map example used point (0.5,0.5) and seed 108. Nine initial loop calls plus 29 ordinary ticks yielded 14 Pulse voice calls; 13 audible segments used ten decoded clips. Zero-gain calls stayed in the trace without unnecessary decoding. The source pool was larger than what was heard. [Run0007 report](runs/run0007/report.md).

Map’s spatial parts include CentreChord_01, CentreChord_02, front/rear noise drones, a tone drone, Piano, Singles_01, Singles_02, Zone01 and Zone02. The generator named Zone01 actually refers to `MAP_Zone02_Index_01`; trust the retained reference, not a guessed name match.

### 8.4 AmbientMode does not supply another scored family here

All 30 exported AmbientMode indexes have empty EventGenerators. We followed the named persistent-bank events rather than substituting a quiet Planet or Space family. `MUS_AMBIENT_MODE` (3946584727) and `MUS_AMBIENT_MODE_STOP` (2955514930) are both Play actions targeting sound node 486709093, with source instance 985777974 and Wwise Silence plugin ID `0x00650002`, under `XX_TestBed/Silence`.

wwiser emitted `?.plugin-silence #B 1.0 #i` and identified the second event as a duplicate. The XML’s `Custom` plugin list category did not mean a custom music synthesizer. No musical media was referenced in those inspected routes, so no misleading thirty-second substitute was rendered. This does not establish that all in-game ambience is absent or rule out other game-logic routes. [Run0008 evidence](runs/run0008/report.md).

### 8.5 Audio differences still present

The prototypes retain native stereo recordings and convert selected assets to the common 48 kHz stereo mix format. They preserve ordinary tails, use small 5 ms attacks where stated, and apply explicit end fades. Map’s sampled LR parameter is approximated as stereo balance. Front/rear routing is omitted. Wwise RTPC curves, object interpolation, bus routing, effects, voice virtualization, full container state and pitch processing remain incomplete.

Thus the answer to “Did Wwise use these seeds to build the recordings?” is: **the recordings were assembled by our scheduler/capture and renderer**, informed by Pulse XML, recovered code and parsed Wwise graphs. Our selected Pulse state drives recovered scheduling. A separately seeded picker chooses recordings. vgmstream decodes; wwiser describes banks; neither tool supplied the day-scale musical journey.

## 9. Similarity research and the approved listening map

### 9.1 What metadata can establish

The metadata analysis covered all 85 populated families and all 3,570 unordered pairs. It combined the following deliberately chosen weights:

| Descriptor | Weight |
|---|---:|
| Composition/source-label distribution | 0.35 |
| Literal media-ID overlap | 0.10 |
| Instrument-category palette | 0.30 |
| Nominal event activity and loop behavior | 0.10 |
| Spatial activation palette | 0.15 |

It sampled nine spatial gain profiles per family and proposed up to three representative regions. Source-label normalization was heuristic; examples include `monlith`→`monolith`, `daska`→`dashka`, and ASIM-related aliases in [metadata.py](runs/run0010/code/metadata.py). These names are useful clues, not independently verified composition credits.

The two-dimensional display uses classical MDS of `1 - score`. It can distort neighborhoods. The exact pair table and ranked neighbor lists are the authoritative output of that model, not distances measured off the plotted picture. The weights were not learned from a large set of human labels and scores are not probabilities of transition success. [Metadata map and pair data](runs/run0010/derived/metadata-map.json), [interactive display](runs/run0010/derived/map.html).

Metadata suggested some useful candidates—for example Planet_17/Space_17 around 0.523, Planet_22/Space_22 around 0.460, Space_22/Wanted_22 around 0.522—but Map’s best metadata neighbor was Space_24 at only about 0.253. These are candidate-search aids. Sharing an index or source tag does not guarantee a natural ambient handoff.

### 9.2 Eight listening excerpts

The pilot measured eight 20-second states from seven families:

| Label | Family/state | Source context |
|---|---|---|
| A | Planet_17 home | run0009, 20–40s, seed 108 |
| B | Planet_17 far point | run0009, 320–340s, same continuous seed-108 stream |
| C | Space_17 centre | new 75s seed-108 render, excerpt 45–65s |
| D | Planet_02 legacy full-layer balance | recovered preview, 45–65s, seed 6502 |
| E | Planet_22 centre | new 75s seed-108 render, excerpt 45–65s |
| F | Space_22 centre | new 75s seed-108 render, excerpt 45–65s |
| G | Wanted_22 centre | new 75s seed-108 render, excerpt 45–65s |
| H | Map centre | run0007, 5–25s, seed 108, before its final fade |

These are purposively selected excerpts, not a blinded or representative survey of the library. A/B vary the control path within one family. Other contexts differ in seed, age and prior selection history. Only seven of 85 families received audio exemplars; do not impute measurements to the remaining 78.

The four new pilot captures yielded C:11, E:36, F:42 and G:18 Pulse calls. G included a continuously playing drum loop. Selected new media, not the entire candidate library, was decoded. [Sampler key](runs/run0010/derived/sampler-key.md), [sampler](runs/run0010/derived/sampler.html).

### 9.3 Acoustic descriptors and their limitations

The analysis used 12 kHz mono analysis audio, Hann windows of 4096 samples, hop 1024, and excluded near-silent frames. It measured magnitude-weighted spectral centroid, 85% magnitude rolloff, power-spectrum flatness over 30–5500 Hz, low-power share below 200 Hz and high-power share at/above 3000 Hz, normalized positive spectral flux, RMS 90th-minus-10th percentile spread, stereo correlation, and a simple twelve-bin pitch-class power fold over 55–5000 Hz.

That pitch-class fold was a **chroma proxy**, not a validated key detector or the full librosa chroma pipeline. Basic checks found a 1000 Hz tone’s centroid near 999.945 Hz, an A440 peak in pitch class 9, higher flatness for noise than a tone, and greater flux for pulsed than steady material. These checks validate useful descriptor behavior, not perceptual ground truth.

Spectral and temporal components were median/IQR-scaled over these eight examples only. The combined distance used 0.45 spectral, 0.25 temporal, 0.25 chroma cosine and 0.05 stereo difference; `exp(-distance)` turned it into a heuristic similarity score. Small-sample scaling and limited descriptors make this an exploratory ranking.

The reel applied 0.15s edge fades and a constant gain per clip to a common -23 LUFS target, with measured error no larger than 0.01 LU and maximum true peak about -5.9 dBTP. It used no compressor. Eight 20s examples and seven 2s gaps total 174s (2:54). [Analysis code](runs/run0010/code/analyse.py), [features](runs/run0010/derived/audio-features.json), [validation](runs/run0010/derived/audio-validation.json).

The automatic scores did not reproduce all listener judgments. It ranked A/B closely (about 0.868), but also produced D/F≈0.672, E/H≈0.791, F/E≈0.743 and C/H≈0.646 versus C/A≈0.503. G/D≈0.222 and G/F≈0.075 did not capture Duncan’s qualified placement. A small descriptive comparison agreed with one of four ordinal judgments. That is not a statistically meaningful accuracy estimate; it is a reason to retain human calibration and separate musical identity from energy.

### 9.4 Duncan’s resemblance judgments

Preserved feedback:

- A and B are close.
- D and E are very close.
- H and F are close.
- C is roughly between A and H, probably closer to A.
- F is closer to E than D, but not very close.
- H is closer to B than A, again not very close.
- G is up-tempo and drum-driven, outside the ambient neighborhood; neither D nor F is close, but it leans toward F.
- Putting G between F and H in the reel made comparison harder; isolated close-pair auditions were useful.

These statements refer to demonstrated states, with their degree qualifiers intact. Similarity is not transitive; a close pair does not create a complete clique. Nor is resemblance the same as an approved transition. [Round01](runs/run0010/feedback/round01/report.md), [round02](runs/run0010/feedback/round02/report.md).

### 9.5 Six approved directed handoffs

All approved examples use six-second equal-power overlap. The current graph is:

```mermaid
flowchart LR
  D["D: Planet_02"] <-->|"Approved both ways"| E["E: Planet_22"]
  E <-->|"Approved both ways"| F["F: Space_22"]
  F <-->|"Approved both ways"| H["H: Map_01"]
```

| Direction | Listener outcome | Exact audition |
|---|---|---|
| D→E | Natural; successful first connection | [MP3](runs/run0010/feedback/round02/audio/D-to-E.mp3) |
| H→F | Natural; successful first connection | [MP3](runs/run0010/feedback/round02/audio/H-to-F.mp3) |
| E→D | Perfect; absolutely seamless | [MP3](runs/run0011/derived/audio/01-E-to-D.mp3) |
| F→H | Subtle contrast; definite keeper | [MP3](runs/run0011/derived/audio/02-F-to-H.mp3) |
| E→F | Same enthusiastic approval | [MP3](runs/run0011/derived/audio/03-E-to-F.mp3) |
| F→E | Explicitly included in approval of all four | [MP3](runs/run0011/derived/audio/04-F-to-E.mp3) |

Each audition is 34 seconds, with the overlap from 14–20s. The four run0011 auditions plus three 2s gaps form a 142s reel. E→F’s WAV matches the earlier E→F pilot audition exactly. Approval records preserve source identity, excerpt, seeds, curve and hashes; the structured map is **revision 2**. [Current map](listening-map.json), [readable map](LISTENING-MAP.md), [first approvals](runs/run0010/feedback/round03/report.md), [four further approvals](runs/run0011/feedback/round01/report.md).

No direct D→H, D→F or E→H edge follows automatically. G is excluded from this ambient route. Earlier A→C and F→G auditions remain unrated; E→F is now approved. Reverse approval required listening rather than assumption, which is why the six directed records matter.

For normalized overlap progress u, the conceptual gains are `out=cos(pi*u/2)` and `in=sin(pi*u/2)`. Their squared gains sum to one. This is not a guarantee of constant perceived loudness or protection against coherent peaks. The examples were level-matched and listener-approved in context. Endpoint sample conventions are fixed in the retained code.

## 10. The accepted eighteen-minute composition

### 10.1 Deliverables and route

[Listen to MP3](runs/run0013/derived/journey-18min.mp3), [lossless WAV](runs/run0013/derived/journey-18min.wav), [listening guide](runs/run0013/derived/listen.html), [global event JSON](runs/run0013/derived/event-timeline.json), [global event TSV](runs/run0013/derived/event-timeline.tsv), [path TSV](runs/run0013/derived/path-timeline.tsv), [route JSON](runs/run0013/derived/route.json).

| Visit | Family | Global time | Length | Seed |
|---|---|---|---:|---:|
| 1 | D / Planet_02 | 0:00–3:00 | 180s | 6502 |
| 2 | E / Planet_22 | 2:54–5:36 | 162s | 108 |
| 3 | F / Space_22 | 5:30–8:12 | 162s | 108 |
| 4 | H / Map_01 | 8:06–11:06 | 180s | 108 |
| 5 | F / Space_22 | 11:00–13:30 | 150s | continuing |
| 6 | E / Planet_22 | 13:24–15:54 | 150s | continuing |
| 7 | D / Planet_02 | 15:48–18:00 | 132s | continuing |

The six overlap windows are 2:54–3:00, 5:30–5:36, 8:06–8:12, 11:00–11:06, 13:24–13:30 and 15:48–15:54. All follow approved directions. This route goes outward and returns through its actual neighbors, with Map once as a clearing. No battle material is included.

### 10.2 State policy and within-visit development

Each family has one cumulative source-time stream, initialized once. D/E/F have 45s of preroll; H has 5s. When the route leaves a family, its local source time pauses. Return visits resume at the **next unused source sample**, rather than replaying the original excerpt or reseeding. This is a composition choice; the game’s global state policy was not recovered.

Source spans are:

| Family | Source duration | Audible source ranges |
|---|---:|---|
| D | 357s | 45–225s, then 225–357s |
| E | 357s | 45–207s, then 207–357s |
| F | 357s | 45–207s, then 207–357s |
| H | 185s | 5–185s |

D holds its disclosed full-layer anchor. E/F/H begin and end every visit with 30s at (0.5,0.5). Outward E/F peak at (0.5,0.65), Map at (0.5,0.62), and return E/F at the gentler (0.5,0.59). The path reaches its peak at 60% of the visit, holds until 70%, and returns by 30s before the visit end, using quintic smoothstep. This gives a modest phrase shape while matching the tested centre around handoffs.

ContinuousVolume flags remain in effect. Non-continuous parts latch onset attenuation and may skip draws outside their field. Map’s nine looping events remain active. The material evolves between visits even though a family’s offstage clock pauses: on return it continues its existing sequence and source tails at the next local instant.

### 10.3 Level policy

One constant gain per family was calibrated from the first audible 20s reference, using the same short measurement edge fades as the sampler, to target -23 LUFS. Approximate corrections were D -9.23 dB, E -5.92 dB, F -4.63 dB and H -10.09 dB. That gain applies across the whole family, not independently to each visit.

The final composition then receives a single sample-peak gain to -3 dBFS and a five-second ending fade. The master multiplier is 1.6341355651180223. There is no compressor, automatic gain control, per-visit normalization or song-by-song loudness pumping. Floating rendered RMS is about -22.11 dBFS. The short reference window is a practical choice, not a certified full-family loudness characterization.

### 10.4 Counts and validation

| Family | Ordinary ticks captured | Loop starts | Pulse voice calls |
|---|---:|---:|---:|
| D | 356 | 0 | 134 |
| E | 779 | 0 | 165 |
| F | 356 | 0 | 209 |
| H | 184 | 9 | 34 |
| Total | 1,675 | 9 | **542** |

There are **255 selected source clips**: 107 existing decoded sources reused read-only after identity checks and 148 newly extracted/decoded sources. The global event timeline contains **597 pieces** because a source voice can be represented across visit boundaries and continuation segments. A timeline piece is not necessarily another Pulse trigger.

Repeat captures matched. The initial 75s E/F Pulse-call prefixes matched their original fixed-centre pilot before the new drift began. Geometry checks passed. There were 22 source reconstruction probes and 22 global composition probes, covering movement, crossings and the final fade. Source probes matched exactly; several global floating-point differences were on the order of 1e-18, consistent with summation order. These are sampled additive checks, not an exhaustive independent recomputation of every output frame.

The WAV is exactly 1080 seconds, 48 kHz stereo PCM16, with zero clipped samples under the recorded check. MP3 container duration is 1080.024s due to encoder padding metadata; its size is 22,540,460 bytes. Whole-file peak mastering is an offline result, not a tested realtime limiter policy.

```text
WAV SHA-256
252ef57d0db712384feb59d207d005905695fe040f0fa4a99757248be4d23ce6

PCM payload SHA-256
8a29c9b8ee484fc38ff8a7a23c23f024cafe21e14c2b8543c1416eb394ac8c26

MP3 SHA-256
4927d44300a89e4eeb29d6651baeb20170f0c44e7e9acf7d053a0dc160e5d241
```

[Validation](runs/run0013/derived/validation.json), [Pulse checks](runs/run0013/raw/pulse-checks.json), [source provenance](runs/run0013/raw/decoded-source-provenance.json), [code/environment provenance](runs/run0013/raw/render-provenance.json).

### 10.5 Listening outcome and attempt accounting

Duncan called the eighteen-minute composition “absolutely perfect,” reporting his current position as 17:33. The successful listening journey is accepted through that reported assessment. The remaining final 27s were not separately described in that message. [Recorded assessment](runs/run0013/listening-assessment.md).

Run0012 was the first attempt at this same composition. It failed **before rendering** because D’s TXTP lookup incorrectly pointed at run0004 instead of the original run0002 descriptions. Its code and traceback remain retained. Run0013 corrected that reference and completed. A later bookkeeping-only finalizer initially omitted an `import re`; the corrected artifact check did not rerender or alter the audio. These errors are part of the provenance, not alternative listening versions.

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

## 12. Missing specification and unresolved questions

The table deliberately states both what we know and what would close the gap. Priority here means dependency/impact for design, not an approved work schedule.

| ID | Missing detail | Present boundary | Useful next evidence / decision |
|---|---|---|---|
| S01 | Initial Pulse seed and world/session mapping | We inject chosen u64 states | Trace initialization/callers or decide a documented player-owned seed contract |
| S02 | Loaded generator order and scene-entry interleaving | Static code indicates prepended/reverse XML list; prototype drives exported order | Execute loader/Prepare/scene lifecycle in a fresh comparison; preserve accepted prototype mode |
| S03 | Actual game control-point inputs | Attenuation formula recovered | Trace public update/controller callers and x/y writes; decide whether player uses its own trajectories |
| S04 | Soundscape type/variant selection | Five types and same-ordinal instrument mapping recovered | Follow SetSoundScapeType/SetVariantIndex callers; do not equate variant with planet ID |
| S05 | Full scene lifecycle and transitions | Several state branches and fade shape inspected | Multi-scene entry/exit/reentry traces, interruption and descending-fade cases |
| S06 | Exact Wwise random/container state | Flat deterministic eligible media picker | Inspect representative graphs, weights, history scope, sequence/shuffle and nested decisions |
| S07 | All loop regions and transition samples | Map whole-source loops/concatenation sound good | Compare decoder loop metadata and real event behavior, including codec delay and seams |
| S08 | Pitch DSP for 67 generators | Raw output argument scaling recovered; route pitch zero | Verify Wwise RTPC/DSP transformation; golden nonzero-pitch recordings and duration checks |
| S09 | Wwise volume and pan transfer functions | Linear gain and LR balance approximations | Inspect RTPC curves, object interpolation, speaker layout and representative output |
| S10 | Bus effects, filtering, reverb and mastering | Omitted | Bounded graph/RTPC analysis and output comparisons; decide desired fidelity |
| S11 | Stagger post timing | Arguments checked; pre-decrement static behavior identified | Full positive-stagger creation/frame/beat trace; no current populated stagger cases |
| S12 | Multi-note instruments | Simple selected-note cases exercised | Recover traversal/reset and note/Octave handling before general support |
| S13 | ClusterShape, NoteVolScale and ModulatorLinks | Parsed; active semantics unresolved | Cross-reference uses; distinguish dormant schema from real behavior |
| S14 | Engine-side voice limits/virtualization | Pulse permits overlapping ordinary voices | Inspect Wwise concurrency/priority/virtualization and resource constraints |
| S15 | Realtime scheduler policy | Ideal offline beat clock; game subtracts one due period per frame | Choose player policy for underruns/stalls and verify sample timing |
| S16 | Global/offstage family clock policy | Accepted composition pauses local streams | Decide pause, background advance, restart or configurable behavior |
| S17 | Cross-language deterministic playback | Pulse recurrence specified; Python media picker and float rounding remain | Golden state/timeline tests, portable versioned picker, numeric tolerance policy |
| S18 | Broad perceptual map | Metadata all 85; listening seven families/eight states | Targeted neighboring-family auditions; preserve direction/state/energy distinctions |
| S19 | Robust transition eligibility | Six approved recipes, one accepted longer route | Sample other seeds/regions/ages and tonal/rhythmic boundary cases where useful |
| S20 | Stochastic album/day controller | User requirements captured; prescribed route only | Agree duration distributions, pressure/cooldown functions, home and battle-history behavior |
| S21 | Decode/output backend and cache | vgmstream CLI + offline PCM already work | Real-asset backend comparison and bounded buffer prototype |
| S22 | Eight-hour operation | Not yet attempted | Sustained playback with memory/cache/underrun logs and listener assessment |
| S23 | Catalog update compatibility | Exact build and input identities retained | Fingerprint imports; quarantine/remap changed IDs; version behavior and cached derivatives |
| S24 | Platform portability | Mac archives/binary studied | Inspect other platforms’ archives/codecs; separate portable data rules from build-specific recovery |
| S25 | Broader AmbientMode/ambience route | Exported/named paths are silence placeholders | Follow other game routes only if needed; do not invent a scored AmbientMode family |

For brainstorming, the largest product choices are whether to preserve the accepted prototype as a first supported behavior version, how much additional Wwise fidelity is valuable, and whether to commission a streaming backend before expanding the musical map. These are explicit choices for the next conversation, not decisions silently made by this report.

## 13. Experiment history and validation limits

| Run | Work and result | Important interpretation |
|---|---|---|
| [0001](runs/run0001/report.md) | Archive/tool commissioning; init plus five Planet_01 banks; 63 WEM; guitar decoded and listened to | Establishes extraction/mapping/decoder viability |
| [0002](runs/run0002/report.md) | All 364 populated chains audited; 120s Planet_02 seed6502, 42 events, 36 clips, max5 voices | User liked it; scheduler/bar rounding and next-trigger cutoffs were still approximations |
| [0003](runs/run0003/report.md) | Named ARM64 recovery, isolated timing/voice comparisons | First executable-backed scheduler model; boundaries explicitly stubbed |
| [0004](runs/run0004/report.md) | Recovered 120s Planet_02 seed6502: 46 events, 37 clips, max8 voices, 13 preserved tails | First onset1s versus prior12s; exact prototype-order ensemble comparison |
| [0005](runs/run0005/report.md) | 30s Planet_02 seed108: 12 events, 12 clips, max6 | Demonstrated meaningful variation within the same palette |
| [0006](runs/run0006/report.md) | 30s Planet_17 seed108: 13 events, 13 clips, max6; pool181 assets | Duncan, with 2,000+ hours since2024, explicitly accepted the Planet listening result |
| [0007](runs/run0007/report.md) | 30s Map centre seed108; loop/frame branch and geometry | 14 Pulse calls, 13 rendered segments, ten selected clips |
| [0008](runs/run0008/report.md) | AmbientMode audio-route investigation | Empty Pulse indexes and named Wwise Silence routes; no musical render |
| [0009](runs/run0009/report.md) | Eight-minute Planet_17 spatial departure/return | Accepted listening experiment; dynamic attenuation and skip/draw interaction exercised |
| [0010](runs/run0010/report.md) | All-family metadata map, eight-excerpt pilot, feedback rounds and first two approved handoffs | Human judgments differ from several automated rankings |
| [0011](runs/run0011/report.md) | Four remaining directed handoff auditions | All approved; six-edge two-way chain established |
| [0012](runs/run0012/run.md) | First 18min composition attempt | Failed before render due to TXTP source lookup; retained, no usable audio |
| [0013](runs/run0013/report.md) | Corrected 18min journey with new evolving material and six approved crossings | Technical checks passed; Duncan’s latest assessment accepts the experience at17:33 |

### 13.1 What the scheduler checks actually covered

Run0003 compared 150 synthetic timing cases over 128 beats each and 364 shipped generator configurations over 256 beats each: **112,384 beat updates, zero model/state/trigger mismatches**. It included signatures 3/4/5/7 and actual loop flags. Eighteen synthetic voice cases checked multiplicity and passed stagger/pitch arguments.

Timing tests fixed distance to one and stubbed downstream generation, deliberately excluding its random draws. Voice-boundary tests stubbed event-property/audio-create boundaries. The raw final result’s first limitation string still describes the original 4/4 non-looping synthetic suite; the derived summary clarifies the broader shipped-data suite without rewriting raw observations. [Validation summary](runs/run0003/derived/validation-summary.json), [raw final comparison](runs/run0003/raw/emulation-results-v2.json).

Run0004 then compared the full five-part prototype-order ensemble, including generation draws, over 119 ticks and 46 voices, with distance fixed to one and AudioEventCreate stubbed. Same seed regenerated the same schedule; seed6503 changed it. PCM was not rendered twice. Later Map and path runs executed the extracted distance function too. These comparisons support the function semantics under the harness, not the unresolved loaded-list ordering or live game lifecycle.

No experiment established a bit-identical audible match to a simultaneous game capture. No live process attach/injection, game-file modification or save mutation was performed. Read-only Mach-O inspection and local synthetic execution were sufficient for the recovered core. The recorded entitlements made further investigation look plausible but did not prove debugger attachment would be permitted.

### 13.2 Research/tool failures retained

The collection also preserves failed or superseded work: an HTTPS fetch that failed certificate validation before a successful curl fetch; unavailable GDC caption retrieval; an LLVM disassembly attempt whose range filtering did not behave as intended before switching to bounded Capstone extraction; the missing-pip-module installation attempt; original and revised emulator results; run0012’s lookup failure; and run0013’s first bookkeeping-only finalization error. These explain the actual route taken and should not be erased as untidy files.

## 14. Reconstruction and preservation

### 14.1 Evidence navigation

The lab root is `/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab`. Its chronological entry points are [README](README.md), [run index](runs/README.md), [listening log](LISTENING.md) and [current listening map](LISTENING-MAP.md).

| Need | Exact retained source |
|---|---|
| Original environment/tool/archive identities | [run0001 provenance](runs/run0001/raw/provenance.json) |
| Complete resource alignment | [364-chain audit](runs/run0002/derived/index-audit.json) |
| Exported scene/generator data, candidates and pair scores | [metadata-map.json](runs/run0010/derived/metadata-map.json) |
| Executable identity and section mapping | [binary provenance](runs/run0003/raw/binary-provenance.json), [sections](runs/run0003/raw/macho-sections.json) |
| Selected functions and code hashes | [disassembly index](runs/run0003/raw/disassembly-index.json) |
| Readable assembly | [derived disassembly](runs/run0003/derived/disassembly) |
| General timing model and media picker | [pulse.py](runs/run0004/code/pulse.py) |
| Original-model versus compiled ensemble | [check_machine.py](runs/run0004/code/check_machine.py), [machine check](runs/run0004/raw/machine-check.json) |
| Continuous/onset-latched spatial example | [run0009](runs/run0009/report.md) |
| Feature extraction and metadata formulas | [analyse.py](runs/run0010/code/analyse.py), [metadata.py](runs/run0010/code/metadata.py) |
| Approved directed edges and source identities | [listening-map.json](listening-map.json) |
| Exact long-journey composition | [route.py](runs/run0013/code/route.py), [route JSON](runs/run0013/derived/route.json) |
| Compiled-call capture and geometry | [capture.py](runs/run0013/code/capture.py), [landscape.py](runs/run0013/code/landscape.py) |
| Decode, mix, balance and output policy | [render.py](runs/run0013/code/render.py) |
| Selected media and cache provenance | [decoded sources](runs/run0013/raw/decoded-source-provenance.json), [extraction](runs/run0013/raw/extraction.json) |
| Source calls versus final event pieces | [family timelines](runs/run0013/derived/family-event-timelines.json), [global timeline](runs/run0013/derived/event-timeline.json) |
| Final technical checks | [validation](runs/run0013/derived/validation.json), [artifact checks](runs/run0013/derived/artifact-checks.json) |
| Latest listening acceptance | [run0013 assessment](runs/run0013/listening-assessment.md) |

The most useful Python code is experiment code, not a stable library API. Several files hardcode their run directory and output locations. **Do not rerun them in place over retained outputs.** Inspect and adapt them into a new run identity/destination, preserve input/code identities, then compare against the original. Copying only a script may not work because it refers to sibling raw data or prior-run caches and TXTP files.

### 14.2 Safe read-only inspection commands

These commands inspect existing evidence; they do not recreate a run or overwrite files:

```bash
cd '/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab'
shasum -a 256 runs/run0013/derived/journey-18min.wav
shasum -a 256 runs/run0013/derived/journey-18min.mp3
/opt/homebrew/bin/ffprobe -v error -show_entries \
  format=duration,size:stream=sample_rate,channels \
  -of json runs/run0013/derived/journey-18min.mp3
~/Dropbox/bin/vgmstream-cli -m \
  runs/run0001/raw/extracted/audio/mac/media/REPLACE_WITH_RETAINED_ID.wem
```

The final line is a template: choose an existing WEM ID from the provenance/catalog first. `-m` inspects metadata without decoding. For an experimental decode, give `-o` a new scratch/run destination; vgmstream’s default writes next to its input. Do not accidentally create derivatives inside a retained raw-input directory.

### 14.3 Reconstructing a comparison

For a fresh attempt, record the question and comparison criterion, allocate a new run ID, pin the input/code/tool identities, and retain its own logs and outputs. An accepted-prototype replay should first compare generation-call sequence, event IDs, RNG states, media choices, source offsets, path and gains. Only then compare PCM. Decoder/tool changes can affect exact bytes even if scheduling matches; define whether the objective is bit equality or a bounded numeric/audio difference.

The eighteen-minute golden reference uses the scripts and policies in run0013. A more faithful game-order experiment is a **new behavior**, not an accidental regression repair to that reference. Keep both and label the reason for a changed schedule.

Reconstruction status at this handoff is: inputs/code/results documented and artifacts inspected; several original-session repeat captures compared; selected sample sums checked; no independent end-to-end rerender or clean-machine reconstruction newly performed for this document.

### 14.4 Timeline schema and clocks

The global JSON retains `family`, `visit`, `generator`, `instrument_index`, `event_id`, `event_name`, `media_id`, `source_name`, `source_sha256`, `onset_sample`, `onset_seconds`, `global_onset_seconds`, `global_end_seconds`, `source_segment_seconds`, `source_frames`, `clip_start_sample`, `clip_end_sample`, `loop_iteration`, `looping`, `continuing_source_voice`, `pulse_volume`, `base_gain`, `linear_gain`, `continuous_volume`, `control_point`, `pan_lr`, `pan_fr`, `pan_gains`, `pitch_cents`, `stagger_beats` and `rng_after`.

Do not conflate `onset_seconds` (the family source clock) with `global_onset_seconds` (the composition clock). A continuing voice can begin before the audible visit. Likewise source clip sample offsets and family-stream sample positions are different concepts; consult renderer and actual records rather than relying solely on field names. For a stable Rust format, make clock/unit distinctions explicit and version the schema.

### 14.5 What must be preserved

For later player work, preserve this document together with exported XML, bank companions/TXTP descriptions, selected input hashes, exact media/PCM references, extracted function bytes and their original binary identity, the scripts, comparison results, approval records, timelines and final reference audio. The local game installation is an external dependency that can update; archived bounded inputs prevent many forms of drift.

Raw `.f64` mixes and decoded PCM are derived caches, but their present paths are referenced by scripts. Do not delete them casually as part of documentation work. A later storage review can decide what can be rebuilt, with explicit permission and a tested reconstruction path. No cleanup/deletion is part of this handoff.

## 15. Binary reference and field offsets

All addresses below are **unslid ARM64 virtual addresses for the identified binary only**. Use symbols/section mappings and the loaded image’s slide for any future live work. None is a portable plugin API.

### 15.1 Principal functions

| Function | Address |
|---|---|
| Prepare | `0x100197f28` |
| Beat-period conversion inside Prepare | `0x100198240–0x100198288` |
| Public SetVariantIndex | `0x10019b008` |
| Public SetSoundScapeType | `0x10019b0d8` |
| Public Update | `0x10019b398` |
| ModulatorLink list Load | `0x10019db3c` |
| EventGenerator list Load | `0x10019de38` |
| EventGenerator list newItem | `0x10019e3a0` |
| SoundScape Load | `0x10019f820` |
| Instrument Load | `0x10019fd74` |
| SoundScapeIndex Update | `0x10019ff70` |
| EventGenerator InitializeBeat | `0x1001a0104` |
| EventGenerator UpdateBeat | `0x1001a021c` |
| EventGenerator Update | `0x1001a0338` |
| GetRNDRange | `0x1001a059c` |
| GetDistanceAttenuation | `0x1001a05dc` |
| GenerateSubEvents | `0x1001a0648` |
| SetPulseEvent | `0x1001a07f8` |
| AudioEventCreate | `0x1001a0920` |
| AudioEventUpdateVolume | `0x1001a0b50` |
| AudioEventRelease | `0x1001a0ba8` |
| AudioEvent UpdateBeat | `0x1001a0c30` |
| AudioEvent Play | `0x1001a0c78` |
| CompletionCallback | `0x1001a0cdc` |

The retained disassembly index contains the broader selection, file offsets and per-function hashes. Loading/constructor work beyond this table may be necessary to close lifecycle details.

### 15.2 EventGenerator fields

Offsets are from the generator object. Integer fields are generally 32-bit; pointer and float interpretation comes from the actual instructions. Preserve the assembly as authority where an annotation is uncertain.

| Offset | Field |
|---|---|
| `0x000` | Name string storage |
| `0x100` | Instrument name storage |
| `0x200` | Linked instrument pointer |
| `0x208` | Interval countdown |
| `0x20c` | Bus string storage |
| `0x30c`, `0x310` | Raw GridXpos, GridYpos |
| `0x314` | Raw SlewRate |
| `0x318`, `0x31c` | Qbeat, Qbar |
| `0x320`, `0x321` | ContinuousVolume byte, StartImmediately byte |
| `0x322` | Prepared Looping-or-DrumLoop byte |
| `0x324` | Countdown float used by non-active/stop branch |
| `0x328` | Transition-pending byte |
| `0x32c`, `0x330` | Quantization gate count and period |
| `0x338` | Min_Volume |
| `0x33c` | Min_Beat |
| `0x340` | Min_Events |
| `0x344` | Min_Stagger |
| `0x348` | Min_Cluster_Shape |
| `0x34c`, `0x350` | Min_Pan_LR, Min_Pan_FR |
| `0x354` | Min_Polyphony |
| `0x358` | Min_Pitch_Range |
| `0x35c` | Min_Influence_Dist |
| `0x360` | Min_Note_Vol_Scale |
| `0x364–0x38c` | Max counterparts in the same order, each Min offset +`0x2c` |
| `0x390`, `0x394` | Raw Oval_Ratio_X, Oval_Ratio_Y |
| `0x398–0x3a4` | Prepared bus-selection floats |
| `0x3a8`, `0x3ac` | Normalized grid x/y |
| `0x3b0`, `0x3b4` | Normalized oval x/y |
| `0x3b8`, `0x3bc` | Sorted normalized inner/outer influence radii |
| `0x3c0` | Influence width, floor0.01 |
| `0x3c8` | Modulator-link list |
| `0x3e0` | Linked-list next generator |
| `0x3e8`, `0x3ec`, `0x3f0` | Active-voice list metadata, count, pointer |

Allocation size for the inspected generator is `0x3f8`. That is a reverse-engineering observation, not a layout Rust should reproduce outside a deliberate emulation/FFI boundary.

### 15.3 Scene, instrument-index and audio-event fields

| Object | Offset(s) | Meaning |
|---|---|---|
| Scene index | `0x200`, `0x204`, `0x208` | Volume, InitialVolume, FadeTimeMs |
| Scene index | `0x20c`, `0x210` | BPM, Signature |
| Scene index | `0x214`, `0x218` | Beat-period float, accumulator |
| Scene index | `0x21c`, `0x220` | Current-volume float, fade progress |
| Scene index | `0x224`, `0x228` | Ordinal index, state |
| Scene index | `0x230`, `0x238` | Current traversal node, list-head fields used by Update |
| Instrument | `index * 0x320` | Selected index displacement within instrument layout |
| Selected index displacement | `+0x404`, `+0x405` | Looping, DrumLoop flags in the inspected addressing expression |
| Selected index displacement | `+0x408`, `+0x410`, `+0x418` | Note-list/current traversal fields and note count |
| AudioEvent | `0x00`, `0x08` | Audio object handle, base-volume float |
| AudioEvent | `0x10–0x1c` | Event identity storage passed to audio-manager calls |
| AudioEvent | `0x20` | Stagger beat counter |
| AudioEvent | `0x24`, `0x25` | Active flag, posted flag |

The instrument offsets above describe the compiled base-plus-ordinal expression used in the harness and code, not a claim that a standalone instrument-index object is that large. Consult the loader and surrounding addressing instructions before implementing a memory model.

## 16. Public references and their limits

The exact scheduling findings come principally from the inspected data/binary and isolated execution. Public discussions provide authoring context and useful design ideas; they are not a complete current Pulse specification.

- **Paul Wolinski, Decomposition Theory (2019), §2.2.4, printed pp.102–105.** Composer-side material describes historical authoring instructions/prototypes: a small set of tracks, levels, random time intervals or tempo/bar scheduling, pitch ranges and interest controls. It supports the layered-system interpretation but must not override the current executable’s startup/gate rules. [University-hosted thesis](https://pure.hud.ac.uk/ws/files/71382992/Wolinski_thesis.pdf), [preserved PDF](runs/run0003/raw/Wolinski-thesis.pdf).
- **Paul Weir, The Sound of No Man’s Sky, GDC2017.** The official session description identifies a custom generative system embedded in game logic. The talk was not watched/transcribed in this research; unavailable caption retrieval is retained. No precise code rule is attributed to an unseen demonstration. [Official session](https://www.gdcvault.com/play/1024067/The-Sound-of-No-Man).
- **Paul Weir interview, A Sound Effect.** A useful first-person background route; retrieval timed out in the relevant research attempt, so it is not evidence for the exact scheduler findings. [Interview](https://www.asoundeffect.com/no-mans-sky-sound-procedural-audio/).
- **Brian Eno, Reflection.** Eno describes an indefinitely changing realization that preserves identity while continuing beyond an album recording’s fixed duration. This aligns with the desired all-day experience; it supplies no numerical attention-span or album-length law. [Artist’s project page](https://www.generativemusic.com/reflection.html).
- **Brian Eno and Peter Chilvers, Scape.** Its description of recombinable elements reacting to one another and changing mood is relevant to navigable musical spaces. It is inspiration, not evidence that HG uses the proposed random walk. [Project page](https://www.generativemusic.com/scape.html).
- **Brian Eno, Generative Music (1996).** Retained research reference for rule-based variation and combining repeated materials. Any controller we derive from these ideas remains our design. [Talk text](https://www.inmotionmagazine.com/eno1.html).
- **wwiser.** The checked-out parser/describer used for the bank work. [Upstream repository](https://github.com/bnnm/wwiser/), [local README](tools/wwiser/README.md). A guessed `doc/USAGE.md` public URL returned404 during final review; use repository documentation rather than treating that path as an available specification.
- **vgmstream.** Decoder and TXTP playback documentation; distinguish its supported event-format features from complete Wwise engine reproduction. [Usage](https://github.com/vgmstream/vgmstream/blob/master/doc/USAGE.md), [upstream](https://github.com/vgmstream/vgmstream).
- **soundlog and CPAL.** Official Rust documentation used only for the scoped tool-role distinctions above. [soundlog](https://docs.rs/soundlog/latest/soundlog/), [CPAL](https://docs.rs/cpal/latest/cpal/). Latest-version pages can change; record the version inspected before selecting a dependency.
- **FFmpeg loudnorm.** The sampler used loudness measurement followed by constant gain; it did not rely on a continuously dynamic normalizer. The filter documentation distinguishes linear/dynamic behavior and prerequisites. [Filter documentation](https://ffmpeg.org/ffmpeg-filters.html#loudnorm).
- **librosa descriptor references.** Useful definitions for centroid and chroma; the lab’s descriptors were written locally and its simplified chroma is not claimed to reproduce librosa. [Centroid](https://librosa.org/doc/0.11.0/generated/librosa.feature.spectral_centroid.html), [chroma](https://librosa.org/doc/0.11.0/generated/librosa.feature.chroma_stft.html).

## 17. Complete populated-family census

The following table is generated directly from retained metadata, rather than transcribed from memory. `Media` counts distinct candidate IDs within that family, not selected clips or a sum that can safely be added across families. `Loops` counts parts marked Looping or DrumLoop. `Pitch parts` counts nonzero raw pitch offsets. These are data flags, not proof that every entry has been auditioned or fully implemented. `Meter` is the exported Signature, with no denominator supplied by this schema.

| Family | BPM | Meter | Scene volume | Parts | Loops | Media | Pitch parts | Key |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Map_Index_01 | 60 | 4 | 60 | 10 | 9 | 48 | 0 | ----- |
| Planet_Index_01 | 60 | 4 | 70 | 5 | 0 | 63 | 2 | D_Min |
| Planet_Index_02 | 60 | 4 | 80 | 5 | 0 | 60 | 0 | B_Min |
| Planet_Index_03 | 118 | 4 | 80 | 9 | 0 | 81 | 2 | D_Min |
| Planet_Index_04 | 128 | 4 | 60 | 4 | 0 | 39 | 3 | ----- |
| Planet_Index_05 | 152 | 4 | 70 | 4 | 0 | 81 | 2 | ----- |
| Planet_Index_06 | 60 | 4 | 70 | 3 | 0 | 58 | 0 | ----- |
| Planet_Index_07 | 60 | 4 | 80 | 3 | 0 | 31 | 1 | ----- |
| Planet_Index_08 | 128 | 4 | 80 | 7 | 0 | 51 | 4 | ----- |
| Planet_Index_09 | 120 | 4 | 80 | 4 | 0 | 53 | 0 | ----- |
| Planet_Index_10 | 60 | 4 | 80 | 3 | 0 | 45 | 0 | ----- |
| Planet_Index_11 | 60 | 4 | 90 | 4 | 0 | 60 | 1 | ----- |
| Planet_Index_12 | 60 | 4 | 60 | 2 | 0 | 14 | 0 | ----- |
| Planet_Index_13 | 60 | 4 | 75 | 4 | 0 | 93 | 1 | ----- |
| Planet_Index_14 | 172 | 4 | 60 | 4 | 0 | 34 | 0 | ----- |
| Planet_Index_15 | 60 | 4 | 60 | 5 | 0 | 33 | 5 | ----- |
| Planet_Index_16 | 60 | 4 | 75 | 3 | 0 | 34 | 1 | ----- |
| Planet_Index_17 | 60 | 4 | 70 | 4 | 0 | 181 | 0 | ----- |
| Planet_Index_18 | 136 | 4 | 75 | 4 | 0 | 128 | 0 | ----- |
| Planet_Index_19 | 60 | 4 | 70 | 4 | 0 | 80 | 0 | ----- |
| Planet_Index_20 | 130 | 4 | 70 | 4 | 0 | 102 | 0 | ----- |
| Planet_Index_21 | 65 | 4 | 70 | 4 | 0 | 107 | 1 | ----- |
| Planet_Index_22 | 131 | 4 | 70 | 4 | 0 | 85 | 0 | ----- |
| Planet_Index_23 | 83 | 4 | 70 | 3 | 0 | 50 | 1 | ----- |
| Planet_Index_24 | 90 | 4 | 80 | 4 | 0 | 55 | 1 | ----- |
| Planet_Index_25 | 102 | 4 | 65 | 5 | 0 | 58 | 0 | ----- |
| Planet_Index_26 | 128 | 4 | 75 | 4 | 0 | 40 | 1 | ----- |
| Planet_Index_27 | 108 | 4 | 70 | 4 | 0 | 58 | 1 | ----- |
| Planet_Index_28 | 165 | 7 | 60 | 4 | 0 | 53 | 1 | ----- |
| Space_Index_01 | 140 | 4 | 80 | 4 | 0 | 27 | 1 | ----- |
| Space_Index_02 | 60 | 4 | 80 | 6 | 1 | 91 | 2 | ----- |
| Space_Index_03 | 60 | 4 | 80 | 7 | 1 | 63 | 1 | ----- |
| Space_Index_04 | 128 | 4 | 80 | 3 | 1 | 28 | 0 | ----- |
| Space_Index_05 | 152 | 4 | 100 | 5 | 1 | 52 | 2 | ----- |
| Space_Index_06 | 60 | 4 | 75 | 4 | 0 | 19 | 1 | ----- |
| Space_Index_07 | 60 | 4 | 90 | 4 | 1 | 85 | 0 | ----- |
| Space_Index_08 | 165 | 7 | 100 | 7 | 1 | 79 | 6 | ----- |
| Space_Index_09 | 60 | 4 | 90 | 7 | 1 | 64 | 2 | ----- |
| Space_Index_10 | 60 | 4 | 70 | 4 | 1 | 90 | 0 | ----- |
| Space_Index_11 | 120 | 4 | 90 | 4 | 0 | 40 | 1 | ----- |
| Space_Index_12 | 60 | 4 | 80 | 4 | 1 | 89 | 1 | ----- |
| Space_Index_13 | 60 | 4 | 80 | 4 | 1 | 54 | 1 | ----- |
| Space_Index_14 | 122 | 4 | 80 | 4 | 1 | 48 | 1 | ----- |
| Space_Index_15 | 60 | 4 | 80 | 4 | 1 | 35 | 1 | ----- |
| Space_Index_16 | 60 | 4 | 80 | 3 | 1 | 28 | 0 | ----- |
| Space_Index_17 | 112 | 3 | 80 | 4 | 0 | 203 | 0 | ----- |
| Space_Index_18 | 136 | 4 | 90 | 3 | 0 | 52 | 1 | ----- |
| Space_Index_19 | 160 | 4 | 80 | 3 | 0 | 49 | 0 | ----- |
| Space_Index_20 | 130 | 4 | 80 | 4 | 0 | 42 | 1 | ----- |
| Space_Index_21 | 130 | 4 | 80 | 3 | 0 | 61 | 0 | ----- |
| Space_Index_22 | 60 | 4 | 80 | 6 | 0 | 126 | 0 | ----- |
| Space_Index_23 | 60 | 4 | 70 | 5 | 0 | 123 | 2 | ----- |
| Space_Index_24 | 130 | 4 | 75 | 3 | 0 | 73 | 1 | ----- |
| Space_Index_25 | 102 | 4 | 85 | 3 | 0 | 49 | 0 | ----- |
| Space_Index_26 | 80 | 5 | 80 | 3 | 0 | 61 | 0 | ----- |
| Space_Index_27 | 60 | 4 | 80 | 5 | 0 | 44 | 2 | ----- |
| Space_Index_28 | 165 | 7 | 80 | 4 | 0 | 68 | 1 | ----- |
| Wanted_Index_01 | 140 | 4 | 90 | 5 | 1 | 62 | 1 | ----- |
| Wanted_Index_02 | 128 | 4 | 100 | 3 | 1 | 45 | 0 | ----- |
| Wanted_Index_03 | 118 | 4 | 100 | 6 | 1 | 121 | 2 | ----- |
| Wanted_Index_04 | 128 | 4 | 100 | 8 | 1 | 145 | 2 | ----- |
| Wanted_Index_05 | 152 | 4 | 100 | 4 | 1 | 53 | 0 | ----- |
| Wanted_Index_06 | 138 | 5 | 100 | 4 | 1 | 55 | 0 | ----- |
| Wanted_Index_07 | 122 | 4 | 100 | 3 | 1 | 61 | 0 | ----- |
| Wanted_Index_08 | 140 | 4 | 100 | 6 | 1 | 44 | 3 | ----- |
| Wanted_Index_09 | 120 | 4 | 100 | 3 | 1 | 44 | 0 | ----- |
| Wanted_Index_10 | 130 | 4 | 100 | 3 | 1 | 52 | 0 | ----- |
| Wanted_Index_11 | 128 | 4 | 100 | 3 | 1 | 48 | 0 | ----- |
| Wanted_Index_12 | 140 | 4 | 100 | 3 | 1 | 117 | 0 | ----- |
| Wanted_Index_13 | 108 | 4 | 100 | 2 | 1 | 37 | 0 | ----- |
| Wanted_Index_14 | 122 | 4 | 100 | 3 | 1 | 23 | 1 | ----- |
| Wanted_Index_15 | 138 | 4 | 90 | 3 | 1 | 30 | 0 | ----- |
| Wanted_Index_16 | 140 | 4 | 100 | 2 | 1 | 23 | 0 | ----- |
| Wanted_Index_17 | 112 | 3 | 85 | 7 | 1 | 230 | 0 | ----- |
| Wanted_Index_18 | 136 | 4 | 85 | 3 | 1 | 67 | 0 | ----- |
| Wanted_Index_19 | 160 | 4 | 80 | 4 | 1 | 42 | 0 | ----- |
| Wanted_Index_20 | 130 | 4 | 80 | 7 | 1 | 54 | 1 | ----- |
| Wanted_Index_21 | 130 | 4 | 75 | 5 | 1 | 115 | 0 | ----- |
| Wanted_Index_22 | 131 | 4 | 80 | 4 | 1 | 94 | 0 | ----- |
| Wanted_Index_23 | 140 | 4 | 95 | 4 | 1 | 85 | 0 | ----- |
| Wanted_Index_24 | 90 | 4 | 85 | 4 | 1 | 16 | 1 | ----- |
| Wanted_Index_25 | 102 | 4 | 80 | 4 | 1 | 37 | 0 | ----- |
| Wanted_Index_26 | 128 | 4 | 85 | 6 | 1 | 90 | 0 | ----- |
| Wanted_Index_27 | 108 | 4 | 80 | 4 | 1 | 62 | 0 | ----- |
| Wanted_Index_28 | 165 | 7 | 90 | 4 | 1 | 69 | 0 | ----- |

## 18. The four demonstrated route families

The tables below preserve the exact generator parameters most useful for understanding or rebuilding the accepted route. They are generated from run0013’s retained family configurations. `Beat`, `Volume` and `Pitch` show raw Min/Max ranges; `Q` is Qbeat/Qbar; `I` is StartImmediately; `C` is ContinuousVolume. Grid/oval/radii remain raw authoring values (divide by100 for geometry). Media counts describe candidate pools. D still uses the explicit all-layer attenuation override described above.

### D: Planet_Index_02

BPM 60; Signature 4; Volume 80; InitialVolume 80; FadeTimeMs 0.

| Part | Instrument index | Media | Beat | Volume | Pitch | Q | I / C / Loop | Grid | Oval | Influence |
|---|---|---:|---|---|---|---|---|---|---|---|
| Guitar | PL_Guitar_01_Index_02 | 12 | 8…16 | 40 | 0 | 0/1 | false / true / false | 51,44 | 100,69 | 50…89 |
| Guitar02 | PL_Guitar_04_Index_02 | 11 | 11…21 | 40 | 0 | 0/1 | false / true / false | 50,52 | 100,50 | 40…66 |
| GuitarMallet | PL_Guitar_02_Index_02 | 10 | 6…16 | 60 | 0 | 0/1 | false / true / false | 49,86 | 100,42 | 40…80 |
| GuitarMallet02 | PL_Guitar_03_Index_02 | 6 | 7…20 | 50 | 0 | 0/1 | false / true / false | 50,48 | 100,60 | 40…78 |
| Juno | PL_Melody_HI_Index_02 | 21 | 10…16 | 70 | 0 | 0/1 | false / true / false | 48,89 | 100,34 | 40…100 |

### E: Planet_Index_22

BPM 131; Signature 4; Volume 70; InitialVolume 70; FadeTimeMs 0.

| Part | Instrument index | Media | Beat | Volume | Pitch | Q | I / C / Loop | Grid | Oval | Influence |
|---|---|---:|---|---|---|---|---|---|---|---|
| Gtr | PL_Guitar_01_Index_22 | 20 | 19…39 | 50 | 0 | 0/1 | false / false / false | 49,47 | 100,100 | 76…94 |
| Gtr_Rev | PL_Guitar_02_Index_22 | 20 | 21…40 | 50 | 0 | 0/1 | false / false / false | 49,47 | 100,100 | 76…94 |
| High | PL_Melody_HI_Index_22 | 7 | 4…12 | 55 | 0 | 0/1 | false / true / false | 48,92 | 100,34 | 55…100 |
| Keys | PL_Piano_Index_22 | 38 | 43…61 | 50 | 0 | 0/1 | false / true / false | 49,25 | 85,49 | 72…100 |

### F: Space_Index_22

BPM 60; Signature 4; Volume 80; InitialVolume 80; FadeTimeMs 0.

| Part | Instrument index | Media | Beat | Volume | Pitch | Q | I / C / Loop | Grid | Oval | Influence |
|---|---|---:|---|---|---|---|---|---|---|---|
| Drone | SP_Drone_03_Index_22 | 4 | 20…28 | 40 | 0 | 0/1 | false / false / false | 47,48 | 100,100 | 72…79 |
| Echo | SP_FX_01_Index_22 | 9 | 5…12 | 20…25 | 0 | 0/1 | false / false / false | 49,48 | 100,100 | 73…80 |
| Echo_Rev | SP_Synth_Index_22 | 10 | 5…12 | 15 | 0 | 0/1 | false / false / false | 49,48 | 100,100 | 73…80 |
| Grain | SP_Drone_02_Index_22 | 8 | 16 | 25 | 0 | 1/4 | false / false / false | 51,52 | 100,100 | 73…83 |
| High | SP_Misc_HI_Index_22 | 60 | 5…8 | 30…45 | 0 | 0/1 | false / true / false | 49,92 | 100,37 | 98…59 |
| Texture | SP_Drone_01_Index_22 | 35 | 6…16 | 40 | 0 | 0/1 | false / false / false | 49,48 | 100,100 | 73…80 |

### H: Map_Index_01

BPM 60; Signature 4; Volume 60; InitialVolume 60; FadeTimeMs 0.

| Part | Instrument index | Media | Beat | Volume | Pitch | Q | I / C / Loop | Grid | Oval | Influence |
|---|---|---:|---|---|---|---|---|---|---|---|
| CentreChord_01 | MAP_CentreChord_01_Index_01 | 1 | 4…12 | 60 | 0 | 0/1 | false / true / true | 49,80 | 43,31 | 64…100 |
| CentreChord_02 | MAP_CentreChord_02_Index_01 | 1 | 4…12 | 70 | 0 | 0/1 | false / true / true | 49,89 | 61,43 | 25…69 |
| Drone_Noise_Fr | MAP_DroneNoise_01_Index_01 | 1 | 4…12 | 40 | 0 | 0/1 | false / true / true | 48,20 | 100,66 | 43…75 |
| Drone_Noise_Rr | MAP_DroneNoise_02_Index_01 | 1 | 4…12 | 60 | 0 | 0/1 | false / true / true | 49,18 | 100,70 | 39…69 |
| Drone_Tone_01 | MAP_DroneTone_01_Index_01 | 1 | 4…12 | 80 | 0 | 0/1 | false / true / true | 50,23 | 100,56 | 41…69 |
| Piano | MAP_Piano_Index_01 | 10 | 20…30 | 100 | 0 | 0/1 | false / true / true | 50,56 | 92,56 | 43…66 |
| Singles_01 | MAP_Singles_01_Index_01 | 11 | 10…15 | 100 | 0 | 0/1 | false / true / true | 50,51 | 70,40 | 63…94 |
| Singles_02 | MAP_Singles_02_Index_01 | 10 | 12…18 | 100 | 0 | 0/1 | false / true / true | 48,54 | 80,52 | 51…80 |
| Zone01 | MAP_Zone02_Index_01 | 1 | 4…12 | 90 | 0 | 0/1 | false / true / true | 1,53 | 49,27 | 48…89 |
| Zone02 | MAP_Zone02_Singles_Index_01 | 11 | 4…12 | 90 | 0 | 0/1 | false / true / false | 95,53 | 40,30 | 53…100 |


### 18.1 Complete instrument-name vocabulary

These are the 65 names from the retained `pulse.xml`, grouped by prefix for navigation. A name’s presence is an authoring vocabulary entry, not proof every index is populated or every instrument is currently referenced. `MAP_Zone01` is the export absent from the populated-chain audit.

**MAP (11):** `MAP_CentreChord_01`, `MAP_CentreChord_02`, `MAP_DroneNoise_01`, `MAP_DroneNoise_02`, `MAP_DroneTone_01`, `MAP_Piano`, `MAP_Singles_01`, `MAP_Singles_02`, `MAP_Zone01`, `MAP_Zone02`, `MAP_Zone02_Singles`.

**PL (23):** `Pl_Bass`, `PL_Cello`, `PL_Drone_01`, `PL_Drone_02`, `PL_FX_01`, `PL_FX_02`, `PL_FX_03`, `PL_GuitarDrone`, `PL_GuitarFast`, `PL_Guitar_01`, `PL_Guitar_02`, `PL_Guitar_03`, `PL_Guitar_04`, `PL_HighCello`, `PL_HighSynth`, `PL_Melody_HI`, `PL_Melody`, `PL_MusicBox`, `PL_Piano`, `PL_Strings`, `PL_Synth`, `PL_Vocal`, `PL_Vox`.

**SP (17):** `SP_Arp_HI`, `SP_Bass`, `SP_Chords`, `SP_Drone_01`, `SP_Drone_02`, `SP_Drone_03`, `SP_FX_01`, `SP_Guitar`, `SP_Harp`, `SP_LowAtmos`, `SP_Melody_HI`, `SP_Melody`, `SP_Misc_HI`, `SP_SynthHigh`, `SP_SynthInterference`, `SP_SynthPads`, `SP_Synth`.

**WT (14):** `WT_Arp`, `WT_Bass`, `WT_Drone_02`, `WT_Drone`, `WT_Drums`, `WT_FX_01`, `WT_Guitars_02`, `WT_Guitar`, `WT_Melody`, `WT_Noise`, `WT_OneShots`, `WT_Organ`, `WT_Pads`, `WT_Synth`.


The record is now ready to support brainstorming: the successful sound, the recoverable rules, the deliberate composition choices and the missing specification remain separately identifiable.
