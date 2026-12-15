# Testing Architecture Second Pass Audit

## Scope

Team changed zero production code here.
Team changed zero test code here.
Team changed zero build configuration here.
Conclusions use source plus execution evidence only.
Labels mark verified observed inferred unknown states.

## Actual Test Infrastructure

| Suite | Runner command | Working dir | Manifest |
|---|---|---|---|
| Frontend tests | node tsx test runner | apps/editor-ui | package.json test script |
| Frontend typecheck | tsc noEmit | apps/editor-ui | tsconfig json |
| Frontend build | pnpm build tauri script | apps/editor-ui | scripts build-tauri.mjs |
| Shell lib tests | cargo test lib | apps/desktop/src-tauri | Cargo.toml lib target |
| Shell IPC tests | cargo test lib filter | apps/desktop/src-tauri | Mock webview harness |
| Engine tests | cargo test per crate | rust/engine crates | Per crate manifests |
| Export parity | cargo test crate | rust/export tests | Golden files |
| CDP scripts | node raw websocket | verify folder | Port 9222 endpoint |
| Bridge gate | node gate script | verify folder | Allowlist json |
| CI workflows | GitHub actions | .github/workflows | Two workflow files |

1. VERIFIED: frontend runner uses node tsx test. [apps/editor-ui/package.json:18]
2. VERIFIED: frontend tests count 381 files.
3. VERIFIED: source assert files count 141 files.
4. VERIFIED: fake host files count 25 files.
5. VERIFIED: real WebView frontend tests count zero.
6. VERIFIED: CI runs bridge gate always on. [verify/bridge-wiring-gate.mjs]
7. VERIFIED: CI runs canonical parity path filtered.
8. VERIFIED: CI runs zero transport behavior suites.
9. VERIFIED: shell tests compile into one lib binary.
10. OBSERVED: test binary lists 1297 cases total.

## Frontend Execution Trace

11. VERIFIED: transport tests install fake Tauri host. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:105]
12. VERIFIED: fake host records invokes without Rust. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:85]
13. VERIFIED: ack timing measured against fake invoke. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:1060]
14. VERIFIED: anchor tests adopt anchors directly. [apps/editor-ui/tests/native-playhead-anchor-contract.test.ts:32]
15. VERIFIED: anchor derivation runs real production code.
16. VERIFIED: frame gate tests call real gate module. [apps/editor-ui/tests/preview-frame-identity.test.ts:10]
17. VERIFIED: frame identities fabricate manually in tests. [apps/editor-ui/tests/preview-frame-identity.test.ts:39]
18. VERIFIED: drag regression simulates render timing numerically. [apps/editor-ui/tests/native-preview-drag-regression.test.ts:14]
19. VERIFIED: tick cost tests assert source text shapes. [apps/editor-ui/tests/playback-tick-cost-contract.test.ts:5]
20. VERIFIED: header tests assert source text inclusion. [apps/editor-ui/tests/native-transport-driver-contract.test.ts:890]
21. VERIFIED: zero tests mount React component trees.
22. VERIFIED: zero tests load WebView2 renderer.
23. VERIFIED: zero tests measure IPC round trips.
24. INFERRED: frontend suites prove logic modules only.
25. INFERRED: frontend suites prove zero desktop behavior.

## Rust Execution Trace

26. VERIFIED: transport tests call AppState methods directly. [apps/desktop/src-tauri/src/tests/transport_tests.rs:19]
27. VERIFIED: seeded app builds store in-process. [apps/desktop/src-tauri/src/tests/helpers.rs:14]
28. VERIFIED: promote helper calls production promotion. [apps/desktop/src-tauri/src/tests/helpers.rs:37]
29. VERIFIED: tick tests call engine tick directly. [apps/desktop/src-tauri/src/tests/transport_tests.rs:31]
30. VERIFIED: IPC tests use mock webview invokes. [apps/desktop/src-tauri/src/tests/ipc_boundary_tests.rs:81]
31. VERIFIED: ping test proves mock routing only. [apps/desktop/src-tauri/src/tests/ipc_boundary_tests.rs:81]
32. VERIFIED: preroll tests promote without render worker.
33. VERIFIED: clock tests read waker generation directly.
34. VERIFIED: dissolve test decodes real media sources.
35. VERIFIED: dissolve deviation equals 7.204 twice.
36. VERIFIED: perception test passes isolated rerun.
37. VERIFIED: perception test fails inside full suite.
38. OBSERVED: research tests read source files as text. [apps/desktop/src-tauri/src/browser/research_start.rs:479]
39. VERIFIED: research wait_ready expectation panics currently.
40. VERIFIED: research closure path expectation panics currently.
41. INFERRED: research failures signal source assertion rot.
42. INFERRED: dissolve failure signals expectation mismatch.
43. INFERRED: transport suites prove state logic only.
44. INFERRED: transport suites prove zero IPC behavior.
45. INFERRED: transport suites prove zero presentation behavior.

