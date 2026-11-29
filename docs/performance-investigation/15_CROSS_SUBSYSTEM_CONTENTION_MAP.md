# 15 — Cross-Subsystem Contention Map

## Confirmed Cross-Subsystem Contention Chains

1. **Playhead Tick -> React Panel Cascade**:
   `PlaybackClock` (8ms) -> `SET_PLAYHEAD` to `Store` (~10 Hz) -> `octavius://playback-tick` (~30 Hz) -> `KeyframePanel`, `CurveTab`, `MaskPropertyRow`, `TransformSection`, `AdoptedTransitionPanel` (all `skipPlayhead: false`) re-render React subtrees on the WebView2 main thread, competing with `WebGPUPreviewCanvas.onFrame` texture uploads.

2. **Any Edit -> Synchronous Autosave + Snapshot Rebuild + Scopes Loop**:
   User drags a slider or clip -> `dispatchEditorCommand` ->
   - Frontend: `engineStore.subscribe` (`editor.tsx:214`) schedules `saveProjectToStorage` -> synchronous `JSON.stringify(project)` + `localStorage.setItem` on main thread.
   - Frontend: `KeyframePanel` / `CurveTab` / `ColorWorkspace` (subscribed to `s.clips ?? {}`) re-render.
   - Backend: `SnapshotRebuilder` wakes (`40ms` settle) -> rebuilds `RenderSnapshot` (`project_to_state` + `MediaProviderCache` + `FontStore`).
   - Backend: `Store::dispatch` deep-clones `Project` (`dispatch.rs:150`).

3. **Workspace Switch -> WebGPU Context Destruction & Stream Detach**:
   User switches `edit` <-> `color` <-> `audio` (`editor.tsx:286-316`) -> `WebGPUPreviewCanvas` unmounts -> `octavius_preview_detach_stream` -> WebGPU/WebGL2 device destroyed -> entire `Timeline` DOM destroyed -> new workspace mounts and re-probes WebGPU (`probeWebGPU()`) + re-attaches stream.

4. **Preview Readback -> IPC Channel -> WebView2 Main Thread -> `octavius_preview_ack` Feedback Loop**:
   `RenderWorker` blocks on `readback_texture` (`Maintain::Poll` loop) -> `DeliveryWorker` allocates `Vec<u8>` + sends ORPV v2 over IPC -> WebView2 main thread parses + `writeTexture` + immediately invokes `octavius_preview_ack` back to Rust. If `VideoScopesPanel` is open and paused, its unthrottled 60 Hz `rAF` loop simultaneously calls `octavius_preview_readback` (base64 IPC) + `computeScopes` on the same WebView2 main thread.

5. **Native Save (`octavius_project_save`) -> `Store` Mutex -> `RenderWorker` Stall**:
   `octavius_project_save` holds `state.store.lock()` on the Tauri main thread during JSON serialization & file I/O (`project.rs:148`), blocking `render_worker_main` (`render.rs:334, 341`) and `playback_clock` (`SET_PLAYHEAD`).
