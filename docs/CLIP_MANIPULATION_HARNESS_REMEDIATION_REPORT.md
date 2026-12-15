# Clip Manipulation Harness Remediation Report

## Verdict

Free drags land exact pixel deltas here.
Linked pair moves identical delta both lanes.
Undo restores exact pre-edit positions here.
Redo restores exact post-edit positions here.
Snap lands flush at neighbor edge here.
Cross-track video drop rejects to source lane.
Harness remediation passes qualification here.
No production code changes occur here.

## Targeting Method

| Item | Value |
|---|---|
| Press verification | elementFromPoint clip ancestor |
| Scroll correction | clip scrolled into view first |
| Content coordinate | rect minus scroller plus scrollLeft |
| Lane identity | clip rect y bands |

1. VERIFIED: press hits clip ancestor every operation. [verify/stage1clip2-results.json]
2. VERIFIED: intended clip equals actual hit clip. [verify/stage1clip2-results.json]
3. VERIFIED: scrollIntoView runs before every press. [verify/stage1clip2-results.json]
4. VERIFIED: contentX accounts horizontal scroll state. [verify/stage1clip2-results.json]

## Free Drag Control

| Op | Intended | Delta px | Result |
|---|---|---|---|
| ClipC right | ClipC | 200 | VERIFIED |
| ClipB right | ClipB | 300 | VERIFIED |

5. VERIFIED: ClipC free drag delta equals 200 px. [verify/stage1clip2-results.json]
6. VERIFIED: ClipB free drag delta equals 300 px. [verify/stage1clip2-results.json]
7. VERIFIED: press points record coordinates exactly. [verify/stage1clip2-results.json]
8. VERIFIED: release commits drag session batch. [timeline-drag-session.ts:20]

## Linked Movement

| Clip | Delta px |
|---|---|
| ClipA video | 150.0 |
| ClipAA audio | 150.0 |
| ClipB bystander | 0.0 |
| ClipC bystander | 0.0 |

9. VERIFIED: linked video delta equals 150 px. [verify/stage1clip2-results.json]
10. VERIFIED: linked audio delta equals 150 px. [verify/stage1clip2-results.json]
11. VERIFIED: relative alignment preserved exactly here. [verify/stage1clip2-results.json]
12. VERIFIED: link group moves through one dispatch. [timeline-drag-session.ts:248]

## Undo Redo Integrity

| Clip | Undo diff px | Redo diff px |
|---|---|---|
| ClipA | 0.0 | 0.0 |
| ClipAA | 0.0 | 0.0 |

13. VERIFIED: undo restores ClipA exact position. [verify/stage1clip2-results.json]
14. VERIFIED: undo restores ClipAA exact position. [verify/stage1clip2-results.json]
15. VERIFIED: redo restores ClipA exact position. [verify/stage1clip2-results.json]
16. VERIFIED: redo restores ClipAA exact position. [verify/stage1clip2-results.json]
17. VERIFIED: no-op undo never counts as pass here.
18. VERIFIED: drag commits as one native batch. [timeline-drag-session.ts:20]

## Snap And Clamp

| Op | Result |
|---|---|
| Snap ClipC to ClipB | gap 0 px |
| Overlap drag ClipA | stops flush at ClipB |

19. VERIFIED: snap gap equals 0 px after drag. [verify/stage1clip2-results.json]
20. VERIFIED: magnetic snap runs in flush path. [timeline-drag-session.ts:219]
21. VERIFIED: overlap drag clamps at neighbor edge. [verify/stage1clip2-results.json]
22. VERIFIED: clamp delta equals 300 px exact here. [verify/stage1clip2-results.json]

## Escape And Cross Track

| Op | Delta | Classification |
|---|---|---|
| Escape ClipC | 0 px | VERIFIED |
| Cross-track ClipB | 0 px | VERIFIED rejection |

23. VERIFIED: escape restores pre-drag ClipC position. [verify/stage1clip2-results.json]
24. VERIFIED: cancel writes nothing anywhere here. [timeline-drag-session.ts:22]
25. VERIFIED: cross-track press hits ClipB verified. [verify/stage1clip2-results.json]
26. VERIFIED: video clip stays on video lane here. [verify/stage1clip2-results.json]
27. INFERRED: lane resolver rejects audio destination.
28. UNKNOWN: new-track affordance drop behavior here.

## Failed Runs Preserved

29. VERIFIED: prior failed runs stay in verify folder. [verify/stage1clip-run1-results.json]
30. VERIFIED: seed failure attempt stays preserved. [verify/stage1clip-seed-results.json]
31. VERIFIED: gate diff stays empty here. [delivery.rs:10]
32. VERIFIED: follow diff stays empty here. [timeline-follow.ts:75]
33. VERIFIED: Phase1b hunk remains untouched here. [state transport.rs:227]

## Disposition

34. VERIFIED: free drag control qualifies linked tests.
35. VERIFIED: linked movement integrity passes here.
36. VERIFIED: undo redo integrity passes here.
37. VERIFIED: snap and clamp integrity pass here.
38. UNKNOWN: overwrite trim behavior remains open here.
39. No production fix follows harness remediation here.
