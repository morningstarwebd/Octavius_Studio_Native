# Octavius Studio — High-Concurrency Architecture Upgrade Specification

**Date**: 2026-11-29  
**Status**: Stages 1, 2 & 3 Implemented & Unit/Contract-Tested (Stage 4 & Live Desktop Validation Pending)  
**Objective**: Engineer Octavius Studio for scalable concurrent editing workloads without becoming sluggish, accumulating obsolete work, or crashing — while preserving the existing Rust media/GPU/audio engines and React UI architecture.

---

## 1. Architectural Thesis: Throughput, Supersession & Pressure Regulation

Increasing queue sizes alone only delays overflow. High-concurrency capacity requires four coordinated properties across the pipeline:

1. **Inlet Supersession (Latest-Value Semantics)**: Continuous parameter streams (sliders, curves, scrubbers) must overwrite stale values by key rather than queuing every intermediate tick into an unbounded FIFO.
2. **Bounded Admission & Cancellation**: Render, decode, and IPC stages must have explicit in-flight caps and preempt/cancel superseded work early rather than running obsolete renders to completion.
3. **Stronger, Contention-Free Outlets**: Shared polling, buffer reuse, streaming/windowed audio preparation, and lock-minimized state updates prevent background work from starving the live preview and UI threads.
4. **System-Wide Pressure Regulator**: Explicit aggregate memory budgets and fallible allocations trigger graceful workload shedding (adaptive quality/rate reduction) instead of process termination (`0xc0000409`).

---

## 2. Subsystem Architecture Upgrades (All 10 Subsystems)

### 2.1 Command Pipeline
- **Current verified gap**: `native-content-driver.ts` chains all mutations onto an unbounded FIFO promise queue with no global cap, priority, or cross-key supersession; `audio-param-sync.ts` records `seq` without rejecting stale responses; `param_mailbox.rs` (`rust/engine/crates/octavius-playback/src/param_mailbox.rs`, cap `1024`, `drain_capped(64)`) is only used for audio playback parameters.
- **Target upgrade**:
  1. Replace the unbounded FIFO promise chain in `native-content-driver.ts` with a **bounded, priority-aware command scheduler**:
     - **Priority lanes**: `P0` Transport/Play/Pause/Cancel -> `P1` Interactive Scrub & Latest Parameter Snapshot -> `P2` Discrete Structural Edits (cut, add/delete, undo/redo) -> `P3` Background Metadata/Hydrate.
     - **Coalescing mailbox**: Continuous parameter mutations (effect params, audio params, curve staging) are stored in a key-indexed **latest-value slot** (generalizing `param_mailbox.rs`), so 1,000 slider ticks for `(clipId, effectId, paramKey)` occupy 1 slot, not 1,000 FIFO links.
  2. Enforce a **global in-flight command cap** (e.g., 1–2 structural batches + 1 coalesced parameter flush in flight) with explicit backpressure and revision/sequence rejection on stale responses.

### 2.2 Slider Controls
- **Current verified gap**: `effect-param-coalescer.ts` (`EffectParamGesture`) coalesces per key in an unbounded `pending` `Map` with one `rAF` per mounted instance; `use-curve-staging.ts` runs one `rAF` per hook. Six simultaneous controls still emit 6 distinct IPC dispatches per frame.
- **Target upgrade**:
  1. Consolidate per-instance `rAF` flushers into a **single shared frame-aligned parameter batcher** in the editor bridge (`dispatch-facade.ts`) that flushes at most one **combined multi-key delta batch** per animation frame.
  2. Enforce **latest-value-only** semantics: if a key is updated again before the current native batch completes, the new value overwrites the pending slot and marks the previous in-flight parameter revision superseded.

