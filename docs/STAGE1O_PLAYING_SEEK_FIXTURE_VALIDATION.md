# Stage 1O Playing Seek Fixture Validation Report

## Verdict

Seeded fixture loads real video clip correctly.
Five playing seeks land at distinct positions.
Playback stays active through every seek.
Generation counters correlate every presentation.
Endpoint clamping occurs zero times here.
Reference pixel matching stays inconclusive here.
Fixture validation passes Stage1O criteria.

## Fixture Identity

| Item | Value |
|---|---|
| Project | Stage1O Fixture |
| Clip id | clip-v1 type video |
| Asset | 6cd86c351150ad2a.mp4 |
| Codec | AV1 plus AAC |
| Stream | 1920 by 1080 at 59.94 fps |
| Asset duration | 662.883 seconds |
| Timeline segment | 0 ms to 120000 ms |
| Canvas | 1920 by 1080 |

1. VERIFIED: seed script writes acs_project_v1 storage. [verify/stage1o-seed-results.json]
2. VERIFIED: boot finds Stage1O Fixture name. [verify/stage1o-seed-results.json]
3. VERIFIED: perf duration equals 120000 ms. [verify/stage1o-seed-results.json]
4. VERIFIED: project clips contain clip-v1 video. [verify/stage1o-seed-results.json]
5. VERIFIED: asset URL targets project-da32195 assets. [verify/stage1o-seed-results.json]
6. VERIFIED: ffprobe reports AV1 video stream. [verify/stage1o-results.json]
7. VERIFIED: ffprobe reports AAC audio stream. [verify/stage1o-results.json]
8. VERIFIED: stream width equals 1920 pixels. [verify/stage1o-results.json]
9. VERIFIED: stream height equals 1080 pixels. [verify/stage1o-results.json]
10. VERIFIED: asset duration equals 662.883 seconds.
11. OBSERVED: frames differ strongly from 10 seconds.
12. VERIFIED: preview backing equals 2400 by 1350. [verify/stage1o-results.json]

## Playback Verification Per Trial

| Rep | Start ms | Play ms | Advance ms | Frames change |
|---|---|---|---|---|
| 0 | 10000 | 6 | 936 | yes |
| 1 | 30000 | 92 | 621 | yes |
| 2 | 50000 | 164 | 879 | yes |
| 3 | 70000 | 120 | 1255 | yes |
| 4 | 90000 | 173 | 1264 | yes |

13. VERIFIED: playback promotion succeeds 5 of 5. [verify/stage1o-results.json]
14. VERIFIED: clock advance exceeds 600 ms all trials. [verify/stage1o-results.json]
15. VERIFIED: play captures change hashes 5 of 5. [verify/stage1o-results.json]
16. VERIFIED: still playing survives 5 of 5 seeks. [verify/stage1o-results.json]
17. VERIFIED: setup seeks use stage1o-setup origin. [verify/stage1o-results.json]
18. VERIFIED: measured seeks use ruler clicks only. [verify/stage1o-results.json]

## Seek Position Validation

| Rep | Before ms | Landed ms | Clamped |
|---|---|---|---|
| 0 | 13970 | 18214 | no |
| 1 | 35674 | 31571 | no |
| 2 | 59782 | 75609 | no |
| 3 | 76875 | 86812 | no |
| 4 | 97062 | 110545 | no |

19. VERIFIED: landed positions differ every trial. [verify/stage1o-results.json]
20. VERIFIED: landed positions stay below 120000 ms. [verify/stage1o-results.json]
21. VERIFIED: landed positions exceed 10000 ms all trials. [verify/stage1o-results.json]
22. VERIFIED: duration equals 120000 ms loaded project. [verify/stage1o-results.json]
23. VERIFIED: clip trim spans 0 ms to 120000 ms. [verify/stage1o-seed-results.json]
24. INFERRED: clip-local position equals timeline position.
25. UNKNOWN: ruler pixel-to-time mapping formula.
26. VERIFIED: transport log confirms ruler seek origins. [verify/stage1o-app-log-excerpt.txt]

## Presentation Correlation

