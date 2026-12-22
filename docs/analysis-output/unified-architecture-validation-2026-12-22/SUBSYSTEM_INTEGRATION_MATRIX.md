# Subsystem Integration Matrix

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Evidence:** VERIFIED = source read this session · RUNTIME = executed this session · REPORTED = Dec 22 implementation report · UNVERIFIED.

| Subsystem | Interfaces | Dependencies | Integration status | Verification evidence | Remaining problems |
|---|---|---|---|---|---|
| Desktop runtime | Tauri commands/events; `RunEvent` handlers; `WorkerSupervisor` | WebView2, wgpu, GStreamer, OS | Integrated; lifecycle wired | `app.rs:709-711` ExitRequested + `prevent_exit`; `:720,749` preview shutdown; `:729` recovery shutdown; supervisor `process_lifecycle.rs:175+` with 2×2 tests (REPORTED 2/2) | Live WebView2 launch stalled at `HWND=0` (UNVERIFIED); no UI automation harness |
| Frontend editor | `dispatch-facade`, `native-content-driver`, persistence/VCS clients | Rust authority via IPC | Integrated | Null-envelope guards (this programme, RUNTIME 2/2), `tsc` exit 0; TS suite REPORTED 4,153/4,153 | Independent full TS run not repeated; parity comparator historically narrowed |
| Rust editing engine | `Store::dispatch_fenced`, receipts, reducers | `octavius-core`, history | Integrated | RUNTIME `octavius-core` 341/341, `octavius-app` 294/294 (1 ignored) | Id-mapping end-to-end (split→reconcile→delete→undo→hydrate) not executed as an integration test |
| Time system | `FrameRate`, ticks, `time_convert`, `wire_time` | `octavius-core` | Integrated | `temporal.rs:119-158` exact conversions; `time_convert.rs` exists; `wire_time.rs` RUNTIME 6/6; `d07-rational-time-golden.test.ts` exists | D-07 single-mapping not re-verified at runtime; VFR magnitude unverified |
| Media ingestion | `media_ops`, probe, `blob_registry` | `octavius-media`, asset store | Partially integrated | `MediaAsset.duration` seconds convention (source); `blob_registry.rs` exists | Leases/GC/durable markers REPORTED, not exercised; no remove-media command verified |
| Playback / preview | transport, `AudioSession`, `PreviewRenderService`, delivery gate | decoder, wgpu, audio device | Partially integrated | Admission gate VERIFIED (`delivery.rs:10-38,357`); `track_chain_test` RUNTIME 6/6 | 5 audio failures fixed per report; live session semantics still under validation; full playback suite unrunnable on 8 GB host |
| Rendering / export | snapshot → evaluation → graph → gpu/cpu → runtime | decoders, encoders, muxer | Integrated | Oracle test exists (`semantic_oracle_test.rs`); `ner-evaluation` REPORTED 436/436; `validate.rs` has oracle-frame comparison | FP16 tolerance telemetry deferred; GPU cold-start timing fails under parallel load (passes serialized) |
| Audio | `AudioSession`, `ner-audio` rack, export audio | device, resampler | Partially integrated | `ner-audio` REPORTED 125/125; track chain RUNTIME 6/6 | Window state continuity, device stride and unit conventions need runtime proof |
| Persistence | `save_project_atomic`, `decode`, `RecoverySession` | `octavius-format`, filesystem | Integrated | Envelope write `lib.rs:133-135`; recovery API `recovery.rs:161-286`; session creation in project command REPORTED | Project switch/close lifecycle not runtime-tested; VCS/disk/memory canonical equality not re-proved |
| Version control | `commands/vcs.rs`, `octavius-vcs` | project file | Integrated but **disabled** | `VCS_ENABLED=false` (`state/core.rs:43-46`, `native-vcs-client.ts:29`); three-representation RUNTIME 4/4 | Product surface unavailable by decision; no dual-boolean conflict once unified |

## Summary

- **Runtime-verified in this session:** `octavius-core` 341/341, `octavius-app` 294/294 (1 ignored), VCS three-representation 4/4, playback track chain 6/6, TS null-envelope 2/2, `tsc` clean, `wire_time` 6/6.
- **Reported but not independently re-run:** full TS suite 4,153/4,153, timeline parity 144/144, `ner-evaluation` 436/436, `ner-audio` 125/125, shell gate subsets.
- **Blocked by environment:** live WebView2 interaction; clean-machine MSI.
- **Known failing:** 8 shell library tests (see `DEFECT_ROOT_CAUSE_REPORT.md`), 2 GPU timing tests under parallel load.
