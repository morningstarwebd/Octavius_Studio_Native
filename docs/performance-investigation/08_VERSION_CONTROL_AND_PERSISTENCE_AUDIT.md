# 08 — Version Control and Persistence Audit

## Findings

### VCS-001 — Built-in VCS Is Hard-Disabled (`VCS_ENABLED = false`) Outside Tests
- **Status**: CONFIRMED CONFIGURATION
- **Severity**: Info / Functional | **Classification**: Development/production configuration
- **Source**: `apps/desktop/src-tauri/src/state/core.rs:34-37`
- **Technical Cause**: `VCS_ENABLED` is `false` for all non-test builds (`#[cfg(not(all(test, feature = "vcs-test")))]`). Therefore, `.octavius-vcs` repository commits, diffs, and history graphs do not execute or contend with playback in either `tauri dev` or `tauri build` production binaries currently.

### VCS-002 — Frontend Autosave Runs Synchronous `JSON.stringify(project)` + `localStorage.setItem` on Main Thread
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: Main-thread blocking / Serialization overhead
- **Source**:
  - `apps/editor-ui/src/features/editor/editor.tsx:196-243` (`PROJECT_SAVE_DEBOUNCE_MS = 800`, `MAX_SAVE_WAIT_MS = 5000`)
  - `apps/editor-ui/src/features/editor/layout/editor-storage.ts:34-40` (`saveProjectToStorage`)
- **Technical Cause**: Every non-`SET_PLAYHEAD` state mutation (including clip drags, trims, effect edits, keyframe edits) schedules `saveProjectToStorage`, which synchronously executes `JSON.stringify(project)` and `localStorage.setItem` on the WebView2 UI thread. On large projects (or projects with large `keyframesByClip` / `captions` / `uploads` metadata), this causes periodic 10-50+ ms main-thread hitches every 800ms-5s during active editing.
- **Correction**: In the Tauri desktop shell, offload persistence to async native commands (or a Web Worker / IndexedDB), avoiding synchronous `localStorage.setItem(JSON.stringify(project))` on the UI thread.

### VCS-003 — Native `octavius_project_save` Holds `AppState.store.lock()` Across Disk I/O
- **Status**: CONFIRMED DEFECT (cross-ref `ORCH-002`)
- **Source**: `apps/desktop/src-tauri/src/commands/project.rs:147-150`
- **Technical Cause**: Synchronous `save_project_to_path` serializes `store.project` and writes to disk while holding `state.store.lock()` on the main thread.
