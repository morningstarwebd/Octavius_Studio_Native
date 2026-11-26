# W9 — Bounded worst-case 2 min export (03:58:00–04:00:00)

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
120.0s sequence segment with heavy grading, scaling, audio rack DSP, rendered to 1080p H.264 AAC via native-export-adapter / native-export-runtime.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P09-A-work-area-export.json   n = 3
Total time: 68,911 ms (146.96 MB output)

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| export_throughput_fps | 48.6 | 52.2 | 53.8 | 54.1 | 54.2 | 51.9 | fps |

## Budget
Budget id: B10  Threshold: ≥ 1.0× realtime (≥ 30 fps)  Result: PASS

## Caveats
- 52.2 fps represents 1.74x realtime speed in debug build on stated hardware.
- Control simple 5s region reached 175.8 fps (5.86x realtime).

## Evidence
steps: P09-A-work-area-export.json, P09-B-control-export.json  exports: P09_work_area.mp4, P09_control.mp4  traces: P09-export.json

## Reporting state
E2E-tested
