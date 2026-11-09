# 01. COMPLETE REPOSITORY LANDSCAPE

**Document ID:** `EXPEDITION-DOC-01`  
**Investigation Type:** Multi-Repository Topology & Dependency Mapping  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical donor-vs-host snapshot. Present-tense Octavius audio claims are superseded: as of 2026-11-09 the rack implements 28+ kinds (hand-written scalar Rust, no SIMD), the audible preview is the native `AudioSession` (render worker → 128-frame blocks → SPSC ring → zero-DSP cpal callback; the Web Audio/`audio_sink` paths are dev/test-only or legacy), loudness analysis is BS.1770-4 native, meters use rAF+imperative DOM or the 20 Hz native tap (no `octavius://meter*` events exist), and the mix sums per-clip racks additively to a **fixed stereo master** — no buses, no track-level FX, no GPU audio. FilmCraft's `filmcraft-audio-dsp` remains unused. **No per-effect CPU cost, dropout rate, underrun telemetry, or min-spec hardware is measured anywhere in this repo.** Only recorded audio cost numbers anywhere: the 18.22 s fixture's whole-project mix ≈ 2.6 s CPU and the N27 buffer-load logs; hardware unrecorded. FFmpeg WASM (line referenced below) remains for the browser muxer path only, not for audio playback.

---

## 1. Global Engineering Inventory

Our investigation identified six distinct codebases and repository structures relevant to the Octavius Studio editing platform:

```mermaid
graph TD
    subgraph Host["Host Workspace: d:\Octavius_Studio_Native"]
        OCT_UI["apps/editor-ui (Next.js/React/TS)"]
        OCT_SHELL["apps/desktop (Tauri v2 Shell / Rust)"]
        OCT_ENG["rust/engine (Native Editing Engine)"]
        OCT_EXP["rust/export (Frozen Export Runtime)"]
        OCT_CONN["connector (@octavius/connector TS)"]
        OCT_PWD["power-word-detection (Python FastAPI)"]
        
        FC["filmcraft-main (Reference NLE / Pure Rust)"]
        REC["Recordly-main (Screen Recorder / Electron)"]
    end
    
    subgraph External["External Drive Assets: d:\"]
        CAP_MASTER["caption-tool-master (Upstream Web Origin)"]
        FFMPEG_ARCH["Octavius_Archives/ffmpeg-9.0.2 (Pinned Binaries)"]
    end

    OCT_SHELL -->|embeds & hosts| OCT_UI
    OCT_SHELL -->|invokes IPC| OCT_ENG
    OCT_SHELL -->|dispatches render jobs| OCT_EXP
    OCT_ENG -->|path dependency| OCT_EXP
    OCT_UI -->|HTTP / WebSocket| OCT_PWD
    OCT_UI -->|interchange scripts| OCT_CONN
    OCT_EXP -.->|vendored 81 kernels from| FC
    OCT_SHELL -.->|ports capture concepts from| REC
    OCT_UI -.->|evolved from| CAP_MASTER
```

---

## 2. Detailed Subsystem Profiles

### 1. Octavius Studio Frontend (`apps/editor-ui`)
- **Path:** `d:\Octavius_Studio_Native\apps\editor-ui`
- **Technology:** TypeScript 5.4, Next.js 14.2 (App Router), React 18, Tailwind CSS, Radix UI primitives, Lucide React, WebGL, Pixi.js, Fabric.js, Web Audio API, FFmpeg WASM.
- **Purpose:** The user-facing editing interface, timeline renderer, inspector panel suite, media bin, color scopes, rotoscope editor, and Agent X interaction surface.
- **Application Role:** **Production (Primary Front-End)**.
- **Internal Dependencies:** Communicates with `apps/desktop` via Tauri IPC (`window.__TAURI__.core.invoke`), connects to `power-word-detection` via HTTP/REST, interacts with `@octavius/connector`.
- **External Dependencies:** `next`, `react`, `react-dom`, `@radix-ui/*`, `lucide-react`, `zustand`, `pixi.js`, `fabric`, `@ffmpeg/ffmpeg`.
- **Entry Points:** `src/app/page.tsx` (main editor route), `src/features/editor/editor.tsx` (editor orchestrator).
- **Runtime Status:** **Integrated & Active**.
- **Relationship:** The protected presentation and interaction tier of Octavius Studio.

### 2. Octavius Desktop Shell (`apps/desktop`)
- **Path:** `d:\Octavius_Studio_Native\apps\desktop\src-tauri`
- **Technology:** Rust 2021 edition, Tauri v2.11, Windows Win32 API (`windows` crate 0.61), `webview2-com` 0.38, `tokio`, `parking_lot`, `reqwest`, `tungstenite`.
- **Purpose:** Native application windowing, system dialogs, hardware access, 145 Tauri IPC command endpoints (`octavius_*`), screen recording via Windows Graphics Capture/GDI, live preview presentation via WebView2 SharedBuffer, and headless Chromium automation via CDP.
- **Application Role:** **Production (Primary Native Shell)**.
- **Internal Dependencies:** `rust/engine/crates/octavius-core`, `octavius-app`, `octavius-media`, `octavius-playback`, `octavius-preview-cache`, `rust/export/crates/runtime`, `ner-protocol`, `ner-decoder`, `ner-renderer`, `ner-mask-intel`.
- **Entry Points:** `src/main.rs`, `src/lib.rs` (`run()`), `src/app.rs` (`create_app()`).
- **Runtime Status:** **Integrated & Active**.
- **Relationship:** The host runtime binding the web frontend to native Rust capabilities.

