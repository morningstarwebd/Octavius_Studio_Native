# AutoCaptionSoftware - Octavius Studio

A full-featured, browser-based NLE (Non-Linear Editor) built with Next.js, React, TypeScript, and Remotion. Features GPU-accelerated rendering via WebGL, AI-powered auto-captions, 48 video effects, 105 transitions, professional Lumetri color grading, and a comprehensive text/caption styling system — all running entirely in the browser.

> [!CAUTION]
> **⚠️ IMPORTANT: Do NOT run `npm install` in the `video-editor/` directory.**
>
> This project uses **pnpm** as its package manager. Running `npm install` will create a `package-lock.json` file that conflicts with the existing `pnpm-lock.yaml`, causing **deployment failures on Vercel** with exit code 1.
>
> **Correct workflow:**
> ```bash
> cd video-editor
> pnpm install        # ✅ Install dependencies (uses pnpm-lock.yaml)
> pnpm dev            # ✅ Start dev server
> # OR
> npm run dev         # ✅ Start dev server (runs the script, NOT npm install)
> ```
>
> **Do NOT run:**
> ```bash
> npm install         # ❌ Creates package-lock.json → deployment conflict
> npm i               # ❌ Same as npm install
> ```
>
> If you accidentally ran `npm install`, delete the generated `package-lock.json` before committing:
> ```bash
> rm package-lock.json   # Remove the conflicting lockfile
> pnpm install           # Re-sync with pnpm
> ```

---

## Table of Contents

<details>
<summary><strong>Click to expand Table of Contents</strong></summary>

