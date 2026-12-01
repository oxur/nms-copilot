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

The same numeric suffix belongs together within an authored family: scene ordinal `i` selects instrument index ordinal `i`. Static inspection agrees with the complete resource audit, which found no unresolved populated chains. Preparation first links the instrument by name, then compiled generation uses the scene ordinal and a `0x320` instrument-index stride. This is stronger evidence than filename resemblance alone. [Index audit](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0002/derived/index-audit.json).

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
