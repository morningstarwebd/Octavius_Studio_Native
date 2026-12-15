# Testing Architecture Audit

## Scope

Team changed zero production code here.
Team changed zero playback code here.
Audit covers test paths plus observation paths.
Audit marks desktop runtime claims as unproven.
Window appearance proves zero operational readiness.

## Execution Inventory

| Suite | Runner | Entry point | Environment |
|---|---|---|---|
| Frontend unit contract | Node tsx test runner | apps/editor-ui/tests | Fake hosts plus real modules |
| Frontend typecheck | tsc noEmit | apps/editor-ui package script | Static types only |
| Frontend production build | Next build script | build-tauri.mjs | Memory heavy workers |
| Shell lib tests | Cargo test lib | src-tauri lib target | Seeded in-process AppState |
| Shell IPC boundary tests | Tauri mock webview | ipc_boundary_tests.rs | Mock IPC transport |
| Engine crate tests | Cargo test per crate | rust/engine crates | Pure reducer logic |
| Export parity tests | Cargo test crate | rust/export tests | Golden file comparisons |
| CDP desktop scripts | Node raw CDP | verify integrated scripts | Running shell required |
| Bridge wiring gate | Node gate script | CI workflow always on | Source text scan |
| Canonical parity CI | Cargo test filtered | Path filtered workflow | Golden text contracts |

1. Frontend tests count equals 381 files.
2. Frontend relevant run equals 469 tests.
3. Frontend fake host files equal 25 files.
4. Frontend source assert files equal 141 files.
5. Source assert tests dominate frontend contract shape.
6. Fake host tests dominate transport behavior shape.
7. Real WebView tests equal zero frontend files.
8. Real clock tests equal zero frontend files.
9. CI workflows equal two workflow files only.
10. CI runs zero frontend behavior suites.
11. CI runs zero Rust transport suites.
12. CI gates cover wiring plus text parity only.

## Playback Path Coverage Map

| Stage | Frontend test | Rust test | Desktop CDP | Gap |
|---|---|---|---|---|
| Button handler | Source text asserts | None | Possible | No timing proof |
| Local ack state | Fake invoke timing | None | Possible | No render proof |
| IPC invoke | Fake host records | Mock webview | Real path | Notauri runtime proof |
| Rust dispatch | None | Seeded AppState | Real path | No IPC proof |
| Preroll promote | None | Seeded promotion | Real path | No frame proof |
| Clock tick | Fake transport snapshots | Direct tick calls | Real thread | No thread proof |
| Frame decode | None | Real provider tests | Real GStreamer | Partial proof |
| Frame delivery | Fake frame objects | Fake providers | Real channel | No channel proof |
| Frame present | Fake identity gate | None | Real canvas | No GPU proof |
| Playhead derive | Real anchor module | Engine pure tests | Real anchor path | Partial proof |
| Audio session | Fake invoke records | Unit session tests | Real device | No device proof |

13. Handler stage lacks behavior test coverage.
14. Ack stage proves local state timing only.
15. IPC stage splits across two mock levels.
16. Rust stage proves state transitions in-process.
17. Clock stage proves math without thread timing.
18. Decode stage proves providers without presentation.
19. Delivery stage proves gate logic without channel.
20. Presentation stage proves zero GPU upload timing.
21. Audio stage proves zero device output timing.
22. End to end stage lacks automated coverage.
23. CDP scripts cover path manually per session.
24. CDP scripts require pre-launched shell instance.

## Frontend Test Classification

25. Transport driver tests use fake Tauri host. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:105]
26. Fake host records invokes without Rust runtime. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:85]
27. Anchor tests use real anchor derivation module. [apps/editor-ui/tests/native-playhead-anchor-contract.test.ts:32]
28. Anchor tests use fake host event delivery. [apps/editor-ui/tests/native-playhead-anchor-contract.test.ts:106]
29. Frame identity tests use real gate module. [apps/editor-ui/tests/preview-frame-identity.test.ts:10]
30. Frame identity tests fabricate frame identities manually. [apps/editor-ui/tests/preview-frame-identity.test.ts:39]
31. Drag regression tests simulate render timing numerically. [apps/editor-ui/tests/native-preview-drag-regression.test.ts:14]
32. Playback tick cost tests assert source shapes. [apps/editor-ui/tests/playback-tick-cost-contract.test.ts:5]
33. Preview contract tests assert wiring constraints. [apps/editor-ui/tests/native-preview-contract.test.ts:8]
34. Header pending tests assert source text inclusion. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:890]
35. Source assert tests prove presence not behavior.
36. Fake host tests prove frontend logic only.
37. Real module tests prove derivation math only.
38. Zero frontend tests launch WebView2 renderer.
39. Zero frontend tests measure presentation timing.
40. Zero frontend tests measure IPC round trip.

## Rust Test Classification

