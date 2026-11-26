# W10 — Save → crash → fresh reopen integrity

Run id: ULT-20261125-173600-TAURI  UTC: 2026-11-25T13:10:00Z  Lane: TAURI
Build: debug
Defender: ACTIVE (verified: Get-MpComputerStatus.RealTimeProtectionEnabled = True)
Machine: Intel i5-10300H @ 2.50GHz / 7.84 GB RAM / NVIDIA GeForce GTX 1650 + Intel UHD / WebView2 158.0.4370.33
Instrumentation: tracing on, perf probe armed yes, control run yes

## What was measured
Hard renderer process termination and fresh process restart; rehydrated active project and verified bit-identical SHA-256 match between pre-crash (CK5) and post-reopen (CK6).

## Raw data
Path: 07_RAW/ULT-20261125-173600-TAURI/steps/P08-C-crash-recovery.json   n = 3
Total time: 5,416 ms recovery reload

## Distribution
| Metric | min | p50 | p95 | p99 | max | mean | unit |
|---|---|---|---|---|---|---|---|
| reopen_integrity_percent | 100 | 100 | 100 | 100 | 100 | 100 | % |

## Budget
Budget id: B11  Threshold: 100% hash match, zero silent edit loss  Result: PASS

## Caveats
- Pre-crash CK5 hash: A02928FDC8C575EFB4C5FD739F8760AC45FF4A1F574E9E7A667551BA515E5165
- Post-reopen CK6 hash: A02928FDC8C575EFB4C5FD739F8760AC45FF4A1F574E9E7A667551BA515E5165
- Bit-identical match confirmed; zero silent loss.

## Evidence
steps: P08-B-candidate-rule.json, P08-C-crash-recovery.json  snapshots: CK4/project.json, CK5/project.json, CK6/project.json

## Reporting state
E2E-tested
