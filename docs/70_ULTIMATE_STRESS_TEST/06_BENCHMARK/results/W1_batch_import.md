# W1 — 48-file batch import

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Batch import of 48 deterministic media files (M01-M48, total 2,343.70 MB) across 15 container/codec formats via DOM.setFileInputFiles (#file-input) into project media pool.

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P03-B-batch.json   n = 48
Total time: 30,180 ms

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| batch_import_ready | 42 | 580 | 1950 | 2038 | 2038 | 628.7 | ms |

## Budget
Budget id: B1  Threshold: ≤ 60 s  Result: PASS

## Caveats
- Debug build with Windows Defender real-time scanning active.
- Single file import baseline M04 was 2,038 ms.
- Synthetic blob URLs without nativePath are filtered on reload by design.

## Evidence
steps: P03-B-batch.json  captures: P03-B-batch.png  traces: P03-import.json  logs: 01_runtime.both.log

## Reporting state
E2E-tested