## Desktop Startup Trace

46. VERIFIED: main calls shell run function only. [apps/desktop/src-tauri/src/main.rs:5]
47. VERIFIED: run installs tracing to stdout. [apps/desktop/src-tauri/src/app.rs:416]
48. VERIFIED: run installs startup probe early. [apps/desktop/src-tauri/src/startup_probe.rs:94]
49. VERIFIED: builder registers ping command handler. [apps/desktop/src-tauri/src/app.rs:71]
50. VERIFIED: debug config sets devUrl localhost port 3000. [apps/desktop/src-tauri/tauri.conf.json:7]
51. VERIFIED: dev command starts frontend dev server. [apps/desktop/src-tauri/tauri.conf.json:9]
52. VERIFIED: frontend boot dispatches load project locally. [apps/editor-ui/src/features/editor/editor.tsx:106]
53. VERIFIED: frontend boot calls reportBootReady next. [apps/editor-ui/src/features/editor/editor.tsx:109]
54. VERIFIED: boot ready invokes octavius_ping command. [apps/editor-ui/src/features/editor/bridge/native-event-bridge.ts:124]
55. VERIFIED: ping handler marks ipc-ready stage. [apps/desktop/src-tauri/src/commands/system.rs:11]
56. VERIFIED: watchdog records timeout without process kill. [apps/desktop/src-tauri/src/startup_probe.rs:169]
57. VERIFIED: screenshot shows ERR_EMPTY_RESPONSE page state.
58. VERIFIED: port 3000 listener owned by VPN service.
59. VERIFIED: VPN service started 09:24:53 today.
60. VERIFIED: user launches at 0746 reached ipc-ready.
61. VERIFIED: team launches reach window without ipc-ready.
62. VERIFIED: bare launches without PATH die pre-probe.
63. VERIFIED: PATH augmented launch reaches window stage.
64. OBSERVED: ipc-ready absence persists past 45 seconds.
65. INFERRED: devUrl load failure blocks frontend boot.
66. INFERRED: VPN port occupancy causes empty response.
67. INFERRED: user dev server powered successful launches.
68. UNKNOWN: exact user launch command history.
69. UNKNOWN: frontend console errors during team launches.
70. UNKNOWN: WebView renderer survival during team launches.

## Resource Interference Findings

71. VERIFIED: total RAM equals 7.8 GB.
72. VERIFIED: free RAM ranges 0.3 to 2.1 GB.
73. VERIFIED: rustc crashes stack buffer overrun twice.
74. VERIFIED: rustc crashes exit negative one once.
75. VERIFIED: Next workers crash exit 134 plus overflow.
76. VERIFIED: concurrent user release build ran during tests.
77. VERIFIED: libclang path pointed toward deleted temp folder.
78. VERIFIED: pip cache restored libclang version 18.1.1.
79. VERIFIED: GStreamer PATH absence blocks shell loading.
80. VERIFIED: GStreamer PATH presence enables shell loading.
81. OBSERVED: duplicate target dirs double compile work.
82. OBSERVED: test order changes perception pass outcome.
83. INFERRED: memory pressure delays frontend boot severely.
84. INFERRED: parallel workers amplify crash probability.
85. UNKNOWN: exact OOM versus stack fault per crash.

## Mock Production Matrix

