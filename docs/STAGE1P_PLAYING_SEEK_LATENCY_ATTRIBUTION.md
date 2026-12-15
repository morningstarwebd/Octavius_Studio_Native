# Stage 1P Playing Seek Latency Attribution Report

## Verdict

Thirty valid-fixture trials complete without errors.
Landed detection median equals 148 ms.
Generation-correlated presentation median equals 4922 ms.
Invoke execution median equals 2891 ms.
Rust seek fields stay below 1 ms truncated.
Decoder sub-stages lack per-trial timestamps here.
Attribution identifies dominant intervals clearly here.
No production behavior changes occur here.

## Fixture and Protocol

| Item | Value |
|---|---|
| Project | Stage1O Fixture |
| Clip | clip-v1 AV1 video |
| Duration | 120000 ms |
| Trials | 30 |
| Errors | 0 |
| Endpoint clamps | 0 |

1. VERIFIED: project name equals Stage1O Fixture. [verify/stage1p-results.json]
2. VERIFIED: clip type equals video for clip-v1. [verify/stage1p-results.json]
3. VERIFIED: duration equals 120000 ms exactly. [verify/stage1p-results.json]
4. VERIFIED: harness issues zero navigate calls. [verify/stage1p-results.json]
5. VERIFIED: playback starts succeed 30 of 30. [verify/stage1p-results.json]
6. VERIFIED: clock advances every trial beyond 600 ms. [verify/stage1p-results.json]
7. VERIFIED: frames change during play 30 of 30. [verify/stage1p-results.json]
8. VERIFIED: still playing survives 30 of 30 seeks. [verify/stage1p-results.json]
9. VERIFIED: minimum adjacent landed difference equals 9027 ms. [verify/stage1p-analysis.json]
10. VERIFIED: invalid Phase1E run stays preserved. [verify/stage1p-invalid-phase1e-results.json]

## Stage Timing Distributions

| Stage | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click to landed | 30 | 148 | 244 | 258 |
| Click to gen-presented | 30 | 4922 | 6421 | 10936 |
| Invoke execution | 30 | 2891 | 4443 | 4937 |
| Invoke queued | 30 | 0 | 0 | 0 |
| Capture duration | 30 | 473 | 1481 max | 1481 |

11. VERIFIED: landed median equals 148 ms. [verify/stage1p-analysis.json]
12. VERIFIED: landed maximum equals 258 ms. [verify/stage1p-analysis.json]
13. VERIFIED: correlated presentation median equals 4922 ms. [verify/stage1p-analysis.json]
14. VERIFIED: correlated presentation maximum equals 10936 ms. [verify/stage1p-analysis.json]
15. VERIFIED: invoke execution median equals 2891 ms. [verify/stage1p-analysis.json]
16. VERIFIED: invoke execution maximum equals 4937 ms. [verify/stage1p-analysis.json]
17. VERIFIED: queued time equals 0 ms all trials. [verify/stage1p-analysis.json]
18. VERIFIED: capture median equals 473 ms separate overhead.
19. INFERRED: invoke dominates pre-presentation interval mostly.
20. INFERRED: roughly 2 seconds remain unexplained post-invoke.
21. UNKNOWN: decoder reposition duration per trial.
22. UNKNOWN: first decoded frame timestamp per trial.
23. UNKNOWN: provider delivery timestamp per trial.
24. UNKNOWN: preview queue arrival timestamp per trial.
25. UNKNOWN: frame selection timestamp per trial.
26. UNKNOWN: GPU submission timestamp per trial.

## Rust Stage Evidence

| Field | Nonzero lines |
|---|---|
| Gate wait | 0 of 120 |
| Audio session | 0 of 120 |
| Audio total | 0 of 120 |
| Gate hold | 3 of 120 |
| Total | 0 of 120 |

