# Stage 1W Frame Transport Path Separation Report

## Verdict

Eval path and fetch path converge on UI pump.
Fetch path carries every large frame payload here.
Inflight queue saturates near 64 MiB soft cap.
Fetched ack age median equals 4427 ms here.
Playback ping median equals 1671 ms here.
Backlog source attribution passes Stage1W criteria.
No production behavior changes persist here.

## Event Eval Path

| Stage | Owner |
|---|---|
| Channel send call | Preview thread |
| Payload store insert | Tauri ChannelDataIpcQueue |
| Eval trigger queue | Tao event loop proxy |
| Eval execution | UI thread |
| Fetch invoke initiation | Renderer JS thread |
| Callback delivery | Renderer JS thread |

1. VERIFIED: channel send copies frame pixels first. [frame_stream.rs:542]
2. VERIFIED: channel send posts raw invoke body. [frame_stream.rs:548]
3. VERIFIED: raw threshold equals only 1024 bytes. [tauri ipc channel.rs:39]
4. VERIFIED: large payloads insert into HashMap store. [tauri ipc channel.rs:172]
5. VERIFIED: store wrapper uses Mutex lock. [tauri ipc channel.rs:46]
6. VERIFIED: fetch trigger evaluates tiny JS snippet. [tauri ipc channel.rs:178]
7. VERIFIED: eval sends user message to event loop. [tauri-runtime-wry lib.rs:1839]
8. VERIFIED: eval execution runs on UI thread. [wry webview2 mod.rs:890]
9. UNKNOWN: tao queue depth per trial here.

## Fetch Path

| Stage | Owner |
|---|---|
| Fetch invoke postMessage | Renderer |
| Host queue wait | WebView2 controller |
| Fetch handler entry | UI thread |
| HashMap removal | Tauri channel queue |
| Response delivery | UI thread response |
| Buffer conversion | Renderer JS thread |
| GPU upload | Renderer JS thread |

10. VERIFIED: window.ipc posts chrome webview messages. [wry webview2 mod.rs:885]
11. VERIFIED: WebMessageReceived runs on UI thread. [wry webview2 mod.rs:891]
12. VERIFIED: handler extracts message body synchronously. [wry webview2 mod.rs:902]
13. VERIFIED: fetched ack closes inflight accounting. [frame_stream.rs:318]
14. VERIFIED: upload ack closes after GPU upload. [webgpu-preview-canvas.tsx:382]
15. VERIFIED: mailbox supersedes pending presentation items. [preview-frame-mailbox.ts:16]
16. UNKNOWN: fetch handler duration per frame here.
17. UNKNOWN: payload copy duration per frame here.

## Convergence Map

18. VERIFIED: both paths execute on UI pump.
19. VERIFIED: both paths execute JS on renderer thread.
20. VERIFIED: eval path queues on tao proxy.
21. VERIFIED: fetch path queues on WebView2 host.
22. INFERRED: pump serializes eval plus invoke callbacks.
23. INFERRED: renderer JS serializes fetch plus upload.
24. UNKNOWN: exact tao versus COM queue split.
25. UNKNOWN: lock hold times inside HashMap store.

## Backlog Behavior

| Metric | n | p50 | p95 | Max |
|---|---|---|---|---|
| Inflight frames | 203 | 49 | 58 | 58 |
| Inflight bytes | 203 | 55745928 | 65984976 | 65984976 |
| Oldest age ms | 203 | 15960 | 56551 | 96509 |
| Forgiven count | 203 | 0 | 0 | 0 |

26. VERIFIED: depth median equals 49 frames here. [verify/stage1w-analysis.json]
27. VERIFIED: depth maximum equals 58 frames here. [verify/stage1w-analysis.json]
28. VERIFIED: backlog median equals 55745928 bytes. [verify/stage1w-analysis.json]
29. VERIFIED: backlog maximum equals 65984976 bytes. [verify/stage1w-analysis.json]
30. VERIFIED: soft cap equals 67108864 bytes source. [frame_stream.rs:75]
31. VERIFIED: hard cap equals 268435456 bytes source. [frame_stream.rs:78]
32. VERIFIED: forgive threshold equals 500 ms source. [frame_stream.rs:81]
33. VERIFIED: forgiven counter stays 0 all samples. [verify/stage1w-analysis.json]
34. INFERRED: queue operates bounded near soft cap.
35. VERIFIED: ack pops entries from queue front. [frame_stream.rs:309]
36. VERIFIED: mailbox drops superseded JS presentations. [preview-frame-mailbox.ts:18]
37. UNKNOWN: eligible presentation count per backlog frame.

## Ack Age Measurements

| Kind | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Fetched ack age | 203 | 4427 | 6925 | 10170 |
| Upload ack age | 203 | 5779 | 6984 | 7091 |

38. VERIFIED: fetched age median equals 4427 ms. [verify/stage1w-analysis.json]
39. VERIFIED: fetched age maximum equals 10170 ms. [verify/stage1w-analysis.json]
40. VERIFIED: upload age median equals 5779 ms. [verify/stage1w-analysis.json]
41. VERIFIED: upload age maximum equals 7091 ms. [verify/stage1w-analysis.json]
42. INFERRED: consumer lag spans seconds per frame here.
43. UNKNOWN: per-frame fetch handler duration here.

## Command Delay Correlation

| Condition | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Idle ping | 20 | 3.9 | 5.7 | 5.7 |
| Playback ping | 60 | 1671 | 4315 | 5870 |
| Seek invoke exec | 30 | 4074 | 6608 | 8455 |

44. VERIFIED: idle ping median equals 3.9 ms here. [verify/stage1w-analysis.json]
45. VERIFIED: playback ping median equals 1671 ms here. [verify/stage1w-analysis.json]
46. VERIFIED: playback ping maximum equals 5870 ms here. [verify/stage1w-analysis.json]
47. VERIFIED: ping correlation with depth equals 0.24. [verify/stage1w-analysis.json]
48. VERIFIED: ping correlation with fetched age equals 0.299. [verify/stage1w-analysis.json]
49. VERIFIED: seek invoke median equals 4074 ms here. [verify/stage1w-analysis.json]
50. VERIFIED: presented delta equals 1415 frames window. [verify/stage1w-ping-results.json]
51. INFERRED: saturated depth weakens correlation sensitivity.
52. UNKNOWN: per-command queue position at submission.

## Resource Conditions

53. VERIFIED: sampler records 300 memory samples. [verify/stage1w-memory.jsonl]
54. VERIFIED: free memory minimum equals 368 MB. [verify/stage1w-memory.jsonl]
55. VERIFIED: free memory maximum equals 1492 MB. [verify/stage1w-memory.jsonl]
56. UNKNOWN: memory correlation with backlog depth.

## Instrumentation Removal

57. VERIFIED: STAGE1V references equal 0 in source. [frame_stream.rs:548]
58. VERIFIED: STAGE1Q references equal 0 in source. [state transport.rs:385]
59. VERIFIED: transport diff shows Phase1b hunk only. [state transport.rs:227]
60. VERIFIED: frame stream diff equals empty now.
61. VERIFIED: playback diff equals empty now.
62. VERIFIED: delivery diff equals empty now.

## Disposition

63. VERIFIED: fetch path carries every large frame.
64. VERIFIED: both paths converge on UI pump.
65. VERIFIED: backlog saturates near soft byte cap.
66. UNKNOWN: eval versus fetch time share remains open.
67. UNKNOWN: queue depth inside tao remains open.
68. No production optimization follows Stage1W directly.
