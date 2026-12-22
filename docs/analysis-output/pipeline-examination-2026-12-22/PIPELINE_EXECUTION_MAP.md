# Pipeline Execution Map

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Every path below was read in source this session unless marked `[package]` (evidence package, captured at `e0e39ab8d`). Where a field could not be established, it says **UNVERIFIED** with what is missing - no path is invented from a crate name.

---

## Pipeline 1 - Project and application initialization

| Field | Value |
|---|---|
| Entry point | `apps/desktop/src-tauri/src/main.rs` → `app::run()` → `tauri::Builder` |
| Setup hook | `app.rs:458` `builder.setup(move |app| ...)` |
| Logging init | `app.rs:419-424` `tracing_subscriber` with `RUST_LOG` filter |
| Rust service init | `preview_render/service.rs:229` `PreviewRenderService::new` (synchronous in setup); `preview-cache/store.rs:145` `PreviewArtifactStore::open` |
| Project loading | `octavius-app/persistence_ops.rs:170` `load_project_from_file` / `:209` `load_project_only` |
| Media inventory | `octavius-app/media_ops.rs:532` `media_rows(store)` |
| Frontend init | WebView loads `devUrl`/`frontendDist`; `native-persistence-client.ts:233` singleton; engine mirror `engine-core/reducer.ts:426` |
| Preview init | `preview_render/service.rs:170` `PreviewRenderHolder::bind`; `:155` holder |
| Command registration | `app.rs:655` `invoke_handler(octavius_registered_commands!())`, 275 commands from `:13-15` |
| Ordering requirements | Preview store open/reconcile and GStreamer init happen before the event loop (`probe.stage(Stage::EventLoopEnter)` at `:695`) |
| Startup stall evidence | Double reconcile on main thread over 689 files / 220.9 MB (`store.rs:158-159`, `service.rs:259`; `[package]` measurement); historical setup-exit 4.5-11.5 s `[package]` |
| Error path | Watchdog/startup probe stages (`startup_probe::Stage`); setup failure aborts builder |

## Pipeline 2 - Timeline editing

| Field | Value |
|---|---|
| Entry point | React interaction → `dispatchEditorCommand` (`bridge/dispatch-facade.ts:391`) |
| Data entering | `EditorCommand` (118 variants `[package]`), frozen by `snapshotCommand` (`dispatch-facade.ts:224`) |
| Local transform | TS mirror reducer `engine/engine-core/reducer.ts:426` `reducer(state, command)` (optimistic) |
| Native bridge | `mirrorCommandToNative` (`native-content-driver.ts:688`) → mailbox `enqueue` (`:424`) |
| IPC boundary | Tauri `octavius_dispatch_fenced` command → `Store::dispatch_fenced` (`dispatch_fenced.rs:193`) |
| Rust transform | `octavius-core` reducer via `Store` (`dispatch.rs`), project state mutated |
| Fencing | `RevisionFence` (`dispatch_fenced.rs:24`), `ProjectEnvelope` (`:31`), `TransactionReceipt` (`:47`), `ReceiptOutcome` (`:38`) |
| Response | `FencedDispatchResponse` (`native-content-driver.ts:92`) with receipt |
| Reconciliation | `dispatch-facade.ts` applies/normalises the outcome; rollback on decline |
| Undo | `Store::undo` (`dispatch.rs:570`), fenced `undo_fenced` (`dispatch_fenced.rs:314`) - no batch guard (verified) |
| Redo | `Store::redo` (`dispatch.rs:580`), `redo_fenced` (`:326`) |
| Batch | `beginNativeTaskBatch` (`dispatch-facade.ts:181`) / `endNativeTaskBatch` (`:192`); Rust `begin_batch`/`end_batch` (`dispatch.rs:415-431`) |
| Authority | Rust `Store` is authoritative; TS mirror is optimistic. Divergence possible where the parity gate does not cover a semantic |
| Covered operations | add, split, trim, ripple, overwrite, delete, move, lock, hide, undo, redo, batch - dispatched through the same command registry (`[package]` registry counts). Individual command handlers are in `octavius-core/src/reducer/*` |
| Error path | Declined outcome → facade logs and rolls back; a thrown bridge error propagates to the UI caller |

