# Rebuild Seek Latency Isolation

## Verdict

Normal play pause paths pass local thresholds.
Rebuild failures trace to missing intents.
Seek tails trace past render completion.
Root causes per failed trial stay partially unknown.
Desktop qualification remains unproven overall.

## Failure Window Evidence

| Time UTC | Event |
|---|---|
| 04:36:24.326 | UPDATE_CLIP applied revision 12 |
| 04:36:24.347 | Pause seq 303 logged |
| 04:36:26.448 | SET_TOOL dispatch logged |
| 04:36:26.486 | ADD_TRACK dispatch logged |
| 04:36:26.507 | ADD_CLIP dispatch logged |
| 04:36:32.526 | Pause seq 304 logged |

1. VERIFIED: failed windows contain zero play lines. [verify/stage1c-failure-window.log]
2. VERIFIED: failed windows contain pause lines only.
3. VERIFIED: operator actions appear inside measurement windows.
4. VERIFIED: ruler seek lines carry operator origin values. [verify/stage1c-transport-log.txt]
5. VERIFIED: track addition lines appear mid measurement run. [verify/stage1c-failure-window.log]
6. OBSERVED: Space presses produce zero Rust logs.
7. INFERRED: focus loss routes Space away from handler.
8. INFERRED: operator clicks steal focus during trials.
9. UNKNOWN: frontend console receives Space events or not.
10. UNKNOWN: handler entry occurs during failed trials.

## Rebuild Scenario Analysis

11. VERIFIED: successful rebuild promotions median 134 ms.
12. VERIFIED: successful rebuild promotions p95 558 ms.
13. VERIFIED: failed rebuild trials equal four of thirty.
14. VERIFIED: failed trials show zero play invocations.
15. VERIFIED: successful trials show play within milliseconds.
16. OBSERVED: edit dispatch precedes each trial closely. [verify/stage1c-failure-window.log]
17. OBSERVED: snapshot invalidation follows each edit dispatch.
18. INFERRED: stale snapshots preserve fast promotion paths.
19. INFERRED: promotion failures reflect intent delivery loss.
20. INFERRED: snapshot rebuild contention lacks direct proof.
21. UNKNOWN: snapshot clone hold time per failed trial.
22. UNKNOWN: provider open time per failed trial.
23. UNKNOWN: font build time per failed trial.
24. VERIFIED: snapshot timing traces stay in memory only.
25. VERIFIED: stdout logs carry zero snapshot build lines.

## Seek Stage Analysis

26. VERIFIED: seek invoke paused median equals 17 ms.
27. VERIFIED: seek invoke playing median equals 95 ms.
28. VERIFIED: still request to done spans near 22 ms. [verify/stage1c-transport-log.txt]
29. VERIFIED: still request to done spans near 46 ms. [verify/stage1c-transport-log.txt]
30. VERIFIED: script first frame p95 equals 1730 ms.
31. OBSERVED: render completion precedes script detection.
32. INFERRED: polling plus presentation delay inflates tails.
33. INFERRED: perf snapshot polls add measurement latency.
34. INFERRED: CPU pressure delays JS frame presentation.
35. UNKNOWN: decoder reposition time per seek trial.
36. UNKNOWN: queue arrival time per seek trial.
37. UNKNOWN: channel delivery time per seek trial.
38. UNKNOWN: PTS deviation per presented frame.

## Synchronization Findings

39. VERIFIED: pause stops present counter growth fully.
40. VERIFIED: rapid toggles end consistent thirty of thirty.
41. VERIFIED: seek during playback lands near target.
42. OBSERVED: playhead after seek equals 5100 ms median.
43. INFERRED: fence blocks pre-seek frames after presentation.
44. UNKNOWN: stale frame count lacks direct counter.
45. UNKNOWN: playhead drag smoothness lacks any trial.
46. UNKNOWN: audio stop latency lacks audio fixture.
47. UNKNOWN: audio start latency lacks audio fixture.

## Corrected Rerun Procedure

48. Procedure one: focus timeline canvas before trials.
49. Procedure two: disable operator input during trials.
50. Procedure three: capture frontend console logs raw.
51. Procedure four: capture perf snapshot stages per trial.
52. Procedure five: capture transport logs per trial.
53. Procedure six: poll presented counters at 25 ms.
54. Procedure seven: add ruler drag mouse trials.
55. Procedure eight: add audio fixture clip trials.
56. Procedure nine: keep failed trials in distributions.
57. Procedure ten: report timeout counts beside latencies.

## Remaining Blockers

58. Blocker one: intent delivery lacks confirmation channel.
59. Blocker two: snapshot stage timings lack log export.
60. Blocker three: decoder stage timings lack per-trial capture.
61. Blocker four: presented PTS lacks per-trial capture.
62. Blocker five: operator interference lacks prevention mechanism.
63. Blocker six: heavy project fixture lacks coverage.
64. Blocker seven: audio fixture lacks any audio track.

## Disposition

65. VERIFIED: normal paths pass local latency thresholds.
66. VERIFIED: rebuild failures show missing intent evidence.
67. INFERRED: focus loss explains missing intent trials.
68. OBSERVED: seek render completes far faster than detection.
69. UNKNOWN: decoder versus presentation split per seek.
70. Production playback code remains untouched here.
71. Qualification remains open pending controlled rerun.
