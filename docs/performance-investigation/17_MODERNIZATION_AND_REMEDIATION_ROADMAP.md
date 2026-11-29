# 17 — Modernization and Remediation Roadmap

## P0 — Critical Correctness, Config, and Reliability Fixes (Stage A)
1. **Fix Cargo Workspace Profiles (`CFG-001`)**
   - **File**: `apps/desktop/src-tauri/Cargo.toml`
   - **Change**: Add `[profile.dev.package.ner-audio] opt-level = 3`, `[profile.dev.package.octavius-playback] opt-level = 3`, `[profile.dev.package.*] opt-level = 2`, and `[profile.release] opt-level = 3, lto = "thin", codegen-units = 1, panic = "abort", strip = true`.
   - **Risk**: Slightly slower first-time debug dependency compile; massive dev runtime speedup (5-20x on audio DSP & CPU scaling).
2. **Offload Synchronous Save & Audio Load Off Main/Async Threads (`ORCH-002`, `ORCH-004`)**
   - **Files**: `apps/desktop/src-tauri/src/commands/project.rs:123-150`, `apps/desktop/src-tauri/src/commands/audio.rs:56-65`
   - **Change**: Make `octavius_project_save` / `octavius_project_save_current` `async` with `spawn_blocking` (cloning `Project` quickly before releasing `store.lock()`); wrap `AudioSession::create` in `spawn_blocking`.
3. **Route `upload-store.ts` Mutations Through `dispatchEditorCommand` (`IMP-002`)**
   - **File**: `apps/editor-ui/src/store/upload-store.ts:69-103`
   - **Change**: Replace `engineStore.dispatch(...)` with `dispatchEditorCommand(...)`.

## P1 — Major Performance Bottlenecks (Stage B)
4. **Stop `VideoScopesPanel` Idle 60 Hz Loop & Use Rust `octavius_compute_scopes` (`FE-002`)**
   - **Files**: `apps/editor-ui/src/features/editor/panels/video-scopes-panel/part_01.tsx:188-232`, `compute-scopes.ts`
   - **Change**: Replace `rAF` polling while paused with event-driven updates (`octavius://preview-frame` / `project-changed`), and invoke `octavius_compute_scopes` instead of transferring base64 frames to JS.
5. **Preserve Workspace / `WebGPUPreviewCanvas` Mount Across Workspace Switches (`FE-001`)**
   - **File**: `apps/editor-ui/src/features/editor/editor.tsx:286-413`
   - **Change**: Keep `WebGPUPreviewCanvas` (and ideally `Timeline`) mounted or reparented rather than unmounting/destroying the WebGPU device and IPC stream on workspace switch.
6. **Eliminate Broad `s.clips` & `skipPlayhead: false` React Subscriptions (`EFF-001`, `EFF-002`)**
   - **Files**: `keyframe-panel.tsx:136-143`, `curve-tab.tsx:62-67`, `color-workspace.tsx:64-67`, `effects-list.tsx:20`, `layer-grade-stack.tsx:32`
   - **Change**: Select `s.clips?.[activeId]` by ID; move playhead lines in `KeyframePanel` and `CurveTab` to imperative DOM/canvas updates.
7. **Eliminate Synchronous `localStorage.setItem(JSON.stringify(project))` on UI Thread (`VCS-002`)**
   - **Files**: `editor.tsx:196-243`, `editor-storage.ts:34-40`
   - **Change**: In Tauri native shell, persist via async native IPC or Web Worker instead of synchronous main-thread `localStorage`.
8. **Remove Per-Tick `store.lock()` in `render_worker_main` & Throttle `octavius_preview_ack` (`ORCH-003`, `PREV-002`)**
   - **Files**: `preview_loop/render.rs:333-344`, `webgpu-preview-canvas.tsx:299-314`
   - **Change**: Read `rate`/`canvas`/`duration` from `snapshot_arc.project`; ack only on transition/periodic cadence.

## P2 — Architectural Efficiency: GPU, Timeline & Store (Stage C & F)
9. **GPU Transient Texture Pool & Single-`CommandEncoder` Batching (`GPU-001`, `GPU-002`, `GPU-004`)**
   - **Files**: `rust/export/crates/gpu/src/executor/core.rs`, `passes.rs`, `media.rs`
   - **Change**: Pool `wgpu::Texture`s by `(width, height, format, usage)` and thread one `CommandEncoder` per frame.
10. **Timeline Clip & Track Virtualization (`TL-001`, `TL-002`)**
    - **File**: `apps/editor-ui/src/features/editor/timeline/timeline-tracks-layer.tsx:241-306`
    - **Change**: Render only clips intersecting `[scrollLeftMs - overscan, scrollRightMs + overscan]`.
11. **Graduate Zero-Copy `preview_surface` (`PREV-001`) & Move `Store::dispatch` Clone Behind Dirty Check (`ORCH-001`)**
    - **Files**: `preview_surface/mod.rs`, `octavius-app/src/dispatch.rs:150`
    - **Change**: Stabilize and enable `preview_surface` by default on Windows; avoid cloning `Project` on no-op dispatches and move toward structural sharing (`Arc`).

## P3 — Next-Gen Media & Audio Pipeline (Stage D & E)
12. **In-Process `libavcodec` + Zero-Copy Hardware Decode (`DEC-001`, `DEC-002`, `DEC-003`)**: Replace out-of-process `ffmpeg.exe` RGBA8 stdout pipes with in-process decode + GPU NV12->RGBA shader.
13. **Streaming/Chunked `AudioSession` Dry Cache (`AUD-001`)**: Replace full-clip up-front PCM `Vec<f32>` allocation with bounded chunked streaming.