## Pipeline 3 - Media import and lifecycle

| Field | Value |
|---|---|
| Entry point | Media panel file selection → Tauri media import command (`commands/media.rs`) |
| Rust import | `octavius-app/media_ops.rs:118` `import_media_file`; `:234` `prepare_import_with_provenance`; `:364` `commit_import`; `:456` `import_media_file_with_provenance` |
| Probe | `octavius-media` probe (`MediaAsset.duration` is in seconds - the D-22 class of boundary bug) |
| Registry | `octavius-media/src/registry.rs`; project fields `uploads`, `media_assets`, `assets` (`octavius-core/src/model.rs:1170-1201` `[package]`) |
| Frontend | `store/upload-store.ts:85` `useUploadStore`; reconciliation `bridge/media-reconciliation.ts` `[package]` |
| Timeline placement | Clip creation referencing the asset |
| Deletion | Only `REMOVE_UPLOAD` exists `[package]` - there is no remove-media-asset command |
| GC | `AssetRegistry::unreferenced_assets` has no production caller `[package]` |
| Three-level model | The Dec 22 qualification reports `MediaBlob`/`MediaAsset`/`MediaReference` implemented. Exact current symbols were not read in this pass - **UNVERIFIED at symbol level** |
| Error path | Import failure rollback `[package]` - must not leave partial files (contract C2) |

## Pipeline 4 - Preview and playback

| Field | Value |
|---|---|
| Entry point | Transport UI → Tauri transport command → `AppState.playback` |
| Transport | `state/transport.rs` (e.g. `adaptive_preview_longest_edge` `:727`) |
| Playback owner | `octavius-playback/src/audio_session.rs:1500` `AudioSession`; `play_at` `:2579`, `seek_ms` `:2617`, `pause` `:2602`, `playhead_ms` `:2632` |
| Render owner | `preview_render/service.rs:143` `PreviewRenderService`; `enqueue_render` `:349`; `cancel` `:475` |
| Evaluation | `rust/export/crates/evaluation` via snapshot |
| Decoding | GStreamer preview provider |
| GPU/CPU | `rust/export/crates/gpu` executor or `renderer/timeline` |
| Frame delivery | `preview_loop/delivery.rs`; admission gate `:326`; 2 ms backpressure sleep `:330` |
| Frame copies | Tap copy for analysis (`delivery.rs:337-342` `[package]` cost); send copy; surface |
| Queues | Frame stream (in-flight bytes counter); delivery slots; newest-wins ring `[package]` |
| Threads | UI pump, render loop, bake/reader workers, audio callback - exact thread list **UNVERIFIED** |
| Synchronization | `inflight_bytes`, slot release, `preview_delivery.release`, generation/context id |
| Ownership transfer | Render loop → frame stream → consumer → surface release |
| Pause/seek/buffering | `seek_ms` invalidates generation `[package]`; buffering state in preview pipeline `[package]` |
| Shutdown | `CloseRequested` detaches surface and frame stream (`app.rs:660-683`); `RunEvent::Exit` stops playback (`:702-724`) |
| Error path | Delivery errors fail closed `[package]` (delivery.rs comment) |

## Pipeline 5 - Rendering and compositing

| Field | Value |
|---|---|
| Entry | `Project` snapshot → `snapshot/src/project_state.rs` |
| Evaluation | `evaluation/src/lib.rs` `evaluate_frame` → `clip_eval.rs:130-174` per clip |
| Graph | `render-graph/src/builder.rs` node construction; composite layers `:305-349` |
| Backends | GPU `gpu/src/executor/core.rs`, shader `gpu/src/shaders/composite.rs:157-189`; CPU `renderer/src/timeline/{core,clips}.rs` |
| Known divergences | Merged blank on GPU (`builder.rs:1134-1147`); hidden tracks not gated (`clip_eval.rs:152`); double opacity (`builder.rs:324,343` + `composite.rs:174`); FP16 list vs preflight (`fp16.rs:37-47`) - all **VERIFIED** |
| Preview/export semantics | Shared evaluation + graph. Consumers differ: preview `delivery.rs`, export `pipeline.rs:173` |

