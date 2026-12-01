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

It sampled nine spatial gain profiles per family and proposed up to three representative regions. Source-label normalization was heuristic; examples include `monlith`→`monolith`, `daska`→`dashka`, and ASIM-related aliases in [metadata.py](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/code/metadata.py). These names are useful clues, not independently verified composition credits.

The two-dimensional display uses classical MDS of `1 - score`. It can distort neighborhoods. The exact pair table and ranked neighbor lists are the authoritative output of that model, not distances measured off the plotted picture. The weights were not learned from a large set of human labels and scores are not probabilities of transition success. [Metadata map and pair data](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/metadata-map.json), [interactive display](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/map.html).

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

The four new pilot captures yielded C:11, E:36, F:42 and G:18 Pulse calls. G included a continuously playing drum loop. Selected new media, not the entire candidate library, was decoded. [Sampler key](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/sampler-key.md), [sampler](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/sampler.html).

### 9.3 Acoustic descriptors and their limitations

The analysis used 12 kHz mono analysis audio, Hann windows of 4096 samples, hop 1024, and excluded near-silent frames. It measured magnitude-weighted spectral centroid, 85% magnitude rolloff, power-spectrum flatness over 30–5500 Hz, low-power share below 200 Hz and high-power share at/above 3000 Hz, normalized positive spectral flux, RMS 90th-minus-10th percentile spread, stereo correlation, and a simple twelve-bin pitch-class power fold over 55–5000 Hz.

That pitch-class fold was a **chroma proxy**, not a validated key detector or the full librosa chroma pipeline. Basic checks found a 1000 Hz tone’s centroid near 999.945 Hz, an A440 peak in pitch class 9, higher flatness for noise than a tone, and greater flux for pulsed than steady material. These checks validate useful descriptor behavior, not perceptual ground truth.

Spectral and temporal components were median/IQR-scaled over these eight examples only. The combined distance used 0.45 spectral, 0.25 temporal, 0.25 chroma cosine and 0.05 stereo difference; `exp(-distance)` turned it into a heuristic similarity score. Small-sample scaling and limited descriptors make this an exploratory ranking.

The reel applied 0.15s edge fades and a constant gain per clip to a common -23 LUFS target, with measured error no larger than 0.01 LU and maximum true peak about -5.9 dBTP. It used no compressor. Eight 20s examples and seven 2s gaps total 174s (2:54). [Analysis code](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/code/analyse.py), [features](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/audio-features.json), [validation](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/derived/audio-validation.json).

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

These statements refer to demonstrated states, with their degree qualifiers intact. Similarity is not transitive; a close pair does not create a complete clique. Nor is resemblance the same as an approved transition. [Round01](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/feedback/round01/report.md), [round02](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/feedback/round02/report.md).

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
| D→E | Natural; successful first connection | [MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/feedback/round02/audio/D-to-E.mp3) |
| H→F | Natural; successful first connection | [MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/feedback/round02/audio/H-to-F.mp3) |
| E→D | Perfect; absolutely seamless | [MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0011/derived/audio/01-E-to-D.mp3) |
| F→H | Subtle contrast; definite keeper | [MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0011/derived/audio/02-F-to-H.mp3) |
| E→F | Same enthusiastic approval | [MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0011/derived/audio/03-E-to-F.mp3) |
| F→E | Explicitly included in approval of all four | [MP3](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0011/derived/audio/04-F-to-E.mp3) |

Each audition is 34 seconds, with the overlap from 14–20s. The four run0011 auditions plus three 2s gaps form a 142s reel. E→F’s WAV matches the earlier E→F pilot audition exactly. Approval records preserve source identity, excerpt, seeds, curve and hashes; the structured map is **revision 2**. [Current map](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/listening-map.json), [readable map](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/LISTENING-MAP.md), [first approvals](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/feedback/round03/report.md), [four further approvals](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0011/feedback/round01/report.md).

No direct D→H, D→F or E→H edge follows automatically. G is excluded from this ambient route. Earlier A→C and F→G auditions remain unrated; E→F is now approved. Reverse approval required listening rather than assumption, which is why the six directed records matter.

For normalized overlap progress u, the conceptual gains are `out=cos(pi*u/2)` and `in=sin(pi*u/2)`. Their squared gains sum to one. This is not a guarantee of constant perceived loudness or protection against coherent peaks. The examples were level-matched and listener-approved in context. Endpoint sample conventions are fixed in the retained code.