41. Transport tests call AppState methods directly. [apps/desktop/src-tauri/src/tests/transport_tests.rs:19]
42. Seeded app builds store without Tauri runtime. [apps/desktop/src-tauri/src/tests/helpers.rs:14]
43. Promotion helper calls production promotion function. [apps/desktop/src-tauri/src/tests/helpers.rs:37]
44. IPC boundary tests use mock webview invokes. [apps/desktop/src-tauri/src/tests/ipc_boundary_tests.rs:81]
45. Ping test proves mock IPC routing only. [apps/desktop/src-tauri/src/tests/ipc_boundary_tests.rs:81]
46. Clock tests read waker generation directly. [apps/desktop/src-tauri/src/playback_clock.rs:283]
47. Preroll tests promote without render worker.
48. Frame tests use fake in-memory providers.
49. Dissolve test uses real decoded sources. [apps/desktop/src-tauri/src/media_providers/tests/slot_tests.rs:268]
50. Dissolve failure repeats deterministically across runs.
51. Dissolve deviation value equals 7.204 both runs.
52. Dissolve failure classifies as product expectation mismatch.
53. Research tests read source file text directly. [apps/desktop/src-tauri/src/browser/research_start.rs:479]
54. Research failures follow moved function names.
55. Research failures follow moved closure file paths.
56. Research failures classify as source assertion rot.
57. Perception failure passes isolated rerun cleanly.
58. Perception failure classifies as load timing flake.
59. Full suite failures equal five cases total.
60. Transport failures equal zero cases total.

## Startup IPC Trace

61. Main function calls shell run entry only. [apps/desktop/src-tauri/src/main.rs:5]
62. Run installs tracing subscriber to stdout. [apps/desktop/src-tauri/src/app.rs:416]
63. Run installs startup probe before builder. [apps/desktop/src-tauri/src/startup_probe.rs:94]
64. Builder registers ping command handler. [apps/desktop/src-tauri/src/app.rs:71]
65. Setup spawns workers before window shows. [apps/desktop/src-tauri/src/startup_probe.rs:67]
66. Window shown stage precedes IPC ready stage. [apps/desktop/src-tauri/src/startup_probe.rs:67]
67. Frontend boot dispatches load project locally. [apps/editor-ui/src/features/editor/editor.tsx:106]
68. Frontend boot calls reportBootReady after load. [apps/editor-ui/src/features/editor/editor.tsx:109]
69. Boot ready invokes octavius_ping command. [apps/editor-ui/src/features/editor/bridge/native-event-bridge.ts:124]
70. Ping handler marks ipc-ready stage. [apps/desktop/src-tauri/src/commands/system.rs:11]
71. Watchdog records timeout without killing process. [apps/desktop/src-tauri/src/startup_probe.rs:169]
72. User launches reached ipc-ready in seconds.
73. Team launches reached window without ipc-ready.
74. Team launch windows died near fifty-five seconds.
75. Frontend boot failure remains unproven cause.
76. Memory starvation remains candidate boot cause.
77. CDP arguments remain candidate boot cause.
78. Stale profile lock remains candidate boot cause.

## CDP Failure Diagnosis

| Attempt | Launch mode | Result |
|---|---|---|
| User launch 46624 | Bare exe | IPC ready reached |
| Team launch 25412 | CDP env same profile | Died no startup log |
| Team launch 37724 | CDP env separate profile | Died no startup log |
| Team launch 48496 | CDP env default profile | Window no IPC |
| Team launch 25828 | GStreamer PATH bare | Window no IPC |

79. Bare launches from user terminal succeed repeatedly.
80. Bare launches from agent shell die pre-probe.
81. PATH augmented launch reaches window stage.
82. PATH augmented launch lacks ipc-ready stage.
83. CDP env launches never open port 9222.
84. Process death causes lack direct log evidence.
85. Window presence proves zero frontend readiness.
86. Startup log absence proves zero probe install.
87. Probe absence implicates loader before main.
88. Loader failure implicates missing runtime DLLs.
89. GStreamer PATH presence changes launch outcome.
90. Remaining boot gap sits after window shown.

## Instrumentation Inventory

| Channel | Reach without CDP | Content |
|---|---|---|
| Startup probe logs | Yes Temp folder | Startup stages timing |
| Stdout tracing | Launch shell dependent | Transport state lines |
| Stage5 telemetry | No invoke needed | Frontend command samples |
| Perf snapshot command | No invoke needed | Frame stage counters |
| Preview diag command | No invoke needed | Event ring snapshots |
| Window stage5 handle | No invoke needed | Telemetry export call |

91. Startup logs cover startup stages only.
92. Stdout logs cover transport transitions.
93. Stdout logs lack click timestamp correlation.
94. Stage5 window handle exposes telemetry collector. [apps/editor-ui/src/features/editor/editor.tsx:111]
95. Stage5 export requires page context execution.
96. Perf snapshot requires page context execution.
97. Page context execution requires CDP channel.
98. UI buttons trigger zero perf exports found.
99. Click timestamps exist in zero handlers.
100. Rust span timings exist around zero commands.
101. Clone duration trace exists in rebuilder. [apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs:231]
102. Snapshot build trace exists in rebuilder. [apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs:251]

