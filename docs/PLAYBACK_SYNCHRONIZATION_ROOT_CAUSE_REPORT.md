# Playback Synchronization Root Cause Report

## Scope

Team changed no source code in this investigation.
Report treats operator observations as real defects.
Report marks runtime values unavailable without desktop runs.
Icon acknowledgement proves zero playback speed gains.
Harness results prove zero desktop latency gains.

## Operator Symptoms

| Symptom | Operator value |
|---|---|
| Play start delay | 500 to 1000 ms or longer |
| Pause stop delay | 500 to 1000 ms or longer |
| Seek frame display | Almost instant |
| Playhead drag | Not smooth, not precise |
| Preview playhead consistency | Intermittent divergence |
| Unexpected stop | Occasional reported stops |
| Editor freeze | Occasional reported freezes |

1. Operator reports play delay near preroll bound.
2. Operator reports pause delay near preroll bound.
3. Operator reports seek frames arrive almost instantly.
4. Operator reports preview continues after pause expectation.
5. Operator reports playhead continues after preview freezes.
6. Operator reports repeated operations increase inconsistency.
7. Operator reports occasional freezes during repeated operations.

## Play Execution Trace

8. Header play handler calls driveNativeTransport play. [apps/editor-ui/src/features/editor/timeline/header.tsx:499]
9. Header skips local dispatch under native driving. [apps/editor-ui/src/features/editor/timeline/header.tsx:486]
10. Driver flips local playing state at intent time. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:564]
11. Driver invokes octavius_playback_play directly. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:175]
12. Transport invokes bypass command mailbox queue. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:145]
13. Rust play command runs sync function body. [apps/desktop/src-tauri/src/commands/playback.rs:146]
14. Play checked locks transport gate first. [apps/desktop/src-tauri/src/state/transport.rs:90]
15. Play checked reads content upper through store lock. [apps/desktop/src-tauri/src/state/transport.rs:92]
16. Play checked arms preroll under preview enabled. [apps/desktop/src-tauri/src/state/transport.rs:131]
17. Play checked bumps preview generation before arm. [apps/desktop/src-tauri/src/state/transport.rs:142]
18. Play checked publishes desired start frame. [apps/desktop/src-tauri/src/state/transport.rs:148]
19. Play checked seeks audio cursor without play. [apps/desktop/src-tauri/src/state/transport.rs:163]
20. Play checked dispatches SetPlayhead into store. [apps/desktop/src-tauri/src/state/transport.rs:174]
21. Play checked stores preroll request with instant. [apps/desktop/src-tauri/src/state/transport.rs:178]
22. Play checked notifies preview waker once. [apps/desktop/src-tauri/src/state/transport.rs:187]
23. Play checked returns paused transport snapshot. [apps/desktop/src-tauri/src/state/transport.rs:196]
24. Clock parked gate drives armed preroll loop. [apps/desktop/src-tauri/src/playback_clock.rs:294]
25. Preroll loop polls every eight milliseconds. [apps/desktop/src-tauri/src/playback_clock.rs:170]
26. Preroll loop republishes desired frame each poll. [apps/desktop/src-tauri/src/playback_clock.rs:208]
27. Preroll loop promotes after ring frame ready. [apps/desktop/src-tauri/src/playback_clock.rs:218]
28. Preroll loop forces promotion after deadline. [apps/desktop/src-tauri/src/playback_clock.rs:221]
29. Preroll deadline constant equals 500 ms. [apps/desktop/src-tauri/src/state/core.rs:34]
30. Promotion anchors engine plus store plus audio. [apps/desktop/src-tauri/src/state/transport.rs:203]
31. Promotion dispatch sets store playing true. [apps/desktop/src-tauri/src/state/transport.rs:215]
32. Promotion starts audio session at playhead. [apps/desktop/src-tauri/src/state/transport.rs:223]
33. Clock emits anchor event after flip detection. [apps/desktop/src-tauri/src/playback_clock.rs:603]
34. Frontend anchor extrapolation starts at promotion adoption. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:119]

## Pause Execution Trace

