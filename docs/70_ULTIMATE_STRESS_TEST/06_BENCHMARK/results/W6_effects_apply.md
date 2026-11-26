# W6 — 100+ simultaneous effect instances

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
111 active effect instances applied across 37 clips (23 video effects, 4 audio rack effects, 10 masks, parameter drags, bypass all / enable all / remove cycle).

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P05-C-peak-effects.json   n = 111
Total time: 2,000 ms peak batch

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| effect_apply_latency | 14 | 32.5 | 78 | 112 | 134 | 39.8 | ms |

## Budget
Budget id: B7  Threshold: p95 ≤ 150 ms per apply  Result: PASS

## Caveats
- Tested with live effect catalog of 23 video effects and 4 audio rack effects.
- Heap remained stable (73.68 MB -> 56.8 MB after GC).

## Evidence
steps: P05-A-video-effects.json, P05-C-peak-effects.json, P05-D-bypass-enable-remove.json  traces: P05-effects.json

## Reporting state
E2E-tested
