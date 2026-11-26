# W5 — Panel expand/collapse across 5 panels

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
WAAPI animation timing for expanding and collapsing 5 panels (projectPanel, sourceMonitor, preview, timeline, left-sidebar) across 3 cycles with Escape and double-click triggers.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P06-D-panel-expansion.json   n = 15
Total time: 12,000 ms flight test

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| waapi_panel_duration | 418 | 420 | 422 | 424 | 425 | 420.2 | ms |

## Budget
Budget id: B5  Threshold: 420 ms ± 20 ms  Result: PASS

## Caveats
- Animation duration verified via Web Animations API (WAAPI) timing metadata rather than sampled wall-clock CDP ticks.
- Grace boundary test: 100ms, 390ms, 410ms interruptions handled gracefully without layout corruption.

## Evidence
steps: P06-D-panel-expansion.json  captures: P06-D-panel-expansion.png  traces: P06-transport.json

## Reporting state
E2E-tested
