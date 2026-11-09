# 10. UI PRESERVATION AND INTEGRATION MAP

**Document ID:** `EXPEDITION-DOC-10`  
**Investigation Type:** Front-End Architecture, Protection Directives & Integration Contracts  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical UI-preservation/integration plan. The audio migration directive below ("migrate to native `filmcraft-audio-dsp`") **was not executed and would contradict the shipped architecture** — all first-party DSP is hand-written scalar Rust in `ner-audio` (audio is already native; no external DSP crate adopted). The audible preview is the native `AudioSession`; scope drawing uses canvas on a 20 Hz native tap (`octavius_audio_session_tap`) — still not SIMD/GPU, still unmeasured. **No per-effect CPU costs or min-spec hardware are measured anywhere in this repo.**

---

## 1. UI Protection Mandate & Scope

The core requirement of this expedition is that the **Octavius Studio user interface is strictly protected**:
- **Zero changes to visual design:** Color palettes, panel layouts, CSS variables, typography, and iconography remain unchanged.
- **Zero changes to user workflows:** Timeline gestures, drag-and-drop mechanics, shortcut keys, inspector controls, and context menus must behave identically.
- **No rewriting React in Rust:** We explicitly reject re-implementing the UI in `egui` or Slint. The Next.js 14 / React 18 frontend is the permanent creative face of Octavius Studio.

```mermaid
graph TD
    subgraph ProtectedUI["Protected Front-End Layer: apps/editor-ui"]
        PANELS["Editing Panels & Workspace Layout<br/>(Timeline, Track Headers, Inspectors, Color, Roto)"]
        GESTURES["Interactive Gestures & Transient UI State<br/>(Drag-and-Drop, Scrubbing, Marquee Selection, Hover)"]
        CLIENT_PROJECTION["Optimistic Client Store<br/>(Lightweight UI state projection for instant 60fps feedback)"]
    end

    subgraph StableBoundary["Frozen Integration Boundary: apps/editor-ui/src/features/editor/bridge/"]
        FACADE["dispatch-facade.ts<br/>(Single entry point for all editor commands)"]
        HYDRATE["native-authority-hydrate.ts<br/>(Authoritative state projection from Rust)"]
        PREVIEW_BRIDGE["native-preview-scrub.ts<br/>(Zero-copy WebGL texture receiver)"]
    end

    subgraph AuthoritativeEngine["Authoritative Native Rust Engine"]
        NATIVE_CORE["rust/engine + FilmCraft Edit Algebra<br/>(Canonical Project State, History, Render Graphs)"]
        SHARED_SINK["apps/desktop preview_sink.rs<br/>(WebView2 SharedBuffer frame publisher)"]
    end

    PANELS --> GESTURES
    GESTURES --> CLIENT_PROJECTION
    CLIENT_PROJECTION --> FACADE
    FACADE -->|IPC: octavius_dispatch| NATIVE_CORE
    NATIVE_CORE -->|Emits updated project revision| HYDRATE
    HYDRATE -->|Re-renders| PANELS
    NATIVE_CORE -->|Publishes RGBA pixels| SHARED_SINK
    SHARED_SINK -->|Zero-copy memory pass| PREVIEW_BRIDGE
```

---

## 2. Front-End Responsibility Categorization

To safely decouple the front-end from legacy JavaScript computation, every module in `apps/editor-ui` is categorized into one of five functional classifications:

### Category 1: Pure Presentation & Visual Layout (PERMANENTLY RETAINED IN TS)
- **Files:**
  - `apps/editor-ui/src/features/editor/editor.tsx`: Editor workspace root, dockable grid.
  - `apps/editor-ui/src/features/editor/navbar.tsx`: Project name, menus, export modal button.
  - `apps/editor-ui/src/features/editor/editing-toolbar.tsx`: 8-tool selector (Selection, Track Select, Ripple Edit, Rolling Edit, Razor/Split, Slip, Slide, Pen).
  - `apps/editor-ui/src/features/editor/timeline/`: Track lanes, track headers, clip items, transition handles, marker flags.
  - `apps/editor-ui/src/features/editor/control-item/`: Property rows, font picker, color pickers, numeric sliders, toggles.
  - `apps/editor-ui/src/features/editor/panels/`: Color workspace, rotoscope panel, audio mixer meters, Agent X chat panel.
- **Architectural Directive:** Untouched. Remains purely declarative React.

---

### Category 2: Temporary Interaction & Gesture State (PERMANENTLY RETAINED IN TS)
- **Files:**
  - `apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts`: Tracks active mouse coordinates during dragging.
  - `apps/editor-ui/src/features/editor/engine/subsystems/snap-engine.ts`: Snapping indicator lines and visual magnetism calculations.
  - `apps/editor-ui/src/features/editor/player/preview-drawing-overlay.tsx`: Interactive on-canvas bounding box handles, rotation controls, and mask vertex manipulation.
  - `apps/editor-ui/src/features/editor/store/use-timeline-zoom.ts`: Horizontal zoom level and timeline scroll offset.
- **Architectural Directive:** Untouched. Real-time interaction math must run on the UI thread for instant 120Hz/60Hz display response. Once a gesture completes (mouse up), it emits a single command to the native engine.

---

