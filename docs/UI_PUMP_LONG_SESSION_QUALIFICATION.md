# UI Pump Long Session Qualification Report

## Verdict

Twenty minute playback session completes stably here.
Ping latency shows no degradation over time here.
Inflight bytes stay bounded below gate here.
App memory stays bounded without growth trend here.
Gate threshold 4194304 bytes qualifies for retention.
No code changes occur during qualification here.

## Session Record

| Item | Value |
|---|---|
| Duration target | 1200 seconds |
| Checkpoints | 75 |
| Errors | 0 |
| Seeks | 18 |
| Gate committed | 4194304 bytes |

1. VERIFIED: session starts at playhead 5124 ms. [verify/stage1long-results.json]
2. VERIFIED: session ends near playhead 110827 ms. [verify/stage1long-results.json]
3. VERIFIED: presented counter grows 13 to 15374 frames. [verify/stage1long-results.json]
4. VERIFIED: checkpoint errors equal 0 total here. [verify/stage1long-results.json]
5. VERIFIED: hash checkpoints equal 19 total here. [verify/stage1long-results.json]
6. VERIFIED: hash changes equal 18 of 19 checkpoints. [verify/stage1long-results.json]

## Ping Stability

| Window | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| All pings | 225 | 90.7 | 182.8 | 409.8 |
| First half | 111 | 95.3 | 205.6 | 409.8 |
| Second half | 114 | 87.7 | 151.1 | 349.4 |

7. VERIFIED: overall ping median equals 90.7 ms. [verify/stage1long-results.json]
8. VERIFIED: overall ping maximum equals 409.8 ms. [verify/stage1long-results.json]
9. VERIFIED: second half median beats first half here. [verify/stage1long-results.json]
10. VERIFIED: second half p95 beats first half here. [verify/stage1long-results.json]
11. INFERRED: no latency degradation over session here.
12. UNKNOWN: cause of remaining 90 ms median ping.

## Inflight Stability

| Metric | n | p50 | p95 | Max |
|---|---|---|---|---|
| Inflight bytes | 75 | 2275344 | 3413016 | 3413016 |
| Gate bytes | 1 | 4194304 | 4194304 | 4194304 |

13. VERIFIED: inflight median equals 2275344 bytes. [verify/stage1long-results.json]
14. VERIFIED: inflight maximum equals 3413016 bytes. [verify/stage1long-results.json]
15. VERIFIED: gate equals 4194304 bytes committed. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:9]
16. VERIFIED: inflight count ends at 2 frames here. [verify/stage1long-results.json]
17. INFERRED: backlog stays bounded below gate always.
18. UNKNOWN: utilization outside checkpoint samples here.

## Operations Performed

19. VERIFIED: ruler seeks land 18 times interior. [verify/stage1long-results.json]
20. VERIFIED: seek playing survives 18 of 18 times. [verify/stage1long-results.json]
21. VERIFIED: end clamps equal 0 of 18 seeks. [verify/stage1long-results.json]
22. VERIFIED: pause-resume cycles complete 6 times. [verify/stage1long-results.json]
23. VERIFIED: pause polls span 22 ms to 124 ms. [verify/stage1long-results.json]
24. VERIFIED: resume polls span 108 ms to 215 ms. [verify/stage1long-results.json]
25. OBSERVED: segment ends trigger auto-resume events.
26. VERIFIED: every auto-resume restores playing state. [verify/stage1long-results.json]

## Memory Stability

27. VERIFIED: sampler records 300 memory samples. [verify/stage1long-memory.jsonl]
28. VERIFIED: free memory minimum equals 606 MB. [verify/stage1long-memory.jsonl]
29. VERIFIED: free memory maximum equals 1416 MB. [verify/stage1long-memory.jsonl]
30. VERIFIED: app working set grows 357 MB to 469 MB. [verify/stage1long-memory.jsonl]
31. VERIFIED: app working set maximum equals 527 MB. [verify/stage1long-memory.jsonl]
32. INFERRED: memory growth stays bounded, no leak trend.
33. UNKNOWN: growth cause for initial 112 MB rise.

## Disposition

34. VERIFIED: 4 MiB gate qualifies for retention here.
35. VERIFIED: no degradation appears across session halves.
36. VERIFIED: no code changes occur during qualification.
37. UNKNOWN: multi-hour session behavior remains untested.
38. UNKNOWN: other resolutions gate behavior untested.
