# Linked Transaction Integrity Report

## Verdict

Linked cross-track drag commits one native batch.
One keyboard undo restores both companions exactly.
Created companion lanes vanish on that undo here.
Earlier inert undo traces to mirror timing here.
Locked destination rejection stands verified here.
No production code changes occur here.

## Transaction Construction

| Stage | Location |
|---|---|
| Batch open | beginBatch drag session start |
| Live moves | Local dispatch per flush |
| Companion creation | Pending mirror commands |
| Batch close | endBatch Move clip label |
| Native mirror | batchBegin dispatch batchEnd |
| Shell undo | Native first then hydrate |

1. VERIFIED: beginBatch opens gesture transaction. [timeline-drag-session.ts:317]
2. VERIFIED: endBatch commits under Move clip label. [timeline-drag-session.ts:464]
3. VERIFIED: companion creation records mirror commands. [timeline-drag-session.ts:359]
4. VERIFIED: mirror throws on declined dispatch here. [timeline-drag-session.ts:127]
5. VERIFIED: native batch collapses into one entry. [dispatch.rs:409]
6. VERIFIED: shell undo queries native stack first. [native-history-actions.ts:34]
7. VERIFIED: null result falls back to local stack. [native-history-actions.ts:39]
8. VERIFIED: applied true hydrates Rust project truth. [native-history-actions.ts:54]

## Linked Drag Evidence

| Clip | Before track | After track |
|---|---|---|
| ClipA | track-v2 | a1b8425f663c452abdd06 |
| ClipAA | f9bb5799d91d450a82491 | 5d7c495abde842d9ad82a |

9. VERIFIED: ClipA moves to created video lane. [verify/stage1link-results.json]
10. VERIFIED: ClipAA moves to created audio lane. [verify/stage1link-results.json]
11. VERIFIED: link relationship grp1 preserved both. [verify/stage1link-results.json]
12. VERIFIED: pairing resolves on first need here. [timeline-drag-manager.ts:124]
13. VERIFIED: companion creation dispatches addTrack. [timeline-drag-manager.ts:149]

## Undo Redo Verification

| Step | can_undo | can_redo | ClipA track |
|---|---|---|---|
| Baseline | true | false | track-v2 |
| After drag | true | false | a1b8425f |
| After keyboard undo | true | true | track-v2 |
| After direct undo | false | true | track-v2 |

14. VERIFIED: keyboard undo flips can_redo true. [verify/stage1link-results.json]
15. VERIFIED: keyboard undo restores ClipA track. [verify/stage1link-results.json]
16. VERIFIED: keyboard undo restores ClipAA track. [verify/stage1link-results.json]
17. VERIFIED: created lanes vanish on undo here. [verify/stage1link-results.json]
18. VERIFIED: direct undo consumes seed load entry. [verify/stage1link-results.json]
19. INFERRED: earlier inert undo raced mirror batch.
20. UNVERIFIED: redo after linked cross-track undo here.
21. UNKNOWN: creation lane naming persistence here.

## Overlap Classification

22. VERIFIED: overlap drag clamps at neighbor edge. [verify/stage1clip2-results.json]
23. VERIFIED: snap uses allowOverlap false here. [timeline-drag-session.ts:225]
24. OBSERVED: ClipC overshoots 181 px under autoscroll. [verify/stage1xt2-results.json]
25. INFERRED: overshoot traces to drag autoscroll feed.
26. UNKNOWN: intentional overlap region product rules.

## Locked Destination

27. VERIFIED: lock title flips to Unlock track. [verify/stage1lock-results.json]
28. VERIFIED: locked drag leaves ClipB V1 unchanged. [verify/stage1lock-results.json]
29. VERIFIED: project clip stays track-v1@20000. [verify/stage1lock-results.json]
30. VERIFIED: reducer refuses locked content edits. [reducer.ts:373]

## Isolation Checks

31. VERIFIED: gate diff stays empty here. [delivery.rs:10]
32. VERIFIED: drag session diff stays empty here. [timeline-drag-session.ts:280]
33. VERIFIED: Phase1b hunk remains untouched here. [state transport.rs:227]
34. VERIFIED: failed runs stay preserved fully here. [verify/stage1xt-run1-results.json]

## Disposition

35. VERIFIED: linked edit commits as one native batch.
36. VERIFIED: one undo restores complete linked state.
37. UNVERIFIED: redo after linked undo remains open here.
38. UNKNOWN: companion creation undo granularity here.
39. No production fix follows transaction evidence here.
