# 09. AUTHORITATIVE ENGINE ASSESSMENT

**Document ID:** `EXPEDITION-DOC-09`  
**Investigation Type:** Architectural Unification & State Authority Audit  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical architecture assessment. Present-tense audio claims are superseded: as of 2026-11-09 audio state authority = native `AudioSession` (`octavius-playback/src/audio_session.rs`); the mix is a fixed stereo additive sum of per-clip racks (no buses, no DAW mixer, no sidechain/ducking); the audible path is cpal → (ring → zero-DSP callback); **meters no longer depend on a live AudioContext** (rAF + imperative DOM writes, or the 20 Hz native tap); Rust (`ner-audio`) implements the DSP — the "UI currently relies on browser AudioContext for volume meter visualization" line is historical. **No per-effect CPU costs, dropout rates, underrun telemetry, A/V drift, or min-spec hardware are measured anywhere in this repo.** Only recorded audio cost numbers: the 18.22 s fixture whole-project mix ≈ 2.6 s CPU and the N27 buffer-load logs; hardware unrecorded. FilmCraft's EBU R128 delivery QC is not adopted/implemented.

---

## 1. Current State: Multi-Engine Fragmentation

Historically, Octavius began as a browser-first editing application with all state, reducers, timeline math, and preview rendering executing inside a Next.js / TypeScript frontend (`apps/editor-ui`). Over subsequent development phases, native Rust layers were introduced incrementally:
1. `rust/export` ("NER") was created as a frozen export runtime.
2. `rust/engine` was created to mirror the TypeScript reducer into Rust.
3. `apps/desktop` (Tauri shell) was introduced to wrap the UI and host IPC commands.

This incremental evolution has resulted in **four competing planes of state and execution**:

```mermaid
graph TD
    subgraph CurrentDispersed["Current State: Dispersed Authorities"]
        UI_STORE["Plane 1: TypeScript Store<br/>(engine-core/store.ts)<br/>Maintains local Project state, optimistic updates"]
        NATIVE_STORE["Plane 2: Native Engine Store<br/>(octavius-app::Store)<br/>Maintains mirrored Rust Project state, undo stacks"]
        EXPORT_RUNTIME["Plane 3: Frozen Export Runtime<br/>(rust/export/ner-runtime)<br/>Maintains snapshot evaluator, separate decoders"]
        PREVIEW_PIPELINE["Plane 4: Desktop Preview Loop<br/>(apps/desktop/preview_render)<br/>Maintains preview ring, WebView2 shared buffer"]
    end

    UI_STORE <-->|IPC: octavius_dispatch| NATIVE_STORE
    NATIVE_STORE -.->|Rebuilds snapshot| PREVIEW_PIPELINE
    UI_STORE -->|Posts export JSON| EXPORT_RUNTIME
    EXPORT_RUNTIME -.->|Separate FFmpeg decoders| PREVIEW_PIPELINE
```

---

## 2. Technical Evaluation of Engine Responsibilities

### 1. One Authoritative Project State
- **Current Finding:**
  - `apps/editor-ui/src/features/editor/engine/engine-core/store.ts` and `rust/engine/crates/octavius-core/src/model.rs` both instantiate a complete `Project` data structure.
  - In `bridge/native-authority.ts`, Octavius implements a toggle: in `mirror` mode, both stores execute reducers; in `native-authority` mode, the TS store is supposed to act as an optimistic mirror.
  - **Gap:** When user actions occur rapidly (e.g. dragging a clip or scrubbing), the local TS state can diverge from Rust if an IPC message is dropped or delayed, requiring an explicit `octavius_hydrate_authority` sync.
- **Verdict:** State authority must be fully consolidated into Rust. The TypeScript frontend must be purely a consumer of native state projections.

---

### 2. One Authoritative Editing-Command Processor
- **Current Finding:**
  - Actions dispatched via `apps/editor-ui/src/features/editor/engine/commands.ts` are processed by `reducer.ts` in JavaScript AND serialized to JSON to be executed by `octavius-core/src/reducer/mod.rs` in Rust.
  - While parity tests in `verify/parity/` confirm both reducers produce identical output for basic operations, maintaining two full implementations of timeline editing logic in two languages creates severe ongoing maintenance debt.
- **Verdict:** **Deprecate the TypeScript reducer.** The single write path (`dispatch-facade.ts`) must deliver commands directly to the Rust engine, with the UI reflecting state updates reactively.

---

