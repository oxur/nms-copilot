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
