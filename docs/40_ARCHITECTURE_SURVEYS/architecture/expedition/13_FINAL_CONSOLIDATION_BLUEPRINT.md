# 13. FINAL CONSOLIDATION BLUEPRINT

**Document ID:** `EXPEDITION-DOC-13`  
**Investigation Type:** Strategic Architecture Blueprint & Consolidation Planning  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Reference Project:** FilmCraft  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical consolidation blueprint. Its audio target-state ("Adopt `filmcraft-audio-dsp` … EBU R128, ducking, dynamics, EQ, multi-track bus routing") **was not executed**. As shipped: Octavius implements its own DSP (28+ kinds, hand-written Rust); BS.1770-4 loudness analysis exists natively; ducking, submixes, sends, bus routing, and FilmCraft's EBU R128 delivery-QC stage do not; the mix is a fixed stereo additive sum; FilmCraft's crate is unused. **No per-effect CPU costs, dropout rates, or min-spec hardware are measured anywhere in this repo.** This file should be read as donor-planning history, not current architecture.

---

## 1. Architectural Strategy & Blueprint Directives

This document synthesizes all findings from the multi-repository expedition into an authoritative consolidation blueprint. It defines the definitive destination architecture for Octavius Studio as a commercial native desktop nonlinear video editor.

### Fundamental Architectural Tenets
1. **The Octavius UI is Inviolable:** The Next.js 14 / React 18 frontend, its Tailwind design system, panel dock, and editing workflows are permanently protected.
2. **One Canonical Native Engine:** A unified Rust engine owns the document model, timeline algebra, undo/redo authority, playback transport, and export rendering.
3. **Best-of-Breed Integration:** FilmCraft's superior NLE editing algebra, in-process container demuxers, audio DSP, and video scopes are adopted to eliminate Octavius's legacy gaps.
4. **Preservation of Octavius Innovations:** Octavius's proprietary AI rotoscoping, matte revision chains, Agent X autonomous browser host, and kinetic caption pipelines are preserved as first-class citizens.

```mermaid
graph TD
    subgraph UI_Layer["Protected UI Layer (TypeScript / Next.js)"]
        UI_REACT["React 18 Panels, Inspectors, Timeline UI"]
        UI_PROJECTION["Optimistic UI Projection (Non-Undoable)"]
        UI_AGENT["Agent X Co-Editor Interface"]
    end

    subgraph IPC_Boundary["Integration Boundary (Tauri v2 + Win32 SharedBuffer)"]
        CMD_FACADE["dispatch-facade.ts -> octavius_dispatch"]
        PREV_SINK["preview_sink.rs (WebView2 SharedBuffer RGBA)"]
    end

    subgraph Native_Authority["Authoritative Unified Octavius Engine (Rust)"]
        subgraph Core_Subsystem["Core State & Edit Authority"]
            ENG_STATE["Project Document State (Arc<Project>)"]
            ENG_EDIT["FilmCraft Edit Algebra (filmcraft-edit)"]
            ENG_TIME["Exact Integer Ticks (filmcraft-time)"]
            ENG_UNDO["Copy-on-Write History (filmcraft-engine)"]
        end

        subgraph Media_Subsystem["Media & Decoding Authority"]
            MEDIA_POOL["In-Process Media Pool (filmcraft-codecs)"]
            GOP_CACHE["GOP Frame Cache & DXVA2 Decoders"]
            FFMPEG_FALLBACK["FFmpeg CLI Decoder (Secondary Safety Net)"]
        end

        subgraph Render_Subsystem["Render & Processing Authority"]
            SEG_CACHE["Segment Cost Model & ProRes Disk Cache (filmcraft-render)"]
            PARALLEL_FX["125 Video FX + 112 Transitions (Rayon Parallelized)"]
            AUDIO_DSP["Broadcast Audio DSP & DAW Mixer (filmcraft-audio-dsp)"]
            COLOR_SCOPES["SIMD Video Scopes & ACES Color (filmcraft-scopes)"]
        end

        subgraph Proprietary_Subsystem["Octavius Proprietary Systems"]
            ROTO_MATTE["AI Rotoscoping & Matte Staging (ner-mask-intel)"]
            AGENT_BROWSER["Embedded Chromium CDP Host (browser/chromium_host.rs)"]
            SCREEN_REC["Native Windows Screen Capture (commands/recording.rs)"]
        end
    end

    subgraph Satellite_Services["Satellite Services"]
        PYTHON_STT["power-word-detection (Python / WhisperX / NLP)"]
    end

    UI_REACT --> UI_PROJECTION
    UI_PROJECTION --> CMD_FACADE
    CMD_FACADE --> ENG_EDIT
    ENG_EDIT --> ENG_STATE
    ENG_STATE --> ENG_UNDO

    ENG_STATE --> SEG_CACHE
    SEG_CACHE --> MEDIA_POOL
    MEDIA_POOL --> GOP_CACHE
    MEDIA_POOL -.-> FFMPEG_FALLBACK

    SEG_CACHE --> PARALLEL_FX
    ENG_STATE --> AUDIO_DSP
    PARALLEL_FX --> COLOR_SCOPES
    PARALLEL_FX --> PREV_SINK
    PREV_SINK --> UI_REACT

    UI_AGENT --> AGENT_BROWSER
    UI_REACT --> ROTO_MATTE
    UI_REACT --> SCREEN_REC
    UI_REACT --> PYTHON_STT
```