| Component | Frontend test | Rust test | Desktop |
|---|---|---|---|
| Button handler | Source text | None | Real |
| Local ack store | Fake invoke | None | Real |
| IPC transport | Fake host | Mock webview | Real WebView2 |
| Rust state machine | None | Seeded AppState | Real |
| Playback clock | Fake snapshots | Direct calls | Real thread |
| Preroll loop | None | Direct promote | Real loop |
| Decoder providers | None | Real decode tests | Real GStreamer |
| Frame channel | Fake identities | Fake providers | Real channel |
| Canvas upload | None | None | Real GPU |
| Audio device | Fake invokes | Fake sink | Real device |

86. VERIFIED: every row mocks at least one boundary.
87. VERIFIED: desktop column lacks automated coverage.
88. VERIFIED: handler row lacks behavior coverage entirely.
89. INFERRED: green suites cannot prove desktop playback.
90. INFERRED: icon ack proofs exclude promotion timing.
91. INFERRED: gate proofs exclude channel queueing.
92. INFERRED: clock proofs exclude thread scheduling jitter.

## Reproduced Failures

93. VERIFIED: research_start three failures reproduce individually.
94. VERIFIED: dissolve failure reproduces dev value 7.204.
95. VERIFIED: perception passes isolated and fails in suite.
96. VERIFIED: ERR_EMPTY_RESPONSE reproduces in screenshot.
97. VERIFIED: CDP connection fails across five launch attempts.
98. VERIFIED: shell loader dies pre-probe without PATH.
99. VERIFIED: frontend build passes after memory relief.
100. VERIFIED: shell build passes exit zero after retry.
101. OBSERVED: team launches exit near fifty-five seconds.
102. UNKNOWN: team launch exit initiator identity.

## Incorrect Testing Practices

103. VERIFIED: source text asserts dominate contract suites.
104. VERIFIED: fake hosts replace Rust plus WebView layers.
105. VERIFIED: seeded promotion bypasses render worker.
106. VERIFIED: window shown treated as readiness signal.
107. VERIFIED: build pass treated as playback evidence.
108. VERIFIED: harness ack treated as desktop latency.
109. VERIFIED: five failures labeled unrelated without classification.
110. VERIFIED: parallel builds compete for scarce memory.
111. VERIFIED: duplicate target dirs waste compile cycles.
112. INFERRED: suite order creates timing flake exposure.
113. INFERRED: missing timestamps block latency attribution.
114. INFERRED: missing ipc-ready gate blocks measurement starts.

## Corrected Testing Procedure

115. Procedure step one: free memory above three gigabytes.
116. Procedure step two: restore GStreamer PATH explicitly.
117. Procedure step three: launch one instance only.
118. Procedure step four: wait ipc-ready startup log line.
119. Procedure step five: verify CDP endpoint response.
120. Procedure step six: capture stdout tracing to file.
121. Procedure step seven: run transport reps with timestamps.
122. Procedure step eight: export stage5 telemetry per run.
123. Procedure step nine: export perf snapshot per run.
124. Procedure step ten: classify failures before exclusion.
125. Procedure step eleven: run suites sequentially single job.
126. Procedure step twelve: record raw outputs as evidence.

## Prioritized Infrastructure Remediation

| Priority | Item | Location |
|---|---|---|
| P0 | IPC-ready measurement gate | Startup probe log |
| P0 | Launch stdout capture wrapper | Verify scripts |
| P0 | Port 3000 occupancy preflight check | Launch wrapper |
| P0 | Dissolve failure classification | slot_tests.rs:268 |
| P1 | Research source assert repair | research_start.rs:478 |
| P1 | Transport span timing in Rust | playback.rs:146 |
| P1 | Click timestamps in handlers | native-transport-driver.ts:145 |
| P1 | Single shared target directory | Shell environment |
| P1 | Libclang restore script | Verify tooling |
| P2 | Desktop transition harness | Verify folder |
| P2 | Perception threshold isolation | browser_perception_tests.rs:527 |

127. VERIFIED: port occupancy blocks debug page load.
128. VERIFIED: ipc-ready gate exists in startup logs.
129. VERIFIED: stdout tracing captures transport transitions.
130. INFERRED: gate plus capture unblocks desktop reps.
131. UNKNOWN: CDP acceptance under correct launch conditions.
132. UNKNOWN: desktop latency values under correct conditions.
133. Production code remains untouched during audit.
134. Test code remains untouched during audit.
135. Build configuration remains untouched during audit.
