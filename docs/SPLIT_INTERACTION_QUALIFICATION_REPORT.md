# Split Interaction Qualification Report

## Verdict

Razor click splits ClipC at exact frame.
Both pieces partition source without gap overlap.
Undo restores exact unsplit baseline state.
Redo restores exact two-clip split state.
Keyboard split attempt remains unverified here.
Gate stays frozen at 4194304 bytes here.
No production code changes occur here.

## Preconditions

| Item | Value |
|---|---|
| Clip | clip-c track-v1 |
| Display range | 60000 to 80000 ms |
| Trim range | 60000 to 80000 ms |
| Tool state | razor on body dataset |
| Cut position | 66666.67 ms |

1. VERIFIED: body data-tool equals razor exactly. [verify/stage1split3-results.json]
2. VERIFIED: document focus equals true here. [verify/stage1split3-results.json]
3. VERIFIED: visibility equals visible here. [verify/stage1split3-results.json]
4. VERIFIED: elementFromPoint lands clip ancestor. [verify/stage1split3-results.json]
5. VERIFIED: razor hover line renders at cut x. [verify/stage1split3-results.json]
6. VERIFIED: cut lies strictly inside ClipC range. [verify/stage1split3-results.json]

## Razor Click Result

| Piece | Timeline range ms | Trim range ms |
|---|---|---|
| First | 60000 to 66666.67 | 60000 to 66666.67 |
| Second | 66666.67 to 80000 | 66666.67 to 80000 |

7. VERIFIED: razor click creates two clips here. [verify/stage1split3-results.json]
8. VERIFIED: first piece id equals 4eb400e9-cf01 here. [verify/stage1split3-results.json]
9. VERIFIED: second piece id equals 22c361e3-b6d1 here. [verify/stage1split3-results.json]
10. VERIFIED: pieces meet exactly at split point. [verify/stage1split3-results.json]
11. VERIFIED: gap equals zero milliseconds here. [verify/stage1split3-results.json]
12. VERIFIED: overlap equals zero milliseconds here. [verify/stage1split3-results.json]
13. VERIFIED: split dispatch routes through facade. [timeline-clip-interactions.ts:144]
14. VERIFIED: guard requires strictly inside clip. [split-guard.ts:18]

## History Verification

| Step | ClipC pieces | State match |
|---|---|---|
| Baseline | 1 clip | original |
| Post-split | 2 clips | edited |
| After undo | 1 clip | equals baseline |
| After redo | 2 clips | equals post-split |

15. VERIFIED: undo state equals baseline exactly. [verify/stage1split3-results.json]
16. VERIFIED: redo state equals post-split exactly. [verify/stage1split3-results.json]
17. VERIFIED: split piece identities survive redo here. [verify/stage1split3-results.json]
18. VERIFIED: bystander clips unchanged every snapshot. [verify/stage1split3-results.json]

## Keyboard Shortcut Attempt

19. OBSERVED: KeyC press leaves split state unchanged. [verify/stage1split3-results.json]
20. VERIFIED: handler exists for razor second press. [editing-toolbar.tsx:337]
21. UNVERIFIED: keyboard split from unsplit baseline here.
22. UNKNOWN: focus target during KeyC press here.

## Failed Attempts Preserved

23. VERIFIED: offscreen cut run stays preserved here. [verify/stage1split3-run1-results.json]
24. VERIFIED: hover miss run stays preserved here. [verify/stage1split-run1-results.json]
25. VERIFIED: playhead miss run stays preserved here. [verify/stage1split2-run1-results.json]
26. VERIFIED: gate diff stays empty here. [delivery.rs:10]
27. VERIFIED: Phase1b hunk remains untouched here. [state transport.rs:227]

## Disposition

28. VERIFIED: razor split integrity passes desktop here.
29. VERIFIED: split undo redo integrity passes here.
30. UNVERIFIED: keyboard split path remains open here.
31. No production fix follows split evidence here.