---

## 2. Definitive Subsystem Disposition

### A. What We Retain from Octavius
1. **The Entire Front-End Application (`apps/editor-ui`):** React 18 components, timeline canvas, track headers, inspectors, color workspace, font picker, and theme styling.
2. **The Desktop Shell & Windowing (`apps/desktop`):** Tauri v2 host, Win32 window reparenting, and the 145-endpoint IPC routing surface.
3. **The WebView2 Zero-Copy SharedBuffer Pipeline (`preview_sink.rs`):** The direct memory-sharing mechanism delivering rendered video frames from Rust to WebGL.
4. **Interactive AI Rotoscoping & Matte Revision Chains (`rotoscope/` + `mask-intel`):** The SAM-based foreground extraction and versioned disk-staged mattes.
5. **Agent X AI Co-Editor & Embedded Chromium Host (`browser/`):** The raw CDP autonomous browsing agent and capability firewall.
6. **Native Windows Screen Capture (`commands/recording.rs`):** Win32 display/audio capture infrastructure.
7. **Bundled Font Store Layout (`ner-evaluation/text_renderer`):** `ab_glyph` layout ensuring 100% pixel parity between browser text and export text.

---

### B. What We Adopt from FilmCraft
1. **Complete NLE Edit Algebra (`filmcraft-edit`):** Overwrite, Insert, Lift, Extract, Ripple Delete (with sync-lock verification), and all 6 trim modes (Slip, Slide, Roll, Ripple, Rate Stretch).
2. **Exact Integer Tick Timebase (`filmcraft-time`):** `Tick(i64)` ($254,016,000,000 \text{ ticks/sec}$) eliminating floating-point rounding errors on long timelines.
3. **In-Process Container Demuxers & Decoders (`filmcraft-codecs`, `isobmff`, `matroska`, `mxf`):** Zero-latency MP4, MOV, MKV, and MXF frame reading without child processes.
4. **Render-Bar Segment Cost Engine & ProRes Disk Cache (`filmcraft-render::preview`):** Predictive real-time cost estimation (`cost_ms`) and 128-bit FNV-1a content-hashed disk preview caching.
5. **Broadcast Audio DSP & DAW Mixer (`filmcraft-audio-dsp`, `project::mixer`):** EBU R128 loudness normalization, sidechain music ducking, dynamics, EQ, and multi-track bus routing.
6. **SIMD-Accelerated Video Scopes & ACES Color (`filmcraft-scopes`, `filmcraft-color`):** Hardware/SIMD Waveform, Vectorscope, Histogram, 3D LUT tetrahedral interpolation, and Log color spaces.
7. **Broadcast Caption Parsing & Emitting (`filmcraft-captions`):** CEA-608, SCC, MCC, STL, and TTML subtitle format support.
8. **Multi-Format Interchange Engine (`filmcraft-interchange`):** Native Rust parsers for FCPXML, CMX 3600 EDL, OpenTimelineIO (OTIO), and AAF.

---

