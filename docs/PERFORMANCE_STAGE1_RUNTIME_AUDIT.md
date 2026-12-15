# Performance Stage 1 Runtime Audit

## Scope

Team changed no source code in this audit.
Audit covers Play Pause seek selection drag paths.
Audit marks runtime values unavailable without controlled run.
Build results prove compilation only.
Launch results prove startup only.

## Play Pause Trace

1. Timeline header play button calls handlePlay. [apps/editor-ui/src/features/editor/timeline/header.tsx:499]
2. Header skips local setPlaying dispatch under native driving. [apps/editor-ui/src/features/editor/timeline/header.tsx:486]
3. Header calls driveNativeTransport play intent. [apps/editor-ui/src/features/editor/timeline/header.tsx:499]
4. Driver sets nativePlayPending flag synchronously. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:498]
5. Router invokes octavius_playback_play directly. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:145]
6. Router bypasses command mailbox queue entirely. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:145]
7. Rust command runs sync function body. [apps/desktop/src-tauri/src/commands/playback.rs:146]
8. Play checked locks transport gate first. [apps/desktop/src-tauri/src/state/transport.rs:90]
9. Play checked reads content upper through store lock. [apps/desktop/src-tauri/src/state/transport.rs:92]
10. Play arm returns paused transport snapshot. [apps/desktop/src-tauri/src/state/transport.rs:196]
11. Play arm stores preroll request under lock. [apps/desktop/src-tauri/src/state/transport.rs:178]
12. Play arm notifies preview waker once. [apps/desktop/src-tauri/src/state/transport.rs:187]
13. Clock thread parks on waker while paused. [apps/desktop/src-tauri/src/playback_clock.rs:396]
14. Parked gate snapshots waker generation first. [apps/desktop/src-tauri/src/playback_clock.rs:285]
15. Parked gate reads armed preroll second. [apps/desktop/src-tauri/src/playback_clock.rs:293]
16. Preroll loop polls every eight milliseconds. [apps/desktop/src-tauri/src/playback_clock.rs:170]
17. Preroll loop publishes desired start frame. [apps/desktop/src-tauri/src/playback_clock.rs:208]
18. Preroll loop checks ring frame readiness. [apps/desktop/src-tauri/src/playback_clock.rs:209]
19. Preroll promotes play after ring frame ready. [apps/desktop/src-tauri/src/playback_clock.rs:218]
20. Preroll forces play after five hundred milliseconds. [apps/desktop/src-tauri/src/playback_clock.rs:221]
21. Preroll max wait constant equals 500 ms. [apps/desktop/src-tauri/src/state/core.rs:34]
22. Promotion anchors engine plus store plus audio. [apps/desktop/src-tauri/src/state/transport.rs:203]
23. Promotion dispatches SetPlaying true into store. [apps/desktop/src-tauri/src/state/transport.rs:215]
24. Clock re-anchors pacing after promotion. [apps/desktop/src-tauri/src/playback_clock.rs:404]
25. Driver applies transport snapshot into TypeScript store. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:344]
26. Driver dispatches setPlaying after playing flag flip. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:343]
27. Pause command locks transport gate synchronously. [apps/desktop/src-tauri/src/state/transport.rs:276]
28. Pause clears armed preroll explicitly. [apps/desktop/src-tauri/src/state/transport.rs:301]
29. Pause dispatches SetPlaying false into store. [apps/desktop/src-tauri/src/state/transport.rs:289]

## Timeline Interaction Trace