### 3. Octavius Native Engine (`rust/engine`)
- **Path:** `d:\Octavius_Studio_Native\rust\engine`
- **Technology:** Rust 2021 edition, Cargo Workspace (6 member crates):
  - `octavius-core`: Canonical project model, command reducer, undo/redo stacks, snapping engine.
  - `octavius-app`: Tauri session coordinator, IPC dispatch handlers.
  - `octavius-media`: Asset hashing, FFprobe parsing, waveform/thumbnail extraction.
  - `octavius-playback`: Transport clock, audio playback via `cpal`, video sync.
  - `octavius-compat`: JSON serialization bridges matching TypeScript types byte-for-byte.
  - `octavius-preview-cache`: LRU memory cache for rendered preview frames.
- **Purpose:** Core editing state management, timeline algebra, undo/redo authority, and playback clock.
- **Application Role:** **Production (State Authority)**.
- **Internal Dependencies:** Reuses `rust/export` crates (`ner-protocol`, `ner-snapshot`, `ner-renderer`, `ner-decoder`, `ner-evaluation`) via Cargo path dependencies.
- **Entry Points:** `octavius-core::model::Project`, `octavius-app::dispatch::Store`.
- **Runtime Status:** **Integrated & Active**.
- **Relationship:** The native state and editing engine of Octavius.

### 4. Octavius Frozen Export Runtime (`rust/export` / NER)
- **Path:** `d:\Octavius_Studio_Native\rust\export`
- **Technology:** Rust 2021 edition, Cargo Workspace (17 member crates):
  - `crates/protocol`: Serialization schemas, command messages.
  - `crates/runtime`: Export pipeline execution, job queue, progress event sinks.
  - `crates/decoder`: Subprocess-based frame decoding via pinned FFmpeg binaries.
  - `crates/renderer`: Compositor, software fallback, 81 vendored FilmCraft kernels.
  - `crates/gpu`: `wgpu` 0.19 pipeline (WGSL shaders).
  - `crates/encoder`: Video encoding via external FFmpeg or native hardware encoders.
  - `crates/audio`: Symphonia/rubato audio decoding, resampling, mixing.
  - `crates/muxer`: MP4 muxing using `mp4` crate.
  - `crates/snapshot`: Export scene snapshot validation and canonicalization.
  - `crates/capabilities`: Hardware adapter and codec capability detection.
  - `crates/evaluation`: Clip evaluation, timebase mapping, text layout (`ab_glyph`).
  - `crates/effects`: Image filter kernels, blur, sharpen, 3-way color grading.
  - `crates/preflight`: Export readiness check and asset validation.
  - `crates/render-graph`: Topological render graph execution.
  - `crates/forensic`: Frame hash auditing, visual difference analysis.
  - `crates/mask-intel`: Matte staging, disk caching, rotoscope mask canonicalization.
- **Purpose:** High-performance offline video export and preview frame evaluation.
- **Application Role:** **Production (Export & Pixel Engine)**.
- **External Dependencies:** `wgpu`, `tokio`, `symphonia`, `rubato`, `image`, `ab_glyph`, `mp4`, `rayon`. External pinned `ffmpeg.exe` and `ffprobe.exe`.
- **Entry Points:** `ner-runtime::pipeline::ExportPipeline`, `ner-renderer::Compositor`.
- **Runtime Status:** **Integrated & Active (Locked / Frozen Engine)**.
- **Relationship:** Dedicated rendering and export runtime.

### 5. FilmCraft Reference Engine (`filmcraft-main`)
- **Path:** `d:\Octavius_Studio_Native\filmcraft-main\filmcraft-main`
- **Technology:** Pure Rust 2024 edition, Cargo Workspace (42 member crates, resolver = "3"):
  - Container demuxers: `filmcraft-isobmff`, `matroska`, `mxf`, `cfb`, `mpegts`.
  - Video decoders: `filmcraft-h264`, `hevc`, `vp9`, `prores`, `dnx`, `apv`, `av1`.
  - Audio codecs & DSP: `filmcraft-aac`, `ac3`, `ogg`, `opus`, `audio-dsp`.
  - Core & Editing: `filmcraft-time`, `geom`, `project`, `edit`, `engine`.
  - Render & Color: `filmcraft-render`, `gpu`, `color`, `scopes`.
  - Text & Captions: `filmcraft-text`, `captions`, `speech`.
  - Interchange & Export: `filmcraft-interchange`, `export`, `format`, `h264enc`.
  - User Interface: `filmcraft-ui-egui` (egui 0.36), `apps/filmcraft`.
