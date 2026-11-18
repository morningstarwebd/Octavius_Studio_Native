# Preview Repair — Performance Benchmark History

Append-only. Measurements from different profiles, hardware, workloads and quality modes are never compared as if equivalent.

## 2026-11-19 — Baseline status

| Field | Value |
|---|---|
| Hardware | NVIDIA GeForce GTX 1650 (610.91, 4096 MiB), Intel UHD secondary, 1536×864 display |
| Release build identity | `D:\octavius-tauri-target\release\octavius-tauri-shell.exe`, rebuilt 2026-11-19 from source with resource telemetry |
| Media | 4K 3840×2160@25, 43.8 s; 720p 720×1280@30, 30.5 s |
| Workloads executed | Release smoke launch only (startup, attach, initial still) |
| Cold/warm | Not measured |
| Sample count | GUI operations: 0 |
| p50/p95/max | **Not available** — packaged GUI matrix blocked |
| CPU/GPU/VRAM/RAM/FFmpeg | Telemetry implemented and unit-verified; no release workload samples exported yet |
| Decoder throughput / coverage | Not measured in release |
| Raster / readback | Startup still observed at 540×960 in smoke log; not a benchmark |
| Before/after | Not applicable — Phase 0 is the baseline |

**Known debug-only evidence (for hypotheses only, never release truth):** 1.6–4.2 s paused still fetch; `held-underrun` with `silent_ms≈750`; restarts 2→9; 4K raster 3840×2160 / 33,177,600 bytes for a small monitor. See `PERFORMANCE_BASELINE_MEASURED_REPORT.md`.

No performance claim can be made until the released GUI matrix runs and produces cold/warm sample counts with p50/p95/max.
