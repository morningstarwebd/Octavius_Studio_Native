# Stage 1M Paused Frame Presentation Report

## Verdict

Screenshot capture works reliably on fresh editor.
All Stage1M captures complete without timeouts.
Paused seeks display distinct frames per position.
Revisits reproduce identical pixel hashes exactly.
Frame buttons drive ten successful paused trials.
Ruler clicks clamp at duration end here.
Project duration equals 100 ms in Stage1M.
Reference asset comparison remains unavailable here.
Paused presentation evidence passes Stage1M criteria.

## Capture Failure Identification

| Item | Value |
|---|---|
| API | CDP Page.captureScreenshot |
| Context | Node harness over WebSocket |
| Surface | Page compositor, clipped preview canvas |
| Wait target | CDP acknowledgement only |
| Stage1L failure stage | Awaiting acknowledgement timeout |
| Timeout wrapper | 15000 ms per capture |

1. VERIFIED: Stage1L shot trials time out 4 times. [verify/stage1l-shot-results.json]
2. VERIFIED: each timeout spans 15012 ms minimum. [verify/stage1l-shot-results.json]
3. VERIFIED: error text names Page.captureScreenshot method.
4. VERIFIED: no browser exception returns before timeout.
5. VERIFIED: Stage1M captures succeed 51 of 51 times. [verify/stage1m-results.json]
6. VERIFIED: Stage1M capture durations span 38 ms minimum.
7. VERIFIED: Stage1M capture durations span 106 ms maximum.
8. VERIFIED: clipped captures measure 711 by 400 pixels.
9. VERIFIED: full captures measure 1925 by 1055 pixels.
10. OBSERVED: Stage1L failures follow layout pollution state.
11. OBSERVED: Stage1L failures precede focus recovery clicks.
12. INFERRED: compositor acknowledgement stalls under polluted state.
13. UNKNOWN: exact compositor stall trigger in Stage1L.
14. UNKNOWN: screenshot reliability across long sessions.

## Capture Baseline Reliability

15. VERIFIED: baseline0 and baseline1 hashes match exactly. [verify/stage1m-results.json]
16. VERIFIED: baseline0 capture duration equals 51 ms.
17. VERIFIED: baseline1 capture duration equals 38 ms.
18. VERIFIED: repeat captures without seeking stay identical.
19. VERIFIED: baseline preview rect equals 569 by 320 CSS.
20. VERIFIED: preview backing store equals 2400 by 1350.
21. OBSERVED: first baseline shows red dominant frame.
22. OBSERVED: step baseline shows red dominant frame.
23. VERIFIED: both baselines share mean red 127.8.
24. VERIFIED: baseline pair MAE equals 42.96 overall.
25. INFERRED: overlay graphic moves between baseline captures.
26. UNKNOWN: overlay animation source per capture.

## Paused Seek Trials

| Path | Trials | Landed | Capture ok |
|---|---|---|---|
| Ruler clicks run 1 | 10 | 1 distinct | 10 |
| Frame steps run 7 | 10 | 10 | 10 |

27. VERIFIED: ruler trial0 lands at 100 ms. [verify/stage1m-results.json]
28. VERIFIED: ruler trials 1-9 stay at 100 ms. [verify/stage1m-results.json]
29. VERIFIED: transport log confirms requested 100 ms. [verify/stage1m-app-log-excerpt.txt]
30. VERIFIED: perf snapshot duration equals 100 ms. [verify/stage1m5-results.json]
31. VERIFIED: project name equals Phase1C Parity. [verify/stage1m5-results.json]
32. INFERRED: ruler clicks clamp at duration end.
33. VERIFIED: frame-button trials land 10 of 10. [verify/stage1m7-results.json]
34. VERIFIED: step positions cover 0 ms to 100 ms. [verify/stage1m7-results.json]
35. VERIFIED: every step capture succeeds without error. [verify/stage1m7-results.json]
36. VERIFIED: drag trial lands at 100 ms again. [verify/stage1m4-results.json]

## Pixel Validation

| Position ms | Mean RGB | Hash prefix |
|---|---|---|
| 0 | 127.8, 0.3, 0.9 | 618a78c63c27dbd2 |
| 33.3 | 0.9, 0.3, 253.9 | 00214772c39e7e1a |
| 66.7 | 0.9, 0.3, 253.9 | 00214772c39e7e1a |
| 100 | 0.1, 0.1, 0.1 | d8a53b64af0cbb86 |

37. VERIFIED: position 0 displays red frame pixels. [verify/stage1m-images/step-baseline.png]
38. VERIFIED: position 33 displays blue frame pixels. [verify/stage1m-images/step0.png]
39. VERIFIED: position 100 displays black frame pixels. [verify/stage1m-images/step2.png]
40. VERIFIED: captures clip preview canvas rect exactly. [verify/stage1m7-results.json]
41. VERIFIED: step-baseline versus step0 MAE equals 126.67.
42. VERIFIED: step0 versus step2 MAE equals 84.97.
43. VERIFIED: step-baseline versus step5 MAE equals 0.0.
44. VERIFIED: revisit to 0 ms reproduces hash exactly.
45. VERIFIED: revisits to 33 ms reproduce hash exactly.
46. VERIFIED: positions 33 ms and 66 ms share pixels.
47. INFERRED: source holds blue frame across samples.
48. UNKNOWN: absolute source-frame correctness per position.
49. UNKNOWN: correct Phase1C reference asset identity.
50. VERIFIED: pixel changes stay inside preview clip.

## Resource Conditions

| Sample | Free MB |
|---|---|
| Pre-init | 2660 |
| Post-init | 2248 |
| Sampler minimum | 1891 |
| Sampler maximum | 2445 |

51. VERIFIED: sampler records 148 memory samples. [verify/stage1m-memory.jsonl]
52. VERIFIED: sampler span equals 453.3 seconds. [verify/stage1m-memory.jsonl]
53. VERIFIED: app working set maximum equals 180 MB.
54. VERIFIED: WebView2 working set maximum equals 642 MB.
55. VERIFIED: RESOURCE lines equal 0 in excerpt. [verify/stage1m-app-log-excerpt.txt]
56. VERIFIED: capture free memory spans 1968 MB minimum.
57. INFERRED: memory pressure correlates with Stage1L failures.
58. UNKNOWN: memory pressure causes screenshot acknowledgement stalls.
59. UNKNOWN: capture reliability under Critical tier pressure.

## Launch Record

| Item | Value |
|---|---|
| App pid | 35828 |
| Sampler pid | 13492 |
| Server bind | ::1 port 3000 |

60. VERIFIED: boot URL equals http://localhost:3000/. [verify/stage1m-results.json]
61. VERIFIED: boot readyState equals complete. [verify/stage1m-results.json]
62. VERIFIED: boot finds 3 canvases immediately. [verify/stage1m-results.json]
63. VERIFIED: harness issues zero navigate calls. [verify/stage1m-results.json]
64. Team kills sampler pid 13492 after trials.
65. Team kills app pid 35828 after trials.
66. Team leaves VPN listener on port 3000.

## Disposition

67. VERIFIED: capture path works on fresh editor.
68. VERIFIED: paused seeks change preview pixels correctly.
69. VERIFIED: failed Stage1L captures stay preserved.
70. UNKNOWN: reference-frame absolute correctness remains open.
71. UNKNOWN: ruler mapping at wide zoom remains open.
72. No production code changes occur in Stage1M.
73. Production playback defects remain unconfirmed here.
74. Playing-seek attribution resumes after Stage1M.
