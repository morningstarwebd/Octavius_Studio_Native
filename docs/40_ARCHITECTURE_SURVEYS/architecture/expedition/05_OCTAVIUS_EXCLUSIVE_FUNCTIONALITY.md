# 05. OCTAVIUS-EXCLUSIVE FUNCTIONALITY

**Document ID:** `EXPEDITION-DOC-05`  
**Investigation Type:** Proprietary & Octavius-Exclusive Asset Audit  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Date of Audit:** October 2026  

---

## 1. Inventory of Features Unique to Octavius

FilmCraft is a clean-room clone of Adobe Premiere Pro; it intentionally restricts its scope to traditional editing workflows. Octavius Studio, by contrast, has developed a modern suite of generative, AI-driven, and creator-focused capabilities that have no counterpart in FilmCraft.

These features represent the strategic market differentiation of Octavius Studio and must be **strictly preserved and protected** during engine consolidation.

```mermaid
graph TD
    subgraph Exclusives["Octavius-Exclusive Creative Technologies"]
        ROTO["AI Rotoscoping & Matte Revisions<br/>(Interactive SAM, Brush, Matte Store)"]
        AGENTX["Agent X & Owned Chromium Host<br/>(185 Tools, Raw CDP, Research Automation)"]
        PWD["Power-Word Detection & Kinetic Captions<br/>(WhisperX, Emotion NLP, Karaoke Engine)"]
        REC["Screen Recording & Camera Auto-Zoom<br/>(Native Windows Capture, Telemetry)"]
        SHARED["WebView2 Zero-Copy SharedBuffer Sink<br/>(Low-Latency Inter-Process Frame Bridge)"]
        FONTS["Bundled Font Store & Custom Registry<br/>(ab_glyph Layout Matching DOM Exactly)"]
    end
```

---

## 2. In-Depth Subsystem Evaluations

### 1. Interactive AI Rotoscoping & Matte Revision Engine
- **Purpose:** Enables creators to isolate subjects (people, objects, vehicles) from background video without manual green-screening or frame-by-frame rotoscoping.
- **Implementation:**
  - **Browser UI:** `apps/editor-ui/src/features/editor/rotoscope/browser/` implements interactive positive/negative point selection, brush strokes, threshold sliders, and Segment Anything (SAM) inference.
  - **Matte Revision Chains:** `apps/editor-ui/src/features/editor/rotoscope/browser/revision-chain.ts` tracks temporal edits and user corrections as versioned matte branches.
  - **Native Storage Bridge:** `apps/desktop/src-tauri/src/commands/mattes.rs` and `rust/export/crates/mask-intel/` stage binary matte PNGs on disk and provide cached texture access for the renderer.
  - **Render Evaluator:** `rust/engine/crates/octavius-core/src/masks_matte.rs` and `rust/export/crates/render-graph/tests/builder_roundtrip/mask_matte.rs` blend isolated subjects over background layers using alpha thresholding and edge feathering.
- **Dependencies:** WebAssembly / ONNX Runtime (browser), Win32 filesystem staging (`mask-intel`).
- **Completeness:** **Fully Implemented & Production-Ready**.
- **FilmCraft Status:** **Completely Absent** (FilmCraft supports only manual Bezier polygonal masks).
- **Recommended Treatment:** **RETAIN OCTAVIUS AS FIRST-CLASS SUBSYSTEM**. Keep matte revision metadata in the project schema; preserve `mask-intel` disk staging.

---

### 2. Agent X & Embedded Owned Chromium Browser Agent
- **Purpose:** An in-process autonomous AI co-editor and media research agent capable of executing complex editing workflows and independently acquiring web footage, music, and assets under user supervision.
- **Implementation:**
  - **Agent X Core:** `apps/editor-ui/src/features/editor/ai/` exposes 185 registered tools covering timeline manipulation, media tagging, effect application, and export settings. Protected by an execution firewall and capability grants.
  - **Embedded Chromium Host:** `apps/desktop/src-tauri/src/browser/` embeds an owned Chromium binary (`apps/desktop/src-tauri/browser-runtime/`) controlled via raw Chrome DevTools Protocol (`cdp_client.rs`). Agent X navigates web pages, searches stock repositories, downloads assets, and stages them directly into the editor media bin.
  - **Human-in-the-Loop Reparenting:** `apps/desktop/src-tauri/src/browser/native_input.rs` and Win32 `SetWindowSubclass` allow the Chromium window to be reparented into the Octavius UI, enabling the user to watch the agent work or take over mouse/keyboard control.
