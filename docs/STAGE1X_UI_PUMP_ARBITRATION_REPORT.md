# Stage 1X UI Pump Arbitration Report

## Verdict

Single UI pump serializes all bridge callbacks.
Fetch path queues payloads in HashMap store.
Eval path queues through tao event loop.
Sync commands execute on UI callback stack.
Soft cap bounds inflight bytes at 64 MiB.
Utilization median equals 83.1 percent here.
Playback ping tail reaches 6200 ms p95 here.
Arbitration attribution passes Stage1X criteria.

## Scheduling Semantics

| Path | Queue | Consumer | Priority |
|---|---|---|---|
| JS invoke | WebView2 host queue | UI thread | none |
| Eval send | Tao user-event queue | UI thread | none |
| Fetch data | HashMap plus fetch invoke | UI thread | none |
| Sync command | Invoke callback stack | UI thread | none |
| Async command | Tokio runtime spawn | Runtime threads | none |

1. VERIFIED: window.ipc posts chrome webview messages. [wry webview2 mod.rs:885]
2. VERIFIED: WebMessageReceived runs on UI thread. [wry webview2 mod.rs:891]
3. VERIFIED: ipc handler runs inside message callback. [wry webview2 mod.rs:910]
4. VERIFIED: create_ipc_handler forwards to Tauri handler. [tauri-runtime-wry lib.rs:5392]
5. VERIFIED: sync commands respond on handler thread. [tauri ipc mod.rs:392]
6. VERIFIED: async commands spawn on async runtime. [tauri ipc mod.rs:329]
7. VERIFIED: eval sends user message to event loop. [tauri-runtime-wry lib.rs:1839]
8. VERIFIED: channel send copies frame pixels first. [frame_stream.rs:542]
9. VERIFIED: channel large payloads enter HashMap store. [tauri ipc channel.rs:172]
10. VERIFIED: fetch trigger invokes back through bridge. [tauri ipc channel.rs:178]
11. INFERRED: pump serializes eval plus invoke callbacks.
12. UNKNOWN: tao versus COM queue split here.
13. UNKNOWN: per-callback duration inside Tauri crates.

## Acknowledgement Lifecycle

| Kind | Emitter | Consumer | Age measures |
|---|---|---|---|
| Fetched | JS at fetch receipt | FrameStream accounting | Stamp to fetched ack |
| Upload | JS after GPU upload | FrameStream accounting | Stamp to upload ack |
| Forgiven | Inflight admit path | FrameStream accounting | Aged entry eviction |

14. VERIFIED: ack pops entries up to sequence. [frame_stream.rs:309]
15. VERIFIED: fetched ack records age sample. [frame_stream.rs:318]
16. VERIFIED: upload ack records age sample. [frame_stream.rs:319]
17. VERIFIED: ages sample stamped entries only. [frame_stream.rs:301]
18. VERIFIED: duplicate acks record nothing new. [frame_stream.rs:301]
19. VERIFIED: forgiven increments only on eviction. [frame_stream.rs:406]
20. VERIFIED: forgiveness releases accounting only here. [frame_stream.rs:38]
21. INFERRED: ack age equals queue residence time.
22. UNKNOWN: ack delay versus processing delay split.

## Soft Cap Behavior

| Item | Value |
|---|---|
| Soft cap | 67108864 bytes |
| Hard cap | 268435456 bytes |
| Forgive age | 500 ms |
| Forgiven budget | 67108864 bytes |
| Utilization median | 83.1 percent |
| Utilization p95 | 98.3 percent |

23. VERIFIED: soft cap equals 64 MiB source. [frame_stream.rs:75]
24. VERIFIED: hard cap equals 256 MiB source. [frame_stream.rs:78]
25. VERIFIED: admit checks before channel submission. [frame_stream.rs:387]
26. VERIFIED: over-cap aged entries forgive first. [frame_stream.rs:389]
27. VERIFIED: still-over-cap sends refuse admission. [frame_stream.rs:415]
28. VERIFIED: refusal returns Backpressured outcome. [frame_stream.rs:66]
29. VERIFIED: caller drops frame, newest-wins retries. [frame_stream.rs:63]
30. VERIFIED: cap scope equals one attached stream. [frame_stream.rs:150]
31. VERIFIED: forgiven counter stays zero all samples. [verify/stage1x-analysis.json]
32. INFERRED: queue sits bounded near soft cap here.
33. UNKNOWN: Tauri HashMap entry count here.

