# Stage 1R Frontend Dispatch Preview Delivery Report

## Verdict

Invoke initiation to Rust entry dominates frontend chain.
Rust execution stays milliseconds only here again.
Entry to correlated presentation stays seconds long.
Decoder sub-stages remain unmeasured individually here.
Trial 3 correlation times out in detector window.
Both chains retain unexplained internal gaps here.
No production behavior changes persist here.

## Frontend Dispatch Decomposition

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click send to pointerdown | 30 | 30 | 67 | 164 |
| Event to invoke initiation | 30 | 116 | 172 | 11837 |
| Invoke initiation to Rust entry | 30 | 2547 | 4987 | 6980 |
| Click to Rust entry | 30 | 2663 | 5322 | 7159 |
| Rust total pair max | 30 | 3.0 | 27.0 | 139371 us |

1. VERIFIED: pointerdown dispatch median equals 30 ms. [verify/stage1r-analysis.json]
2. VERIFIED: event-to-invoke median equals 116 ms. [verify/stage1r-analysis.json]
3. VERIFIED: invoke-to-entry median equals 2547 ms. [verify/stage1r-analysis.json]
4. VERIFIED: click-to-entry median equals 2663 ms. [verify/stage1r-analysis.json]
5. VERIFIED: Rust total median equals 3012 microseconds. [verify/stage1r-analysis.json]
6. VERIFIED: Tauri invoke property rejects wrapping attempts. [verify/stage1r-invprobe-results.json]
7. VERIFIED: descriptor shows writable false configurable false. [verify/stage1r-invprobe-results.json]
8. VERIFIED: telemetry at_ms minus execution gives initiation. [verify/stage1r-results.json]
9. VERIFIED: longtask sum median equals 394 ms pre-entry. [verify/stage1r-analysis.json]
10. VERIFIED: longtask count median equals 6 pre-entry. [verify/stage1r-analysis.json]
11. VERIFIED: rAF gap median equals 0 ms pre-entry. [verify/stage1r-analysis.json]
12. INFERRED: renderer blocking cannot explain 2.5 seconds.
13. INFERRED: IPC host delivery dominates frontend gap.
14. UNKNOWN: IPC queue internal cause per trial.
15. UNKNOWN: handler versus driver split beyond telemetry.
16. UNKNOWN: harness polling contention effect on IPC.

## Native to Presentation Decomposition

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Gate wait pair max | 30 | 0.0025 | 0.013 | 4.736 |
| Audio session pair max | 30 | 0.056 | 0.137 | 0.181 |
| Entry to gen-presented | 29 | 2473 | 4767 | 4944 |
| Click to gen-presented | 29 | 5313 | 7662 | 8666 |

17. VERIFIED: gate wait median equals 2.5 microseconds. [verify/stage1r-analysis.json]
18. VERIFIED: audio session median equals 56 microseconds. [verify/stage1r-analysis.json]
19. VERIFIED: entry-to-presented median equals 2473 ms. [verify/stage1r-analysis.json]
20. VERIFIED: click-to-presented median equals 5313 ms. [verify/stage1r-analysis.json]
21. VERIFIED: generation increments twice per click always. [verify/stage1r-results.json]
22. VERIFIED: published gen equals consumed gen detected. [verify/stage1r-results.json]
23. UNKNOWN: decoder reposition completion timestamp per trial.
24. UNKNOWN: first decoded frame timestamp per trial.
25. UNKNOWN: provider delivery timestamp per trial.
26. UNKNOWN: preview queue arrival timestamp per trial.
27. UNKNOWN: GPU submission timestamp per trial.
28. UNKNOWN: presentation acknowledgement timestamp per trial.
29. VERIFIED: SUPPLY lines exist at one second cadence. [verify/stage1r-app-log-excerpt.txt]
30. INFERRED: decoder delivery fills post-entry gap mostly.
31. VERIFIED: rebuild lines equal boot line only. [verify/stage1r-app-log-excerpt.txt]
32. VERIFIED: first-frame lines equal boot line only. [verify/stage1r-app-log-excerpt.txt]

