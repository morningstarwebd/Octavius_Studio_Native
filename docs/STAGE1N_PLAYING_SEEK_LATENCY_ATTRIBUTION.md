# Stage 1N Playing Seek Latency Attribution Report

## Verdict

Thirty playing-seek trials run and recorded.
Project loads Phase1E Aligned only here.
Ruler requests clamp at 10000 ms end.
Playback stops after every measured seek.
Capture hashes stay identical across trials.
Presented counter fires on regular frames too.
Stage attribution remains unresolved after Stage1N.
No production playback defect is confirmed.

## Environment and Contention

| Item | Value |
|---|---|
| App pid measured | 32108 |
| Server pid | 36516 |
| Project name | Phase1E Aligned |
| Project clips | clip-text only |
| Project duration | 10000 ms |

1. VERIFIED: boot URL equals http://localhost:3000/. [verify/stage1n-results.json]
2. VERIFIED: boot readyState equals complete. [verify/stage1n-results.json]
3. VERIFIED: harness issues zero navigate calls. [verify/stage1n-results.json]
4. VERIFIED: clip list contains only clip-text. [verify/stage1n-results.json]
5. VERIFIED: duration equals 10000 ms exactly. [verify/stage1n-results.json]
6. OBSERVED: typography bench launches competing instances repeatedly.
7. OBSERVED: bench cycles kill two team launches.
8. OBSERVED: pid 1412 stops at gst-configured stage.
9. OBSERVED: pid 16672 exits after menu probes.
10. VERIFIED: team waits 180 seconds clear window.
11. VERIFIED: measured pid 32108 survives full run. [verify/stage1n-app-log-excerpt.txt]

## Trial Results

| Metric | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Click to presented increment | 30 | 45 | 67 | 81 |
| Frontend invoke execution | 30 | 93.9 | 128.2 | 138 |
| Frontend invoke queued | 30 | 0 | 0 | 0 |
| Screenshot capture duration | 30 | 63 | 83 | 90 |

12. VERIFIED: all 30 trials record without exceptions. [verify/stage1n-results.json]
13. VERIFIED: play starts succeed 30 of 30 times. [verify/stage1n-results.json]
14. VERIFIED: captures succeed 30 of 30 times. [verify/stage1n-results.json]
15. VERIFIED: still-playing count equals 0 of 30. [verify/stage1n-results.json]
16. VERIFIED: distinct capture hashes equal 1 total. [verify/stage1n-results.json]
17. VERIFIED: playhead after equals 10000 ms all trials. [verify/stage1n-results.json]
18. VERIFIED: first-presented equals landed time each trial. [verify/stage1n-results.json]
19. INFERRED: presented counter increments on regular frames.
20. INFERRED: first-presented detection lacks seek specificity.
21. UNKNOWN: first post-seek frame timestamp per trial.
22. UNKNOWN: presented PTS per trial remains unrecorded.

## Rust Stage Evidence

| Stage | Nonzero lines |
|---|---|
| Gate wait | 0 of 60 |
| Audio session | 0 of 60 |
| Audio total | 0 of 60 |
| Gate hold | 0 of 60 |
| Total seek | 0 of 60 |

23. VERIFIED: STAGE1I ruler lines equal 60 total. [verify/stage1n-app-log-excerpt.txt]
24. VERIFIED: gate wait field equals 0 ms always.
25. VERIFIED: audio fields equal 0 ms always.
26. VERIFIED: hold field equals 0 ms always.
27. VERIFIED: total field equals 0 ms always.
28. VERIFIED: millisecond truncation floors sub-ms values.
29. INFERRED: Rust seek execution stays below 1 ms.
30. VERIFIED: transport requests equal 10000 ms 60 times.
31. VERIFIED: landed equals 0 ms on 33 lines.
32. VERIFIED: window first-frame lines equal 0 total.
33. VERIFIED: window rebuild lines equal 0 total.
34. UNKNOWN: decoder reposition duration per trial.
35. UNKNOWN: first decoded frame timestamp per trial.
36. UNKNOWN: provider delivery duration per trial.
37. UNKNOWN: preview queue arrival timestamp per trial.
38. UNKNOWN: canvas presentation timestamp per trial.

## Frontend Invoke Evidence

39. VERIFIED: invoke execution median equals 93.9 ms. [verify/stage1n-results.json]
40. VERIFIED: invoke execution maximum equals 138 ms. [verify/stage1n-results.json]
41. VERIFIED: queued time equals 0 ms all trials. [verify/stage1n-results.json]
42. VERIFIED: invoke median exceeds presented median here.
43. INFERRED: telemetry window starts before click dispatch.
44. INFERRED: frontend driver adds non-Rust seek time.
45. UNKNOWN: IPC dispatch duration per trial.
46. UNKNOWN: frontend intent timestamp per trial.
47. UNKNOWN: sample belonging certainty per trial.

## Resource Conditions

48. VERIFIED: sampler records 19 memory samples. [verify/stage1n-memory.jsonl]
49. VERIFIED: sampler free minimum equals 1398 MB. [verify/stage1n-memory.jsonl]
50. VERIFIED: sampler free maximum equals 1682 MB. [verify/stage1n-memory.jsonl]
51. VERIFIED: RESOURCE lines equal 0 in excerpt. [verify/stage1n-app-log-excerpt.txt]
52. UNKNOWN: capture correlation with memory pressure here.

## Disposition

53. VERIFIED: trials preserve every failure mode here.
54. VERIFIED: end clamp invalidates position variation.
55. VERIFIED: text-only project lacks video decoder load.
56. UNKNOWN: clip663 playing-seek attribution remains open.
57. UNKNOWN: 315 ms invoke gap remains unexplained.
58. No production code changes occur in Stage1N.
59. Stage1N trials do not qualify playing seeks.
60. Rerun requires long-video project loaded first.
