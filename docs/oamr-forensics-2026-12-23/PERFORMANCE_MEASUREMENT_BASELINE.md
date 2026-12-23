# Performance Measurement Baseline

**Date:** 2026-12-23  
**Hardware:** i5-10300H (4C/8T), 7.84 GiB RAM, GTX 1650 (4 GB VRAM), Windows 11  
**Targets Measured:** Pre-built `release` (`export_profile.exe`) and `debug` (`project_scale_bench.exe`), plus prior `OFS-20261223-*` stress telemetry.

---

## 1. Release-Profile Export Baseline (`export_profile.exe`)

All three workloads used `Rgba8Fast`, H.264/AAC/MP4, `OCTAVIUS_EXPORT_PROFILE=1`:

| Metric | 640×360 Single (60f) | 1280×720 Single (120f) | 1280×720 Multilayer+10bit+FX (60f) |
|---|---:|---:|---:|
| Wall Time (`pipeline_total`) | **3,430.6 ms** | **5,293.6 ms** | **5,237.4 ms** |
| Baseline Working Set | 24.9 MB | 9.4 MB | 9.3 MB |
| Sampled Peak Working Set | **138.8 MB** | **151.0 MB** | **198.9 MB** |
| `pipeline_init` (wgpu init) | 1,534.7 ms (44.7%) | 704.7 ms (13.3%) | 649.4 ms (12.4%) |
| `build_provider_map` | 267.9 ms | 186.5 ms | 397.4 ms |
| `audio_mix` | 92.6 ms | 127.7 ms | 218.7 ms |
| `graph_eval` (total / avg) | 9.2 ms / 0.15 ms | 9.7 ms / 0.08 ms | 18.9 ms / 0.31 ms |
| `render_eval` (total / avg / max) | 677.1 ms / **11.28 ms** / 163.25 ms | 3,055.1 ms / **25.46 ms** / 244.19 ms | 2,428.0 ms / **40.47 ms** / 204.85 ms |
| ↳ `raster.media_fetch` (total / avg) | 395.4 ms / 6.59 ms | 1,185.5 ms / 9.88 ms | 928.7 ms / 15.48 ms |
| ↳ `raster.media_fetch_only` (avg) | 5.45 ms | 4.19 ms | 5.57 ms |
| ↳ `raster.media_upload` (avg) | 0.93 ms | 4.40 ms | **7.98 ms** |
| ↳ `raster.composite` (avg) | 1.09 ms | 7.82 ms | **8.86 ms** |
| ↳ `raster.effects` (avg) | 0.00 ms | 0.00 ms | 3.17 ms (max 50.38 ms) |
| ↳ `raster.grading` (avg) | 0.00 ms | 0.00 ms | 1.17 ms (max 32.51 ms) |
| ↳ `raster.readback` (avg) | 1.50 ms | 4.16 ms | **5.71 ms** |
| ↳ `raster.other_nodes` (avg) | 1.91 ms | 3.29 ms | 5.65 ms |
| `frame_encode_write` (total / avg) | 58.2 ms / 0.97 ms | 208.9 ms / 1.74 ms | 156.9 ms / 2.61 ms |
| `mux_and_encode` | 32.3 ms | 42.7 ms | 61.1 ms |
| `ffprobe_validate` | **524.1 ms** | **671.8 ms** | **743.8 ms** |
| `readback_bytes` | 55,296,000 B | 442,368,000 B | 221,184,000 B |

**Key Takeaways:**
1. At 720p multilayer (only 2 video layers + 10-bit FFV1 + brightness + global grading), `render_eval` averages **40.47 ms/frame** (24.7 fps), already slower than 30 fps real-time (`33.3 ms`), even in release mode.
2. CPU↔GPU transfers (`media_upload` + `readback`) consume **13.69 ms/frame** (33.8% of `render_eval`) in 720p multilayer.
3. Fixed per-export overhead (`pipeline_init` + `build_provider_map` + `ffprobe_validate`) totals **1.56–2.33 seconds** per job regardless of clip length.

---

## 2. Project Scale & Editing Baseline (`project_scale_bench.exe`, Debug Profile)

### 2.1 Clip-Count Scaling (`100` to `2,000` clips, media-free)

| Clips | Build (ms) | `add_clip` p50 (us) | `add_clip` p95 (us) | Undo p50 (us) | Redo p50 (us) | Serialize (ms) | Save (ms) | Parse (ms) | Reopen (ms) | WS (MB) | Priv (MB) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 6 | 54 | 119 | 47 | 44 | 2 | 7 | 2 | 5 | 6.2 | 1.3 |
| 500 | 108 | 187 | 412 | 67 | 82 | 17 | 28 | 18 | 38 | 7.2 | 2.4 |
| 1,000 | 300 | 270 | 611 | 57 | 90 | 29 | 48 | 26 | 60 | 8.3 | 3.3 |
| 2,000 | 1,008 | 431 | 1,129 | 64 | 63 | 57 | 72 | 42 | 132 | 10.4 | 5.5 |

- `100 -> 2,000` clips (20×): `add_clip` p50 increases **8.0×** (`54 -> 431 us`), `build_ms` increases **168×** (`6 -> 1,008 ms`).

### 2.2 Split History: Compact Delta vs Snapshot Fallback (`2,000` clips)

| Case | Dispatch (us) | History Size (B) | Snap# | Delta# | Undo p50 (us) | Undo p95 (us) | Redo p50 (us) | Redo p95 (us) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `split -> compact delta` | 4,345 | 2,494 | 0 | 1 | 317 | 383 | 315 | 491 |
| `split+move -> snapshot` | **56,389** | **866,240** | 1 | 0 | **79,745** | 94,460 | **77,319** | 103,342 |

Snapshot fallback is **13× slower** to dispatch, **347× larger** in history memory, and **251× slower** to undo.

---

## 3. Prior Stress Campaign Baselines (Observed in Repository Evidence)

- **4-Hour Editing (`OFS-20261223-CINEMATIC-4H-01`, 2,640 clips, debug):**
  - Delta-backed ops (`MOVE`, `SPLIT`, `DELETE`, `TRANSFORM`, `UPDATE_EFFECT`): p50 **0.99 – 1.41 ms**.
  - Snapshot-fallback ops (`ADD_EFFECT`, `REMOVE_EFFECT`, `TOGGLE_EFFECT`, `KEYFRAMES`, `ROLL`, `SLIDE`, `SLIP`): p50 **96.0 – 152.2 ms**, max **292.6 ms**.
- **Multi-Stream Decoding (`OFS-20261223-DECODE-*`, 720p30 long-GOP, debug):**
  - 1 stream: seq p50/p95 = `13.5 / 18.5 ms`, seek p50 = `297 ms`.
  - 4 streams: seq p50/p95 = `30.9 / 64.0 ms`, seek p50 = `959 ms`.
  - 8 streams: seq p50/p95 = `39.0 / 142 ms`, seek p50 = `2,484 ms`.
  - 12 streams: seq p50/p95 = `85.1 / 3,577 ms` (**cliff**), seek p50 = `2,790 ms` (max `7,549 ms`).
- **4-Hour Frame Stage Attribution (`BRANCH_PERFORMANCE_DIAGNOSIS.md`, 1080p, 16 decoders, debug):**
  - `project_to_state`: `72 ms`
  - Non-media render: `572 ms`
  - Media render: `2,049 ms` (media acquisition/decode = `1,477 ms` = **72%**).
