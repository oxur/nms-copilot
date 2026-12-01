## 14. Reconstruction and preservation

### 14.1 Evidence navigation

The lab root is `/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab`. Its chronological entry points are [README](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/README.md), [run index](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/README.md), [listening log](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/LISTENING.md) and [current listening map](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/LISTENING-MAP.md).

| Need | Exact retained source |
|---|---|
| Original environment/tool/archive identities | [run0001 provenance](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0001/raw/provenance.json) |
| Complete resource alignment | [364-chain audit](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0002/derived/index-audit.json) |
| Exported scene/generator data, candidates and pair scores | [metadata-map.json](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/metadata-map.json) |
| Executable identity and section mapping | [binary provenance](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/raw/binary-provenance.json), [sections](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/raw/macho-sections.json) |
| Selected functions and code hashes | [disassembly index](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/raw/disassembly-index.json) |
| Readable assembly | [derived disassembly](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/derived/disassembly) |
| General timing model and media picker | [pulse.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0004/code/pulse.py) |
| Original-model versus compiled ensemble | [check_machine.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0004/code/check_machine.py), [machine check](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0004/raw/machine-check.json) |
| Continuous/onset-latched spatial example | [run0009](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0009/report.md) |
| Feature extraction and metadata formulas | [analyse.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/code/analyse.py), [metadata.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/code/metadata.py) |
| Approved directed edges and source identities | [listening-map.json](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/listening-map.json) |
| Exact long-journey composition | [route.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/code/route.py), [route JSON](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/route.json) |
| Compiled-call capture and geometry | [capture.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/code/capture.py), [landscape.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/code/landscape.py) |
| Decode, mix, balance and output policy | [render.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/code/render.py) |
| Selected media and cache provenance | [decoded sources](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/raw/decoded-source-provenance.json), [extraction](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/raw/extraction.json) |
| Source calls versus final event pieces | [family timelines](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/family-event-timelines.json), [global timeline](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/event-timeline.json) |
| Final technical checks | [validation](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/validation.json), [artifact checks](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/artifact-checks.json) |
| Latest listening acceptance | [run0013 assessment](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/listening-assessment.md) |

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
