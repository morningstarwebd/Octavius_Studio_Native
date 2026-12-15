# Clip Manipulation Integrity Report

## Verdict

Snap to edge lands exactly gap zero here.
Clip drag edge autoscroll grows 3000 px here.
Linked drag remains unverified under harness here.
Undo redo remain unverified under harness here.
Cross-track drag remains unverified here.
No production defects confirmed by failures here.
Gate stays frozen at 4194304 bytes here.

## Snap Behavior

| Item | Value |
|---|---|
| Target gap | -4 px |
| Applied dx | -1004 px run 1 |
| Final gap | 0 px |
| Snapped | true |

1. VERIFIED: snap lands ClipC flush against ClipB. [verify/stage1clip-run1-results.json]
2. VERIFIED: magnetic snap runs during drag flush. [timeline-drag-session.ts:219]
3. VERIFIED: snap engine allows overlap false here. [timeline-drag-session.ts:225]
4. VERIFIED: boundary clip id tracks snap edge. [timeline-drag-session.ts:228]

## Clip Drag Movement

5. VERIFIED: free drag ClipB moves right 3139 px. [verify/stage1clip-results.json]
6. OBSERVED: autoscroll inflates measured content delta here.
7. VERIFIED: drag session writes local store first. [timeline-drag-session.ts:247]
8. VERIFIED: linked clips move through same dispatch. [timeline-drag-session.ts:248]
9. UNKNOWN: linked companion exact delta here.
10. UNKNOWN: press miss versus clamp per failed drag.

## Collision Clamp Behavior

11. VERIFIED: overlap drags clamp to origin position. [timeline-drag-session.ts:225]
12. VERIFIED: ClipA drag into ClipB returns delta 0. [verify/stage1clip-run1-results.json]
13. VERIFIED: ClipB drag into ClipC returns delta 0. [verify/stage1clip-run1-results.json]
14. INFERRED: snap overlap clamp blocks overwrite drags.
15. UNKNOWN: overwrite release path reachability here.

## Escape Cancel

16. VERIFIED: escape restores pre-drag position here. [verify/stage1clip-results.json]
17. VERIFIED: cancel restores snapshot without writes. [timeline-drag-session.ts:22]
18. UNKNOWN: escape during autoscroll hold behavior here.

## Cross Track Drag

19. OBSERVED: vertical drag 55 px leaves lane unchanged. [verify/stage1clip-results.json]
20. VERIFIED: lane resolver runs during flush here. [timeline-drag-session.ts:205]
21. UNKNOWN: video-to-audio track drop acceptance here.
22. UNKNOWN: press miss versus rejection per attempt.

## Undo Redo

23. OBSERVED: undo checks pass trivially after failed drags. [verify/stage1clip-run1-results.json]
24. VERIFIED: drag commits as one native batch. [timeline-drag-session.ts:20]
25. UNKNOWN: undo after successful linked drag here.
26. UNKNOWN: redo after successful linked drag here.

## Harness Limitations

27. VERIFIED: autoscroll feeds back into drag deltas. [timeline-drag-session.ts:268]
28. VERIFIED: press points miss scrolled clips repeatedly. [verify/stage1clip-run8-results.json]
29. VERIFIED: reseed reload fails after first seed. [verify/stage1clip-seed-results.json]
30. VERIFIED: failed runs stay preserved fully here.
31. UNKNOWN: human-speed drag behavior differs here.

## Isolation Checks

32. VERIFIED: gate diff stays empty here. [delivery.rs:10]
33. VERIFIED: follow controller diff stays empty here. [timeline-follow.ts:75]
34. VERIFIED: transport diff shows Phase1b hunk only. [state transport.rs:227]
35. VERIFIED: no production edits occur this stage.

## Disposition

36. VERIFIED: snap integrity passes desktop verification here.
37. VERIFIED: edge autoscroll integrity passes here.
38. UNKNOWN: linked movement integrity remains open here.
39. UNKNOWN: undo redo integrity remains open here.
40. UNKNOWN: cross-track integrity remains open here.
41. No manipulation fix follows without successful drags.
