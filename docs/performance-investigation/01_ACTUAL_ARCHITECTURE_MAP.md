# 01 — Actual Application Architecture Map

## 1. Entry Points & Lifecycle
- **Desktop Native Entry**: `apps/desktop/src-tauri/src/main.rs` -> `octavius_tauri_shell::run()` in `apps/desktop/src-tauri/src/app.rs:390`.
  - Initializes `tracing_subscriber`, `StartupProbe`, `AppState::new()`, calls `state.kick_gpu_warm()` (`app.rs:433`).
  - In `setup()`: initializes `assets_base` (`app.rs:443`), `PreviewRenderService` (`app.rs:468`), spawns `spawn_playback_clock` (`app.rs:492`), `spawn_render_loop` (`app.rs:493` -> `preview_render-worker`, `preview-snapshot-rebuilder`, `preview-decode-warmer`, `preview-delivery-worker`), and startup watchdog (`app.rs:509`).
- **Frontend Entry**: `apps/editor-ui/src/app/layout.tsx` -> `page.tsx` (dynamic `ssr: false` import of `@/features/editor`) -> `Editor()` in `apps/editor-ui/src/features/editor/editor.tsx:416`.
  - `EditorShell` (`editor.tsx:80`) loads project from `localStorage`, calls `nativePersistenceClient.hydrateProject(p)`, initializes native assets, installs `native-transport`, `native-transport-driver`, `native-revision-mirror`, `native-audio-driver`, `native-preview`, `startNativePreviewAlwaysOn`.

## 2. Execution Graph
```text
React UI (EditorShell / Panels / Timeline)
  │
  ├─► dispatchEditorCommand (bridge/dispatch-facade.ts)
  │     ├─► 1. Sync local TS EngineStore (optimistic preview)
  │     └─► 2. invoke("octavius_dispatch") ─► AppState::store.lock().dispatch(cmd)
  │                                               └─► emits "octavius://project-changed"
  │                                                   └─► invalidates SnapshotCache
  │
  ├─► PlaybackClock thread (8ms cadence when playing; parked when paused)
  │     ├─► FrameScheduler::publish(PreviewFrameKey)
  │     ├─► Store SET_PLAYHEAD (~10 Hz, 100ms interval)
  │     └─► emits "octavius://playback-tick" (~30 Hz)
  │
  ├─► PreviewRenderWorker thread
  │     ├─► SnapshotCache::current() (built off-thread by SnapshotRebuilder)
  │     ├─► FastPathCache::render_frame_fast (single plain video) OR render_frame_cancellable
  │     ├─► RenderGraphExecutor (wgpu) ─► GPU->CPU ReadbackRing (when preview_surface inactive)
  │     └─► PreviewRing::publish (newest-wins)
  │
  └─► PreviewDeliveryWorker thread
        └─► FrameStream::send_rgba_with_composition (ORPV v2: 72B header + RGBA8)
              └─► Tauri IPC Channel ─► WebGPUPreviewCanvas
                    ├─► GPU writeTexture / texSubImage2D ─► Quad blit
                    └─► invoke("octavius_preview_ack") per frame
```

## 3. State Owners & Boundaries
- **Authoritative Project State**: `AppState.store: Mutex<Store>` (`apps/desktop/src-tauri/src/state/core.rs:47`), wrapping `octavius_app::Store`.
- **Optimistic UI Mirror**: `engineStore` (`apps/editor-ui/src/features/editor/engine/engine-core/store.ts`), synced via `dispatch-facade.ts` and `native-revision-mirror.ts`.
- **Transport Authority**: `AppState.playback: Mutex<PlaybackEngine>` (`state/core.rs:53`), mirrored into `Store` via `SET_PLAYHEAD`.
- **Audio Authority**: `AppState.audio_session: Mutex<Option<AudioSession>>` (`state/core.rs:71`), independent from `AppState.audio: Mutex<PreviewAudioSink>`.
