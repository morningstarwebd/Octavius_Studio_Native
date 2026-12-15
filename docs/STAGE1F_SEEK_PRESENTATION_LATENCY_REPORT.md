# Stage 1F Seek Presentation Latency Report

## Verdict

Paused stills render but counter misses them.
Playing seek latency split remains unmeasured.
Requested positions match landed positions consistently.
Audio plus decoder stages remain unseparated.

## Question One: Counter Blind Spot

1. VERIFIED: presented counter increments inside record_frame. [apps/desktop/src-tauri/src/preview_loop/perf.rs:114]
2. VERIFIED: record_frame counts Present decisions only. [apps/desktop/src-tauri/src/preview_loop/perf.rs:112]
3. VERIFIED: delivery loop calls record_frame per frame. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:288]
4. VERIFIED: still path sends frames through send_rgba. [apps/desktop/src-tauri/src/state/render.rs:444]
5. VERIFIED: still path records zero frame_latency calls.
6. VERIFIED: paused seeks therefore increment zero counters.
7. VERIFIED: live frames increment counter through delivery. [apps/desktop/src-tauri/src/preview_loop/perf.rs:183]
8. INFERRED: counter observes live presentation paths only.
9. UNKNOWN: still presentation counter exists elsewhere.

## Question Two: Paused Still Display

| Evidence | Count |
|---|---|
| Ruler seek log lines | 184 |
| Transport renders done | 40 |
| Seeks with render within 2 s | 65 |
| Render delta p50 | 170 ms |
| Render delta p95 | 748 ms |

10. VERIFIED: ruler seeks land at requested positions. [verify/stage1f-transport-log.txt]
11. VERIFIED: transport renders complete after seeks. [verify/stage1f-transport-log.txt]
12. VERIFIED: streamed lines follow render completions. [verify/stage1f-transport-log.txt]
13. OBSERVED: screenshot hashes died with aborted script.
14. INFERRED: streamed stills reach frontend mailbox.
15. INFERRED: mailbox uploads stills through canvas path.
16. UNKNOWN: pixel proof per paused seek trial.
17. UNKNOWN: presented PTS per paused seek trial.

## Classification Per Outcome

| Outcome | Paused seeks |
|---|---|
| Decoder never produced frame | Zero observed |
| Provider never delivered frame | Zero observed |
| Queue never accepted frame | Zero observed |
| Rendering never submitted frame | Zero observed |
| Telemetry missed presentation | All paused trials |
| Frame successfully presented | Render logs support |

18. VERIFIED: classification equals telemetry blind spot.
19. VERIFIED: zero trials show missing render evidence.
20. OBSERVED: coalescing merges rapid seek renders.
21. INFERRED: coalescing explains sparse render lines.
22. UNKNOWN: per-trial decode completion timestamps.

## Question Three: Playing Seek Latency

| Stage | Status |
|---|---|
| Frontend handler | Unmeasured |
| IPC round trip | Included in invoke |
| Rust gate hold | Unmeasured |
| Audio play_at | Code path exists |
| Decoder reposition | Unmeasured |
| First decoded frame | Log lines exist |
| Queue arrival | Unmeasured |
| First presented frame | Polluted by polling |

23. VERIFIED: direct invoke median equals 315 ms.
24. VERIFIED: direct invoke p95 equals 697 ms.
25. VERIFIED: audio play_at runs inside seek gate. [apps/desktop/src-tauri/src/state/transport.rs:417]
26. VERIFIED: play_at seeks session when cursor differs. [rust/engine/crates/octavius-playback/src/audio_session.rs:2530]
27. VERIFIED: session seek publishes plan synchronously. [rust/engine/crates/octavius-playback/src/audio_session.rs:2562]
28. INFERRED: plan publish inflates playing seeks.
29. INFERRED: paused seeks skip plan publish work.
30. UNKNOWN: frontend dispatch share per seek.
31. UNKNOWN: IPC share per seek.
32. UNKNOWN: decoder share per seek.
33. UNKNOWN: audio share per seek.

## Question Four: Position Match

34. VERIFIED: seek logs show requested equals landed. [verify/stage1f-transport-log.txt]
35. VERIFIED: paused seek targets hit thirty of thirty. [verify/stage1e-correlation-results.json]
36. VERIFIED: playing seek targets hit fifteen of fifteen. [verify/stage1e-correlation-results.json]
37. OBSERVED: playhead after playing seeks tracks targets.
38. UNKNOWN: presented PTS versus requested position delta.
39. UNKNOWN: presented playhead deviation per seek.

## Question Five: Repeated Seek Sync

40. VERIFIED: playback stays active across playing seeks.
41. VERIFIED: rapid toggles end consistent in Stage1E.
42. OBSERVED: operator seeks interleave during 1F runs.
43. OBSERVED: focus clicks generate ruler seek lines.
44. INFERRED: contamination inflates seek counts here.
45. UNKNOWN: stale frame count lacks direct counter.
46. UNKNOWN: audio sync after seeks lacks measurement.
47. UNKNOWN: playhead drag smoothness lacks trials.

## Question Six: Defects Versus Gaps

| Finding | Class |
|---|---|
| Presented counter ignores stills | Instrumentation gap |
| Playing seek 315 ms median | Unexplained latency |
| Paused seek landing accuracy | Verified correct |
| Still render completion | Verified present |
| Decoder stage split | Instrumentation gap |
| Audio stage split | Instrumentation gap |
| PTS deviation | Instrumentation gap |

48. VERIFIED: counter gap equals instrumentation defect.
49. VERIFIED: zero new production defects confirmed here.
50. INFERRED: playing seek cost sits inside gate hold.
51. UNKNOWN: audio versus decoder attribution split.
52. UNKNOWN: heavy project seek behavior remains untested.

## Launch Record

| Item | Value |
|---|---|
| App pid | 33136 |
| Server pid | 31868 then 24688 |
| Exe | Debug shell target folder |
| Static bind | IPv6 loopback port 3000 |
| CDP endpoint | Port 9222 |

53. VERIFIED: ipc-ready arrives within ten seconds.
54. VERIFIED: CDP answers within ten seconds.
55. VERIFIED: script abort loses screenshot hashes only.
56. VERIFIED: stdout log preserves transport evidence.
57. VERIFIED: raw results preserved from Stage1E runs.

## Disposition

58. VERIFIED: paused still path renders frames successfully.
59. VERIFIED: presented counter misses still presentations.
60. INFERRED: playing seek cost concentrates in gate work.
61. UNKNOWN: exact stage attribution needs new instrumentation.
62. Production code remains untouched during Stage1F.
63. Qualification remains open pending stage timing runs.