### Category 3: Application Orchestration & Bridge Routing (FROZEN INTERFACE)
- **Files:**
  - `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`: Single dispatch gateway.
  - `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts`: Bundles and routes commands to `invoke("octavius_dispatch")`.
  - `apps/editor-ui/src/features/editor/bridge/native-authority.ts`: Manages native authority toggles and sync handshakes.
  - `apps/editor-ui/src/features/editor/bridge/native-preview-render-client.ts`: Coordinates scrub requests with request IDs (`req=`).
- **Architectural Directive:** These four files form the **immutable boundary**. The React UI calls `dispatchEditorCommand()`; what happens behind that function can be swapped, optimized, or consolidated without altering a single UI component.

---

### Category 4: Duplicated Timeline Editing Logic (EVENTUALLY RETIRED FROM TS)
- **Files:**
  - `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts`: JavaScript reducer applying timeline edits.
  - `apps/editor-ui/src/features/editor/engine/ripple-delete/`: JavaScript ripple delete calculations.
  - `apps/editor-ui/src/features/editor/engine/trim-logic.ts`: JavaScript trim boundaries.
  - `apps/editor-ui/src/features/editor/engine/split-guard.ts`: JavaScript split integrity guards.
- **Architectural Directive:** In the target architecture, these files become a purely optimistic projection layer. When native authority is fully verified, the heavy reducer logic in JavaScript is replaced with a lightweight projection cache updated directly from the Rust engine's state emissions.

---

### Category 5: Heavy Computation in JavaScript (MIGRATED TO RUST)
- **Files:**
  - `apps/editor-ui/src/features/editor/panels/video-scopes/compute-scopes.ts`: JavaScript CPU/Canvas calculation of Waveform, Vectorscope, and Histogram.
  - `apps/editor-ui/src/features/editor/engine/silence-detection.ts`: JavaScript waveform audio thresholding.
- **Architectural Directive:** Migrate to native Rust (`filmcraft-scopes` and `filmcraft-audio-dsp`). Video scopes should be computed via native SIMD on the decoded GPU/CPU frame and delivered as an image texture to the scope panel, eliminating 100% of UI thread calculation lag.

---

## 3. UI Preservation & Integration Map Table

| UI Component / Subsystem | Current TS Location | Target Responsibility | Underlying Engine Provider | Interface Stability | Migration Impact |
|---|---|---|---|---|---|
| **Editor Workspace Dock** | `editor.tsx`, `navbar.tsx` | Pure Layout Presentation | Next.js / React 18 | **FROZEN / IMMUTABLE** | Zero impact |
| **Editing Toolbar (8 Tools)**| `editing-toolbar.tsx` | Tool Selection UI | Dispatches tool state to Rust | **FROZEN / IMMUTABLE** | Zero impact |
| **Timeline Track Lanes** | `timeline/timeline-tracks.tsx` | Visual Track Presentation | Renders Rust project projection | **STABLE** | Reads native track items |
| **Timeline Drag & Drop** | `timeline-drag-session.ts` | Gesture Tracking & Snap Lines | Emits `MOVE_CLIP` on commit | **STABLE** | Local gesture, remote commit |
| **Clip Trim Handles** | `timeline/clip-item.tsx` | Mouse Trim Interaction | Emits `TRIM_CLIP` / `ROLL_CLIP` | **STABLE** | Bound to FilmCraft edit algebra |
| **Razor / Cut Gesture** | `timeline/razor-tool.ts` | Interactive Playhead Cut | Emits `SPLIT_CLIP` to Rust | **STABLE** | Native split preserves keyframes |
| **Monitor Canvas Viewport**| `player/preview-viewport.tsx` | WebGL Canvas Presentation | Receives WebView2 SharedBuffer | **FROZEN / IMMUTABLE** | Zero visual change |
| **Transform Overlay** | `preview-drawing-overlay.tsx` | Interactive Bounding Box | Emits `UPDATE_TRANSFORM` | **STABLE** | 1:1 mapped to Rust Motion fx |
| **Effect Controls Panel** | `panels/effect-controls/` | Parameter Sliders & Toggles | Emits `UPDATE_EFFECT_PARAM` | **STABLE** | Bound to FilmCraft effect defs |
| **Lumetri Color Wheels** | `color-workspace/scopes-grid` | 3-Way Color Wheel UI | Emits color grading params | **STABLE** | Evaluated via `filmcraft-color` |
| **Video Scopes Display** | `video-scopes-panel.tsx` | Scope Visualizer | Native `filmcraft-scopes` SIMD | **ENHANCED** | Removes CPU lag from JS |
| **Rotoscope Workspace** | `panels/rotoscope/` | SAM Brush & Point Controls | Octavius `ner-mask-intel` | **PRESERVED** | Proprietary to Octavius |
| **Agent X AI Chat Panel** | `ai/ui/ai-panel.tsx` | Chat UI, Tool Approval Modal | `apps/desktop/browser/` (CDP) | **PRESERVED** | Proprietary to Octavius |
| **Text & Caption Inspector**| `control-item/common/text.tsx` | Typography & Style Editor | Emits text details to Rust | **STABLE** | Rendered via `ab_glyph` |
| **Undo / Redo Shortcuts** | `editor.tsx` (`Ctrl+Z`, `Ctrl+Y`) | Dispatches undo/redo intent | Native `octavius_undo` in Rust | **STABLE** | Eliminates dual-undo bugs |
