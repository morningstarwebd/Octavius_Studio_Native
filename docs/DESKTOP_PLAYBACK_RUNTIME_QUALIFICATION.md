# Desktop Playback Runtime Qualification

## Verdict

Real desktop playback lacks full qualification here.
Typical play pause timings pass local thresholds.
Rebuild plus seek outliers still exceed thresholds.
Four promotion failures remain unexplained here.
Operator heavy project behavior remains untested here.

## Launch Failure Resolution

| Item | Value |
|---|---|
| Port 3000 IPv4 owner | EonVPNRoutingService.exe |
| Port 3000 IPv6 owner | Team python server |
| Debug URL | http://localhost:3000 |
| Failure page | ERR_EMPTY_RESPONSE |
| Resolution | IPv6 loopback static server |

1. VERIFIED: port 3000 IPv4 owner equals VPN service.
2. VERIFIED: VPN process start equals 09:24:53.
3. VERIFIED: VPN service serves zero frontend content.
4. VERIFIED: HTTP probe receives closed connection.
5. VERIFIED: screenshot shows ERR_EMPTY_RESPONSE page state.
6. VERIFIED: debug URL equals localhost port 3000. [apps/desktop/src-tauri/tauri.conf.json:7]
7. VERIFIED: team server binds IPv6 loopback port 3000.
8. VERIFIED: localhost resolves toward IPv6 server.
9. VERIFIED: localhost probe returns HTTP 200 status.
10. VERIFIED: localhost page title equals Octavius Studio.
11. VERIFIED: team killed zero VPN processes here.
12. VERIFIED: team changed zero repository configuration here.

## Launch Record

| Field | Value |
|---|---|
| Exe | D:\octavius-tauri-target\debug\octavius-tauri-shell.exe |
| Working directory | Repository root |
| GStreamer PATH | C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin |
| CDP env | WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS port 9222 |
| Measurement pid | 26804 |
| First measurement pid | 27596 |
| Static server pid | 31868 |
| Ready at poll | Second five-second poll |
| Stdout log | stage1c-app-stdout2.log temp copy |

13. VERIFIED: ipc-ready arrives within ten seconds.
14. VERIFIED: CDP endpoint answers within ten seconds.
15. VERIFIED: startup log records window shown stage.
16. VERIFIED: startup log records ipc-ready stage.
17. OBSERVED: earlier bare launches lacked GStreamer PATH.
18. OBSERVED: earlier CDP launches lacked frontend server.
19. INFERRED: page load failure blocked boot ping earlier.
20. INFERRED: boot ping absence preserved window-only state.

## Readiness Milestones

| Milestone | Status | Evidence |
|---|---|---|
| Frontend boot completion | VERIFIED | ipc-ready startup log |
| Rust IPC invocation | VERIFIED | Transport invokes respond |
| Play command acceptance | VERIFIED | Promotion polls succeed |
| Preroll completion | OBSERVED | Fresh path skips preroll |
| Clock promotion | VERIFIED | Playing polls succeed |
| First decoded frame | INFERRED | Presented counter only |
| First presented frame | VERIFIED | Presented counter increments |
| Audio playback start | UNKNOWN | Clip carries no audio |
| Pause completion | VERIFIED | Clock stop polls succeed |
| Seek completion | VERIFIED | Playhead lands on target |

21. VERIFIED: fresh play logs show preroll_render false. [verify/stage1c-transport-log.txt]
22. VERIFIED: promotion logs show audio inactive state. [verify/stage1c-transport-log.txt]
23. UNKNOWN: audio start timing lacks audio clips.
24. UNKNOWN: decoded frame timing lacks decoder timestamps.
25. VERIFIED: presented counter increments after play presses.
26. VERIFIED: presented counter stops after pause polls.

## Measurement Method

27. VERIFIED: trials use real desktop application.
28. VERIFIED: trials use real Space key events.
29. VERIFIED: trials use real Rust transport invokes.
30. VERIFIED: trials poll real transport snapshots.
31. VERIFIED: trials poll real presented counters.
32. VERIFIED: fixture clip equals clip663.mp4 file.
33. VERIFIED: fixture duration equals 663071 ms.
34. VERIFIED: fixture size equals 320 by 240 pixels.
35. OBSERVED: first run lost clip through store divergence.
36. OBSERVED: frontend persist overwrote Rust clip once.
37. VERIFIED: second setup syncs localStorage before reload.
38. VERIFIED: second setup retains clip across reload.
39. INFERRED: light fixture understates heavy project costs.
40. INFERRED: operator project costs remain unmeasured here.

## Play Measurements

| Metric | n | p50 ms | p95 ms | p99 ms | Max ms |
|---|---|---|---|---|---|
| Press to promotion | 30 | 43 | 73 | 126 | 126 |
| Press to first frame | 30 | 57 | 178 | 609 | 609 |

41. VERIFIED: play promotion median equals 43 ms.
42. VERIFIED: play promotion maximum equals 126 ms.
43. VERIFIED: first frame median equals 57 ms.
44. VERIFIED: first frame p95 equals 178 ms.
45. OBSERVED: first frame tail reaches 609 ms once.
46. INFERRED: fresh snapshot path drives fast medians.

