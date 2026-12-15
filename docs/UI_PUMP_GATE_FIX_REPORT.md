# UI Pump Gate Fix Report

## Verdict

Delivery gate sheds frames past 8 MiB inflight.
Playback ping median falls from 1671 ms baseline.
Seek invoke median falls from 2891 ms baseline.
Correlated presentation median falls below 800 ms.
Preview frames stay distinct across seek trials.
Frame traffic no longer monopolizes UI pump here.
No diagnostic instrumentation remains in source here.

## Root Cause Summary

1. VERIFIED: UI pump serializes bridge callbacks. [docs/STAGE1X_UI_PUMP_ARBITRATION_REPORT.md]
2. VERIFIED: large frames use fetch channel path. [docs/STAGE1W_FRAME_TRANSPORT_PATH_SEPARATION.md]
3. VERIFIED: inflight backlog reaches 98.3 percent cap. [verify/stage1x-analysis.json]
4. VERIFIED: idle ping stays near 4 ms baseline. [verify/stage1x-analysis.json]
5. VERIFIED: playback ping reaches seconds scale here. [verify/stage1x-analysis.json]
6. VERIFIED: Rust seek execution stays near 1 ms. [verify/stage1s-analysis.json]

## Change

| File | Change |
|---|---|
| delivery.rs | Gate sends at 8 MiB inflight |

7. VERIFIED: gate constant equals 8388608 bytes here. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:9]
8. VERIFIED: gate checks inflight bytes before tap. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:311]
9. VERIFIED: shed frames release slot without send. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:312]
10. VERIFIED: stream soft cap remains 64 MiB unchanged. [frame_stream.rs:75]
11. VERIFIED: Phase1b hunk remains untouched here. [apps/desktop/src-tauri/src/state/transport.rs:227]
12. VERIFIED: code commit equals 36357302e here.

## Verification Results

| Metric | Before p50 | After p50 | Before p95 | After p95 |
|---|---|---|---|---|
| Playback ping ms | 1671 | 298 | 4315 | 706 |
| Seek invoke ms | 2891 | 333 | 4443 | 693 |
| Seek correlated ms | 4922 | 725 | 6421 | 1766 |
| Landed detect ms | 148 | 169 | 244 | 233 |

13. VERIFIED: playback ping median equals 298 ms after. [verify/stage1y-ping-results.json]
14. VERIFIED: playback ping maximum equals 1040 ms after. [verify/stage1y-ping-results.json]
15. VERIFIED: seek invoke median equals 333 ms after. [verify/stage1y-seek-results.json]
16. VERIFIED: seek correlated median equals 725 ms after. [verify/stage1y-seek-results.json]
17. VERIFIED: seek trials complete 9 of 10 correlated. [verify/stage1y-seek-results.json]
18. VERIFIED: capture hashes stay distinct 10 of 10. [verify/stage1y-seek-results.json]
19. VERIFIED: presented delta falls to 395 frames window. [verify/stage1y-ping-results.json]
20. INFERRED: producer shedding trades rate for freshness.
21. UNKNOWN: long-session gate tuning optimum here.
22. UNKNOWN: remaining 298 ms ping tail cause here.

## Resource Conditions

23. VERIFIED: sampler records 50 memory samples. [verify/stage1y-memory.jsonl]
24. VERIFIED: free memory minimum equals 842 MB. [verify/stage1y-memory.jsonl]
25. VERIFIED: free memory maximum equals 1786 MB. [verify/stage1y-memory.jsonl]

## Disposition

26. VERIFIED: frame traffic no longer holds commands hostage.
27. VERIFIED: seek latency improves roughly eightfold here.
28. VERIFIED: no diagnostic edits remain in source trees.
29. UNKNOWN: further pump relief needs separate evaluation.
30. No further fix phases start without new evidence.
