# Saving generated music by song and album

Date: **2026-11-30**. Status: source research and proposed design; no files rendered or recorder implemented. This extends the [service design](README.md) following Duncan's request to save streams by song and album.

## Two useful recording products

Duncan asked for more detail before selecting between these export profiles. Preserve the distinction rather than silently select one:

| Profile | Song files | Album file |
|---|---|---|
| **Standalone songs plus composed album** | Each file contains one song's generated arrangement, with its own agreed opening/ending treatment and no neighboring song mixed into it | One continuous arrangement including the internal overlaps and fades |
| **Tracks partitioning the album mix** | Files are consecutive, nonoverlapping portions of the continuous album waveform; a track can contain a neighbor during a crossing | The continuous mix they reconstruct when concatenated in the declared order |

Example: a 3-minute A and a 4-minute B overlap for 10 seconds, making a 6:50 album. Standalone exports retain A and B as individual pieces. In a mix partition cut where B enters, A's track is 2:50 and B's is 4:00; the first ten seconds of B's file contain A fading out underneath B. Other boundary conventions are possible and need to be recorded. Standalone files do not concatenate to reconstruct the mixed album.

The architecture can support both profiles without changing the generator. This is a recording-tap and boundary choice. A preference for standalone songs would not imply the removal of mixed-album recording. Cross-album overlaps create the same question at album boundaries: decide whether an album export is an isolated composition or a partition of a longer live session.

## Recommended pipeline

Expose logical **song buses** before inter-song mixing and an **album/master composition bus** after the relevant transitions and musical gain processing. Keep generation decisions and identifiers common to both. Do not try to recover a clean song by unmixing the final stereo recording.

```text
song arrangements / voice mixes
  ├─ isolated-song tap → writer jobs for individual songs
  └─ transition/album composition
       ├─ continuous-album tap → writer job for the album
       └─ ready PCM → playback adapter → device
```

All writes and encoding run on a separate background worker fed by bounded queues. The callback never writes, allocates a new file buffer or waits for disk. Reuse already prepared PCM when possible. Buffer ownership and reference release remain outside the audio-facing path; a convenient `Arc` must not conceal a last-reference deallocation in the callback.

Separate **capturing a live session** from **rendering a finite export**. Live capture follows the accepted listening decisions and their exact timeline. Offline rendering may later produce a complete song/album using recorded decisions, checkpoints and assets without matching wall-clock speed. Storing a random seed alone is insufficient for replaying changes, voice tails and media-selection state.

For a live-mix recording, define the tap precisely: recommended initial meaning is engine-rate musical PCM after composition and its headroom policy, before output-device conversion and listening-volume control. It is not an acoustic recording of the speakers, and it need not include driver resampling, OS volume or device-specific effects. If listener-volume changes should be in the file, select a post-volume tap explicitly.

Pauses should ordinarily add no silent wall-time to music files. Underruns require a declared policy: continuous generated music without the output gap, or a device-timeline capture with equivalent silence. For an exact live-mix mode, writer input must be tied to the consumed/committed frame frontier, not every speculative buffer rendered ahead. Keep bounded pending blocks with frame identities and release them to the writer only through the selected frontier; trim/discard unplayed lookahead at stop. This is outside the callback. Standalone finite exports have their own declared song bounds instead of pretending they were heard end to end.

## Writer/library choices