| Rep | Landed ms | Corr ms | Gen base | Gen corr | PTS minus landed |
|---|---|---|---|---|---|
| 0 | 18214 | 5907 | 16 | 18 | 855 |
| 1 | 31571 | 4610 | 22 | 24 | -2538 |
| 2 | 75609 | 5533 | 28 | 30 | 2201 |
| 3 | 86812 | 4638 | 34 | 36 | -693 |
| 4 | 110545 | 3990 | 40 | 42 | -2554 |

27. VERIFIED: generation increments exactly twice per click. [verify/stage1o-results.json]
28. VERIFIED: published gen equals consumed gen at detection. [verify/stage1o-results.json]
29. VERIFIED: requested gen equals published gen at detection. [verify/stage1o-results.json]
30. VERIFIED: post-seek capture hash differs pre-seek hash. [verify/stage1o-results.json]
31. VERIFIED: correlation poll step equals 25 ms. [verify/stage1o-results.json]
32. INFERRED: generation bump proves seek-causal presentation.
33. UNKNOWN: presented PTS precision within 2.6 seconds.
34. UNKNOWN: exact canvas presentation timestamp per trial.
35. VERIFIED: generic presented counter plays no detector role.

## Reference Frame Comparison

| Rep | Post MAE | Pre MAE |
|---|---|---|
| 0 | 32.75 | 34.52 |
| 1 | 28.04 | 28.01 |
| 2 | 70.78 | 82.46 |
| 3 | 31.68 | 38.89 |
| 4 | 28.67 | 27.96 |

36. VERIFIED: reference frames decode via ffmpeg. [verify/stage1o-analysis.json]
37. VERIFIED: post MAE wins in 3 of 5 trials. [verify/stage1o-analysis.json]
38. UNKNOWN: absolute source-frame correctness per trial.
39. INFERRED: playback advance pollutes post capture timing.
40. UNKNOWN: preview grading effect on pixel MAE.

## Instrumentation Coverage

| Stage | Coverage |
|---|---|
| Frontend intent | click epoch recorded |
| Handler execution | telemetry aggregate only |
| IPC dispatch split | unknown |
| Rust gate wait | STAGE1I truncated ms |
| Rust gate acquisition | not separate |
| Rust gate hold | STAGE1I truncated ms |
| Audio play-at | STAGE1I truncated ms |
| Session seek plans | unknown |
| Decoder reposition | unknown |
| First decoded frame | generation poll proxy |
| Provider delivery | aggregate counters only |
| Preview queue arrival | unknown |
| Canvas presentation | screenshot plus generation |

41. VERIFIED: click epoch recorded per trial. [verify/stage1o-results.json]
42. VERIFIED: invoke execution spans 2398 ms minimum. [verify/stage1o-results.json]
43. VERIFIED: invoke execution spans 3658 ms maximum. [verify/stage1o-results.json]
44. VERIFIED: landed detection spans 134 ms minimum.
45. VERIFIED: landed detection spans 237 ms maximum.
46. VERIFIED: STAGE1I ruler lines equal 10 total. [verify/stage1o-app-log-excerpt.txt]
47. VERIFIED: gate wait equals 0 ms all lines.
48. VERIFIED: audio fields equal 0 ms all lines.
49. VERIFIED: hold nonzero on 2 of 10 lines.
50. VERIFIED: rebuild lines equal 1 boot line only.
51. VERIFIED: first-frame lines equal 1 boot line only.
52. UNKNOWN: unmeasured stages stay unreported as zero.

## Resource Conditions

53. VERIFIED: sampler records 53 memory samples. [verify/stage1o-memory.jsonl]
54. VERIFIED: free memory minimum equals 781 MB. [verify/stage1o-memory.jsonl]
55. VERIFIED: free memory maximum equals 1707 MB. [verify/stage1o-memory.jsonl]
56. VERIFIED: RESOURCE lines equal 0 in excerpt. [verify/stage1o-app-log-excerpt.txt]
57. UNKNOWN: memory correlation with correlation latency.

## Disposition

58. VERIFIED: all five exit trials pass validity checks.
59. VERIFIED: no production code changes occur here.
60. UNKNOWN: 30-trial attribution remains uncollected here.
61. UNKNOWN: invoke execution gap source remains open.
62. Team proceeds to 30-trial run after Stage1O.