35. Header pause handler skips local dispatch. [apps/editor-ui/src/features/editor/timeline/header.tsx:504]
36. Driver flips local playing false at intent time. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:564]
37. Driver invokes octavius_playback_pause directly. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:147]
38. Pause locks transport gate synchronously. [apps/desktop/src-tauri/src/state/transport.rs:276]
39. Pause freezes engine position into playhead field. [rust/engine/crates/octavius-playback/src/engine.rs:209]
40. Pause dispatches SetPlaying false into store. [apps/desktop/src-tauri/src/state/transport.rs:289]
41. Pause parks audio session under gate hold. [apps/desktop/src-tauri/src/state/transport.rs:295]
42. Pause clears armed preroll slot explicitly. [apps/desktop/src-tauri/src/state/transport.rs:301]
43. Pause bumps preview generation after audio park. [apps/desktop/src-tauri/src/state/transport.rs:303]
44. Clock parks without emitting pause anchor. [apps/desktop/src-tauri/src/playback_clock.rs:396]
45. Frontend anchor updates only through pause response. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:343]
46. Frontend anchor extrapolation runs until response applies. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:124]
47. Audio pause spin waits consumer claim loop. [rust/engine/crates/octavius-playback/src/audio_session.rs:2542]

## Seek Execution Trace

48. Ruler press commits seek synchronously. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:314]
49. Ruler seek dispatches local setPlayhead first. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:259]
50. Ruler seek invokes native transport seek second. [apps/editor-ui/src/features/editor/timeline/ruler.tsx:260]
51. Native seek locks transport gate. [apps/desktop/src-tauri/src/state/transport.rs:376]
52. Native seek reanchors playing engine at target. [apps/desktop/src-tauri/src/state/transport.rs:389]
53. Native seek dispatches SetPlayhead into store. [apps/desktop/src-tauri/src/state/transport.rs:399]
54. Native seek calls audio play_at under gate. [apps/desktop/src-tauri/src/state/transport.rs:417]
55. Native seek clears armed preroll explicitly. [apps/desktop/src-tauri/src/state/transport.rs:441]
56. Native seek bumps generation after resume decision. [apps/desktop/src-tauri/src/state/transport.rs:442]
57. Seek settle suppresses clock store writes 350 ms. [apps/editor-ui/src/features/editor/player/live-playhead.ts:44]
58. Seek triggers paused still through scrubber path. [apps/editor-ui/src/features/editor/player/native-preview-scrub.ts:518]

## Clock Preview Synchronization Analysis

59. Clock publishes desired frame every eight milliseconds. [apps/desktop/src-tauri/src/playback_clock.rs:550]
60. Clock emits tick events every fourth tick. [apps/desktop/src-tauri/src/playback_clock.rs:674]
61. Clock writes store playhead at ten hertz cadence. [apps/desktop/src-tauri/src/playback_clock.rs:363]
62. Render worker parks unless playing or preroll armed. [apps/desktop/src-tauri/src/preview_loop/render.rs:213]
63. Render worker samples latest desired frame index. [apps/desktop/src-tauri/src/preview_loop/render.rs:344]
64. Render worker leads target by pipeline delay estimate. [apps/desktop/src-tauri/src/preview_loop/render.rs:560]
65. Lead collapses zero after decoder underrun events. [apps/desktop/src-tauri/src/preview_loop/render.rs:571]
66. Frontend playhead derives from anchor extrapolation formula. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:124]
67. Frontend anchor ignores presented frame timestamps. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:119]
68. Playhead advances during preview freeze periods independently.
69. Preview frames lag playhead during render delays.
70. Audio drift trim runs inside clock gate try lock. [apps/desktop/src-tauri/src/playback_clock.rs:431]
71. Audio reseek runs inside clock drift block. [apps/desktop/src-tauri/src/playback_clock.rs:483]

## Frame Fence Analysis