### 2.3 Rendering
- **Current verified gap**: Content-revision renders set `hardCancel: false` (`native-preview-revision.ts`, `native-preview-scrub.ts`), letting superseded renders finish CPU/GPU work before `delivery.rs` / `ring.rs` discards them; `octavius_render_frame` (`commands/preview.rs`) spawns an unbounded `spawn_blocking` task per call.
- **Target upgrade**:
  1. **Bounded server-side render admission**: Replace unbounded `spawn_blocking` per `octavius_render_frame` with a **single-slot (or bounded-N) newest-wins render mailbox** (matching `still_acquisition_types.rs` `STILL_QUEUE_CAPACITY = 8` / newest-wins pattern).
  2. **Cooperative preemption on content revision**: Allow newer parameter/revision generations to cancel in-flight CPU/decode/pre-submit GPU work cleanly (distinguishing cooperative cancellation from hard GPU device resets), prioritizing the latest visible composition.
  3. **Export independence invariant**: All adaptive preview scheduling, cancellation, and quality scaling remain strictly isolated from export pipelines.

### 2.4 Preview Presentation Pipeline
- **Current verified gap**: `playback_clock`, `render_worker_main`, `PreviewRing`, `delivery.rs`, and `MonitorState` already exist, but `octavius_preview_ack` confirms GPU upload (`r.upload`) rather than physical scanout, and `MonitorState` transitions (`NeverReceived`, `FirstFramePending`, `Displaying`, `DisplayingStale`, `Buffering`, `Failed`) are not yet uniformly driven in the WebView2 canvas.
- **Target upgrade**:
  1. Keep preview rendering/delivery **decoupled from discrete edit command queues** (`publish_gate` never held across IPC).
  2. Drive the frontend overlay and stale-frame indicator directly from `MonitorState` + `PresentationSidecar` + `DeadlineCounters`, distinguishing:
     - `FirstFramePending` / `Buffering` (neutral indicator; retain last valid frame when available),
     - `Displaying` (including genuine opaque black footage),
     - `DisplayingStale` (retained frame during transient starvation/seek),
     - `Failed` (explicit error, never masked as infinite loading).
  3. Observe actual `requestAnimationFrame` completion separately from `octavius_preview_ack` upload completion to detect WebView2 compositor backpressure.

### 2.5 Audio Processing & Memory
- **Current verified gap**: `AudioMixer::prepare_dry_clip` (`rust/export/crates/audio/src/lib.rs:915`) decodes/resamples/trims the **entire** source file (`samples[trim_samples..].to_vec()`, ignoring `trim.to`/clip duration) into infallible `Vec<f32>` buffers (`~127.27 MB` per mono channel on a 662.88 s clip), creates multiple copies (`decode`, `deinterleave`, `resample`, `to_stereo`, `render_clip`), and `AudioSession::create_impl` prepares every audible clip up front and recreates the full session on hydrate/undo.
- **Target upgrade**:
  1. **Range-bounded preparation**: Honor `trim.from` **and** `trim.to` / clip duration during `prepare_dry_clip` instead of materializing unused source audio.
  2. **Windowed / streaming PCM for long assets**: Above a defined duration/byte threshold, decode and resample PCM in **bounded time windows** (ring/chunk cache) rather than holding full-clip `Vec<f32>` buffers in `dry_l`/`dry_r` and `DECODED_AUDIO_CACHE`.
  3. **Buffer reuse & incremental session updates**: Reuse unchanged clip `RenderedClip` / `dry` buffers across parameter edits and undo/redo instead of recreating the entire `AudioSession` on every hydrate; convert all large audio `Vec` allocations to fallible `try_reserve_exact`.

### 2.6 Audio Meters
- **Current verified gap**: `mixer-strips.tsx`, `analysis-output.tsx`, `console-meters.tsx`, and `use-track-tap.ts` each run independent `rAF` loops calling bare `invoke` in `native-audio-transport.ts` with no shared in-flight guard, while `audio-analysis-engine.ts` already implements a shared measurement loop.
- **Target upgrade**:
  1. Consolidate all meter/tap consumers (`mixer-strips.tsx`, `analysis-output.tsx`, `console-meters.tsx`, `use-track-tap.ts`) onto **`audio-analysis-engine.ts`** as the single shared polling loop.
  2. Enforce a **single-flight (max 1 in-flight)** native tap request guard and pause polling automatically when no meter/analysis UI is mounted or visible.