30. Ruler press commits seek synchronously. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:314]
31. Ruler seek dispatches setPlayhead locally first. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:259]
32. Ruler seek invokes native transport seek second. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:260]
33. Ruler move uses rAF throttle wrapper. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:284]
34. Ruler release commits drop position synchronously. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:341]
35. Seek settle window suppresses clock writes 350 ms. [apps/editor-ui/src/features/editor/player/live-playhead.ts:44]
36. Store playhead writes throttle at 100 ms. [apps/editor-ui/src/features/editor/player/live-playhead.ts:38]
37. Native seek locks transport gate. [apps/desktop/src-tauri/src/state/transport.rs:376]
38. Native seek reads content upper through store lock. [apps/desktop/src-tauri/src/state/transport.rs:378]
39. Native seek dispatches SetPlayhead into store. [apps/desktop/src-tauri/src/state/transport.rs:399]
40. Native seek clears armed preroll explicitly. [apps/desktop/src-tauri/src/state/transport.rs:441]
41. Native seek bumps preview generation after resume. [apps/desktop/src-tauri/src/state/transport.rs:442]
42. Clip click dispatches setSelection through facade. [apps/editor-ui/src/features/editor/timeline/timeline-clip-interactions.ts:93]
43. Facade applies local dispatch synchronously first. [apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:258]
44. Facade mirrors command through mailbox second. [apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:274]
45. Mailbox classifies selection command as normal priority. [apps/editor-ui/src/features/editor/bridge/native-content-driver.ts:227]
46. Mailbox drains normal entries in FIFO order. [apps/editor-ui/src/features/editor/bridge/command-mailbox.ts:340]
47. Clip drag flush dispatches local moves per rAF. [apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts:247]
48. Clip drag sends zero moves to Rust during drag. [apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts:148]
49. Clip commit mirrors commands through sequential batch awaits. [apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts:124]
50. Keyframe lane move lacks rAF throttle. [apps/editor-ui/src/features/editor/panels/components/keyframe-timeline-lane.tsx:128]
51. Keyframe move copies plus sorts track array. [apps/editor-ui/src/features/editor/engine/keyframe-engine/part_01.ts:341]
52. Keyframe sync stringifies old track plus new track. [apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts:1992]

## Preroll Lost Wakeup Assessment

53. Old gate read preroll before generation snapshot. [apps/desktop/src-tauri/src/playback_clock.rs:272]
54. Old ordering slept through landed play arm. [apps/desktop/src-tauri/src/playback_clock.rs:276]
55. Current gate snapshots generation before armed read. [apps/desktop/src-tauri/src/playback_clock.rs:285]
56. Waker increments generation under single lock acquisition. [apps/desktop/src-tauri/src/preview_pipeline/waker.rs:52]
57. Waker wait returns immediately after generation move. [apps/desktop/src-tauri/src/preview_pipeline/waker.rs:69]
58. Regression test covers paused clock boundary interleaving. [apps/desktop/src-tauri/src/tests/worker_clock_tests.rs:1009]
59. Non-transport bumps retarget armed preroll now. [apps/desktop/src-tauri/src/state/core.rs:702]
60. Pause clears armed preroll under gate. [apps/desktop/src-tauri/src/state/transport.rs:301]
61. Seek clears armed preroll under gate. [apps/desktop/src-tauri/src/state/transport.rs:441]
62. Preroll loop retargets identity moves during wait. [apps/desktop/src-tauri/src/playback_clock.rs:186]
63. Preroll loop preserves original deadline across retargets. [apps/desktop/src-tauri/src/playback_clock.rs:198]
64. Current code contains lost wakeup ordering fix.
65. Current code contains preroll drop fix.

## Confirmed Defects Ranked

| Rank | Defect | Code point | Delay shape |
|---|---|---|---|
| 1 | Preroll waits ring frame or 500 ms | transport.rs:131 | Play ack delay |
| 2 | Snapshot clone holds store lock | warmer_and_rebuilder.rs:224 | Dispatch pause |
| 3 | History fallback clones plus serializes project | dispatch.rs:187 | Main thread pause |
| 4 | Snapshot build opens plus converts plus fonts | snapshot.rs:451 | Stale preview |
| 5 | Mailbox drains invokes serially | command-mailbox.ts:376 | Backlog growth |
| 6 | Still scheduler runs one worker | render_scheduler.rs:17 | First frame wait |
| 7 | Transport gate serializes play pause seek | transport.rs:90 | Command queueing |
| 8 | Clone runs twice per facade dispatch | dispatch-facade.ts:214 | CPU tax |
| 9 | Probe hashes full file per check | media.rs:167 | Media stall |
| 10 | Media slot serializes heavy operations | media.rs:54 | Import queue |

66. Preroll arm returns paused snapshot to caller. [apps/desktop/src-tauri/src/state/transport.rs:196]
67. Header skips local playing dispatch under native driving. [apps/editor-ui/src/features/editor/timeline/header.tsx:486]
68. Icon state waits promotion event after arm. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:343]
69. Snapshot clone blocks store lock readers. [apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs:224]
70. Transport play reads store lock during gate hold. [apps/desktop/src-tauri/src/state/transport.rs:92]
71. History push serializes full project JSON. [rust/engine/crates/octavius-core/src/history.rs:631]
72. Sync dispatch occupies caller thread during execution. [apps/desktop/src-tauri/src/commands/dispatch.rs:164]
73. Snapshot build budget allows eight seconds. [apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs:11]
74. Incomplete snapshot retry waits eight seconds. [apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs:169]
75. Font build sends HTTP revalidation per rebuild. [rust/export/crates/renderer/src/fonts.rs:261]
76. Provider opens run sequentially per slot. [apps/desktop/src-tauri/src/media_providers/cache.rs:383]