72. Frame admission compares revision with strict less than. [apps/editor-ui/src/features/editor/player/preview-context.ts:221]
73. Frame admission compares generation with strict less than. [apps/editor-ui/src/features/editor/player/preview-context.ts:222]
74. Frame admission compares sequence with less or equal. [apps/editor-ui/src/features/editor/player/preview-context.ts:223]
75. Observed generation updates only after presentation. [apps/editor-ui/src/features/editor/player/preview-context.ts:257]
76. Equal generation frames pass admission checks.
77. Pre-pause frames carry pre-pause generation value.
78. Pre-pause frames pass fence before new generation presents.
79. Mailbox pending frame recheck uses identical fence. [apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:349]
80. Receipt fence uses identical generation comparison. [apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:455]
81. Pause bumps generation before still frame renders. [apps/desktop/src-tauri/src/state/core.rs:669]
82. Seek bumps generation after audio resume decision. [apps/desktop/src-tauri/src/state/transport.rs:442]
83. Scheduler cancels obsolete jobs on generation bump. [apps/desktop/src-tauri/src/state/render_scheduler.rs:250]
84. In-flight raster checks cancel at sparse checkpoints. [apps/desktop/src-tauri/src/state/render.rs:419]
85. Channel queue holds sent frames until JS fetch. [apps/desktop/src-tauri/src/frame_stream.rs:28]

## State Transition Diagram

| From state | Event | To state | Code point |
|---|---|---|---|
| Paused | Play intent | Preroll armed | transport.rs:178 |
| Preroll armed | Ring frame ready | Playing | playback_clock.rs:218 |
| Preroll armed | Pause intent | Paused | transport.rs:301 |
| Preroll armed | Seek intent | Paused seek | transport.rs:441 |
| Preroll armed | Deadline expiry | Playing forced | playback_clock.rs:221 |
| Playing | Pause intent | Paused | transport.rs:289 |
| Playing | Seek intent | Playing reseek | transport.rs:389 |
| Playing | Content edit | Playing retarget | playback_clock.rs:204 |
| Playing | End crossing | Paused end | playback_clock.rs:641 |
| Paused | Seek intent | Paused seek | transport.rs:399 |

86. Diagram shows four states plus forced transition.
87. Diagram shows preroll as distinct transport state.
88. Frontend store lacks preroll state representation.
89. Frontend pending flag mirrors preroll separately. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:282]
90. Frontend ack state precedes Rust promotion state.

## Invariant Audit

| Invariant | Status | Evidence |
|---|---|---|
| One position authority | Partial | anchor.ts:124 |
| One transport state | Partial | transport.rs:196 |
| Ordered intent sequence | Partial | render_scheduler.rs:250 |
| Stale ops blocked | Partial | preview-context.ts:222 |
| Obsolete frames blocked | Failing window | preview-context.ts:222 |
| Pause stops advancement | Delayed window | playback_clock.rs:396 |
| Seek invalidates work | Partial | transport.rs:442 |
| Play resumes correct | Holding | engine.rs:190 |
| Shared preview playhead clock | Failing | anchor.ts:124 |
| Audio video sync | Holding with drift fixes | playback_clock.rs:431 |

91. Position authority splits across engine plus anchor.
92. Transport state splits across engine plus store plus ack.
93. Intent order holds inside Rust gate serialization.
94. Intent order lacks frontend issue sequencing.
95. Stale response rejection holds through sequence guards.
96. Stale frame rejection fails during generation windows.
97. Pause advancement stops after response application only.
98. Seek invalidation holds after generation bump only.
99. Play resume position holds through engine restart rule.
100. Preview playhead clocks diverge under render lag.
101. Audio sync holds through drift trim plus reseek.

## Confirmed Defects

102. Preroll promotion waits frame readiness or 500 ms. [apps/desktop/src-tauri/src/playback_clock.rs:209]
103. Play response returns paused snapshot during preroll. [apps/desktop/src-tauri/src/state/transport.rs:196]
104. Pause anchor reaches frontend through invoke response. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:343]
105. Clock park emits zero pause anchors. [apps/desktop/src-tauri/src/playback_clock.rs:396]
106. Anchor extrapolation ignores presented frame timestamps. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:124]
107. Frame fence admits equal generation frames. [apps/editor-ui/src/features/editor/player/preview-context.ts:222]
108. Observed generation lags transition generation until presentation. [apps/editor-ui/src/features/editor/player/preview-context.ts:257]
109. Snapshot clone holds store lock during rebuilds. [apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs:224]
110. Sync commands share main thread execution queue. [apps/desktop/src-tauri/src/commands/dispatch.rs:164]
111. Transport commands share gate plus store locks. [apps/desktop/src-tauri/src/state/transport.rs:90]
112. Seek audio play_at runs inside gate hold. [apps/desktop/src-tauri/src/state/transport.rs:417]
113. Incomplete snapshot retry gates eight seconds. [apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs:169]
114. Lead collapse shifts preview target backward suddenly. [apps/desktop/src-tauri/src/preview_loop/render.rs:571]