## Queue Measurements

| Metric | n | p50 | p95 | Max |
|---|---|---|---|---|
| Inflight frames | 483 | 49 | 58 | 58 |
| Inflight bytes | 483 | 55745928 | 65984976 | 65984976 |
| Utilization pct | 483 | 83.1 | 98.3 | 98.3 |
| Oldest age ms | 483 | 18743 | 75606 | 99180 |
| Fetched age ms | 483 | 4894 | 6886 | 8149 |
| Upload age ms | 483 | 4867 | 6772 | 6772 |

34. VERIFIED: depth median equals 49 frames here. [verify/stage1x-analysis.json]
35. VERIFIED: utilization median equals 83.1 percent. [verify/stage1x-analysis.json]
36. VERIFIED: utilization maximum equals 98.3 percent. [verify/stage1x-analysis.json]
37. VERIFIED: oldest age median equals 18743 ms. [verify/stage1x-analysis.json]
38. VERIFIED: fetched age median equals 4894 ms. [verify/stage1x-analysis.json]
39. VERIFIED: upload age median equals 4867 ms. [verify/stage1x-analysis.json]
40. VERIFIED: wire size equals 1137672 bytes per frame. [verify/stage1x-analysis.json]

## Command Delay Correlation

| Condition | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Idle ping | 20 | 4.2 | 11.6 | 11.6 |
| Playback ping | 60 | 9.1 | 6200 | 6539 |
| Seek invoke exec | 10 | 3470 | 5844 | 5844 |

41. VERIFIED: idle ping median equals 4.2 ms here. [verify/stage1x-analysis.json]
42. VERIFIED: playback ping median equals 9.1 ms here. [verify/stage1x-analysis.json]
43. VERIFIED: playback ping p95 equals 6200 ms here. [verify/stage1x-analysis.json]
44. VERIFIED: ping correlation with depth equals 0.301. [verify/stage1x-analysis.json]
45. VERIFIED: ping correlation with fetched age equals 0.038. [verify/stage1x-analysis.json]
46. VERIFIED: seek invoke median equals 3470 ms here. [verify/stage1x-analysis.json]
47. VERIFIED: presented delta equals 1001 frames window. [verify/stage1x-ping-results.json]
48. INFERRED: bimodal ping reflects pump saturation bursts.
49. UNKNOWN: per-command queue position at submission.

## Resource Conditions

50. VERIFIED: sampler records 147 memory samples. [verify/stage1x-memory.jsonl]
51. VERIFIED: free memory minimum equals 460 MB. [verify/stage1x-memory.jsonl]
52. VERIFIED: free memory maximum equals 1515 MB. [verify/stage1x-memory.jsonl]
53. UNKNOWN: memory correlation with utilization here.

## Instrumentation Removal

54. VERIFIED: STAGE1V references equal 0 in source. [frame_stream.rs:548]
55. VERIFIED: STAGE1Q references equal 0 in source. [state transport.rs:385]
56. VERIFIED: transport diff shows Phase1b hunk only. [state transport.rs:227]
57. VERIFIED: frame stream diff equals empty now.
58. VERIFIED: playback diff equals empty now.
59. VERIFIED: delivery diff equals empty now.

## Disposition

60. VERIFIED: one queue holds 49 frames median.
61. VERIFIED: cap utilization reaches 98.3 percent max.
62. VERIFIED: sync commands share pump with frames.
63. UNKNOWN: eval versus fetch time share remains open.
64. UNKNOWN: tao versus COM split remains open.
65. No production optimization follows Stage1X directly.
