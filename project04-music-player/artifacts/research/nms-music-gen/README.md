# No Man’s Sky generative music: research handoff for the nms-copilot player

**Research cut-off:** 30 November 2026, America/Chicago. Some retained records have 1 December UTC timestamps because the session continued into that UTC date.

**Prepared for:** Duncan and the future nms-copilot music feature, by Sofie. **Document status:** detailed research synthesis and implementation reference; no Rust audio player has been implemented or selected by this document.

**Canonical location:** `/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/NMS-MUSIC-RESEARCH-HANDOFF.md`.

**Outcome:** the musical proof of concept succeeded. Duncan accepted the Planet previews, the eight-minute within-family journey, six directed crossfades, and the new eighteen-minute outward-and-return composition. His latest report calls the composition “absolutely perfect” while listening at **17:33 of 18:00**. That is strong acceptance of the demonstrated experience; it does not manufacture an explicit review of the remaining 27 seconds. The complete audio and event timeline are retained.

The research recovered a substantial, executable-tested core of Hello Games’ **Pulse scheduler**, its instrument/index relationships, and its two-dimensional layer attenuation. It also established a practical way to resolve, decode and mix the game’s recordings, including Map’s looping layers. The long listening example uses recovered rules together with disclosed playback and composition choices. The remaining uncertainties are sufficiently specific to investigate or make deliberate design decisions about.

## Contents

1. [How to read the evidence](01-how-to-read-the-evidence.md)
2. [What we are trying to build](02-what-we-are-trying-to-build.md)
3. [The system we found](03-the-system-we-found.md)
4. [Assets, extraction and tools](04-assets-extraction-and-tools.md)
5. [Pulse data and inventory](05-pulse-data-and-inventory.md)
6. [Recovered scheduler and randomness](06-recovered-scheduler-and-randomness.md)
7. [The authored spatial music field](07-the-authored-spatial-music-field.md)
8. [Wwise playback and the approximation boundary](08-wwise-playback-and-the-approximation-boundary.md)
9. [Similarity research and the approved listening map](09-similarity-research-and-the-approved-listening-map.md)
10. [The accepted eighteen-minute composition](10-the-accepted-eighteen-minute-composition.md)
11. [What filesystem streaming means for Rust](11-what-filesystem-streaming-means-for-rust.md)
12. [Missing specification and unresolved questions](12-missing-specification-and-unresolved-questions.md)
13. [Experiment history and validation limits](13-experiment-history-and-validation-limits.md)
14. [Reconstruction and preservation](14-reconstruction-and-preservation.md)
15. [Binary reference and field offsets](15-binary-reference-and-field-offsets.md)
16. [Public references and their limits](16-public-references-and-their-limits.md)
17. [Complete populated-family census](17-complete-populated-family-census.md)
18. [The four demonstrated route families](18-the-four-demonstrated-route-families.md)
