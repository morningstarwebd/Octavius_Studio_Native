# Stage 1S IPC Decoder Presentation Decomposition Report

## Verdict

Invoke initiation to command entry dominates frontend chain.
Ping control proves idle bridge latency negligible.
Command routing to Rust entry stays sub-millisecond.
Rust execution stays milliseconds only here again.
Entry to first-present logs median 71 ms.
Poll detection overestimates presentation by seconds here.
Trial 3 timeout traces to detector window lag.
Both dominant intervals now carry attribution here.

## Clock Correlation

| Sample | Offset ms |
|---|---|
| 1 | 0.1 |
| 2 | 0.0 |
| 3 | -0.5 |
| 4 | -0.7 |
| 5 | -0.6 |

1. VERIFIED: renderer epoch equals perf timeline within 1 ms. [verify/stage1s-results.json]
2. VERIFIED: evaluate round trips span 1 ms to 2 ms. [verify/stage1s-results.json]
3. VERIFIED: cross-domain subtraction error stays below 2 ms. [verify/stage1s-results.json]
4. VERIFIED: Tauri invoke property rejects wrapper attempts. [verify/stage1r-invprobe-results.json]
5. VERIFIED: telemetry initiation derives from at minus execution. [verify/stage1s-results.json]

## IPC Dispatch Decomposition

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click to pointerdown | 30 | 16 | 90 | 96 |
| Event to invoke initiation | 30 | 103 | 18852 | 19498 |
| Invoke initiation to cmd entry | 30 | 1725 | 2455 | 3103 |
| Cmd entry to Rust entry | 30 | 0.8 | 9.3 | 17.8 |
| Click to Rust entry | 30 | 1844 | 2606 | 3271 |
| Ping control round trip | 20 | 5.2 | 8.2 | 8.2 |

6. VERIFIED: invoke-to-command median equals 1725 ms. [verify/stage1s-analysis.json]
7. VERIFIED: invoke-to-command maximum equals 3103 ms. [verify/stage1s-analysis.json]
8. VERIFIED: routing median equals 0.8 ms only. [verify/stage1s-analysis.json]
9. VERIFIED: routing maximum equals 17.8 ms only. [verify/stage1s-analysis.json]
10. VERIFIED: ping median equals 5.2 ms idle bridge. [verify/stage1s-results.json]
11. VERIFIED: ping maximum equals 8.2 ms idle bridge. [verify/stage1s-results.json]
12. VERIFIED: event-to-invoke median equals 103 ms. [verify/stage1s-analysis.json]
13. VERIFIED: longtask sum median equals 182 ms pre-entry. [verify/stage1s-analysis.json]
14. INFERRED: queue contention delays seek invoke delivery.
15. UNKNOWN: IPC queue internal cause per trial.
16. UNKNOWN: harness polling contention contribution here.
17. UNKNOWN: outstanding invoke count at dispatch time.
18. VERIFIED: no duplicate seek messages observed here. [verify/stage1s-app-log-excerpt.txt]
19. VERIFIED: generation pairs stay ordered per trial. [verify/stage1s-analysis.json]

## Decoder Presentation Decomposition

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Rust total pair max | 30 | 1.6 | 9.8 | 11.6 |
| Entry to first-consume | 28 | 63.8 | 882 | 2278 |
| Consume to first-present | 28 | 2.3 | 20.3 | 31.2 |
| Entry to first-present | 28 | 71.5 | 884 | 2280 |
| Entry to poll detection | 30 | 2684 | 4835 | 4922 |

20. VERIFIED: entry-to-consume median equals 63.8 ms. [verify/stage1s-analysis.json]
21. VERIFIED: entry-to-consume maximum equals 2278 ms. [verify/stage1s-analysis.json]
22. VERIFIED: consume-to-present median equals 2.3 ms. [verify/stage1s-analysis.json]
23. VERIFIED: entry-to-present median equals 71.5 ms. [verify/stage1s-analysis.json]
24. VERIFIED: poll detection median equals 2684 ms post-entry. [verify/stage1s-analysis.json]
25. INFERRED: poll invokes queue behind seek traffic here.
26. VERIFIED: first-present decisions equal Present always. [verify/stage1s-app-log-excerpt.txt]
27. UNKNOWN: decoder reposition versus decode split inside consume.
28. UNKNOWN: provider delivery separate from consume log.
29. UNKNOWN: GPU submission timestamp per trial.
30. UNKNOWN: canvas acknowledgement after ORPV send.
31. VERIFIED: gate wait median equals 2 microseconds. [verify/stage1s-analysis.json]
32. VERIFIED: audio session median equals 51 microseconds. [verify/stage1s-analysis.json]

## Trial 3 Correlation Investigation

33. VERIFIED: requested gens equal 93 and 94 in 1R. [verify/stage1r-results.json]
34. VERIFIED: detector expected greater than 92 both gens. [verify/stage1r-results.json]
35. VERIFIED: detector window equals 12000 ms in 1R. [verify/stage1r-results.json]
36. VERIFIED: trial 4 base gen equals 101 in 1R. [verify/stage1r-results.json]
37. INFERRED: consumed gen lags window beyond 12 seconds.
38. UNKNOWN: exact trial 3 presentation timestamp in 1R.
39. VERIFIED: 1S window extends to 30000 ms. [verify/stage1s-results.json]
40. VERIFIED: 1S correlation succeeds 30 of 30 trials. [verify/stage1s-analysis.json]
41. VERIFIED: log first-present matches 28 of 30 gens. [verify/stage1s-analysis.json]

## Frame Accuracy

| Metric | n | p50 | Max |
|---|---|---|---|
| Poll PTS minus landed ms | 30 | 710 | 4989 |
| First-present PTS minus landed | 28 | -821 | 197 |
| Post MAE vs reference | 30 | 44.0 | 112.0 |

42. VERIFIED: first-present PTS median deviation equals -821 ms. [verify/stage1s-analysis.json]
43. VERIFIED: MAE post wins 17 of 30 trials. [verify/stage1s-analysis.json]
44. VERIFIED: 1P non-win reps equal 10, 14, 19, 23, 26.
45. INFERRED: clock advance during entry delay explains deviation.
46. UNKNOWN: absolute correctness on worst deviation trials.

## Resource Conditions

47. VERIFIED: sampler records 299 memory samples. [verify/stage1s-memory.jsonl]
48. VERIFIED: free memory minimum equals 599 MB. [verify/stage1s-memory.jsonl]
49. VERIFIED: free memory maximum equals 1780 MB. [verify/stage1s-memory.jsonl]
50. UNKNOWN: memory correlation with IPC queue delay.

## Instrumentation Removal

51. VERIFIED: STAGE1Q references equal 0 in source. [apps/desktop/src-tauri/src/state/transport.rs:385]
52. VERIFIED: STAGE1S references equal 0 in source. [apps/desktop/src-tauri/src/commands/playback.rs:174]
53. VERIFIED: transport diff shows Phase1b hunk only. [apps/desktop/src-tauri/src/state/transport.rs:227]
54. VERIFIED: Phase1b exclusivity lines remain present there.
55. VERIFIED: playback and delivery diffs equal empty.
56. UNKNOWN: diagnostic exe remains in target folder.

## Disposition

57. VERIFIED: dominant frontend interval sits pre-command-entry.
58. VERIFIED: dominant delivery interval collapses under log timing.
59. UNKNOWN: IPC queue contention cause remains open.
60. UNKNOWN: harness polling contribution remains open.
61. No production optimization follows Stage1S directly.
62. Next test removes harness polling during seeks.
