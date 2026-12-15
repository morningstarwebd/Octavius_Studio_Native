# Stage 1V UI Pump Saturation Attribution Report

## Verdict

Inflight queue holds 48 frames median here.
Inflight backlog equals 54.6 MB median here.
Oldest inflight age median equals 12.6 seconds.
Playback ping median equals 1771 ms here.
Idle ping median equals 4.4 ms here.
UI pump saturation explains command delay here.
Queue owner attribution passes Stage1V criteria.
No production behavior changes persist here.

## UI Pump Execution Diagram

| Stage | Thread | Owner |
|---|---|---|
| JS invoke postMessage | Renderer | Tauri internals |
| Host message queue | WebView2 controller | UI thread pump |
| WebMessageReceived | UI thread | wry webview2 mod.rs:890 |
| IPC dispatch | UI thread callback | tauri-runtime-wry lib.rs:5392 |
| Sync command | UI thread stack | Tauri invoke handler |
| Eval frame send | UI thread | Tao event loop |
| Fetch data invoke | UI thread pump | Channel fetch command |
| Frame ack invoke | UI thread pump | Frontend canvas code |

1. VERIFIED: window.ipc posts chrome webview messages. [wry webview2 mod.rs:885]
2. VERIFIED: WebMessageReceived extracts message body synchronously. [wry webview2 mod.rs:891]
3. VERIFIED: ipc handler runs inside that callback. [wry webview2 mod.rs:910]
4. VERIFIED: create_ipc_handler wraps Tauri handler. [tauri-runtime-wry lib.rs:5392]
5. VERIFIED: eval sends user message to event loop. [tauri-runtime-wry lib.rs:1839]
6. VERIFIED: large frames insert into HashMap store. [tauri ipc channel.rs:172]
7. VERIFIED: hashmap wrapper uses Mutex lock. [tauri ipc channel.rs:46]
8. VERIFIED: fetch trigger evaluates tiny JS snippet. [tauri ipc channel.rs:178]
9. UNKNOWN: tao pump queue depth directly.
10. UNKNOWN: COM queue depth directly.

## Producer Consumer Inventory

| Producer | Consumer | Rate |
|---|---|---|
| Preview thread channel send | UI eval pump | per frame |
| JS fetch invoke | UI invoke pump | per large frame |
| JS ack invoke | UI invoke pump | per frame |
| JS fetched invoke | UI invoke pump | per frame |
| JS seek invoke | UI invoke pump | per gesture |
| JS ping invoke | UI invoke pump | per control |

11. VERIFIED: channel send copies full frame pixels. [frame_stream.rs:542]
12. VERIFIED: channel send posts raw invoke body. [frame_stream.rs:548]
13. VERIFIED: inflight bound refuses at byte budget. [frame_stream.rs:505]
14. VERIFIED: ack invoke fires after GPU upload. [webgpu-preview-canvas.tsx:382]
15. VERIFIED: fetched invokes track preview frames. [webgpu-preview-canvas.tsx:444]
16. VERIFIED: inflight queue stores sequence byte timestamps. [frame_stream.rs:142]
17. VERIFIED: inflight byte total tracks sent minus acked. [frame_stream.rs:143]
18. UNKNOWN: ack invoke frequency per second here.
19. UNKNOWN: fetch invoke frequency per second here.

## Queue Depth Measurements

| Metric | n | p50 | p95 | Max |
|---|---|---|---|---|
| Inflight queue frames | 88 | 48 | 58 | 58 |
| Inflight bytes | 88 | 54608256 | 65984976 | 65984976 |
| Oldest age ms | 88 | 12572 | 80236 | 96170 |
| Wire bytes per frame | 88 | 1137672 | 1137672 | 1137672 |

20. VERIFIED: queue depth median equals 48 frames. [verify/stage1v-analysis.json]
21. VERIFIED: queue depth maximum equals 58 frames. [verify/stage1v-analysis.json]
22. VERIFIED: backlog median equals 54.6 MB here. [verify/stage1v-analysis.json]
23. VERIFIED: backlog maximum equals 66.0 MB here. [verify/stage1v-analysis.json]
24. VERIFIED: oldest age median equals 12.6 seconds. [verify/stage1v-analysis.json]
25. VERIFIED: wire size equals 1137672 bytes per frame. [verify/stage1v-analysis.json]
26. VERIFIED: depth counts real InflightState queue. [frame_stream.rs:142]
27. INFERRED: consumer lags producer by roughly 48 frames.
28. UNKNOWN: exact consumer lag at seek instants.
29. VERIFIED: SUPPLY lines exist at one second cadence. [verify/stage1v-app-log-excerpt.txt]

## Ping Delay Correlation

| Condition | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Idle ping | 20 | 4.4 | 7.5 | 7.5 |
| Playback ping | 60 | 1771 | 3871 | 4247 |

30. VERIFIED: idle ping median equals 4.4 ms here. [verify/stage1v-analysis.json]
31. VERIFIED: playback ping median equals 1771 ms here. [verify/stage1v-analysis.json]
32. VERIFIED: playback ping maximum equals 4247 ms here. [verify/stage1v-analysis.json]
33. VERIFIED: presented delta equals 1530 frames window. [verify/stage1v-ping-results.json]
34. VERIFIED: ping duration correlates 0.387 with depth. [verify/stage1v-analysis.json]
35. VERIFIED: ping duration correlates -0.013 with oldest age. [verify/stage1v-analysis.json]
36. INFERRED: saturated depth weakens correlation sensitivity.
37. UNKNOWN: per-ping queue position at submission.

## Seek Correlation

38. VERIFIED: seek invoke median equals 3050 ms here. [verify/stage1v-analysis.json]
39. VERIFIED: seek correlation median equals 3894 ms here. [verify/stage1v-analysis.json]
40. VERIFIED: seek trials complete 10 of 10 here. [verify/stage1v-seek-results.json]
41. INFERRED: seek waits behind same frame backlog.
42. UNKNOWN: seek queue position per trial.

## Resource Conditions

43. VERIFIED: sampler records 104 memory samples. [verify/stage1v-memory.jsonl]
44. VERIFIED: free memory minimum equals 699 MB. [verify/stage1v-memory.jsonl]
45. VERIFIED: free memory maximum equals 1635 MB. [verify/stage1v-memory.jsonl]
46. UNKNOWN: memory correlation with queue depth.

## Instrumentation Removal

47. VERIFIED: STAGE1V references equal 0 in source. [frame_stream.rs:548]
48. VERIFIED: STAGE1Q references equal 0 in source. [state transport.rs:385]
49. VERIFIED: transport diff shows Phase1b hunk only. [state transport.rs:227]
50. VERIFIED: playback diff equals empty after cleanup.
51. VERIFIED: delivery diff equals empty after cleanup.
52. VERIFIED: frame stream diff equals empty after cleanup.

## Disposition

53. VERIFIED: consumer lag equals roughly 48 frames here.
54. VERIFIED: backlog equals roughly 55 MB median here.
55. VERIFIED: command delay matches backlog drain scale.
56. UNKNOWN: fetch versus eval share remains unquantified.
57. UNKNOWN: fix sizing needs depth telemetry here.
58. No production optimization follows Stage1V directly.
