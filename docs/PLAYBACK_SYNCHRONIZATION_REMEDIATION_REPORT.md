# Playback Synchronization Remediation Report

## Scope

Team implemented three independent corrections here.
Team changed zero history architecture code.
Team changed zero threading model code.
Team changed zero frontend framework code.
Team preserved experimental preview feature flags.
Desktop qualification remains unmeasured after changes.

## Commit Inventory

| Commit | Correction | Files |
|---|---|---|
| 72235f3dc | Optimistic acknowledgement plus telemetry | Driver plus driver tests |
| 57f02f68f | Obsolete frame fence | Context plus driver plus identity tests |
| 9f2e2d660 | Anchor freeze plus presented clamp | Anchor plus driver plus canvas plus anchor tests |
| 913ed427a | Fresh snapshot play fast path | Rust transport only |

1. Each correction landed in separate commit.
2. Each commit passed targeted tests before landing.
3. Rust commit lacks compiler test evidence.
4. Libclang absence blocks Rust test compilation.
5. Rustfmt parsing accepts modified transport file.

## Phase A Transport Changes

6. Rust play skips preroll on fresh snapshots. [apps/desktop/src-tauri/src/state/transport.rs:131]
7. Fresh means current revision plus complete media. [apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs:222]
8. Stale snapshots preserve existing preroll behavior. [apps/desktop/src-tauri/src/state/transport.rs:131]
9. Incomplete snapshots preserve existing preroll behavior. [apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs:222]
10. Preroll timeout remains unchanged at 500 ms. [apps/desktop/src-tauri/src/state/core.rs:34]
11. Preroll promotion remains identity checked already. [apps/desktop/src-tauri/src/playback_clock.rs:204]
12. Pause clears armed preroll slot explicitly. [apps/desktop/src-tauri/src/state/transport.rs:301]
13. Seek clears armed preroll slot explicitly. [apps/desktop/src-tauri/src/state/transport.rs:441]
14. Pause intent freezes frontend anchor immediately. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:564]
15. Freeze uses derived position at intent moment. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:191]
16. Failed pause intent restores frozen anchor state. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:601]
17. Stale responses stay blocked through sequence guards. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:601]
18. Audio start stays coupled with promotion anchoring. [apps/desktop/src-tauri/src/state/transport.rs:223]
19. Audio pause stays inside transport gate operation. [apps/desktop/src-tauri/src/state/transport.rs:295]

## Phase B Playhead Changes

20. Anchor module records last presented frame PTS. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:170]
21. Canvas reports presented PTS after successful upload. [apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:371]
22. Playhead reader caps extrapolation near presented PTS. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:147]
23. Cap allowance equals two frame intervals maximum. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:160]
24. Cap allowance falls back to 100 ms. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:160]
25. Paused anchors bypass presented clamp entirely. [apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts:155]
26. Healthy lead frames keep clamp non-binding normally.
27. Stalled previews freeze playhead near last frame.
28. Seek forward waits presented frame catch-up.
29. Seek backward passes through clamp unchanged.
30. Loop wrap interval falls back to allowance default.

## Phase C Frame Fence Changes

31. Slot stores fence generation at transition intents. [apps/editor-ui/src/features/editor/player/preview-context.ts:109]
32. Pause intent arms obsolete generation fence. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:585]
33. Seek intent arms obsolete generation fence. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:585]
34. Step intent arms obsolete generation fence. [apps/editor-ui/src/features/editor/player/native-transport-driver.ts:585]
35. Admission rejects generation at or below fence. [apps/editor-ui/src/features/editor/player/preview-context.ts:233]
36. Admission preserves equal generation without fence. [apps/editor-ui/src/features/editor/player/preview-context.ts:233]
37. Presentation beyond fence clears fence state. [apps/editor-ui/src/features/editor/player/preview-context.ts:285]
38. Attach binding resets fence state cleanly. [apps/editor-ui/src/features/editor/player/preview-context.ts:159]
39. Detach authority clears fence state cleanly. [apps/editor-ui/src/features/editor/player/preview-context.ts:176]
40. Sequence ordering rules remain unchanged here. [apps/editor-ui/src/features/editor/player/preview-context.ts:223]
41. Revision ordering rules remain unchanged here. [apps/editor-ui/src/features/editor/player/preview-context.ts:221]

## Before After State Diagrams

| Transition | Before behavior | After behavior |
|---|---|---|
| Play fresh snapshot | Preroll wait up to 500 ms | Immediate prepared play |
| Play stale snapshot | Preroll wait up to 500 ms | Preroll wait unchanged |
| Pause click | Anchor extrapolates until response | Anchor freezes at intent |
| Pause failed invoke | Stale anchor remained | Anchor restores prior state |
| Preview stall | Playhead advances unbounded | Playhead caps near frame |
| Pause in-flight frame | Equal generation admitted | Fence rejects old generation |
| Seek in-flight frame | Equal generation admitted | Fence rejects old generation |
| Normal playback frames | Equal generation admitted | Admitted unchanged |

42. Diagram row one removes common case wait.
43. Diagram row two preserves slow path correctness.
44. Diagram row three removes extrapolation window.
45. Diagram row five bounds divergence during stalls.
46. Diagram rows six plus seven close fence hole.

## Confirmed Defects Fixed

47. Defect one: preroll wait on fresh snapshots. Fixed.
48. Defect two: pause anchor response dependency. Fixed frontend side.
49. Defect three: unbounded anchor extrapolation during stalls. Fixed.
50. Defect four: equal generation obsolete frame admission. Fixed.
51. Defect five: stale rollback resurrection risk. Fixed earlier.
52. Magnitude per defect remains unmeasured on desktop.

## Tests Results

| Suite | Result |
|---|---|
| Transport driver contract | 48 pass |
| Neighbor transport suites | 56 pass |
| Frame identity plus fence suites | 73 pass |
| Anchor plus driver suites | 76 pass |
| TypeScript check | Exit zero |
| Rustfmt parse transport.rs | Parse success |
| Rust transport tests | Blocked libclang |

53. Fence tests cover obsolete plus consecutive frames.
54. Anchor tests cover freeze plus restore plus clamp.
55. Driver tests cover rollback plus rapid toggle.
56. Driver tests cover telemetry sample recording.
57. Rust tests never ran during remediation.
58. Libclang path points toward deleted temp folder.
59. Libclang search found zero system libraries.

## Remaining Risks

60. Risk one: fresh definition trusts snapshot completeness.
61. Risk two: seek forward playhead waits frame catch-up.
62. Risk three: clamp allowance misjudges variable frame rates.
63. Risk four: fence blocks stills from prior generation incorrectly.
64. Risk five: restore math drifts after long failed pauses.
65. Risk six: audio plan publish cost stays inside seek gate.
66. Risk seven: snapshot clone lock contention stays unfixed.
67. Risk eight: history clone costs stay unfixed here.
68. Risk nine: desktop magnitudes stay unknown after changes.

## Runtime Measurement Requirements

69. Requirement one: launch single instance with CDP port.
70. Requirement two: run thirty reps per scenario.
71. Requirement three: record click to promotion timing.
72. Requirement four: record click to first frame timing.
73. Requirement five: record playhead preview divergence samples.
74. Requirement six: record rapid toggle final states.
75. Requirement seven: compare against Stage1B baseline absence.
76. Qualification passes only through desktop measurements.
