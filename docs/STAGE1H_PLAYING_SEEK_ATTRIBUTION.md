# Stage 1H Playing Seek Attribution

## Verdict

Paused still presentation stands verified.
Playing seek latency remains unattributed.
Audio cursor differences show no invoke effect.
Near cursor case remains unreachable here.
Decoder split remains unmeasured per trial.

## Question One: Paused Display

| Evidence | Count |
|---|---|
| Screenshot hash changed | 30 of 30 |
| Presented delta nonzero | 0 of 30 |
| Landed correctly | 30 of 30 |

1. VERIFIED: preview pixels change after paused seeks. [verify/stage1g-results.json]
2. VERIFIED: presented counter misses still presentations. [verify/stage1g-results.json]
3. VERIFIED: counter increments only in delivery loop. [apps/desktop/src-tauri/src/preview_loop/perf.rs:114]
4. VERIFIED: stills send through separate stream path. [apps/desktop/src-tauri/src/state/render.rs:444]
5. INFERRED: canvas displays still pixels after seeks.
6. UNKNOWN: presented PTS values per paused trial.

## Question Three: Latency Accumulation

| Metric | p50 ms | p95 ms | Max ms |
|---|---|---|---|
| Direct seek invoke Stage1E | 315 | 697 | 697 |
| Ruler invoke Stage1H far | 291 | 1328 | 1328 |
| Ruler invoke Stage1H near | 331 | 2186 | 2186 |
| Click to first frame | 649 | 2166 | 2979 |

7. VERIFIED: invoke medians cluster near 300 ms.
8. VERIFIED: invoke tails reach beyond 1000 ms.
9. VERIFIED: first frame lags invoke completion.
10. OBSERVED: screenshot changes follow seeks directly.
11. INFERRED: presentation lag follows invoke completion.
12. UNKNOWN: frontend handler duration per click.
13. UNKNOWN: IPC duration separate from Rust time.
14. UNKNOWN: gate wait duration per seek.
15. UNKNOWN: gate hold duration per seek.

## Question Four: Audio Contribution

16. VERIFIED: play_at runs inside seek gate hold. [apps/desktop/src-tauri/src/state/transport.rs:417]
17. VERIFIED: cursor diffs trigger session seek calls. [rust/engine/crates/octavius-playback/src/audio_session.rs:2530]
18. VERIFIED: session seek publishes plans synchronously. [rust/engine/crates/octavius-playback/src/audio_session.rs:2562]
19. VERIFIED: audio cursor stays zero in fixture trials. [verify/stage1h-results.json]
20. VERIFIED: near cursor diffs median equals 358 ms.
21. VERIFIED: far cursor diffs median equals 447 ms.
22. VERIFIED: near invoke median equals 331 ms.
23. VERIFIED: far invoke median equals 291 ms.
24. INFERRED: cursor diff magnitude lacks invoke effect.
25. INFERRED: session seek runs in every trial here.
26. UNKNOWN: plan publication duration per seek.
27. UNKNOWN: no-seek fast path invoke duration.
28. UNKNOWN: audio effect under heavy projects.

## Question Five: Decoder Contribution

29. VERIFIED: fetch max statistic reaches 3.27 seconds. [verify/stage1g-results.json]
30. VERIFIED: window rebuild lines follow seek lines. [verify/stage1h-transport-log.txt]
31. VERIFIED: first frame lines carry decoded PTS values. [verify/stage1h-transport-log.txt]
32. OBSERVED: decoder windows rebuild after far seeks.
33. INFERRED: cold windows inflate early seek trials.
34. UNKNOWN: decoder reposition duration per trial.
35. UNKNOWN: provider delivery duration per trial.
36. UNKNOWN: queue arrival duration per trial.

## Question Seven: PTS Alignment

37. VERIFIED: landed positions equal requested targets. [verify/stage1h-transport-log.txt]
38. VERIFIED: playback stays active after seeks. [verify/stage1h-results.json]
39. VERIFIED: screenshot changes follow ruler clicks. [verify/stage1h-results.json]
40. UNKNOWN: presented PTS deviation per trial.
41. UNKNOWN: audio cursor deviation per trial.
42. UNKNOWN: stale frame count per seek trial.

## Question Eight: Defects Versus Gaps

| Finding | Class |
|---|---|
| Counter misses still presentations | Instrumentation defect |
| Playing seek invoke latency | Unexplained measurement |
| Audio attribution | Unproven hypothesis |
| Decoder attribution | Unproven hypothesis |
| PTS deviation | Instrumentation gap |
| Near cursor case | Unreachable via ruler |

43. VERIFIED: counter defect masks still presentations.
44. VERIFIED: zero new product defects confirmed here.
45. INFERRED: gate work dominates invoke duration.
46. UNKNOWN: exact gate operation shares.
47. UNKNOWN: heavy project latency behavior.

## Launch Record

| Item | Value |
|---|---|
| App pid | 22148 |
| Server pid | 24688 |
| Exe | Debug shell target folder |
| Static bind | IPv6 loopback port 3000 |
| CDP endpoint | Port 9222 |

48. VERIFIED: ipc-ready arrives within ten seconds.
49. VERIFIED: CDP answers within ten seconds.
50. VERIFIED: audio clip setup succeeds via dispatch.
51. VERIFIED: audio cursor advances during playback.
52. OBSERVED: operator seeks contaminate early windows.

## Disposition

53. VERIFIED: paused presentation works through canvas.
54. VERIFIED: counter blind spot explains zero deltas.
55. UNKNOWN: playing seek stage attribution remains open.
56. UNKNOWN: presented PTS alignment remains open.
57. Production code remains untouched during Stage1H.
58. Qualification remains open pending stage timing runs.