### 3. One Canonical Timeline and Composition Model
- **Current Finding:**
  - The UI uses millisecond ranges (`display`, `trim`).
  - The export runtime (`rust/export`) requires an `ExportSnapshot` containing flattened tracks and canonical property names (`CANONICAL_KEYFRAME_PROPERTIES`).
  - FilmCraft uses `Sequence` with `TrackItem`s positioned at exact integer ticks (`Tick`).
- **Gap:** Every render requires deep cloning and transforming the project into a snapshot format (`apps/editor-ui/src/features/editor/render/export/snapshot.ts` and `apps/desktop/src-tauri/src/preview_render/`).
- **Verdict:** Unify the timeline model in Rust. The Rust engine should maintain an internal tick-based sequence and generate render graphs directly without round-tripping through JSON snapshots.

---

### 4. Authoritative Effect and Transition Evaluation
- **Current Finding:**
  - In the browser preview, effects and transitions are evaluated using WebGL shaders (`apps/editor-ui/src/features/editor/player/items/`).
  - In the native desktop preview and export runtime, effects and transitions are evaluated using the 81 CPU kernels in `rust/export/crates/renderer/src/vendor/`.
  - **Gap:** Subtleties in WebGL shader math vs. CPU float math can cause preview-to-export visual discrepancies (e.g. blend mode clamping, blur kernel radius).
- **Verdict:** **Single Pixel Authority.** Preview and export must share the exact same pixel evaluation code. Using the WebView2 SharedBuffer bridge, rendered frames from the native engine are piped directly to the screen, guaranteeing that preview pixels are byte-identical to export pixels.

---

### 5. Media Processing and Decoding Ownership
- **Current Finding:**
  - Currently fragmented across three decoupled mechanisms:
    1. Browser UI uses WebCodecs / HTML5 `<video>` tags for certain operations.
    2. Native preview spawns external `ffmpeg.exe` CLI processes via `ner-decoder`.
    3. Export runtime spawns separate `ffmpeg.exe` CLI processes.
- **Gap:** Redundant decoders, duplicate file handles, and lack of a shared frame cache between preview and export.
- **Verdict:** Consolidate media decoding into a single native `MediaPool` powered by FilmCraft's in-process container parsers and GOP frame cache, with FFmpeg subprocesses retained purely as an external fallback.

---

## 3. Structural Gaps Blocking Unified Engine Operation

| Subsystem Domain | Current Reality | Target Architecture | Primary Blocker |
|---|---|---|---|
| **State Authority** | Dual store (TS `EngineStore` + Rust `octavius-app::Store`) | Sole Rust Authority; TS store is an optimistic projection | Incomplete hydration flow on certain high-frequency gestures |
| **Edit Reducer** | Mirrored 1:1 in TS and Rust | Single Rust Reducer adopting `filmcraft-edit` algebra | UI currently executes local reducer synchronously for zero-lag drag |
| **Timebase** | `f64` milliseconds everywhere | Internal integer `Tick(i64)`; ms exposed at UI boundary | UI timeline components expect floating-point millisecond timestamps |
| **Media Decoding** | Subprocess CLI `ffmpeg.exe` | In-process demuxers (`filmcraft-isobmff`, `codecs`) | `ner-decoder` is architecturally coupled to spawning CLI binaries |
| **Preview Presentation** | WebView2 SharedBuffer (Active) + PNG Fallback | WebView2 SharedBuffer exclusively on Windows | Linux/macOS shells still require a shared memory presentation strategy |
| **Render Cache** | In-memory frame LRU cache | Disk-backed ProRes preview cache with FNV-1a hashing | `octavius-preview-cache` only caches individual decoded frames, not composited segments |
| **Audio Pipeline** | Split: Web Audio in browser, `symphonia`/`cpal` in Rust | Unified Rust DAW pipeline using `filmcraft-audio-dsp` | UI currently relies on browser AudioContext for volume meter visualization |
| **Project Persistence** | TypeScript saves project JSON to localStorage / disk | Rust owns atomic project serialization to `.octavius` bundle | Migration in progress; project persistence client partially wired |

---

## 4. Assessment Summary & Directives

1. **The current architecture is viable for unification:** Octavius is not a chaotic sprawl; it has already established the core plumbing (`octavius_dispatch`, `dispatch-facade.ts`, `native-authority.ts`, `preview_sink.rs`).
2. **The Rust engine is ready to become the sole authority:** `rust/engine` and `rust/export` already contain 90% of the required native infrastructure.
3. **Consolidation requires adaptation, not rewrites:** By wrapping FilmCraft's superior editing algebra and in-process codecs inside Octavius's existing Tauri command structure, we achieve true NLE performance without touching the React frontend.
