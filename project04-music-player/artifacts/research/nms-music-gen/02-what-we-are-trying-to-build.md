## 2. What we are trying to build

### 2.1 The intended listening experience

Duncan wants to listen all day: **eight hours or longer without needing to change the music**. The reference experience is spending a day with several ambient albums by one artist—Erik Wøllo, Jeff Pearce, Azure State and similar listening—where identity remains recognizable while individual stretches differ.

The proposed music controller should balance floating continuity with departure, discovery and return. These are the user’s preferences and design hypotheses, not established psychological limits:

| Timescale or concern | Desired behavior |
|---|---|
| Whole day | Visit many or most suitable ambient territories; remain coherent and unattended |
| Album | Roughly 40–80 minutes of grouped music, with its own beginning, development and settling |
| Album opening | Low movement at first; allow 5–10 minutes to warm up |
| Song | Choose its intended duration at song start so later movement can be planned |
| Typical local residence | About 2–3 minutes in a planet/family/seed context before a meaningful variation becomes attractive |
| Warmed-up exploration | Seed or other changes may become possible after 20–30 seconds; this is an opportunity, not a compulsory reset timer |
| Song development | Increasing exploration toward roughly the two-thirds point |
| Song ending | Reduce the rate of change after roughly three quarters; settle toward a handoff |
| Next song | Could remain in the family with a changed state, or move to a perceptually adjacent family |
| Home | Periodically recover a familiar identity, rather than only accumulating novelty |
| Map | Potential clearing or centre, usually zero or one visits per album, very rarely two |

The suggested random walk has memory. Pressure for movement increases when audible territory has changed little for a long time. A substantial audible move relieves more pressure than a small one, and a recent large shift should suppress another immediate large shift. Reseeding alone is not evidence of audible distance: it can produce a familiar palette in another order.

Battle/Wanted material should be rare in the ambient experience. Occasional clusters of two or three higher-energy songs, possibly interleaved with ambient material, are acceptable. After a cluster, further battle material in that album should become unlikely. A cluster in the following album should be very unlikely, and even its individual battle-song probability should be reduced before recovering later. This is **not** a request to alternate ambient and battle songs regularly. Whole-day coverage must not force battle playback merely because a battle family remains unvisited.

There are no accepted numeric probability curves, song-length distribution, pressure equations or global controller yet. The eighteen-minute demonstration was a deliberately composed route, not an implementation of this stochastic album/day policy.

### 2.2 Two different maps

The useful emerging design has two spatial scales:

1. **Inside a family:** HG’s authored two-dimensional field controls the prominence of its layers. We recovered the attenuation equation.
2. **Between families:** a listener-informed graph relates musical territories and approved transitions. Its positions and edges are ours; the game did not supply the global similarity map.

A circular display could make the overall journey understandable. It should not imply that numeric index order is musical adjacency, that Map is equally close to everything, or that a two-dimensional projection preserves all relationships. “Home” can be the opening family and balance; it need not always mean Map.

### 2.3 Scope of this handoff

The eventual player should generate and stream from local files, retain inspectable event timelines, support long development and smooth transitions, and fit into nms-copilot. The current work provides research evidence and fixtures for that design. Backend choice, package boundaries, user interface, persistence format, realtime acceptance criteria and implementation sequencing belong to subsequent brainstorming and planning.
