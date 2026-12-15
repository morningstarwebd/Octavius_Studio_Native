# Input Command Frame Correlation

## Verdict

Measurement validity fails for rebuild trials.
Intent delivery succeeds in every rebuild trial.
Promotion fails inside four delivered trials.
Seek stills lack driver path activation here.
Desktop qualification remains open after correlation.

## Launch Record

| Item | Value |
|---|---|
| Exe | D:\octavius-tauri-target\debug\octavius-tauri-shell.exe |
| App pid | 25948 |
| Server pid | 31868 |
| Server bind | IPv6 loopback port 3000 |
| CDP endpoint | 127.0.0.1 port 9222 |
| Ready poll | Second five-second poll |

1. VERIFIED: static server serves frontend on IPv6.
2. VERIFIED: localhost resolves toward IPv6 server.
3. VERIFIED: ipc-ready arrives within ten seconds.
4. VERIFIED: CDP endpoint answers within ten seconds.
5. VERIFIED: stdout tracing captures transport lines.
6. OBSERVED: operator seeks contaminate early trial windows.
7. OBSERVED: operator track addition interrupts early trials.

## Rebuild Trial Classification

| Class | Count |
|---|---|
| Delivered promoted | 26 |
| Delivered not promoted | 4 |
| Input failed no keydown | 0 |
| Input failed no invoke | 0 |

8. VERIFIED: keydown capture fires in all trials.
9. VERIFIED: document focus holds true in trials.
10. VERIFIED: active element equals BODY in trials.
11. VERIFIED: transport sequence increases in failed trials.
12. VERIFIED: failed trials record pause sequence lines. [verify/stage1d-transport-log.txt]
13. VERIFIED: stage5 play samples stay unchanged in failures.
14. INFERRED: handler toggles pause from stuck store state.
15. INFERRED: script pause invokes bypass frontend apply path.
16. INFERRED: optimistic true persists without flip dispatch.
17. UNKNOWN: exact store state at each failed press.
18. VERIFIED: delivered promotions median equals 50 ms.
19. VERIFIED: delivered promotions p95 equals 120 ms.
20. VERIFIED: delivered first frames median equals 80 ms.
21. VERIFIED: delivered first frames p95 equals 148 ms.

## Intent Chain Evidence

22. VERIFIED: capture listener records Space keydown events.
23. VERIFIED: driver toggle converts pending play toward pause.
24. VERIFIED: pause response applies through driver normally.
25. VERIFIED: direct script pause invokes bypass driver apply.
26. OBSERVED: script cleanup pauses use direct invokes.
27. INFERRED: cleanup path creates store divergence cycle.
28. INFERRED: divergence flips toggle direction wrongly.
29. INFERRED: wrong direction explains pause-only failures.
30. UNKNOWN: product paths hit identical divergence frequency.
31. VERIFIED: rollback guard blocks stale resurrection attempts.
32. VERIFIED: rapid toggle trials end consistent in Stage1C.

## Seek Correlation Evidence

| Metric | Paused seek | Playing seek |
|---|---|---|
| Trials | 30 | 15 |
| Invoke p50 ms | 14 | 315 |
| Invoke p95 ms | 69 | 697 |
| Landed correctly | 30 | 15 implied |
| First frame detected | 0 | Not measured |

33. VERIFIED: correlated seeks total forty-five invokes. [verify/stage1d-transport-log.txt]
34. VERIFIED: paused seek lands target every trial.
35. VERIFIED: paused seek presented counter never increments.
36. VERIFIED: transport still renders absent after seeks. [verify/stage1d-transport-log.txt]
37. INFERRED: direct invokes bypass scrubber still trigger.
38. INFERRED: driver-applied seeks would trigger stills.
39. UNKNOWN: paused seek presentation time through driver path.
40. VERIFIED: playing seeks keep playback state true.
41. VERIFIED: playing seek invoke median equals 315 ms.
42. INFERRED: audio play_at work inflates playing seeks.
43. UNKNOWN: decoder stage split per playing seek.

## Stage Timing Evidence

44. OBSERVED: seek still renders complete near 22 ms. [verify/stage1c-transport-log.txt]
45. OBSERVED: seek still renders complete near 46 ms. [verify/stage1c-transport-log.txt]
46. VERIFIED: script detection lags render completion. [verify/stage1c-desktop-results.json]
47. INFERRED: polling cadence inflates first frame tails.
48. INFERRED: JS presentation delays inflate first frame tails.
49. UNKNOWN: decoder reposition time per seek trial.
50. UNKNOWN: queue arrival time per seek trial.
51. UNKNOWN: PTS deviation per presented frame.

## Corrected Rerun Requirements

52. Requirement one: cleanup through Space handler only.
53. Requirement two: verify store state before each trial.
54. Requirement three: click canvas before each press.
55. Requirement four: record keydown plus invoke evidence.
56. Requirement five: record Rust log lines per trial.
57. Requirement six: exclude operator input during runs.
58. Requirement seven: route seeks through driver path.
59. Requirement eight: tag seeks with unique origins.
60. Requirement nine: capture console logs per run.
61. Requirement ten: keep failed trials classified separately.

## Disposition

62. VERIFIED: input delivery succeeds in correlated trials.
63. VERIFIED: four delivered trials lack promotion.
64. INFERRED: store divergence explains delivered failures.
65. VERIFIED: seek lands correctly in correlated trials.
66. INFERRED: still absence follows bypassed driver path.
67. UNKNOWN: product seek presentation timing remains unmeasured.
68. UNKNOWN: rebuild promotion failure root cause remains open.
69. Production code remains untouched during correlation.
70. Qualification remains open pending corrected rerun.
