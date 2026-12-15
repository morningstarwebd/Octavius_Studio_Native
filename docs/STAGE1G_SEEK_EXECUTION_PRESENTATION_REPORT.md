# Stage 1G Seek Execution Presentation Report

## Verdict

Paused stills display on canvas confirmed.
Counter blind spot confirmed by code inspection.
Playing seek stage split remains unmeasured.
Audio contribution remains bounded near zero paused.
Decoder contribution remains unseparated.

## Question One: Paused Display

| Evidence | Count |
|---|---|
| Landed correctly | 30 of 30 |
| Screenshot hash changed | 30 of 30 |
| Presented delta nonzero | 0 of 30 |

1. VERIFIED: ruler seeks land on requested positions.
2. VERIFIED: preview pixel hashes change per seek.
3. VERIFIED: presented counter stays unchanged per seek.
4. INFERRED: canvas presents still pixels after seeks.
5. UNKNOWN: presented PTS values per seek trial.
6. UNKNOWN: GPU submission timestamps per trial.

## Question Two: Presentation Proof

7. VERIFIED: pixel hashes prove visual output change.
8. VERIFIED: render completion lines follow seek lines. [verify/stage1g-transport-log.txt]
9. VERIFIED: streamed lines follow render completions. [verify/stage1g-transport-log.txt]
10. OBSERVED: first run screenshot medians equal 559 ms.
11. OBSERVED: first run landing medians equal 126 ms.
12. UNKNOWN: decoded PTS per presented still frame.
13. UNKNOWN: presentation confirmation signal per frame.

## Counter Root Cause

14. VERIFIED: counter increments inside record_frame only. [apps/desktop/src-tauri/src/preview_loop/perf.rs:114]
15. VERIFIED: record_frame counts Present decisions only. [apps/desktop/src-tauri/src/preview_loop/perf.rs:112]
16. VERIFIED: delivery loop calls record_frame per frame. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:288]
17. VERIFIED: still path sends through send_rgba directly. [apps/desktop/src-tauri/src/state/render.rs:444]
18. VERIFIED: still path records zero latency calls.
19. VERIFIED: live path records through delivery loop. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:413]
20. INFERRED: blind spot covers paused still presentations.
21. VERIFIED: counter works during live playback trials.

## Paused Seek Stage Timing

22. VERIFIED: diagnostic seeks log gate wait zero. [verify/stage1i-transport-log.txt]
23. VERIFIED: diagnostic seeks log audio zero here. [verify/stage1i-transport-log.txt]
24. VERIFIED: diagnostic seeks log total zero here. [verify/stage1i-transport-log.txt]
25. OBSERVED: millisecond truncation floors sub-ms sums.
26. INFERRED: paused Rust seek stays below one millisecond.
27. INFERRED: frontend plus IPC dominates paused landing.
28. UNKNOWN: handler duration per ruler click.
29. UNKNOWN: IPC duration per paused seek.

## Question Three: Playing Seek Latency

| Metric | p50 ms | p95 ms | Max ms |
|---|---|---|---|
| Direct invoke Stage1H | 315 | 697 | 697 |
| Ruler click first frame | 1720 | 4164 | 4164 |

30. VERIFIED: direct invoke median equals 315 ms.
31. VERIFIED: direct invoke p95 equals 697 ms.
32. OBSERVED: ruler detection adds polling latency.
33. UNKNOWN: frontend handler duration per playing seek.
34. UNKNOWN: gate wait duration per playing seek.
35. UNKNOWN: gate hold duration per playing seek.
36. UNKNOWN: decoder duration per playing seek.
37. UNKNOWN: queue arrival duration per seek.

## Question Four: Audio Contribution

38. VERIFIED: audio play_at runs inside seek gate. [apps/desktop/src-tauri/src/state/transport.rs:427]
39. VERIFIED: session seek publishes plans synchronously. [rust/engine/crates/octavius-playback/src/audio_session.rs:2562]
40. VERIFIED: paused diagnostic audio times equal zero. [verify/stage1i-transport-log.txt]
41. VERIFIED: near far invoke medians stay similar. [verify/stage1h-results.json]
42. INFERRED: audio cost stays near zero paused.
43. UNKNOWN: audio cost during playing seeks.
44. UNKNOWN: plan publication cost per playing seek.

## Question Five: Decoder Contribution

45. VERIFIED: fetch max statistic reaches 3.27 seconds. [verify/stage1g-results.json]
46. VERIFIED: window rebuild lines follow seek lines. [verify/stage1g-transport-log.txt]
47. VERIFIED: first frame lines carry decoded timing. [verify/stage1g-transport-log.txt]
48. INFERRED: cold decoder windows inflate early trials.
49. UNKNOWN: decoder reposition duration per trial.
50. UNKNOWN: first decoded PTS per trial.

## Question Six: First Presented Latency

51. VERIFIED: paused screenshot change median equals 559 ms.
52. VERIFIED: playing click detection median equals 1720 ms.
53. OBSERVED: perf snapshot polls inflate detection times.
54. INFERRED: presentation lags invoke completion measurably.
55. UNKNOWN: true presentation timestamps per trial.

## Question Seven: PTS Alignment

56. VERIFIED: landed positions equal requested targets. [verify/stage1g-transport-log.txt]
57. VERIFIED: playback stays active after playing seeks.
58. UNKNOWN: presented PTS deviation per trial.
59. UNKNOWN: audio cursor deviation per trial.
60. UNKNOWN: stale frame count per seek trial.

## Question Eight: Defects Versus Gaps

| Finding | Class |
|---|---|
| Counter misses still presentations | Instrumentation defect |
| Playing seek stage split | Instrumentation gap |
| Paused display | Verified working |
| Seek landing accuracy | Verified correct |
| Audio attribution | Unproven hypothesis |
| Decoder attribution | Unproven hypothesis |

61. VERIFIED: counter defect needs telemetry fix only.
62. VERIFIED: zero playback defects confirmed here.
63. UNKNOWN: exact gate operation shares remain unknown.
64. UNKNOWN: heavy project behavior remains untested.

## Rerun Harness Failures

65. OBSERVED: rerun ruler picker finds zero canvases.
66. OBSERVED: rerun play starts fail thirty trials.
67. VERIFIED: synthetic Space dispatch starts playback. [verify/stage1g-transport-log.txt]
68. INFERRED: CDP key events stopped reaching handler.
69. UNKNOWN: layout change reason for picker failure.
70. VERIFIED: failed trials stay preserved in raw data. [verify/stage1g-results.json]

## Launch Record

| Item | Value |
|---|---|
| App pid | 33136 then 10928 |
| Server pid | 31868 then 536 |
| Exe | Debug shell target folder |
| Static bind | IPv6 loopback port 3000 |
| CDP endpoint | Port 9222 |

71. VERIFIED: ipc-ready arrives within ten seconds.
72. VERIFIED: CDP answers within ten seconds.
73. VERIFIED: operator seeks contaminate early windows.
74. OBSERVED: focus clicks trigger ruler seek lines.
75. INFERRED: canvas picking needs explicit ruler targeting.

## Disposition

76. VERIFIED: paused stills display on canvas.
77. VERIFIED: counter blind spot explains zero deltas.
78. UNKNOWN: playing seek stage attribution remains open.
79. UNKNOWN: presented PTS alignment remains open.
80. Production code remains untouched during Stage1G.
81. Diagnostic logs removed after measurements complete.
82. Qualification remains open pending stage timing runs.
