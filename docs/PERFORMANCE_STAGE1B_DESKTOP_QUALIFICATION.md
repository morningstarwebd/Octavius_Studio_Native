# Performance Stage 1B Desktop Qualification

## Status

Desktop qualification remains incomplete after attempts.
Zero desktop repetitions produced latency samples.
Harness results substitute for zero desktop measurements.
User reported smooth video play during manual run.
Team verified zero smoothness measurements from user run.
Team changed no optimistic acknowledgement code here.
Team changed no history code here.
Team changed no snapshot architecture code here.
Team changed no command threading code here.

## CDP Failure Diagnosis

| Evidence | Value | Source |
|---|---|---|
| Running shell pid | 46624 | Process table |
| Running shell start | 07:37:39 | Process table |
| Running shell path | octavius-tauri-target debug exe | Process table |
| Running shell command line | Bare exe path only | Process table |
| CDP probe result | Connection failed | 9222 json probe |
| Second launch pid | 25412 | Spawn record |
| Second launch outcome | Death near forty-five seconds | Alive polls |
| Third launch pid | 37724 | Spawn record |
| Third launch outcome | Death near six seconds | Alive polls |
| User shell after attempts | Alive pid 46624 | Process table |

1. Running instance lacks remote debugging arguments.
2. Running instance command line shows bare path.
3. CDP scripts require shell launch with CDP.
4. Qual script states CDP requirement in header. [verify/integrated-qual-live.mjs:6]
5. Scripts fetch page targets from port 9222. [verify/integrated-qual-live.mjs:17]
6. Second launch used same profile folder.
7. Second launch produced zero CDP responses.
8. Second launch produced zero startup probe logs.
9. Third launch used separate profile folder.
10. Third launch produced zero CDP responses.
11. Third launch produced zero startup probe logs.
12. User window closure remains possible explanation.
13. Existing instance contention remains possible explanation.
14. Death cause lacks direct log evidence.
15. User instance survived both launch attempts.

## Startup Log Access

16. Startup probe writes logs under Temp folder. [apps/desktop/src-tauri/src/startup_probe.rs:95]
17. User instance log shows window shown stage. [C:/Users/jishu/AppData/Local/Temp/octavius-startup-46624.log]
18. User instance log shows ipc ready stage. [C:/Users/jishu/AppData/Local/Temp/octavius-startup-46624.log]
19. Window shown time equals 6139 ms. [C:/Users/jishu/AppData/Local/Temp/octavius-startup-46624.log]
20. IPC ready time equals 6822 ms. [C:/Users/jishu/AppData/Local/Temp/octavius-startup-46624.log]
21. Tracing writes to process stdout only. [apps/desktop/src-tauri/src/app.rs:416]
22. Team holds zero stdout access from user launch.
23. Startup logs cover startup stages only.
24. Startup logs cover zero transport timings.

## Instrumentation Inventory

| Timestamp point | Status | Code point |
|---|---|---|
| Intent received frontend | Log line only | native-transport-driver.ts:145 |
| Optimistic ack applied | No timestamp | native-transport-driver.ts:564 |
| Invoke started | Stage5 sample start | native-transport-driver.ts:148 |
| Invoke completed | Stage5 sample end | native-transport-driver.ts:153 |
| Rust command entered | No span timing | playback.rs:146 |
| Preroll armed | Tracing log line | transport.rs:188 |
| Playback promoted | Tracing log line | transport.rs:261 |
| Ring frame ready | Counter only | playback_clock.rs:209 |
| First frame presented | Frontend counter | webgpu-preview-canvas.tsx:371 |
| Pause transition done | Tracing log line | transport.rs:315 |

25. Intent log lines carry no timestamp values.
26. Ack code carries no recorded duration.
27. Router timing records invoke execution duration.
28. Router timing records zero queued duration.
29. Rust transport commands lack span timing code.
30. Preroll arm logs emit through tracing subscriber.
31. Promotion logs emit through tracing subscriber.
32. Pause logs emit through tracing subscriber.
33. Perf snapshot exposes per-stage frame stats. [apps/desktop/src-tauri/src/commands/preview.rs:692]
34. Perf snapshot requires invoke channel access.
35. Stage5 export requires invoke channel access. [apps/editor-ui/src/features/editor/bridge/stage5-telemetry.ts:152]
36. Click correlation id spans frontend plus Rust logs.
37. Click timestamps exist in zero code points.