## Hypotheses Without Runtime Proof

77. WebView2 share of total delay remains unknown.
78. IPC share of transport delay remains unknown.
79. React render share of play delay remains unknown.
80. Decoder share of first frame delay remains unknown.
81. Exact 1 to 1.5 second split remains unknown.
82. Hypothesis teams need timestamp runs per boundary.

## Latency Measurement Table

| Metric | Status | Code point |
|---|---|---|
| Input to frontend ack | Unavailable | header.tsx:486 |
| Frontend to Rust transport | Unavailable | native-transport-driver.ts:145 |
| Rust transport execution | Unavailable | playback.rs:146 |
| Playback clock response | Unavailable | playback_clock.rs:169 |
| First frame presentation | Unavailable | playback_clock.rs:209 |
| Mailbox queue depth | Instrumented only | command-mailbox.ts:269 |
| Mailbox wait time | Instrumented only | stage5-telemetry.ts:27 |
| Mailbox execution time | Instrumented only | stage5-telemetry.ts:27 |
| Lock hold time | Unavailable | warmer_and_rebuilder.rs:224 |
| Project clone duration | Instrumented only | warmer_and_rebuilder.rs:231 |
| Snapshot build duration | Instrumented only | warmer_and_rebuilder.rs:251 |
| Frame delivery time | Instrumented only | preview-perf-transport.ts:50 |
| Frame ack round trip | Unavailable | webgpu-preview-canvas.tsx:396 |
| UI frame intervals | Instrumented only | stage5-telemetry.ts:109 |

83. Stage5 telemetry records mailbox command timings. [apps/editor-ui/src/features/editor/bridge/stage5-telemetry.ts:27]
84. Stage5 telemetry rings four thousand command samples. [apps/editor-ui/src/features/editor/bridge/stage5-telemetry.ts:16]
85. Transport invokes bypass stage5 command recording. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:145]
86. Clone duration feeds preview diag trace. [apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs:231]
87. Snapshot build duration feeds preview diag trace. [apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs:251]
88. No controlled runtime run occurred in audit.
89. All runtime latency values remain unavailable.
90. Code constants bound several delay ceilings.

## Minimum Instrumentation Proposal

91. Proposal adds timestamps at handler entry points.
92. Proposal adds timestamps at router invoke points.
93. Proposal adds timestamps at adopt response points.
94. Proposal reads existing preroll arm log timestamps.
95. Proposal reads existing preroll forced counter values.
96. Proposal exports mailbox stats during stress runs.
97. Proposal exports preview perf snapshot after runs.
98. Proposal records UI frame deltas during runs.
99. Proposal runs idle plus rapid plus loaded conditions.
100. Proposal repeats each operation thirty times minimum.
101. Proposal reports p50 plus p95 plus p99 plus max.
102. Proposal reports queue depth at operation start.

## Queue Lock Inventory

| Queue lock | Cardinality | Code point |
|---|---|---|
| Command mailbox | One drain | command-mailbox.ts:361 |
| Transport gate | One holder | transport.rs:90 |
| Store lock | One holder | dispatch.rs:199 |
| Publish gate | One holder | core.rs:855 |
| Media slot | One holder | media.rs:54 |
| Snapshot build | One builder | warmer_and_rebuilder.rs:185 |
| Still worker | One active | render_scheduler.rs:17 |
| Scrubber flight | One request | native-preview-scrub.ts:254 |
| Frame mailbox | One frame | preview-frame-mailbox.ts:62 |

## Remediation Plan

| Priority | File function | Change | Repro test |
|---|---|---|---|
| P0 | header.tsx handlePlay | Dispatch local playing state at click | Click play measure icon flip |
| P0 | warmer_and_rebuilder.rs ensure_snapshot | Skip clone on lock contention | Drag slider measure dispatch stall |
| P0 | history.rs capture_clip_edit | Add keyframe delta captures | Add keyframes measure push time |
| P0 | history.rs History push | Store clone not JSON string | Dispatch commands measure main thread |
| P1 | snapshot.rs build_snapshot | Reuse fonts on key match | Edit text measure rebuild time |
| P1 | cache.rs snapshot_with_deadline | Cache slot allocation per revision | Edit clips measure rebuild time |
| P1 | media.rs probe_media_blocking | Add hash free probe variant | Missing check measure total time |
| P1 | native-content-driver.ts dispatch | Remove second clone call | Dispatch slider measure CPU time |
| P1 | reducer.ts SET_KEYFRAME_TRACK | Replace stringify compare with version | Drag keyframe measure reducer time |
| P2 | native-content-driver.ts batchCommands | Send one batch IPC payload | Commit drag measure commit time |
| P2 | dispatch.rs octavius_dispatch | Move execution onto engine thread | Rapid edits measure queue depth |
| P2 | render_scheduler.rs submit | Add raster cancel checkpoints | Seek storm measure first frame |

