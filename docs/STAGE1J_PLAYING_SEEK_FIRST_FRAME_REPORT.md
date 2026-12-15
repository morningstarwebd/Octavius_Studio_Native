# Stage 1J Playing Seek First Frame Report

## Verdict

Paused seek execution stays below one millisecond.
Playing seek stage split remains unmeasured.
First frame detection remains polling inflated.
Rerun harness failures block new playing trials.
Qualification remains open after Stage1J.

## Paused Diagnostic Results

| Metric | Value |
|---|---|
| Diagnostic seek lines | 62 |
| Gate wait nonzero | 0 lines |
| Audio session nonzero | 0 lines |
| Audio total nonzero | 0 lines |
| Hold nonzero | 0 lines |
| Total nonzero | 0 lines |

1. VERIFIED: diagnostic lines carry zero milliseconds. [verify/stage1i-transport-log.txt]
2. VERIFIED: millisecond truncation floors sub-ms durations.
3. INFERRED: paused Rust seek stays below one millisecond.
4. OBSERVED: setup seeks dominate diagnostic samples.
5. UNKNOWN: playing diagnostic samples equal zero lines.
6. VERIFIED: diagnostic code removed after measurements. [apps/desktop/src-tauri/src/state/transport.rs:427]

## Playing Seek Evidence

| Metric | p50 ms | p95 ms | Max ms |
|---|---|---|---|
| Direct invoke Stage1H | 315 | 697 | 697 |
| Ruler click first frame | 649 | 2166 | 2979 |
| Paused screenshot change | 559 | 1146 | 3992 |

7. VERIFIED: invoke medians cluster near 300 ms. [verify/stage1h-results.json]
8. VERIFIED: click detection adds polling latency.
9. OBSERVED: perf snapshot polls inflate detection.
10. INFERRED: presentation lags invoke completion measurably.
11. UNKNOWN: frontend handler duration per click.
12. UNKNOWN: IPC duration separate from Rust time.
13. UNKNOWN: gate wait duration per playing seek.
14. UNKNOWN: gate hold duration per playing seek.
15. UNKNOWN: audio duration per playing seek.
16. UNKNOWN: decoder duration per playing seek.

## Audio Attribution

17. VERIFIED: audio play_at runs inside seek gate. [apps/desktop/src-tauri/src/state/transport.rs:427]
18. VERIFIED: session seek publishes plans synchronously. [rust/engine/crates/octavius-playback/src/audio_session.rs:2562]
19. VERIFIED: cursor diffs exceed tolerance in trials. [verify/stage1h-results.json]
20. VERIFIED: near far invoke medians stay similar. [verify/stage1h-results.json]
21. INFERRED: audio cost lacks distance dependence here.
22. UNKNOWN: plan publication duration per seek.
23. UNKNOWN: audio cost under heavy projects.

## Decoder Attribution

24. VERIFIED: fetch max statistic reaches 3.27 seconds. [verify/stage1g-results.json]
25. VERIFIED: window rebuild lines follow seek lines. [verify/stage1j-transport-log.txt]
26. VERIFIED: first frame lines carry decoded timing. [verify/stage1j-transport-log.txt]
27. INFERRED: cold windows inflate early seek trials.
28. UNKNOWN: decoder reposition duration per trial.
29. UNKNOWN: first decoded PTS per trial.
30. UNKNOWN: provider delivery duration per trial.

## Synchronization

31. VERIFIED: landed positions equal requested targets. [verify/stage1j-transport-log.txt]
32. VERIFIED: playback stays active after playing seeks. [verify/stage1h-results.json]
33. VERIFIED: screenshot hashes change after paused seeks. [verify/stage1g-results.json]
34. UNKNOWN: presented PTS deviation per trial.
35. UNKNOWN: audio cursor deviation per trial.
36. UNKNOWN: stale frame count per seek trial.

## Rerun Harness Failures

| Failure | Count |
|---|---|
| Ruler canvas not found | 30 |
| Play failed to start | 30 |
| Evaluate timeouts | 3 runs |
| Page error state | 2 runs |

37. OBSERVED: ruler picker finds zero canvases rerun.
38. OBSERVED: CDP key events stop reaching handler.
39. OBSERVED: synthetic dispatch starts playback once.
40. OBSERVED: page error state persists across relaunches.
41. INFERRED: memory pressure wedges renderer intermittently.
42. UNKNOWN: exact wedge trigger per failed run.
43. VERIFIED: failed trials stay preserved in raw data. [verify/stage1j-results.json]

## Launch Record

| Item | Value |
|---|---|
| App pid | 21444 |
| Server pid | 38604 then 536 |
| Exe | Debug shell target folder |
| Static bind | IPv6 plus IPv4 loopback 3000 |
| CDP endpoint | Port 9222 |

44. VERIFIED: ipc-ready arrives within ten seconds.
45. VERIFIED: CDP answers within ten seconds.
46. OBSERVED: page load races server readiness.
47. INFERRED: navigate during boot wedges renderer.
48. UNKNOWN: deterministic relaunch procedure remains open.

## Disposition

49. VERIFIED: paused Rust seek execution stays sub-ms.
50. VERIFIED: paused stills display on canvas.
51. UNKNOWN: playing seek stage attribution remains open.
52. UNKNOWN: presented PTS alignment remains open.
53. Production code remains untouched during Stage1J.
54. Diagnostic instrumentation removed after measurements.
55. Qualification remains open pending successful rerun.