## Machine Resource Audit

| Resource | Measured value |
|---|---|
| Total RAM | 7.8 GB |
| Free RAM low | 0.3 GB |
| Free RAM typical | 1.1 to 2.1 GB |
| Rustc crash mode | Stack buffer overrun |
| Next worker crash | Exit 134 plus overflow |
| Concurrent user build | Release cargo build |

103. Memory pressure correlates with compiler crashes.
104. Parallel jobs amplify memory pressure spikes.
105. Single job builds survive at raised stack.
106. GStreamer PATH absence blocks test execution.
107. Libclang absence blocks bindgen execution.
108. Temp folder deletion broke libclang pointer.
109. Stale app instances block profile reuse.
110. Duplicate target dirs double compile costs.
111. Sequential suites reduce peak memory demand.
112. Build order changes peak demand profile.

## Requirement Test Mapping

| Requirement | Test coverage | Verdict |
|---|---|---|
| Play ack instant | Fake host sync assert | Proven frontend only |
| Pause ack instant | Fake host sync assert | Proven frontend only |
| Play actual start | Seeded promote test | Unproven desktop |
| Pause clock stop | Seeded tick test | Unproven desktop |
| Seek frame correct | Gate unit tests | Unproven desktop |
| Obsolete frame reject | Gate fence tests | Proven gate only |
| Playhead stall bound | Anchor clamp tests | Proven math only |
| Rapid toggle safety | Fake host sequences | Proven frontend only |
| Audio sync | Session unit tests | Unproven device |
| Preview presentation | None automated | Unproven |
| Drag smoothness | Numeric simulation | Unproven desktop |

113. Requirement mapping exposes mock heavy coverage.
114. Backend state proofs lack runtime path proof.
115. Frontend proofs lack native process proof.
116. Desktop proofs equal zero automated cases.
117. Operator runs remain sole end to end evidence.
118. Operator runs lack timestamp instrumentation.

## Invalid Incomplete Misleading Tests

119. Invalid: research source text tests rot.
120. Invalid: header source text pending asserts.
121. Misleading: window shown treated as ready.
122. Misleading: build pass treated as playback proof.
123. Misleading: harness ack treated as desktop latency.
124. Incomplete: seeded promote skips render worker.
125. Incomplete: fake invoke skips IPC serialization.
126. Incomplete: gate tests skip channel queueing.
127. Incomplete: anchor tests skip presented timing.
128. Redundant: duplicate transport contract overlaps.
129. Redundant: source assert layers repeat wiring checks.
130. Flaky: perception timing threshold under load.
131. Deterministic failure: dissolve blend deviation case.
132. Failure classification requires per-case evidence.
133. Unrelated label requires per-case proof obligation.

## Corrected Testing Strategy

134. Strategy one: gate measurement on ipc-ready log.
135. Strategy two: capture stdout tracing to file.
136. Strategy three: launch one instance with CDP env.
137. Strategy four: set GStreamer PATH before launch.
138. Strategy five: run suites sequentially single job.
139. Strategy six: separate build plus test phases.
140. Strategy seven: record stage5 export per run.
141. Strategy eight: poll transport state with timestamps.
142. Strategy nine: poll presented counters with timestamps.
143. Strategy ten: classify failures before exclusion.
144. Strategy eleven: keep source asserts out of behavior gates.
145. Strategy twelve: add desktop reps thirty per scenario.

## Prioritized Remediation Plan

| Priority | Item | Location |
|---|---|---|
| P0 | Document launch receipt with ipc-ready gate | Startup probe log |
| P0 | Add stdout redirect launch wrapper | Verify scripts |
| P0 | Classify dissolve failure root cause | slot_tests.rs:268 |
| P0 | Repair research source assert paths | research_start.rs:478 |
| P1 | Add transport invoke span timing Rust | commands playback.rs:146 |
| P1 | Add click timestamp in transport handlers | native-transport-driver.ts:145 |
| P1 | Unify target dir across builds | Shell environment |
| P1 | Pin libclang restore script | Verify tooling |
| P2 | Add desktop transition harness script | Verify folder |
| P2 | Trim duplicate contract assertions | Frontend tests |

146. Plan item one unblocks desktop measurement runs.
147. Plan item two preserves transport transition logs.
148. Plan item three resolves deterministic failure status.
149. Plan item four repairs rotted source assertions.
150. Plan items five plus six add missing timestamps.
151. Plan item seven reduces duplicate compile costs.
152. Plan item eight pins dependency restoration path.
153. Plan item nine automates desktop transition reps.
154. Plan item ten reduces misleading coverage illusion.
155. Production playback code stays untouched here.
