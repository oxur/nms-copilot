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

The 30-second Map example used point (0.5,0.5) and seed 108. Nine initial loop calls plus 29 ordinary ticks yielded 14 Pulse voice calls; 13 audible segments used ten decoded clips. Zero-gain calls stayed in the trace without unnecessary decoding. The source pool was larger than what was heard. [Run0007 report](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0007/report.md).

Map’s spatial parts include CentreChord_01, CentreChord_02, front/rear noise drones, a tone drone, Piano, Singles_01, Singles_02, Zone01 and Zone02. The generator named Zone01 actually refers to `MAP_Zone02_Index_01`; trust the retained reference, not a guessed name match.

### 8.4 AmbientMode does not supply another scored family here

All 30 exported AmbientMode indexes have empty EventGenerators. We followed the named persistent-bank events rather than substituting a quiet Planet or Space family. `MUS_AMBIENT_MODE` (3946584727) and `MUS_AMBIENT_MODE_STOP` (2955514930) are both Play actions targeting sound node 486709093, with source instance 985777974 and Wwise Silence plugin ID `0x00650002`, under `XX_TestBed/Silence`.

wwiser emitted `?.plugin-silence #B 1.0 #i` and identified the second event as a duplicate. The XML’s `Custom` plugin list category did not mean a custom music synthesizer. No musical media was referenced in those inspected routes, so no misleading thirty-second substitute was rendered. This does not establish that all in-game ambience is absent or rule out other game-logic routes. [Run0008 evidence](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0008/report.md).

### 8.5 Audio differences still present

The prototypes retain native stereo recordings and convert selected assets to the common 48 kHz stereo mix format. They preserve ordinary tails, use small 5 ms attacks where stated, and apply explicit end fades. Map’s sampled LR parameter is approximated as stereo balance. Front/rear routing is omitted. Wwise RTPC curves, object interpolation, bus routing, effects, voice virtualization, full container state and pitch processing remain incomplete.

Thus the answer to “Did Wwise use these seeds to build the recordings?” is: **the recordings were assembled by our scheduler/capture and renderer**, informed by Pulse XML, recovered code and parsed Wwise graphs. Our selected Pulse state drives recovered scheduling. A separately seeded picker chooses recordings. vgmstream decodes; wwiser describes banks; neither tool supplied the day-scale musical journey.
