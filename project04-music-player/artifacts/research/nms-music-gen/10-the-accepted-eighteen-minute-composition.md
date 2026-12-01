## 10. The accepted eighteen-minute composition

### 10.1 Deliverables and route

[Listen to MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/journey-18min.mp3), [lossless WAV](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/journey-18min.wav), [listening guide](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/listen.html), [global event JSON](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/event-timeline.json), [global event TSV](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/event-timeline.tsv), [path TSV](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/path-timeline.tsv), [route JSON](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/route.json).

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

[Validation](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/derived/validation.json), [Pulse checks](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/raw/pulse-checks.json), [source provenance](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/raw/decoded-source-provenance.json), [code/environment provenance](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/raw/render-provenance.json).

### 10.5 Listening outcome and attempt accounting

Duncan called the eighteen-minute composition “absolutely perfect,” reporting his current position as 17:33. The successful listening journey is accepted through that reported assessment. The remaining final 27s were not separately described in that message. [Recorded assessment](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/listening-assessment.md).

Run0012 was the first attempt at this same composition. It failed **before rendering** because D’s TXTP lookup incorrectly pointed at run0004 instead of the original run0002 descriptions. Its code and traceback remain retained. Run0013 corrected that reference and completed. A later bookkeeping-only finalizer initially omitted an `import re`; the corrected artifact check did not rerender or alter the audio. These errors are part of the provenance, not alternative listening versions.