- **Purpose:** Full clean-room reimplementation of Adobe Premiere Pro in pure Rust.
- **Application Role:** **Reference Architecture & Algorithm Donor**.
- **External Dependencies:** Pure Rust libraries (`thiserror`, `serde`, `rayon`, `egui`, `wgpu`, `roxmltree`). Zero external binaries.
- **Entry Points:** `apps/filmcraft/src/main.rs`, `apps/filmcraft-cli/src/main.rs`.
- **Runtime Status:** **Standalone / Donor Source**.
- **Relationship:** Upstream architectural reference and source of donor algorithms.

### 6. Recordly (`Recordly-main`)
- **Path:** `d:\Octavius_Studio_Native\Recordly-main`
- **Technology:** TypeScript, Electron 32, Vite, React 18, Pixi.js, Biome, Windows Native Capture helpers (C++/C#).
- **Purpose:** Screen recording application featuring auto-zoom tracking, mouse smoothing, camera bubble overlay, and creator-focused video presentation.
- **Application Role:** **Feature Donor & Specification Reference**.
- **Entry Points:** `electron/main.ts`, `src/App.tsx`.
- **Runtime Status:** **Standalone Reference (Migration Planned)**.
- **Relationship:** Origin of screen-recording auto-zoom and cursor effects being ported to Octavius.

### 7. Power-Word Detection Backend (`power-word-detection`)
- **Path:** `d:\Octavius_Studio_Native\power-word-detection`
- **Technology:** Python 3.10+, FastAPI, Uvicorn, PyTorch 2.4, TorchAudio, WhisperX 3.1, Faster-Whisper 1.0, Transformers 3.1, Librosa, Pydub.
- **Purpose:** Speech-to-text audio transcription, phonetic word-level alignment, and emotional power-word classification for kinetic caption animations.
- **Application Role:** **Production (AI Speech Microservice)**.
- **Entry Points:** `backend/main.py`, `start.bat`.
- **Runtime Status:** **Active Satellite Service**.
- **Relationship:** Dedicated caption intelligence service for Octavius.

### 8. Octavius Interchange Connector (`connector`)
- **Path:** `d:\Octavius_Studio_Native\connector`
- **Technology:** TypeScript 5.4, Node.js (ES Modules).
- **Purpose:** Parsing, translating, and exporting Final Cut Pro 7 XML (XMEML) documents for cross-NLE compatibility with Premiere Pro and DaVinci Resolve.
- **Application Role:** **Production Utility**.
- **Entry Points:** `src/index.ts`, `src/fcp7/parser.ts`, `src/fcp7/generator.ts`.
- **Runtime Status:** **Integrated Utility**.
- **Relationship:** Interchange layer bridging Octavius projects to third-party NLEs.

### 9. Upstream Web Origin (`D:\caption-tool-master`)
- **Path:** `d:\caption-tool-master`
- **Technology:** Next.js, React, Node.js.
- **Purpose:** Historical web-first predecessor of Octavius before the Tauri native architecture was established.
- **Application Role:** **Legacy / Historical Archive**.
- **Runtime Status:** **Inactive / Superceded by Octavius_Studio_Native**.
- **Relationship:** Historical lineage.

---

## 3. Directory Trees of Active Projects

### Octavius Native Topology
```text
D:\Octavius_Studio_Native
├── apps/
│   ├── desktop/ (Tauri v2 shell, Win32 bindings, Chromium CDP host, recording)
│   └── editor-ui/ (Next.js 14, React 18, timeline, inspectors, panels, Agent X)
├── rust/
│   ├── engine/ (Cargo workspace: octavius-core, app, media, playback, compat, cache)
│   └── export/ (Cargo workspace: protocol, runtime, renderer, gpu, decoder, muxer...)
├── connector/ (TypeScript FCP7 XML interchange package)
├── power-word-detection/ (Python FastAPI, WhisperX, word alignment microservice)
├── filmcraft-main/ (Full 42-crate FilmCraft reference workspace)
├── Recordly-main/ (Electron/Vite screen recording donor workspace)
├── graft/ (Indexed architectural graph cards)
├── specs/ (Rendering specs, text schemas)
└── verify/ (Parity harnesses, bridge wiring gates, render diff scripts)
```

### FilmCraft Reference Topology
```text
D:\Octavius_Studio_Native\filmcraft-main\filmcraft-main
├── apps/
│   ├── filmcraft/ (egui desktop application)
│   ├── filmcraft-cli/ (headless CLI batch processor)
│   └── filmcraft-web/ (WASM web build)
├── crates/
│   ├── Codecs: isobmff, matroska, mxf, cfb, mpegts, h264, hevc, vp9, prores, dnx, av1, aac, ac3, ogg, opus
│   ├── DSP: audio-dsp, speech, captions, text
│   ├── Core: time, geom, color, frame, media, codecs, project, edit, engine
│   ├── Render: render, gpu, scopes, export, format
│   └── UI: ui-egui, automation, platform, testkit
└── xtask/ (Cargo automation tasks)
```