- [Native migration (Rust engine)](#native-migration-rust-engine)
- [What Makes This Special](#what-makes-this-special)
- [Tech Stack](#tech-stack)
- [Installation & Running](#installation--running)
- [Project Structure](#project-structure)
- [How It Works](#how-it-works)
- [Menu Bar](#menu-bar)
- [Timeline Features](#timeline-features)
- [Timeline Header Toolbar](#timeline-header-toolbar)
- [Mark In / Mark Out (Work Area)](#mark-in--mark-out-work-area)
- [Editing Tools](#editing-tools)
- [Track Types & Clip Types](#track-types--clip-types)
- [Video Effects (48 Effects)](#video-effects-48-effects)
- [Transitions (105 Transitions)](#transitions-105-transitions)
- [Text & Captions System](#text--captions-system)
- [Font Library (100+ Fonts)](#font-library-100-fonts)
- [Text Styling Controls](#text-styling-controls)
- [Text Formatting](#text-formatting)
- [Caption Settings](#caption-settings)
- [Auto Caption System](#auto-caption-system)
- [Subtitle Panel](#subtitle-panel)
- [Caption Colors](#caption-colors)
- [Caption Presets (30 Presets)](#caption-presets-30-presets)
- [Animations System (42+ Animations)](#animations-system-42-animations)
- [Keyframe Animation System](#keyframe-animation-system)
- [Mask System](#mask-system)
- [Color Grading (DaVinci Resolve-Style)](#color-grading-davinci-resolve-style)
- [Video Scopes](#video-scopes)
- [Motion Graphics Presets (18 Presets)](#motion-graphics-presets-18-presets)
- [Panels & UI](#panels--ui)
- [Source Monitor](#source-monitor)
- [Motion Graphics Presets (18 Presets)](#motion-graphics-presets-18-presets)
- [Project Panel](#project-panel)
- [Auto Cut Silence](#auto-cut-silence)
- [Canvas Resize](#canvas-resize)
- [Add Tracks Modal](#add-tracks-modal)
- [Context Menu (Full)](#context-menu-full)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Preview Playback Stabilization](#preview-playback-stabilization)
- [Architecture](#architecture)
- [Backend (Caption Engine)](#backend-caption-engine)
- [API Endpoints (22 Endpoints)](#api-endpoints-22-endpoints)
- [What It Can Do](#what-it-can-do)
- [Local Offline MP4 Export System](#local-offline-mp4-export-system)
  - [Export Pipeline (V1 — FFmpeg WASM)](#export-pipeline-v1--ffmpeg-wasm)
  - [Export Pipeline (V2 — Remotion Streaming)](#export-pipeline-v2--remotion-streaming)
- [Native Export Runtime (Rust Sidecar)](#native-export-runtime-rust-sidecar)
  - [Architecture Overview](#architecture-overview-1)
  - [Bridge (Editor → Runtime)](#bridge-editor--runtime)
  - [Rust Crates](#rust-crates)
  - [Pipeline Stages](#pipeline-stages)
  - [Key Design Decisions](#key-design-decisions-1)
  - [File Structure](#file-structure)
  - [Completed Phases](#completed-phases)
  - [Editor Integration](#editor-integration)
- [Deep Dive: Internal Systems (Code-Level Reference)](#deep-dive-internal-systems-code-level-reference)
- [License](#license)

</details>

---

## Native migration (Rust engine)

The decision-making core (project state, computation, undo, transport clock) is being
moved from TypeScript into the Rust engine while the React UI stays pixel-identical.
The migration is governed by **8 architectural locks** and self-checks via a set of
guards and a wiring tripwire.

If you are picking this work up — or your context was lost — read these first:

| Document | What it is |
|---|---|
| [`NATIVE_MIGRATION_PLAN_V2.md`](./NATIVE_MIGRATION_PLAN_V2.md) | The plan: 8 locks, Phases 0–14, per-surface contract |
| [`docs/NATIVE_PARITY_MEMORY.md`](./docs/NATIVE_PARITY_MEMORY.md) | Live state: parked scopes, per-surface ownership, lock closures, gate results |
| [`docs/NATIVE_IMPLEMENTATION_MEMORY.md`](./docs/NATIVE_IMPLEMENTATION_MEMORY.md) | Build-mode notes: blob-vs-native decisions, unpark log |

Guards worth knowing about (all runnable, all expected to pass):

| Check | Command | Guards |
|---|---|---|
| Bridge wiring tripwire | `node verify/bridge-wiring-gate.mjs` | every UI `invoke` reaches a registered Tauri command |
| Lock 8 boundary | `cargo test -p octavius-app --test lock8_effects_boundary` | no effect/transition DSP execution leaked into Rust |
| Lock 3 slices | `cargo test -p octavius-app changed_slices` | the change payload names real `Project` fields |
| Lock 6 policy | `cargo test -p octavius-app preview_default` | the preview default can't outrun its proof |
| Lock 2 authority | `node --import tsx --test apps/editor-ui/tests/native-authority-contract.test.ts` | Rust is the sole writer of record in native mode |

**Current default policy:** the native preview is **opt-in** (`Migration`) until the
GATE 2 proof run is recorded — see `rust/engine/crates/octavius-app/src/preview_default.rs`
and `verify/parity/PARITY_REPORT.md` §GATE 2. Phases 11–14 (native rendering) are not started.

---

## What Makes This Special

| Capability | Details |
|-----------|---------|
| **Browser-Based NLE** | No desktop install. Full editing, GPU rendering, AI captioning in-browser |
| **GPU-Accelerated Rendering** | WebGL2 pipeline, GLSL shaders, 4 rendering backends |
| **AI Auto-Captioning** | WhisperX pipeline, LLM refinement, power word detection |
| **Professional NLE Trim Tools** | Ripple, Rolling, Slip, Slide, Rate Stretch |
| **105 WebGL Transitions** | GLSL shader-based, Film Impact series, 3D transforms, VR transitions |
| **DaVinci Color Grading** | 7 Lumetri modules, multi-pass GPU pipeline |
| **Real-Time Video Scopes** | Waveform, RGB Parade, Vectorscope, Histogram at ~30fps |
| **100+ Fonts** | 12 categories including Instagram, Graffiti, Horror, Bengali/Indic |
| **42+ Text Animations** | Entrance, loop, exit with per-character/word/line control |
| **Client-Side Processing** | All editing and rendering runs locally in the browser |
| **Engine-First Architecture** | Command pattern, 120-step undo/redo, memoized selectors |
| **Segment Bake/Cache** | IndexedDB storage, composition hashing, adaptive segmentation |
| **Preview Stabilization** | Boundary state machine, single writer assertion, FidelityPolicy |

> [!TIP]
> **Built for creators who want professional NLE power without leaving the browser.**

1. **Entirely Browser-Based** — No desktop installation needed. Full NLE editing, GPU rendering, and AI captioning run in the browser.
2. **GPU-Accelerated Rendering** — WebGL2 pipeline for real-time effects, color grading, and transitions. 19 GPU-capable effect kinds with GLSL shaders.
3. **AI Auto-Captioning** — 15-step WhisperX pipeline with LLM refinement, power word detection, and word-level alignment. Supports English, Hindi, and Hinglish.
4. **Professional NLE Trim Tools** — Ripple Edit, Rolling Edit, Slip, Slide, and Rate Stretch tools — the same trim modes found in Premiere Pro and DaVinci Resolve.
5. **105 Transitions with WebGL Shaders** — Not just CSS fades. Real GLSL shader-based transitions including Film Impact series, 3D transforms, and immersive VR transitions.
6. **DaVinci Resolve-Style Color Grading** — Full Lumetri Color suite with 7 modules: Basic Correction, Creative, Curves, Color Wheels, HSL Secondary, Vignette, and Mask — all GPU-accelerated.
7. **Real-Time Video Scopes** — Waveform, RGB Parade, Vectorscope, and Histogram rendered at ~30fps in a floating, draggable panel.
8. **100+ Fonts Across 12 Categories** — From Instagram Native to Graffiti, Horror, Racing, and Bengali/Indic scripts.
9. **42+ Text Animations** — Entrance, loop, and exit animations with per-character, per-word, and per-line control.
10. **Client-Side Media Processing** — FFmpeg WASM bundled for audio extraction, video probing, and export without server dependencies.
11. **Engine-First Architecture** — Command pattern with 120-step undo/redo, memoized selectors, and a single source of truth for all project state.
12. **Mark In/Mark Out Work Area** — Define playback/export ranges with `[`/`]` buttons, I/O shortcuts, and automatic loop between marks.
13. **Source Monitor** — Independent source preview with In/Out markers, loop playback, and one-click insert to timeline.
14. **Auto Cut Silence** — AI-powered speech detection with 3 modes (Conservative/Balanced/Aggressive), SVG preview, and cut statistics.
15. **Segment Bake/Cache** — Non-destructive segment caching with composition hash invalidation for smooth cached playback.
16. **Premiere Pro-Style Menu Bar** — Full File/Edit/Clip/Window menus with standard keyboard shortcuts.
17. **Preview Playback Stabilization** — Boundary state machine, single writer assertion, and fidelity policy for artifact-free cached/live handoff.

---

## Tech Stack

> [!NOTE]
> **Modern Stack:** Built on Next.js 16, React 19, TypeScript 5+, and WebGL2 for GPU-accelerated video processing — all running in the browser.

| Category | Technology |
|----------|-----------|
| Framework | Next.js 16 (App Router) |
| UI Library | React 19 |
| Language | TypeScript 5+ |
| Styling | Tailwind CSS 4, Radix UI primitives |
| Video Composition | Remotion 4 |
| State Management | Custom Engine Store (hand-rolled reducer + pub/sub, Engine-First) |
| Graphics | WebGL2 (GPU effects), GLSL shaders |
| UI Components | Shadcn/ui (38 components), Lucide icons |
| Color Processing | culori, tinycolor2 |
| WebGL Utilities | twgl.js |
| Client-Side Processing | FFmpeg WASM (@ffmpeg/ffmpeg, @ffmpeg/core) |
| AI/GenAI | Google GenAI (@google/genai) |
| Data Fetching | TanStack React Query |
| Animations | Framer Motion / Motion |
| Web Workers | Comlink |
| Schema Validation | Zod |
| Motion Graphics | @remotion/player, @remotion/lottie, lottie-web |
| Database | Kysely + PostgreSQL (server-side) |
| Real-Time | Socket.io client |
| Storage | IndexedDB (idb-keyval), localStorage |

---

## Installation & Running

> [!NOTE]
> **Package Manager:** This project uses **pnpm**. Do NOT use `npm install` — see the caution box at the top of this README.

```bash
# Clone the repository
git clone https://github.com/samm329-ui/AutoCaptionSoftware.git
cd video-editor

# Install dependencies
pnpm install

# Start development server
pnpm dev
# OR
npm run dev

# Build for production
pnpm build

# Start production server
pnpm start

# Run linter
pnpm lint

# Format code
pnpm format
```

> [!TIP]
> **Open browser:** `http://localhost:3000` after running the dev server.



### Rotoscope Integration

The editor ships with a one-click rotoscoping feature that runs **entirely client-side** in the browser — it is a port of the `rotomask-web-main` front-end (MediaPipe Selfie Segmentation via a Web Worker + WASM, mattes persisted in IndexedDB). There is no Python/backend dependency for rotoscope; the menu and Window-bar "Rotoscope" buttons open the in-editor `RotoscopePanel`. (A separate Python service exists only for auto-captions, not rotoscope.)

```bash
# From the video-editor folder:
pnpm dev             # starts the Next.js editor at http://localhost:3000
```

Rotoscope runs entirely in the browser — there is no separate service to start.
The menu "Rotoscope Subject…", the Window ▸ "Rotoscope Panel" item, and the
navbar "Rotoscope" button all open the in-editor `RotoscopePanel`, which drives
the MediaPipe Selfie Segmentation Web Worker directly.

Open the editor, click the **Rotoscope** button in the effect controls panel, pick a source video, choose a subject (or click on the first frame), confirm the first-frame mask, optionally refine with brushes / control points, and click **Apply to timeline**. The rotoscoped subject lands as a new track immediately above the source video and below the lowest text/caption track above it.

When a rotoscoped subject is on the timeline, the text tab in the effect controls panel exposes a **Send new text behind rotoscoped subject** toggle. Turn it on to make every new text clip auto-place on a track between the source video and the rotoscope subject, with a small **matte is incomplete** warning badge if the alpha mask quality stamp is below the clean threshold.

#### New engine surface

- Commands: `setRotoscopePanelOpen`, `setRotoscopePanelPosition`, `setTextBehindRotoscopeSubject`, `setClipRotoscopeFlags`.
- Selectors: `selectActiveRotoscopeSubject`, `selectRotoscopeSubjectTrack`, `selectRotoscopeSourceTrack`, `selectTrackAboveRotoscopeSubject`, `selectRotoscopePanelOpen`, `selectSendTextBehindRotoscopeSubject`.
- Clip fields: `isRotoscopeSubject`, `rotoscopeSourceTrackId`, `rotoscopeMatteSetId`, `rotoscopeMatteVersion`.
- Client: `src/features/editor/rotoscope/browser/` (MediaPipe Web Worker + IndexedDB matte store); renderer compositing in `src/features/editor/player/items/roto-subject.tsx`.

#### New Python endpoints (additive)

- `POST /api/job/{id}/first_frame_mask` - runs the configured pipeline on the first frame only and returns alpha + color preview URLs.
- `POST /api/job/{id}/refine` - applies user brush strokes (`mask_rle` `{mode, radius, strokes}`) and per-frame vertex overrides (`vertex_overrides` `{frame_idx: {vertex_id: [dx, dy]}}`) to the cached first-frame mask.

### Backend (Auto-Caption Engine)

> [!IMPORTANT]
> The Python backend runs separately on `http://localhost:8000`. It must be running for auto-captioning to work.

```bash
cd power-word-detection

# Windows — one-click start (installs deps, starts backend + frontend):
start.bat

# Or manual setup:
pip install -r requirements.txt
cp .env.template .env   # add your GROQ_API_KEY and FFMPEG_PATH
python -m uvicorn backend.main:app --reload --host 0.0.0.0 --port 8000
```

> [!TIP]
> **Backend URL:** `http://localhost:8000` — API docs available at `http://localhost:8000/docs`

---

## Project Structure

| Directory | Purpose |
|-----------|---------|
| **`power-word-detection/`** | Python backend root |
| `backend/main.py` | FastAPI app entry point |
| `backend/api/jobs.py` | Job CRUD endpoints |
| `backend/database.py` | SQLite database |
| `backend/progress.py` | WebSocket progress |
| `caption_engine/main.py` | Pipeline orchestrator |
| `caption_engine/audio.py` | FFmpeg audio extraction |
| `caption_engine/transcriber.py` | Groq Whisper transcription |
| `caption_engine/aligner.py` | WhisperX alignment |
| `caption_engine/llm_judge.py` | LLM refinement |
| `caption_engine/power_detector.py` | Power word detection |
| **`video-editor/`** | Next.js frontend root |
| `src/app/api/` | 14 Route Handlers |
| `src/app/edit/` | Editor pages |
| `src/features/editor/engine/` | Core state machine |
| `src/features/editor/player/` | Video playback |
| `src/features/editor/render/` | GPU pipeline + export + native export bridge |
| `src/features/editor/timeline/` | Multi-track UI |
| `src/features/editor/panels/` | Inspector panels |
| `src/features/editor/data/` | Effects, transitions, fonts |
| `src/features/editor/hooks/` | 19 React hooks |
| `src/features/editor/store/` | 9 UI state stores (custom React hooks on top of the Engine Store) |
| `src/features/editor/motion-presets/` | 18 motion presets |
| `src/features/editor/native-export/` | Native export feature flags |
| `src/features/editor/native-export-setup-modal.tsx` | Runtime setup instructions |
| `public/ffmpeg/` | WASM binaries |
| `tests/` | 6 test suites |
| **`native-export-runtime/`** | Rust sidecar for native MP4 export |
| `crates/runtime/` | WebSocket server, job orchestration, session management |
| `crates/evaluation/` | Clip evaluation, transition time model, effect params |
| `crates/renderer/` | Effect pipeline, compositing, blend modes |
| `crates/decoder/` | FFmpeg video decoding with EOF safety |
| `crates/encoder/` | H.264/AAC MP4 encoding |
| `crates/audio_mixer/` | Multi-track audio mixdown |
| `crates/types/` | Shared types and protocol messages |

> [!NOTE]
> **Three Services:** The project runs as three services — a Next.js frontend (port 3000), a Python FastAPI backend (port 8000), and an optional Rust sidecar (port 9876 WebSocket + 9877 HTTP) — communicating via REST API, WebSocket, and the native export bridge protocol.

### Key Editor Directories

| Directory | Purpose | File Count |
|-----------|---------|------------|
| `engine/` | Core state machine, command pattern, snap/trim/drag subsystems | 15 files |
| `player/` | Remotion-based video preview, animated text, transition system, renderer selection | 16+ files |
| `render/` | WebGL rendering pipeline, color grading, effect executor, GLSL shaders, preview cache | 22 files |
| `timeline/` | Multi-track timeline, playhead, ruler, clip rendering | 18 files |
| `panels/` | Effect controls, color workspace, video scopes, subtitle editor, motion graphic presets | 20 entries |
| `control-item/` | Property controls for transforms, effects, captions, keyframes | 14 entries |
| `data/` | Effect definitions, transition definitions, font data, templates, motion preset registry | 14 files |
| `hooks/` | Zoom, auto-caption, keyframe playback, tool behavior, drag, cached playhead advance | 19 hooks |
| `utils/` | Time math, media extraction, thumbnail cache, text measurement | 22 files |
| `store/` | Layout, keyframes, fonts, presets, crop, download state | 9 stores |
| `motion-presets/` | 18 Remotion motion graphic presets with Zod schemas + param editor | 80+ files |

---

## How It Works

> [!TIP]
> **Architecture Deep Dive:** Understand the Engine-First pattern, Rendering Pipeline, and GPU rendering backends — essential for contributing to the project.

### Engine-First Architecture

All project state lives in a single **Engine Store** — a hand-rolled pub/sub store (custom reducer + `dispatch()` + `subscribe()`, **not** Zustand/Redux). UI components never mutate state directly — they dispatch **Commands** (immutable operations) and read state through **Selectors** (memoized queries).

**Data flow:** `Component` → `Command Factory` → `EditorCommand` → `engineStore.dispatch` → `reducer` → `New State` → `Subscribers` → `useEngineSelector` → `shallowEqual` → `Re-render` or `Skip`

**State Structure:**
| Field | Contents |
|-------|----------|
| `sequences` | Sequence definitions |
| `tracks` | Track list and properties |
| `clips` | All clip data |
| `transitions` | Transition definitions |
| `keyframesByClip` | Per-clip keyframe data |
| `ui` | Selection, playhead, zoom |
| `globalGrading` | Global color grading |
| `uploads, folders, fonts` | Assets and metadata |

**Command Types:** `ADD_CLIP`, `MOVE_CLIP`, `TRIM_CLIP`, `SPLIT_CLIP`, `APPLY_EFFECT`, `UPDATE_EFFECT`, `SET_PLAYHEAD`, `SET_SELECTION`, `UNDO / REDO`, `beginBatch / endBatch`

### Rendering Pipeline

The rendering pipeline compiles engine state into a visual output through these stages:

| Stage | Component | Description |
|-------|-----------|-------------|
| 1 | **Render Graph** (`render-graph.ts`) | Compiles engine state into a dependency tree of render nodes |
| 2 | **Render Orchestrator** (`render-orchestrator.ts`) | Coordinates effect passes, transitions, and compositing |
| 3 | **Effect Executor** (`effect-executor.ts`) | Applies CSS/WebGL/Canvas2D effect chains per frame |
| 4 | **Transition Engine** (`transition-engine.ts`) | WebGL shader-based transition execution with ping-pong FBO |
| 5 | **Color Grading Pipeline** (`color-grading-pipeline.ts`) | Multi-pass GPU pipeline (linearization → correction → color wheels → curves → HSL → vignette → gamma) |
| 6 | **Frame Cache** (`frame-cache.ts`) | Caches rendered frames for smooth playback |

**Data flow:** Engine State → `compileRenderGraph` → CompositeGraph (RenderNode + EffectPass + TransitionPass) → Render Orchestrator → if active transition: `renderTransition` (WebGL2 shader compositing), else: `renderMediaNode` → if effects: `executeEffectChain` (WebGL/Canvas2D), else: direct canvas draw → HTMLCanvasElement → Player Display

### GPU Rendering

Effects execute through four backends, selected per-effect based on complexity:

| Backend | Use Cases | Performance |
|---------|-----------|-------------|
| **CSS** | blur, brightness, contrast, saturate, hue-rotate | Fast, always available |
| **WebGL2** | Lumetri Color, ASC CDL, Color Balance, Extract, Gaussian Blur | GPU-accelerated |
| **WebGPU** | Future AI effects | Next-gen GPU |
| **Canvas2D** | Legacy fallback | CPU-based |

### Timeline Rendering

Clips are positioned using `position: absolute` within a scrollable container. X-positions are calculated as `clip.display.from * pixelsPerMs` with sub-pixel rounding. The time ruler uses a canvas-based renderer that redraws based on `scrollLeft`. Track lanes, clip items, transitions, snap guidelines, and the playhead all share the same coordinate system.

---

## Menu Bar

> [!TIP]
> **Familiar Workflow:** Premiere Pro-style menu bar with standard keyboard shortcuts — feel right at home if you've used professional NLEs.

Premiere Pro-style menu bar at the top of the editor. All menus use standard keyboard shortcut conventions.

### File Menu

| Menu Item | Shortcut | Status |
|-----------|----------|--------|
| **New > Add Track...** | — | Opens Add Tracks modal |
| **Import...** | Ctrl+I | Opens file picker for media import |
| **Save** | Ctrl+S | Saves project to localStorage |
| Save As / Save a Copy / Save as Template | — | Placeholder |
| Open Project... | Ctrl+O | Placeholder |
| Export > Media/Captions/EDL/OMF/AAF | — | Placeholder |
| Link Media / Make Offline | — | Placeholder |

### Edit Menu

| Menu Item | Shortcut | Status |
|-----------|----------|--------|
| **Undo** | Ctrl+Z | Undo last action |
| **Redo** | Ctrl+Shift+Z | Redo last action |
| **Cut** | Ctrl+X | Splits clip at playhead |
| **Copy** | Ctrl+C | Copies clip to clipboard |
| **Paste** | Ctrl+V | Pastes from clipboard |
| **Clear** | Delete | Clears selection |
| **Duplicate** | Ctrl+Shift+/ | Clones selected clip |
| **Select All** | Ctrl+A | Selects all clips |
| **Deselect All** | Ctrl+Shift+A | Deselects all clips |
| **Mark In** | Shift+I | Sets work-area start |
| **Mark Out** | Shift+O | Sets work-area end |
| **Clear In and Out** | Shift+P | Clears both mark points |
| Find | Ctrl+F | Placeholder |
| Preferences | — | Placeholder |

### Clip Menu

| Menu Item | Shortcut | Status |
|-----------|----------|--------|
| **Rename...** | — | Prompts for new clip name |
| **Unlink** | Ctrl+Shift+L | Unlinks selected clips |
| **Link** | Ctrl+L | Links 2+ selected clips |
| **Speed/Duration...** | Ctrl+R | Opens speed dialog |
| **Enable** | — | Toggle clip enable/disable |
| **Label** | — | 14 color labels (see below) |
| **Rotoscope Subject...** | — | Opens rotoscope panel |
| **Add Track...** | — | Opens Add Tracks modal |
| **Restore Unrendered** | — | Restores original source |
| Nest... / Make Subclip | — | Placeholder |

#### Label Colors (15)

Aqua, Blue, Cyan, Green, Magenta, Merged (reserved pink), Olive, Orange, Purple, Red, Rose, Sky Blue, Tan, Yellow, None

### Window Menu

| Menu Item | Status |
|-----------|--------|
| **Workspace > Editing** | Switches to Edit workspace |
| **Workspace > Color** | Switches to Color workspace |
| **Source Monitor** | Toggle source monitor panel |
| **Project Panel** | Toggle project panel |
| **Preview** | Toggle preview panel |
| **Effect Controls** | Toggle effect controls panel |
| **Keyframe Panel** | Toggle keyframe panel |
| **Timeline** | Toggle timeline panel |
| **Video Scopes** | Toggle video scopes panel |
| **Rotoscope Panel** | Opens rotoscope panel |

### Sequence / Markers / Graphics & Titles / View / Help

These menus contain placeholder items for future implementation (Sequence Settings, Add Marker, New Text Layer, Zoom controls, Keyboard Shortcuts reference, etc.).

---

## Timeline Features

> [!NOTE]
> **Multi-Track Power:** Video, audio, text, caption, and overlay tracks with magnetic snapping, waveform visualization, and preview cache indicators.

| Component | Features |
|-----------|----------|
| **Timeline Architecture** | Track Headers, Ruler, Track Lanes, Playhead, Preview Cache Bar |
| **Track System** | Lock/Hide/Mute per track; Subtitle/Text/Video/Audio track types |
| **Clip Types** | Caption/Text, Video/Image, Color Matte/Adjustment, Audio/Music |
| **Snap Engine** | `magneticSnap` with collision + magnetic zone, hard lock + guidelines |
| **Operations** | Drag & Drop, Razor Tool, Ripple/Rolling Edit, Slip/Slide/Rate Stretch |
| **Cache Status** | Green = Baked, Yellow = Cached, Red = Not Cached |

- **Multi-track editing** — Video, audio, text, caption, and overlay tracks
- **Drag-and-drop** — Clip management with visual feedback and snap indicators
- **Track controls** — Lock, hide, mute per track; reorder tracks
- **Resizable tracks** — Drag to resize track heights (24px–72px)
- **Zoom & scroll** — Keyboard shortcuts and mouse wheel for precision
- **Snap engine** — Magnetic snapping to clip boundaries, playhead, markers, and sequence edges
- **Timeline markers** — 10 color options (beige, olive, orange, pink, light blue, purple, coral, gold, grey, salmon) with notes
- **Decibel meter** — Real-time audio level monitoring
- **Context menu** — Right-click operations on clips (cut, copy, paste, delete, enable/disable, link/unlink)
- **Playhead** — Frame-accurate current time indicator with drag support
- **Clip labels** — Text labels hidden when clips are too narrow, shown when wide enough (≥40px)
- **Transition bridges** — Visual transition indicators between clips with resize handles
- **Linked clips** — Clips sharing a link group move, enable, and delete together
- **Adjustment layers** — Apply effects to all tracks below via adjustment layer clips
- **Color mattes** — Solid-color background clips for backgrounds and overlays
- **Audio waveforms** — Waveform visualization on audio clips in the timeline
- **Preview cache bar** — Visual indicator of cached/baked segments on the timeline

---

## Timeline Header Toolbar

> [!TIP]
> **Quick Access:** Transport controls, editing buttons, mark in/out, and zoom — all in the timeline header for fast access.

The timeline header contains transport controls, editing buttons, and utility controls.

### Left Section — Editing Buttons

| Button | Icon | Function |
|--------|------|----------|
| **Clear All** | Trash | Clears all tracks and clips (with confirmation) |
| **Delete** | Trash | Deletes selected clips |
| **Split** | Scissors | Splits first selected clip at playhead |
| **Clone** | Copy | Duplicates first selected clip |

### Center Section — Transport Controls

| Button | Icon | Function |
|--------|------|----------|
| **Frame Back** | ChevronLeft | Step one frame backward |
| **Play/Pause** | Play/Pause | Toggle playback |
| **Frame Forward** | ChevronRight | Step one frame forward |

### Right Section — Mark In/Out & Zoom

| Button | Icon | Function |
|--------|------|----------|
| **Mark In** | `[` | Set work-area start at playhead (toggle) |
| **Mark Out** | `]` | Set work-area end at playhead (toggle) |
| **Zoom Slider** | Slider | Logarithmic zoom with +/- buttons |
| **Zoom Fit** | Crosshair | Fit entire timeline to view |

### Timecode Display

Shows `MM:SS:mmm | F:N` format — current time, total duration, and current frame number.

---

## Mark In / Mark Out (Work Area)

> [!TIP]
> **Workflow Hack:** Set Mark In (`I`) and Mark Out (`O`) to confine playback and export to a specific range — perfect for iterative editing.

Mark In and Mark Out define a work area range on the timeline. When both are set, playback and export are confined to this range.

### Setting Mark Points

| Action | How |
|--------|-----|
| **Set Mark In** | Click `[` button in header, or press `I` |
| **Set Mark Out** | Click `]` button in header, or press `O` |
| **Clear Mark In** | Press `I` when playhead is at current markIn (toggles off) |
| **Clear Mark Out** | Press `O` when playhead is at current markOut (toggles off) |
| **Clear Both** | Menu > Edit > Clear In and Out, or `Shift+P` |

### Behavior

- **Playback loop** — When both marks are set, playback loops from markOut back to markIn continuously
- **Snap to markIn** — If playhead is before markIn when pressing Play, it snaps to markIn first
- **Snap past markOut** — If playhead is past markOut when pressing Play, it resets to markIn
- **Frame stepping clamp** — Left/Right arrow keys clamp within the mark range (won't go below markIn or above markOut)
- **Persistence** — Mark positions persist across playback stops; they stay until explicitly cleared
- **Export range** — When exporting, only the marked range is exported (if marks are set)

### Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `I` | Set / toggle Mark In |
| `O` | Set / toggle Mark Out |
| `Shift+P` | Clear both Mark In and Mark Out |

---

## Editing Tools

> [!NOTE]
> **Professional NLE Tools:** Ripple Edit, Rolling Edit, Slip, Slide, and Rate Stretch — the same trim modes found in Premiere Pro and DaVinci Resolve.

| Tool | Shortcut | Function |
|------|----------|----------|
| **Select** | V | Standard selection/move tool |
| **Track Select Forward** | A | Select all clips forward on a track |
| **Ripple Edit** | B | Trim a clip edge and shift ALL downstream clips |
| **Rolling Edit** | N | Adjust the cut point between two adjacent clips |
| **Slip Tool** | Y | Move source in/out without changing timeline position |
| **Slide Tool** | U | Move clip on timeline, adjusting neighbors to fill gaps |
| **Rate Stretch** | R | Change clip speed by stretching duration (0.1x–10x) |
| **Razor** | C | Split clip at playhead position |
| **Pen** | P | Pen tool for custom shapes/masks |
| **Rectangle** | R | Draw rectangle shapes |
| **Hand** | H | Pan the timeline/canvas |
| **Text** | T | Add text clip at playhead position |

**Additional Shortcuts:** `Delete`/`Backspace` to delete selected clips, `Space` to play/pause, `←`/`→` for frame stepping.

---

## Track Types & Clip Types

> [!NOTE]
> **5 Track Types, 15 Clip Types:** From video and audio to text, captions, and adjustment layers — organize your project with precision.

### Track Types (5 types, 4 groups)

| Track Type | Group | Description |
|-----------|-------|-------------|
| **video** | video | Video clips, images, overlays, shapes |
| **audio** | audio | Audio clips, music, SFX |
| **text** | text | Text overlays, titles |
| **caption** | subtitle | Auto-generated or manual captions |
| **overlay** | video | Overlay elements on video tracks |

### Clip Types (16 types)

| Type | Description |
|------|-------------|
| **video** | Video clips (.mp4, .webm, etc.) |
| **audio** | Audio clips (.mp3, .wav, .ogg) |
| **image** | Static images (.jpg, .png, .svg, .gif, .webp) |
| **text** | Text overlays with rich styling |
| **caption** | Auto-generated or manual captions |
| **motion-graphic** | Remotion-powered animated presets with editable parameters |
| **shape** | Vector shapes (rectangles, etc.) |
| **overlay** | Overlay elements |
| **adjustment** | Adjustment layers — apply effects to all tracks below |
| **colormatte** | Solid-color background clips |
| **progressBar** | Animated progress bar |
| **progressFrame** | Progress frame indicator |
| **linealAudioBars** | Linear audio visualizer |
| **radialAudioBars** | Radial audio visualizer |
| **waveAudioBars** | Wave audio visualizer |
| **hillAudioBars** | Hill audio visualizer |
| **illustration** | SVG/illustration element |

### Supported Media Formats

| Format | Types |
|--------|-------|
| **Video** | MP4, WebM |
| **Audio** | MP3, WAV, OGG |
| **Images** | JPG, PNG, SVG, GIF, WebP |

---

## Video Effects (48 Effects)

> [!NOTE]
> **GPU-Accelerated:** 19 effect kinds are WebGL-capable for real-time GPU processing. Effects execute through CSS, WebGL2, WebGPU (future), and Canvas2D backends.

### Adjust (4 Effects)

| Effect | Kind | Controls | Backend |
|--------|------|----------|---------|
| **Extract** | `extract` | Black Input, White Input, Softness, Invert | WebGL |
| **Levels** | `levels` | Input Black/White, Gamma, Output Black/White | CSS |
| **Lighting Effects** | `lighting-effects` | Intensity, Ambient Light, Type (Spot/Directional/Omni), Color | CSS |
| **ProcAmp** | `procamp` | Brightness, Contrast, Saturation, Hue Rotate | CSS |

### Blur & Sharpen (6 Effects)

| Effect | Kind | Controls | Backend |
|--------|------|----------|---------|
| **Camera Blur** | `camera-blur` | Blur Percent | CSS |
| **Directional Blur** | `directional-blur` | Angle, Blur Length | WebGL |
| **Gaussian Blur** | `gaussian-blur` | Blurriness, Dimensions (Both/H/V), Repeat Edge Pixels | WebGL |
| **Sharpen** | `sharpen` | Amount | WebGL |
| **Unsharp Mask** | `unsharp-mask` | Amount, Radius, Threshold | CSS |
| **Reduce Interlace Flicker** | `reduce-interlace-flicker` | Softness | CSS |

### Channel (1 Effect)

| Effect | Kind | Controls | Backend |
|--------|------|----------|---------|
| **Invert** | `invert` | Invert Amount (%) | CSS |

### Color Correction (9 Effects)

| Effect | Kind | Controls | Backend |
|--------|------|----------|---------|
| **ASC CDL** | `asc-cdl` | Slope R/G/B, Offset R/G/B, Power R/G/B, Saturation | WebGL |
| **Brightness & Contrast** | `brightness-contrast` | Brightness, Contrast | WebGL |
| **Color Balance** | `color-balance` | Shadow/Midtone/Highlight R/G/B, Preserve Luminosity | WebGL |
| **Lumetri Color** | `lumetri-color` | See Lumetri section below | WebGL (GPU-first) |
| **Tint** | `tint` | Map Black To, Map White To, Amount | CSS |
| **Video Limiter** | `video-limiter` | Max Luma, Min Luma | CSS |
| **Brightness** | `brightness` | Brightness (%) | WebGL |
| **Contrast** | `contrast` | Contrast (%) | WebGL |
| **Saturation** | `saturation` | Saturation (%) | WebGL |

#### Lumetri Color (Professional 7-Module Suite)

| Module | Controls |
|--------|----------|
| **Mask** | Enable, Feather, Opacity, Expansion, Inverted |
| **Basic Correction** | Input LUT, Temperature, Tint, Saturation, Exposure, Contrast, Highlights, Shadows, Whites, Blacks |
| **Creative** | Look (Cinematic/Vintage/B&W/Vibrant/Muted/Film/Warm/Cool), Color Space, Intensity, Faded Film, Sharpen, Vibrance, Saturation, Shadow/Highlight Tint |
| **Curves** | RGB Curves, HSL Curves |
| **Color Wheels** | Shadows/Midtones/Highlights Amount + R/G/B, Comparison View, Face Detection |
| **HSL Secondary** | Hue/Sat/Luma Range, Denoise, Blur, Color Correction, Temperature, Tint, Contrast, Sharpen, Saturation |
| **Vignette** | Amount, Midpoint, Roundness, Feather, Highlights |

### Distort (8 Effects)

| Effect | Kind | Controls | Backend |
|--------|------|----------|---------|
| **Lens Distortion** | `lens-distortion` | Curvature, Vertical/Horizontal Offset | CSS |
| **Magnify** | `magnify` | Magnification, Center X/Y, Size | CSS |
| **Mirror** | `mirror` | Reflection Angle | CSS |
| **Offset** | `offset` | Shift Horizontal/Vertical | CSS |
| **Spherize** | `spherize` | Radius, Mode (Normal/Horizontal/Vertical) | CSS |
| **Turbulent Displace** | `turbulent-displace` | Amount, Size, Offset, Complexity, Evolution | CSS |
| **Twirl** | `twirl` | Angle, Radius, Center X/Y | CSS |
| **Wave Warp** | `wave-warp` | Wave Type (Sine/Square/Triangle/Noise), Height, Width, Direction, Speed, Phase | CSS |

### Film Impact Essential FX (7 Effects)

| Effect | Kind | Controls |
|--------|------|----------|
| **FI: Alpha FX** | `fi-alpha-fx` | Alpha, Softness |
| **FI: Blur FX** | `fi-blur-fx` | Blur Amount, Quality (Draft/Normal/High) |
| **FI: Vignette FX** | `fi-vignette-fx` | Amount, Midpoint, Roundness, Feather, Highlights |
| **FI: Mosaic FX** | `fi-mosaic-fx` | Block Width/Height, Sharp Colors |
| **FI: Rounded Crop FX** | `fi-rounded-crop-fx` | Corner Radius, Edge Feather |
| **FI: Stroke FX** | `fi-stroke-fx` | Stroke Size, Color, Opacity |
| **FI: Long Shadow FX** | `fi-long-shadow-fx` | Angle, Length, Shadow Color, Opacity |

### Film Impact Lights & Blurs FX (9 Effects)

| Effect | Kind | Controls |
|--------|------|----------|
| **FI: RGB Split FX** | `fi-rgb-split-fx` | Amount, Angle |
| **FI: Edge Glow FX** | `fi-edge-glow-fx` | Glow Radius, Color, Intensity |
| **FI: Echo Glow FX** | `fi-echo-glow-fx` | Layers, Glow Size, Color, Falloff |
| **FI: Bokeh Blur FX** | `fi-bokeh-blur-fx` | Amount, Shape (Circle/Hexagon/Star), Highlight Boost |
| **FI: Focus Blur FX** | `fi-focus-blur-fx` | Amount, Focus X/Y, Focus Size |
| **FI: Glint FX** | `fi-glint-fx` | Threshold, Glint Length, Rotation, Color |
| **FI: Light Leaks FX** | `fi-light-leaks-fx` | Intensity, Warmth, Style (Warm/Cool/Flare) |
| **FI: Volumetric Rays FX** | `fi-volumetric-rays-fx` | Intensity, Ray Length, Source X/Y, Ray Color |
| **FI: Wonder Glow FX** | `fi-wonder-glow-fx` | Glow Amount, Radius, Tint, Blend Mode (Screen/Add/Soft Light) |

### Film Impact Motion FX (1 Effect)

| Effect | Kind | Controls |
|--------|------|----------|
| **FI: Camera Shake FX** | `fi-camera-shake-fx` | Intensity, Speed, X/Y Amount, Rotation |

### Stylize (3 Effects)

| Effect | Kind | Controls |
|--------|------|----------|
| **Posterize** | `posterize` | Levels (2–64) |
| **Sepia** | `sepia` | Amount (%) |
| **Glow** | `glow` | Amount, Radius |

### GPU-Capable Effect Kinds

`lumetri-color`, `asc-cdl`, `brightness-contrast`, `brightness`, `contrast`, `saturation`, `hue-rotate`, `sepia`, `invert`, `gaussian-blur`, `camera-blur`, `directional-blur`, `reduce-interlace-flicker`, `unsharp-mask`, `color-balance`, `tint`, `extract`, `sharpen`

---

## Transitions (105 Transitions)

> [!NOTE]
> **WebGL Shaders:** Most transitions use real GLSL shaders for GPU-accelerated rendering — not just CSS fades. Over 3,630 lines of shader code power the transition system.

### Dissolve (7 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **Additive Dissolve** | `additive-dissolve` | 0.5s | Incoming pixels accumulate on top of outgoing (A + B*progress). Highlights bloom. |
| **Cross Dissolve** | `fade` | 0.5s | Classic opacity fade between two clips |
| **Dip to Black** | `dip-to-black` | 0.5s | Both clips fade through black |
| **Dip to White** | `dip-to-white` | 0.5s | Both clips fade through white |
| **Film Dissolve** | `film-dissolve` | 0.5s | Optical printer simulation with lifted blacks, compressed highlights, warm shift |
| **Morph Cut** | `morph-cut` | 0.5s | Smooths jump cuts by morphing similar frames |
| **Non-Additive Dissolve** | `non-additive-dissolve` | 0.5s | Maximum channel dissolve — keeps highest luminance pixel |

### Iris (4 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **Iris Box** | `iris-box` | 0.5s | Rectangular iris reveal from center |
| **Iris Cross** | `iris-cross` | 0.5s | Cross-shaped iris reveal |
| **Iris Diamond** | `iris-diamond` | 0.5s | Diamond-shaped iris reveal |
| **Iris Round** | `circle` | 0.5s | Circular iris reveal — classic projector look |

### Page Peel (2 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **Page Peel** | `page-peel` | 0.75s | Peels the clip back like a page to reveal the next |
| **Page Turn** | `page-turn` | 0.75s | Full page turn showing the underside |

### Slide (5 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **Band Slide** | `band-slide` | 0.5s | Multiple strips slide in opposite directions |
| **Center Split** | `center-split` | 0.5s | Clip splits from the center and slides out both ways |
| **Push** | `push` | 0.5s | New clip pushes old clip off the edge |
| **Slide** | `slide` | 0.5s | New clip slides over the old clip |
| **Whip** | `whip` | 0.3s | High-speed whip pan between clips |

### Wipe (16 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **Band Wipe** | `band-wipe` | 0.5s | Multiple horizontal or vertical bands wipe across |
| **Barn Doors** | `barn-doors` | 0.5s | Two panels open or close like barn doors |
| **Checker Wipe** | `checker-wipe` | 0.5s | Checkerboard grid wipe reveal |
| **CheckerBoard** | `checkerboard` | 0.5s | Checkerboard pattern transition |
| **Clock Wipe** | `clockWipe` | 0.5s | Radial sweep like a clock hand |
| **Inset** | `inset` | 0.5s | New clip appears in a small box that expands |
| **Paint Splatter** | `paint-splatter` | 0.75s | Organic paint-splatter reveal |
| **Pinwheel** | `pinwheel` | 0.5s | Spinning pinwheel sectors reveal the next clip |
| **Radial Wipe** | `radial-wipe` | 0.5s | Radial sweep wipe from any start angle |
| **Random Blocks** | `random-blocks` | 0.5s | Blocks randomly dissolve to reveal the next clip |
| **Random Wipe** | `random-wipe` | 0.5s | Random pixel or line wipe |
| **Spiral Boxes** | `spiral-boxes` | 0.75s | Boxes spiral inward to reveal the next clip |
| **Venetian Blinds** | `venetian-blinds` | 0.5s | Classic horizontal strip wipe like window blinds |
| **Wedge Wipe** | `wedge-wipe` | 0.5s | Wedge-shaped radial wipe with optional feathered edge |
| **Wipe** | `wipe` | 0.5s | Clean directional wipe |
| **Zig-Zag Blocks** | `zig-zag-blocks` | 0.5s | Alternating zig-zag block reveal |

### Zoom (1 Transition)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **Cross Zoom** | `cross-zoom` | 0.4s | Energetic zoom through the transition point |

### Film Impact Animation (9 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **FI: Block Motion** | `fi-block-motion` | 0.5s | Blocks animate across the cut point |
| **FI: Flip Motion** | `fi-flip-motion` | 0.5s | Clip flips over like a card |
| **FI: Fold Motion** | `fi-fold-motion` | 0.5s | Accordion fold between clips |
| **FI: Pop Motion** | `fi-pop-motion` | 0.5s | Scale pop impact transition |
| **FI: Pull Motion** | `fi-pull-motion` | 0.5s | Pulls the clip away from canvas |
| **FI: Spin Motion** | `fi-spin-motion` | 0.5s | Spinning enter/exit |
| **FI: Spring Motion** | `fi-spring-motion` | 0.5s | Springy overshoot motion |
| **FI: Travel Motion** | `fi-travel-motion` | 0.5s | Camera travel feel |
| **FI: Typewriter** | `fi-typewriter-impact` | 0.5s | Text typewriter reveal transition |

### Film Impact Distortions (9 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **FI: Earthquake** | `fi-earthquake` | 0.5s | Screen shake earthquake at cut |
| **FI: Flicker** | `fi-flicker` | 0.5s | Random exposure flicker through the cut |
| **FI: Glass** | `fi-glass` | 0.5s | Shattering glass distortion |
| **FI: Glitch 2.0** | `fi-glitch-2` | 0.5s | Advanced digital glitch corruption |
| **FI: Grunge** | `fi-grunge` | 0.5s | Organic worn/damaged film look |
| **FI: Kaleidoscope** | `fi-kaleidoscope` | 0.5s | Kaleidoscope mirror transition |
| **FI: Liquid Distortion** | `fi-liquid-distortion` | 0.5s | Fluid liquid wave between clips |
| **FI: TV Power** | `fi-tv-power` | 0.5s | CRT TV power on/off effect |
| **FI: VHS Damage** | `fi-vhs-damage` | 0.5s | VHS tape damage and dropout effect |

### Film Impact Essentials (16 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **FI: Blur Dissolve** | `fi-blur-dissolve` | 0.5s | Blur-into-dissolve transition |
| **FI: Blur to Color** | `fi-blur-to-color` | 0.5s | Blur out to a solid color, then in |
| **FI: Burn Alpha** | `fi-burn-alpha` | 0.5s | Alpha channel burns/dissolves away |
| **FI: Burn Chroma** | `fi-burn-chroma` | 0.5s | Chromatic burn through transition |
| **FI: Chaos** | `fi-chaos` | 0.5s | Random chaotic pixel scatter |
| **FI: Clock Wipe** | `fi-clock-wipe-impact` | 0.5s | Animated clock wipe with motion blur |
| **FI: Dissolve** | `fi-dissolve-impact` | 0.5s | Enhanced film dissolve |
| **FI: Flash** | `fi-flash-impact` | 0.5s | White/color flash at the cut point |
| **FI: Frame** | `fi-frame-impact` | 0.5s | Framed border transition |
| **FI: Linear Wipe** | `fi-linear-wipe-impact` | 0.5s | Precision linear wipe with feather |
| **FI: Luma Fade** | `fi-luma-fade` | 0.5s | Fade driven by luminance key |
| **FI: Mosaic** | `fi-mosaic-impact` | 0.5s | Pixelation builds and dissolves |
| **FI: Neon Wipe** | `fi-neon-wipe` | 0.5s | Glowing neon line wipe |
| **FI: Push** | `fi-push-impact` | 0.5s | Dynamic push with motion blur |
| **FI: Roll** | `fi-roll-impact` | 0.5s | Horizontal or vertical roll |
| **FI: Star Wipe** | `fi-star-wipe-impact` | 0.5s | Star-shaped wipe |
| **FI: Stretch** | `fi-stretch-impact` | 0.5s | Elastic stretch transition |

### Film Impact Lights & Blurs (11 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **FI: Chroma Leak** | `fi-chroma-leak` | 0.5s | RGB channel separation leak |
| **FI: Directional Blur** | `fi-directional-blur-impact` | 0.5s | Directional motion blur through cut |
| **FI: Flare** | `fi-flare-impact` | 0.5s | Lens flare burst at the cut |
| **FI: Glow** | `fi-glow-impact` | 0.5s | Soft glow bloom transition |
| **FI: Lens Blur** | `fi-lens-blur-impact` | 0.5s | Camera rack-focus blur through cut |
| **FI: Light Leak** | `fi-light-leak-impact` | 0.5s | Organic light leak in the transition |
| **FI: Light Sweep** | `fi-light-sweep` | 0.5s | Sweeping highlight wipe |
| **FI: Soft Wipe** | `fi-soft-wipe` | 0.5s | Feathered, glowing wipe |
| **FI: Solarize** | `fi-solarize` | 0.5s | Solarize inversion peak at cut |
| **FI: Stripe** | `fi-stripe` | 0.5s | Glowing stripe wipe |
| **FI: Zoom Blur** | `fi-zoom-blur` | 0.5s | Zoom into blur through cut |

### Film Impact Smart Tools (4 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **FI: Motion Camera** | `fi-motion-camera` | 0.75s | Simulates a real camera movement to join two clips |
| **FI: Motion Tween** | `fi-motion-tween` | 0.5s | Morphs between two clip positions/scales using tween curves |
| **FI: Shape Flow** | `fi-shape-flow` | 0.5s | Custom shape matte wipe between clips |
| **FI: Text Animator** | `fi-text-animator` | 0.75s | Animated text reveal as a transition bridge |

### Film Impact Transformers (12 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **FI: 3D Roll** | `fi-3d-roll` | 0.5s | 3D cylinder roll between clips |
| **FI: 3D Spin** | `fi-3d-spin` | 0.5s | 3D cube spin transition |
| **FI: Film Roll** | `fi-film-roll` | 0.5s | Classic film roll wind-on effect |
| **FI: Louver** | `fi-louver` | 0.5s | Venetian blind flip panels |
| **FI: Mirror** | `fi-mirror-impact` | 0.5s | Mirror reflection transition |
| **FI: Page Peel** | `fi-page-peel-impact` | 0.5s | Animated page peel with shadow |
| **FI: Panel Wipe** | `fi-panel-wipe` | 0.5s | Multi-panel wipe across the frame |
| **FI: Plateau Wipe** | `fi-plateau-wipe` | 0.5s | Plateau-shaped reveal wipe |
| **FI: Slice** | `fi-slice` | 0.5s | Slices clip into strips that slide apart |
| **FI: Split** | `fi-split-impact` | 0.5s | Splits the frame into sections |
| **FI: Stretch Wipe** | `fi-stretch-wipe` | 0.5s | Elastic stretch wipe transition |
| **FI: Wave** | `fi-wave-impact` | 0.5s | Wave distortion wipe |

### Immersive Video / VR (8 Transitions)

| Transition | Kind | Default Duration | Description |
|-----------|------|-----------------|-------------|
| **VR: Chroma Leaks** | `vr-chroma-leaks` | 0.75s | 360-degree chromatic leak transition |
| **VR: Gradient Wipe** | `vr-gradient-wipe` | 0.75s | Gradient wipe for 360-degree content |
| **VR: Iris Wipe** | `vr-iris-wipe` | 0.75s | Iris wipe adapted for 360-degree projection |
| **VR: Light Leaks** | `vr-light-leaks` | 0.75s | Light leak transition for 360-degree footage |
| **VR: Light Rays** | `vr-light-rays` | 0.75s | God rays burst between 360-degree clips |
| **VR: Mobius Zoom** | `vr-mobius-zoom` | 0.75s | Mobius strip zoom through 360-degree space |
| **VR: Random Blocks** | `vr-random-blocks` | 0.75s | Random block dissolve for 360-degree |
| **VR: Spherical Blur** | `vr-spherical-blur` | 0.75s | Spherical blur transition for VR |

### Transition Rendering

- **CSS blending** for simple transitions (opacity, clip-path, transform)
- **WebGL GLSL shaders** for advanced transitions (106 registered shader kinds across 13 families, 3600+ lines of GLSL — canonical registry in `render/transition-shaders.ts`)
- **WebGL Transition Compositor** — real-time GPU compositing with ping-pong FBO rendering
- **Alignment modes:** center, start, end
- **Easing options:** linear, ease-in, ease-out, ease-in-out, spring, ease-in-out-cubic

---

## Text & Captions System

> [!TIP]
> **Per-Word Control:** Every caption word can be individually customized with its own color, size, weight, style, background, and effects — a level of control found in professional subtitle editors.

### Text Properties Panel

Dedicated **Text** tab in the right sidebar with shared styling sections:
- **Format** — Alignment (Left/Center/Right), text case (Uppercase/Lowercase/Capitalize), Bold/Italic/Underline/Strikethrough
- **Colors** — Fill color with OK/Cancel, gradient toggle, per-word color support
- **Effects** — Shadow, Glow, Stroke, Outline with OK/Cancel and layered configuration
- **Background** — Fill type dropdown (Solid/Gradient/Glass), border radius, padding, blur
- Text content editing with rich text support
- Font family picker with search, categories, favorites, recently used
- Font weight (100–900), size (1–1000px)
- Transform controls (position, scale, rotation) with keyframes
- Animation presets (In/Loop/Out) with 42+ options

### Per-Word Editing

Every caption word can be individually customized:
- **Color** — Each word can have its own fill color
- **Size** — Per-word font size override
- **Weight** — Per-word font weight (bold, light, etc.)
- **Style** — Per-word italic/normal
- **Decoration** — Per-word underline/strikethrough
- **Spacing** — Per-word letter spacing and word spacing
- **Transform** — Per-word text case (uppercase, lowercase, etc.)
- **Alignment** — Per-word alignment (left, center, right)
- **Gradient** — Per-word gradient fills with Color A/B and angle
- **Background** — Per-word solid, gradient, or glass backgrounds
- **Effects** — Per-word shadow, glow, stroke, outline
- **Transform** — Per-word position (X/Y), scale, rotation

### Per-Word Background Types

| Type | Description |
|------|-------------|
| **Solid** | Single color with opacity |
| **Gradient** | Linear or radial with Color A, Color B, angle control |
| **Glass** | Backdrop blur with semi-transparent fill |

### Effects Section (Layered Format)

Each effect type supports multiple layers with independent properties:
- **Shadow** — X offset, Y offset, blur radius, color, opacity
- **Glow** — Color, blur radius, intensity, spread
- **Stroke** — Color, width, opacity
- **Outline** — Color, width, opacity

---

## Font Library (100+ Fonts)

> [!NOTE]
> **12 Categories:** From Instagram Native to Graffiti, Horror, Racing, and Bengali/Indic scripts — fonts are organized by style for quick discovery.

### Font Categories

| Category | Count | Sample Fonts |
|----------|-------|-------------|
| **Instagram Native** | 19 | Classic, Modern, Signature, Editor, Poster, Bubble, Deco, Speeds, Typewriter, Strong, Meme, Elegant |
| **Sans Serif** | 20 | Inter, Helvetica, Arial, Roboto, Montserrat, Poppins, Manrope, Sora, DM Sans, Open Sans, Lato, Avenir |
| **Serif** | 14 | Playfair Display, Cormorant Garamond, Garamond, Baskerville, Georgia, Merriweather, EB Garamond |
| **Script** | 16 | Pacifico, Lobster, Great Vibes, Allura, Dancing Script, Sophia, Serena |
| **Handwritten** | 7 | Kalam, Caveat, Pangolin, Romanesco, Barrio |
| **Display** | 12 | Anton, Archivo Black, Luckiest Guy, Bangers, Climate Crisis, Limelight, Bebas Neue |
| **Bengali/Indic** | 7 | Aneek Bangla, Mukta, Labonia, Pragati, Rajnani, Hind Celebrity, Amita |
| **Graffiti** | 7 | Road Rage, Atomic Marker, Drip Drop, Ink Toner, Hood, Cactus Jack |
| **Horror** | 6 | Halloween, Psycho, Psychotic, Goblin Tia, Ruby Dirt, Savage Sword |
| **Racing** | 5 | Racing Sans One, Speeds, Offside, Oswald Black, League Spartan Black |
| **Monospace** | 11 | Typewriter, CodeMono, JetBrains Mono, Fira Code, IBM Plex Mono, Press Start 2P |
| **Luxury** | 2 | Bordeni Moda, Luster TM |

> [!TIP]
> **Code-level registry** (`data/font-definitions.ts`): the live catalog defines **~125 font families across 12 `familyType` groups** — sans-serif 21 · Instagram-native 19 · script 15 · serif 14 · mono 11 · display 11 · handwritten 7 · graffiti 7 · bengali/indic 7 · horror 6 · racing 5 · luxury 2. Each family declares `weights[]`, `italic`, `languageSupport[]`, `tags[]`, `source` (`google`/`local`/`unavailable`) and a direct Google Fonts `url`. Variable-weight families (Inter, Manrope, Roboto, JetBrains Mono, Karla, …) are bundled locally via `@fontsource-variable/*` (`font-imports.ts`), and matching/loading happens through `utils/fonts.ts` `loadFonts()` + `use-font-library.ts`.

### Font Features
- **Favorites** — Mark fonts as favorites with star icon
- **Recently Used** — Auto-tracks last 20 used fonts
- **Search** — Real-time font name filtering
- **Category Filter** — Filter by font category
- **Thumbnail Preview** — Visual font preview thumbnails
- **Google Fonts Integration** — Direct URLs for web fonts

---

## Text Styling Controls

> [!TIP]
> **Layered Effects:** Shadow, Glow, Stroke, and Outline support multiple layers with independent properties — create complex visual effects.

| Control | Description | OK/Cancel |
|---------|-------------|-----------|
| **Fill Color** | Text fill color with picker | Yes |
| **Stroke** | Text outline/border with layered config | Yes |
| **Shadow** | Drop shadow with layered config (X, Y, Blur, Color, Opacity) | Yes |
| **Glow** | Neon glow effect with layered config | Yes |
| **Outline** | Text outline with layered config | Yes |
| **Background** | Fill type (Solid/Gradient/Glass), border radius, padding, blur | Yes |
| **Opacity** | Text transparency (0–100%) | — |
| **Per-Word Color** | Individual word color override | — |
| **Per-Word Background** | Per-word Solid, Gradient, or Glass fill | — |
| **Per-Word Effects** | Per-word shadow, glow, stroke, outline | — |

---

## Text Formatting

> [!NOTE]
> **Complete Control:** Font family, weight, size, alignment, transform, line height, letter spacing, word spacing, and format — all adjustable with sliders and inputs.

| Control | Options |
|---------|---------|
| **Font Family** | 100+ fonts across 12 categories |
| **Font Weight** | 100, 200, 300, 400, 500, 600, 700, 800, 900 |
| **Font Size** | 1–1000px with increment/decrement |
| **Text Align** | Left, Center, Right, Justify |
| **Text Transform** | None, Uppercase, Lowercase, Capitalize |
| **Line Height** | 0.5–3.0 (slider + input) |
| **Letter Spacing** | -5 to 20px (slider + input) |
| **Word Spacing** | -5 to 20px (slider + input) |
| **Format** | Bold, Italic, Underline, Strikethrough |

### Quick Style Presets

| Preset | Font | Size | Color | Notes |
|--------|------|------|-------|-------|
| **Title** | Inter | 120px | #ffffff | Bold |
| **Heading** | Montserrat | 96px | #ffffff | 700 weight |
| **Subtitle** | Inter | 60px | #aaaaaa | 500 weight |
| **Body** | Inter | 48px | #ffffff | Regular |
| **Impact** | Anton | 120px | #ffffff | Uppercase |
| **Elegant** | Playfair Display | 96px | #ffffff | — |
| **Neon** | Montserrat | 80px | #00ffff | Cyan stroke |
| **Caption** | Inter | 36px | #000000 | Yellow bg, bold |
| **Callout** | Bebas Neue | 100px | #ffffff | Red stroke |

---

## Caption Settings

> [!TIP]
> **Customizable Layout:** Control lines per caption, words per line, animation object (Page/Line/Word), and animation type (None/Fade/Scale/Slide).

| Setting | Options | Description |
|---------|---------|-------------|
| **Lines Per Caption** | 1, 2, 3, 4, 5 | Lines shown per caption page |
| **Words Per Line** | Auto, 1, 2 | Words per line |
| **Show Object** | Page, Line, Word | What to animate |
| **Animation** | None, Fade, Scale, Slide | Caption animation type |

---

## Auto Caption System

> [!IMPORTANT]
> **AI-Powered:** 15-step WhisperX pipeline with LLM refinement, power word detection, and word-level alignment. Supports English, Hindi, and Hinglish.

**Flow:** User Uploads Video → Auto Caption Modal (Language + Power Level) → POST /api/jobs → FastAPI Job Creator → SQLite Job Record → Spawn Background Thread → 15-Step Pipeline (Audio Extraction → Quality + Chunking → Whisper Transcription → LLM Refinement → Alignment + Validation → Power Word Detection) → SRT + VTT Generation → WebSocket Progress → Frontend Results (Caption Lines + Power Word Highlighting)

### Backend (FastAPI + Python)

| Component | Description |
|-----------|-------------|
| **Caption Engine** | 15-step AI pipeline for transcription and word detection |
| **Power Word Detector** | Identifies and flags power/emphasis words with Light/Medium/Aggressive intensity |
| **Language Support** | English, Hindi, Hinglish (Hindi-English transliteration) |
| **Word Grouping** | Configurable words per sentence (1–8) |
| **Alignment** | WhisperX-based word-level alignment with drift clamping |

### Pipeline Steps

1. Audio extraction and quality estimation
2. Profile-aware chunking (strict/normal modes)
3. Whisper transcription with retry logic
4. Chunk-level language detection
5. Filler word removal
6. LLM contextual refinement
7. Hallucination guard (word-count-diff check)
8. Dual scoring (semantic + keyword)
9. Confidence threshold determination
10. Order-safe parallel merge
11. Sentence splitting
12. Word-level alignment (WhisperX)
13. Alignment drift clamping
14. Alignment validation
15. Power word detection

### Frontend Integration

| Feature | Description |
|---------|-------------|
| **Auto Caption Button** | Timeline header button opens config modal |
| **Language Selector** | English, Hindi, Hinglish toggle buttons |
| **Words Per Sentence** | Slider (1–8) controls caption line length |
| **Power Level** | Light (1), Medium (2), Aggressive (3) intensity |
| **Loading Screen** | Progress bar with status text during generation |
| **Backend API** | POST /api/jobs → poll GET /api/jobs/{id} → fetch segments |

---

## Subtitle Panel

> [!NOTE]
> **Three-Tab Editor:** Full caption editing with Edit, Animations, and Presets tabs — access via right sidebar > Subtitle tab.

Three-tab subtitle editor for captions. Access via right sidebar > Subtitle tab.

### Tab Components

| Tab | Component | Description |
|-----|-----------|-------------|
| **Edit** | SubtitleEdit | Full caption editing with sections: Text, Format, Colors, Background, Effects, Transform, Spacing, Layout + Caption Preview |
| **Animations** | SubtitleAnimation | Browse and apply In/Loop/Out animation presets for captions |
| **Presets** | PresetCaption | 30 caption style presets across 8 categories |

### Edit Tab Sections

| Section | Controls |
|---------|----------|
| **Text** | Caption text content editing with per-word selection |
| **Format** | Font family, size, weight, alignment, transform, line height, letter/word spacing |
| **Colors** | Fill color with OK/Cancel, per-word color, gradient support |
| **Background** | Fill type (Solid/Gradient/Glass), border radius, padding, opacity, reset button |
| **Effects** | Stroke, shadow, glow, outline — layered format with per-word support |
| **Transform** | 2D position (X/Y), scale, rotation, opacity, flip |
| **Spacing** | Line height, letter spacing, word spacing |
| **Layout** | Text alignment and layout options |

### Multi-Clip Editing

When multiple caption clips are selected, changes apply to all selected clips simultaneously.

### Selection Levels

- **Caption-level** — Click caption to select entire caption
- **Line-level** — Click a line to select that line
- **Word-level** — Click a word to select and edit individually
- **Multi-word** — Shift+click to select a range of words

### Caption Presets (30 Presets)

| Category | Presets | Style |
|----------|---------|-------|
| **Neon** | Kalakar Glow, Kalakar, Deep Glow, Kalakar Word | Glowing neon effects with power word highlight |
| **Bold** | Kalakar Shadow, Hormozi Style, Double Trouble, Devin Jatho, Black Punch, Tabahi, Seedha Saadha, Ziada, Mota | Heavy weight, uppercase, strong shadows/strokes |
| **Minimal** | Ali Abdaal, Clean Motion, Clean Glow Style, Kalakar Clean, Search Bar, Dull | Clean, simple, readable styles |
| **Viral** | Bubble Style, Editing Skool, Mr Beast Style 1/2, Highlighted Word, Top Up, Zero Gravity | Attention-grabbing, punchy styles |
| **Cinematic** | Thora Cinematic, Delhi | Spaced-out, atmospheric styles |
| **Creator** | Iman Gadzhi | Creator-focused clean style |
| **Retro** | Pixelated Word | Pixel/retro aesthetic |
| **Glass** | Liquid Glass | Frosted glass background effect |

All presets include proper `fontSize` values (64–100px) optimized for readability on 1920x1080 canvas.

---

## Caption Colors

> [!NOTE]
> **Per-Word Control:** Each word can have its own independent fill color — perfect for emphasizing power words or creating dynamic visual effects.

| Color | Description |
|-------|-------------|
| **Fill** | Main text color with real-time picker and OK/Cancel |
| **Active** | Highlight color for current word being spoken |
| **Appeared** | Default color for already-spoken words |
| **Emphasize** | Color for keyword emphasis |
| **Per-Word Override** | Each word can have its own independent fill color |

### Color Picker Features

- **Real-time preview** — Colors apply instantly while picking
- **OK/Cancel buttons** — Changes confirm on OK, revert on Cancel
- **Hex input** — Direct hex color entry
- **HSL/RGB sliders** — Fine-tune color values
- **Opacity control** — Adjust transparency per color

---

## Caption Presets (30 Presets)

> [!TIP]
> **One-Click Style:** Apply complete style packages including typography, colors, effects, backgrounds, and animations to all selected caption clips.

### How Presets Work

Presets apply a complete style package to all selected caption clips:
- Typography (font family, weight, size, transform, spacing)
- Colors (text, highlight, muted, background)
- Effects (shadow, glow, stroke — converted to layered format)
- Box background (solid color with opacity, border radius, padding)
- Animation (entry type, duration, per-word stagger)
- Word behavior (plain, keyword highlight, bubble, stacked, glass, etc.)
- All per-word overrides are cleared on preset application

### Preset Categories

| Category | Count | Description |
|----------|-------|-------------|
| **Neon** | 4 | Glowing neon effects with power word highlight |
| **Bold** | 9 | Heavy weight, uppercase, strong shadows/strokes |
| **Minimal** | 6 | Clean, simple, readable styles |
| **Viral** | 7 | Attention-grabbing, punchy styles |
| **Cinematic** | 2 | Spaced-out, atmospheric styles |
| **Creator** | 1 | Creator-focused clean style |
| **Retro** | 1 | Pixel/retro aesthetic |
| **Glass** | 1 | Frosted glass background effect |

---

## Animations System (42+ Animations)

> [!TIP]
> **Three-Phase Control:** Animations are organized into In (entrance), Loop (continuous), and Out (exit) phases — mix and match for dynamic text effects.

**Three-Phase Animation System:** Text/Caption Clip → In Animations (17 entrance presets: Fade/Scale/Rotate/Slide/Flip/Shake/TypeWriter/Drop) + Loop Animations (13 continuous presets: Pulse/Heartbeat/Spin/Glitch/Wave/Shake/Vintage/FontChange) + Out Animations (17+ exit presets: Fade/Scale/Rotate/Slide/Shake/Themed Exits)

**Animatable Properties:** opacity → Fade effects, translateX/Y → Slide/Drop, rotate/rotateY → Rotate/Flip/3D, scale → Pulse/Scale, charReveal → Type Writer, wave/glitch → Sound Wave/Glitch

### In Animations (Entrance — 17 presets)

| Animation | Property | Description |
|-----------|----------|-------------|
| **Fade In** | opacity | Fade from 0 to 1 |
| **Scale In** | scale | Scale from 0 to 1 |
| **Slide In Right** | translateX | Slide from left |
| **Slide In Left** | translateX | Slide from right |
| **Slide In Top** | translateY | Slide from bottom |
| **Slide In Bottom** | translateY | Slide from top |
| **Rotate In** | rotate | Rotate 360° |
| **Flip In** | rotateY | Flip from -90° to 0° |
| **Shake Horizontal In** | translateX | Elastic horizontal shake |
| **Shake Vertical In** | translateY | Elastic vertical shake |
| **Type Writer In** | charReveal | Character-by-character reveal |
| **Animated Text In** | textReveal | Word-by-word reveal |
| **Decompress In** | scale | Decompress animation |
| **Drop In** | translateY | Drop from above |
| **Count Down In** | countdown | Countdown animation |
| **Sound Wave In** | wave | Sound wave effect |
| **Background In** | background | Background animation |

### Loop Animations (Continuous — 13 presets)

| Animation | Property | Description |
|-----------|----------|-------------|
| **Pulse Loop** | scale | Pulsing scale effect |
| **Glitch Loop** | glitch | Glitch distortion |
| **Heartbeat Loop** | scale | Heartbeat rhythm |
| **Spin Loop** | rotate | Continuous rotation |
| **Wave Loop** | wave | Wave motion |
| **Rotate 3D Loop** | rotateY | 3D rotation |
| **Shake Text Loop** | shake | Text shaking |
| **Shaky Letters Loop** | perLetter | Individual letter shake |
| **Vintage Loop** | vintage | Vintage film effect |
| **Font Change Loop** | fontFamily | Cycling through fonts |
| **Vogue Loop** | vogue | Vogue-style animation |
| **Dragon Fly Loop** | dragonFly | Dragon fly motion |
| **Billboard Loop** | billboard | Billboard-style |

### Out Animations (Exit — 17+ presets)

| Animation | Property | Description |
|-----------|----------|-------------|
| **Fade Out** | opacity | Fade from 1 to 0 |
| **Scale Out** | scale | Scale from 1 to 0 |
| **Slide Out Right** | translateX | Exit to left |
| **Slide Out Left** | translateX | Exit to right |
| **Slide Out Top** | translateY | Exit upward |
| **Slide Out Bottom** | translateY | Exit downward |
| **Shake Horizontal Out** | translateX | Elastic exit |
| **Shake Vertical Out** | translateY | Elastic exit |
| **Type Writer Out** | charReveal | Character-by-character hide |
| **Animated Text Out** | textReveal | Word-by-word hide |
| **Decompress Out** | scale | Decompress exit |
| **Drop Out** | translateY | Drop below |
| **Sunny Mornings Out** | custom | Themed exit |
| **Domino Dreams Out** | custom | Themed exit |
| **Great Thinkers Out** | custom | Themed exit |
| **Beautiful Questions Out** | custom | Themed exit |
| **Made With Love Out** | custom | Themed exit |
| **Reality Is Broken Out** | custom | Themed exit |
| **Background Out** | background | Background exit |

---

## Keyframe Animation System (Canonical)

> [!TIP]
> **One Engine, Every Property:** A single canonical keyframe engine drives preview, browser export, and native Rust export from one evaluated state — transform, opacity, crop, volume, speed, and **every animatable parameter of every effect**, including nested Lumetri paths.

### Design Principle

```
                CANONICAL KEYFRAME ENGINE
                       │ evaluate(time)
                       ▼
          Evaluated Property State (per clip)
           │            │              │
       Transform      Effects        Audio/Crop
           │            │              │
         Preview      Preview        Preview
           └────────────┴──────────────┘
                     Canonical Frame
                      │            │
               Browser Export   Native Export
```

There are **no separate animation semantics** for preview, browser export, and native export — all three consume the same evaluated result.

### Property Registry (`engine/property-registry.ts`)

Every animatable property has a stable, serializable, deterministic string id ("property path"). The engine never hard-codes individual effects — effects declare animatable controls via `EffectControl.animatable` in `data/video-effects.ts`, and the registry derives definitions automatically (with completeness tests).

**Built-in clip properties** (ids frozen for project compatibility):

| Group | Properties |
|-------|-----------|
| Motion | `positionX`, `positionY`, `scale`, `scaleX`, `scaleY`, `rotation`, `anchorX`, `anchorY` |
| Compositing | `opacity` |
| Audio | `volume` |
| Quick Adjustments | `blur`, `brightness`, `contrast`, `saturation` |
| Crop | `cropLeft`, `cropRight`, `cropTop`, `cropBottom` |
| Speed | `timeRemap` |

**Effect parameter paths:** `effect.{effectInstanceId}.{paramPath}` — `{paramPath}` may itself be dotted (e.g. Lumetri's `basicCorrection.whiteBalance.temperature`). This matches the export canonicalization prefix consumed by the native runtime (`snapshot-canonicalize.ts` ↔ `crates/evaluation/effect_eval.rs`).

**Value types & discrete policy:**

| Control Type | Value Type | Interpolation |
|-------------|-----------|---------------|
| range slider | number | interpolated |
| color picker | color | interpolated in sRGB by the evaluator |
| toggle | boolean | **discrete — hold only** |
| select/dropdown | enum | **discrete — hold only** |

Unknown/hand-authored tracks fall back to a permissive numeric definition so evaluation never crashes.

### Keyframe Store (`store/use-keyframe-store.ts`)

A version-based pub/sub store (outside React re-render churn) that syncs to the Engine Store for undo/persistence:

| Capability | Behavior |
|-----------|----------|
| **Hydration** | `hydrateFromProject()` re-syncs on load, undo, and redo via engine subscription |
| **Undo batching** | `beginKeyframeEdit()` / `endKeyframeEdit(description)` — a whole drag = one history entry |
| **Clipboard** | Copy/paste keyframes with `domainsCompatible()` check (won't paste audio keys onto a color track) |
| **Discovery** | `getAnimatedPropertiesForClip()` returns every animated property grouped into `motion / crop / audio / adjustments / effects / other` |
| **Sampling** | Sorted-check + binary search — no per-frame sort; direct (non-hook) accessors for RAF/render use |

### Clip-Local Time (`engine/clip-time.ts`)

All stopwatches and sampling operate on **clip-local milliseconds** (`getClipLocalTimeMs`) derived from the timeline playhead minus the clip's `display.from`. `Date.now()` is eliminated from every timing path. During playback the RAF driver reads the player's actual frame (`getCurrentFrame()/fps`); when paused it uses the logical playhead so edits appear in the very next frame without scrub jitter.

### Runtime Sampling Pipeline (how a frame gets its values)

```
RAF driver (hooks/use-keyframe-playback.ts)  — runs once per animation frame
    │  resamples only when time moved OR keyframe data changed (dirty-check)
    ├─ transform tracks ──► Transform patch {x,y,scaleX/Y,rotate,opacity,...}
    │                        ► TransformOverrideContext (ref map, no re-render)
    ├─ effect.* tracks ───► EffectRuntimeParams {effectId: {param: value}}
    │                        ► EffectParamOverrideProvider (ref + version bump)
    └─ player items (video/image) read overrides at render time via
       mergeEffectParams() — animated params override static params,
       identity-preserving for both GPU uniforms and the CSS filter path
```

Non-transform, non-effect built-ins (**volume**, the four quick adjustments, **crop edges**) are sampled at render time by `sampleRuntimeClipValues()` (`player/sample-clip-values.ts`) — same evaluated state, three consumers (transforms, effect params, runtime clip values). Returns null fast when the clip has no relevant tracks so non-animated clips keep their memoized paths untouched.

### Interpolation Math (`engine/keyframe-engine.ts`)

- **Types:** `linear`, `bezier` (cubic), `hold`, plus CSS-style presets `ease-in` (0.42,0,1,1), `ease-out` (0,0,0.58,1), `ease-in-out` (0.42,0,0.58,1)
- **Per-segment interpolation:** the *outgoing* keyframe's type wins for its segment
- **Bezier solving:** 8-iteration Newton–Raphson `solveCurveX` on the cubic
- **Edge behavior:** holds first value before the first keyframe and last value after the last
- **Duplicate timestamps:** deterministic last-wins rule
- **Color interpolation:** per-channel sRGB lerp between hex colors
- **Editable bezier handles:** `{in:[dx,dy], out:[dx,dy]}` preserved through editor → snapshot → protocol (Rust serde)

### Time Remapping

Speed curves (`timeRemap`) are converted to source time via **trapezoidal numerical integration** (`computeSourceTimeAtFrame`), or pre-computed into a **Source Time LUT** (`buildSourceTimeLUT` — `Float64Array`) for O(1) per-frame sampling during playback and export.

### Editing UI

| Surface | File | Features |
|---------|------|----------|
| **Dynamic Keyframe Panel** | `panels/keyframe-panel.tsx` | Data-driven property discovery with group headers (Motion/Crop/Audio/Adjustments/Effects), auto-generated lanes, time ruler with seek, per-property rows |
| **Property Row** | (same) | Stopwatch click = add keyframe at playhead; double-click = remove; ◀/▶ navigate prev/next keyframe; **Premiere-style write-through** — editing an animated property writes/updates a keyframe at the playhead |
| **Graph Editor** | `panels/components/keyframe-graph-editor.tsx` | Value-vs-time curve with **draggable keyframes and bezier handles**, per-property editor |
| **Graph Strip** | `panels/components/keyframe-graph-strip.tsx` | Compact curve visualization strip |
| **Timeline Lane** | `panels/components/keyframe-timeline-lane.tsx` | Diamond markers on the timeline with drag-to-move |
| **Effect Controls integration** | `panels/components/effect-keyframe-control.tsx` | Generic per-parameter stopwatch on **every animatable effect control** (derived from the registry — no per-effect code); keeps sliders synchronized across all panels during scrub |
| **Selection** | `store/use-keyframe-selection.ts` | Multi-select keyframes across lanes + `requestKeyframePanelFocus()` cross-panel focus requests |

### Clip Operation Semantics

| Operation | Keyframe Behavior |
|-----------|-------------------|
| **Split** | Track partitioned at cut; right half timeshifted to new clip-local origin |
| **Clone** | Full deep copy with fresh keyframe ids (both clone paths) |
| **Trim / Move** | Clip-local timestamps preserved unchanged |
| **Disable animation** | Tracks removed; static (non-animated) value left untouched |
| **Save/reload** | Round-trip incl. bezier handles (tested) |

### Export & Native Parity

Export snapshots pass through `snapshot-canonicalize.ts`: `effect.*` property paths are passed through verbatim (matching the native runtime's `crates/evaluation/effect_eval.rs` consumer), crop details canonicalized against snapshot dimensions. Bezier handles survive the full chain editor → browser snapshot → wire protocol (serde) → native evaluator. Current capability status per property/backend lives in `Issues/keyframe_property_matrix.md`.

### Test Coverage

Seven dedicated suites under `video-editor/tests/`: `keyframe-evaluator.test.ts` (interpolation/discrete/color math), `keyframe-property-registry.test.ts` (registry completeness vs effect catalogue), `keyframe-discovery.test.ts` (panel discovery/grouping), `keyframe-editing.test.ts` (add/move/copy/paste/undo batching), `keyframe-clip-ops.test.ts` (split/clone/trim semantics), `keyframe-canonicalize-effects.test.ts` (export passthrough), plus golden harness coverage.

---

## Mask System

> [!NOTE]
> **Flexible Masking:** Oval, Rectangle, and Custom (pen tool) masks with Bezier handles — per-clip opacity masks and effect-specific masks for color correction.

- **Mask types:** Oval, Rectangle, Custom (pen tool)
- **Mask shapes:** Circle, ellipse, rect, polygon
- **Mask properties:** Feather, opacity, expansion, inverted
- **Custom mask points** with Bezier handles (handleIn, handleOut)
- **Per-clip masks** (opacity masks via details.masks)
- **ASC CDL masks** (effect-specific masks for color correction)
- **Mask drawing mode** with context provider

---

## Color Grading (DaVinci Resolve-Style)

> [!TIP]
> **Professional Grade:** Full Lumetri Color suite with 7 modules — the same color grading tools found in DaVinci Resolve, running entirely in the browser via WebGL2.

**Lumetri 7-Module Pipeline:** Video Frame → 1. Linearization → 2. Basic Correction → 3. Color Wheels → 4. Curves → 5. HSL Secondary → 6. Vignette → 7. Gamma Encoding → Graded Output

**Basic Correction Controls:** Exposure/Contrast, Temp/Tint/Saturation, Highlights/Shadows/Whites/Blacks

**WebGL Rendering:** Float Texture RGBA16F → Multi-Pass Shader → Ping-Pong FBO

### Color Workspace

Dedicated 5-zone layout when workspace === "color":

| Zone | Description |
|------|-------------|
| **Tool Rail** | Primary, Wheels, Curves, HSL, Qualifier, LUT, ASC CDL, Limiter, Vignette icons |
| **Preview Surface** | Main video preview for color grading |
| **Viewer Bar** | Compare modes: Grade, Split, Wipe |
| **Inspector** | Right-side property inspector with drawer system |
| **Node Graph** | Visual node graph for color pipeline |
| **Layer/Grade Stack** | Layer and grade management |
| **Scopes Grid** | Waveform, RGB Parade, Vectorscope, Histogram |
| **Transport** | Playback controls within color workspace |
| **Mini Timeline** | Filmstrip-style clip timeline with adjustment layers and color mattes |

### Global Grading Controls

| Control | Description |
|---------|-------------|
| **Power Button** | Enable/disable grading with toggle; auto-disables in Edit workspace |
| **Reset All** | Reset all grading parameters |
| **Auto-switch** | Grading auto-disabled in Edit workspace, re-enabled in Color workspace |

### Modules

Multi-pass WebGL2 rendering:
1. Linearization pass
2. Basic correction pass
3. Color wheels pass
4. Curves pass (simplified)
5. HSL secondary pass
6. Vignette pass
7. Gamma encoding pass

Float texture support (RGBA16F / HALF_FLOAT).

---

## Video Scopes

> [!TIP]
> **Real-Time Monitoring:** Waveform, RGB Parade, Vectorscope, and Histogram rendered at ~30fps in a floating, draggable panel — essential for color grading accuracy.

| Scope | Description |
|-------|-------------|
| **Waveform** | Luminance/chrominance levels across the frame |
| **RGB Parade** | Individual R/G/B channel levels |
| **Vectorscope** | Color hue and saturation distribution |
| **Histogram** | Tonal distribution |

- Layout modes: 2×2, horizontal, vertical, single
- Real-time rendering at ~30fps
- Floating, draggable, resizable panel

---

## Panels & UI

> [!NOTE]
> **Modular Layout:** Resizable panels with double-click fullscreen — customize your workspace for editing, color grading, or effect controls.

| Area | Components |
|------|-----------|
| **Left Panel** | Media/Effects/Transitions, Text/Captions/SFX |
| **Center** | Preview Canvas, Timeline |
| **Right Sidebar** | Effect Controls, Text/Subtitle Properties, Motion Graphics |
| **Modals** | Crop/Shortcuts/Download, Auto Caption/Add Tracks |
| **Color Workspace** | Tool Rail, Scopes Grid (Waveform/Parade/Vectorscope), Inspector, Node Graph |

### Right Sidebar Tabs

| Tab | Component | Description |
|-----|-----------|-------------|
| **Effect Controls** | EffectControlsPanel | Apply, configure, reorder, enable/disable, and delete effects; per-effect keyframes; effect clipboard (copy/paste between clips); Lumetri/ASC CDL/Color Balance inline editors; mask drawing |
| **Text** | TextPropertiesPanel | Format, Colors, Effects, Background shared sections |
| **Subtitle** | SubtitlePanel | 3-tab subtitle editor (Edit, Animations, Presets) with per-word editing |
| **Motion** | MotionGraphicPresetsPanel | 18 motion graphic presets with aspect ratio selector, live preview, and editable parameter panel |
| **Properties** | ControlItem | Clip-specific properties (see Clip Properties below) |

### Clip Properties (Per-Type)

| Clip Type | Available Properties |
|-----------|---------------------|
| **Video** | Crop, Aspect Ratio, Volume, Opacity, Speed/Playback Rate, Border Radius, Outline, Shadow, Animations |
| **Image** | Crop, Aspect Ratio, Border Radius, Opacity, Blur, Brightness, Outline, Shadow, Animations |
| **Audio** | Speed/Playback Rate, Volume |
| **Text** | Preset Text, Font Family, Size, Color, Alignment, Transform, Opacity, Outline, Shadow, Animations |

### Effect Controls Features

| Feature | Description |
|---------|-------------|
| **Per-effect keyframes** | Diamond button per effect property for adding keyframes |
| **Effect reorder** | Drag to reorder effects in the stack |
| **Effect context menu** | Right-click for Copy, Paste, Duplicate, Delete, Enable/Disable |
| **Effect clipboard** | Copy/paste effects between clips |
| **Preset dropdown** | Apply effect presets per effect |
| **Property reset** | Reset individual properties to defaults |
| **Mask section** | Add and edit masks with drawing tools |

### Left Panel (Menu)

| Menu Item | Component | Description |
|-----------|-----------|-------------|
| **Videos** | Videos | Add video clips |
| **Audios** | Audios | Add audio clips |
| **Images** | Images | Add image clips |
| **Texts** | Texts | Add text overlays |
| **Captions** | Captions | Add/generate captions |
| **Elements** | Elements | Add shapes/elements |
| **Transitions** | Transitions | Browse and add transitions |
| **SFX** | SFX | Sound effects library |
| **Voice Over** | VoiceOver | Record voice over |
| **AI Voice** | AIVoice | AI-generated voice |

### Other Panels

| Panel | Description |
|-------|-------------|
| **Color Workspace** | DaVinci Resolve-style color grading |
| **Video Scopes** | Waveform, RGB Parade, Vectorscope, Histogram |
| **Keyframe Panel** | Graph strip visualization for keyframe editing |
| **Timeline Markers** | Marker management with colors and notes |
| **Preset Gallery** | Effect preset browser |

### Modals

| Modal | Description |
|-------|-------------|
| **Crop Modal** | Crop video/image clips with interactive handles |
| **Shortcuts** | Keyboard shortcuts reference organized by category |
| **Download Progress** | Export progress indicator with percentage |
| **Auto Caption** | Caption generation configuration |
| **Add Tracks** | Advanced multi-track creation dialog |

### Theme

| Feature | Description |
|---------|-------------|
| **Dark Mode** | Default dark theme |
| **Light Mode** | Toggle via ModeToggle button in navbar |

---

## Motion Graphics Presets (18 Presets)

> [!NOTE]
> **Remotion-Powered:** 18 motion graphic presets with 3 aspect ratios each (1:1, 9:16, 16:9), live preview, and fully editable parameters — all rendered via Remotion Player in the browser.

**Architecture:** Preset Registry → 18 Presets × 3 Variants = 54 → Zod Schema → Auto-Generated UI Controls → Expandable Parameter Editor (Text Input, Color Picker, Number Slider, Boolean Toggle, String Array, Object Array) → Live Remotion Player Preview → User Clicks Add → Creates motion-graphic Clip (details.presetSlug, details.variant, details.customProps) → motion-graphic.tsx merges customProps over defaultProps → Renders via Remotion Sequence

### Available Presets

| Preset | Category | Aspect Ratios | Editable Parameters |
|--------|----------|---------------|---------------------|
| **Hello World** | Intro | Square only | Title text |
| **AI Benchmark** | Data | Square only | Title, subtitle, brand accent, background colors, show audio bars |
| **Bar Chart** | Data | 1:1, 9:16, 16:9 | Title, unit, data (month/price array), min/max price, Y-axis steps, 6 colors, font, stagger/bars timing |
| **Benchmark Bars** | Data | 1:1, 9:16, 16:9 | Title, subtitle, data array (name/score/color), min/max score, 8 colors, font, stagger/bars timing |
| **Chess Pieces** | Abstract | 1:1, 9:16, 16:9 | 8 colors, cycle/entry/hold/exit timing, loop, pulse speed, show label, font |
| **Colored Bar Chart** | Data | 1:1, 9:16, 16:9 | Data array (label/value/color), 4 colors, font, bar width/corner, glow alpha, stagger, spring damping/stiffness, show values |
| **Connected Nodes** | Abstract | 1:1, 9:16, 16:9 | 6 colors, entry/hold/exit timing, loop, pulse speed, font |
| **Counter Stats** | Data | 1:1, 9:16, 16:9 | Background/accent/label colors, font, timing (count/stagger/hold/exit/entry), weights, metrics array (label/target/prefix/suffix/decimals) |
| **Created For** | Text | 1:1, 9:16, 16:9 | Prefix text, words array, 2 colors, font sizes/weights, word gap, hold/flip timing, blur, font, loop |
| **Diamond Counter** | Data | 1:1, 9:16, 16:9 | Background, diamond gradient (from/to), glow/number colors, font, start/end number, duration, weight |
| **DVD Bounce** | Animation | 1:1, 9:16, 16:9 | Speed, logo size, show flash/bounce counter, start offsets, background color |
| **Glowing Fish Loader** | Loading | 1:1, 9:16, 16:9 | Background/loader colors, title/subtitle text and colors, show credits, font, title/subtitle sizes, entry/hold/exit timing, debug dots |
| **Gold Price Histogram** | Data | 1:1, 9:16, 16:9 | Title, unit, data array, bin edges, 8 colors, font, show value labels/grid, Y-axis steps, stagger/bars timing |
| **Living Silhouette** | Art | 1:1, 9:16, 16:9 | Figure controls (scale/offset/rotation/opacity/ink color), stroke behavior (density/thickness/speed/jitter/frequency), idle motion (sway/breathing/instability), texture (grain/charcoal/ink bleed/noise), camera (zoom/drift/focus), background (paper color/brightness/vignette/atmosphere), timing |
| **Progress Bar** | UI | 1:1, 9:16, 16:9 | Title, start/end value, 5 colors (background/track/bar start/end/text/value), show percent/shimmer, bar height/width, font |
| **Text Vanishing Wall** | Text | 1:1, 9:16, 16:9 | Custom lines, 3 colors, font weight, font family |
| **Typewriter Highlight** | Text | 1:1, 9:16, 16:9 | Full text, highlight word, caret symbol, 3 colors, char frames, cursor blink, highlight delay, font weight |
| **Word Rotation** | Text | 1:1, 9:16, 16:9 | Words array, 2 colors, font weight, word/fade in/fade out timing, start/end scale, blur amount |

### Aspect Ratio Selector

Every preset with multiple variants includes an aspect ratio selector:

| Ratio | Label | Use Case |
|-------|-------|----------|
| **1:1** | `□ 1:1` | Instagram posts, social media |
| **9:16** | `▯ 9:16` | TikTok, Reels, YouTube Shorts |
| **16:9** | `▬ 16:9` | YouTube, Twitch, presentations |

Selecting a ratio switches the Remotion Player preview dimensions and determines the composition size when added to the timeline.

### Editable Parameter Panel

Each preset card can be expanded to reveal a full parameter editor powered by **Zod schema introspection**:

| Control Type | Schema Type | UI Component | Description |
|-------------|-------------|--------------|-------------|
| **Text Input** | `z.string()` | `<Input>` | Free-form text editing |
| **Color Picker** | `z.string()` (color field) | Native `<input type="color">` + hex input | Visual color selection with hex precision |
| **Number Slider** | `z.number()` | Radix `<Slider>` + `<Input type="number">` | Min/max from Zod constraints, step auto-detected |
| **Boolean Toggle** | `z.boolean()` | Radix `<Switch>` | On/off toggle with label |
| **String Array** | `z.array(z.string())` | Editable list with add/remove | For words arrays, custom lines |
| **Object Array** | `z.array(z.object(...))` | Per-item grid editor with add/remove | For data tables (bar chart data, metrics, etc.) |

All edited values update the Remotion Player preview in real-time and are stored as `customProps` in the clip details when added to the timeline.

### How It Works

The motion graphics pipeline flows through 4 stages:

1. **Preset Registry** — 18 presets × 3 variants = 54 total compositions, each with a Zod schema that auto-generates UI controls
2. **Panel** — Motion tab in right sidebar with aspect ratio selector, expandable parameter editor, and live Remotion Player preview
3. **Clip Creation** — Creates a `motion-graphic` clip type with `details: { presetSlug, variant, customProps }`
4. **Timeline Renderer** — Merges `customProps` over `defaultProps` and renders via Remotion `<Sequence>`

### File Structure

```
features/editor/
├── motion-presets/
│   ├── preset-param-editor.tsx        # Zod introspection UI
│   └── presets/                       # 18 preset directories
│       ├── bar-chart/
│       │   ├── Composition.tsx        # 3 variants (Square/Vertical/Landscape)
│       │   ├── meta.ts               # Name, tags, fps, duration, variants
│       │   ├── props.ts              # Default props parsed from schema
│       │   └── schema.ts             # Zod schema (all editable params)
│       ├── ... (17 more presets)
│       └── primitives/noise.ts       # Shared noise function
├── data/motion-graphic-presets/
│   ├── registry.ts                   # PresetEntry type, exports
│   └── presets.ts                    # Registry mapping all 18 presets
├── panels/
│   └── motion-graphic-presets-panel.tsx  # Main panel component
└── player/items/
    └── motion-graphic.tsx            # Timeline renderer
```

### Key Files

| File | Purpose |
|------|---------|
| `motion-presets/preset-param-editor.tsx` | Dynamic Zod schema introspection → UI controls |
| `data/motion-graphic-presets/presets.ts` | Registry: imports all schemas, components, props |
| `panels/motion-graphic-presets-panel.tsx` | Panel: aspect selector, param editor, live preview |
| `player/items/motion-graphic.tsx` | Renderer: merges customProps over defaults |
| `engine/engine-core.ts` | `motion-graphic` clip type in unions |
| `types/index.ts` | `IMotionGraphic` interface |

---

## Source Monitor

> [!NOTE]
> **Independent Preview:** Preview media before adding to the timeline with its own transport controls, In/Out markers, and loop playback.

Independent source preview panel for previewing media before adding to the timeline. Toggle via Window > Source Monitor.

### Features

| Feature | Description |
|---------|-------------|
| **Source Player** | Independent video player with its own transport controls |
| **In/Out Markers** | Frame-based In/Out markers on source timeline (`I`/`O` keys) |
| **Loop Playback** | Loops playback between In and Out points when both are set |
| **Frame Scrubbing** | Click/scrub on source timeline to seek |
| **Insert (Full)** | Inserts video+audio into timeline |
| **Insert (Video Only)** | Inserts only the video portion |
| **Insert (Audio Only)** | Inserts only the audio portion (via audio extraction) |
| **Drag to Timeline** | Drag video preview to timeline or project panel |
| **Dimensions Detection** | Auto-reads video width/height from metadata |

---

## Project Panel

> [!TIP]
> **Organize Everything:** Create folders, adjustment layers, and color mattes — then drag media directly to the timeline.

Media asset browser for organizing and managing project files. Toggle via Window > Project Panel.

### Features

| Feature | Description |
|---------|-------------|
| **Search/Filter** | Filter media assets by name |
| **Grid View** | Thumbnail grid layout |
| **List View** | Detailed list with file sizes |
| **Folders** | Create, rename, organize media into folders |
| **Adjustment Layer** | Create adjustment layers (apply effects to all tracks below) |
| **Color Matte** | Create solid-color background clips |
| **Effects Tab** | Browse and drag effects/transitions to clips |
| **Context Menus** | Right-click on media items for operations |
| **Drag to Timeline** | Drag media items directly to timeline |
| **File Size Display** | Shows formatted file size per upload |

---

## Auto Cut Silence

> [!TIP]
> **Smart Detection:** Uses RMS energy analysis in dB with adaptive thresholding — detects speech islands instead of silence for more reliable results.

Intelligent speech detection tool that auto-cuts silent portions from video clips. Access via right-click clip > Auto Cut Silence.

### Analysis Modes

| Mode | Description |
|------|-------------|
| **Conservative** | Natural pacing — preserves natural pauses and breaths |
| **Balanced** | Most creators — removes dead air while keeping rhythm |
| **Aggressive** | Fast-paced — tight cuts for high-energy content |

### Features

| Feature | Description |
|---------|-------------|
| **Speech Island Detection** | Adaptive threshold with noise floor estimation |
| **SVG Preview Strip** | Visual speech/silence regions with click-to-toggle |
| **Region Toggling** | Click red (silence) regions to keep them |
| **Cut Statistics** | Original duration, post-cut duration, reduction %, cut count, min/max sizes |
| **Reanalyze** | Re-run analysis after changing mode |
| **Animated Apply** | Scrubs playhead through regions before applying |

---

## Canvas Resize

> [!TIP]
> **Multi-Platform Ready:** Resize your project canvas for YouTube (16:9), TikTok/Reels (9:16), or Instagram (1:1) with one-click presets.

Resize the project canvas aspect ratio. Available via the ResizeVideo component.

| Preset | Resolution | Use Case |
|--------|-----------|----------|
| **16:9** | 1920x1080 | Standard landscape (YouTube, Twitch) |
| **9:16** | 1080x1920 | Vertical video (TikTok, Reels, Shorts) |
| **1:1** | 1080x1080 | Square format (Instagram, social posts) |

---

## Add Tracks Modal

> [!TIP]
> **Batch Operations:** Add multiple tracks of different types at once — perfect for setting up complex projects.

Advanced dialog for adding multiple tracks of different types at once. Access via File > New > Add Track, or Clip > Add Track.

### Track Types

| Type | Options |
|------|---------|
| **Video** | Number of tracks to add |
| **Audio** | Stereo, 5.1, Adaptive, Mono |
| **Submix** | Number of submix tracks |
| **Text** | Number of text tracks |
| **Subtitle** | Number of subtitle tracks |

### Placement

Each track type section has a placement dropdown: "At End" or "After [Track Name]".

---

## Context Menu (Full)

> [!TIP]
> **Right-Click Power:** Access 20+ operations including ripple delete, auto cut silence, rotoscope, and more — all from the context menu.

Right-click on any clip in the timeline to access the full context menu.

### Available Operations

| Menu Item | Description |
|-----------|-------------|
| **Cut** | Splits clip at playhead |
| **Copy** | Copies clip to clipboard |
| **Paste** | Pastes from clipboard |
| **Clear** | Removes selected clips |
| **Ripple Delete** | Deletes clip and shifts downstream clips |
| **Render (Local Pre-render)** | Bakes clip effects into flat video |
| **Restore Unrendered** | Restores clip to original source |
| **Auto Cut Silence** | Analyzes and cuts silent portions |
| **Rotoscope Subject...** | Opens rotoscope panel (video clips only) |
| **Enable** | Toggle clip enable/disable |
| **Link** | Link/unlink clips |
| **Merge Clips...** | Joins two adjacent same-type clips on the same track into a single compound clip. Select exactly 2 adjacent clips of the same type (video/audio), then right-click and choose Merge. Clips with effects cannot be merged. Merged clips display a pink "M" badge. |
| **Unmerge** | Expands a merged compound clip back into its original children. Only available on merged clips with no effects applied. Supports chained merges (merged clips that were themselves formed from previous merges). |
| **Select Track Clips** | Select all clips on the same track |
| **Add Track...** | Opens Add Tracks modal |
| **Label** | 14 color labels submenu |
| **Speed/Duration...** | Adjust clip speed |
| **Scale to Frame Size** | Scale clip to match canvas dimensions |
| **Fit to Frame** | Fit clip within canvas maintaining aspect ratio |
| **Rename...** | Rename the clip |
| **Nest...** | Nest clips into a subsequence |

---

## Keyboard Shortcuts

> [!TIP]
> **Pro Tip:** Press `?` in the editor to open the keyboard shortcuts reference panel with all available shortcuts organized by category.

### Playback & Navigation

| Shortcut | Action |
|----------|--------|
| `Space` | Play/Pause |
| `←` / `→` | Frame backward/forward (clamped to mark range) |
| `Shift + ←` / `Shift + →` | Jump 10 frames |
| `Home` | Go to start of timeline |
| `End` | Go to end of timeline |

### Edit Operations

| Shortcut | Action |
|----------|--------|
| `Ctrl + Z` | Undo |
| `Ctrl + Y` | Redo |
| `Ctrl + C` | Copy |
| `Ctrl + V` | Paste |
| `Ctrl + X` | Cut (split at playhead) |
| `Ctrl + Shift + /` | Duplicate clip |
| `Delete` / `Backspace` | Delete selected clips |
| `Ctrl + A` | Select all clips |
| `Ctrl + Shift + A` | Deselect all |
| `Ctrl + S` | Save project |
| `Ctrl + E` | Export |

### Mark In / Mark Out

| Shortcut | Action |
|----------|--------|
| `I` | Set / toggle Mark In |
| `O` | Set / toggle Mark Out |
| `Shift + P` | Clear both Mark In and Mark Out |

### Tools

| Shortcut | Action |
|----------|--------|
| `V` | Select tool |
| `A` | Track Select Forward |
| `B` | Ripple Edit |
| `N` | Rolling Edit |
| `Y` | Slip Tool |
| `U` | Slide Tool |
| `R` | Rate Stretch |
| `C` | Razor |
| `P` | Pen tool |
| `H` | Hand tool |
| `T` | Text tool |

### Zoom

| Shortcut | Action |
|----------|--------|
| `+` / `-` | Zoom in/out |
| `0` | Fit timeline to view |

### Clip Operations

| Shortcut | Action |
|----------|--------|
| `Ctrl + L` | Link clips |
| `Ctrl + Shift + L` | Unlink clips |
| `Ctrl + R` | Speed/Duration |
| `M` | Add marker |
| `Alt + M` | Clear selected marker |
| `Shift + M` | Go to next marker |
| `Ctrl + Shift + M` | Go to previous marker |

---

## Architecture

> [!NOTE]
> **Engine-First Architecture:** All project state lives in a single **Engine Store** (a hand-rolled pub/sub store with a custom reducer, `dispatch()`, and `subscribe()` — **not** Zustand/Redux). UI components never mutate state directly — they dispatch **Commands** and read state through **Selectors**.

### Engine-First Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                 Engine Core (Single Source of Truth)          │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  │
│  │  Commands    │  │  Selectors  │  │  Engine Provider    │  │
│  │  (Mutations) │  │  (Queries)  │  │  (React Context)    │  │
│  └──────┬──────┘  └──────┬──────┘  └──────────┬──────────┘  │
│         │                │                     │             │
│         └────────────────┼─────────────────────┘             │
│                          │                                   │
│  ┌───────────────────────▼───────────────────────────────┐   │
│  │              Engine Store (custom pub/sub)               │   │
│  │  clips, tracks, playhead, zoom, selection, effects    │   │
│  └───────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                     UI Components                           │
│  Timeline │ Scene │ Panels │ Control Items │ Menu           │
└─────────────────────────────────────────────────────────────┘
```

### GPU Rendering Pipeline

```
┌─────────────────────────────────────────────────────────────┐
│                    Rendering Stages                         │
│                                                             │
│  1. CSS Effects (Simple)                                    │
│     └── blur, brightness, contrast, saturate, hue-rotate   │
│                                                             │
│  2. WebGL Effects (Complex)                                 │
│     └── Lumetri Color, ASC CDL, Color Balance, Extract     │
│     └── ~106 GLSL transition shader kinds                  │
│                                                             │
│  3. WebGPU (Future)                                         │
│     └── Advanced AI effects                                │
│                                                             │
│  4. Canvas2D Fallback                                       │
│     └── Legacy browser support                             │
└─────────────────────────────────────────────────────────────┘
```

### State Management

| Store | Purpose | Persistence |
|-------|---------|-------------|
| **Engine Store** | Project state (clips, tracks, effects) | localStorage |
| **Font Library** | Favorites, recently used, categories | localStorage |
| **Keyframe Store** | Animation keyframes | In-memory |
| **Layout Store** | Panel visibility, sizes | sessionStorage |
| **Crop Store** | Crop tool state | In-memory |
| **Preset Store** | Effect presets | In-memory |
| **Download State** | Export progress | In-memory |
| **Folder Store** | Media folder organization | In-memory |

### Dual Playback Paths

The player uses two rendering paths depending on clip state, coordinated by the PlaybackCoordinator:

| Path | When Used | How It Works |
|------|-----------|--------------|
| **Live Remotion** | Uncached clips | Remotion renders each frame live with full effect pipeline |
| **Cached Video** | Baked/segment-cached clips | Pre-rendered `<video>` element with CSS filter overlay for visible effects |

The system automatically picks the right path via `selectRenderer()`. When segments are cached, playback is significantly faster since effects are pre-baked. The boundary state machine ensures smooth handoff between paths without black frames or dual writer conflicts.

### Segment Bake/Cache System

Non-destructive segment baking stores pre-rendered video segments in IndexedDB for smooth playback.

| Component | Description |
|-----------|-------------|
| **Composition Hash** | Cache key based on clip effects, transitions, and parameters |
| **Bake Engine** | Background baking of timeline segments with FidelityPolicy support |
| **Cache Invalidation** | Auto-invalidated when effects or parameters change |
| **Preview Cache Bar** | Visual indicator on timeline showing cached regions |
| **Context Menu Trigger** | Right-click > Render (Local Pre-render) to manually bake |
| **CacheState** | State tracking: `"missing" \| "baking" \| "ready" \| "stale" \| "invalid"` |
| **FidelityPolicy** | Text rendering quality: `"draft"` (Canvas 2D) or `"high-quality"` (Remotion) |

### Batch Undo Grouping

Multiple commands can be grouped into a single undo step using `beginBatch()`/`endBatch()`. Used by Auto Cut Silence and other multi-step operations.

---

## Preview Playback Stabilization

```mermaid
stateDiagram-v2
    [*] --> STOPPED
    STOPPED --> PLAYING_LIVE : play
    STOPPED --> PLAYING_CACHED : play (cached ready)
    
    PLAYING_LIVE --> PAUSED : pause
    PLAYING_LIVE --> SEEKING : seek
    PLAYING_LIVE --> BUFFERING : cache miss
    PLAYING_LIVE --> PLAYING_CACHED : segment ready
    PLAYING_LIVE --> STOPPED : stop
    
    PLAYING_CACHED --> PAUSED : pause
    PLAYING_CACHED --> SEEKING : seek
    PLAYING_CACHED --> PLAYING_LIVE : cache miss
    PLAYING_CACHED --> STOPPED : stop
    
    PAUSED --> PLAYING_LIVE : play
    PAUSED --> PLAYING_CACHED : play (cached ready)
    PAUSED --> SEEKING : seek
    
    SEEKING --> PLAYING_LIVE : resolve
    SEEKING --> PLAYING_CACHED : resolve (cached ready)
    SEEKING --> PAUSED : resolve (stopped)
    
    BUFFERING --> PLAYING_LIVE : buffer ready
    BUFFERING --> PLAYING_CACHED : buffer ready
    BUFFERING --> STOPPED : timeout
```

### Architecture

| Component | Description |
|-----------|-------------|
| **State Machine** | Boundary State (nextSegmentReady, nextSegmentId, lastUpdated, reason) + Writer Tracking (PlaybackWriter: live-sync / cached-playhead / none) |
| **Cache Integration** | `use-segment-cache` writes readiness, `use-cached-playhead-advance` reads it, holds playhead to prevent black frames, single writer assertion |
| **Renderer Selection** | `selectRenderer` checks cache state: ready + video ready → Cached Path; missing/stale/GPU effects/high-quality+text → Live Path |
| **FidelityPolicy** | `draft` → Canvas 2D Fast; `high-quality` → Remotion Slow |

> [!NOTE]
> **Stable Playback:** Ensures smooth, artifact-free playback when switching between live rendering and cached segments. Coordinates the handoff between cached preview and timeline engine without replacing either.

The preview playback system ensures smooth, artifact-free playback when switching between live rendering and cached segments. It coordinates the handoff between the cached preview and the timeline engine without replacing either.

### Core Problem Solved

Without stabilization, switching between live and cached playback at segment boundaries can cause:
- **Black frames** — brief gaps when the cache misses
- **Dual writers** — both cached and live renderers writing simultaneously
- **Inconsistent text/caption rendering** — different fidelity between cached and live paths

### Architecture

The Playback Coordinator consists of three main components working together:

| Component | File | Purpose |
|-----------|------|---------|
| **PlaybackCoordinator** | `playback-coordinator.ts` | Central coordination: state machine, boundary state, writer tracking |
| **PlaybackInvariants** | `playback-invariants.ts` | Debug assertions for single writer, boundary, and playhead invariants |
| **RendererSelector** | `renderer-selector.ts` | Deterministic path selection with FidelityPolicy support |
| **BoundaryState** | (in coordinator) | `nextSegmentReady`, `nextSegmentId`, `lastUpdated`, `reason` |
| **CacheState** | `types.ts` | `"missing" \| "baking" \| "ready" \| "stale" \| "invalid"` |

### Boundary State

The boundary state tracks whether the next segment is ready for handoff:

| Field | Type | Description |
|-------|------|-------------|
| `nextSegmentReady` | `boolean` | Whether the next segment's cache is ready |
| `nextSegmentId` | `string \| null` | ID of the next segment |
| `lastUpdated` | `number` | Timestamp of last update |
| `reason` | `string` | Why the state changed (e.g., "segment-baked", "cache-invalidated") |

### FidelityPolicy

Controls text/caption rendering quality per playback mode:

| Policy | Text Rendering | Use Case |
|--------|---------------|----------|
| `"draft"` | Canvas 2D (fast) | Draft preview during editing |
| `"high-quality"` | Remotion slow path | Final preview, export |

### How It Works

1. **Cache writes readiness** — `use-segment-cache.ts` writes `nextSegmentReady` via `setBoundaryState()` when a segment finishes baking
2. **Playhead gates at boundary** — `use-cached-playhead-advance.ts` reads readiness and holds playhead when `nextReady` is false, preventing black frames
3. **Single writer assertion** — In dev mode, `assertSingleWriter()` ensures only one renderer (cached or live) is active at a time
4. **Renderer selection** — `selectRenderer()` in `player.tsx` deterministically picks cached vs live path based on cache state and fidelity policy
5. **Grace period** — 1-frame grace period when `nextReady` is true allows smooth handoff without flicker

### Debug Assertions

In development mode, runtime assertions verify invariants:

| Assertion | What It Checks |
|-----------|---------------|
| `assertSingleWriter()` | Only one renderer (cached or live) is active at a time |
| `assertBoundary()` | Boundary state is valid (nextSegmentReady is boolean) |
| `assertPlayhead()` | Playhead is within valid range after each dispatch |

### Files Modified

| File | Changes |
|------|---------|
| `types.ts` | Added `FidelityPolicy` type, `CacheState` type |
| `playback-coordinator.ts` | NEW: Central coordination module |
| `playback-invariants.ts` | NEW: Debug assertions |
| `renderer-selector.ts` | NEW: Deterministic path selection |
| `use-cached-playhead-advance.ts` | Added nextReady gate, writer registration, assertPlayhead |
| `use-segment-cache.ts` | Writes readiness via coordinator, fixed grace period |
| `player.tsx` | Uses selectRenderer(), assertSingleWriter() in dev |
| `bake-engine.ts` | Added FidelityPolicy parameter to BakeFrameOptions |
| `segment-bake-host.ts` | Clarified hasEffectsInRange vs hasSlowPathEffects |
| `manager.ts` | Added internal CacheState mapping, getCacheState() API |

---

## Backend (Caption Engine)

> [!WARNING]
> **Prerequisites Required:** Python 3.10+, pip, FFmpeg, and a Groq API Key are required for the caption engine to work.

| Component | Description |
|-----------|-------------|
| **FastAPI App** | SQLite Database, WebSocket Manager, Job Router |
| **Pipeline Runner** | Thread Spawn → `pipeline_runner.py` → on_progress callback → updates SQLite + broadcasts WebSocket |
| **15-Step Pipeline** | Audio Extraction → Whisper Transcription → LLM Refinement → WhisperX Alignment → Power Word Detection → SRT + VTT Generation |
| **External Services** | Groq API (Whisper Large-v3, Llama 3.3 70B), Local wav2vec2 Model |

### Prerequisites

| Dependency | Required | Why |
|-----------|----------|-----|
| **Python 3.10+** | Yes | Runtime for the backend + AI pipeline |
| **pip** | Yes | Python package installer (comes with Python) |
| **FFmpeg** | Yes | Audio extraction from video, subtitle burn-in export |
| **Groq API Key** | Yes | Cloud API for Whisper transcription + Llama LLM |

### Getting a Groq API Key

1. Go to https://console.groq.com/
2. Create a free account
3. Go to API Keys → Create New Key
4. Copy the key (starts with `gsk_`)

### Installation

#### Option 1: One-Click Start (Windows)

```bash
cd power-word-detection

# Double-click or run from terminal:
start.bat
```

`start.bat` automatically:
- Checks for Python, Node.js, and FFmpeg
- Installs frontend dependencies if missing
- Starts both the backend (port 8000) and frontend (port 3000)
- Opens two terminal windows — close them when done

#### Option 2: Manual Setup

```bash
cd power-word-detection

# 1. Install Python dependencies
pip install -r requirements.txt

# 2. Configure environment
cp .env.template .env
# Edit .env and fill in:
#   GROQ_API_KEY=gsk_your_actual_key_here
#   FFMPEG_PATH=C:\ffmpeg\bin\ffmpeg.exe

# 3. Start the backend server
python -m uvicorn backend.main:app --reload --host 0.0.0.0 --port 8000
```

#### Option 3: Linux / macOS

```bash
cd power-word-detection

# Install Python dependencies
pip install -r requirements.txt

# Configure environment
cp .env.template .env
# Edit .env with your GROQ_API_KEY and FFMPEG_PATH

# Start the server
python -m uvicorn backend.main:app --reload --host 0.0.0.0 --port 8000
```

### FFmpeg Path by OS

| OS | Path |
|----|------|
| **Windows** | `C:\ffmpeg\bin\ffmpeg.exe` |
| **Linux** | `/usr/bin/ffmpeg` |
| **macOS (Apple Silicon)** | `/opt/homebrew/bin/ffmpeg` |
| **macOS (Intel)** | `/usr/local/bin/ffmpeg` |

### Backend URL

- **API docs:** http://localhost:8000/docs
- **Health check:** http://localhost:8000/api/health

### API Endpoints

| Method | Endpoint | Description |
|--------|----------|-------------|
| POST | `/api/jobs` | Upload video and start captioning job |
| GET | `/api/jobs/` | List all recent jobs |
| GET | `/api/jobs/{id}` | Get job status and details |
| GET | `/api/jobs/{id}/segments` | Get word-level segments with power word flags |
| GET | `/api/jobs/{id}/video` | Stream original uploaded video |
| GET | `/api/jobs/{id}/export` | Export video with burned subtitles |
| WS | `/api/jobs/{id}/ws` | WebSocket for real-time progress |

### Troubleshooting

| Problem | Solution |
|---------|----------|
| `python` not found | Use `python3` instead, or add Python to PATH |
| `pip` not found | Run `python -m pip install -r requirements.txt` |
| `ffmpeg` not found | Check `.env` FFMPEG_PATH points to the correct location |
| `GROQ_API_KEY` warning | Make sure `.env` has your real key, not the placeholder |
| First run is slow | Model download (~2-3 GB). Only happens once. |
| Torch/CUDA errors | The engine auto-detects GPU. Falls back to CPU if no CUDA. |
| Port 8000 in use | Change `--port 8000` to another port like `--port 8080` |

### Tech Stack

| Category | Technology |
|----------|-----------|
| Framework | FastAPI (Python) |
| Transcription | WhisperX (OpenAI Whisper + forced alignment) |
| Language | Python 3.10+ |
| Database | SQLite (aiosqlite) |
| AI/ML | sentence-transformers, torch, transformers |
| LLM | Groq Cloud (Whisper + Llama 3.3 70B) |

### Project Structure

```
power-word-detection/
├── start.bat                 # One-click start script (Windows)
├── requirements.txt          # Python dependencies
├── .env.template             # Environment variable template
├── .env                      # Your config (GROQ_API_KEY, FFMPEG_PATH)
│
├── backend/                  # FastAPI server
│   ├── main.py               # FastAPI app entry
│   ├── api/
│   │   ├── jobs.py           # Job CRUD + upload handling
│   │   └── health.py         # Health check
│   ├── models.py             # Pydantic response models
│   ├── database.py           # SQLite setup
│   ├── pipeline_runner.py    # Sync wrapper for pipeline thread
│   └── progress.py           # WebSocket progress broadcaster
│
├── caption_engine/           # 15-step AI pipeline
│   ├── main.py               # Pipeline orchestrator
│   ├── audio.py              # FFmpeg extraction + pydub chunking
│   ├── transcriber.py        # Groq Whisper API call
│   ├── aligner.py            # WhisperX forced alignment
│   ├── alignment_models.py   # wav2vec2 model loader
│   ├── alignment_validator.py # Alignment quality validation
│   ├── llm_judge.py          # Llama 3.3 70B transcript refinement
│   ├── dual_scorer.py        # Semantic similarity + keyword scoring
│   ├── quality_estimator.py  # SNR, speech rate analysis
│   ├── chunk_merger.py       # Overlap deduplication
│   ├── sentence_splitter.py  # Caption-sized sentence splitting
│   ├── renderer.py           # SRT + VTT output generation
│   ├── hallucination_guard.py # Whisper hallucination detection
│   ├── drift_clamp.py        # Word timestamp gap enforcement
│   ├── lang_detector.py      # Unicode-based language detection
│   ├── preprocessor.py       # Filler word removal
│   ├── confidence.py         # Language-aware confidence gating
│   ├── normalizer.py         # Text normalization for scoring
│   ├── lm_check.py           # Spellcheck-based pre-check
│   ├── cache.py              # Hash-based content cache
│   ├── retry.py              # Exponential backoff decorator
│   ├── logger.py             # JSONL structured logging
│   ├── config.py             # All tuning constants and thresholds
│   └── power_detector.py     # Power word detection (Light/Medium/Aggressive)
│
├── web_ui/                   # React 18 frontend (no build step, CDN)
│   ├── index.html            # SPA shell
│   ├── app.jsx               # Main app with view routing
│   ├── api.js                # API client
│   └── components/           # UploadCard, ProgressCard, ResultCard, etc.
│
└── data/                     # Runtime (created automatically)
    ├── uploads/              # Uploaded video files
    ├── logs/                 # JSONL pipeline logs
    └── database.sqlite       # Job database
```

---

## API Endpoints (22 Endpoints)

> [!NOTE]
> **Two Services:** The project uses **22 API endpoints** across two services: **14 Next.js Route Handlers** (frontend proxy) and **8 Python FastAPI Endpoints** (captioning backend).

The project uses **22 API endpoints** across two services: **14 Next.js Route Handlers** (frontend proxy) and **8 Python FastAPI Endpoints** (captioning backend).

### Overview

| Service | Framework | Endpoints | Purpose |
|---------|-----------|-----------|---------|
| **Frontend Proxy** | Next.js Route Handlers | 14 | Proxy requests to external services (DesignCombo, Pexels, dubbing, uploads) |
| **Caption Backend** | Python FastAPI | 8 | AI-powered captioning pipeline, job management, video export |

---

### Frontend API — Next.js Route Handlers (14 Endpoints)

#### Transcribe — Audio to Text

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/transcribe` | Proxy audio-to-text transcription to DesignCombo API |
| `GET` | `/api/transcribe/[id]` | Check transcription job status by ID |

**POST /api/transcribe**
- Proxies to: `https://api.designcombo.dev/audios/speech-to-text`
- Request: JSON body forwarded verbatim (audio data/URL)
- Response: Transcription result from external API

**GET /api/transcribe/[id]**
- Path param: `id` — transcription job ID
- Response: Transcription status/result

---

#### Render — Video Export

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/render` | Create project + start export on DesignCombo API |
| `GET` | `/api/render?id=<id>` | Check render status (query param) |
| `GET` | `/api/render/[id]` | Check render status (path param, calls api.designcombo.dev) |

**POST /api/render**
- Two-step process: creates project on DesignCombo, then triggers export
- Request: JSON body with timeline, tracks, assets, editing configuration
- Response: Export response with render ID and status

**GET /api/render?id=<renderId>**
- Query param: `id` (required) — render/export ID
- Response: Render status from external API

**GET /api/render/[id]**
- Path param: `id` — render ID
- Proxies to: `https://api.designcombo.dev/v1/projects/render/{id}/status`
- Response: Render status

---

#### Uploads — File Upload

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/uploads/url` | Upload files by source URL |
| `POST` | `/api/uploads/presign` | Get presigned upload URLs for direct browser-to-storage upload |

**POST /api/uploads/url**
- Request: `{ userId: string, urls: string[] }`
- Proxies to: `https://upload-file-j43uyuaeza-uc.a.run.app/url`
- Response: `{ success: true, uploads: Array<{ fileName, filePath, contentType, url }> }`

**POST /api/uploads/presign**
- Request: `{ userId: string, fileNames: string[] }`
- Proxies to: `https://upload-file-j43uyuaeza-uc.a.run.app/presigned`
- Response: `{ success: true, uploads: Array<{ fileName, presignedUrl, url }> }`

---

#### Pexels — Stock Media Search

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/api/pexels` | Search stock photos (or get curated) |
| `GET` | `/api/pexels-videos` | Search stock videos (or get popular) |

**GET /api/pexels**
- Query params: `query` (optional), `page` (default 1), `per_page` (default 20)
- Response: `{ photos: [...], total_results, page, per_page, next_page, prev_page }`
- Each photo: `{ id, details: { src, width, height, photographer }, preview, type, metadata }`

**GET /api/pexels-videos**
- Query params: `query` (optional), `page` (default 1), `per_page` (default 15)
- Response: `{ videos: [...], total_results, page, per_page, next_page, prev_page }`
- Each video: `{ id, details: { src, width, height, duration, fps }, preview, type, metadata }`

---

#### Audio — SFX and Music Search

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/audio/sfx` | Search sound effects |
| `POST` | `/api/audio/music` | Search music tracks |

**POST /api/audio/sfx**
- Request: `{ limit?: number, page?: number, query?: object }` (defaults: limit=30, page=1)
- Proxies to: External SFX API (`NEXT_PUBLIC_API_URL`)
- Response: `{ soundEffects: [...], pagination: { hasMore: boolean } }`

**POST /api/audio/music**
- Request: `{ limit?: number, page?: number, query?: object }` (defaults: limit=30, page=1)
- Proxies to: External Music API (`NEXT_PUBLIC_API_URL`)
- Response: `{ musics: [...], pagination: { hasMore: boolean } }`

---

#### Voices — Dubbing Voice Search

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/voices` | Search dubbing voices by language/gender |

**POST /api/voices**
- Request: `{ limit?: number, page?: number, query?: { languages?: string[], genders?: string[] } }`
- Proxies to: `https://dubbing-152153811339.us-central1.run.app/search-voices`
- Response: `{ voices: [...], pagination: { hasMore: boolean } }`

---

### Backend API — Python FastAPI (8 Endpoints)

All backend endpoints are prefixed with `/api` and run on `http://localhost:8000`.

#### Health

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/api/health/` | Backend health check |

**GET /api/health/**
- Response: `{ status: "ok", version: "1.0.0" }`

---

#### Jobs — Captioning Pipeline

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/jobs` | Upload video and start captioning job |
| `GET` | `/api/jobs/` | List all recent jobs (up to 50) |
| `GET` | `/api/jobs/{job_id}` | Get detailed job state with VTT/SRT content |
| `GET` | `/api/jobs/{job_id}/segments` | Get word-level segments with power word flags |
| `GET` | `/api/jobs/{job_id}/video` | Stream uploaded video for playback |
| `GET` | `/api/jobs/{job_id}/export` | Burn subtitles into video and stream as download |
| `WS` | `/api/jobs/{job_id}/ws` | WebSocket for real-time job progress updates |

**POST /api/jobs**
- Content-Type: `multipart/form-data`
- Form fields:

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `file` | UploadFile | required | Video file to upload |
| `target_lang` | string | `"en"` | Target language code |
| `words_per_line` | int | `3` | Words per subtitle line (1–8) |
| `intensity` | string | `"medium"` | Power word intensity: light/medium/aggressive |

- Response: `{ id, status: "processing", progress: 0, filename, target_lang, words_per_line, intensity }`

**GET /api/jobs/**
- Response: Array of job objects (up to 50, ordered by creation time desc)
- Each job: `{ id, status, progress, filename, target_lang, words_per_line, intensity, error, created_at, completed_at }`

**GET /api/jobs/{job_id}**
- Path param: `job_id` — UUID of the job
- Response: Job object with `vtt_content` and `srt_content` fields (null until completed)

**GET /api/jobs/{job_id}/segments**
- Path param: `job_id` — UUID of the job
- Response: `{ segments: [...] }` — word-level timing with power word classification flags
- Error: 400 if job not yet completed

**GET /api/jobs/{job_id}/video**
- Path param: `job_id` — UUID of the job
- Response: Binary video stream (`Content-Type: video/mp4`)

**GET /api/jobs/{job_id}/export**
- Path param: `job_id` — UUID of the job
- Burns SRT subtitles into video using FFmpeg
- Response: Binary video stream with `Content-Disposition: attachment; filename=captioned_<filename>`
- Error: 400 if captions not generated yet

**WebSocket /api/jobs/{job_id}/ws**
- Path param: `job_id` — UUID of the job
- Protocol: WebSocket — server pushes JSON progress events as pipeline runs
- Client can send any text to keep connection alive

---

### API Summary

| # | Service | Method | Endpoint | Description |
|---|---------|--------|----------|-------------|
| 1 | Frontend | `POST` | `/api/transcribe` | Audio-to-text transcription proxy |
| 2 | Frontend | `GET` | `/api/transcribe/[id]` | Transcription job status |
| 3 | Frontend | `POST` | `/api/render` | Create project + start export |
| 4 | Frontend | `GET` | `/api/render?id=<id>` | Render status (query) |
| 5 | Frontend | `GET` | `/api/render/[id]` | Render status (path) |
| 6 | Frontend | `POST` | `/api/uploads/url` | Upload files by URL |
| 9 | Frontend | `POST` | `/api/uploads/presign` | Get presigned upload URLs |
| 10 | Frontend | `GET` | `/api/pexels` | Search stock photos |
| 11 | Frontend | `GET` | `/api/pexels-videos` | Search stock videos |
| 12 | Frontend | `POST` | `/api/audio/sfx` | Search sound effects |
| 13 | Frontend | `POST` | `/api/audio/music` | Search music tracks |
| 14 | Frontend | `POST` | `/api/voices` | Search dubbing voices |
| 15 | Backend | `GET` | `/api/health/` | Health check |
| 16 | Backend | `POST` | `/api/jobs` | Upload video + start captioning |
| 17 | Backend | `GET` | `/api/jobs/` | List all jobs |
| 18 | Backend | `GET` | `/api/jobs/{job_id}` | Get job details + VTT/SRT |
| 19 | Backend | `GET` | `/api/jobs/{job_id}/segments` | Word-level segments + power words |
| 20 | Backend | `GET` | `/api/jobs/{job_id}/video` | Stream uploaded video |
| 21 | Backend | `GET` | `/api/jobs/{job_id}/export` | Burn subtitles + download |
| 22 | Backend | `WS` | `/api/jobs/{job_id}/ws` | WebSocket progress updates |

---

## What It Can Do

> [!TIP]
> **56 Features and Counting:** From professional NLE tools to AI-powered captioning, this editor packs desktop-grade capabilities into a browser-based workflow.

**End-to-End Pipeline:** User Opens Browser → Phase 1: Media Import (FFmpeg WASM Probe → IndexedDB Storage) → Phase 2: Timeline Editing (Engine Store Commands → Clip/Track Updates) → Phase 3: Effects (CSS/WebGL/Canvas2D) → Phase 4: Color Grading (WebGL2 Pipeline) → Phase 5: Text/Captions (42+ Animations) → Phase 6: AI Captions (Python Backend → Power Word Detection) → Phase 7: Playback (Cached/Live Paths) → Phase 8: Segment Bake (OPFS Storage) → Phase 9: Export (FFmpeg WASM → MP4 Download)

1. Multi-track timeline editing with professional NLE trim tools (ripple, roll, slip, slide, rate stretch)
2. Apply 48 GPU-accelerated video effects (CSS, WebGL, Canvas2D)
3. Apply 105 video transitions with WebGL shader rendering
4. Professional Lumetri Color grading (7-module GPU pipeline)
5. Auto-caption generation via AI (WhisperX + LLM, 15-step pipeline)
6. 30 caption presets across 8 categories with proper font sizing
7. 100+ fonts across 12 categories
8. 42+ text/caption animations (In/Loop/Out)
9. Canonical keyframe system — animate transform, opacity, crop, volume, speed, and every animatable effect parameter (incl. nested Lumetri paths) with Bezier interpolation, editable handles, and preview/export parity
10. Mask system (oval, rectangle, custom pen tool)
11. Real-time video scopes (Waveform, RGB Parade, Vectorscope, Histogram)
12. DaVinci Resolve-style Color Workspace with 5-zone layout
13. Magnetic snap engine for timeline alignment
14. 15 clip/media types (video, audio, image, text, caption, shape, overlays, adjustment layers, color mattes, visualizers)
15. Project persistence with auto-save to localStorage
16. FFmpeg WASM for client-side media processing
17. Pexels stock media integration
18. AI Voice and Voice Over recording
19. Crop, resize, flip, rotate, opacity controls
20. Full undo/redo history (120 steps)
21. Resizable panel layout with double-click fullscreen
22. Keyboard shortcuts for all major operations
23. Real-time audio decibel meter
24. Timeline markers with 10 color options
25. Sound effects library
26. Power word detection with Light/Medium/Aggressive intensity
27. Configurable words per sentence (1–8) for caption line length
28. Language selection (English, Hindi, Hinglish) for transcription
29. Per-word editing (color, size, weight, style, alignment, gradient, background, effects)
30. Per-word backgrounds (Solid, Gradient, Glass types)
31. Per-word effects (shadow, glow, stroke, outline)
32. Color pickers with OK/Cancel confirmation
33. Background section with fill type dropdown and reset button
34. Mark In / Mark Out work area with playback loop and frame-step clamping
35. Source Monitor panel with In/Out markers, loop playback, and insert-to-timeline
36. Project Panel with folders, adjustment layers, color mattes, grid/list views
37. Auto Cut Silence with 3 analysis modes, SVG preview, and cut statistics
38. Canvas Resize presets (16:9, 9:16, 1:1)
39. Add Tracks modal with per-type controls (video, audio, submix, text, subtitle)
40. Full context menu with 20+ operations (ripple delete, scale to frame, auto cut silence, etc.)
41. Linked clips system for grouped clip operations
42. Adjustment layers and color mattes
43. Segment bake/cache system for smooth cached playback
44. Dual playback paths (live Remotion + cached video)
45. Clip label colors (14 colors)
46. Dark/Light mode toggle
47. Premiere Pro-style menu bar (File, Edit, Clip, Window menus)
48. Batch undo grouping for multi-step operations
49. Effects drag-to-timeline from effects tab
50. Transitions drag-to-timeline between clips
51. 22 API endpoints across 2 services (14 Next.js + 8 Python FastAPI)
52. Preview playback stabilization with boundary state machine
53. Single writer assertion to prevent dual renderer conflicts
54. FidelityPolicy for configurable text/caption rendering quality
55. Deterministic renderer selection with cache state awareness
56. Debug assertions for playhead and boundary invariants
57. 18 motion graphic presets with 3 aspect ratios each (1:1, 9:16, 16:9)
58. Fully editable parameters via Zod schema introspection (text, sliders, toggles, colors, arrays)
59. Live preview of motion graphics before adding to timeline
60. Offline MP4 export — renders full timeline to downloadable MP4 in the browser using FFmpeg WASM

---

## Local Offline MP4 Export System

> [!NOTE]
> **Fully client-side.** Renders the entire timeline (video, audio, captions, effects, transitions, motion graphics) to an MP4 file entirely in the browser — no server required.

### Export Pipeline (V1 — FFmpeg WASM)

| Stage | Component | Description |
|-------|-----------|-------------|
| 1 | `createExportSnapshot` | Deep-copies all clips, tracks, sequences, fonts — isolates export from live editor |
| 2 | `loadFontsForExport` | Fetch + FontFace API to load fonts before rendering |
| 3 | `renderExportFrames` | PngFrameEncoder → captureFrameToCanvas → canvas.toBlob PNG (30 fps) |
| 4 | `mixAudioForExport` | OfflineAudioContext → WAV Buffer |
| 5 | `muxToMp4` | FFmpeg.wasm → ffmpeg exec H.264 → output.mp4 Blob |
| 6 | Download | Blob URL download |

**Progress Stages:** 0% Preparing → 0–30% Rendering Frames → 30–35% Encoding Audio → 35–95% Muxing MP4 → 100% Done

### Export Pipeline (V2 — Remotion Streaming)

The V2 export system uses a Remotion-based streaming pipeline with WebCodecs for hardware-accelerated encoding.

| Component | File | Description |
|-----------|------|-------------|
| **ExportSession** | `export-session.ts` | State machine orchestrator (created → initialized → rendering → encoding → muxing → completed/error) |
| **RemotionPlayerRenderer** | `frame-renderer.ts` | Persistent Remotion session — mount React once, seek N times, dispose once |
| **RenderTargetPool** | `render-target-pool.ts` | Fixed pool of 3 RenderTargets for streaming pipeline |
| **WebCodecsVideoEncoder** | `video-encoder.ts` | Hardware-accelerated H.264 encoding with dynamic AVC level selection |
| **FfmpegVideoEncoder** | `video-encoder.ts` | PNG fallback when WebCodecs unavailable |
| **FfmpegMuxer** | `muxer.ts` | Final MP4 muxing via FFmpeg.wasm |
| **DomCaptureStrategy** | `capture-strategy.ts` | Captures rendered frames from DOM |

**Key Design Decisions:**
- Streaming pipeline: render → encode → release per frame (constant memory)
- Persistent render session: mount React once, seek N times
- WebCodecs primary, FFmpeg fallback
- Mid-encode fallback: catches WebCodecs errors and falls back to FFmpeg PNG path
- No re-compositing — Export captures from the same renderer as Preview

### Architecture Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                        USER CLICKS EXPORT                       │
│                        navbar.tsx:handleExport                   │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                    SNAPSHOT (memory-safe copy)                   │
│              snapshot.ts:createExportSnapshot()                  │
│  • deep-copies all clips, tracks, sequences, fonts              │
│  • computes naturalEndMs from clip display.to values            │
│  • isolates export from live editor — no race conditions        │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                 FONT LOADING (pre-export)                        │
│             frame-renderer.tsx:loadFontsForExport()              │
│  • fetch() each font URL → ArrayBuffer → new FontFace()         │
│  • document.fonts.add() — no blob URL / webpack errors          │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                    FRAME RENDERING (30 fps)                      │
│            frame-renderer.tsx:PngFrameEncoder                    │
│  • pre-loads all media (video → <video>, image → <img>)         │
│  • offscreen canvas per frame (1920×1080)                        │
│  • draws: background → video → image → text → captions → fx     │
│  • canvas.toBlob("image/png") → 30,591 PNG files in memory      │
│  • progress: 0% → 30%                                            │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                    AUDIO MIXING                                  │
│           audio-renderer.tsx:mixAudioForExport()                │
│  • Web Audio API → OfflineAudioContext (offline render)          │
│  • mixes all audio tracks into single WAV buffer                 │
│  • progress: 30% → 35%                                           │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                    MP4 MUXING (FFmpeg WASM)                      │
│              mp4-muxer.ts:muxToMp4()                             │
│  • loads @ffmpeg/ffmpeg 0.12.15 + @ffmpeg/core 0.12.9           │
│  • self-contained blob worker (webpackIgnore)                    │
│  • writes each PNG frame → /frame_000001.png ...                 │
│  • writes audio WAV → /audio.wav                                 │
│  • runs: ffmpeg -i frame_%06d.png -i audio.wav                  │
│          -c:v libx264 -preset ultrafast -crf 23                 │
│          -pix_fmt yuv420p -c:a aac -b:a 192k                    │
│          output.mp4                                              │
│  • progress events → 35% → 95%                                   │
│  • 10-minute timeout prevents hangs                              │
│  • pre-flight safeCleanup() wipes stale FS files                 │
│  • progress: 35% → 95%                                           │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                    DOWNLOAD                                       │
│           download.ts → <a> element + blob URL                   │
│  • ffmpeg.readFile("output.mp4") → Uint8Array                   │
│  • new Blob([data], { type: "video/mp4" })                      │
│  • link.href = URL.createObjectURL(blob)                        │
│  • link.download = "exported-video.mp4"                          │
│  • link.click() → browser saves file                             │
│  • progress: 95% → 100%                                          │
└─────────────────────────────────────────────────────────────────┘
```

### Export Pipeline Flow

```
User clicks "Export" (navbar.tsx)
        │
        ▼
startExport() — store/use-download-state.ts
        │  creates abort controller
        │  dispatches: exportStage: "preparing", exportProgress: 0
        │
        ▼
exportProjectToMp4() — export-controller.ts
        │
        ├── 1. createExportSnapshot(rootSeq, tracks, clips, ...)
        │      → frozen copy of editor state
        │      → computes duration from naturalEndMs
        │
        ├── 2. loadFontsForExport(snapshot.fonts)
        │      → fetch() + FontFace API
        │      → waits for document.fonts.ready
        │
        ├── 3. createFrameRenderer(snapshot, onProgress)
        │      │  → PngFrameEncoder
        │      │  → pre-loads media assets
        │      │
        │      └── encodeFrames() — frame-renderer.tsx
        │            for each frame (0 to totalFrames):
        │              captureFrameToCanvas(timeMs)
        │              → creates offscreen <video>/<img>
        │              → draws to 1920×1080 canvas
        │              → canvas.toBlob("image/png")
        │              → stores in Map<string, Blob>
        │
        ├── 4. mixAudioForExport(snapshot, onProgress)
        │      → OfflineAudioContext
        │      → renders all audio to WAV buffer
        │
        ├── 5. muxToMp4(frames, audioBuffer, width, height, fps, onProgress)
        │      → FFmpeg.wasm (blob worker)
        │      → writes PNGs + WAV to virtual FS
        │      → exec ffmpeg command
        │      → reads output.mp4 as Blob
        │
        └── 6. returns { url: string, type: "mp4" }
                │
                ▼
        navbar.tsx captures result
                │  dispatches exportOutput: { url, type: "mp4" }
                │  dispatches exportStage: "done"
                │
                ▼
        download-progress-modal.tsx
                │  shows progress (0→100%)
                │  shows elapsed time + ETA
                │  Download button appears when:
                │    progress === 100 && output?.url exists
                │
                ▼
        handleDownload()
                │  calls download(output.url, "exported-video.mp4")
                │
                ▼
        download.ts
                │  creates <a> element
                │  link.href = blob URL
                │  link.click()
                │  browser saves file
```

### File Structure

```
src/features/editor/render/export/
├── types.ts                 # ExportSnapshot, ExportProgress, ExportStage, FrameEncoder interface
├── snapshot.ts              # createExportSnapshot() — deep-copies editor state
├── frame-renderer.tsx        # PngFrameEncoder, captureFrameToCanvas(), loadFontsForExport()
├── audio-renderer.ts        # mixAudioForExport() — OfflineAudioContext → WAV
├── mp4-muxer.ts             # muxToMp4() — FFmpeg.wasm blob worker, safeCleanup()
├── progress.ts              # ExportProgressTracker — rolling ETA, weighted progress
├── export-controller.ts     # exportProjectToMp4() — full pipeline orchestrator
└── index.ts                 # Barrel export

src/features/editor/
├── engine/
│   ├── engine-core.ts       # UIState: exportProgress, exportStage, exportOutput, exportStartTime
│   ├── commands.ts          # setExportState()
│   └── selectors.ts         # selectDownloadState()
├── engine-hooks.ts          # useDownloadState() — reads state.ui.exportOutput
├── store/
│   └── use-download-state.ts  # startExport(), abortExport(), download state management
├── navbar.tsx               # handleExport() — captures result, dispatches exportOutput
├── download-progress-modal.tsx  # Progress UI, stage labels, Download button, handleDownload()
└── download.ts              # download() — blob URL + <a> click

public/ffmpeg/
├── ffmpeg-core.js           # FFmpeg WASM core
├── ffmpeg-core.wasm         # FFmpeg WASM binary
└── ffmpeg-core.worker.js    # FFmpeg web worker (unused — blob worker used instead)
```

### How Files Trigger Each Other

| Trigger | Source | Action | Target |
|---------|--------|--------|--------|
| User clicks Export | `navbar.tsx` | calls `startExport()` | `use-download-state.ts` |
| `startExport()` | `use-download-state.ts` | dispatches `exportStage: "preparing"`, calls `exportProjectToMp4()` | `export-controller.ts` |
| `exportProjectToMp4()` | `export-controller.ts` | calls `createExportSnapshot()` | `snapshot.ts` |
| `exportProjectToMp4()` | `export-controller.ts` | calls `loadFontsForExport()` | `frame-renderer.tsx` |
| `exportProjectToMp4()` | `export-controller.ts` | creates `PngFrameEncoder`, calls `encodeFrames()` | `frame-renderer.tsx` |
| `encodeFrames()` | `frame-renderer.tsx` | for each frame: `captureFrameToCanvas()` → `canvas.toBlob()` | Canvas API |
| `exportProjectToMp4()` | `export-controller.ts` | calls `mixAudioForExport()` | `audio-renderer.ts` |
| `mixAudioForExport()` | `audio-renderer.ts` | creates `OfflineAudioContext`, renders to WAV | Web Audio API |
| `exportProjectToMp4()` | `export-controller.ts` | calls `muxToMp4()` | `mp4-muxer.ts` |
| `muxToMp4()` | `mp4-muxer.ts` | creates FFmpeg.wasm instance (blob worker) | `@ffmpeg/ffmpeg` |
| `muxToMp4()` | `mp4-muxer.ts` | writes PNGs + WAV to virtual FS | FFmpeg FS |
| `muxToMp4()` | `mp4-muxer.ts` | runs `ffmpeg.exec([...args])` | FFmpeg WASM |
| `muxToMp4()` | `mp4-muxer.ts` | `ffmpeg.on("progress")` → callback | `export-controller.ts` |
| `muxToMp4()` | `mp4-muxer.ts` | `ffmpeg.readFile("output.mp4")` → Blob | download state |
| `exportProjectToMp4()` | `export-controller.ts` | returns `{ url, type }` | `use-download-state.ts` |
| `use-download-state.ts` | — | dispatches `exportOutput: { url, type }` | `engine-core.ts` (UIState) |
| `engine-hooks.ts` | — | `useDownloadState()` reads `state.ui.exportOutput` | `download-progress-modal.tsx` |
| `download-progress-modal.tsx` | — | `isCompleted = progress===100 && !!output?.url` | Download button enabled |
| `download-progress-modal.tsx` | — | `handleDownload()` calls `download(url, filename)` | `download.ts` |
| `download.ts` | — | creates `<a>`, sets `href = blob URL`, `click()` | browser saves file |

### Progress Stages

| Stage | Range | What Happens |
|-------|-------|-------------|
| `preparing` | 0% | Snapshot creation, abort check |
| `rendering-frames` | 0%→30% | Frame-by-frame canvas capture (PNG) |
| `encoding-audio` | 30%→35% | OfflineAudioContext offline render → WAV |
| `muxing` | 35%→95% | FFmpeg.wasm writes frames + audio → MP4 |
| `done` | 100% | Blob URL ready, Download button enabled |

### Key Design Decisions

| Decision | Why |
|----------|-----|
| **Snapshot isolation** | Export reads a frozen copy — never touches live editor state, no playhead jumping, no undo pollution |
| **Direct canvas capture** | `canvas.toBlob("image/png")` instead of html-to-image — avoids DOM serialization and webpack blob URL interception |
| **Self-contained blob worker** | Inlines FFmpeg worker code (~170 lines) with `/* webpackIgnore: true */` — bypasses webpack's URL rewriting |
| **`safeCleanup()` pre-flight** | Wipes stale FFmpeg FS files from failed prior exports at start of every mux — prevents `ErrnoError: FS error` |
| **`-preset ultrafast -crf 23`** | ~3-5x faster than `medium`/`crf 18` — acceptable quality tradeoff for web-based tool |
| **10-minute timeout** | Prevents FFmpeg hangs on complex projects |
| **`ffmpeg.on("progress")`** | Forwards FFmpeg's internal encoding progress (35%→95%) so UI doesn't appear stuck |
| **`setInterval` elapsed timer** | Ticks every second during long exec so UI timer stays responsive |
| **Blob URL direct download** | `<a>` element + `URL.createObjectURL()` — no fetch roundtrip, no double memory |
| **`isCompleted` guard** | Download button only appears when `progress === 100 && !!output?.url` — prevents premature download |
| **z-[300] dialog** | Above navbar's z-[200] — prevents z-index stacking issues |

### Known Limitations

1. **Stale media blob URLs** — clip `details.src` are blob URLs from upload time; may be stale after page reload (frames render blank, non-fatal)
2. **No transitions/effects in frame capture** — ClipRenderer is simplified; complex transitions, effects, masks may not render accurately
3. **Single export at a time** — no batch/export queue
4. **Memory-intensive** — all PNG frames held in memory simultaneously; large projects (>10 min) may hit browser memory limits

---

## Native Export Runtime (Rust Sidecar)

> [!NOTE]
> **High-Performance Export:** A Rust-based sidecar binary that connects to the editor via WebSocket+HTTP to perform hardware-accelerated MP4 exports. Decodes media natively, evaluates the full effect/transition pipeline, and encodes with system codecs — bypassing browser WASM limitations.

The native export runtime is a Rust sidecar that the video editor discovers and communicates with via a local WebSocket connection. When available, it handles all export rendering natively — decoding media via system FFmpeg, evaluating effects/transitions via Rust, and encoding the final MP4 — leaving the browser free for editing.

### Architecture Overview

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        VIDEO EDITOR (Browser)                            │
│                                                                          │
│  use-native-runtime.ts ←→ native-export-adapter.ts ←→ Export Snapshot   │
│       (detection)           (WebSocket bridge)         (frozen state)    │
└──────────────────────────┬──────────────────────────────────────────────┘
                           │  WebSocket ws://127.0.0.1:9876
                           │  HTTP   http://127.0.0.1:9877
                           ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                   NATIVE EXPORT RUNTIME (Rust)                           │
│                                                                          │
│  ┌────────────┐  ┌──────────┐  ┌──────────┐  ┌───────────┐             │
│  │  runtime/  │→ │ eval/    │→ │ renderer/│→ │ encoder/  │→ output.mp4 │
│  │  job.rs    │  │ clip_    │  │ lib.rs   │  │ encoder.rs│             │
│  │  session.rs│  │ eval.rs  │  │ compositor│  │           │             │
│  │  server.rs │  │ trans-   │  │ shaders/  │  │           │             │
│  │            │  │ ition_   │  │           │  │           │             │
│  │            │  │ eval.rs  │  │           │  │           │             │
│  └────────────┘  └──────────┘  └──────────┘  └───────────┘             │
│        │               │              │             │                    │
│        ▼               ▼              ▼             ▼                    │
│  ┌────────────────────────────────────────────────────────────────┐     │
│  │                    decoder/ (decode_frame_sync)                  │     │
│  │  raw media → RGBA frames via FFmpeg sys bindings               │     │
│  └────────────────────────────────────────────────────────────────┘     │
│  ┌────────────────────────────────────────────────────────────────┐     │
│  │                  audio_mixer/ (audio mixdown)                    │     │
│  │  multi-track audio → PCM via FFmpeg sys bindings               │     │
│  └────────────────────────────────────────────────────────────────┘     │
└─────────────────────────────────────────────────────────────────────────┘
```

### Bridge (Editor → Runtime)

| Component | File | Purpose |
|-----------|------|---------|
| **Runtime Detection** | `hooks/use-native-runtime.ts` | WebSocket hello protocol, event-driven detection on mount/visibilitychange/click |
| **Export Adapter** | `render/native-export-adapter.ts` | SHA-256 asset upload, snapshot submission, progress streaming, download result |
| **Feature Config** | `native-export/config.ts` | Rollout stages: enabled/disabled, installer availability, dev mode |
| **Setup Modal** | `native-export-setup-modal.tsx` | Guides user to start the runtime binary |
| **Export Router** | `hooks/use-native-runtime.ts:routeExport()` | Auto-routes to native if runtime connected, falls back to browser export |
| **Download Store** | `store/use-download-state.ts` | `runNativeExport()` calls adapter, manages abort/reconnect, falls back to browser |

**Bridge Flow:**
1. Editor detects runtime via WebSocket `hello` / `hello_ok` handshake
2. User clicks Export → `routeExport()` picks `backend: "native"` if runtime is compatible
3. `tryNativeExport()` serializes snapshot, uploads media assets (deduped by SHA-256), sends job via WebSocket
4. Runtime streams progress events back → editor shows progress modal
5. Runtime returns MP4 as downloadable blob

### Rust Crates

The native export runtime is organized into 7 crates:

| Crate | Purpose | Key Files |
|-------|---------|-----------|
| **`runtime/`** | Main binary, WebSocket server, job orchestration | `server.rs`, `job.rs`, `session.rs`, `main.rs` |
| **`evaluation/`** | Clip evaluation, transition time model, effect parameter resolution | `clip_eval.rs`, `transition_eval.rs`, `mod.rs` |
| **`renderer/`** | Effect pipeline, transition compositing, additive-dissolve blend | `lib.rs`, `compositor.rs`, `shaders/` |
| **`decoder/`** | FFmpeg-based video decoding, frame extraction, EOF safety | `lib.rs`, `ffmpeg.rs` |
| **`encoder/`** | MP4/H.264 encoding, output muxing | `encoder.rs` |
| **`audio_mixer/`** | Multi-track audio mixdown via FFmpeg | `lib.rs` |
| **`types/`** | Shared types, protocol messages, snapshot schema | `lib.rs` |

### Pipeline Stages

| Stage | Crate | Description |
|-------|-------|-------------|
| 1 | `runtime/` receives snapshot | WebSocket message with frozen editor state |
| 2 | `evaluation/` computes timing | Handle-aware overlap window for transitions, trim compensation |
| 3 | `decoder/` decodes frames | `decode_frame_sync()` with retry+clamp for near-EOF safety |
| 4 | `renderer/` applies effects | Effect chain: transform → crop → color grading → compositing |
| 5 | `renderer/` blends transitions | Additive-dissolve (A + B*progress) and cross-fade with linear sRGB |
| 6 | `audio_mixer/` mixes audio | Multi-track PCM mixdown via FFmpeg |
| 7 | `encoder/` encodes MP4 | H.264 video + AAC audio → final MP4 |
| 8 | `runtime/` streams result | HTTP endpoint for editor to download completed MP4 |

### Key Design Decisions

| Decision | Why |
|----------|-----|
| **WebSocket for control, HTTP for data** | Real-time progress + binary blob download on separate ports |
| **SHA-256 asset dedup** | Avoid re-uploading same media files across exports |
| **Native FFmpeg bindings** | Full codec support, hardware decode, no WASM size/memory limits |
| **Handle-aware transition window** | Correctly computes overlap considering left/right handles and trim offsets |
| **Additive-dissolve in linear sRGB** | Matches WebGL preview shader exactly for pixel-match parity |
| **Decoder EOF safety** | 3 retries + 3x-frame-duration clamp + gray frame fallback prevents crashes |
| **Single-flight detection** | At most one runtime check in flight at a time via `use-native-runtime.ts` |
| **Explicit schema version** | `SCHEMA_VERSION = 1` in adapter ensures backward compat |

### File Structure

```
native-export-runtime/
├── Cargo.toml                     # Workspace root
├── crates/
│   ├── runtime/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── main.rs            # Binary entry point
│   │       ├── server.rs          # WebSocket + HTTP server
│   │       ├── job.rs             # Job lifecycle, frame time computation
│   │       └── session.rs         # Client session management
│   ├── evaluation/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── clip_eval.rs       # EvaluatedClip, effect/transform resolution
│   │       └── transition_eval.rs # Handle-aware overlap, trim compensation
│   ├── renderer/
│   │   ├── Cargo.toml
│   │   ├── compositor.rs          # Frame compositing, blend modes
│   │   ├── shaders/               # GLSL-like shader modules
│   │   └── src/
│   │       └── lib.rs             # Effect pipeline, additive-dissolve blend
│   ├── decoder/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── lib.rs             # DecodeFrameSync, retry+clamp safety
│   ├── encoder/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── encoder.rs         # H.264/AAC MP4 encoding
│   ├── audio_mixer/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── lib.rs             # Multi-track audio mixdown
│   └── types/
│       ├── Cargo.toml
│       └── src/
│           └── lib.rs             # Shared types, protocol, snapshot schema
```

### Completed Phases

| Phase | Description | Status |
|-------|-------------|--------|
| **Phase 0** | Diagnostic instrumentation (NATIVE_DIAG env var, reproducer-capture.ts, WebGL readPixels, Rust diag dumps) | ✅ |
| **Phase 1** | Transition time model — handle-aware window computation, trim compensation in `transition_eval.rs` + `clip_eval.rs` | ✅ |
| **Phase 2** | Additive-dissolve blend — A + B*progress in linear sRGB, ported from WebGL shader | ✅ |
| **Phase 3** | Decoder safety — EOF detection, overshoot clamp, gray frame fallback | ✅ |
| **Phase 4** | Extract parity verification — comparing Preview vs Native RGBA pixel output | 🔄 |

### Editor Integration

```
video-editor/src/features/editor/
├── hooks/
│   └── use-native-runtime.ts          # Runtime detection + export routing
├── native-export/
│   └── config.ts                      # Feature flags, installer URLs
├── native-export-setup-modal.tsx      # Setup instructions modal
├── navbar.tsx                         # Export menu integration
├── render/
│   ├── native-export-adapter.ts       # WebSocket bridge, asset upload, job submission
│   └── shared/
│       └── reproducer-capture.ts      # Diagnostic capture for pixel-match verification
└── store/
    └── use-download-state.ts          # runNativeExport() orchestrator
```

---

## Deep Dive: Internal Systems (Code-Level Reference)

> This appendix is derived by **reading the source code** — not marketing copy. It documents the exact data models, registries, execution paths, and handoff protocols of every major subsystem, including the minute details (how effects/transitions/keyframes/captions are stored and applied, what every cache and registry does, and which technology does what).

---

### A. Engine Store & Domain Model (`src/features/editor/engine/`)

**The store is NOT Zustand/Redux.** `engine-core.ts` implements a hand-rolled `EngineStore` class:
custom reducer + `dispatch(command)` + `subscribe(listener)` + `beginBatch()/endBatch()` for undo grouping.
React binds to it via `EngineProvider` + `useEngineSelector<T>(selector)` with shallow-equality re-render gating.

**`Project` root state fields:**

| Field | Contents |
|---|---|
| `sequences` | Timeline sequence definitions (`duration`, `fps`, `canvas`, `trackIds`, `background`) |
| `tracks` | Track list — `type` (video/audio/text/caption/overlay/motion-graphic), `group` (subtitle/text/video/audio), `order`, `locked/muted/hidden`, `pairedTrackId` (stable V↔A pairing, not name-derived) |
| `clips` | All clip records (see `Clip` below) |
| `assets`, `effects`, `transitions`, `captions`, `keyframes`, `markers` | Registry maps |
| `keyframesByClip` | `Record<clipId, Record<property, KeyframeTrack>>` |
| `uploads`, `folders`, `mediaAssets` | Project-bin media (with `MediaProbeResult`, `PersistStatus`, `assetRef`, `decodeStrategy`) |
| `fonts`, `compactFonts` | Font library state (`name`/`family`/`postScriptName`/`url`/`category`) |
| `globalGrading` | Global color grade (`enabled` + `params`) |
| `timelineMarkers` | Marker list |
| `ui` | Playhead, selection, zoom, scroll, active tool, workspace (`edit`/`color`), scopes toggle, crop state, export/download state, folder state, rotoscope panel state |

**`Clip` data model** (the single most important shape — every feature hangs off it):

| Field | Meaning |
|---|---|
| `type` | `video \| audio \| image \| text \| caption \| transition \| shape \| overlay \| colormatte \| adjustment \| motion-graphic` |
| `display {from,to}` | Timeline position (ms) |
| `trim {from,to}` | Source media window (ms) |
| `transform` | `{x, y, scaleX, scaleY, rotate(deg), opacity(0–1), flipX, flipY, anchorX, anchorY}` — opacity lives **only** here (`details.opacity` is never written by the engine) |
| `details` | Per-clip-type property bag (text content, font, caption words, crop, etc.) |
| `appliedEffects` | `AppliedEffect[]` = `{id, kind, params, enabled}` — **this is how effects are stored** |
| `effectIds` | Ordered effect instance ids (drives reorder UI) |
| `keyframeIds` | Keyframe track references |
| `metadata`, `linkGroupId` | Linked-clip group id (linked clips move/enable together) |
| `sourceFps`, `sourceDuration` | Frame-accurate mixed-FPS conform data |
| `label` | Clip label color |
| `isMerged`, `mergedClipData` | Compound/merged clip support (children preserved) |
| `isRotoscopeSubject`, `rotoscopeSourceTrackId`, `rotoscopeMatteSetId`, `rotoscopeMatteVersion` | Rotoscope integration stamps (client-side; matte stored in IndexedDB) |
| `audioSourceType` | `extracted \| standalone \| generated \| voiceover \| imported` (via `details`) |

**Command catalog** (~70 `EditorCommand` types in `commands.ts`) — grouped:
- **Media/clip:** `ADD_CLIP`, `CLONE_CLIP`, `UPDATE_CLIP`, `DELETE_CLIP`, `MOVE_CLIP`, `SPLIT_CLIP`, `TRIM_CLIP`, `LINK_CLIPS`/`UNLINK_CLIPS`, `MERGE_CLIPS`/`UNMERGE_CLIP`, `CLONE_CLIP_TO_NEW_LANE`, `SET_CLIP_LABEL`, `SET_CLIP_ROTOSCOPE_FLAGS`
- **Effects:** `APPLY_EFFECT`, `UPDATE_EFFECT`, `REMOVE_EFFECT`, `TOGGLE_EFFECT`
- **Transitions:** `APPLY_TRANSITION`, `UPDATE_TRANSITION`, `REMOVE_TRANSITION`
- **Keyframes:** `SET_KEYFRAME_TRACK`, `REMOVE_KEYFRAME_TRACK`, `CLEAR_KEYFRAMES_FOR_CLIP`
- **Timeline:** `ADD_TRACK`, `REMOVE_TRACK`, `INSERT_TRACK_ABOVE/BELOW`, `UPDATE_TRACK`, `SET_PLAYHEAD`, `SET_MARK_IN/OUT`, `CLEAR_MARKS`, `SET_FPS`, `SET_ZOOM`, `SET_SCROLL`, `SET_TOOL`, `SET_CANVAS`, `SET_BACKGROUND`
- **Project/media:** `ADD_UPLOAD`, `REMOVE_UPLOAD`, `UPDATE_UPLOAD`, `ADD_FOLDER`, `MOVE_FILE_TO_FOLDER`, `RENAME_FOLDER`, `REMOVE_FOLDER`, `ADD_MEDIA_ASSET`, `SET_FONTS`, `SET_COMPACT_FONTS`, `SET_GLOBAL_GRADING`
- **Meta:** `UNDO`, `REDO`, `CLEAR_ALL`, plus crop/export/UI-state setters

**Supporting engines:** `keyframe-engine.ts` (interpolation + time-remap LUT), `snap-engine.ts` (magnetic snapping), `trim-engine.ts` (edge trim), `drag-engine.ts`, `time-scale.ts` (ms/px/frame), `transition-overlap.ts`, `transition-context.ts`, `transition-instance.ts`, `texture-state-machine.ts`, `legacy-state-adapter.ts`/`migration-adapter.ts`.

**UI state stores** (`src/features/editor/store/`): `use-layout-store` (sessionStorage), `use-font-library`, `use-keyframe-store`, `use-preset-store`, `use-crop-store`, `use-folder`, `use-download-state`, `use-data-state`, `use-store` — all custom hooks on top of the Engine Store.

### B. Effect System — Storage & Application (`data/video-effects.ts`, `render/effect-executor.ts`, `render/color-grading-*.ts`)

**How effects are stored:** each clip holds `appliedEffects: AppliedEffect[]` where `AppliedEffect = { id, kind, params, enabled }`. `params` is a flat or dotted-key record (nested keys like `"basicCorrection.whiteBalance.temperature"` are supported by the `p()` helper). Applying an effect dispatches `APPLY_EFFECT`, tweaking dispatches `UPDATE_EFFECT`, removal/disable use `REMOVE_EFFECT`/`TOGGLE_EFFECT`, and the effect list is ordinal (reorderable via `effect-reorder-list.tsx`).

**How effects are applied (4 execution modes):**

| Mode | Mechanics | Used by |
|---|---|---|
| **CSS** | Each `VideoEffectDef` exposes `buildFilter(params)` returning `{filter, style?}` — all enabled effects are merged into one CSS `filter` string on the clip's container via `applyEffectsToStyle()` | Levels, Lighting, Distort family, Tint, Video Limiter, Posterize… |
| **WebGL2** | `EffectExecutor` uploads the frame as a texture and runs per-effect GLSL passes; **Lumetri / ASC CDL / Tint route through `ColorGradingEngine`** (float textures + `EXT_color_buffer_float` + `OES_texture_float_linear`, linear-light processing) | Brightness, Contrast, Saturation, Gaussian/Directional/Camera Blur, Sharpen, Extract, Color Balance, ASC CDL, Lumetri |
| **WebGPU** | Reserved next-gen mode (declared in `EffectExecutionMode`) | (future AI effects) |
| **Canvas2D** | Fallback path for legacy browsers | All effects when GPU unavailable |

Execution profile selection is **per-effect** via `getExecutionProfile(complexity)` returning `EXECUTION_PROFILES.css | webgl | webglAdvanced` — each profile carries `preferred`, `fallback[]`, `supportsKeyframes`, `complexity`, `estimatedMemory` (webgl ≈ 16 MB estimated GPU budget).

**GPU-capable kinds (18):** `lumetri-color`, `asc-cdl`, `brightness-contrast`, `brightness`, `contrast`, `saturation`, `hue-rotate`, `sepia`, `invert`, `gaussian-blur`, `camera-blur`, `directional-blur`, `reduce-interlace-flicker`, `unsharp-mask`, `color-balance`, `tint`, `extract`, `sharpen` (all others execute via CSS filter composition).

**Color-grading pipeline order** (`color-grading-pipeline.ts` + `color-grading-engine.ts`): linearization (sRGB→linear) → basic correction → color wheels → curves → HSL secondary → vignette → gamma (linear→sRGB). ASC CDL math (`grading/asc-cdl.ts`) implements the standard Slope/Offset/Power triple per channel; tint has a Canvas2D fallback.

**Text/caption effects:** effects on text/caption clips are merged with the clip's existing `details.effects` via `panels/utils/per-word-effects.ts` `mergeEffects()` so per-word/per-clip shadow/glow/stroke never clobber each other.

**Adjustment layers:** an `adjustment` clip's applied effects flow to **every overlapping video clip on every video track in both directions** (Premiere/FCPX behavior) via `AdjustmentLayerContext`.

### C. Transition System — Data Model, Rendering & DOM Handoff

**Canonical runtime registry:** `render/transition-shaders.ts` exports `TRANSITION_SHADERS` — **106 GLSL shader kinds across 13 families** (Dissolve 8, Wipe 16, Slide/Push 5, Iris 5, Zoom 1, Page Peel 2, FI Animation 9, FI Distortions 9, FI Essentials 16, FI Lights & Blurs 11, FI Smart Tools 4, FI Transformers 12, Immersive/VR 8). Two entries are aliases (`cross-dissolve`→`fade`, `circle`→`iris-round`). The panel catalog `data/video-transitions.ts` carries 39 fully-described definitions (`id`, `kind`, `name`, `category`, `controls[]`, `defaultDuration`, `hasDirection`, `preview`) which map onto these kinds. `REGISTERED_TRANSITION_KINDS = Object.keys(TRANSITION_SHADERS)` is what the composition actually filters on.

**Transition data model** (`Transition` in `engine-core.ts`): `{ kind, outgoingClipId, incomingClipId|null, placement: IN|OUT|BETWEEN, durationMs, alignment: center|start|end, easing: linear|ease-in|ease-out|ease-in-out|ease-in-out-cubic, params, reverse, handles: {leftAvailableMs, rightAvailableMs, warning} }`. A `TransitionSource` is either a real `clip` or explicit `black` (IN/OUT edges never pretend black is a clip).

**Overlap math:** `engine/transition-overlap.ts` `computeTransitionOverlap(alignment, durationMs, cutTime, outgoing, incoming)` produces handle-aware `presentationWindow` (`renderWindow` + handles); `transitionIntervalMs()` computes the interval for IN/OUT edges. During render, both clips have their `display`/`trim` **adjusted canonically** via `buildAdjustedOutgoing`/`buildAdjustedIncoming` (`transition-context.ts`) so handles stay source-accurate and trim is compensated.

**WebGL rendering pipeline:**
1. `WebGLTransitionCompositor` (mounted early per active transition) pre-warms the WebGL2 `TransitionEngine` and off-screen videos *before* the overlap so first frame is instant.
2. Frames are uploaded into **reusable texture slots** (`uploadToSlot`) — avoiding ~24 MB/frame GPU allocation churn; uniform locations are cached per program; shaders are lazy-compiled.
3. `TransitionEngine` renders the fullscreen-quad fragment shader into a **ping-pong FBO**; `u_progress` is *eased before* reaching the shader (`applyEasing`: linear/ease-in/ease-out/ease-in-out/ease-in-out-cubic/spring).
4. Shared GLSL header provides Rec.709 luma, sRGB↔linear conversion helpers, `hash()`/`noise()`. Dissolves blend in **linear light** (`mixLinear`); additive dissolve literally computes `linearA + linearB × progress` (Premiere-accurate bloom/clip).
5. `TextureStateMachine` tracks outgoing/incoming slots (`loaded`/`ready`/`decoding`/seeks); `onFirstFrame` fires only when `hasRenderedFirstFrame` (both slots rendered) — that gates `compositorReady`.

**DOM handoff protocol (the black-screen fix):** `getClipTransitionVisibility` (`player/clip-transition-visibility.ts`) returns `{opacity: 0}` for incoming B / outgoing A **only after `compositorReady`**; while the compositor has no valid canvas frame both DOM clips stay visible so the transparent canvas never shows black (`composition.tsx` applies the override, canvas `position:absolute; inset:0; zIndex:10` paints above clip fills). At the far end, the compositor **holds progress=1** (`holdAtEnd`) until DOM B's displayed frame matches the authoritative boundary source time within one frame (`onBoundaryFrameReady`) — then the canvas is cleared and DOM B takes over. **The canvas is never cleared mid-playback just because a frame wasn't ready — last valid frame is held.**

**CSS fallback:** for the simple kinds, `composition.tsx` `transitionBlendMap` applies opacity/clip-path/translateX CSS blending (`data/transitions.ts`: `none`, `fade`, `slide`, `wipe`, `flip`, `clockWipe`, `star`, `circle`, `rectangle`). Only WebGL-registered kinds use the compositor.

### D. Keyframe System (`engine/keyframe-engine.ts`, `engine/property-registry.ts`, `store/use-keyframe-store.ts`)

**Storage:** `Project.keyframesByClip[clipId][property] = KeyframeTrack { property, keyframes: Keyframe[], defaultValue }`. `Keyframe = { id, time(ms from clip start), value, interpolation, handles? }`. The clip also carries `keyframeIds`; tracks are added/removed via `SET_KEYFRAME_TRACK` / `REMOVE_KEYFRAME_TRACK` / `CLEAR_KEYFRAMES_FOR_CLIP`.

**Property identity (`property-registry.ts`):** built-in clip properties keep frozen legacy ids (`opacity`, `positionX`, … — 19 total incl. volume, quick adjustments, crop edges, `timeRemap`). Effect parameters use canonical paths **`effect.{effectInstanceId}.{paramPath}`** (paramPath may be dotted for nested Lumetri keys). Definitions derive from each effect's `EffectControl.animatable` schema — the engine hard-codes no effects. Booleans/enums are **discrete** (hold-only); numbers interpolate; colors interpolate per-channel in sRGB.

**Sampling math:** `sampleKeyValue(track, timeMs)` sorts lazily (sorted-check + binary search), holds first/last values outside the range, finds the surrounding pair, normalizes `t`, and for bezier solves the cubic with an 8-iteration Newton–Raphson `solveCurveX`. Per-segment interpolation: outgoing keyframe wins. Duplicate timestamps: last wins.

**Time remapping:** speed curves convert via trapezoidal integration into a pre-computed `Float64Array` Source Time LUT for O(1) per-frame sampling.

**Runtime application:** the RAF driver (`use-keyframe-playback.ts`) samples every animated clip once per frame (dirty-checked on time + store version): transform tracks become patches pushed through `TransformOverrideContext`; `effect.*` tracks become `EffectRuntimeParams` pushed through `EffectParamOverrideProvider`; player items merge overrides over static params via `mergeEffectParams()` for both GPU uniforms and CSS filters. Volume/adjustment/crop values sample at render time via `sampleRuntimeClipValues()`. Clip-local time comes from `engine/clip-time.ts` (player frame while playing, logical playhead while paused).

**Editor UI:** dynamic Keyframe Panel (registry-driven discovery grouped motion/crop/audio/adjustments/effects, stopwatch add/remove at playhead, prev/next navigation, Premiere-style write-through editing), draggable bezier graph editor, graph strip, timeline lane, and a generic per-parameter stopwatch on every animatable effect control (`effect-keyframe-control.tsx`). Multi-select + cross-panel focus via `use-keyframe-selection.ts`. Undo batching: one drag = one history entry.

**Export parity:** `snapshot-canonicalize.ts` passes `effect.*` paths through verbatim to the native runtime's `effect_eval.rs`; handles survive editor → snapshot → wire protocol. Per-property status matrix: `Issues/keyframe_property_matrix.md`.

### E. Caption System Deep Dive (`data/caption-templates.ts`, `player/animated/`, `panels/`, `utils/captions.ts`)

**30 caption style templates** grouped into **8 categories** — neon (4): Kalakar Glow, Kalakar, Deep Glow, Kalakar Word; **bold (9):** Kalakar Shadow, Hormozi Style, Double Trouble, Devin Jatho, Black Punch, Tabahi, Seedha Saadha, Ziada, Mota; **minimal (6):** Ali Abdaal, Clean Motion, Clean Glow Style, Kalakar Clean, Dull, Search Bar; **viral (7):** Bubble Style, Editing Skool, Mr Beast Style 1/2, Highlighted Word, Zero Gravity, Iman Gadzhi; **cinematic (1):** Top Up; **creator (1):** Delhi; **retro (1):** Pixelated Word; **glass (1):** Liquid Glass.

Each `CaptionTemplate` schema (`caption-template-types.ts`) declares: `typography` (fontFamily/weight/size/lineHeight/letterSpacing/textTransform/fontStyle), `layout` (align/padding/borderRadius/maxWidth/lineGap), `colors` (text/background/highlight/secondary/muted/glow), `effects` (shadow/glow/stroke/blur/backdropBlur), `wordBehavior`, and `animation`.

**Word behavior modes (12):** `plain`, `keywordHighlight`, `currentWord`, `bubbleHighlight`, `blurInactive`, `splitBlocks`, `doubleLine`, `singleWordPunch`, `retroPixel`, `glass`, `travellingPill`, `stackedLines`.

**Entry animation types (11):** `none`, `fadeIn`, `slideUp`, `scalePop`, `bounce`, `pulseGlow`, `wordReveal`, `karaoke`, `typeIn`, `slideUpImpact`, `staggeredLineReveal`.

**Power-word "break" layout:** when `wordBehavior.layoutMode = "break"`, the renderer splits the caption into **3 lines with the power word centered** and surrounding words at `breakRowScale` (0.6 default); `breakMode` is `splash` (offset rows) or `centre` (shared center axis). `isolatePower` / `balance` toggle further layout control.

**Auto-caption generation (`utils/captions.ts`):** the backend's word-level transcript `{word, start, end, confidence}` is measured on a temp `canvas 2D` context for line-breaking, then `generateCaption()` creates real Timeline caption clips with per-word `{word, start, end}` (ms), `linesPerCaption`, caption scale 0.85, and default colors (appeared `#FFFFFF`, active `#50FF12`, activeFill `#7E12FF`). The modal accepts Language (en/hi/hinglish), Words-per-sentence (1–8), and Power Level (Light/Medium/Aggressive).

**Per-word manipulation:** captions expose appeared/active/activeFill/keyword/preserved colors per word; the Subtitle panel supports caption→line→word→multi-word (Shift+click) selection; edits broadcast to all selected caption clips ("multi-clip editing"). The caption rendering contract is cross-checked by `specs/` fixtures (`current-word`, `keyword-highlight`, `glass-mode`, `karaoke`, `kitchen-sink`, …) and the export-parity harness.

### F. Media Import, Decoding & Preview Cache (`media/`, `render/preview-cache/`)

**Universal import & probing:** `media/import-pipeline.ts` runs three probe providers and merges results via `probe-manager.ts`: **MediaInfo.js WASM** (`mediainfo-runtime.ts`, bundled in `public/mediainfo/`), **native ffprobe** (`native-probe.ts`, over the local runtime bridge), and **browser probe** (`browser-probe.ts` + `magic-bytes.ts` magic-byte sniffing). Output maps to `MediaProbeResult` via `media-info-mapper.ts` and is used for decode-strategy selection (`decode-session.ts`, `browser-decoding.ts`, `capability-registry.ts`, `format-profiles.ts` codec/container profiles). Uploaded media is persisted into the **OPFS media store** (`opfs-media-store.ts`, content-addressed via `hashing.ts`, `asset-ref.ts`/`asset-resolver.ts`) with background jobs (`background-jobs.ts`); server routes handle pre-signed uploads (`/api/uploads/presign`, `/url`).

**Proxy media (WebCodecs):** `render/proxy-generator.ts` transcodes originals to lower-res MP4s with hardware `VideoDecoder` → `VideoEncoder` and **MP4Box.js** muxing, stored in OPFS as `/proxies/{assetId}-{w}x{h}.mp4` with 1s keyframe intervals; skipped (with quality-tier downscale) when WebCodecs is unavailable.

**Preview cache tiers** (`preview-cache/preview-tiers.ts`): `proxy` (480p @800 Kbps, 2-min segments, 200 min cap, OPFS), `low` (854p @2 Mbps), `medium` (1280p @5 Mbps), `high` (1080p @120 Mbps near-lossless, 15s segments), `export`. **Auto-tiering** picks the tier from timeline duration + clip density.

**Segment bake pipeline:** a priority **render queue** (`render-queue.ts`, min-heap keyed by `priority: playhead > visible > workarea > background` then distance-to-playhead, fully abortable) drives the **segment bake host** (`segment-bake-host.ts`) — segments render via OffscreenCanvas baking (`segment-render.tsx`) and are stored in IndexedDB/OPFS. Cache identity is a **composition hash** (`use-clip-cache.ts` + `invalidate-rules.ts`, `CacheState: missing|baking|ready|stale|invalid`), with a `FidelityPolicy` (`draft` Canvas2D vs `high-quality` Remotion). The **PlaybackCoordinator** + boundary state machine hand off between live Remotion and the cached `<video>` overlay (`renderer-selector.ts`) without black frames or dual-writer conflicts. The timeline's **Preview Cache Bar** visualizes cached regions.

### G. Export Systems (Browser + Native Runtime + Parity)

**Browser export pipeline:** `evaluateSceneAtTime()` (canonical evaluator shared with preview) → `buildRenderInstructions()` → `CanvasRenderer` draws per `RenderInstruction` → `PngFrameEncoder` (`toBlob`) → **OfflineAudioContext** sample-accurate mix → **FFmpeg.wasm** MP4 mux. A **render queue panel** (`render-queue-panel.tsx`) tracks `JSON`/`MP4` progress.

**No-documentation-needed internals that matter:** the render path is duplicated-free — `render/shared/` holds `scene-ir.ts` (Scene IR nodes incl. audio), `compile-scene.ts`/`compile-cache.ts` (`computeNodeHash`), `frame-evaluator.ts`, `render-instruction-builder.ts`, `renderer-backend.ts`/`renderer-interface.ts`/`renderer-contract.ts`/`capability-registry.ts` (Canvas2D vs WebGL renderer selection), `resource-manager.ts`, `snapshot-validator.ts` (rejects `blob:` URLs), `evaluation-trace.ts`, `export-tracer.ts`, and `revision-token.ts`. Preview/export **parity** is enforced by `parity-validation.ts`, `parity-dashboard.ts`, `golden-harness.ts` (captures golden manifests) and `tests/transitions/golden/*` suites.

**Local pre-render ("Render (Local Pre-render)"):** `render/local-render.ts` plays each clip in an off-screen `<video>`, draws every frame to a canvas, and records via `MediaRecorder` → flat `video/webm` (VP9→VP8 fallback). Captions are baked with their text + keyframe animation; the original asset stays on `details.originalSrc` for "Restore Unrendered". After baking, playback is a flat-video read — no per-frame effect cost.

**Native Export Runtime (Rust sidecar):** a `#[workspace]` of **16 crates** — `protocol`, `runtime` (WebSocket server on `tokio` + `tokio-tungstenite`), `decoder` (symphonia + image + ffmpeg CLI), `renderer`, `gpu` (wgpu), `encoder` (RGBA framebuffer store), `audio` (symphonia + **rubato** resampling), `muxer` (mp4 crate + ffmpeg), `snapshot` (normalization/validation), `capabilities` (GPU detection), `evaluation`, `effects`, `preflight`, `render-graph`, `forensic`, plus `tests`. Wire protocol JSON schemas live in `protocol-schema/` (`messages.schema.json`, `snapshot.schema.json`); the browser talks over `WebSocket` via `sdk/runtime-client.ts` (TypeScript SDK, `minimumProtocolVersion: "1.0"`). `[VERIFY-1..4]` diagnostics gate each stage (snapshot valid → assets decoded → frames rendered → MP4 created).

### H. Color Grading Workspace & Video Scopes (`panels/color-workspace/`, `panels/video-scopes/`)

The `color` workspace swaps the edit UI for a **DaVinci-style suite** (20 modules): `BasicCorrection` (temperature/tint/exposure/contrast/highlights/shadows/whites/blacks), `ColorWheels` (Lift/Gamma/Gain shadows-midtones-highlights + comparison view + face detection), `Curves` (RGB + per-channel + HSL curves), `HSLSecondary` (hue/sat/luma range qualifier + denoise + blur + secondary corrections), `Qualifier`, `Limiter`, `Vignette`, `LutTool` (LUT file/toolbox), `ASC CDL`, `Creative` (looks: Cinematic/Vintage/B&W/Vibrant/Muted/Film/Warm/Cool + faded film + sharpen), `Inspector`, **node graph** (grading nodes composition), `layer-grade-stack`, `embedded-scopes`, `scopes-grid`, `preview-surface`, `mini-timeline`, `tool-rail`, `transport`, `viewer-bar`. HSL sampling is driven by the eyedropper (`hsl-eyedropper-context.tsx`). Global grade (`globalGrading`) applies project-wide; per-clip Lumetri applies via the effect.

**Video scopes math** (`panels/video-scopes/compute-scopes.ts`, `render-scopes.ts`): **waveform** = 2D density map (columns × 256 luma bins, every pixel plotted → "cloud" rendering), **RGB parade** = per-channel density maps, **vectorscope** = raw U/V pairs in **Rec.709** (`U = 0.492·(B−Y)`, `V = 0.877·(R−Y)`) for polar plotting, **histogram** = 256 bins/channel (R, G, B, Luma).

### I. Rotoscope Integration (`features/editor/rotoscope/`)

Rotoscope is **fully client-side** (a port of `rotomask-web-main`): the menu / Window / navbar "Rotoscope" buttons open `RotoscopePanel`, which runs MediaPipe Selfie Segmentation in a Web Worker (WASM from CDN) and persists per-frame alpha mattes in IndexedDB. "Apply to timeline" (`applyRotoscopeToTimeline`) inserts a new **Rotoscope subject** clip on a track immediately above the source video, carries the source segment's in-point so the cutout lines up, hides the original segment, and stamps `isRotoscopeSubject` + `rotoscopeMatteSetId` + `rotoscopeMatteVersion`. The shared renderer (`player/items/roto-subject.tsx`) composites the matte onto a `<canvas>` via `destination-in` for live preview, preview-cache bakes, and export-v2. "Send text behind rotoscope subject" (`SET_TEXT_BEHIND_ROTOSCOPE`) relinks text/subtitle tracks below the subject. There is no Python/backend for rotoscope.

### J. Diagnostics & Observability (`utils/debug-logger.ts`, `render/diagnostics.ts`, `render/*-monitor.ts`)

The editor ships a full observability stack used on every device: `dbg/dbgThrottled` leveled logging ("comp", "webgl", "timeline", …), `diagLevel` (NONE→FULL), `raf-monitor` (frame-time p50/p95/max), `webgl-tracker` (WebGL resource/draw-call auditing), `media-monitor` (media element decode + object-URL lifecycle), `transition-debug` (`FrameBudgetDetector`, `transitionPerfStats`, transition traces), `queue-monitor`, and `diagnostics.ts` (session id + failure snapshot emission) with event telemetry. Root planning docs (`DIAGNOSTIC_INSTRUMENTATION_PLAN.md`, `DEBUG_LOGS_CATALOG.md`) map which subsystem logs what at which level.

---

### K. Complete Technology Inventory

**Frontend:** Next.js 16 (App Router) · React 19 · TypeScript 5 · Tailwind CSS 4 (CSS-first tokens) · Radix UI + shadcn/ui (38 primitives) · Biome (lint+format) · **pnpm** (do NOT use `npm install` — lockfile conflict breaks Vercel builds).

**Animation/rendering:** Remotion 4.0.448 (`@remotion/player`, `TransitionsSeries`, `Easing`) · TWGL.js · raw WebGL2 (`backends/webgl.ts`, `transition-engine.ts`) · WebGL1 GPU pipeline (`gpu-video-wrapper.tsx`, ~3665 lines) · Canvas2D · OffscreenCanvas · WebCodecs (`VideoDecoder`/`VideoEncoder`) · MP4Box.js · MediaRecorder (WebM VP9/VP8) · MediaInfo.js WASM · FFmpeg.wasm (`@ffmpeg/ffmpeg` + `@ffmpeg/core`) · html-to-image.

**State/utilities:** custom Engine Store (no Zustand/Redux) · Zustand-free STL-like selectors · `idb-keyval` (IndexedDB) · OPFS · `nanoid`, `lodash`, `remeda`, `zod` (schemas — motion presets + caption templates), `culori` + `tinycolor2` (color), `clsx`/`tailwind-merge`.

**Backend/Runtime:** FastAPI (Python Power-Word Detector, captions only) · Groq API (`whisper-large-v3`, `llama-3.3-70b-versatile`) · WhisperX (`wav2vec2` alignment) · ffmpeg CLI · PyTorch + SAM2 + BiRefNet + RVM + DeepLabV3 + OpenCV. Rust sidecar: tokio, tokio-tungstenite (WebSocket), serde, symphonia (audio), rubato (resample), wgpu (GPU), image, mp4, ffmpeg CLI. (Rotoscope is client-side — MediaPipe in a Web Worker — and uses none of the above.)

**Third-party APIs:** Pexels (stock images/videos · `use-pexels-images`/`use-pexels-videos`), Google GenAI (`@google/genai`), Stripe (`@stripe/stripe-js`), Socket.IO client, ElevenLabs-style voices endpoint (`/api/voices`), Open AI music/SFX preset packs (`data/audio.ts`), Kysely + `pg` (PostgreSQL server layer).

---

**Rendering contract reference:** `specs/RENDERING_SPEC.md` (coordinate system, premultiplied alpha, sRGB→linear grading space, transform matrix `translate × rotate × scale × translate(-anchor)`, crop rect, opacity = `opacity × transition_opacity`, CSS filter math, transition math, keyframe + easing formulas) and `specs/CONTRACT.md` / `specs/canonical-*.schema.json` (canonical text/caption/word schemas + golden fixtures in `specs/canonical-text-schema/goldens/`).
## License

> [!NOTE]
> **Private Project:** This software is proprietary and not open source. All rights reserved.

Private
