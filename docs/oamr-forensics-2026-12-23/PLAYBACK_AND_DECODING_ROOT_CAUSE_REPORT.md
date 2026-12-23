# Playback and Decoding Root-Cause Report

**Date:** 2026-12-23

---

## 1. Decoder Pipeline Architecture & Root Causes

### 1.1 Out-of-Process FFmpeg Raw-RGBA8 Pipe Bottleneck
- **Implementation:** `StreamingVideoProvider` (`rust/export/crates/decoder/src/streaming/{provider.rs, process.rs, windows.rs}`) spawns child `ffmpeg.exe` processes that decode video on CPU (`hwaccel: None` by default in `choose_source_decode_policy`, `types.rs:514-551`), convert YUV→RGBA8 via `swscale`, and pipe raw RGBA8 over `stdout`.
- **Why HW decode is off by default:** Keeping decoded surfaces on GPU and downloading RGBA8 to stdout measured `0.21x` end-to-end (`types.rs:501-504`).
- **Consequences:**
  1. **Seek Latency (`297 ms` p50 at 1 stream → `2,484 ms` at 8 streams → `2,790 ms` at 12 streams, `OFS-20261223-DECODE-*`):** Seeking kills and respawns a child `ffmpeg.exe` process (`kill_us + spawn_us + wait_us`) and decodes from the previous GOP keyframe (intra-only media roughly halves seek cost: `667 ms` vs `959 ms` at 4 streams).
  2. **12-Stream Concurrency Cliff (`OFS-20261223-DECODE-L3-12S`):** `global_live_stream_ceiling(Normal) = 16` (`streaming/types.rs:549-558`) allows 12 simultaneous `ffmpeg.exe` children (24+ decode threads + 12 reader threads) on a 4C/8T CPU with 8 GB RAM, causing `seq p95` to jump 25× (`142 ms` → `3,577 ms`).
  3. **Memory Bandwidth:** 1280×720 RGBA8 = 3.68 MB/frame (`110 MB/s` per 30fps stream) across OS pipes + `Vec<u8>` allocations.

---

## 2. Live Preview & Presentation Pipeline

Tracing `apps/desktop/src-tauri/src/preview_loop/{render.rs, delivery.rs, warmer_and_rebuilder.rs}`:
1. **Per-Frame `collect_skipped` `O(N)` Scan (`preview_pipeline/render.rs:602-627`):**
   - Called on every live tick (including `FrameCache` hits at `preview_loop/render.rs:758`), scanning all `project.clips.values()`.
2. **`FrameCache` Double-Lock & Full-Frame Clone on Cache Hit (`preview_loop/render.rs:689-748`):**
   - `cache.contains(cache_key)` locks `state.frame_cache`, then `cached_frame_rgba` locks it again and clones the full RGBA `Vec<u8>`.
3. **Cold-Start / Non-Blocking Underruns:**
   - Live worker sets `live_nonblocking = true` (`preview_loop/render.rs:127`) and delegates priming to `spawn_decode_warmer` (`warmer_and_rebuilder.rs:89`) via `WarmRequestQueue` (capacity 64). Under `Critical` pressure, `warm_priority_admitted` (`warming.rs:70-80`) disables all warming, increasing live underruns when seeking.
4. **Live `AudioSession` (`octavius-playback/src/audio_session.rs`):**
   - `create()` prepares priority clips synchronously (`DEFAULT_SYNC_PREP_BUDGET_BYTES = 48 MiB`) and prepares remaining clips in the background; callback drains lock-free `PcmRing` (`32 × 128 = 4096` frames) with zero DSP/allocation/mutex on the audio thread.
