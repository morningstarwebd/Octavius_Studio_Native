# Cross Track History Remediation Report

## Verdict

Keyboard undo reverts cross-track ClipB move here.
Native redo stack flips state correctly here.
Linked cross-track undo remains unverified here.
Locked destination rejects whole transaction here.
Overlap snap overshoot traces to autoscroll here.
History registration path is now fully traced here.
No production code changes occur here.

## Transaction Path

| Stage | Location |
|---|---|
| Drag begin | beginBatch in drag session |
| Live moves | Local store dispatch per flush |
| Companion creation | Pending mirror commands list |
| Finalize commit | endBatch Move clip label |
| Native mirror | batchBegin dispatch batchEnd |
| Native history | Rust undo redo stacks |
| Shell undo | Native first, hydrate after |

1. VERIFIED: beginBatch opens gesture transaction. [timeline-drag-session.ts:317]
2. VERIFIED: endBatch commits under Move clip label. [timeline-drag-session.ts:464]
3. VERIFIED: companion creation records mirror commands. [timeline-drag-session.ts:359]
4. VERIFIED: mirror throws on declined dispatch here. [timeline-drag-session.ts:127]
5. VERIFIED: failure cancels batch and hydrates Rust. [timeline-drag-session.ts:136]
6. VERIFIED: shell undo queries native stack first. [native-history-actions.ts:34]
7. VERIFIED: null result falls back to local stack. [native-history-actions.ts:39]
8. VERIFIED: applied true hydrates Rust project truth. [native-history-actions.ts:54]
9. VERIFIED: batch depth zero gate closes transaction. [store.ts:442]

## Keyboard Undo Verification

| Step | can_undo | can_redo | ClipB lane |
|---|---|---|---|
| Baseline | true | false | V1 |
| After cross drag | true | false | V2 |
| After keyboard undo | true | true | V1 |

10. VERIFIED: cross drag registers undo availability. [verify/stage1hist-results.json]
11. VERIFIED: keyboard undo flips can_redo true. [verify/stage1hist-results.json]
12. VERIFIED: keyboard undo returns ClipB to V1. [verify/stage1hist-results.json]
13. VERIFIED: rect y returns 652 px to 688 px. [verify/stage1hist-results.json]
14. VERIFIED: direct native undo consumes next entry. [verify/stage1hist-results.json]
15. VERIFIED: direct native redo restores availability. [verify/stage1hist-results.json]
16. INFERRED: earlier inert undo reflects harness focus state.
17. UNKNOWN: linked pair undo in one transaction here.
18. UNKNOWN: companion creation undo granularity here.

## Linked Cross Track

19. VERIFIED: ClipA moves V1 to V2 deltaY -36. [verify/stage1xt2-results.json]
20. VERIFIED: ClipAA moves A1 to new lane y 800. [verify/stage1xt2-results.json]
21. VERIFIED: pairing resolves on first need here. [timeline-drag-manager.ts:124]
22. VERIFIED: companion creation dispatches addTrack. [timeline-drag-manager.ts:149]
23. UNVERIFIED: one undo restores both companions here.
24. UNVERIFIED: one redo restores both companions here.
25. UNKNOWN: addTrack undo removes companion lane here.

## Overlap Classification

26. VERIFIED: ClipC overlaps ClipB by 181 px. [verify/stage1xt2-results.json]
27. VERIFIED: snap clamp uses allowOverlap false. [timeline-drag-session.ts:225]
28. VERIFIED: autoscroll scrolls during long drags here. [timeline-drag-session.ts:268]
29. INFERRED: autoscroll overshoot explains 181 px overlap.
30. UNKNOWN: intentional overlap support in product rules.
31. UNKNOWN: transition region semantics for clips here.

## Locked Destination

| Check | Result |
|---|---|
| Lock title after click | Unlock track |
| ClipB after locked drag | track-v1@20000 |
| Project state after | unchanged |

32. VERIFIED: lock button toggles to Unlock title. [verify/stage1lock-results.json]
33. VERIFIED: press hit ClipB ancestor verified. [verify/stage1lock-results.json]
34. VERIFIED: ClipB stays track-v1 after drag. [verify/stage1lock-results.json]
35. VERIFIED: reducer refuses locked content edits. [reducer.ts:373]
36. VERIFIED: destination validator requires group match. [factories.ts:239]
37. UNKNOWN: linked companion lock interaction here.

## Isolation Checks

38. VERIFIED: gate diff stays empty here. [delivery.rs:10]
39. VERIFIED: drag session diff stays empty here. [timeline-drag-session.ts:280]
40. VERIFIED: Phase1b hunk remains untouched here. [state transport.rs:227]
41. VERIFIED: failed runs stay preserved fully here. [verify/stage1hist-run1-results.json]
42. VERIFIED: seed failure attempt stays preserved. [verify/stage1xt-run1-results.json]

## Disposition

43. VERIFIED: single-clip cross undo passes keyboard path.
44. VERIFIED: locked destination rejection passes here.
45. UNVERIFIED: linked pair undo remains open here.
46. UNVERIFIED: companion creation undo remains open here.
47. No production fix follows without linked undo evidence.
