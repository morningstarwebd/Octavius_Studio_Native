# 11. EXECUTION AND DEPENDENCY GRAPHS

**Document ID:** `EXPEDITION-DOC-11`  
**Investigation Type:** Call Graph Tracing, IPC Boundaries & Architectural Topologies  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Date of Audit:** October 2026  

---

## 1. Global Multi-Repository Architecture Graph

```mermaid
graph TD
    subgraph Frontend["Plane 1: Front-End UI (apps/editor-ui)"]
        UI_VIEW["React UI Components<br/>(Timeline, Controls, Panels)"]
        TS_DISPATCH["dispatch-facade.ts<br/>(Single Command Gateway)"]
        TS_PREVIEW["native-preview-scrub.ts<br/>(WebGL Texture Receiver)"]
        TS_AI["Agent X Chat & Tool UI<br/>(ai/ui/ai-panel.tsx)"]
    end

    subgraph TauriShell["Plane 2: Tauri Desktop Shell (apps/desktop/src-tauri)"]
        IPC_ROUTER["Tauri IPC Command Router<br/>(commands/dispatch.rs)"]
        PREVIEW_SINK["Preview Sink & SharedBuffer<br/>(preview_sink.rs)"]
        REC_CMD["Native Screen Capture<br/>(commands/recording.rs)"]
        BROWSER_HOST["Chromium CDP Agent Host<br/>(browser/chromium_host.rs)"]
    end

    subgraph NativeEngine["Plane 3: Native State Engine (rust/engine)"]
        CORE_STORE["octavius-app::Store<br/>(Canonical Project State)"]
        CORE_REDUCER["octavius-core::Reducer<br/>(Timeline Ops, History)"]
        MEDIA_PROBE["octavius-media<br/>(Asset Hash, Metadata)"]
        PLAYBACK_CLOCK["octavius-playback<br/>(Transport Clock, Audio Out)"]
    end

    subgraph ExportRuntime["Plane 4: Frozen Export Runtime (rust/export)"]
        NER_RUNTIME["ner-runtime<br/>(Export Pipeline Scheduler)"]
        NER_DECODER["ner-decoder<br/>(FFmpeg Frame Extraction)"]
        NER_RENDERER["ner-renderer<br/>(Compositor, 81 Vendored Kernels)"]
        NER_GPU["ner-gpu<br/>(wgpu 0.19 Shaders)"]
        NER_MUXER["ner-muxer<br/>(MP4 Output Muxer)"]
    end

    subgraph FilmCraftDonor["Plane 5: FilmCraft Donor Assets (filmcraft-main)"]
        FC_EDIT["filmcraft-edit<br/>(Complete NLE Algebra)"]
        FC_CODECS["filmcraft-codecs<br/>(In-Process Container Demuxers)"]
        FC_AUDIO["filmcraft-audio-dsp<br/>(EBU R128 Loudness, Ducking, EQ)"]
        FC_SCOPES["filmcraft-scopes<br/>(SIMD Waveform, Vectorscope)"]
        FC_RENDER["filmcraft-render<br/>(Segment Cost & ProRes Cache)"]
    end

    subgraph Microservices["Plane 6: Microservices & Interchanges"]
        PYTHON_PWD["power-word-detection<br/>(FastAPI / WhisperX STT)"]
        CONNECTOR_TS["@octavius/connector<br/>(FCP7 XML Import/Export)"]
    end

    %% Wiring & Call Edges
    UI_VIEW -->|Calls dispatchEditorCommand| TS_DISPATCH
    TS_DISPATCH -->|Tauri invoke: octavius_dispatch| IPC_ROUTER
    IPC_ROUTER -->|Mutates state| CORE_STORE
    CORE_STORE -->|Executes edit command| CORE_REDUCER
    CORE_STORE -->|On render-relevant change| PREVIEW_SINK
    PREVIEW_SINK -->|Win32 COM SharedBuffer| TS_PREVIEW

    UI_VIEW -->|Seek / Scrub| IPC_ROUTER
    IPC_ROUTER -->|Request frame PTS| NER_DECODER
    NER_DECODER -->|Decoded RGBA| NER_RENDERER
    NER_RENDERER -->|Rendered frame| PREVIEW_SINK

    UI_VIEW -->|Export Job| IPC_ROUTER
    IPC_ROUTER -->|Run export pipeline| NER_RUNTIME
    NER_RUNTIME --> NER_DECODER
    NER_RUNTIME --> NER_RENDERER
    NER_RUNTIME --> NER_GPU
    NER_RUNTIME --> NER_MUXER

    TS_AI -->|Tool execution| BROWSER_HOST
    UI_VIEW -->|Transcribe dialog| PYTHON_PWD
    UI_VIEW -->|Export FCP7 XML| CONNECTOR_TS

    %% Proposed / Donor Integration Connections
    FC_EDIT -.->|Consolidation target for| CORE_REDUCER
    FC_CODECS -.->|Consolidation target for| NER_DECODER
    FC_RENDER -.->|Consolidation target for| PREVIEW_SINK
    FC_AUDIO -.->|Consolidation target for| PLAYBACK_CLOCK
    FC_SCOPES -.->|Consolidation target for| UI_VIEW
```

