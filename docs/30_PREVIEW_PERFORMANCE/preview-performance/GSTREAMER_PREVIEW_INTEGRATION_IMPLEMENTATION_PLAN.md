# GStreamer Preview Integration — Implementation Plan

## What we are trying to do

Octavius Studio already has a complete editor: timeline, source and program
monitors, effects, keyframes, audio, GPU rendering, ORPV preview transport and
project recovery. Its only remaining weakness is preview playback performance.

`Playback_EXP` demonstrated that a GStreamer-based decode/pacing architecture
plays the same media substantially more smoothly than the older FFmpeg pipe.
This project brings that **decoding mechanism** into Octavius without changing
anything the user sees or does.

The integration boundary is the existing `FrameProvider` trait
(`rust/export/crates/decoder/src/types.rs:644-804`). Everything above it —
playback controller, AudioSession clock, editor UI, GPU executor, `PreviewRing`,
generation/cancellation/deadline safeguards and ORPV — stays exactly as it is.

## Approved architecture

```
Existing playback controller + AudioSession clock          UNCHANGED
  -> FrameProvider                                         SEAM
       -> GStreamerVideoProvider (new, gated)              NEW
            -> <= 2 independent GstWindow pipelines         NEW
                 (one per consumer key {src}\u{1}{clip_id})
  -> existing GPU executor -> PreviewRing -> delivery      UNCHANGED
  -> existing ORPV -> existing WebGPU canvas / editor       UNCHANGED
```

- Source monitor stays on its existing `HTMLMediaElement` implementation; it
  never enters this seam.
- Timeline/program monitor adopts GStreamer only when
  `OCTAVIUS_VIDEO_DECODER=gstreamer`. **FFmpeg remains the default.**
- No new playback controller, renderer, preview transport or UI.
- FFmpeg stays for export, audio, stills, waveforms, captions, clipping and
  fallback.
- `Playback_EXP` is untouched reference material.

## Final technical corrections (incorporated)

### 1. Memory estimate — corrected

A worst-case 1920x1920 dense RGBA frame is
`1920 * 1920 * 4 = 14,745,600` bytes = **14.06 MiB**, not 16.6 MB.

Accounting is computed from **negotiated frame dimensions** (the caps actually
agreed on each pipeline), not from a constant. At edge `E` with negotiated
`w x h`:

```
frame_bytes     = w * h * 4
rust_queue      = 8 * frame_bytes                 per window
appsink_queue   = 2 * frame_bytes                 per window  (explicit max-buffers)
conversion      = frame_bytes (scratch)          per window
decoder_surface = codec-dependent, measured      per window
total_active    = sum over active windows + transient recreation allocations
```

Worst case (square 1920x1920, 2 windows), excluding codec surfaces and
transients: `2 * (8 + 2 + 1) * 14,745,600 = 324,803,200` bytes ≈ **309.8 MiB**.
A typical 16:9 1920x1080 frame is `8,294,400` bytes (7.91 MiB), giving
≈ 182.7 MiB for two windows before surfaces and transients.

All allocations are admitted through the existing `SubsystemMemory` budget
(`rust/export/crates/protocol/src/resource_pressure.rs`, ceilings 512/768 MiB).
`request_memory_admission` must cover pipelines, codec threads/surfaces,
appsink buffers, Rust queues, conversion scratch and recreation temporaries —
not merely reuse the `DecoderMemo` label.

### 2. Timestamp conversion — corrected

Use **GStreamer's real segment API**, not an approximate manual rate formula:

```
source_ms = segment.to_stream_time(pts) / 1_000_000.0
```

`gstreamer::Segment::to_stream_time` (`gstreamer-0.25.4/src/segment.rs:429`)
calls `gst_segment_to_stream_time` directly, so segment start/time after a seek
and the playback rate are handled by GStreamer itself.

STREAM_START carries a **stream ID**, not a media timestamp origin. There is no
separately subtracted origin. Segment-to-stream-time already yields the media
timeline position; subtracting an origin again would double-shift frames.
Normalization therefore rests entirely on the segment conversion plus the
Octavius source-ms contract (`WindowsVideoProvider` tolerance ±0.5 frame,
`shared_covers` bounds, `clamp_target`, dead-tail floor), all of which operate
in that same source-ms domain.

Rules:
- Invalid PTS (`NONE` / outside segment) -> no usable frame; mark `synthetic`,
  never advance an accumulator.
- No quantisation to a constant-FPS grid; publish exact `f64 source_ms`.
- `frame_index = -1` when unknown (never fps-derived) per
  `perf_decoder_attribution.rs:40-41`; precision stays
  `PtsPrecision::RoundedMsOrSynthetic`.
- VFR tolerance is `max(0.5 * fd, observed_max_frame_interval / 2)` with a
  documented cap so it cannot grow without bound.
- Epochs: `window_epoch` per pipeline creation/seek, `segment_epoch` per
  NEW_SEGMENT; FLUSH_START drops queued frames, FLUSH_STOP clears partial
  state, frames from a stale epoch are rejected in the peek.
- Same media frame maps to the same `source_ms` across seeks and pipeline
  recreation.

### 3. Bounded appsink + EOS/shutdown — verified requirement

Every appsink: `sync=false`, `async=false`, `emit-signals=false`, explicit
`max-buffers=2`, pull mode with bounded `pull_sample` timeout. When the Rust
queue (cap 8) is full the reader parks; appsink then fills its 2 slots and
blocks the streaming thread — backpressure is bounded and non-dropping.
Shutdown/EOS sets a flag, unblocks `pull_sample` (timeout + flush/EOS) and
joins the reader; no reader can wait indefinitely.

### 4. Seek coalescing

