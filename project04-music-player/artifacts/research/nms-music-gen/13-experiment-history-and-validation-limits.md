## 13. Experiment history and validation limits

| Run | Work and result | Important interpretation |
|---|---|---|
| [0001](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0001/report.md) | Archive/tool commissioning; init plus five Planet_01 banks; 63 WEM; guitar decoded and listened to | Establishes extraction/mapping/decoder viability |
| [0002](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0002/report.md) | All 364 populated chains audited; 120s Planet_02 seed6502, 42 events, 36 clips, max5 voices | User liked it; scheduler/bar rounding and next-trigger cutoffs were still approximations |
| [0003](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/report.md) | Named ARM64 recovery, isolated timing/voice comparisons | First executable-backed scheduler model; boundaries explicitly stubbed |
| [0004](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0004/report.md) | Recovered 120s Planet_02 seed6502: 46 events, 37 clips, max8 voices, 13 preserved tails | First onset1s versus prior12s; exact prototype-order ensemble comparison |
| [0005](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0005/report.md) | 30s Planet_02 seed108: 12 events, 12 clips, max6 | Demonstrated meaningful variation within the same palette |
| [0006](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0006/report.md) | 30s Planet_17 seed108: 13 events, 13 clips, max6; pool181 assets | Duncan, with 2,000+ hours since2024, explicitly accepted the Planet listening result |
| [0007](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0007/report.md) | 30s Map centre seed108; loop/frame branch and geometry | 14 Pulse calls, 13 rendered segments, ten selected clips |
| [0008](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0008/report.md) | AmbientMode audio-route investigation | Empty Pulse indexes and named Wwise Silence routes; no musical render |
| [0009](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0009/report.md) | Eight-minute Planet_17 spatial departure/return | Accepted listening experiment; dynamic attenuation and skip/draw interaction exercised |
| [0010](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0010/report.md) | All-family metadata map, eight-excerpt pilot, feedback rounds and first two approved handoffs | Human judgments differ from several automated rankings |
| [0011](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0011/report.md) | Four remaining directed handoff auditions | All approved; six-edge two-way chain established |
| [0012](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0012/run.md) | First 18min composition attempt | Failed before render due to TXTP source lookup; retained, no usable audio |
| [0013](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/report.md) | Corrected 18min journey with new evolving material and six approved crossings | Technical checks passed; Duncan’s latest assessment accepts the experience at17:33 |

### 13.1 What the scheduler checks actually covered

Run0003 compared 150 synthetic timing cases over 128 beats each and 364 shipped generator configurations over 256 beats each: **112,384 beat updates, zero model/state/trigger mismatches**. It included signatures 3/4/5/7 and actual loop flags. Eighteen synthetic voice cases checked multiplicity and passed stagger/pitch arguments.

Timing tests fixed distance to one and stubbed downstream generation, deliberately excluding its random draws. Voice-boundary tests stubbed event-property/audio-create boundaries. The raw final result’s first limitation string still describes the original 4/4 non-looping synthetic suite; the derived summary clarifies the broader shipped-data suite without rewriting raw observations. [Validation summary](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/derived/validation-summary.json), [raw final comparison](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0003/raw/emulation-results-v2.json).

Run0004 then compared the full five-part prototype-order ensemble, including generation draws, over 119 ticks and 46 voices, with distance fixed to one and AudioEventCreate stubbed. Same seed regenerated the same schedule; seed6503 changed it. PCM was not rendered twice. Later Map and path runs executed the extracted distance function too. These comparisons support the function semantics under the harness, not the unresolved loaded-list ordering or live game lifecycle.

No experiment established a bit-identical audible match to a simultaneous game capture. No live process attach/injection, game-file modification or save mutation was performed. Read-only Mach-O inspection and local synthetic execution were sufficient for the recovered core. The recorded entitlements made further investigation look plausible but did not prove debugger attachment would be permitted.

### 13.2 Research/tool failures retained

The collection also preserves failed or superseded work: an HTTPS fetch that failed certificate validation before a successful curl fetch; unavailable GDC caption retrieval; an LLVM disassembly attempt whose range filtering did not behave as intended before switching to bounded Capstone extraction; the missing-pip-module installation attempt; original and revised emulator results; run0012’s lookup failure; and run0013’s first bookkeeping-only finalization error. These explain the actual route taken and should not be erased as untidy files.
