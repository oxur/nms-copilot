## 3. The system we found

The music is not one fixed soundtrack recording or a single algorithm that synthesizes every sound. In the inspected paths, Pulse schedules authored instruments whose notes refer to Wwise events; those events select or loop recordings. Our experimental renderer then turns the resulting choices into stereo audio.

```mermaid
flowchart TD
  A["Game context and initial state — partly unresolved"] --> B["Pulse soundscape type and index"]
  B --> C["Scene beat clock, generators and shared Pulse RNG"]
  P["2D Pulse control point"] --> C
  C --> D["Matching instrument index and note event"]
  D --> E["Wwise event/container graph"]
  E --> F["WEM recordings, loops and playback rules"]
  F --> G["Voices, gains, routing and effects"]
  G --> H["Audible music"]
```

There are two useful reproducibility boundaries: **Pulse event generation** and **downstream recording selection/playback**. We recovered the former much more deeply than the latter. The same Pulse state can schedule the same calls while a different Wwise random state chooses different media.

The proposed album/day navigator is a further layer above this chain. It decides how to travel among musical states; it is not something we have recovered from HG’s code.

Terminology used throughout:

| Term | Meaning |
|---|---|
| Soundscape type/context | Map, Planet, Space, Wanted or AmbientMode |
| Family | Convenient research term for one populated soundscape index, such as Planet_Index_22 |
| Index/variant | An authored ordinal within a context and its corresponding instrument indexes |
| Generator/part | One scheduler entry referring to an instrument and supplying timing, volume and geometry |
| Instrument note | Pulse-side event reference, not necessarily a single musical pitch or WEM |
| Event | Wwise entry point; may resolve through containers to many recordings |
| WEM/media | Encoded recording asset |
| Voice | A created playback instance; may overlap earlier instances of the same generator |
| Pulse seed | Our chosen initial 64-bit Pulse RNG state; not a recovered planet/world seed |
| Control point | Normalized x/y position in the authored Pulse influence field |
| Event timeline | Record of generation/playback decisions, not merely a list of completed audio files |
