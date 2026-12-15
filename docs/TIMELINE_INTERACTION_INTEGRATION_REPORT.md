# Timeline Interaction Integration Report

## Verdict

Playback follow engages on progression crossings here.
Manual wheel scroll suspends follow immediately here.
Progression resumes follow without snap oscillation here.
Seek writes zero scroll delta here.
Zoom preserves playhead fraction within tolerance here.
Pause freezes scroll and playhead positions here.
Integration verification passes on desktop here.
Gate remains frozen at 4194304 bytes here.

## Follow Engagement

| Sample | Playhead ms | ScrollLeft |
|---|---|---|
| Page 1 from | 36633 | 2064 to 2605 |
| Page 2 from | 42116 | 2605 to 2962 |

1. VERIFIED: follow pages twice during playback. [verify/stage1int-results.json]
2. VERIFIED: first page lands playhead in viewport. [verify/stage1int-results.json]
3. VERIFIED: second page lands playhead in viewport. [verify/stage1int-results.json]
4. VERIFIED: controller lives in timeline-follow.ts. [timeline-follow.ts:75]
5. VERIFIED: hook delegates decisions to controller. [timeline-scroll-sync-hook.ts:63]
6. VERIFIED: follow tests pass 11 of 11 earlier. [commit 6970e86de]

## Manual Scroll Priority

7. VERIFIED: wheel delta equals 600 px applied. [verify/stage1int-results.json]
8. VERIFIED: scroll stays fixed three seconds after. [verify/stage1int-results.json]
9. VERIFIED: suspension records manual navigation source. [timeline-follow.ts:139]
10. VERIFIED: user scroll off-screen never reactivates. [timeline-follow.ts:21]

## Follow Resume

| Item | Value |
|---|---|
| Resume sample | resume-5 |
| Playhead ms | 56510 |
| Scroll delta | 539 px |
| Fraction after | 0.267 |

11. VERIFIED: progression exit resumes follow once. [verify/stage1int-results.json]
12. VERIFIED: resumed fraction equals 0.267 here. [verify/stage1int-results.json]
13. VERIFIED: page target fraction equals 0.25 design. [timeline-follow.ts:71]
14. INFERRED: resume jump matches paging target closely.
15. UNKNOWN: snap perception during resume jump here.

## Seek Isolation

16. VERIFIED: seek scroll delta equals 0 px here. [verify/stage1int-results.json]
17. VERIFIED: seek uses ruler click product path. [verify/stage1int-results.json]
18. VERIFIED: seek lands interior position correctly. [verify/stage1int-results.json]
19. VERIFIED: progression guard rejects seek deltas. [timeline-follow.ts:115]

## Zoom Anchor

| Sample | Fraction |
|---|---|
| Before zoom | 0.379 |
| After zoom | 0.489 |

20. VERIFIED: zoom fraction delta equals 0.110 here. [verify/stage1int-results.json]
21. VERIFIED: tolerance threshold equals 0.15 fraction. [verify/stage1int-results.json]
22. VERIFIED: zoom button title equals Zoom In here. [verify/stage1int-results.json]
23. VERIFIED: zoom resolves through selectZoom only. [timeline-scroll-sync-hook.ts:63]
24. UNKNOWN: anchor drift across multiple zooms here.

## Pause Resume Stability

25. VERIFIED: pause poll equals 45 ms here. [verify/stage1int-results.json]
26. VERIFIED: resume poll equals 289 ms here. [verify/stage1int-results.json]
27. VERIFIED: scroll stable while paused here. [verify/stage1int-results.json]
28. VERIFIED: playhead frozen while paused here. [verify/stage1int-results.json]
29. VERIFIED: playing resumes after pause cycle here. [verify/stage1int-results.json]

## Failed Runs Preserved

30. VERIFIED: scroller detection failure run preserved. [verify/stage1int-failedscroller-results.json]
31. VERIFIED: short follow window runs preserved here. [verify/stage1int-run2-results.json]
32. VERIFIED: zoom persistence runs preserved here. [verify/stage1int-run3-results.json]
33. VERIFIED: focus loss run preserved here. [verify/stage1int-run4-results.json]
34. VERIFIED: focus loss run preserved here. [verify/stage1int-run5-results.json]
35. VERIFIED: probe DOM structure stays preserved. [verify/stage1int-probe-results.json]

## Isolation Checks

36. VERIFIED: gate diff stays empty here. [delivery.rs:10]
37. VERIFIED: gate bytes equal 4194304 committed. [delivery.rs:10]
38. VERIFIED: no production edits occur this stage.
39. UNKNOWN: multi-hour interaction stability remains open.
40. UNKNOWN: trackpad gesture behavior remains open.
