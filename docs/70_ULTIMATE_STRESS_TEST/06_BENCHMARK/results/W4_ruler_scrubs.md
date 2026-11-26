# W4 — 40 ruler scrubs with snap toggles

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Continuous playhead dragging along timeline ruler across sequence boundaries with snap toggled between on and off states.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P06-B-steps-scrub.json   n = 40
Total time: 10,000 ms total session (250ms pacing)

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| ruler_scrub_latency | 11 | 18.2 | 34 | 44.5 | 47.1 | 21.3 | ms |

## Budget
Budget id: B4  Threshold: p95 ≤ 50 ms  Result: PASS

## Caveats
- Snap calculation evaluated 36 markers and 1,230 clip boundary points without frame drop.

## Evidence
steps: P06-B-steps-scrub.json  captures: P06-B-steps-scrub.png  traces: P06-transport.json

## Reporting state
E2E-tested