### C. What We Combine
1. **Video Decoding Pipeline:** FilmCraft's in-process pure-Rust decoders serve as the primary fast path for 90% of user media (MP4/MOV/ProRes/H.264); Octavius's FFmpeg pipeline is retained as an automatic fallback for rare/legacy formats.
2. **Speech & Caption Processing:** Octavius's Python microservice (`power-word-detection`) performs AI phonetic alignment and emotional power-word tagging; FilmCraft's caption crate handles broadcast container formatting and standards compliance.
3. **Mask Tracking:** FilmCraft's RANSAC affine tracking math combined with Octavius's six-scalar keyframe storage schema (`mask.<id>.a|b|c|d|tx|ty`).

---

### D. What We Keep in TypeScript
1. **Interactive Timeline Gestures:** Mouse drag sessions, real-time magnetic snapping calculations, and visual marquee selection.
2. **On-Canvas Transform Overlays:** Interactive bounding-box scaling, rotation gizmos, and mask vertex dragging.
3. **Optimistic State Projections:** Non-undoable immediate UI updates providing zero-latency slider and scrub feedback while awaiting native IPC confirmation.
4. **Inspector Control Bindings:** Property controls, dropdowns, and preset pickers.

---

### E. What Must Eventually Be Retired
*(Note: Per Rule 1, nothing is deleted during this expedition. These are future retirement candidates.)*
1. **Duplicate TypeScript Reducer (`engine-core/reducer.ts`):** Retires in favor of native Rust reducer authority.
2. **Duplicate TypeScript Ripple Delete & Trim Logic (`trim-logic.ts`, `split-guard.ts`):** Retires in favor of `filmcraft-edit`.
3. **Client-Side JavaScript Video Scope Computation (`compute-scopes.ts`):** Retires in favor of `filmcraft-scopes`.
4. **External FFprobe Child Process Execution for Metadata:** Retires in favor of in-process container header parsing.

---

## 3. Master Feature-by-Feature Decision Matrix

| Subsystem Domain | Octavius Source | FilmCraft Source | Final Decision | Required Adaptation | Key Dependencies | Implementation Risk |
|---|---|---|---|---|---|---|
| **User Interface** | `apps/editor-ui/` | `crates/ui-egui/` | **RETAIN OCTAVIUS** | None (Protected UI) | Next.js, React 18, Tailwind | Low (Zero risk) |
| **Desktop Shell** | `apps/desktop/src-tauri` | `apps/filmcraft` | **RETAIN OCTAVIUS** | None | Tauri v2, Win32 APIs | Low |
| **Document State** | `octavius-core/model.rs` | `crates/project` | **ADAPT FILMCRAFT** | Map TS ms/UUIDs to Tick/u64 | `filmcraft-project`, `serde` | Medium |
| **Timebase** | `f64` milliseconds | `crates/time` (`Tick`) | **ADOPT FILMCRAFT** | IPC adapter: $1\text{ms} = 2.54\times 10^8\text{t}$| `filmcraft-time` | Low |
| **Edit Operations** | `octavius-core/reducer/`| `crates/edit/src/lib.rs` | **ADOPT FILMCRAFT** | Wrap in `octavius_dispatch` | `filmcraft-edit` | Low |
| **Sync-Lock & Trims**| Absent / Basic | `crates/edit/src/lib.rs` | **ADOPT FILMCRAFT** | Expose trim modes to toolbar | `filmcraft-edit` | Low |
| **Video Decoding** | `ner-decoder` (FFmpeg) | `crates/codecs`, `isobmff` | **COMBINE BOTH** | In-process fast path + CLI fallback| `filmcraft-codecs`, FFmpeg | Medium |
| **Preview Sink** | `preview_sink.rs` | `egui` paint loop | **RETAIN OCTAVIUS** | None | `webview2-com`, Win32 | Low |
| **Render-Bar Cache** | In-memory frame LRU | `crates/render/preview.rs`| **ADOPT FILMCRAFT** | Connect to preview ring | `filmcraft-render` | Medium |
| **Video Effects** | 81 vendored kernels | 125 native kernels | **ADOPT FILMCRAFT** | Re-enable `rayon` parallelism | `filmcraft-render`, `rayon` | Low |
| **Transitions** | 67 vendored kernels | 112 native kernels | **ADOPT FILMCRAFT** | Re-enable `rayon` parallelism | `filmcraft-render`, `rayon` | Low |
| **Audio Processing** | 8 rack stages | `crates/audio-dsp` | **ADOPT FILMCRAFT** | Pipe `symphonia` PCM to DSP | `filmcraft-audio-dsp` | Low |
| **Audio Mixer** | Basic `cpal` device | `crates/project/mixer.rs` | **ADOPT FILMCRAFT** | Expose mixer strips to UI | `filmcraft-render::mixer` | Medium |
| **Video Scopes** | `compute-scopes.ts` (JS) | `crates/scopes` | **ADOPT FILMCRAFT** | Send scope texture to UI | `filmcraft-scopes` | Low |
| **Color Management** | 1D WebGL uniforms | `crates/color` (ACES/LUT)| **ADOPT FILMCRAFT** | Integrate into render graph | `filmcraft-color` | Low |
| **Captions (AI)** | `power-word-detection` | None | **RETAIN OCTAVIUS** | Maintain Python service | WhisperX, PyTorch, FastAPI | Low |
| **Captions (Broadcast)**| None | `crates/captions` | **ADOPT FILMCRAFT** | Map into subtitle tracks | `filmcraft-captions` | Low |
| **AI Rotoscoping** | `rotoscope/` + `mask-intel`| None | **RETAIN OCTAVIUS** | Maintain disk staging bridge | ONNX, Win32 filesystem | Low |
| **Mask Tracking** | `mask_tracking.rs` | `crates/render/track.rs` | **COMBINE BOTH** | Standardize on 6-scalar affine | Pyramidal LK, RANSAC | Low |
| **Agent X AI** | `apps/desktop/browser/` | Text MCP | **RETAIN OCTAVIUS** | Maintain raw CDP host | Chromium, Win32 Subclass | Low |
| **Screen Recording** | `commands/recording.rs` | None | **RETAIN OCTAVIUS** | Finalize Win32 capture port | Windows Media Foundation | Medium |
| **Interchange** | `@octavius/connector` | `crates/interchange` | **ADOPT FILMCRAFT** | Native FCPXML/EDL/OTIO/AAF | `filmcraft-interchange` | Low |
| **Optimistic UI** | `apps/editor-ui/engine` | None | **KEEP IN TYPESCRIPT** | Non-undoable UI projection | React 18, Zustand | Low |
| **TS Reducer** | `engine-core/reducer.ts`| None | **RETIRE EVENTUALLY** | Replace with projection cache | None | Medium |