## Correlation Integrity

33. VERIFIED: trial 3 Rust gens equal 93 and 94. [verify/stage1r-app-log-excerpt.txt]
34. VERIFIED: trial 3 detection window equals 12000 ms. [verify/stage1r-results.json]
35. VERIFIED: trial 3 corrMs equals null preserved. [verify/stage1r-results.json]
36. VERIFIED: trial 4 base gen equals 101 already. [verify/stage1r-results.json]
37. INFERRED: consumed gen lags beyond detector window.
38. UNKNOWN: exact trial 3 presentation timestamp.
39. VERIFIED: trial 29 in 1Q ends near segment.
40. VERIFIED: trial 29 correlation null preserved there.
41. VERIFIED: correlation successes equal 29 of 30 here. [verify/stage1r-analysis.json]

## Frame Accuracy

| Metric | n | p50 | Max |
|---|---|---|---|
| PTS minus landed ms | 29 | 79 | 6155 |
| Post MAE vs reference | 30 | 39.8 | 111.4 |

42. VERIFIED: PTS deviation median equals 79 ms. [verify/stage1r-analysis.json]
43. VERIFIED: PTS deviation minimum equals -5284 ms in 1P.
44. VERIFIED: MAE post wins 21 of 30 trials. [verify/stage1r-analysis.json]
45. VERIFIED: 1P non-win reps equal 10, 14, 19, 23, 26.
46. INFERRED: playback advance pollutes MAE timing alignment.
47. UNKNOWN: absolute correctness on worst deviation trials.

## Instrumentation Coverage

| Stage | Coverage |
|---|---|
| Click send | harness epoch recorded |
| Event dispatch | capture listener epoch |
| Handler entry | capture listener timestamp |
| Coordinate calculation | inside handler aggregate |
| Driver invocation | telemetry initiation derived |
| IPC initiation | telemetry initiation derived |
| IPC arrival | Rust entry log |
| Rust execution | microseconds recorded |
| Decoder reposition | unknown |
| First decoded frame | generation poll proxy |
| Provider delivery | SUPPLY cadence only |
| Queue arrival | unknown |
| Frame selection | unknown |
| GPU submission | unknown |
| Canvas presentation | generation poll plus screenshot |

48. VERIFIED: five-trial run validates timestamp ordering. [verify/stage1r5-results.json]
49. VERIFIED: failed frontend fetch run stays preserved. [verify/stage1r5-frontendnull-results.json]
50. VERIFIED: invoke wrapper rejects assignment attempts. [verify/stage1r-invprobe-results.json]
51. UNKNOWN: unmeasured stages report UNKNOWN correctly here.

## Resource Conditions

52. VERIFIED: sampler records 300 memory samples. [verify/stage1r-memory.jsonl]
53. VERIFIED: free memory minimum equals 579 MB. [verify/stage1r-memory.jsonl]
54. VERIFIED: free memory maximum equals 1947 MB. [verify/stage1r-memory.jsonl]
55. UNKNOWN: memory correlation with IPC delay.

## Instrumentation Removal

56. VERIFIED: STAGE1Q references equal 0 in source. [apps/desktop/src-tauri/src/state/transport.rs:385]
57. VERIFIED: transport diff shows Phase1b hunk only. [apps/desktop/src-tauri/src/state/transport.rs:227]
58. VERIFIED: Phase1b exclusivity lines remain present there.
59. VERIFIED: diagnostic exe remains in target folder.
60. UNKNOWN: next rebuild removes baked diagnostics.

## Disposition

61. VERIFIED: frontend dominant interval sits post-invoke.
62. VERIFIED: Rust execution excludes itself as bottleneck.
63. UNKNOWN: post-entry delivery sub-stages remain open.
64. UNKNOWN: IPC host queue cause remains open.
65. No production optimization follows Stage1R directly.
