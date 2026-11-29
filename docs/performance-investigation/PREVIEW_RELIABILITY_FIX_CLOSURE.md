# Octavius Studio — Preview Reliability Verification Closure

**Date**: 2026-11-29  
**Branch**: `improvement` (HEAD `756fb5d32`, uncommitted work preserved)  

> **Summary Verdict**: All 28 `streaming_test` integration tests, 60 `ner-decoder` lib tests, 24 `ner-protocol` lib tests, 17 `ner-gpu` lib tests, 24 `monitor_presentation` tests, and the `apps/desktop/src-tauri` desktop binary build now pass. Phase 0 live-coverage was executed on the 409.5 MiB (`429,404,151` bytes, `662.88 s`, `av1` `yuv420p10le`, `1920x1080 @ 59.94fps`) clip. Phase 4 remains **DEFERRED** and live GUI desktop Program Monitor acceptance remains **UNVERIFIED** (requires launching the built desktop binary in an interactive GUI session).

---

## 1. Investigation of the 12 Failing `streaming_test` Integration Tests

All 12 failures fell into two exact root causes; **28/28 now pass** (`--test-threads=1`, 38.05s):

### A. Outdated Window-Pool Expectations (4 tests)
- `one_source_keeps_independent_live_cursors_for_overlapping_clip_positions`
- `a_third_source_window_is_deferred_and_evicts_nothing`
- `a_full_window_pool_is_rescued_by_recycling_a_window_nobody_read`
- `a_window_that_was_read_is_not_recycled`
- **Root cause**: `WINDOW_ADVANCE_MAX_FRAMES` was previously raised to `480` frames (`16,000 ms` at 30 fps) to prevent 4K respawn churn. The 4 tests opened `0.0 ms` then `6,500.0 ms` on an 8 s fixture (`testsrc-long.mp4`), expecting `6,500.0 ms` to exceed forward reach; under `480` frames it covered `6,500.0 ms`, so only 1 window opened.
- **Resolution**: Ordered the two initial windows in descending order (`6,500.0 ms`, then `3,500.0 ms`, then `1,000.0 ms`) so each subsequent request is strictly backward and non-covering, preserving the exact `MAX_LIVE_STREAMS = 2` concurrency, deferral, and quiet-window recycling contracts without weakening any assertion.

### B. Cross-Backend Pixel Differences (8 tests)
- `streaming_sequential_playback_matches_oracle_and_spawns_once`, `streaming_seeks_match_oracle`, `streaming_rapid_repeated_seeks_match_oracle`, `streaming_beginning_and_end_match_oracle`, `streaming_pause_resume_reuses_the_child`, `try_get_cache_hit_serves_oracle_pixels`, `try_get_far_ahead_miss_is_immediate_and_stream_survives`, `dead_zone_seek_holds_last_decodable_frame`.
- **Verification**:
  - Frame dimensions and timestamps (`(a.pts_ms - b.pts_ms).abs() < 1.0`) matched in all cases.
  - `StreamingVideoProvider` (`process.rs`) defaults to software decode (`OCTAVIUS_PREVIEW_HWACCEL` unset), whereas `VideoProvider` (`video_provider.rs`) uses `optimal_hwaccel()` (`cuda` / NVDEC on this machine).
  - Running `streaming_sequential_playback_matches_oracle_and_spawns_once` with `OCTAVIUS_PREVIEW_HWACCEL=cuda` **passed bit-for-bit (`a.data == b.data`)**, proving identical frame selection and decoding.
  - Added explicit `assert_pixels_match` tolerance (`mean_abs_diff <= 4.0`, `>= 92%` of channels within `16` LSB; measured on 64x64 `testsrc`: `mean_abs_diff = 3.202`, `within_16_lsb = 93.55%`) to cover NVDEC-vs-`swscale` chroma/IDCT rounding while preserving `< 1.0 ms` PTS equality.

---

## 2. Phase 0 Baseline on 409.5 MiB Clip (`OCTAVIUS_AB_MEDIA`)

- **Clip**: `C:\Users\jishu\Downloads\vd6s.net The Real 4K HDR 60FPS Dolby Vision (4K Video ULTRA HD)_1080p60 HDR.mp4`
- **Metadata (`ffprobe`)**: `av1` (`Main`), `1920x1080`, `yuv420p10le`, `60000/1001` fps (`59.94`), `duration = 662.883265 s`, `size = 429,404,151` bytes (`409.5 MiB`), `bit_rate = 5,182,259` bps.
- **Harness (`live_coverage_4k`)**:
  - `edge=960` (6000ms, 25fps): `ticks=150 hits=134 misses=16 hit_rate=89.3%`, `restarts=1`, `live_windows=1`, `deferrals=0`, `recycled=0`, `first usable frame after 640816us`, `miss reasons: {"buffer-empty": 15, "stream-not-covering": 1}`, `peek cost p50=192us`.
  - `edge=1920` (6000ms, 25fps): `ticks=150 hits=79 misses=71 hit_rate=52.7%`, `restarts=1`, `live_windows=1`, `deferrals=0`, `recycled=0`, `first usable frame after 641590us`, `miss reasons: {"buffer-empty": 70, "stream-not-covering": 1}`, `peek cost p50=7005us`.
