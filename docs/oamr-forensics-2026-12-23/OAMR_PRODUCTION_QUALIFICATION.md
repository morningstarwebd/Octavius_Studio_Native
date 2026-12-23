# OAMR Production Qualification

**Date:** 2026-12-23  
**Repository:** `D:\Octavius_Studio_Native` (`production-readiness`, HEAD `344eaf7564ac96c6d505cf8ae53c99f10cfe602a`)  
**Target Host:** Windows 11, i5-10300H (4C/8T), 7.84 GiB RAM, GTX 1650 (4 GB VRAM)

---

## Qualification Verdicts

| Area | Verdict | Evidence & Key Rationale |
|---|---|---|
| **Project loading** | **QUALIFIED (WITH CAVEATS)** | `project_scale_bench` reopen scales linearly (`5 ms -> 132 ms` for `100 -> 2,000` clips debug); schema migrations & fail-closed load verified. Save performs redundant 2nd JSON serialization (`PERF-010`). |
| **Editing** | **CONDITIONAL** | Delta-backed edits (`MOVE`, `SPLIT`, `DELETE`, `TRANSFORM`, `UPDATE_EFFECT`) are fast (`0.99–1.41 ms` p50 on 2,640 clips). Snapshot-fallback edits (`ADD_EFFECT`, `KEYFRAMES`, `ROLL`, `SLIP`, `SLIDE`, mixed batches) stall `56–292 ms`, drift by 1 ULP (`OFS-D-001`), and `roll_edit` panics on short clips (`OFS-D-002` / `PERF-002`). |
| **Playback** | **CONDITIONAL** | `ner-evaluation` interval index (`O(log N + K)`) and `WarmRequestQueue` work well, but `collect_skipped` scans all clips per frame (`PERF-008`), `FrameCache` double-locks/clones on hit, and >8 concurrent software FFmpeg streams hit the 4C/8T CPU cliff (`PERF-006`). Live WebView2 desktop session not run. |
| **GPU rendering** | **QUALIFIED (WITH CAVEATS)** | 47/47 `ner-gpu` tests pass on GTX 1650; `ReadbackRing`, `GpuHeldMedia`, and `GpuTexturePool` bounds are enforced. Synchronous readback (`5.71 ms` @ 720p) + upload (`7.98 ms` @ 720p) dominate `render_eval` (`PERF-007`), and per-job init costs `649–1,535 ms`. |
| **Audio** | **CONDITIONAL** | Live `AudioSession` is lock-free on the callback thread and `DecodedAudioCache` accounting is accurate (14/14 serialized). Export audio pre-pass decodes every clip twice (`PERF-004`). |
| **Export** | **FAIL (>1080p) / CONDITIONAL (≤1080p)** | 360p and 720p exports succeed and validate cleanly. **All exports >1080p (1440p, 4K) fail** `validate_export_output` due to 1080p-capped preview decoder in `decode_check_frame` (`PERF-001` / `OFS-D-003`). 720p multilayer runs at 24.7 fps (`40.47 ms/f`) due to synchronous frame loop (`PERF-007`). |
| **Four-hour playback** | **UNQUALIFIED** | `project-4h-v3.json` (2,640 clips, 4.000 h) loads and evaluates with interval index, but `mediaAssets` lack bound paths, `collect_skipped` scans 2,640 clips/frame, `project_to_state` rebuilds take `72 ms` (debug) per edit, and 12+ active streams hit the decoder cliff. |
| **Four-hour export** | **UNQUALIFIED / BLOCKED** | Not runnable end-to-end (432,000 frames @ ~40.5 ms/f = ~4.85 hours + 2× pre-pass decode of 768 audio clips + unbound media assets). |
| **Memory stability** | **CONDITIONAL** | `FrameCache`, `TemporalFrameCache`, `DecodedAudioCache`, `AudioSession`, `DecoderMemo`, `GpuHeldMedia`, `GpuTexturePool`, and `ReadbackRing` all enforce budgets and respond to `ResourcePressureTier`. **`MatteCache` is unbounded (`PERF-003`)**, and `TemporalFrameCache`/`DecodedAudioCache` perform redundant clones (`PERF-009`). |
| **Hardware adaptation** | **QUALIFIED (WITH CAVEATS)** | `resource_governor` (`GlobalMemoryStatusEx` + `TierLatch`), `scaled_memory_ceilings`, `GpuTexturePool` iGPU halving, and `adaptive_live_stream_limit` are active. `global_live_stream_ceiling(Normal) = 16` is too high for 4C/8T software FFmpeg (`PERF-006`). |
| **Failure recovery** | **QUALIFIED (WITH CAVEATS)** | Export atomic temp-file promotion + fail-closed validation preserves prior outputs; `SharedGpuDevice::retire_if_lost` and `AudioSession` fallback work. `roll_edit` panic (`PERF-002`) is an unhandled process abort. |
