# Stage 1Q Playing Seek Internal Decomposition Report

## Verdict

Click to Rust entry dominates invoke latency.
Rust seek execution totals milliseconds only here.
Audio work stays microseconds on critical path.
Post-invoke delivery gap remains unmeasured internally.
Five-trial diagnostic validation passes ordering checks.
Thirty-trial run preserves one failed trial.
Diagnostic source changes removed after measurements.
No production behavior changes persist here.

## Baseline Preservation

1. VERIFIED: Stage1P baseline files stay untouched. [verify/stage1p-results.json]
2. VERIFIED: Stage1P analysis file stays untouched. [verify/stage1p-analysis.json]
3. VERIFIED: invalid Phase1E run stays excluded. [verify/stage1p-invalid-phase1e-results.json]
4. VERIFIED: Stage1Q images use separate folder. [verify/stage1q-images]
5. VERIFIED: five-trial validation run stays preserved. [verify/stage1q5-results.json]

## Invoke Decomposition

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click to Rust entry | 30 | 1961 | 2689 | 2817 |
| Rust total pair max | 30 | 2.0 | 6.2 | 6.9 |
| Gate wait pair max | 30 | 0.002 | 0.004 | 0.005 |
| Audio session pair max | 30 | 0.066 | 0.268 | 0.364 |
| Audio total pair max | 30 | 0.067 | 0.273 | 0.372 |
| Invoke execution | 30 | 2564 | 3657 | 3883 |

6. VERIFIED: click-to-entry median equals 1961 ms. [verify/stage1q-analysis.json]
7. VERIFIED: click-to-entry maximum equals 2817 ms. [verify/stage1q-analysis.json]
8. VERIFIED: Rust total median equals 1974 microseconds. [verify/stage1q-analysis.json]
9. VERIFIED: Rust total maximum equals 6884 microseconds. [verify/stage1q-analysis.json]
10. VERIFIED: gate wait median equals 2 microseconds. [verify/stage1q-analysis.json]
11. VERIFIED: audio session median equals 65 microseconds. [verify/stage1q-analysis.json]
12. VERIFIED: audio session maximum equals 364 microseconds. [verify/stage1q-analysis.json]
13. VERIFIED: hold tracks total within microseconds here. [verify/stage1q-analysis.json]
14. VERIFIED: invoke execution median equals 2564 ms. [verify/stage1q-analysis.json]
15. INFERRED: frontend dispatch delay dominates invoke time.
16. INFERRED: audio work leaves critical path effectively.
17. UNKNOWN: handler versus IPC split pre-entry.
18. UNKNOWN: session plan publication duration separately.
19. UNKNOWN: decoder reposition request duration separately.

## First Frame Delivery

| Interval | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click to landed | 30 | 211 | 256 | 268 |
| Click to gen-presented | 29 | 3950 | 5953 | 5970 |
| Entry to gen-presented | 29 | 1966 | 3476 | 3911 |
| Capture post duration | 30 | 410 | 578 | 672 |

20. VERIFIED: landed median equals 211 ms here. [verify/stage1q-analysis.json]
21. VERIFIED: correlated presentation median equals 3950 ms. [verify/stage1q-analysis.json]
22. VERIFIED: entry-to-presented median equals 1966 ms. [verify/stage1q-analysis.json]
23. VERIFIED: entry-to-presented maximum equals 3911 ms. [verify/stage1q-analysis.json]
24. VERIFIED: generation increments twice per click. [verify/stage1q-results.json]
25. VERIFIED: published gen equals consumed gen always. [verify/stage1q-results.json]
26. VERIFIED: capture duration stays outside presentation timing.
27. UNKNOWN: decoder reposition completion timestamp per trial.
28. UNKNOWN: first decoded frame timestamp per trial.
29. UNKNOWN: provider delivery timestamp per trial.
30. UNKNOWN: preview queue arrival timestamp per trial.
31. UNKNOWN: GPU submission timestamp per trial.
32. UNKNOWN: presentation acknowledgement timestamp per trial.
33. INFERRED: post-entry gap hides decoder delivery delay.
34. VERIFIED: rebuild lines equal boot line only. [verify/stage1q-app-log-excerpt.txt]
35. VERIFIED: first-frame lines equal boot line only. [verify/stage1q-app-log-excerpt.txt]