One bounded pending-seek slot per window; last valid target wins. Reuse a
window that already covers the request instead of recreating; recreate only on
a genuine reposition, bumping `window_epoch` then. Superseded requests cannot
overwrite newer ones, and consumer positions stay independent.

## Execution checklist

1. Build/config: `rust/export/Cargo.toml`, `decoder/Cargo.toml`, `.cargo/config.toml`,
   `apps/desktop/src-tauri/build.rs`, then `cargo check -p ner-decoder`.
2. New `decoder/src/gstreamer_provider.rs` (provider, windows, pipeline, worker,
   reader, envelope, segments, teardown, diagnostics); `decoder/src/lib.rs`.
3. `media_providers/slots.rs` gate (default `ffmpeg`); `app.rs` init + plugin env.
4. Packaging/docs: `tauri.conf.json`, `build-release.ps1`, `Product.wxs`, only
   lockfiles whose graphs change, release + preview-performance docs.
5. Targeted tests: new `gstreamer_provider_test.rs`, extend `streaming_test.rs`
   and `slot_tests.rs`; runtime gate on the 663 s clip with allocation diag.
6. Rollout: keep `ffmpeg` default until runtime tests pass; never remove FFmpeg.

## Acceptance

Functional/visual parity with defined pixel tolerance (geometry, PTS, identity
and generation exact; pixels within documented tolerance, byte-identical output
not required). No UI changes, no user-facing feature reductions, no controller
or audio replacement, no GPU/preview-delivery changes. Smooth playback is
claimed only after measured runtime results, never from compilation alone.

## Implementation status (this session)

### Implemented
- `rust/export/Cargo.toml`, `decoder/Cargo.toml`: gstreamer 0.25 workspace deps.
- `.cargo/config.toml`: SDK env for build scripts (non-overriding defaults).
- `apps/desktop/src-tauri/build.rs`: non-fatal `verify_gstreamer_runtime()`.
- `decoder/src/gstreamer_provider.rs`: provider, one pipeline per consumer
  (max 2), bounded appsink (`max-buffers=2`, `sync=false`, `async=false`, pull
  mode), 8-frame per-window Rust queue with park-on-full, row-stride RGBA copy
  into pooled dense buffers, `gst_segment_to_stream_time` (TIME segments only,
  no origin subtraction), seek coalescing, window/segment epochs, cancellation,
  typed diagnostics, FFmpeg still delegation, owner-only teardown, decoder
  element logging.
- `decoder/src/lib.rs`, `media_providers/slots.rs`, `app.rs`: registration,
  `OCTAVIUS_VIDEO_DECODER=gstreamer|gst` gate (FFmpeg default, fail-closed
  fallback), one-time init when opted in.
- Packaging: `tauri.conf.json` resource entry, `build-release.ps1` staging,
  `Product.wxs` note, `gstreamer-runtime/README.txt`.
- Tests: new `decoder/tests/gstreamer_provider_test.rs` (5 opt-in runtime
  tests). No changes to the existing FFmpeg oracle tests; the new file covers
  the GStreamer variants so `streaming_test.rs` stays untouched.

### Verification actually run
- `cargo check -p ner-decoder` (from `rust/export`): 0 errors, 0 warnings.
- `cargo check --lib` (Tauri shell, `LIBCLANG_PATH` set): exit 0; build script
  reported "GStreamer SDK present ... core + preview plugins verified".
- `cargo test -p ner-decoder --test gstreamer_provider_test` with GStreamer SDK
  on PATH: **5 passed / 0 failed** (2.0 s clip, 320x240, 30 fps):
  - blocking first frame maps to source 0 ms (no double origin subtraction);
  - live peek returns dense RGBA (320*240*4) with real PTS near 500 ms;
  - two consumers at 1500 ms and 250 ms keep independent positions and
    report `live_windows=2`, `buffer_capacity=16`;
  - shutdown bounded;
  - 2-second sustained run: delivered 60 frames in 2000 ms (30 fps),
    pushed=60, consumed=60, buffer depth 0/8, high-watermark 3,
    dropped_stale=0, capacity deferrals=0, restarts=1.

### Failures and limitations observed during implementation
- Initial seek (`KEY_UNIT` only) snapped to a keyframe 266 ms early and the
  widened VFR tolerance accepted it; fixed with `ACCURATE` seek and a 2-frame
  tolerance cap. Re-tested: two-consumer timestamps correct.
- A native `STATUS_ACCESS_VIOLATION` occurred once during the two-consumer
  teardown when the test panicked on the earlier assertion. Disconnecting the
  `pad-added` handler before `State::Null` and fixing the seek removed the
  crash in repeated runs; this remains the documented in-process plugin risk.
- GStreamer emits one `gst_segment_clip: assertion 'segment->format == format'`
  CRITICAL during the two-consumer test. TIME-format guard prevents our code
  from calling `to_stream_time` on a non-TIME segment; the warning appears to
  originate inside GStreamer's seek path. No crash or wrong frame resulted.
- Hardware decode was not proven by these tests: the clip is 320x240 and the
  selected decoder is logged at runtime through `tracing::info!` (the test
  harness has no subscriber, so no decoder name was captured). A real-editor
  run with a tracing subscriber is required to record D3D11VA vs `avdec_*`
  and CPU/GPU utilisation.
- The 663-second clip, full editor runtime, ORPV presentation and A/V drift
  were **not** exercised here. No smooth-playback claim is made.

### Remaining work before production approval
- Clean-machine packaging validation of the staged GStreamer tree.
- Runtime tracing capture: selected decoder, negotiated caps, CPU/GPU load.
- Full editor runtime test with `OCTAVIUS_VIDEO_DECODER=gstreamer`: source and
  program monitors, scrubbing, quality changes, 663 s clip, drift and memory.
- Explicit acceptance decision on in-process GStreamer vs a supervised helper
  process.
