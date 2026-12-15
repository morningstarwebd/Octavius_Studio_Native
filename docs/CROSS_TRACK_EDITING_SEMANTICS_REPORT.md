# Cross Track Editing Semantics Report

## Verdict

Video clip moves between video lanes verified here.
Linked audio follows into created paired lane here.
Undo after cross-track move stays unverified here.
Locked destination test stays unverified here.
Snap on destination stays unverified here.
Gate stays frozen at 4194304 bytes here.
No production code changes occur here.

## Lane Acceptance Rules

| Clip type | Required group |
|---|---|
| video | video |
| audio | audio |

1. VERIFIED: validator compares clip group exactly. [factories.ts:239]
2. VERIFIED: resolver returns lane destination first. [new-track-drop-resolver.ts:276]
3. VERIFIED: push zone returns new-track kind. [new-track-drop-resolver.ts:304]
4. VERIFIED: moveLane requires validator pass here. [timeline-drag-manager.ts:107]
5. VERIFIED: video to audio lane never validates. [factories.ts:239]

## Cross Track Movement

| Op | Delta X px | Delta Y px | Result |
|---|---|---|---|
| ClipB V1 to V2 | 0 | -36 | VERIFIED |
| ClipA V1 to V2 | 0 | -36 | VERIFIED |

6. VERIFIED: ClipB lands on V2 lane y 652. [verify/stage1xt2-results.json]
7. VERIFIED: ClipA lands on V2 lane y 652. [verify/stage1xt2-results.json]
8. VERIFIED: press hits clip ancestor verified. [verify/stage1xt2-results.json]
9. VERIFIED: contentX unchanged during lane moves. [verify/stage1xt2-results.json]

## Linked Cross Track

| Clip | Lane before | Lane after |
|---|---|---|
| ClipA video | V1 y 688 | V2 y 652 |
| ClipAA audio | A1 y 728 | New lane y 800 |

10. VERIFIED: audio companion leaves A1 lane here. [verify/stage1xt2-results.json]
11. VERIFIED: companion lane created below A2 here. [verify/stage1xt2-results.json]
12. VERIFIED: pairing resolves on first need here. [timeline-drag-manager.ts:124]
13. VERIFIED: companion creation dispatches addTrack. [timeline-drag-manager.ts:151]
14. VERIFIED: time delta stays zero both clips here. [verify/stage1xt2-results.json]
15. UNKNOWN: pairing persistence after undo here.

## Undo Redo After Cross Track

16. OBSERVED: three undos change zero rects here. [verify/stage1xt2-results.json]
17. OBSERVED: three redos change zero rects here. [verify/stage1xt2-results.json]
18. OBSERVED: menu Undo items stay unreachable here. [verify/stage1xt3-results.json]
19. VERIFIED: menu defines Undo Ctrl+Z shortcut. [menu-bar.tsx:347]
20. VERIFIED: shortcut handler binds mod+z key. [use-shortcuts.ts:18]
21. UNVERIFIED: keyboard undo after cross-track drag.
22. UNVERIFIED: redo after cross-track drag here.

## Locked Destination

23. VERIFIED: lock button found in V2 row. [verify/stage1xt-results.json]
24. OBSERVED: ClipB moves out of locked V2 here. [verify/stage1xt2-results.json]
25. VERIFIED: reducer refuses locked content edits. [reducer.ts:373]
26. UNKNOWN: lock toggle actually applied here.
27. UNVERIFIED: locked destination rejection here.

## Snap On Destination

28. OBSERVED: ClipC overlaps ClipB by 181 px here. [verify/stage1xt2-results.json]
29. VERIFIED: snap runs during drag flush here. [timeline-drag-session.ts:219]
30. UNVERIFIED: snap precision on destination lane here.
31. UNKNOWN: autoscroll contribution to overshoot here.

## Isolation Checks

32. VERIFIED: gate diff stays empty here. [delivery.rs:10]
33. VERIFIED: drag session diff stays empty here. [timeline-drag-session.ts:280]
34. VERIFIED: follow diff stays empty here. [timeline-follow.ts:75]
35. VERIFIED: Phase1b hunk remains untouched here. [state transport.rs:227]
36. VERIFIED: failed runs stay preserved fully here. [verify/stage1xt-run1-results.json]

## Disposition

37. VERIFIED: same-group cross-track movement passes here.
38. VERIFIED: linked cross-track creation passes here.
39. UNVERIFIED: undo redo after cross-track remains open.
40. UNVERIFIED: locked destination remains open here.
41. No production fix follows unverified undo behavior.