27. VERIFIED: STAGE1I ruler lines equal 120 total. [verify/stage1p-app-log-excerpt.txt]
28. VERIFIED: gate wait equals 0 ms on all lines.
29. VERIFIED: audio fields equal 0 ms on all lines.
30. VERIFIED: total equals 0 ms on all lines.
31. VERIFIED: hold nonzero on only 3 lines.
32. VERIFIED: millisecond truncation floors sub-ms values.
33. INFERRED: Rust gate plus audio stays sub-ms here.
34. UNKNOWN: IPC dispatch split from handler time.
35. UNKNOWN: session plan publication duration per trial.
36. VERIFIED: rebuild lines equal 1 boot line only.
37. VERIFIED: first-frame lines equal 1 boot line only.

## Frame Correctness

| Metric | n | p50 | p95 | Max |
|---|---|---|---|---|
| PTS minus landed ms | 30 | -14 | 1542 | 1605 |
| Post MAE vs reference | 30 | 36.7 | 61.9 | 63.6 |

38. VERIFIED: PTS deviation median equals -14 ms. [verify/stage1p-analysis.json]
39. VERIFIED: PTS deviation minimum equals -5284 ms.
40. VERIFIED: PTS deviation maximum equals 1605 ms. [verify/stage1p-analysis.json]
41. VERIFIED: post-reference MAE wins 25 of 30. [verify/stage1p-analysis.json]
42. VERIFIED: generation increments twice per click always. [verify/stage1p-results.json]
43. VERIFIED: published gen equals consumed gen always. [verify/stage1p-results.json]
44. INFERRED: most frames align correctly within tolerance.
45. UNKNOWN: early versus late label per trial.
46. UNKNOWN: absolute correctness on worst-deviation trials.

## Instrumentation Coverage

| Stage | Coverage |
|---|---|
| Frontend intent | click epoch recorded |
| Handler execution | telemetry aggregate only |
| IPC dispatch | aggregate invoke only |
| Rust command entry | STAGE1I line times |
| Gate wait | truncated ms field |
| Gate acquisition | not separate |
| Audio play-at | truncated ms field |
| Session seek | truncated ms field |
| Plan publication | unknown |
| Decoder reposition | unknown |
| First decoded frame | generation poll proxy |
| Provider delivery | unknown per trial |
| Queue arrival | unknown per trial |
| Frame selection | unknown |
| GPU submission | unknown |
| Canvas presentation | generation poll plus screenshot |

47. VERIFIED: click epochs recorded per trial. [verify/stage1p-results.json]
48. VERIFIED: capture overhead stays outside presentation timing.
49. VERIFIED: correlation poll step equals 25 ms. [verify/stage1p-results.json]
50. UNKNOWN: unmeasured stages report as UNKNOWN correctly.
51. UNKNOWN: event timestamps replace polling here partially.

## Resource Conditions

52. VERIFIED: sampler records 216 memory samples. [verify/stage1p-memory.jsonl]
53. VERIFIED: free memory minimum equals 459 MB. [verify/stage1p-memory.jsonl]
54. VERIFIED: free memory maximum equals 1742 MB. [verify/stage1p-memory.jsonl]
55. VERIFIED: RESOURCE lines equal 239 in log. [verify/stage1p-app-log-excerpt.txt]
56. UNKNOWN: memory correlation with presentation latency.

## Failed and Invalid Runs

57. VERIFIED: first launch pid 31220 dies pre-window.
58. VERIFIED: invalid Phase1E run completes 30 trials.
59. VERIFIED: invalid run clamps positions at 10000 ms. [verify/stage1p-invalid-phase1e-results.json]
60. VERIFIED: reseeded fixture precedes valid run.
61. VERIFIED: valid run errors equal 0 of 30. [verify/stage1p-analysis.json]
62. VERIFIED: correlation nulls equal 0 of 30. [verify/stage1p-analysis.json]

## Disposition

63. VERIFIED: attribution separates landed versus presented time.
64. VERIFIED: invoke execution dominates measured interval.
65. UNKNOWN: post-invoke 2 second gap attribution remains open.
66. UNKNOWN: decoder first-frame stage remains unmeasured.
67. No production code changes occur in Stage1P.
68. Optimization waits for post-invoke instrumentation.