### 2.7 GPU Resource & Workload Management
- **Current verified gap**: `GpuExecutor` now bounds `texture_pool` (`MAX_POOL_BYTES = 64 MiB`) and `readback_ring` (`4` slots) with fallible `readback_texture`, but `last_good_media` (256 MiB) and `texture_pool` operate independently of aggregate process memory, and heavy concurrent render requests can saturate GPU submission/readback.
- **Target upgrade**:
  1. **Single-writer / bounded-queue GPU scheduling**: Serialize or cap concurrent GPU graph executions so scrub/revision bursts cannot pile up redundant GPU readbacks.
  2. **Adaptive texture & pool scaling under pressure**: Connect `GpuExecutor` pool and `last_good_media` budgets to the central pressure regulator so idle pooled textures and non-visible held media are evicted first when memory pressure rises.

### 2.8 Threading & Lock Contention
- **Current verified gap**: `render_worker`, `warmer_and_rebuilder`, `delivery`, `still_acquisition`, `playback_clock`, `commands/audio::create` (`spawn_blocking`), and `octavius_render_frame` (`spawn_blocking`) can all overlap; `commands/audio.rs:196-225` acquires nested locks (`transport_gate -> store -> audio_session -> playback -> audio_sources`) during session replacement.
- **Target upgrade**:
  1. **Bounded dedicated worker pools**: Isolate CPU-heavy decode/audio-prep work from latency-sensitive command dispatch and live preview delivery with explicit concurrency caps (preventing `tokio` `spawn_blocking` starvation).
  2. **Lock-free / snapshot-based state handoff**: Eliminate nested lock chains (`transport_gate -> store -> audio_session`) by building new `AudioSession` / render snapshots lock-free from immutable `ExportSnapshot`s and swapping `Arc` handles atomically under microsecond locks.

### 2.9 Process-Wide Memory Budgeting
- **Current verified gap**: `ner_protocol::resource_pressure` tracks `DecoderMemo` and `GpuTexturePool` (`64 MiB` each), while `FrameCache` (`128 MiB`), `GpuHeldMedia` (`256 MiB`), `ReadbackRing`, `PreviewRing`, and `AudioSession` (`AUDIO_SESSION_BYTES` defined but unwired) are not accounted for in `aggregate_memory_snapshot()`.
- **Target upgrade**:
  1. Wire **all** major media subsystems (`DecoderMemo`, `GpuTexturePool`, `GpuHeldMedia`, `FrameCache`, `AudioSession`, `ReadbackRing`, `PreviewRing`) into `SubsystemMemory` in `ner_protocol::resource_pressure`.
  2. Distinguish **tracked allocation bytes**, **estimated GPU bytes**, and **OS process memory (`PrivateBytes` / `WorkingSet`)** in a unified resource telemetry view with a configurable **process-wide soft ceiling** and **hard ceiling**.

### 2.10 Graceful Degradation & Recovery
- **Current verified gap**: Large allocations in `composite.rs`, `text.rs`, `passes.rs`, `image_provider.rs`, `streaming/process.rs`, and `frame_stream.rs` are now fallible, and `AllocationPressureEvent` records `tag`, `requested_bytes`, and `timestamp_ms`, but `ner-audio` still allocates infallibly and there is no automated workload-shedding response when soft ceilings are crossed.
- **Target upgrade**:
  1. **Zero infallible large runtime allocations**: Extend `try_reserve_exact` + `AllocationPressureEvent` coverage to `ner-audio` (`prepare_dry_clip`, `resample`, `render_clip`) and any remaining multi-MB buffers.
  2. **Tiered pressure-regulator shedding**:
     - *Tier 1 (Soft ceiling)*: Trim `GpuTexturePool`, `DecoderMemo`, and non-visible `FrameCache` entries; step down `raster_scale` / preview decode edge.
     - *Tier 2 (High pressure)*: Pause background `still_acquisition` / pre-baking; coalesce aggressively; drop non-essential meter/scope updates.
     - *Tier 3 (Allocation failure)*: Emit typed `AllocationPressureEvent`, drop/degrade the current non-critical operation cleanly, retain last good frame or surface `Failed`, and **never** abort the process.