103. P0 local ack change touches frontend state only.
104. P0 clone skip change touches rebuilder only.
105. P0 history change touches capture functions only.
106. P1 font reuse change touches snapshot build only.
107. P1 probe change touches media probe path only.
108. P2 batch payload change touches driver plus dispatch.
109. P2 engine thread change touches command routing.
110. Framework migration stays outside Stage 1 scope.

## Risks Dependencies Regression Tests

| Risk | Area | Test |
|---|---|---|
| Optimistic play state diverges | Transport ack | Play pause rapid toggle test |
| Stale snapshot serves old pixels | Preview freshness | Edit during preroll test |
| Delta history loses undo data | History restore | Undo redo after keyframe edits |
| Font reuse serves wrong faces | Text render | Font family switch test |
| Hash free probe misses corruption | Media relink | Missing file detection test |
| Batch payload reorders commands | Native mirror | Linked clip drag commit test |
| Engine thread introduces races | Store access | Concurrent edit playback test |

111. Regression suite covers undo plus redo flows.
112. Regression suite covers play pause seek flows.
113. Regression suite covers import plus relink flows.
114. Regression suite covers save close reopen flows.
115. Regression suite covers repeated rapid operations.
116. Regression suite covers background load conditions.

## Completion Gate Assessment

117. Report separates confirmed defects from hypotheses.
118. Report lists unavailable runtime measurements explicitly.
119. Report names first safe remediation candidate.
120. First candidate dispatches local playing state at click.
121. Repro test measures click to icon flip time.
122. Runtime values still require controlled app runs.
123. Stage 1 code audit completes with measurement gaps.
124. Performance qualification remains open after audit.

## Approval Decisions

| Proposal | Decision |
|---|---|
| Immediate local Play Pause acknowledgement | Approve |
| Snapshot lock optimization | Approve investigation |
| Incremental history keyframe deltas | Approve investigation |
| Rust TypeScript compiler replacement | Separate experiment |
| Engine thread command execution | Defer |
| Framework migration | Reject for now |

125. Reviewer approved local acknowledgement implementation first.
126. Reviewer approved snapshot lock investigation only.
127. Reviewer approved history delta investigation only.
128. Reviewer deferred engine thread execution move.
129. Reviewer rejected framework migration for now.
130. Candidates lack runtime proof until measurements land.
131. Local ack flips store playing state at intent time.
132. Rollback fires only for newest failed intent.
133. Rapid toggle stale failure cannot resurrect playing.
134. Transport router records stage5 latency samples now.
135. Targeted tests pass forty-eight of forty-eight cases.
136. Neighbor tests pass fifty-six of fifty-six cases.
137. TypeScript check passes with exit code zero.

## Controlled Repetition Results

138. Desktop app run produced zero measurements.
139. CDP endpoint probe failed connection in session.
140. No built shell executable exists in workspace.
141. Driver harness ran thirty reps per scenario.
142. Harness used fake host invoke responses only.
143. Harness values exclude real IPC plus Rust time.
144. Harness values measure frontend ack path only.

| Scenario | Ack p50 ms | Ack p95 ms | Ack max ms | Errors |
|---|---|---|---|---|
| Play from paused | 0.171 | 11.798 | 72.603 | 0 |
| Pause during playback | 0.185 | 1.341 | 3.078 | 0 |
| Rapid toggle | 0.176 | 5.276 | 8.342 | 0 |
| Play deferred invoke 300 ms | 0.247 | 4.262 | 27.485 | 0 |
| Seek then play | 0.309 | 0.773 | 0.974 | 0 |

145. Deferred invoke settle p50 equals 312 ms.
146. Deferred invoke ack p50 stays below 1 ms.
147. First rep outliers inflate play p99 values.
148. Warm reps show sub-millisecond ack medians.
149. Desktop click latency remains unmeasured yet.
150. Desktop promotion latency remains unmeasured yet.
151. Desktop first frame latency remains unmeasured yet.