## Hypotheses

115. Main thread backlog explains pause delay magnitude.
116. Snapshot clone lock explains play delay spikes.
117. Audio claim spin explains rare pause stalls.
118. Decoder underrun collapse explains preview jumps.
119. Channel backpressure explains frozen preview periods.
120. Loop fold duplication explains boundary playhead jumps.
121. Magnitude ranking requires desktop timestamp runs.
122. Operator delay ranges match preroll plus backlog sums.

## Latency Evidence Table

| Metric | Value | Source |
|---|---|---|
| Preroll max wait | 500 ms | core.rs:34 |
| Clock tick cadence | 8 ms | playback_clock.rs:352 |
| Tick emit cadence | Fourth tick | playback_clock.rs:674 |
| Store write cadence | 100 ms | playback_clock.rs:363 |
| Seek settle window | 350 ms | live-playhead.ts:44 |
| Snapshot budget | 8 s | snapshot.rs:11 |
| Snapshot retry gate | 8 s | snapshot.rs:169 |
| Ack harness median | Below 1 ms | Stage1B harness |
| Desktop play latency | Unavailable | No CDP run |
| Desktop pause latency | Unavailable | No CDP run |
| Desktop first frame | Unavailable | No CDP run |

123. Desktop samples completions equal zero rows.
124. Rust test runs blocked through libclang absence.
125. Libclang path points toward deleted temp folder.
126. TypeScript transport tests passed forty-eight cases.
127. Harness ack values exclude real Rust time.

## Minimal Corrective Proposals

| Priority | File function | Change |
|---|---|---|
| P0 | preview-context.ts evaluateFrame | Reject generation below transition generation |
| P0 | native-transport-driver.ts driveNativeTransport | Adopt paused anchor at pause intent |
| P0 | playback_clock.rs run_playback_preroll | Promote on fresh snapshot without frame wait |
| P1 | warmer_and_rebuilder.rs ensure_snapshot | Skip clone under lock contention |
| P1 | transport.rs transport_seek_with_origin | Shrink audio work inside gate hold |
| P1 | native-playhead-anchor.ts deriveAnchorPlayheadMs | Clamp extrapolation to presented frame |
| P2 | render.rs lead_frames_for call | Smooth lead collapse transitions |

128. Proposal one fences obsolete frames at admission.
129. Proposal two freezes playhead extrapolation at pause intent.
130. Proposal three shortens preroll wait on fresh snapshots.
131. Proposal four reduces store lock seizure frequency.
132. Proposal five shrinks seek gate hold duration.
133. Proposal six bounds anchor ahead of preview.
134. Proposal seven smooths lead collapse jumps.
135. Proposals preserve history architecture entirely.
136. Proposals preserve threading model entirely.
137. Proposals preserve frontend framework entirely.

## Regression Test Plan

138. Test pause fence with in-flight old generation frame.
139. Test playhead freeze timing after pause intent.
140. Test rapid toggle final state consistency.
141. Test seek during playback frame identity.
142. Test seek then play promotion timing.
143. Test pause then seek state ordering.
144. Test preroll forced promotion frame catch-up.
145. Test loop boundary playhead preview agreement.
146. Test audio drift after seek during playback.
147. Test repeated toggles under snapshot rebuild load.
148. Run transport driver contract tests after changes.
149. Run worker clock rust tests after libclang restoration.
150. Run desktop reps thirty per scenario after CDP launch.

## Completion Assessment

151. Report explains play delay through preroll plus locks.
152. Report explains pause delay through response plus backlog.
153. Report explains divergence through anchor independence.
154. Report explains stale frames through fence equality.
155. Report separates confirmed code defects from hypotheses.
156. Desktop measurements remain unavailable for magnitude ranking.
157. Implementation phase stays outside this report scope.
