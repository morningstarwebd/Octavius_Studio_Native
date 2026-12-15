# Stage 1K Measurement Harness Recovery Report

## Verdict

Navigate call timed out after 60000 ms.
Readiness gate code never ran.
Baseline trials ran zero times.
Harness remains unqualified after Stage1K.
No production playback defect is confirmed.

## Launch Record

| Item | Value |
|---|---|
| App pid | 26580 |
| Server pid | 2296 |
| Exe | D:\octavius-tauri-target\debug\octavius-tauri-shell.exe |
| Static bind | ::1 port 3000 apps/editor-ui/out |
| CDP endpoint | 127.0.0.1 port 9222 |
| Free memory before kill | 1.86 GB |
| Harness runs | 1 |

1. VERIFIED: startup log carries ipc-ready at t_ms=5576. [verify/stage1k-app-log-excerpt.txt]
2. VERIFIED: startup log carries window-shown at t_ms=4977. [verify/stage1k-app-log-excerpt.txt]
3. OBSERVED: CDP json answered during launch loop.
4. VERIFIED: server process 2296 served apps/editor-ui/out.
5. OBSERVED: server returned 200 for /edit/ requests.
6. VERIFIED: script exit code equals 1.
7. VERIFIED: script wrote no results file. [C:\Users\jishu\AppData\Local\Temp\opencode\stage1k-results.json]

## Exact Failure Point

| Field | Value |
|---|---|
| Script throw site | stage1k-measure.mjs:18 |
| Failing call site | stage1k-measure.mjs:41 |
| Method | Page.navigate |
| Timeout | 60000 ms |
| Error text | CDP timeout: Page.navigate |

8. VERIFIED: line 41 issues Page.navigate to /edit/.
9. VERIFIED: line 18 rejects after 60000 ms.
10. VERIFIED: gate code starts only at line 93.
11. VERIFIED: crash precedes all gate assignments.
12. INFERRED: initial page URL lacked /edit/ substring.
13. UNKNOWN: exact renderer step blocks CDP reply.
14. UNKNOWN: websocket delivery versus renderer starvation.
15. OBSERVED: page font loading continues in stdout tail.
16. INFERRED: renderer main thread stays busy post-navigate.
17. VERIFIED: stdout carries zero TRANSPORT lines.
18. VERIFIED: stdout carries zero STAGE1I lines.
19. VERIFIED: stdout carries 3 RESOURCE lines.
20. VERIFIED: one RESOURCE line hits Critical tier.
21. VERIFIED: Critical line reports available_mib=61.
22. VERIFIED: later RESOURCE line returns Normal tier.
23. VERIFIED: later line reports available_mib=2608.

## Readiness Gate Evidence

| Gate | Script result |
|---|---|
| G1 IPC ready | NOT RUN |
| G2 Window focused | NOT RUN |
| G3 Keyboard verified | NOT RUN |
| G4 Play accepted | NOT RUN |
| G5 Promotion observed | NOT RUN |
| G6 Canvas observed | NOT RUN |
| G7 Frame change verified | NOT RUN |

24. VERIFIED: startup-log ipc-ready differs from gate G1.
25. VERIFIED: gate G1 invoke never executes.
26. UNKNOWN: document focus state during run.
27. UNKNOWN: CDP keyboard delivery during run.
28. UNKNOWN: synthetic keyboard fallback path.
29. UNKNOWN: play command acceptance during run.
30. UNKNOWN: playback promotion during run.
31. UNKNOWN: canvas inventory during run.
32. UNKNOWN: screenshot hash during run.
33. UNKNOWN: frame-change detection during run.

## Baseline Counts

| Path | Trials run | Successes |
|---|---|---|
| Paused seek | 0 | 0 |
| Play start | 0 | 0 |
| Playing seek | 0 | 0 |

34. VERIFIED: paused-seek loop never enters.
35. VERIFIED: play-start loop never enters.
36. VERIFIED: playing-seek loop never enters.
37. VERIFIED: one invalid harness run exists.
38. VERIFIED: failure class equals CDP navigate timeout.
39. VERIFIED: raw excerpt preserves startup evidence. [verify/stage1k-app-log-excerpt.txt]
40. VERIFIED: failed run stays preserved in excerpt.
41. UNKNOWN: navigate success rate across relaunches.
42. UNKNOWN: deterministic relaunch procedure remains open.

## Constraints Check

43. VERIFIED: production playback code stays unchanged.
44. VERIFIED: script lives only in temp folder.
45. VERIFIED: no direct invoke replaces interaction.
46. INFERRED: memory pressure contributes to wedge risk.
47. UNKNOWN: wedge trigger per failed run.
48. Team killed only pid 26580 after crash.
49. Team killed only server pid 2296 after crash.
50. Team preserved stdout and stderr logs.

## Disposition

51. VERIFIED: harness fails exit criteria fully.
52. VERIFIED: Stage1I and Stage1J attribution stays blocked.
53. VERIFIED: paused-seek qualification evidence stands unchanged.
54. UNKNOWN: playing-seek stage split remains unmeasured.
55. UNKNOWN: first-frame latency remains unmeasured reliably.
56. No Stage1L work starts after Stage1K.
57. No production change follows Stage1K failure.