---

## 4. Phased Consolidation Execution Sequence

```mermaid
timeline
    title 5-Phase Consolidation Roadmap
    Phase 1 : Contract Stabilization : Model Adapters (ms <-> Tick) : IPC Validation Gates
    Phase 2 : Core Engine Unification : Adopt filmcraft-edit : Retire TS Reducer Authority
    Phase 3 : In-Process Media & Caching : Adopt filmcraft-codecs : Adopt Render-Bar ProRes Cache
    Phase 4 : Professional Audio, Scopes & Color : Adopt filmcraft-audio-dsp : Adopt filmcraft-scopes SIMD : Adopt filmcraft-color
    Phase 5 : Full Native Authority : Single Persistence Authority : Deprecate Legacy Fallbacks
```

1. **Phase 1 — Contract Stabilization & Model Adapters:**
   - Create zero-cost translation functions between Octavius's millisecond/UUID models and FilmCraft's `Tick`/`u64` models.
   - Run existing `verify/parity/` harnesses to guarantee zero contract breakage.
2. **Phase 2 — Core Engine Unification:**
   - Wire `filmcraft-edit` into `octavius-app::dispatch`.
   - All timeline operations (cuts, trims, ripple deletes, moves) execute on the native Rust engine.
   - Shift the TypeScript store into a purely optimistic projection layer.
3. **Phase 3 — In-Process Media & Segment Caching:**
   - Replace CLI FFmpeg probing and decoding with FilmCraft's in-process container parsers (`isobmff`, `matroska`, `mxf`).
   - Integrate FilmCraft's `Segment` render-bar cost engine and disk-backed ProRes preview cache.
4. **Phase 4 — Professional Audio, Scopes & Color Management:**
   - Integrate `filmcraft-audio-dsp` into `ner-audio`, bringing broadcast EBU R128 loudness and smart ducking.
   - Connect `filmcraft-scopes` directly to decoded frames, eliminating JavaScript scope calculation lag.
   - Integrate `filmcraft-color` and 3D LUT tetrahedral sampling into the render pipeline.
5. **Phase 5 — Full Native Authority & Cleanup:**
   - Establish Rust as the sole project persistence authority (`.octavius` project bundles).
   - Clean up deprecated paths, maintaining upstream traceability without modifying external repositories.