**Hound 3.5.1** is a practical first WAV writer. It accepts interleaved samples and supports writing incrementally. Its generic writer requires `Write + Seek`; `create()` supplies buffering. Call `finalize()` explicitly and handle its result because drop-time finalization errors cannot be observed. `flush()` updates the header and can preserve a decoder-readable prefix, though that is not a promise of power-loss durability. [WavWriter documentation](https://docs.rs/hound/latest/hound/struct.WavWriter.html).

Propose 48 kHz stereo **32-bit float WAV** when that matches the engine's PCM representation; keep the rate/channel format explicit rather than force it on an incompatible source. Hound exposes sample format, bit depth, rate and channel fields. This choice avoids an additional integer quantization step in the initial writer; PCM16/24 exports require their own conversion, clipping and dither policy. Do not normalize each chunk or install automatic gain control as a recording side effect. [WAV specification fields](https://docs.rs/hound/latest/hound/struct.WavSpec.html).

Ordinary RIFF/WAV has a roughly 4 GiB size limit. At 48 kHz stereo, f32 uses 384,000 bytes/s: a 40–80 minute album is approximately 0.92–1.84 GB of PCM, while the RIFF limit is reached near 3h06m. PCM16 uses half as much and reaches that limit near 6h13m. These are arithmetic, not measured outputs; headers reduce the exact capacity. Detect the limit before corrupting a file. Use segmented files or a verified RF64/W64 writer for longer captures. FFmpeg documents RF64 policies; **this review does not establish RF64 support in Hound**. [FFmpeg WAV muxer/RF64](https://ffmpeg.org/ffmpeg-formats.html#wav-1).

For compressed archival, **FLAC** is a candidate extension. `flacenc` 0.5.1 documents custom inputs and integer sample examples, but this pass has not established bounded-memory incremental file emission, recorder throughput or a chosen integer conversion policy. Its example builds an encoded stream; do not infer that it is already a drop-in all-day streaming writer. An FFmpeg encoder process is another option, with explicit child lifecycle and error handling. Neither is an adopted dependency. [flacenc documentation](https://docs.rs/flacenc/latest/flacenc/).

Rodio's `Source::record()` is not the disk-recording solution: it consumes the source into a `SamplesBuffer`, and the documentation warns that an unbounded source can hang forever. Likewise, a decoder or playback crate is not automatically a streaming encoder. [Rodio record semantics](https://docs.rs/rodio/latest/rodio/source/trait.Source.html#method.record).

## Capture controls and failure behavior

Illustrative controls, pending the product choices above:

```text
music record start --songs --albums --directory PATH
music record status
music record stop
```

Define recording start at the next full song/album boundary by default, with an explicit partial-current option if useful. Starting recording halfway through cannot recover earlier samples unless they were retained or can be reconstructed from complete state. Similarly, `music save song` cannot honestly promise a complete past performance from a seed when the necessary decision history is missing.

Use stable session/album/song IDs, collision-safe output names and a small associated manifest: format, exact frame bounds, profile/tap, transition positions, partial/completed state, asset/behavior fingerprints and applicable settings/decision references. Do not overwrite an existing export silently. A skipped song or interrupted album is partial; it is not a successful full-length render.

Recorder queue saturation, disk exhaustion, permission loss and encoder failure must never block playback or quietly produce a file claimed to be complete. Recommended policy: mark the affected recording failed/partial, preserve the valid prefix where possible, report the fault, and continue listening. If recoverable audio is retained elsewhere, record that route explicitly rather than assume it. A bounded queue does not make sustained slow-disk lossless capture possible by itself.

Write to a partial name, check finalization, then publish the completed filename and manifest status. Checkpoint at whole-frame boundaries. `flush` and rename alone do not constitute a guaranteed crash-safe multi-file transaction; add file/directory synchronization and a recovery protocol if durable publication is required.

Stopping playback should silence promptly, stop generation, determine the final permitted capture frame, and finalize or explicitly fail the affected writers. `Stopping`/`Finalizing` may remain visible until cleanup completes. A successful service stop means its recording workers have ended as well; a blocked filesystem cannot be made safely cancellable by discarding a thread handle. Whether recording can continue without playback is a separate requested mode, not an assumption here.

## Verification to commission later

- Record deterministic fixture songs both separately and as an album; decode the files with an independent reader and compare frame counts/samples to the corresponding bus taps.
- For partitioned-mix exports, concatenate decoded tracks and compare to the continuous album waveform. For standalone exports, check isolation and the agreed individual fade/tail treatment instead.
- Exercise pause, mid-crossfade recording, late start, skip, config edits, stop and restart; prove the files include the intended bounds and no speculative future.
- Simulate queue saturation and failing disk writes; verify playback continues, partial state is visible and successful completion is never falsely reported.
- Test the chosen large-file policy without requiring hours of actual audio, then measure real multi-writer throughput during a separately budgeted playback trial.

These are proposed checks, not measured findings. Export profile, capture tap, inter-album boundary policy, initial format and exact partial-file behavior remain to be agreed with Duncan.