- **Dependencies:** Windows Win32 API (`Win32_UI_WindowsAndMessaging`, `Win32_UI_Shell`), `tungstenite` (WebSocket CDP client), Tokio.
- **Completeness:** **Fully Implemented & Production-Ready**.
- **FilmCraft Status:** **Completely Absent** (FilmCraft has only text-based MCP prompt command execution).
- **Recommended Treatment:** **RETAIN OCTAVIUS**. Agent X is a flagship feature; its IPC commands (`octavius_browser_*`, `octavius_ai_*`) remain native shell responsibilities.

---

### 3. Power-Word Detection & Kinetic Caption Engine
- **Purpose:** Transforms raw spoken dialog into engaging, high-retention social video captions with automated word highlighting, kinetic bounces, and emotional emphasis.
- **Implementation:**
  - **Python Microservice:** `power-word-detection/` runs Faster-Whisper, WhisperX, and Sentence-Transformers to perform phonetic word alignment and detect "power words" (words carrying high emotional or semantic weight).
  - **Kinetic Styles & Presets:** `apps/editor-ui/src/features/editor/control-item/common/text.tsx` and `caption-templates.rs` apply karaoke word fills, scale pops, glow pulses, and color tags timed to word timestamps.
- **Dependencies:** Python 3.10+, PyTorch, WhisperX, Hugging Face Transformers.
- **Completeness:** **Fully Implemented**.
- **FilmCraft Status:** **Completely Absent** (FilmCraft supports only standard broadcast subtitling: CEA-608, SRT, VTT without kinetic animation or NLP power detection).
- **Recommended Treatment:** **RETAIN OCTAVIUS & COMBINE**. Maintain the Python service for AI caption enrichment; map output into standard subtitle layers.

---

### 4. Creator Screen Recording & Camera Auto-Zoom (Recordly Subsystem)
- **Purpose:** Integrated screen, window, and webcam capture with automated smart-zooming onto mouse clicks and cursor focus regions, tailored for tutorials and product demos.
- **Implementation:**
  - **Shell Capture:** `apps/desktop/src-tauri/src/commands/recording.rs` implements native Windows screen capture, microphone device selection, and capture lifecycle states (`octavius_recording_*`).
  - **Recordly Ingestion:** `docs/20_SUBSYSTEM_SPECS/integration/Recordly_Subsystem_Migration_Plan.md` and `docs/20_SUBSYSTEM_SPECS/integration/recordly-feature-parity-matrix.md` define telemetry ingestion (cursor position log, mouse click events) to drive automated pan-and-zoom camera moves.
- **Dependencies:** Windows Media Foundation / DXGI Desktop Duplication API, Core Audio.
- **Completeness:** **In Progress (Active Migration)**.
- **FilmCraft Status:** **Completely Absent** (FilmCraft does not support screen or device capture).
- **Recommended Treatment:** **RETAIN OCTAVIUS & FINALIZE MIGRATION**. Complete native capture commands; attach cursor telemetry as non-destructive clip metadata.

---

### 5. Windows WebView2 Zero-Copy SharedBuffer Preview Bridge
- **Purpose:** Delivers high-framerate rendered video frames from the Rust native rendering worker directly into the browser WebGL canvas without JSON/base64 serialization bottlenecks.
- **Implementation:**
  - `apps/desktop/src-tauri/src/preview_sink.rs` uses Win32 COM (`ICoreWebView2_19::CreateSharedBuffer`) to establish a shared memory mapping between the host OS process and WebView2.
  - `apps/editor-ui/src/features/editor/player/native-preview-scrub.ts` consumes shared buffer pointers and issues zero-copy `gl.texSubImage2D` calls.
