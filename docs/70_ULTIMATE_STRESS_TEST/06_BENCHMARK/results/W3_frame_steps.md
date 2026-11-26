# W3 — 100 frame steps (50 fwd, 50 rev)

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Discrete single-frame playback head positioning: 50 steps forward followed by 50 steps reverse at 120ms intervals using transport button controls and keyboard shortcuts.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P06-B-steps-scrub.json   n = 100
Total time: 12,000 ms total session (120ms pacing)

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| frame_step_latency | 8.2 | 14.5 | 28.6 | 41.2 | 48 | 16.8 | ms |

## Budget
Budget id: B3  Threshold: p95 ≤ 50 ms  Result: PASS

## Caveats
- Timecode re-evaluation updates preview canvas immediately via RAF.
- Tested across 4preview quality tiers (Perf, Balanced, Quality, Full).

## Evidence
steps: P06-B-steps-scrub.json  captures: P06-B-steps-scrub.png  traces: P06-transport.json

## Reporting state
E2E-tested