---

## 3. Phased Upgrade Sequence & Verification Gates

Each upgrade phase closes against the **Step 1 Concurrent Workload Scripts (A–E)** ([CONCURRENT_WORKLOAD_INVESTIGATION_STEP1.md](file:///d:/Octavius_Studio_Native/docs/performance-investigation/CONCURRENT_WORKLOAD_INVESTIGATION_STEP1.md)) using matched H.264 and 409.5 MiB AV1 10-bit runs:

1. **Upgrade Stage 1 — Command Mailbox & Unified Parameter Scheduling (`CLOSED — UNIT/STRESS-TESTED`)**:
   - Implemented `CommandMailbox` (`critical` `P0` bounded at `128` with reserved closing slot for `batchEnd`/`batchCancel`, `interactive` `P1` bounded at `256` keyed slots without cross-key eviction, `normal` `P2` bounded at `512` FIFO, dependency-scope overtake guards, barrier epochs, and context-epoch cancellation) and `UnifiedParamScheduler` (single shared `rAF` tick) in `apps/editor-ui/src/features/editor/bridge/command-mailbox.ts`.
   - Replaced the unbounded FIFO promise chain in `native-content-driver.ts` with `CommandMailbox`, keyed latest-value supersession + `dependencyScope` (`clipId`) for `SET_KEYFRAME_TRACK`, `SET_KEYFRAME_TRACKS`, `UPDATE_CLIP_EFFECT`, `SET_EFFECT_PARAM`, `SET_CLIP_*`, `keyframeMove`, and `maskUpdate`, and `critical` priority for `UNDO`/`REDO`/`batch*`.
   - Unified `effect-param-coalescer.ts`, `audio-param-sync.ts` (`latestSeqByKey` + `contextEpoch` stale-response rejection, `maxPending=256`, `maxConcurrent=16`), and `use-curve-staging.ts` onto `defaultUnifiedParamScheduler`.
   - Wired `resetForProjectSwitch()` and `defaultAudioParamSync.reset()` into `native-persistence-client.ts` (`loadProject`, `newProject`, `hydrateProject`).
   - Added `KeyedMailbox<K, V>` in `rust/engine/crates/octavius-playback/src/param_mailbox.rs` as unit-tested Rust groundwork (not yet wired into `octavius_dispatch`).
   - **Verified**: `tsc --noEmit` exit 0; **31/31** TS tests (`command-mailbox.test.ts` including 6-control × 500-update concurrent stress test, `native-content-driver-contract.test.ts`, `audio-param-sync.test.ts`, `effect-param-coalescer.test.ts`); **8/8** Rust `param_mailbox` tests.
2. **Upgrade Stage 2 — Bounded Render Scheduling & Cooperative Cancellation (`IMPLEMENTED — UNIT/INTEGRATION-TESTED`)**:
   - Created `apps/desktop/src-tauri/src/state/render_scheduler.rs` (`RenderScheduler<T>`, `RenderPriority` [`Playback` > `Interactive` > `Background`], `RenderTargetKey`, `RenderCancelToken`, `CancelCheckpoint`, `RenderSchedulerMetrics`).
   - Replaced unbounded `tauri::async_runtime::spawn_blocking` per `octavius_render_frame` (`apps/desktop/src-tauri/src/commands/preview.rs`) with `AppState::render_scheduler` (`DEFAULT_MAX_ACTIVE_RENDERS = 1`, `DEFAULT_MAX_PENDING_RENDERS = 8`, explicit `RENDER_OVERLOADED_MESSAGE` rejection on saturation, newest-wins supersession for matching `RenderTargetKey`, and priority eviction of lower-priority pending work).
   - Wired `cancel_obsolete` into `AppState::bump_preview_generation_locked` (`apps/desktop/src-tauri/src/state/core.rs`) and safe cooperative cancellation checkpoints (`PreSnapshot`, `PreRaster`, `PrePublish`) into `AppState::render_frame_with_cancel` (`apps/desktop/src-tauri/src/state/render.rs`).
   - **Verified**: `render_scheduler` **5 passed, 0 failed**; `monitor_presentation` **24 passed, 0 failed**; `ner-gpu --lib` **17 passed, 0 failed**; `ner-decoder --lib -- --test-threads=1` **60 passed, 0 failed**; `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml` **exit 0**.
3. **Upgrade Stage 3 — Audio Concurrency & Memory Management (`IMPLEMENTED — UNIT/CONTRACT-TESTED`)**:
   - **Single-Flight Audio Meter/Tap Coalescing (`apps/editor-ui/src/features/editor/bridge/native-audio-transport.ts`)**: Added single-flight + 16 ms frame-share coalescing for `sessionTap` and per-track `sessionTrackTap(trackId)` with observable `getTapPollStats()`, preventing redundant concurrent native tap IPC calls across `audio-analysis-engine.ts` and `native-meter-tick.ts`.
   - **Range-Bounded Audio Decode & Fallible Allocation (`rust/export/crates/audio/src/lib.rs`)**: Added `AudioMixer::decode_audio_range` (Symphonia coarse seek + early packet stop at `end_ms + 250 ms`) and updated `prepare_dry_clip` to bound `[trim_from .. needed_end_ms]` instead of decoding/cloning the full source tail, using `try_reserve_exact` + `record_allocation_pressure` on OOM.
   - **Buffer Reuse & AudioSession Byte Tracking (`rust/engine/crates/octavius-playback/src/audio_session.rs`)**: Added bounded `AUDIO_CLIP_REUSE_CACHE` (`64` entries / `128 MiB`) keyed by clip/trim/display-span/details/effects/keyframes so unchanged clips share `Arc<Vec<f32>>` / `Arc<RenderedClip>` across hydrate, undo, and redo; wired live session PCM bytes to `SubsystemMemory::AudioSession`.
   - **Verified**: `tsc --noEmit` exit 0; **32/32** TS tests (`command-mailbox.test.ts` including `nativeAudioTransport coalesces overlapping sessionTap and sessionTrackTap polls`); **92/92** `ner-audio` lib tests; `audio_clip_reuse_cache_bounds_entries_and_bytes_and_shares_arcs` passed.
4. **Upgrade Stage 4 — Global Resource Management & Stage 3 Correctness Checks (`IMPLEMENTED — UNIT/INTEGRATION-TESTED`)**:
   - **Global Pressure Regulator (`rust/export/crates/protocol/src/resource_pressure.rs`)**: Expanded `SubsystemMemory` with `ReadbackRing` and `PreviewRing` alongside `DecoderMemo`, `GpuTexturePool`, `GpuHeldMedia`, `FrameCache`, and `AudioSession`; added `ResourcePressureTier` (`Normal`, `Elevated`, `Critical`), configurable soft/hard memory ceilings (`DEFAULT_SOFT_CEILING_BYTES = 512 MiB`, `DEFAULT_HARD_CEILING_BYTES = 768 MiB`), `register_reclaimer`, `enforce_pressure_policy`, `current_pressure_tier`, and `global_resource_snapshot`.
   - **Subsystem Wiring**:
     - `FrameCache` (`rust/engine/crates/octavius-playback/src/frame_cache.rs`): Reports live `bytes_held` to `SubsystemMemory::FrameCache` on `clear`, `invalidate_from_ms`, and `evict_if_needed`, and halves its effective byte budget under `ResourcePressureTier::Critical`.
     - `GpuExecutor` & `ReadbackRing` (`rust/export/crates/gpu/src/executor/core.rs`, `media.rs`, `readback_ring.rs`): Halves `MAX_POOL_BYTES` under `Elevated` and clears `texture_pool` under `Critical`; reports `GpuHeldMedia` and `ReadbackRing` bytes.
     - `PreviewRing` (`apps/desktop/src-tauri/src/preview_pipeline/ring.rs`): Reports queued frame RGBA bytes to `SubsystemMemory::PreviewRing` on `publish`, `take_latest`, and `take_latest_blocking`.
     - `octavius_resource_telemetry_export` (`apps/desktop/src-tauri/src/commands/system.rs`): Calls `enforce_pressure_policy(false)` and includes `global_resources` (`GlobalResourceSnapshot`).
   - **Stage 3 Correctness Checks**:
     - `AudioClipReuseKey` (`rust/engine/crates/octavius-playback/src/audio_session.rs`): Added `asset_mtime_ns` (`resolve_asset_mtime_ns`) and `track_effects_json`, registered an `audio_clip_reuse_cache` reclaimer, wired `enforce_pressure_policy(false)` in `create_impl`, and wired `clear_audio_clip_reuse_cache()` into `octavius_new_project` and `octavius_project_load` (`apps/desktop/src-tauri/src/commands/project.rs`).
     - Added `test_decode_audio_range_bounds_and_alignment` in `rust/export/crates/audio/src/lib.rs` and `pressure_tier_transitions_and_reclaimer_enforcement` in `rust/export/crates/protocol/src/resource_pressure.rs`.
   - **Verified**: `ner-protocol` **25/25**; `ner-audio` **93/93**; `ner-gpu` **17/17**; `ner-decoder` **60/60**; `octavius-playback` (`frame_cache` **19/19**, `param_mailbox` **8/8**, `audio_clip_reuse_cache` **1/1**); `octavius-tauri-shell` (`render_scheduler` **5/5**, `monitor_presentation` **24/24**); `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml` exit **0**; `tsc --noEmit` exit **0**; Stage 1–3 TypeScript tests **32/32**.
5. **Pre-Stage-5 Validation Blocker Closure (`COMPLETE AT AUTOMATED-TEST LEVEL`)**:
   - **Symmetric Resource Accounting & Lifecycle**:
     - Added `SubsystemAccounting` (RAII per-instance delta tracker resetting to `0` on `Drop`), `add_subsystem_bytes`, and `sub_subsystem_bytes` in `rust/export/crates/protocol/src/resource_pressure.rs`.
     - `AudioSession` & `AUDIO_CLIP_REUSE_CACHE` (`rust/engine/crates/octavius-playback/src/audio_session.rs`): `AUDIO_CLIP_REUSE_CACHE` owns byte accounting for shared `Arc`-backed cached clips (added/subtracted symmetrically on insert, eviction, reclaimer run, and `clear_audio_clip_reuse_cache()`); `AudioSession` accounts only for uncached session-owned PCM via `SubsystemAccounting`, preventing double-counting across concurrent `AudioSession` instances and returning counters to baseline on `Drop`.
     - `FrameCache` (`rust/engine/crates/octavius-playback/src/frame_cache.rs`), `StreamingVideoProvider` (`rust/export/crates/decoder/src/streaming/{types.rs,provider.rs,windows.rs,tests.rs}`), `ReadbackRing` (`rust/export/crates/gpu/src/readback_ring.rs`), `RenderGraphExecutor` (`rust/export/crates/gpu/src/executor/{types.rs,core.rs,passes.rs,media.rs}`), and `PreviewRing` (`apps/desktop/src-tauri/src/preview_pipeline/ring.rs`) now all track retained bytes via `SubsystemAccounting` across allocation, pop/consume, eviction, budget reduction, clear, and `Drop`. `PreviewRing` accounts for `rgba`, `encoded_png`, `texture`, and `before_texture`.
   - **Hard-Ceiling Admission Control (768 MiB Tracked Subsystem Budget)**:
     - Added `AdmissionPriority` (`Essential`, `NonEssential`), `AdmissionOutcome`, and `request_memory_admission` in `rust/export/crates/protocol/src/resource_pressure.rs`: runs safe reclamation first (`enforce_pressure_policy(true)`), recalculates accounted memory, preserves `Essential` playback/preview operations, and rejects `NonEssential` cache/pool insertions (`FrameCache::insert`, `audio_clip_cache_put`, `StreamingVideoProvider::memoize`, `ReadbackRing::push_slot`, `RenderGraphExecutor::execute_to_textures` pooling, `RenderGraphExecutor::hold_last_good_media`) with `AdmissionOutcome::RejectedHardCeiling` + `AllocationPressureEvent` when the budget remains exceeded.
     - *Scope note*: The `768 MiB` hard ceiling (`DEFAULT_HARD_CEILING_BYTES`) governs tracked application-managed subsystem budgets, not total OS process RAM or physical GPU VRAM.
   - **Reclaimer Safety & Registration Coverage**:
     - `enforce_pressure_policy` in `rust/export/crates/protocol/src/resource_pressure.rs` snapshots `Arc` callbacks under `RECLAIMERS.lock()`, drops the mutex guard, and invokes callbacks outside the lock (eliminating reentrancy deadlocks). Added `register_reclaimer_guard` (`ReclaimerGuard`) + `unregister_reclaimer`.
     - Registered safe reclaimers for `audio_clip_reuse_cache`, `readback_ring` (parked unmapped slots only), and `preview_ring` (evicts obsolete queued ready frames while preserving the newest ready frame and any consumed slots).
   - **Render Scheduler Metrics & IPC Telemetry**:
     - Added `serde::Serialize` to `RenderSchedulerMetrics` and `RenderScheduler::record_obsolete_discard` in `apps/desktop/src-tauri/src/state/render_scheduler.rs`; corrected `last_frame_age_at_publish_us` to report monotonic request-to-completion duration (`job.ctx.enqueued_at.elapsed()`), never `exec_us` alone.
     - Exported `render_scheduler` (`RenderSchedulerMetrics`) and `global_resources` (`GlobalResourceSnapshot`) in both `octavius_resource_telemetry_summary` and `octavius_resource_telemetry_export` (`apps/desktop/src-tauri/src/commands/system.rs`).
   - **Stage 1 & Stage 3 Lifecycle / Key Fixes**:
     - Replaced raw `cancelAnimationFrame` calls in `apps/editor-ui/src/features/editor/curves/use-curve-staging.ts` with `defaultUnifiedParamScheduler.cancel`.
     - Centralized `fenceProjectSwitch()` in `apps/editor-ui/src/features/editor/bridge/native-persistence-client.ts` and wired it into `hydrateFromNativeProject` (`native-authority-hydrate.ts`); `upload-store` and `agent-tasks` route through `nativeContentRouter` and inherit this epoch fence.
     - Keyed `sessionTap` coalescing in `apps/editor-ui/src/features/editor/bridge/native-audio-transport.ts` by `${frames}:${columns}:${fftSize}` so incompatible request shapes never share responses.
     - Replaced `display_span_bits` with `display_from_bits` and `display_to_bits` in `AudioClipReuseKey` (`rust/engine/crates/octavius-playback/src/audio_session.rs`).
     - Documented that Rust `KeyedMailbox` (`rust/engine/crates/octavius-playback/src/param_mailbox.rs`) remains unit-tested groundwork not yet wired into `octavius_dispatch`.
   - **Full TypeScript Suite Restoration**:
     - Fixed `transition-all` violations (`export-workspace/ui.tsx`, `camera-profile-cards.tsx`, `gallery-stills.tsx`, `tool-rail.tsx`), `snapshot-keyframe-ids.test.ts` (`node:test` runner import), `editor-dispatch-authority.test.ts` (transport clock echoes in `native-transport-driver.ts` / `preview-transport.tsx`), `effect-capability-manifest.test.ts` (`LEGACY_SHADER_KINDS` in `shader.rs`), `agent-x-runtime-drift.test.ts`, `compare-view-contract.test.ts` (`DividerHandle`), `creative-look-option-authority.test.ts` / `creative-look-parameter-contract.test.ts` (`"rec709"`), `menu-adoption.test.ts`, `text-native-dispatch-contract.test.ts` (`grading-bridge.ts`), and `perf-probe.test.ts` (busy-wait placed inside `markSpan("large", ...)`).
   - **Verified Commands & Exact Results**:
     - `pnpm --dir apps/editor-ui exec tsc --noEmit` -> **exit 0**
     - `pnpm --dir apps/editor-ui test` -> **3,861 passed, 0 failed, 120 suites**
     - `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol --lib` -> **26 passed, 0 failed**
     - `cargo test --manifest-path rust/export/Cargo.toml -p ner-audio --lib` -> **93 passed, 0 failed**
     - `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu --lib` -> **17 passed, 0 failed**
     - `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder --lib -- --test-threads=1` -> **60 passed, 0 failed**
     - `cargo test --manifest-path rust/engine/crates/octavius-playback/Cargo.toml --lib` (`frame_cache` **19/19**, `param_mailbox` **8/8**, `audio_clip_reuse_cache` **1/1**) -> **28 passed, 0 failed**
     - `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` (`render_scheduler` **5/5**, `monitor_presentation` **24/24**) -> **29 passed, 0 failed**
     - `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml` -> **exit 0**
   - **Remaining Limitations**: Unit/contract tests alone do not establish live desktop GUI production readiness; Stage 5 (sustained desktop endurance validation under Scenarios A–E) has not yet been started.
6. **Remaining Work (Stage 5 — Ready to Begin)**:
   - Sustained concurrent desktop GUI stress validation under Scenarios A–E.
  7. **Pre-Stage-5 closure pass (this pass)**:
     - **Reclaimer coverage**: `RECLAIMER_POLICY` in `resource_pressure.rs` now maps all seven `SubsystemMemory` variants to either a registered tag or a documented exemption. FrameCache, GPU texture pool, GPU-held media and decoder memo are exempt because their reclamation requires owner-side `&mut` access or Arc-ownership proofs that a static registry callback cannot provide; each already reclaims in its own tier-scaled admission/eviction path. A coverage test asserts no variant is omitted and every exemption has a substantive rationale. Callback invocation remains outside the registry mutex.
     - **Render timing**: `RenderSchedulerMetrics` now exposes independent `request_to_completion_us`, `queue_wait_us`, `execution_us` and `frame_age_at_publish_us`. Frame age uses a production timestamp (`produced_at`) and is only written on publication (`record_frame_publish` for stills, `record_publication_age_us` from the delivery worker's `received_at` for live frames). Obsolete-discard accounting is now invoked from real stale/superseded paths in `preview_loop/render.rs` and `preview_loop/delivery.rs`.
     - **Hard ceiling**: FrameCache `set_encoded` and ReadbackRing `acquire` now call admission. AudioSession preparation calls admission as `Essential` (reclaim first, never reject a required playback clip) with the estimate based on the clip's actual span. PreviewRing publication remains `Essential` by policy: dropping the newest preview frame would create stale pixels. `admission_decision` is exposed for deterministic rejection/recovery tests. The 768 MiB ceiling governs the seven tracked subsystem counters only, not OS process RAM or physical VRAM.
     - **Stage 5 collectors**: `bridge/stage5-telemetry.ts` records UI frame-time percentiles (real `requestAnimationFrame` deltas, never the retired zero accessor), native command queue/execution latency, a Rust?TS clock anchor (`octavius_clock_anchor`), and the existing native telemetry surfaces into one exportable JSON document. The full protocol is in `docs/performance-investigation/STAGE5_MANUAL_PROTOCOL.md`.
