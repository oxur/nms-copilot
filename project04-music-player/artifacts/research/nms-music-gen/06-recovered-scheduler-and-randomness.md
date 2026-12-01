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