## Pause Measurements

| Metric | n | p50 ms | p95 ms | p99 ms | Max ms |
|---|---|---|---|---|---|
| Press to clock stop | 30 | 62 | 123 | 158 | 158 |
| Frames after stop | 30 | 0 | 0 | 0 | 0 |

47. VERIFIED: pause clock stop median equals 62 ms.
48. VERIFIED: pause clock stop maximum equals 158 ms.
49. VERIFIED: zero frames present after stop polls.
50. OBSERVED: pause latency stays below operator range.
51. INFERRED: anchor freeze removes extrapolation tail.
52. UNKNOWN: audible stop timing lacks audio fixture.

## Rapid Toggle Measurements

| Metric | Value |
|---|---|
| Cycles | 30 |
| Final mismatches | 0 |
| Errors | 0 |

53. VERIFIED: rapid cycles end paused every time.
54. VERIFIED: stale failures produce zero resurrection.
55. OBSERVED: toggle gaps equal 150 ms each.
56. UNKNOWN: faster toggle rates remain untested here.

## Rebuild Play Measurements

| Metric | n | p50 ms | p95 ms | p99 ms | Max ms |
|---|---|---|---|---|---|
| Press to promotion | 26 | 134 | 558 | 661 | 661 |
| Press to first frame | 26 | 118 | 643 | 736 | 736 |

57. VERIFIED: rebuild promotion failures equal four trials.
58. VERIFIED: rebuild trials total thirty attempted trials.
59. VERIFIED: rebuild promotion median equals 134 ms.
60. VERIFIED: rebuild promotion p95 equals 558 ms.
61. OBSERVED: failed trials exceed four second polls.
62. INFERRED: snapshot rebuild contention delays promotion.
63. UNKNOWN: precise rebuild lock holder per failure.
64. VERIFIED: failures stay recorded without exclusion.

## Seek Measurements

| Scenario | Metric | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Seek then play | Seek invoke | 17 | 173 | 239 |
| Seek then play | Promotion | 151 | 598 | 778 |
| Seek then play | First frame | 211 | 1730 | 2232 |
| Seek during play | Seek invoke | 95 | 308 | 381 |

65. VERIFIED: seek invoke lands playhead at 5000 ms.
66. VERIFIED: seek then play errors equal one trial.
67. VERIFIED: seek first frame p95 equals 1730 ms.
68. VERIFIED: seek during playback errors equal zero.
69. VERIFIED: seek during playback lands near 5100 ms.
70. OBSERVED: seek presentation tail exceeds promotion tail.
71. INFERRED: decoder seek cost drives first frame tail.
72. UNKNOWN: playhead drag smoothness remains untested.

## Synchronization Findings

73. VERIFIED: playhead lands correctly after seeks.
74. VERIFIED: zero frames present after pause stops.
75. VERIFIED: rapid toggles end in consistent states.
76. OBSERVED: first frame tails diverge from promotion.
77. INFERRED: presentation lags clock during seeks.
78. UNKNOWN: playhead deviation samples lack execution.
79. UNKNOWN: stale frame counts lack direct counters.
80. OBSERVED: pause snapshots show audio parked true. [verify/stage1c-transport-log.txt]
81. VERIFIED: fixture audio state stays inactive throughout.
82. INFERRED: audio sync claims lack fixture coverage.

## Failure Classification

| Failure | Count | Class |
|---|---|---|
| Promotion timeout rebuild scenario | 4 | OBSERVED |
| Promotion timeout seek scenario | 1 | OBSERVED |
| First frame tail over 1000 ms | Several | OBSERVED |
| Transport poll timeouts | 5 total | OBSERVED |
| Final state mismatches | 0 | VERIFIED |

83. VERIFIED: five promotion trials exceed poll bounds.
84. VERIFIED: zero rapid toggle trials mismatch finals.
85. OBSERVED: failures cluster inside rebuild plus seek paths.
86. INFERRED: snapshot plus decoder costs drive clustering.
87. UNKNOWN: exact lock holder per failed trial.
88. UNKNOWN: operator heavy project failure rates.

## Remaining Blockers

89. Blocker one: audio fixture lacks any audio track.
90. Blocker two: playhead drag trials lack implementation.
91. Blocker three: deviation metric lacks frame PTS capture.
92. Blocker four: stale frame metric lacks counter exposure.
93. Blocker five: heavy operator project remains untested.
94. Blocker six: rebuild failure root cause stays inferred.
95. Blocker seven: VPN occupancy persists on IPv4 loopback.
96. Blocker eight: debug URL depends on external server.

## Final Verdict

97. VERIFIED: desktop launch reaches ipc-ready reliably now.
98. VERIFIED: typical play promotion beats 200 ms.
99. VERIFIED: typical pause stop beats 200 ms.
100. OBSERVED: rebuild plus seek tails exceed 500 ms.
101. OBSERVED: five promotion trials fail outright.
102. UNKNOWN: operator environment latency after fixes.
103. Real desktop playback lacks full qualification here.
104. Light fixture playback passes typical latency checks.
105. Heavy path playback failures block full qualification.
