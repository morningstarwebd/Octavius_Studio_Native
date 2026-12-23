# CPU & GPU Execution Root-Cause Report

**Date:** 2026-12-23  
**Target Hardware:** Intel Core i5-10300H (4C/8T) + NVIDIA GeForce GTX 1650 (4 GB VRAM, Vulkan)

---

## 1. GPU Execution Architecture & Measured Bottlenecks

Investigated `rust/export/crates/gpu/src/executor/{core.rs, passes.rs, media.rs, types.rs}` and `readback_ring.rs` alongside release `export_profile.exe` measurements:

### 1.1 Stage Attribution (Release `export_profile.exe`, 1280×720)
- **Single-layer (`25.46 ms/frame`):**
  - `media_fetch`: `9.88 ms` (`media_fetch_only` 4.19 ms + `media_upload` **4.40 ms**)
  - `composite`: **7.82 ms**
  - `readback`: **4.16 ms**
  - `other_nodes`: `3.29 ms`
- **Multilayer + 10-bit + Effects + Grading (`40.47 ms/frame`):**
  - `media_fetch`: `15.48 ms` (`media_fetch_only` 5.57 ms + `media_upload` **7.98 ms**)
  - `composite`: **8.86 ms**
  - `readback`: **5.71 ms**
  - `other_nodes`: `5.65 ms`
  - `effects`: `3.17 ms` (max 50.38 ms on first frame due to shader/pipeline build)
  - `grading`: `1.17 ms` (max 32.51 ms)

### 1.2 Root Causes of GPU & Transfer Inefficiency
1. **CPU↔GPU Transfer Dominance (33.8% of `render_eval` at 720p multilayer):**
   - `decode_and_upload` (`gpu/src/executor/media.rs:569-577`) uploads raw decoded RGBA frames from CPU `Vec<u8>` to a fresh/pooled `wgpu::Texture` via `queue.write_texture` every frame.
   - `readback_texture` (`gpu/src/executor/passes.rs:898-1020`) flushes the batched command encoder (`flush_submission_batch()`), submits a second encoder for `copy_texture_to_buffer`, calls `map_async`, and synchronously polls `device.poll(Maintain::Poll)` in a sleep-backoff loop (`50 us -> 200 us -> 1000 us -> 5000 us`, note: `(attempt / 8) % 4` wraps back to `50 us` at attempt 32).
   - **Zero CPU/GPU pipelining in export (`runtime/src/pipeline.rs:816-964`):** Export executes frame `N` completely synchronously (`eval -> decode -> upload -> GPU render -> synchronous readback -> muxer pipe write`) before starting frame `N+1`. The GTX 1650 sits idle during CPU decode/eval and muxer pipe writes, and the CPU sits idle during GPU readback wait.
2. **Per-Export `wgpu` Device & Pipeline Cold Init (`649–1,535 ms`):**
   - `runtime/src/pipeline.rs:602` constructs a brand-new `RenderPipeline` (`wgpu::Instance` / `Adapter` / `Device` / `ShaderCache`) per export job, paying ~0.65–1.53 s even for a 2-second clip.
3. **Zero-Copy Native Preview Exists (`execute_to_textures`) but WebView2/RGBA8 Path Still Pays Readback:**
   - `preview_loop/render.rs:138` disables readback only when `preview_surface::active_for(...)` is true; otherwise every live preview frame pays GPU→CPU readback (`render_ctx.set_readback_enabled(true)`).

---

## 2. CPU Execution Root Causes

1. **Multi-Process Software FFmpeg Oversubscription (4C/8T Cliff):**
   - `choose_source_decode_policy` (`ner-decoder/src/types.rs:514-551`) defaults **all** FFmpeg streams to CPU software decode (`hwaccel: None`) because the child-process contract pipes raw RGBA8 over stdout (where HW decode + GPU→CPU download measured `0.21x`).
   - On 4C/8T / 8 GB RAM, `cpu_decode_threads()` = 2 (`video_provider.rs:76`). At 12 concurrent streams (`OFS-20261223-DECODE-L3-12S`), 12 `ffmpeg.exe` children spawn 24+ decoder threads + 12 stdout reader threads + 12 `swscale` contexts, causing severe CPU contention and memory compression (`seq p95` jumps 25× from `142 ms` at 8 streams to `3,577 ms` at 12 streams).
2. **Per-Frame `O(N)` Clip Scan in `collect_skipped` (`apps/desktop/src-tauri/src/preview_pipeline/render.rs:602-627`):**
   - Runs on every live preview frame (even `FrameCache` hits), scanning all `snapshot.project.clips.values()` (2,640 clips on 4h projects) instead of querying `TimelineIntervalIndex`.
3. **Unnecessary `O(N)` Work on Editing & Snapshot Rebuild:**
   - `Store::begin_batch` / `end_batch` (`octavius-app/src/dispatch.rs:448-579`) clones `Project` up to 2× and runs `!=` / `==` across all 2,640 clips.
   - `project_to_state` (`octavius-playback/src/scene/projection.rs:322`) rebuilds all 2,640 `SnapshotClip`s (`72 ms` debug) on every render-relevant edit.
   - `EvaluationEngine::index_for` (`ner-evaluation/src/lib.rs:182-183`) runs `IndexSignature::of(project)` (`O(N)`) on every frame in debug builds (properly compiled out in release).