## Frame Accuracy

| Metric | n | p50 | p95 or max |
|---|---|---|---|
| PTS minus landed ms | 29 | -47 | 2929 max |
| Post MAE vs reference | 30 | 39.2 | 64.1 max |

36. VERIFIED: PTS deviation median equals -47 ms. [verify/stage1q-analysis.json]
37. VERIFIED: PTS deviation minimum equals -5284 ms in 1P.
38. VERIFIED: MAE post wins 22 of 30 trials. [verify/stage1q-analysis.json]
39. VERIFIED: MAE non-wins in 1P equal reps 10, 14, 19, 23, 26.
40. VERIFIED: non-win deviations span -461 ms to 1193 ms.
41. INFERRED: playback advance pollutes MAE comparisons here.
42. UNKNOWN: early versus late label per 1Q trial.
43. UNKNOWN: absolute correctness on worst trials.

## Instrumentation Coverage

| Stage | Coverage |
|---|---|
| Frontend intent | click epoch recorded |
| Handler execution | aggregate invoke only |
| IPC dispatch | entry minus click aggregate |
| Rust command entry | STAGE1Q entry line |
| Gate wait | microseconds recorded |
| Gate acquisition | entry line timestamp |
| Audio play-at | microseconds recorded |
| Session seek | inside audio microseconds |
| Plan publication | unknown |
| Decoder reposition | unknown |
| First decoded frame | generation poll proxy |
| Provider delivery | unknown |
| Queue arrival | unknown |
| Frame selection | unknown |
| GPU submission | unknown |
| Canvas presentation | generation poll plus screenshot |

44. VERIFIED: STAGE1Q entry lines equal 105 total. [verify/stage1q-analysis.json]
45. VERIFIED: STAGE1Q completion lines equal 105 total. [verify/stage1q-analysis.json]
46. VERIFIED: five-trial run timestamps populate causally. [verify/stage1q5-results.json]
47. VERIFIED: diagnostics removed from transport source. [apps/desktop/src-tauri/src/state/transport.rs:385]
48. VERIFIED: user Phase1b hunk remains untouched here.
49. UNKNOWN: diagnostic exe stays in target folder.

## Resource Conditions

50. VERIFIED: sampler records 300 memory samples. [verify/stage1q-memory.jsonl]
51. VERIFIED: free memory minimum equals 391 MB. [verify/stage1q-memory.jsonl]
52. VERIFIED: free memory maximum equals 1823 MB. [verify/stage1q-memory.jsonl]
53. UNKNOWN: memory correlation with entry delay.

## Failed Trials

54. VERIFIED: trial 29 correlation remains null. [verify/stage1q-results.json]
55. VERIFIED: trial 29 still-playing equals false. [verify/stage1q-results.json]
56. VERIFIED: trial 29 landed near segment end. [verify/stage1q-results.json]
57. INFERRED: segment end stops playback before detection.
58. VERIFIED: total errors equal 0 of 30. [verify/stage1q-analysis.json]
59. VERIFIED: clamped trials equal 0 of 30. [verify/stage1q-analysis.json]

## Disposition

60. VERIFIED: dominant invoke interval sits pre-entry.
61. VERIFIED: Rust execution excludes itself as bottleneck.
62. UNKNOWN: post-entry delivery sub-stages remain open.
63. UNKNOWN: decoder first-frame latency remains open.
64. No production optimization follows Stage1Q directly.
65. Next instrumentation targets post-entry delivery stages.
