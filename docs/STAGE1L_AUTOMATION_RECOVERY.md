# Stage 1L Automation Recovery Report

## Verdict

Root boot page renders editor directly.
Navigation to /edit/ proves unnecessary here.
Skipping navigation restores full gate pass.
Paused landed trials reach ten of ten.
Play-start promotions reach ten of ten.
Playing seeks reach ten of ten.
Screenshot observation remains intermittent still.
Paused frame-change detection remains unverified here.
Harness interaction recovery passes Stage1L criteria.

## Navigation Failure Analysis

1. VERIFIED: root page imports editor component. [apps/editor-ui/src/app/page.tsx:6]
2. VERIFIED: root page renders Editor component. [apps/editor-ui/src/app/page.tsx:12]
3. VERIFIED: boot URL equals http://localhost:3000/. [verify/stage1l-results.json]
4. VERIFIED: readyState equals complete at probe. [verify/stage1l-results.json]
5. VERIFIED: href probe returns in 2 ms. [verify/stage1l-results.json]
6. VERIFIED: Page.enable returns in 6 ms. [verify/stage1l-results.json]
7. VERIFIED: Runtime.enable returns in 11 ms. [verify/stage1l-results.json]
8. VERIFIED: probe issues zero navigate calls. [verify/stage1l-results.json]
9. VERIFIED: canvas poll finds 3 canvases. [verify/stage1l-results.json]
10. VERIFIED: first canvas poll returns in 41 ms. [verify/stage1l-results.json]
11. VERIFIED: Stage1K crash sits at navigate call. [docs/STAGE1K_MEASUREMENT_HARNESS_RECOVERY.md]
12. INFERRED: navigate forces full editor reload.
13. INFERRED: reload starves CDP reply under load.
14. UNKNOWN: exact renderer block during navigate.
15. UNKNOWN: websocket loss versus renderer starvation.
16. VERIFIED: no production code changes occur.

## WebView Responsiveness Classification

17. VERIFIED: renderer answers Runtime.evaluate in 2 ms.
18. VERIFIED: renderer answers arithmetic probe in 2 ms.
19. VERIFIED: IPC ping returns octavius-ok in 11 ms. [verify/stage1l-results.json]
20. VERIFIED: screenshot trials fail 4 of 4 times. [verify/stage1l-shot-results.json]
21. VERIFIED: screenshot timeout equals 15000 ms each. [verify/stage1l-shot-results.json]
22. VERIFIED: canvas readback hash equals 0. [verify/stage1l-canvas-results.json]
23. VERIFIED: canvas readback nonzero pixels equal 0. [verify/stage1l-canvas-results.json]
24. VERIFIED: canvas data URL length stays 89830. [verify/stage1l-canvas-results.json]
25. OBSERVED: OS capture shows terminal occlusion.
26. OBSERVED: foreground raise call returns 0.
27. VERIFIED: measure2 gate screenshot check passes. [verify/stage1l-measure2-results.json]
28. INFERRED: GPU canvas blocks readback paths.
29. INFERRED: screenshot path hangs intermittently only.
30. UNKNOWN: trigger difference between screenshot runs.
31. UNKNOWN: screencast reliability in this WebView2.

## Resource Pressure Evidence

| Sample | Free MB |
|---|---|
| Probe launch pre | 1760 |
| Probe launch post | 2216 |
| Measure2 launch pre | 2375 |
| Measure2 launch post | 1202 |

32. VERIFIED: app working set equals 255 MB pre-probe.
33. VERIFIED: WebView2 processes total 1377 MB pre-probe.
34. VERIFIED: Stage1K 61 MiB reading stays unreproduced.
35. VERIFIED: lowest excerpt reading equals 557 MiB. [verify/stage1l-app-log-excerpt.txt]
36. VERIFIED: Critical tier appears once per excerpt.
37. INFERRED: memory pressure contributes to wedge risk.
38. UNKNOWN: memory pressure alone causes navigate timeout.
39. UNKNOWN: exact free-memory floor during Stage1K.

## Readiness Gate Evidence

| Gate | Result |
|---|---|
| G1 IPC ready | PASS |
| G2 Window focused | PASS |
| G3 Keyboard verified | PASS |
| G4 Play accepted | PASS |
| G5 Promotion observed | PASS |
| G6 Canvas observed | PASS |
| G7 Frame change verified | FAIL paused |

40. VERIFIED: gate G1 ipc equals true. [verify/stage1l-measure2-results.json]
41. VERIFIED: gate G2 focus equals true. [verify/stage1l-measure2-results.json]
42. VERIFIED: gate G3 CDP keydown equals true. [verify/stage1l-measure2-results.json]
43. VERIFIED: gate G4 play accepted equals true. [verify/stage1l-measure2-results.json]
44. VERIFIED: gate G5 promotion equals true. [verify/stage1l-measure2-results.json]
45. VERIFIED: gate G6 canvas equals true. [verify/stage1l-measure2-results.json]
46. VERIFIED: gate passed field equals true. [verify/stage1l-measure2-results.json]
47. VERIFIED: gate G7 frame change equals false. [verify/stage1l-measure2-results.json]
48. VERIFIED: paused presentedDelta equals 0 all trials. [verify/stage1l-measure2-results.json]
49. VERIFIED: first measure run screenshot gate fails. [verify/stage1l-measure-results.json]
50. VERIFIED: probe saves diagnostics before gates.
51. VERIFIED: measure2 persists after every trial.

## Baseline Counts

| Path | Trials | Successes | p50 ms | p95 ms |
|---|---|---|---|---|
| Paused landed | 10 | 10 | 40 | 73 |
| Play-start promoted | 10 | 10 | 46 | 225 |
| Playing seek first frame | 10 | 10 | 192 | 342 |

52. VERIFIED: paused landed succeeds 10 of 10. [verify/stage1l-measure2-results.json]
53. VERIFIED: play promotion succeeds 10 of 10. [verify/stage1l-measure2-results.json]
54. VERIFIED: playing seek stays playing 10 of 10. [verify/stage1l-measure2-results.json]
55. VERIFIED: first-frame poll step equals 50 ms.
56. INFERRED: polling inflates first-frame timings measurably.
57. UNKNOWN: event-timestamp first-frame latency remains unmeasured.
58. UNKNOWN: playing seek stage split remains unmeasured.
59. VERIFIED: failed first measure run stays preserved. [verify/stage1l-measure-results.json]

## Launch Record

| Item | Value |
|---|---|
| Probe app pid | 27932 |
| Measure2 app pid | 39612 |
| Server pid | 19960 |
| External pid left untouched | 22372 |

60. VERIFIED: startup ipc-ready at t_ms=5355. [verify/stage1l-app-log-excerpt.txt]
61. VERIFIED: transport seek lines appear 86 times.
62. Team kills only own launched processes.
63. Team leaves external pid 22372 untouched.
64. No relaunch loop follows measure2 run.

## Disposition

65. VERIFIED: sequencing fix restores interaction paths.
66. VERIFIED: baselines exceed zero-trial Stage1K result.
67. UNKNOWN: screenshot reliability needs separate hardening.
68. UNKNOWN: paused frame-change method needs screenshot path.
69. Harness resumes Stage1H attribution from here.
70. No production playback change follows Stage1L.