## Pipeline 6 - Audio

| Field | Value |
|---|---|
| Entry | `AudioSession::create` (`audio_session.rs:1764`) or `create_from_snapshot` (`:1802`) |
| Prep | Clip preparation and window state (`WindowState` `:173`, `ClipPrepState` `:257`, `PrepReadiness` `:267`) |
| Rack / automation | `set_effect_param` `:2732`, `set_track_effect_param` `:2818`, `set_clip_keyframes` `:2953`, `set_clip_range_effects` `:3000` |
| Mixing / resampling | Per-window processing; resampler `[package]` one-shot in preview |
| Output | `render_into(device_channels, frames)` `:3300` → device callback |
| Disposal | `dispose` `:3226` |
| Export audio | `rust/export/crates/audio` in `runtime/pipeline.rs` (streaming), shared limiter `[package]` |
| Preview/export differences | Preview whole-buffer/windowed with fresh rack state vs export streaming persistent state `[package]` (D-19/D-20) |
| State ownership | `AudioSession` owned by `AppState.playback` |
| Channel mapping | `[package]` A-N1 stride bug on >2-channel devices |

## Pipeline 7 - Export

| Field | Value |
|---|---|
| Entry | Export UI → `commands/export.rs` → `ExportQueue` (`:584`) |
| Execution | `runtime/src/pipeline.rs:173` `run_export_job` |
| Snapshot | `snapshot` crate from the authoritative project |
| Preflight | `preflight` crate capability validation |
| Render | evaluation → render-graph → GPU/CPU |
| Encode/mux | `encoder`, `audio`, `muxer` (`mux_sequence` `:444-459` `[package]` for the pattern check) |
| Output path | `runtime/src/native_config.rs:40-42` `output_for(job_id)` - always `.mp4` (verified) |
| Validation | `runtime/src/validate.rs:70` `validate_export_output` - container/dimensions/duration/frame count/one decoded frame; no content, codec or audio-duration proof (verified) |
| Cleanup | `discard_partial_output` (`pipeline.rs:1099`), `discard_temp` (`validate.rs:63`) |
| Cancellation | Export cancel command exists in the registry `[package]`; an active-export cancel/join path was **not established** (`[package]` finding) - **UNVERIFIED** |
| Progress | ExportQueue progress events `[package]` |

## Pipeline 8 - Persistence and VCS

| Field | Value |
|---|---|
| Save entry | `persistence_ops.rs:66` `save_project_atomic` → `octavius-format/src/lib.rs:133-136` `encode_project_file` (bare JSON) → atomic replace |
| Load | `persistence_ops.rs:170` `load_project_from_file` → `octavius-format` `decode` (`:163`, accepts envelopes and bare JSON) |
| Recovery journal | `octavius-format/src/recovery.rs:161` `RecoverySession::start`, `:207` `mark_dirty`, `:235` `save_snapshot`, `:254` `mark_clean`, `:275` `shutdown`; `:286` `scan_recovery_candidates` |
| VCS | `commands/vcs.rs` → `octavius-vcs`; TS gate `native-vcs-client.ts:29` |
| Hashing | VCS content-addressed; three-representation mismatch (VCS snapshot vs disk vs memory) `[package]` NEW-02/VCS-N2 |
| Hydrate | Restore → `Store::replace_project_lifecycle` (`dispatch_fenced.rs:356`) → envelope → TS mirror |
| Competing mechanisms | Project file, LocalStorage autosave, recovery journal, VCS DAG, undo history (five; see `docs/unification/02` C5) |
| Authority | Project file = document of record by contract; today no precedence is declared in code |

---

## Cross-pipeline notes

- **Same semantics, different consumers:** preview and export both start from the snapshot and the evaluation engine. They diverge after the graph: delivery (`delivery.rs`) vs encoding (`pipeline.rs`).
- **One state authority:** every editing pipeline ends in `Store`. The TS mirror is the only second reducer.
- **Missing join paths:** `PreviewRenderService::shutdown` (`service.rs:189`) and active export cancellation are the two lifecycle gaps with the broadest fan-out.
