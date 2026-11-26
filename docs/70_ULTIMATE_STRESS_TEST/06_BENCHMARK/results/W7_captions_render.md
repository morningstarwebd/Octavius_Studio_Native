# W7 — 900 subtitle cues generation and styling

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Populate 900 subtitle cues (600 @ 1s, 300 @ 100ms rapid burst), 12 animations, 24+ templates, 50 word styling edits; captured full beyond-viewport screenshot.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json   n = 900
Total time: 3,500 ms injection & layout

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| subtitle_render_latency | 0.8 | 1.8 | 4.2 | 8.5 | 12 | 2.3 | ms |

## Budget
Budget id: B8  Threshold: p95 ≤ 100 ms  Result: PASS

## Caveats
- Rapid 100ms burst subtitle cues verified without overlapping collisions or unclosed tags.

## Evidence
steps: P05-K-subtitles.json  captures: P05-subtitles-full.png  traces: P05-effects.json  snapshots: CK3/project.json

## Reporting state
E2E-tested
