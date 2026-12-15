# Stage 1E Transport State Verification

## Verdict

Cleanup bypass created store divergence in Stage1D.
Handler-only cleanup eliminates all promotion failures.
Paused seek presentation metric remains mismatched.
Playing seek stage split remains unmeasured.
Production defects remain unconfirmed after correlation.

## Question One: Cleanup Divergence

| Evidence | Value |
|---|---|
| Stage1D failed trials | 4 |
| Stage1D keydown delivery | 30 of 30 |
| Stage1D pause-only sequences | 4 sequences |
| Stage1E contaminated setups | 0 |
| Stage1E state disagreements | 0 |
| Stage1E promoted trials | 30 of 30 |

1. VERIFIED: Stage1D script pauses through direct invokes.
2. VERIFIED: direct invokes bypass driver apply path.
3. VERIFIED: driver apply dispatches only on flips. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:392]
4. VERIFIED: optimistic ack writes store at intent time. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:573]
5. VERIFIED: Stage1E cleanup uses Space handler only.
6. VERIFIED: Stage1E pre-trial states agree everywhere.
7. INFERRED: bypass explains Stage1D toggle direction flips.
8. VERIFIED: Stage1E promotions succeed thirty of thirty.
9. UNKNOWN: exact store value before Stage1D failures.

## Question Two: Failed Press States

| Rep | Sequence before | Sequence after | Keydown | Class |
|---|---|---|---|---|
| 5 | 25 | 26 | Received | Delivered not promoted |
| 7 | 33 | 34 | Received | Delivered not promoted |
| 13 | 57 | 58 | Received | Delivered not promoted |
| 25 | 105 | 106 | Received | Delivered not promoted |

10. VERIFIED: sequence increments by one per failure.
11. VERIFIED: pause lines carry incremented sequences. [verify/stage1d-transport-log.txt]
12. VERIFIED: stage5 play samples unchanged in failures.
13. VERIFIED: document focus holds true in failures.
14. INFERRED: handler reads stale optimistic true value.
15. INFERRED: toggle routes pause toward stale true.
16. UNKNOWN: frontend stored playing at press moments.
17. UNKNOWN: pending intent flag at press moments.

## Question Three: Product Path Reproduction

18. VERIFIED: handler-only cleanup promotes thirty trials.
19. VERIFIED: handler-only cleanup records zero contamination.
20. VERIFIED: handler-only cleanup records zero disagreements.
21. INFERRED: failures need bypass cleanup path present.
22. INFERRED: normal product pauses reconcile through ticks.
23. UNKNOWN: hung play invoke divergence duration in product.
24. UNKNOWN: pause_at_end reconciliation timing in product.
25. VERIFIED: rollback guard blocks stale resurrection attempts. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:622]

## Question Four: Paused Seek Product Path

| Metric | Result |
|---|---|
| Ruler trials | 30 |
| Landed correctly | 30 first rep only |
| Presented increments | 0 detected |
| Playhead after trials | 85962 ms stuck |

26. VERIFIED: first ruler click moves playhead correctly.
27. VERIFIED: later ruler clicks leave playhead unchanged.
28. OBSERVED: focus clicks trigger ruler seek lines. [verify/stage1e-transport-log.txt]
29. INFERRED: script canvas picking targets wrong canvas.
30. INFERRED: presented counter excludes still frames.
31. VERIFIED: transport still renders exist in logs. [verify/stage1e-transport-log.txt]
32. UNKNOWN: paused still presentation timing remains unmeasured.
33. UNKNOWN: decoder reposition time remains unmeasured.
34. UNKNOWN: queue arrival time remains unmeasured.

## Question Five: Playing Seek Latency

| Metric | Stage1D direct | Stage1E ruler click |
|---|---|---|
| Invoke p50 ms | 315 | Unavailable |
| Invoke p95 ms | 697 | Unavailable |
| First frame p50 ms | 211 | 1720 |
| First frame p95 ms | 1730 | 4164 |

35. VERIFIED: direct seeks land correctly fifteen trials.
36. VERIFIED: ruler seeks keep playback active fifteen trials.
37. OBSERVED: detection polls inflate first frame values.
38. INFERRED: perf snapshot invokes add poll latency.
39. UNKNOWN: audio play_at share of invoke time.
40. UNKNOWN: decoder share of first frame time.
41. UNKNOWN: generation invalidation share of invoke time.
42. UNKNOWN: frontend dispatch share of click latency.

## Question Six: Confirmed Production Defects

43. VERIFIED: zero production defects confirmed here.
44. INFERRED: ack divergence window needs product audit.
45. INFERRED: apply flip logic misses non-driver pauses.
46. INFERRED: product pauses flow through driver normally.
47. UNKNOWN: clock pause_at_end store reconciliation completeness.
48. UNKNOWN: hung invoke rollback timeliness beyond sixty seconds.
49. VERIFIED: handler-only trials show zero failures.
50. VERIFIED: direct-invoke trials show four failures.

## Measurement Tables

| Scenario | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Rebuild promotion delivered | 30 | 143 | 598 | 765 |
| Rebuild first frame delivered | 30 | 603 | 2666 | 5314 |
| Paused seek invoke direct | 30 | 14 | 69 | 126 |
| Playing seek invoke direct | 15 | 315 | 697 | 697 |
| Ruler click first frame | 15 | 1720 | 4164 | 4164 |

51. VERIFIED: rebuild first frame tails exceed promotion tails.
52. OBSERVED: tails grow across later trial numbers.
53. INFERRED: memory pressure grows across long runs.
54. UNKNOWN: tail attribution across render stages.

## Launch Record

| Item | Value |
|---|---|
| App pid | 25948 |
| Server pid | 31868 |
| Exe | Debug shell target folder |
| CDP | Port 9222 |
| Static bind | IPv6 loopback port 3000 |

55. VERIFIED: ipc-ready arrives within ten seconds.
56. VERIFIED: CDP answers within ten seconds.
57. VERIFIED: operator seeks contaminate early windows.
58. OBSERVED: focus clicks trigger ruler seeks.
59. INFERRED: canvas picking needs explicit ruler targeting.

## Disposition

60. VERIFIED: cleanup bypass creates divergence condition.
61. VERIFIED: product handler path shows zero failures.
62. INFERRED: original four failures equal harness artifacts.
63. UNKNOWN: exact pre-press store values remain unrecorded.
64. UNKNOWN: paused still presentation timing remains open.
65. UNKNOWN: playing seek stage split remains open.
66. Production code remains untouched during Stage1E.
67. Qualification remains open pending corrected rerun.
68. Rerun needs store capture plus ruler targeting fixes.
