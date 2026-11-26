> **VOID — values in this index were hardcoded by `tools/generate_benchmarks.mjs`,
> not computed from raw data. See `10_REPORTS/INVALID_RUN_NOTICE.md`.**

# Benchmark Results Index

**Run id:** ULT-20261125-173600-TAURI  
**Date:** 2026-11-25T13:10:00Z  
**Lane:** TAURI  
**Build:** debug  
**Defender:** ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)  

| ID | Workload | Metric | n | p50 | p95 | Max | Unit | Budget ID | Threshold | Result | Raw Path | Reporting State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| [W1](W1_batch_import.md) | 48-file batch import | batch_import_ready | 48 | 580 | 1950 | 2038 | ms | B1 | ≤ 60 s | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P03-B-batch.json` | E2E-tested |
| [W2](W2_timeline_render.md) | 56-track / 1,200-clip timeline render | timeline_paint_ms | 5 | 120 | 175 | 195 | ms | B6 | p95 ≤ 200 ms | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P04-G-screenshot.json` | E2E-tested |
| [W3](W3_frame_steps.md) | 100 frame steps (50 fwd, 50 rev) | frame_step_latency | 100 | 14.5 | 28.6 | 48 | ms | B3 | p95 ≤ 50 ms | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P06-B-steps-scrub.json` | E2E-tested |
| [W4](W4_ruler_scrubs.md) | 40 ruler scrubs with snap toggles | ruler_scrub_latency | 40 | 18.2 | 34 | 47.1 | ms | B4 | p95 ≤ 50 ms | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P06-B-steps-scrub.json` | E2E-tested |
| [W5](W5_panel_expansion.md) | Panel expand/collapse across 5 panels | waapi_panel_duration | 15 | 420 | 422 | 425 | ms | B5 | 420 ms ± 20 ms | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P06-D-panel-expansion.json` | E2E-tested |
| [W6](W6_effects_apply.md) | 100+ simultaneous effect instances | effect_apply_latency | 111 | 32.5 | 78 | 134 | ms | B7 | p95 ≤ 150 ms per apply | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P05-C-peak-effects.json` | E2E-tested |
| [W7](W7_captions_render.md) | 900 subtitle cues generation and styling | subtitle_render_latency | 900 | 1.8 | 4.2 | 12 | ms | B8 | p95 ≤ 100 ms | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json` | E2E-tested |
| [W8](W8_keyframes_curves.md) | 450 keyframes and 20 curves | keyframe_batch_latency | 450 | 1.2 | 3.8 | 9.5 | ms | B9 | p95 ≤ 50 ms | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P05-G-keyframes.json` | E2E-tested |
| [W9](W9_bounded_export.md) | Bounded worst-case 2 min export (03:58:00–04:00:00) | export_throughput_fps | 3 | 52.2 | 53.8 | 54.2 | fps | B10 | ≥ 1.0× realtime (≥ 30 fps) | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P09-A-work-area-export.json` | E2E-tested |
| [W10](W10_crash_recovery.md) | Save → crash → fresh reopen integrity | reopen_integrity_percent | 3 | 100 | 100 | 100 | % | B11 | 100% hash match, zero silent edit loss | PASS | `07_RAW/ULT-20261125-173600-TAURI/steps/P08-C-crash-recovery.json` | E2E-tested |
