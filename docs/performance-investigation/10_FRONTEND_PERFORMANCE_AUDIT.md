# 10 — Frontend Performance Audit

## Findings

### FE-001 — Workspace Switching Unmounts & Destroys the Entire Editor Tree & WebGPU Context
- **Status**: CONFIRMED DEFECT / BOTTLENECK
- **Severity**: High | **Classification**: Lifecycle defect / GPU resource churn / Main-thread blocking
- **Source**: `apps/editor-ui/src/features/editor/editor.tsx:286-413`
- **Technical Cause**: `EditorShell` uses mutually-exclusive `if (workspace === "color") return ...; if (workspace === "audio") return ...; if (workspace === "agenting") return ...; if (isLargeScreen) return ...;` branches. Switching between `edit`, `color`, `audio`, and `agenting` **completely unmounts** the previous workspace:
  - Destroys `WebGPUPreviewCanvas`, invokes `octavius_preview_detach_stream`, tears down the WebGPU/WebGL2 device/context, and re-runs `probeWebGPU()` + `octavius_preview_attach_stream` on mount.
  - Unmounts and remounts the entire `Timeline`, `LeftSidebar`, and `RightSidebar` DOM trees.
- **Correction**: Keep persistent panels/preview canvas mounted (hidden via CSS/layout visibility or portal/reparenting) or share a persistent preview surface across workspaces.

### FE-002 — `VideoScopesPanel` Runs Unthrottled 60-144 Hz `rAF` Loop While Paused & Computes Scopes on JS Main Thread
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: Main-thread blocking / IPC overhead / Duplicate work
- **Source**:
  - `apps/editor-ui/src/features/editor/panels/video-scopes-panel/part_01.tsx:188-232`
  - `apps/editor-ui/src/features/editor/panels/video-scopes/compute-scopes.ts:87-104`
  - `apps/desktop/src-tauri/src/commands/scopes.rs:28-75` (`octavius_compute_scopes` already exists in Rust!)
- **Technical Cause**:
  1. When `isPlaying` is `false` (paused/idle), `VideoScopesPanel`'s `renderLoop` calls `requestAnimationFrame(renderLoop)` on **every vsync** (line 222), invoking `captureFrameForScopes()` -> `sampleNativeFrameThrottled()` continuously even when nothing has changed.
  2. It pulls frame pixels over IPC (`octavius_preview_readback` base64) and runs `computeScopes` in JavaScript, even though Rust already exposes `octavius_compute_scopes` (`scopes.rs:29`) with sequence caching.
- **Correction**: Switch `VideoScopesPanel` to call `octavius_compute_scopes` in Rust, and drive updates on `preview-frame` / `project-changed` events rather than an idle 60 Hz `rAF` loop.

### FE-003 — Broad `useEngineSelector` Subscriptions (`s.clips`, `skipPlayhead: false`)
- **Status**: CONFIRMED BOTTLENECK (cross-ref `EFF-001`, `EFF-002`, `TL-002`)
- **Source**: `keyframe-panel.tsx:136-143`, `curve-tab.tsx:62-67`, `color-workspace.tsx:64-67`, `effects-list.tsx:20`, `layer-grade-stack.tsx:32`, `agenting-workspace.tsx:241`.
- **Technical Cause**: 12+ components opt into `skipPlayhead: false` (re-rendering at 10 Hz during playback), and multiple panels subscribe to the entire `s.clips` dictionary.

### FE-004 — Synchronous `localStorage.setItem(JSON.stringify(project))` Autosave
- **Status**: CONFIRMED BOTTLENECK (cross-ref `VCS-002`)
- **Source**: `apps/editor-ui/src/features/editor/editor.tsx:196-243`, `editor-storage.ts:34-40`.
