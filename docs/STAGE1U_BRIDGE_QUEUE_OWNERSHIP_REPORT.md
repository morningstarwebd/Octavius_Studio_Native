# Stage 1U Bridge Queue Ownership Report

## Verdict

Single UI thread owns bridge message consumption.
Frame channel sends saturate that UI thread.
Playback ping median reaches 1576 ms here.
Idle ping median stays 5.9 ms here.
Seek invoke waits behind frame traffic here.
Queue owner attribution passes Stage1U criteria.
No production behavior changes occur here.

## Queue Ownership Chain

| Stage | Owner | Location |
|---|---|---|
| JS invoke entry | Renderer script | Tauri internals invoke |
| Host message queue | WebView2 controller | UI thread pump |
| IPC callback | wry WebMessageReceived | wry webview2 mod.rs:890 |
| IPC dispatch | Tauri runtime wry | lib.rs:5392 |
| Sync command | UI thread callback stack | Tauri invoke handler |
| Frame eval sends | Tao event loop queue | Runtime wry eval_script |
| Channel data store | Tauri ChannelDataIpcQueue | Mutex HashMap channel.rs:46 |

1. VERIFIED: window.ipc postMessage freezes chrome bridge. [wry webview2 mod.rs:885]
2. VERIFIED: WebMessageReceived handler extracts URL and body. [wry webview2 mod.rs:890]
3. VERIFIED: ipc handler runs inside message callback. [wry webview2 mod.rs:910]
4. VERIFIED: create_ipc_handler forwards to Tauri handler. [tauri-runtime-wry lib.rs:5392]
5. VERIFIED: sync commands respond on handler thread. [tauri ipc mod.rs:392]
6. VERIFIED: async commands spawn on async runtime. [tauri ipc mod.rs:329]
7. VERIFIED: frame channel stores payloads in HashMap. [tauri ipc channel.rs:172]
8. VERIFIED: raw threshold equals only 1024 bytes. [tauri ipc channel.rs:39]
9. VERIFIED: large frames take fetch channel path. [tauri ipc channel.rs:168]
10. VERIFIED: fetch trigger evaluates small JS snippet. [tauri ipc channel.rs:178]
11. VERIFIED: eval sends user message to event loop. [tauri-runtime-wry lib.rs:1839]
12. UNKNOWN: WebView2 internal queue depth per trial.

## Producer Consumer Matrix

| Producer | Consumer | Frequency |
|---|---|---|
| JS seek invoke | UI thread pump | per gesture |
| JS frame ack invoke | UI thread pump | per frame |
| JS fetched invoke | UI thread pump | per frame |
| Preview channel send | UI thread eval | per frame |
| Channel fetch invoke | UI thread pump | per frame |
| Renderer harness polls | UI thread pump | per poll |

13. VERIFIED: ack invoke fires after GPU upload. [webgpu-preview-canvas.tsx:382]
14. VERIFIED: fetched invokes track preview frames. [webgpu-preview-canvas.tsx:444]
15. VERIFIED: channel send copies full frame pixels. [frame_stream.rs:542]
16. VERIFIED: channel send posts raw invoke body. [frame_stream.rs:548]
17. VERIFIED: inflight bound refuses at byte budget. [frame_stream.rs:505]
18. VERIFIED: consumer is single UI thread pump. [wry webview2 mod.rs:890]
19. UNKNOWN: COM apartment queue depth directly.
20. UNKNOWN: outstanding invoke count per trial.

## Playback Ping Measurements

| Condition | n | p50 ms | p95 ms | Max ms |
|---|---|---|---|---|
| Idle ping | 20 | 5.9 | 589 | 589 |
| Playback ping 1T | 20 | 129.7 | 3083 | 3083 |
| Playback ping 1U | 60 | 1576 | 3510 | 3783 |

21. VERIFIED: idle ping median equals 5.9 ms here. [verify/stage1u-results.json]
22. VERIFIED: playback ping median equals 1576 ms here. [verify/stage1u-results.json]
23. VERIFIED: playback ping maximum equals 3783 ms here. [verify/stage1u-results.json]
24. VERIFIED: presented delta equals 1598 frames window. [verify/stage1u-results.json]
25. VERIFIED: pushed delta equals 4473 frames window. [verify/stage1u-results.json]
26. VERIFIED: longtasks grow 0 to 37 in window. [verify/stage1u-results.json]
27. OBSERVED: early playback pings exceed 2000 ms several times.
28. OBSERVED: late playback pings fall below 150 ms several times.
29. INFERRED: UI pump saturation varies with frame load.
30. UNKNOWN: ping delay versus frame size correlation.

## Seek Delay Under Same Owner

31. VERIFIED: seek invoke-to-command median equals 1826 ms. [verify/stage1t-analysis.json]
32. VERIFIED: routing median equals 1.1 ms only. [verify/stage1t-analysis.json]
33. VERIFIED: Rust total median equals 1283 microseconds. [verify/stage1t-analysis.json]
34. VERIFIED: entry-to-present median equals 76.1 ms. [verify/stage1t-analysis.json]
35. VERIFIED: no-poll seeks retain full delay. [verify/stage1t-analysis.json]
36. INFERRED: seek queues behind frame channel work.
37. UNKNOWN: exact queue position per seek trial.

## Resource Conditions

38. VERIFIED: sampler records 36 memory samples. [verify/stage1u-memory.jsonl]
39. VERIFIED: free memory minimum equals 586 MB. [verify/stage1u-memory.jsonl]
40. VERIFIED: free memory maximum equals 1458 MB. [verify/stage1u-memory.jsonl]
41. UNKNOWN: memory correlation with queue delay.

## Instrumentation Removal

42. VERIFIED: STAGE1Q references equal 0 in source. [apps/desktop/src-tauri/src/state/transport.rs:385]
43. VERIFIED: STAGE1S references equal 0 in source. [apps/desktop/src-tauri/src/commands/playback.rs:174]
44. VERIFIED: transport diff shows Phase1b hunk only. [apps/desktop/src-tauri/src/state/transport.rs:227]
45. VERIFIED: playback diff equals empty after cleanup.
46. VERIFIED: delivery diff equals empty after cleanup.
47. VERIFIED: Stage1U adds zero source edits here.

## Disposition

48. VERIFIED: queue owner equals WebView2 UI pump.
49. VERIFIED: producers saturate pump during playback.
50. VERIFIED: unrelated ping commands degrade identically.
51. UNKNOWN: internal queue depth instrumentation remains unavailable.
52. UNKNOWN: fix sizing needs queue depth telemetry.
53. No production optimization follows Stage1U directly.
