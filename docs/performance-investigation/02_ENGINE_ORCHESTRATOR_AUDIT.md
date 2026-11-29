# 02 — Engine Orchestrator Audit

## Findings

### ORCH-001 — Full `Project` Deep Clone on Every Undoable Command
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: Memory allocation / CPU bottleneck
- **Source**: `rust/engine/crates/octavius-app/src/dispatch.rs:150-156`
- **Technical Cause**: Except for `EditorCommand::UpdateEffect` (which uses `push_param_diff`), `Store::dispatch` unconditionally executes `let before = self.project.clone();` **before** calling `reduce(&mut self.project, cmd)`. Even if `reduce()` returns `false` (no-op), the entire `Project` (all clips, tracks, keyframes, mediaAssets, uploads) is deep-cloned. When `batch_depth == 0`, the full clone is pushed onto `self.history`.
- **Impact**: High allocation churn and latency spikes during timeline edits on medium/large projects.
- **Correction**: Move `clone()` inside or after a dirty-check, or use structural sharing (`Arc`) / command-level inverse diffs for clip/track/keyframe mutations.

### ORCH-002 — Synchronous Disk I/O Under `AppState.store` Mutex on Tauri Main Thread
- **Status**: CONFIRMED DEFECT
- **Severity**: High | **Classification**: Main-thread blocking / Lock contention
- **Source**: `apps/desktop/src-tauri/src/commands/project.rs:123-150` (`octavius_project_save`, `octavius_project_save_current`, `save_project_to_path`)
- **Technical Cause**: Both commands are synchronous `#[tauri::command]` functions (executing on the Tauri/WebView2 main thread) and hold `state.store.lock()` across `persistence_ops::save_project_to_file(&store.project, &path)` (JSON serialization + atomic file write).
- **Impact**: Freezes UI/IPC dispatch and stalls `render_worker_main` (which locks `state.store` at lines 334 and 341 of `preview_loop/render.rs`) during saves.
- **Correction**: Make save commands `async`, clone or snapshot `Project` quickly under the lock (or use `Arc<Project>`), drop the lock, and run `save_project_to_file` inside `tokio::task::spawn_blocking`.

### ORCH-003 — Per-Tick `AppState.store.lock()` Acquisition in `render_worker_main`
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: Lock contention / Duplicate work
- **Source**: `apps/desktop/src-tauri/src/preview_loop/render.rs:333-344`
- **Technical Cause**: On every live render loop iteration, `render_worker_main` acquires `state.store.lock()` **twice** in consecutive statements to read `select_frame_rate`, `select_canvas`, and `select_duration` — even though it already holds `snapshot_arc` (`Arc<RenderSnapshot>`), which contains `snapshot_arc.project`.
- **Impact**: Unnecessary mutex contention with `octavius_dispatch` and `playback_clock` on every frame.
- **Correction**: Read `rate`, `canvas_w`, `canvas_h`, and `duration_ms` from `snapshot_arc.project` (or precompute in `RenderSnapshot`) without locking `state.store`.

### ORCH-004 — `octavius_audio_load` Blocks Tokio Async Worker Thread
- **Status**: CONFIRMED DEFECT
- **Severity**: High | **Classification**: Worker starvation / Blocking async call
- **Source**: `apps/desktop/src-tauri/src/commands/audio.rs:56-65`
- **Technical Cause**: `octavius_audio_load` is `async fn`, but calls `AudioSession::create(&project, &dir)` synchronously on the Tokio async runtime thread instead of `tauri::async_runtime::spawn_blocking`, decoding and rendering whole-clip PCM buffers inline.
- **Correction**: Wrap `AudioSession::create` in `tauri::async_runtime::spawn_blocking`.
