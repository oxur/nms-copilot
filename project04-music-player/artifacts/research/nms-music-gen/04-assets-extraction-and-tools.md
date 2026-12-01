## 4. Assets, extraction and tools

### 4.1 Installed game and archive layout

The inspected Mac installation is under:

```text
/Users/oubiwann/Library/Application Support/Steam/steamapps/common/No Man's Sky/
  No Man's Sky.app/Contents/
    MacOS/No Man's Sky
    Resources/GAMEDATA/MACOSBANKS/
      NMSARC.AudioBNK.pak
      NMSARC.Audio.pak
```

| Archive | Recorded bytes | Inventory |
|---|---:|---|
| NMSARC.AudioBNK.pak | 70,398,416 | 396 BNK files |
| NMSARC.Audio.pak | 2,657,876,912 | 28,635 entries: 470 XML, 396 TXT, 27,769 WEM |

These counts describe the inspected archives, not the whole current game across every platform. Archive headers identify **HGPAK**. Do not assume an older PSARC toolchain applies simply because the suffix is `.pak`.

Relevant entries include:

```text
music/pulse.xml
music/instrument/*.xml
music/soundscape/planet.xml
music/soundscape/space.xml
music/soundscape/wanted.xml
music/soundscape/map.xml
music/soundscape/ambientmode.xml
audio/mac/init.bnk
audio/mac/pulseinstrument_*.bnk
audio/mac/*.xml
audio/mac/*.txt
audio/mac/soundbanksinfo.xml
audio/mac/media/<numeric-media-id>.wem
```

Companion data provides readable event names, bank names, original source filenames and numeric media IDs. Original filenames contain Windows backslashes; extracted archive paths are normalized to lowercase in the retained workflows. Resolve actual retained paths rather than constructing case-sensitive names from display strings.

The first archive-name regex search found only a few obvious names, including “musicbox.” It was not a complete music census. The meaningful count came from following the exported Pulse references: **309 distinct referenced events/banks** across the populated chains.

Archive identities and the actual tool checkouts are recorded in [run0001 provenance](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0001/raw/provenance.json) and [archive summary](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0001/raw/archive-summary.json). The latter identity record includes archive paths, sizes, mtimes and header bytes; do not mistake it for a recorded full-archive SHA-256. Later runs retain hashes of extracted inputs and selected assets, and run0013 rechecks the recorded archive identity in [archive-identity-check.json](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0013/raw/archive-identity-check.json).

### 4.2 Tool roles and recorded identities

| Component | Role in this work | Recorded identity |
|---|---|---|
| HGPAKtool | Inventory and selectively unpack installed archives | Git `8f04bfa4b1d9785dbf545d39041932e687048332` |
| wwiser | Parse Wwise BNKs, resolve names and expose event/container playback descriptions as TXTP | v20260808; Git `24eb88f3b2a99d54c1062d8438a7bd04be88335d` |
| vgmstream-cli | Decode selected WEM/TXTP-supported game audio | r2168, reported Nov 28 2026 |
| Python | Analysis, capture harnesses, control paths and offline rendering | 3.11.2 |
| NumPy | Numeric analysis, chunked mixing and memory maps | 2.3.5 |
| Capstone | ARM64 disassembly | 5.0.6 |
| Unicorn | Execute selected original ARM64 functions in synthetic memory | 2.1.4 |
| FFmpeg / ffprobe | PCM conversion, loudness measurement, encoding and format checks | 7.1.1 in the recorded environment |
| lz4 / zstandard | Archive tooling dependencies | 4.4.5 / 0.25.0 |

Local tool paths:

```text
/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/tools/HGPAKtool
/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/tools/wwiser
/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/.venv/bin/python
/Users/oubiwann/Dropbox/bin/vgmstream-cli
/opt/homebrew/bin/ffmpeg
/opt/homebrew/bin/ffprobe
```

The recorded vgmstream executable SHA-256 is:

```text
288f885be503d492a66bf4b82393868332d0aa53b7a3baf801d1b61c8f75fa25
```

The working Python environment was managed through `uv`; it did not have the `pip` module. An early `pip` attempt failed and was replaced by `uv` installation. Do not interpret that retained error as a later experiment failure.

The user also opened wwiser’s UI on the extracted bank directory. Its complaint about missing `tools/wwiser/wwnames.db3` was about an optional external names database. The companion XML/TXT names loaded and decoding succeeded. The tool was not secretly running Wwise Authoring or a game audio engine.

### 4.3 Extraction and decoding strategy

The working extraction interface was `HGPAKFile(path, platform="mac").unpack(destination, filters=[...])`. Inspect the checked-out implementation and prior scripts before expanding the filter set. We extracted bounded banks/companions and selected recordings; there was no need to decode all 27,769 WEM files.

The practical mapping chain is:

```text
soundscape index
 -> generator.Instrument
 -> same ordinal InstrumentIndex
 -> InstrumentNote.EventName
 -> Wwise Play event and numeric event ID
 -> bank graph / containers
 -> numeric media IDs
 -> archive media paths and original names
 -> selected WEM bytes
 -> decoded WAV and derived PCM
```

The original guitar commissioning decoded a 26.835-second, 48 kHz stereo preview. Duncan verified it in the app and with `afplay`. Later decodes used vgmstream with `-i` to ignore source looping for one-shot PCM preparation; Map looping was reconstructed separately under the stated approximation. Some scripts also use `-W 4` before FFmpeg converts to 48 kHz stereo f32. Preserve the exact command from the corresponding decode log instead of assuming every run used identical flags.

Checksums exist at several boundaries: WEM input, decoded WAV, raw PCM, code and final audio. Reuse a cache entry only when its identity matches, not because its filename happens to match a numeric media ID.

### 4.4 soundlog versus vgmstream

The user suggested Rust’s `soundlog` and its `VgmStream`. The inspected `soundlog` documentation describes **retro sound-chip register-write logs**, including VGM parsing and MDX conversion. Its stream yields timed commands, rather than decoding the Wwise WEM recordings used here. The inspected latest documentation reported version 0.15.0. It is not the Rust version of the similarly named **vgmstream** decoder. Its bounded command-stream design can be an architectural reference, but it does not supply this project’s missing Wwise/Pulse playback layer. [soundlog documentation](https://docs.rs/soundlog/latest/soundlog/).

The specific `VgmStream` deep link supplied by the user failed on the final retrieval; the crate-level documentation was available and supports that distinction. We did not test the crate in the lab.