---

## 2. End-to-End Execution Path Traces

### Trace 1: Timeline Edit (Clip Move / Trim / Split)
1. **User Action:** The user drags a clip boundary on the timeline canvas (`apps/editor-ui/src/features/editor/timeline/clip-item.tsx`).
2. **Gesture Session:** `timeline-drag-session.ts` updates mouse deltas; `snap-engine.ts` calculates magnetic snap guides at 60 fps.
3. **Commit:** On mouse release, the component calls `trimClip(clipId, edge, newMs)` from `engine/commands.ts`.
4. **Dispatch Boundary:** `bridge/dispatch-facade.ts` intercepts the intent:
   - Dispatches an optimistic preview update to the local TS `EngineStore`.
   - Passes `{ type: "TRIM_CLIP", payload: { clipId, edge, newMs } }` to `nativeContentRouter` in `native-content-driver.ts`.
5. **IPC Traversal:** Invokes Tauri command `octavius_dispatch` (`apps/desktop/src-tauri/src/commands/dispatch.rs:188`).
6. **Native Reducer:** `octavius-app::Store` decodes the JSON into `EditorCommand::TrimClip`. It calls `octavius-core/src/reducer/trim.rs::reduce_trim_clip()`.
7. **History:** `octavius-core/src/history.rs` pushes the pre-edit project snapshot onto the undo stack.
8. **Render Invalidation:** `dispatch.rs::is_render_relevant(&changed_slices)` checks if clips/tracks changed:
   - Returns `true`.
   - Dispatches a render invalidation to the preview loop (`apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs`).
9. **State Sync:** Rust emits an updated revision ID back to the webview via `native-authority-hydrate.ts`, reconciling the UI state.

---

### Trace 2: Timeline Scrub & Preview Frame Presentation
1. **User Action:** User drags the playhead or presses Space to play (`apps/editor-ui/src/features/editor/player/native-preview-scrub.ts`).
2. **Scrub Command:** Sends `octavius_preview_scrub { positionMs: 14250.0, reqId: 402 }` via Tauri IPC.
3. **Shell Dispatcher:** `apps/desktop/src-tauri/src/commands/preview.rs` tags the request with `ReqLog` (`[PV] req=402 pos=14250.0ms`).
4. **Cache Lookup:** Checks `octavius-preview-cache::lookup(14250.0)`:
   - If cache hit: returns cached RGBA buffer immediately.
   - If cache miss: enters decoding pipeline.
5. **Decoder Isolation:** `ner-decoder/src/ffmpeg.rs` seeks the isolated video reader to target PTS. Pipes decoded raw frame bytes into memory.
6. **Compositing:** `ner-renderer/src/compositor.rs` composites video, text overlays, and active transitions for timestamp 14250.0 ms.
7. **SharedBuffer Presentation:**
   - Frame is written to `PreviewRing` slot.
   - `apps/desktop/src-tauri/src/preview_sink.rs` calls Win32 COM `ICoreWebView2_19::CreateSharedBuffer`.
   - The buffer is mapped directly to the WebView2 runtime without base64 or JSON conversion.
8. **Browser GPU Upload:** `apps/editor-ui/.../native-preview-scrub.ts` receives the buffer handle and calls `gl.texSubImage2D`, uploading pixels directly into the WebGL display texture.

---