- **Dependencies:** `webview2-com` crate (0.38), `windows-core` crate (0.61).
- **Completeness:** **Fully Implemented & Benchmarked**.
- **FilmCraft Status:** **Completely Absent** (FilmCraft draws exclusively via immediate-mode `egui`).
- **Recommended Treatment:** **RETAIN OCTAVIUS**. Essential to maintaining the performance of the React UI.

---

### 6. Bundled Font Store & Pixel-Parity Text Rasterizer
- **Purpose:** Guarantees that text, titles, and kinetic captions render pixel-identically between the browser DOM canvas and the native offline export engine.
- **Implementation:**
  - `rust/export/crates/evaluation/src/text_renderer/` bundles TrueType fonts (`Inter-Bold.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf`, `JetBrainsMono-Regular.ttf`) and utilizes `ab_glyph` to compute exact font metrics, line breaks, kerning, and glyph geometry identical to CSS layouts.
  - `rust/engine/crates/octavius-core/src/fonts_registry/` indexes 30 Google font families across sans, serif, display, handwritten, and script.
- **Dependencies:** `ab_glyph` crate, bundled TrueType binaries.
- **Completeness:** **Fully Implemented**.
- **FilmCraft Status:** **Partial / Different Approach** (FilmCraft relies on `cosmic-text` and system font fallback, which produces subtle layout diffs compared to web browsers).
- **Recommended Treatment:** **RETAIN OCTAVIUS**. Critical for preventing title wrapping errors during export.

---

## 3. Summary Table: Octavius-Exclusive Functionality

| Feature | Existing Implementation Location | Key Dependencies | Completeness | Recommended Treatment |
|---|---|---|---|---|
| **Interactive AI Rotoscoping** | `apps/editor-ui/src/.../rotoscope/` + `ner-mask-intel/` | ONNX / SAM / Win32 Filesystem | Production | **RETAIN OCTAVIUS** (Preserve as core asset) |
| **Matte Revision Chains** | `rotoscope/browser/revision-chain.ts` | TypeScript / LocalStorage | Production | **RETAIN OCTAVIUS** (Store in project JSON) |
| **Agent X Autonomous AI** | `apps/editor-ui/src/.../ai/` | LLM Gateway / Capability Firewall | Production | **RETAIN OCTAVIUS** (Flagship capability) |
| **Owned Chromium CDP Host** | `apps/desktop/src-tauri/src/browser/` | Raw CDP / Win32 Window Subclass | Production | **RETAIN OCTAVIUS** (Flagship capability) |
| **Power-Word Detection** | `power-word-detection/backend/` | Python / WhisperX / Transformers | Production | **RETAIN OCTAVIUS** (Keep as satellite microservice) |
| **Kinetic Caption Presets** | `control-item/common/text.tsx` | React / WebGL / CSS Animations | Production | **RETAIN OCTAVIUS** (Protect existing UI styles) |
| **Native Screen Recording** | `apps/desktop/src-tauri/src/commands/recording.rs` | Windows Graphics Capture / GDI | In Progress | **RETAIN OCTAVIUS** (Finalize migration) |
| **Auto-Zoom & Cursor Tracking**| `Recordly-main` donor plan | Telemetry parser / Smooth transform | Planned | **RETAIN OCTAVIUS** (Port from Recordly) |
| **WebView2 SharedBuffer Sink**| `apps/desktop/src-tauri/src/preview_sink.rs` | WebView2 COM / Win32 memory | Production | **RETAIN OCTAVIUS** (Essential UI pipe) |
| **Bundled Font Store Layout** | `ner-evaluation/src/text_renderer/` | `ab_glyph` / TrueType fonts | Production | **RETAIN OCTAVIUS** (Guarantees export parity) |
| **FCP7 XML Connector** | `connector/src/` | TypeScript / XML DOM | Production | **RETAIN OCTAVIUS** (Preserve utility package) |
