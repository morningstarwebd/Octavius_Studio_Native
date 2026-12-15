# UI Pump Gate Tuning Report

## Verdict

Four MiB gate balances latency and frame rate.
Playback ping median equals 117 ms at 4 MiB.
Playback ping median equals 72 ms at 2 MiB.
Seek invoke stays below 100 ms median both.
Committed gate equals 4194304 bytes exactly here.
No diagnostic instrumentation remains in source here.

## Sweep Results

| Gate | Ping p50 ms | Ping p95 ms | Presented delta |
|---|---|---|---|
| No gate 64 MiB | 1671 | 4315 | 1415 |
| 8388608 bytes | 298 | 706 | 395 |
| 4194304 bytes | 117 | 314 | 218 |
| 2097152 bytes | 72 | 116 | 114 |

1. VERIFIED: no-gate playback ping median equals 1671 ms. [verify/stage1w-analysis.json]
2. VERIFIED: 8 MiB playback ping median equals 298 ms. [verify/stage1y-ping-results.json]
3. VERIFIED: 4 MiB playback ping median equals 117 ms. [verify/stage1z4-ping-results.json]
4. VERIFIED: 2 MiB playback ping median equals 72 ms. [verify/stage1z-ping-results.json]
5. VERIFIED: 4 MiB ping maximum equals 421 ms here. [verify/stage1z4-ping-results.json]
6. VERIFIED: 2 MiB ping maximum equals 200 ms here. [verify/stage1z-ping-results.json]
7. VERIFIED: presented delta falls as gate shrinks here. [verify/stage1z4-ping-results.json]
8. INFERRED: producer shedding trades rate for freshness.

## Seek Verification

| Gate | Invoke p50 ms | Corr p50 ms | Playing |
|---|---|---|---|
| 8 MiB | 333 | 725 | 9 of 10 |
| 4 MiB | 87 | 281 | 5 of 5 |
| 2 MiB | 62 | 548 | 5 of 5 |

9. VERIFIED: 4 MiB seek invoke median equals 87 ms. [verify/stage1z4-seek-results.json]
10. VERIFIED: 4 MiB seek corr median equals 281 ms. [verify/stage1z4-seek-results.json]
11. VERIFIED: 2 MiB seek invoke median equals 62 ms. [verify/stage1z-seek-results.json]
12. VERIFIED: 2 MiB seek corr median equals 548 ms. [verify/stage1z-seek-results.json]
13. VERIFIED: committed gate equals 4194304 bytes. [apps/desktop/src-tauri/src/preview_loop/delivery.rs:9]
14. VERIFIED: tuning commit equals 6dc57c301 here.
15. VERIFIED: Phase1b hunk remains untouched here. [apps/desktop/src-tauri/src/state/transport.rs:227]

## Sustained Playback

16. VERIFIED: memory samples equal 19 at 4 MiB. [verify/stage1z4-memory.jsonl]
17. VERIFIED: free memory minimum equals 1111 MB here. [verify/stage1z4-memory.jsonl]
18. VERIFIED: free memory maximum equals 1490 MB here. [verify/stage1z4-memory.jsonl]
19. VERIFIED: idle ping median equals 3.9 ms at 4 MiB. [verify/stage1z4-ping-results.json]
20. UNKNOWN: long-session gate behavior beyond minutes.
21. UNKNOWN: resolution scaling of gate optimum here.
22. UNKNOWN: frame-rate scaling of gate optimum here.

## Disposition

23. VERIFIED: 4 MiB gate preserves command responsiveness.
24. VERIFIED: 2 MiB gate halves presented frame volume.
25. INFERRED: 4 MiB balances latency against smoothness.
26. No further tuning follows without new evidence.
