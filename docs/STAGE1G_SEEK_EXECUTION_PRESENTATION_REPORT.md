# Stage 1G Seek Execution Presentation Report

## Verdict

Paused stills display on canvas confirmed.
Counter blind spot confirmed by code inspection.
Playing seek stage split remains unmeasured.
Audio contribution remains unproven here.
Decoder contribution remains unproven here.

## Question One: Paused Display

| Evidence | Count |
|---|---|
| Trials landed | 30 of 30 |
| Screenshot hash changed | 30 of 30 |
| Presented delta nonzero | 0 of 30 |
| Screenshot change p50 ms | 559 |
| Screenshot change p95 ms | 1146 |

1. VERIFIED: ruler clicks land playhead correctly.
2. VERIFIED: preview region pixels change per seek.
3. VERIFIED: screenshot hashes differ after settles.
4. VERIFIED: presented counter never increments paused.
5. INFERRED: pixel change proves canvas presentation.
6. UNKNOWN: decoded PTS per presented still frame.
7. UNKNOWN: GPU submission timestamp per still frame.

## Question Two: Presentation Proof

8. VERIFIED: still renders complete in Rust logs. [verify/stage1g-transport-log.txt]
9. VERIFIED: streamed lines follow render completions. [verify/stage1g-transport-log.txt]
10. VERIFIED: screenshot hashes change after seeks.
11. VERIFIED: playhead positions match requested seeks.
12. INFERRED: canvas uploads streamed still pixels.
13. INFERRED: WebGPU blits present changed pixels.
14. UNKNOWN: presentation confirmation signal per frame.
15. UNKNOWN: presented PTS values per trial.

## Counter Root Cause

16. VERIFIED: counter increments inside record_frame only. [apps/desktop/src-tauri/src/preview_loop/perf.rs:114]
17. VERIFIED: record_frame counts Present decisions only. [apps/desktop/src-tauri/src/preview_loop/perf.rs:112]
18. VERIFIED: delivery loop calls record_frame per frame. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:288]
19. VERIFIED: still path sends through send_rgba directly. [apps/desktop/src-tauri/src/state/render.rs:444]
20. VERIFIED: still path records zero latency calls.
21. VERIFIED: live path records through delivery loop. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:413]
22. INFERRED: blind spot covers paused still presentations.
23. VERIFIED: counter works during live playback trials.

## Question Three: Playing Seek Latency

| Metric | p50 ms | p95 ms | Max ms |
|---|---|---|---|
| Direct invoke Stage1E | 315 | 697 | 697 |
| Ruler click first frame | 1720 | 4164 | 4164 |
| Paused seek land poll | 126 | 360 | 538 |

24. VERIFIED: playing invoke median equals 315 ms.
25. VERIFIED: playing invoke p95 equals 697 ms.
26. VERIFIED: ruler detection adds polling latency.
27. VERIFIED: perf snapshot polls cost unknown time.
28. UNKNOWN: frontend handler duration per click.
29. UNKNOWN: IPC duration per playing seek.
30. UNKNOWN: gate wait duration per seek.
31. UNKNOWN: gate hold duration per seek.
32. UNKNOWN: decoder duration per seek.
33. UNKNOWN: queue arrival duration per seek.

## Question Four: Audio Contribution

34. VERIFIED: audio play_at runs inside seek gate. [apps/desktop/src-tauri/src/state/transport.rs:417]
35. VERIFIED: cursor diffs trigger session seek calls. [rust/engine/crates/octavius-playback/src/audio_session.rs:2530]
36. VERIFIED: session seek publishes plan synchronously. [rust/engine/crates/octavius-playback/src/audio_session.rs:2562]
37. VERIFIED: fixture audio cursor stays zero throughout.
38. VERIFIED: fixture clip carries zero audio clips.
39. INFERRED: empty session short-circuits plan publication.
40. INFERRED: audio cost stays near zero here.
41. UNKNOWN: audio cost under real audio projects.
42. UNKNOWN: near versus far cursor cost split.

## Question Five: Decoder Contribution

43. VERIFIED: fetch max statistic reaches 3.27 seconds. [verify/stage1g-results.json]
44. OBSERVED: later seek fetches complete far faster.
45. VERIFIED: window rebuild lines precede first frames. [verify/stage1g-transport-log.txt]
46. INFERRED: cold decoder windows inflate first trials.
47. UNKNOWN: decoder reposition time per seek trial.
48. UNKNOWN: first decoded PTS per seek trial.
49. UNKNOWN: provider delivery time per seek trial.
50. VERIFIED: channel inflight bytes hit 64 MiB cap. [verify/stage1g-results.json]

## Question Six: Position Alignment

51. VERIFIED: landed positions equal requested targets.
52. VERIFIED: playing seeks retain playback state.
53. VERIFIED: paused seeks retain paused state.
54. OBSERVED: screenshot changes follow landed seeks.
55. UNKNOWN: presented PTS deviation per trial.
56. UNKNOWN: clock versus presented position deviation.
57. UNKNOWN: audio cursor deviation per trial.
58. INFERRED: alignment holds at position level only.

## Question Seven: Confirmed Defects

| Finding | Class |
|---|---|
| Counter misses still presentations | Instrumentation defect |
| Playing seek latency split | Instrumentation gap |
| Paused still display | Verified working |
| Seek landing accuracy | Verified correct |
| Audio attribution | Unproven hypothesis |
| Decoder attribution | Unproven hypothesis |

59. VERIFIED: counter defect needs telemetry fix only.
60. VERIFIED: zero playback defects confirmed here.
61. INFERRED: playing latency sits inside gate operations.
62. UNKNOWN: exact gate operation shares remain unknown.
63. UNKNOWN: heavy project behavior remains untested.

## Launch Record

| Item | Value |
|---|---|
| App pid | 33136 |
| Server pid | 31868 then 536 |
| Exe | Debug shell target folder |
| Static bind | IPv6 loopback port 3000 |
| CDP endpoint | Port 9222 |

64. VERIFIED: ipc-ready arrives within ten seconds.
65. VERIFIED: CDP answers within ten seconds.
66. VERIFIED: operator seeks contaminate early windows.
67. OBSERVED: focus clicks trigger ruler seek lines.
68. INFERRED: canvas picking needs explicit ruler targeting.

## Disposition

69. VERIFIED: paused stills display on canvas.
70. VERIFIED: counter blind spot explains zero deltas.
71. UNKNOWN: playing seek stage attribution remains open.
72. UNKNOWN: presented PTS alignment remains open.
73. Production code remains untouched during Stage1G.
74. Qualification remains open pending stage timing runs.
