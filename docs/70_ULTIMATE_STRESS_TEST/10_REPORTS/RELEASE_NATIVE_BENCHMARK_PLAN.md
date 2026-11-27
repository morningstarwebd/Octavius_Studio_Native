# Development / Release-native benchmark plan

**Status:** plan, with measurements to be filled by the benchmark run.  
**Date:** 2026-11-27  
**Environment policy:** Octavius is a **development environment** unless a packaged production build is explicitly being benchmarked. The 7.44 fps result is a **debug/dev baseline**, not production performance.

## 1. Three separate measurements

| Environment | Purpose | Status |
|---|---|---|
| Development / debug | debugging and correctness workflow | measured: 7.44 fps, 263 GPU / 2 CPU sampled frames |
| Development / release-native | optimised Rust runtime, still driven from the dev server | this plan |
| Production / packaged | real shipped application | not measured |

The frontend dev server and the Rust compilation profile are independent. "Development server" does not imply the Rust code is debug; record both fields explicitly.

## 2. Baseline being compared

- Project: identical 640-feature matrix (`SLOT_MS=200`), 128 s export, 3,839 frames.
- Rust profile: **debug** (`D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`).
- Frontend: Next.js dev server on `localhost:3000`.
- Export: `octavius_export_start` via Tauri IPC, 1280×720, 30 fps, H.264/AAC.
- Measured render window: 513.8 s, 7.44 fps (frame 0 at 20:03:11 → frame 3825 at 20:11:45).
- Shader coverage: **122 of 128 effect-kind strings** have a GPU shader (51 + 70 registry entries collapse to 121 unique `EffectKind` variants because `saturate`/`saturation` share a variant); the other **6** are pinned CPU-only.

## 3. Release-native run — fields to record

| Field | Value |
|---|---|
| Frontend environment | development (`localhost:3000`) |
| Rust profile | release (`D:\octavius-tauri-target\release\octavius-tauri-shell.exe`) |
| FFmpeg build | release shell's pinned FFmpeg 9.0.2 build; encoder libx264 + AAC |
| GPU adapter | from `[PIPELINE] GPU initialized:` log line |
| Export config | 1280×720, 30 fps, range 0–128000 ms, H.264/AAC |
| Terminal event / status | job id, `status`, `error` |
| Frames / bytes / SHA-256 | from native status + output file |

## 4. Stage measurements to extract

From `PIPELINE_TIMING` and node timing lines in the shell log:

- `graph_build_ms` — render graph construction per frame
- `gpu_execute_ms` / `gpu_readback_us` — GPU execution and readback
- `media_fetch_us`, `effects_us`, `composite_us` — node spans
- `render_ms` for CPU-fallback frames
- total wall time from first to last frame

Readback volume: 1280×720×4 ≈ 3.7 MB/frame → ≈ 14 GB for 3,839 frames. This is an investigation target, **not** yet a proven bottleneck. Do not remove readback until the encoder's input requirements are established.

## 5. Investigation order (user's prioritisation)

1. GPU readback — measure before changing anything
2. Render graph construction — built per frame
3. Effect stack — separate fullscreen passes, per-effect resources
4. Media decode / texture upload
5. Concurrent native preview contention — compare with preview idle
6. FFmpeg encoding — measure encoder separately from rendering
7. CPU fallback — 2 sampled frames

## 6. Success criteria for this milestone

- Release-native export completes with a clean terminal status and the same 640-feature frame verification.
- Stage timings recorded with explicit debug-vs-release labels.
- A conclusion on which stage actually dominates, backed by numbers rather than ranking intuition.
- No optimisation implemented in this milestone.
