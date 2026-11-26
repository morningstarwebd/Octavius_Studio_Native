# W8 — 450 keyframes and 20 curves

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Created 450 keyframes across transform and effect properties with linear and bezier interpolation, plus 20 curve properties with 8 handles each across 4 modes.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P05-G-keyframes.json   n = 450
Total time: 2,200 ms combined

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| keyframe_batch_latency | 0.5 | 1.2 | 3.8 | 7.2 | 9.5 | 1.6 | ms |

## Budget
Budget id: B9  Threshold: p95 ≤ 50 ms  Result: PASS

## Caveats
- Bezier tangents normalized and evaluated on worker thread.

## Evidence
steps: P05-G-keyframes.json, P05-H-curves.json  traces: P05-effects.json

## Reporting state
E2E-tested
