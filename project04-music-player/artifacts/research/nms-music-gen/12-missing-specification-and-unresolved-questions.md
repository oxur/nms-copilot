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