### Trace 3: Offline Final Video Export
1. **User Action:** User selects "Export Video" in the export modal (`apps/editor-ui/src/features/editor/download-progress-modal.tsx`).
2. **Snapshot Creation:** `render/export/snapshot.ts` generates a frozen `ExportSnapshot` JSON describing all tracks, media asset paths, volume curves, keyframes, and transitions.
3. **IPC Dispatch:** Invokes `octavius_export_start { snapshot, settings }` (`apps/desktop/src-tauri/src/commands/export.rs`).
4. **Preflight Validation:** `ner-preflight` validates asset existence on disk, codec parameters, and audio channel compatibility.
5. **Execution Pipeline:** `ner-runtime/src/pipeline.rs` initializes the multi-threaded export worker:
   - For each frame interval $t = 0 \dots T$:
     - `ner-decoder` extracts video frames from source media.
     - `ner-evaluation` evaluates animated keyframes at time $t$.
     - `ner-renderer` / `ner-gpu` renders the composite frame.
     - `ner-encoder` encodes the frame using OpenH264 or hardware NVENC.
     - Emits progress events (`ExportProgress { frame, total, fps, eta }`) to Tauri.
6. **Audio Mixing:** `ner-audio` decodes, resamples, applies volume curves/fades, and renders the 48 kHz stereo PCM audio track.
7. **Container Muxing:** `ner-muxer` interleaves video packets and AAC audio into the final `.mp4` file via the `mp4` crate.
8. **Completion Event:** Rust emits `octavius://export-complete { filePath }`; the UI displays the completed download modal.

---

### Trace 4: Agent X Media Research & Acquisition
1. **User Action:** Creator prompts Agent X: *"Find a 4K aerial shot of Tokyo at night and add it to track 2"* (`apps/editor-ui/src/features/editor/ai/ui/ai-panel.tsx`).
2. **AI Tool Planning:** Agent X's model client plans a tool sequence: `browser_navigate` -> `research_scan` -> `research_download` -> `add_clip`.
3. **CDP Execution:** `apps/desktop/src-tauri/src/browser/cdp_client.rs` sends CDP commands over WebSocket to the owned Chromium process (`browser-runtime/`):
   - Navigates to stock media repository.
   - Evaluates search query.
   - Identifies candidate video elements and download URLs (`research_candidates.rs`).
4. **File Download & Staging:** `browser/downloads.rs` downloads the MP4 file to the project's local asset directory.
5. **Asset Ingestion:** Calls native `octavius_media_ingest`, triggering `octavius-media` to SHA-256 hash the file, probe streams via FFprobe, and generate thumbnail filmstrips.
6. **Timeline Insertion:** Agent X calls `dispatchEditorCommand(addClip(...))` inserting the newly downloaded asset onto Track 2 at the playhead.
7. **Canvas Feedback:** The preview loop updates; the new clip is immediately visible in the timeline and program monitor.

---

## 3. Rust Crate Dependency Topology

```mermaid
graph TD
    subgraph EngineWorkspace["rust/engine Workspace"]
        OCT_APP["octavius-app (Session & IPC)"]
        OCT_CORE["octavius-core (Model & Reducer)"]
        OCT_MEDIA["octavius-media (Probe & Thumbnails)"]
        OCT_PLAY["octavius-playback (Clock & CPAL Audio)"]
        OCT_CACHE["octavius-preview-cache (LRU Cache)"]
        OCT_COMPAT["octavius-compat (Serialization)"]
    end

    subgraph ExportWorkspace["rust/export Workspace (NER)"]
        NER_PROT["ner-protocol"]
        NER_SNAP["ner-snapshot"]
        NER_RUN["ner-runtime"]
        NER_DEC["ner-decoder"]
        NER_REND["ner-renderer"]
        NER_GPU["ner-gpu"]
        NER_ENC["ner-encoder"]
        NER_AUD["ner-audio"]
        NER_MUX["ner-muxer"]
        NER_EVAL["ner-evaluation"]
        NER_EFF["ner-effects"]
        NER_MASK["ner-mask-intel"]
    end

    OCT_APP --> OCT_CORE
    OCT_APP --> OCT_MEDIA
    OCT_APP --> OCT_PLAY
    OCT_CORE --> OCT_COMPAT
    OCT_PLAY --> OCT_CACHE
    
    OCT_CORE --> NER_PROT
    OCT_CORE --> NER_SNAP
    OCT_PLAY --> NER_REND
    OCT_PLAY --> NER_DEC
    OCT_PLAY --> NER_EVAL

    NER_RUN --> NER_DEC
    NER_RUN --> NER_REND
    NER_RUN --> NER_GPU
    NER_RUN --> NER_ENC
    NER_RUN --> NER_AUD
    NER_RUN --> NER_MUX
    NER_REND --> NER_EVAL
    NER_REND --> NER_EFF
    NER_REND --> NER_MASK
```