## Reliable Collection Method

38. Reliable method launches one shell instance only.
39. Launch sets WebView2 CDP environment variable first.
40. Launch command sets remote debugging port 9222.
41. Method waits CDP json endpoint response.
42. Method selects tauri localhost page target.
43. Method evaluates invokes through page context.
44. Method sends Space key events through CDP Input.
45. Method polls transport snapshot after each intent.
46. Method reads perf snapshot counters after each rep.
47. Method records missing samples per rep explicitly.
48. Method keeps user instance untouched during runs.

## Desktop Measurement Table

| Scenario | Reps done | Ack p50 | Promotion p50 | First frame p50 | Status |
|---|---|---|---|---|---|
| Play | 0 of 30 | Unavailable | Unavailable | Unavailable | Blocked |
| Pause | 0 of 30 | Unavailable | Unavailable | Unavailable | Blocked |
| Rapid toggle | 0 of 30 | Unavailable | Unavailable | Unavailable | Blocked |
| Play during rebuild | 0 of 30 | Unavailable | Unavailable | Unavailable | Blocked |
| Seek then play | 0 of 30 | Unavailable | Unavailable | Unavailable | Blocked |

49. Desktop p95 values remain unavailable.
50. Desktop p99 values remain unavailable.
51. Desktop maximum values remain unavailable.
52. Desktop failure counts remain unavailable.
53. Harness medians stay below one millisecond.
54. Harness values exclude real IPC time.
55. Harness values exclude real Rust time.
56. Harness values exclude real presentation time.

## Baseline Comparison

| Run | Date | Samples | Median FPS | Max FPS |
|---|---|---|---|---|
| Integrated qual baseline | 2026-12-08 | 15 | 17.647 | 23.453 |
| Current desktop run | 2026-12-15 | 0 | Unavailable | Unavailable |

57. Baseline report records fifteen playback samples. [verify/integrated-qual/report.json]
58. Baseline median achieved fps equals 17.647.
59. Baseline maximum achieved fps equals 23.453.
60. Current run produced zero playback samples.
61. Before after delta remains uncomputable.
62. User smoothness report lacks numeric backing.
63. User smoothness report contradicts zero measured fault claims.
64. Team treats smoothness report as unverified input.

## Raw Attempt Data

65. Probe one returned connection failure text.
66. Probe two returned connection failure text.
67. Launch one spawned pid 25412.
68. Launch one polls showed alive fourteen tries.
69. Launch one polls showed dead after forty-five seconds.
70. Launch two spawned pid 37724.
71. Launch two polls showed dead after six seconds.
72. Startup log search found zero logs for launch pids.
73. User pid 46624 stayed alive after attempts.
74. CDP json endpoint stayed down after attempts.

## Exact Remaining Blockers

75. Blocker one: running instance lacks CDP port.
76. Blocker two: second instance launch dies early.
77. Blocker three: stdout logs stay inside user terminal.
78. Blocker four: stage5 export needs invoke channel.
79. Blocker five: perf snapshot needs invoke channel.
80. Blocker six: handler timestamps exist in zero places.
81. Blocker seven: Rust transport spans exist in zero places.
82. Blocker eight: separate profile loads empty project.
83. Blocker nine: shared profile risks user session state.
84. Blocker ten: combined launch method needs user relaunch.

## Qualification Verdict Basis

85. Desktop reps completions equal zero of one-hundred-fifty.
86. Desktop latency samples completions equal zero.
87. CDP diagnosis evidence supports launch requirement finding.
88. Instrumentation gaps block per-stage attribution.
89. Qualification passes zero acceptance conditions yet.
90. Qualification remains open pending CDP launch run.
