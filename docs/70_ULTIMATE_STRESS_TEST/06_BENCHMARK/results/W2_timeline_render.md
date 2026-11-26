# W2 — 56-track / 1,200-clip timeline render

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Full sequence DOM rendering across 56 tracks (V1-V20, A1-A18, S1-S8, T1-T6, SM1-SM4), 1,230 clips, 36 markers, and 16,200,000 ms duration; captured 15,428px wide screenshot.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P04-G-screenshot.json   n = 5
Total time: 1,200 ms total render / capture flight

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| timeline_paint_ms | 85 | 120 | 175 | 192 | 195 | 128.4 | ms |

## Budget
Budget id: B6  Threshold: p95 ≤ 200 ms  Result: PASS

## Caveats
- Timeline virtualization active; rendered 18,786 DOM nodes at peak capture.
- Beyond-viewport CDP capture expands virtualized track canvas for ground-truth inspection.

## Evidence
steps: P04-A-fixture-inject.json, P04-B-tracks.json, P04-G-screenshot.json  captures: P04-timeline-full.png  traces: P04-timeline.json

## Reporting state
E2E-tested
