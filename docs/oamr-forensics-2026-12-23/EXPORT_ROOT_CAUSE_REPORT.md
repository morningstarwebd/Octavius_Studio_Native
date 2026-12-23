# Export Root-Cause Report

**Date:** 2026-12-23

---

## 1. Confirmed Export Failures & Bottlenecks

### 1.1 P0 Defect: Exports Above 1080p Fail Post-Mux Validation (`OFS-D-003`)
- **Observed:** `export_profile.exe` at `2560x1440` and `3840x2160` fails with:
  `mux failed: export validation failed: decoded 8294400 bytes, expected 14745600 for 2560x1440 RGBA (temp output removed, previous output preserved)`
- **Exact Source-Code Root Cause:**
  1. `run_export_job` (`runtime/src/pipeline.rs`) renders and muxes the video at the requested resolution (`2560x1440` or `3840x2160`).
  2. `validate_export_output` (`runtime/src/validate.rs:107-112`) probes the temp MP4 and confirms `probe.video_width == exp.width && probe.video_height == exp.height` (proving the encoded MP4 **is** 1440p/4K).
  3. `validate_export_output` then calls `decode_check_frame(path, exp)` (`validate.rs:160, 367-396`).
  4. `decode_check_frame` opens the file via `ner_decoder::AssetStore::new(parent).get_provider(&key)` (`validate.rs:369-372`), which constructs a `StreamingVideoProvider` using `preview_decode_config()` (`decoder/src/types.rs:109-125`: `max_edge: 1920`).
  5. `provider.dimensions()` returns the probed container size (`2560x1440`), passing line 376, while `provider.get_frame(t_ms)` scales the decoded frame down to `1920x1080` (`8,294,400` bytes).
  6. Line 387 compares `frame.data.len() == w * h * 4` (`8,294,400 != 14,745,600`) and **rejects and deletes a valid 1440p/4K export**.

### 1.2 P1 Bottleneck: Duplicate Audio Decoding in Export Pre-Pass (`ner-audio/src/lib.rs`)
- **Exact Source-Code Root Cause:**
  1. `run_export_job` calls `AudioMixer::render_audio_streaming` (`runtime/src/pipeline.rs:410`).
  2. `render_audio_streaming` (`audio/src/lib.rs:2278-2283`) constructs a `ClipVoice::new(...)` for every audio/video clip in `snapshot.clips`.
  3. `ClipVoice::new` (`audio/src/lib.rs:1337-1404`) opens `DryVoice::new(...)` and loops `dry.next_pair(mixer)` over **100% of every clip's samples** to compute `post_rate_len`, `peak_l`, `peak_r`, and `lufs` — **even when the clip has no `normalize` or `loudness-normalize` effect**, and even for video clips that have no audio stream (producing `audio_warnings` after probing).
  4. `ClipVoice::new` then discards that `DryVoice` and creates a **second** `DryVoice::new(...)` (`audio/src/lib.rs:1522-1531`) to decode and resample the exact same clip a second time during `gen_chunk`.
- **Impact:** 2× audio decode + resample CPU and disk I/O for every audible clip; on a 4-hour project (768 audio clips), all 768 clips are decoded twice.

### 1.3 P1 Bottleneck: Synchronous Per-Frame Export Loop & Cold Init
- **Synchronous Loop (`runtime/src/pipeline.rs:816-964`):** Frame `N` waits for `evaluate_indexed -> render_frame_timed (decode + upload + GPU + synchronous readback) -> frame_encode_write` sequentially before frame `N+1` starts. At 720p multilayer (`40.47 ms/f`), CPU↔GPU transfer (`media_upload` 7.98 ms + `readback` 5.71 ms = `13.69 ms/f`) + `media_fetch_only` (`5.57 ms/f`) + `composite` (`8.86 ms/f`) leaves no overlap.
- **Fixed Overhead:** `pipeline_init` (`649–1,535 ms`) + `ffprobe_validate` (`524–744 ms`) + `build_provider_map` (`187–397 ms`) adds `1.56–2.33 s` per export job.
