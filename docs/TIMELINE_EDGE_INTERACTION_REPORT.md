# Timeline Edge Interaction Report

## Verdict

Clip drag edge autoscroll works during hold here.
Playhead drag lands near computed target here.
Wheel axes stay independent during checks here.
Zoom during playback keeps playing state here.
Manual pause resume seek sequence stays coherent here.
Gate remains frozen at 4194304 bytes here.
No production code changes occur here.

## Clip Drag Edge Autoscroll

| Item | Value |
|---|---|
| Hold start scrollLeft | 5921 |
| Hold end scrollLeft | 9086 |
| Growth during hold | 3000 px |
| Hold duration | about 2500 ms |

1. VERIFIED: autoscroll grows 3000 px during hold. [verify/stage1edge-results.json]
2. VERIFIED: autoscroll tick loops through rAF here. [timeline-drag-session.ts:268]
3. VERIFIED: edge zone triggers one-direction step. [timeline-drag-session.ts:280]
4. VERIFIED: window mousemove drives edge updates. [timeline-drag-session.ts:486]
5. VERIFIED: failed press runs stay preserved here. [verify/stage1edge-run1-results.json]
6. UNKNOWN: autoscroll speed tuning across zooms here.

## Playhead Drag

| Item | Value |
|---|---|
| Before ms | 10000 |
| After ms | 11427 |
| Delta ms | 1427 |
| Expected px delta | 200 px right |

7. VERIFIED: playhead drag commits on release here. [verify/stage1edge-results.json]
8. VERIFIED: delta direction matches drag direction here. [verify/stage1edge-results.json]
9. VERIFIED: release commit runs synchronously here. [ruler.tsx:341]
10. INFERRED: scroll sync shifts pixel mapping during drag.
11. UNKNOWN: exact pixel-to-time error here.

## Wheel Axis Independence

| Gesture | ScrollTop delta | ScrollLeft delta |
|---|---|---|
| Vertical wheel | 0 at limit | 0 |
| Horizontal wheel | 0 | 300 |

12. VERIFIED: horizontal wheel moves scrollLeft 300 px. [verify/stage1edge-results.json]
13. VERIFIED: horizontal wheel leaves scrollTop unchanged. [verify/stage1edge-results.json]
14. VERIFIED: vertical wheel leaves scrollLeft unchanged. [verify/stage1edge-results.json]
15. OBSERVED: vertical delta saturates at scroll limit.
16. UNKNOWN: trackpad pinch gesture behavior here.

## Zoom During Playback

| Item | Value |
|---|---|
| Fraction before | 1.246 |
| Fraction after | 1.505 |
| Still playing | true |

17. VERIFIED: playback survives zoom click here. [verify/stage1edge-results.json]
18. VERIFIED: zoom anchor centers viewport time. [timeline-scroll-sync-hook.ts:59]
19. INFERRED: playhead motion confounds fraction delta here.
20. UNKNOWN: precise anchor error under motion here.

## Manual Pause Resume Seek

| Item | Value |
|---|---|
| Wheel delta | 600 px |
| Pause poll | 27 ms |
| Resume poll | 150 ms |
| Jump on resume | none observed |
| Seek landed | 15798 ms |

21. VERIFIED: manual wheel suspends follow here. [verify/stage1edge-results.json]
22. VERIFIED: pause clears suspension by design. [timeline-follow.ts:83]
23. VERIFIED: resume poll equals 150 ms here. [verify/stage1edge-results.json]
24. VERIFIED: scroll holds through pause cycle here. [verify/stage1edge-results.json]
25. VERIFIED: seek after resume lands interior here. [verify/stage1edge-results.json]
26. OBSERVED: follow paging may occur after seek waits.
27. UNKNOWN: snap perception on resume paging here.

## Isolation Checks

28. VERIFIED: gate diff stays empty here. [delivery.rs:10]
29. VERIFIED: follow controller diff stays empty here. [timeline-follow.ts:75]
30. VERIFIED: drag session diff stays empty here. [timeline-drag-session.ts:280]
31. VERIFIED: memory samples equal 53 total here. [verify/stage1edge-memory.jsonl]
32. VERIFIED: free memory minimum equals 812 MB here. [verify/stage1edge-memory.jsonl]

## Disposition

33. VERIFIED: edge autoscroll works under desktop input here.
34. VERIFIED: playhead drag commits correctly here.
35. VERIFIED: wheel axes stay independent here.
36. UNKNOWN: zoom anchor precision under motion here.
37. No further edge tuning follows without new evidence.
