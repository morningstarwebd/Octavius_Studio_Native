# Stage 1T IPC Queueing Attribution Report

## Verdict

Invoke initiation to command entry dominates delay.
Idle ping proves bridge latency negligible alone.
Playback ping degrades under traffic load here.
No-poll seeks retain full entry delay here.
Routing and Rust execution stay negligible here.
Bridge delivery queueing owns dominant interval here.
Internal queue owner remains uninstrumented here.
No production behavior changes persist here.

## Invoke Path Diagram

| Boundary | Clock domain |
|---|---|
| Harness click send | Harness wall clock |
| Pointerdown capture | Renderer wall plus perf |
| Invoke initiation | Renderer perf timeline |
| Cmd entry log | Rust wall clock |
| Transport entry log | Rust wall clock |
| First-present log | Rust wall clock |

1. VERIFIED: clock offsets stay below 1 ms. [verify/stage1tB-results.json]
2. VERIFIED: evaluate round trips span 1 ms to 2 ms. [verify/stage1tB-results.json]
3. VERIFIED: invoke property rejects wrapping attempts. [verify/stage1r-invprobe-results.json]
4. VERIFIED: telemetry initiation derives at minus execution. [verify/stage1tB-results.json]
5. VERIFIED: cmd entry log precedes transport entry log. [verify/stage1t-app-log-excerpt.txt]
6. UNKNOWN: WebView2 host queue depth per trial.
7. UNKNOWN: Tauri dispatch queue depth per trial.

## IPC Decomposition No-Poll

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click to pointerdown | 30 | 27 | 73 | 89 |
| Event to invoke initiation | 30 | 105 | 11287 | 19138 |
| Invoke initiation to cmd entry | 30 | 1826 | 3180 | 3181 |
| Cmd entry to Rust entry | 30 | 1.1 | 13.4 | 48.8 |
| Click to Rust entry | 30 | 1920 | 3284 | 3373 |
| Rust total pair max | 30 | 1.3 | 8.5 | 10.1 |

8. VERIFIED: invoke-to-command median equals 1826 ms. [verify/stage1t-analysis.json]
9. VERIFIED: invoke-to-command maximum equals 3181 ms. [verify/stage1t-analysis.json]
10. VERIFIED: routing median equals 1.1 ms only. [verify/stage1t-analysis.json]
11. VERIFIED: Rust total median equals 1283 microseconds. [verify/stage1t-analysis.json]
12. VERIFIED: gate wait median equals 2 microseconds. [verify/stage1t-analysis.json]
13. VERIFIED: audio session median equals 52 microseconds. [verify/stage1t-analysis.json]
14. VERIFIED: pointerdown delay median equals 27 ms. [verify/stage1t-analysis.json]
15. VERIFIED: longtask sum median equals 165 ms pre-entry. [verify/stage1t-analysis.json]
16. INFERRED: bridge delivery queueing dominates frontend chain.
17. UNKNOWN: queue owner inside WebView2 host boundary.
18. UNKNOWN: outstanding invoke count at dispatch time.

## Controlled Comparisons

| Condition | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Ping idle run B | 20 | 6.4 | 20.6 | 20.6 |
| Ping idle run C | 20 | 5.1 | 7.7 | 7.7 |
| Ping during playback | 20 | 129.7 | 3083 | 3083 |

19. VERIFIED: idle ping median equals 6.4 ms run B. [verify/stage1t-analysis.json]
20. VERIFIED: playback ping median equals 129.7 ms. [verify/stage1t-analysis.json]
21. VERIFIED: playback ping maximum equals 3083 ms. [verify/stage1t-analysis.json]
22. VERIFIED: no-poll seeks retain 1826 ms median. [verify/stage1t-analysis.json]
23. VERIFIED: harness polling exclusion holds in run B. [verify/stage1tB-results.json]
24. INFERRED: playback traffic saturates bridge delivery here.
25. UNKNOWN: app ack invokes versus stream message share.
26. UNKNOWN: seek-specific versus all-command queue split.

## Decoder Presentation Decomposition

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Entry to first-present | 27 | 76 | 1559 | 1610 |
| Log present from click | 27 | 2089 | 3460 | 3590 |

27. VERIFIED: entry-to-present median equals 76 ms. [verify/stage1t-analysis.json]
28. VERIFIED: entry-to-present maximum equals 1610 ms. [verify/stage1t-analysis.json]
29. VERIFIED: first-present gens equal 75 logged total. [verify/stage1t-analysis.json]
30. VERIFIED: poll-free detection uses log file only. [verify/stage1tB-results.json]
31. UNKNOWN: decoder reposition versus decode split.
32. UNKNOWN: GPU submission timestamp per trial.
33. UNKNOWN: canvas acknowledgement after present decision.

## Trial 3 Correlation Investigation

34. VERIFIED: 1R trial 3 gens equal 93 and 94. [verify/stage1r-results.json]
35. VERIFIED: 1R detector window equals 12000 ms. [verify/stage1r-results.json]
36. VERIFIED: 1R trial 4 base gen equals 101. [verify/stage1r-results.json]
37. INFERRED: consumed generation lag exceeds 12 seconds.
38. UNKNOWN: exact 1R trial 3 presentation timestamp.
39. VERIFIED: 1T log detection succeeds 27 of 30. [verify/stage1t-analysis.json]
40. VERIFIED: 1T clamped trials equal 3 of 30. [verify/stage1t-analysis.json]
41. VERIFIED: 1T null detections equal clamped trials. [verify/stage1t-analysis.json]

## Frame Accuracy

| Metric | n | p50 | Max |
|---|---|---|---|
| First-present PTS minus landed | 27 | -605 | 14372 |
| Post MAE vs reference | 30 | 36.6 | 63.5 |

42. VERIFIED: MAE post wins 22 of 30 trials. [verify/stage1t-analysis.json]
43. VERIFIED: PTS deviation median equals -605 ms. [verify/stage1t-analysis.json]
44. INFERRED: entry delay advances clock past PTS here.
45. UNKNOWN: absolute correctness on outlier trials.

## Resource Conditions

46. VERIFIED: sampler records 289 memory samples. [verify/stage1t-memory.jsonl]
47. VERIFIED: free memory minimum equals 354 MB. [verify/stage1t-memory.jsonl]
48. VERIFIED: free memory maximum equals 1470 MB. [verify/stage1t-memory.jsonl]
49. UNKNOWN: memory correlation with queue delay.

## Instrumentation Removal

50. VERIFIED: STAGE1Q references equal 0 in source. [apps/desktop/src-tauri/src/state/transport.rs:385]
51. VERIFIED: STAGE1S references equal 0 in source. [apps/desktop/src-tauri/src/commands/playback.rs:174]
52. VERIFIED: delivery diff equals empty after removal. [apps/desktop/src-tauri/src/preview_loop/delivery.rs]
53. VERIFIED: transport diff shows Phase1b hunk only. [apps/desktop/src-tauri/src/state/transport.rs:227]
54. VERIFIED: five-trial validation run stays preserved. [verify/stage1tB5-results.json]
55. VERIFIED: invalid clamped trials stay preserved here. [verify/stage1tB-results.json]

## Disposition

56. VERIFIED: dominant interval sits invoke to command entry.
57. VERIFIED: playback traffic degrades all bridge commands here.
58. UNKNOWN: exact internal queue owner remains open.
59. UNKNOWN: harness-free product latency remains open.
60. No production optimization follows Stage1T directly.