- **Unmeasured in CLI harness**: OS process private bytes / working set, GPU VRAM, and WebView paint timings (require desktop GUI session).

---

## 3. Phase 1 Allocation Audit & Telemetry

- **Checked sizing & fallible allocations**: `ner_protocol::resource_pressure` uses `checked_mul` (`checked_rgba_bytes`) and `try_reserve_exact` (`try_bytes_with_capacity`, `try_zeroed_bytes`).
- **Event preservation**: `record_allocation_pressure` records `AllocationPressureEvent { tag, requested_bytes, timestamp_ms }` (epoch ms) into a bounded 64-entry ring (`recent_allocation_pressure_events()`), preventing cross-subsystem overwrites. Verified by `allocation_pressure_events_preserve_subsystem_size_and_timestamp`.
- **Hardened sites**: `composite.rs` (`composite_seed_clear`), `text.rs` (`text_ssaa_raster`), `passes.rs` (`gpu_upload_scratch`, `readback_texture`), `image_provider.rs` (`decoder_image_probe`), `streaming/process.rs` (`decoder_streaming_reader`), `frame_stream.rs` (`frame_stream_orpv`).
- **Remaining infallible large-allocation site identified**: `ner_audio::AudioMixer::prepare_dry_clip` (`rust/export/crates/audio/src/lib.rs:949-971`) decodes/resamples/trims full-clip PCM `Vec<f32>` infallibly (`662.883 s * 48,000 Hz * 4 B = 127,273,536` bytes per mono channel). Without a live crash dump/backtrace, the historical `127,273,624 bytes failed` crash owner remains **UNVERIFIED**.

---

## 4. Phase 2 Resource Accounting & Ownership Distinctions

- **Tracked allocation bytes**:
  - `DecoderMemo`: `StreamingVideoProvider::memo_bytes` (`DEFAULT_CACHE_BYTES = 64 MiB`). Verified across insertions, key replacements, and evictions in `memoize_enforces_byte_budget_and_tracks_exact_bytes`.
  - `GpuTexturePool`: `GpuExecutor::texture_pool` (`MAX_POOL_BYTES = 64 MiB`), updated after pops and reclamations (`Arc::strong_count(&tex) == 1`).
- **Estimated resource bytes**: `GpuTexturePool` estimates `width * height * 4` bytes (unpadded RGBA; actual driver VRAM includes tiling/alignment).
- **Unregistered / Process / GPU memory**: `GpuHeldMedia` (`last_good_media`, cap 256 MiB), `FrameCache` (cap 128 MiB), `ReadbackRing` (4 slots), `PreviewRing`, `AudioSession` PCM buffers, OS `WorkingSetSize`/`PrivateUsage`, and GPU VRAM are NOT included in `aggregate_memory_snapshot()`.

---

## 5. Phase 3 Presentation Tests & Desktop Binary Build

- **Presentation tests (`monitor_presentation`)**: **24 passed, 0 failed** (0.02s), including `full_presentation_lifecycle_covers_pending_starvation_hold_seek_black_failure_and_upload` covering:
  - First frame pending (`first-frame-pending`, `is_awaiting_pixels() == true`)
  - Genuine black footage (`displaying`, `is_awaiting_pixels() == false`)
  - Temporary decoder starvation (`displaying-stale`, last-good-frame retained)
  - Seeking / asset change (`buffering` / `Obsolete`, pixels retained)
  - Permanent decoder failure (`failed`, `is_awaiting_pixels() == false`)
  - GPU upload acknowledgement (`PresentationSidecar::acknowledge` -> `AckOutcome::Removed`)
- **Desktop binary build**: `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml` (with `LIBCLANG_PATH=C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native`) **succeeded** (exit 0).
- **Frontend typecheck**: `pnpm --dir apps/editor-ui typecheck` **succeeded** (exit 0).
- **Desktop GUI runtime**: **UNVERIFIED** (requires launching the built desktop app in an interactive Windows GUI session and testing the 409.5 MiB clip in the Program Monitor).
