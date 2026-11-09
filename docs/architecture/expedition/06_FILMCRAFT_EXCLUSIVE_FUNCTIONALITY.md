# 06. FILMCRAFT-EXCLUSIVE FUNCTIONALITY

**Document ID:** `EXPEDITION-DOC-06`  
**Investigation Type:** Donor Capability Audit & Gap Analysis  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Reference Project:** FilmCraft  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical donor-vs-host snapshot. Present-tense Octavius audio claims are corrected inline where they carried specifics. Remaining truths as of 2026-11-09: loudness **is** measured natively (BS.1770-4, `ner-audio/src/analysis/loudness.rs`); EQ/dynamics/restoration/modulation/time effects are implemented hand-written in `ner-audio`; **smart ducking, sidechain, submixes, sends, and all multi-track DAW routing are still absent — there are no buses**; FilmCraft's `filmcraft-audio-dsp` remains unused. **No per-effect CPU costs, dropout rates, underrun telemetry, or min-spec hardware are measured anywhere in this repo.** Only recorded audio cost numbers: the 18.22 s fixture whole-project mix ≈ 2.6 s CPU and the N27 buffer-load logs; hardware unrecorded. The "ADOPT FILMCRAFT" recommendation below was not executed and is reopened by this addendum, not endorsed.

---

## 1. Categorization of FilmCraft Functionality Lacking in Octavius

FilmCraft contains an extensive collection of pure-Rust NLE systems developed specifically to achieve functional parity with Adobe Premiere Pro. While Octavius has focused heavily on AI features, web-native preview pipes, and creator tools, it has left several fundamental NLE subsystems either incomplete, reliant on external CLI tools, or missing entirely.

We classify FilmCraft's exclusive capabilities into five operational tiers:

```mermaid
graph TD
    FC["FilmCraft Capabilities"]
    FC --> C1["1. Completely Missing in Octavius<br/>(Render-Bar Cost Model, Sync-Lock, Multi-Cam)"]
    FC --> C2["2. Exists but Less Capable in Octavius<br/>(Video Scopes, Audio DSP, Codec Suite)"]
    FC --> C3["3. Incomplete in Octavius<br/>(NLE Edit Algebra, Trims, 3D LUTs)"]
    FC --> C4["4. Internal Architectural Upgrades<br/>(Integer Ticks, In-Process Demux, Copy-on-Write)"]
    FC --> C5["5. Irrelevant to Octavius<br/>(egui UI, Legacy 32-bit QuickTime Codecs)"]
```

---

## 2. In-Depth Subsystem Evaluations

### 1. Premiere-Style Render Bar & Predictive Cost Estimation (`crates/render/src/preview.rs`)
- **Category:** **1. Completely Missing in Octavius**.
- **FilmCraft Implementation:**
  - Evaluates the playback cost (`cost_ms`) of every frame across codecs, layer blending, effects, and transitions.
  - Divides the timeline into contiguous `Segment`s bounded by clip/transition cuts.
  - Automatically identifies whether a section can achieve real-time 60 fps playback (`REALTIME_BUDGET = 1.5 * frame_duration`).
  - Implements background disk rendering ("Render In to Out") to ProRes preview files, tagged with 128-bit FNV-1a content hashes.
- **Octavius Status:** Missing. Octavius uses an in-memory frame cache that drops frames during complex multi-track playback and cannot persist rendered stretches across sessions.
- **Potential Value:** **Critical**. Eliminates timeline stuttering on complex compositions.
- **Compatibility:** **High**. Can be integrated directly into Octavius's preview loop.

---

### 2. Full NLE Edit Algebra & Sync-Lock Protection (`crates/edit/src/lib.rs`)
- **Category:** **1. Completely Missing in Octavius**.
- **FilmCraft Implementation:**
  - True NLE editing primitives: Overwrite (replaces underlying items), Insert (pushes downstream clips on targeted & sync-locked tracks), Lift (leaves a gap), Extract (closes the gap), Ripple Delete.
  - `SyncLockConflict` check: Protects unlocked tracks from falling out of sync during ripple operations.
  - Comprehensive Trims: Regular, Ripple, Roll, Slip, Slide, and Rate Stretch, bounded by available media handles.
- **Octavius Status:** Octavius only has basic clip splitting, boundary movement, and a track-wide ripple delete that lacks sync-lock awareness.
- **Potential Value:** **Critical**. Essential for professional editing workflows where multi-track sync is paramount.
- **Compatibility:** **Direct**. Can replace the simplistic `octavius-core` reducer functions.

---

### 3. In-Process Pure-Rust Container Demuxers & Decoders (`crates/codecs`, `isobmff`, `matroska`, `mxf`)
- **Category:** **2. Exists but Less Capable in Octavius**.
- **FilmCraft Implementation:**
  - Pure-Rust container parsers for MP4/MOV (`isobmff`), MKV/WebM (`matroska`), MXF (`mxf`), and MPEG-TS (`mpegts`).
  - GOP-aware seek engine (`gop.rs`): Identifies previous IDR keyframes and decodes forward, buffering the entire GOP in memory.
  - Direct integration with Windows DirectX D3D11VA hardware acceleration.
- **Octavius Status:** Spawns external `ffmpeg.exe` child processes, incurring heavy OS process overhead and IPC pipe latency during scrubbing.
- **Potential Value:** **High**. Transforms scrubbing from sluggish (100ms+) to instantaneous (<10ms).
- **Compatibility:** **High**. Drops in as an in-process `FrameProvider`.

---

### 4. Broadcast Audio DSP Engine & DAW Console (`crates/audio-dsp`, `crates/project/src/mixer.rs`)
- **Category:** **2. Exists but Less Capable in Octavius**.
- **FilmCraft Implementation:**
  - `filmcraft-audio-dsp`: Broadcast-compliant EBU R128 loudness normalization and true-peak metering (`loudness.rs`).
  - Dynamics: Multiband compressor, noise gate, expander, and de-clicker (`effects/`).
  - Smart Ducking: Automatically attenuates music beds when speech is detected on dialog tracks (`ducking.rs`).
  - Mixing Console: Multi-track mixer strips with master bus, submix tracks, auxiliary sends, and keyframed volume/pan automation.
- **Octavius Status:** Basic audio playback via `cpal` with 8 partially ported rack stages; lacks loudness measurement, ducking, and DAW-style routing. **[2026-11-09: STALE on loudness — BS.1770-4 integrated/short-term/momentary/LRA/true-peak analysis exists natively (`ner-audio/src/analysis/loudness.rs`) and runs on demand via `octavius_audio_analyze` / the analysis drawer (20 Hz tap). Still accurate: no ducking, no DAW-style routing — there are no buses/submixes/sends anywhere; mix is a fixed stereo additive sum of per-clip racks. "cpal playback" is now the native `AudioSession`.]**
- **Potential Value:** **High**. Delivers broadcast-ready audio directly within the editor.
- **Compatibility:** **High**. Crate is completely standalone with zero UI dependencies.

---

### 5. SIMD-Accelerated Video Scopes & Color Management (`crates/scopes`, `crates/color`)
- **Category:** **2. Exists but Less Capable in Octavius**.
- **FilmCraft Implementation:**
  - `filmcraft-scopes`: Hardware and SIMD (AVX2/NEON) video scopes: Luma Waveform, RGB Parade, YCbCr Parade, Vectorscope, Histogram, and CIE 1931 Chromaticity.
  - `filmcraft-color`: Comprehensive color engine with full support for ACEScc/ACEScg, Rec.709, Rec.2020, HDR (PQ/HLG), ARRI LogC3/4, Sony S-Log3, Canon Log, and 3D LUT tetrahedral interpolation.
- **Octavius Status:** Video scopes are computed in JavaScript (`compute-scopes.ts`), causing frame drops; color adjustments are limited to basic WebGL uniforms.
- **Potential Value:** **High**. Provides professional Hollywood-grade color grading and instantaneous scope updates.
- **Compatibility:** **High**. Scopes emit raw image buffers that can be displayed immediately in the React UI.

---

### 6. Broadcast Closed Captioning & Subtitling (`crates/captions`)
- **Category:** **1. Completely Missing in Octavius**.
- **FilmCraft Implementation:**
  - Parsers and formatters for CEA-608 (Line 21 closed captions), SCC, MCC (MacCaption), STL (EBU teletext), TTML, SRT, and WebVTT.
- **Octavius Status:** Octavius only supports kinetic animated text and basic WebVTT export via its Python service; it cannot read or author broadcast caption standards.
- **Potential Value:** **Medium / High**. Essential for broadcast, streaming, and enterprise compliance.
- **Compatibility:** **Direct**. Pure data parsing crate.

---

### 7. Multi-Format Project Interchange (`crates/interchange`)
- **Category:** **2. Exists but Less Capable in Octavius**.
- **FilmCraft Implementation:**
  - Complete Rust parsers and emitters for: Final Cut Pro 7 XML, Final Cut Pro X XML, CMX 3600 EDL, OpenTimelineIO (`otio.rs`), Avid Log Exchange (`ale.rs`), AAF, and OMF.
- **Octavius Status:** Only supports FCP7 XML via a standalone TypeScript package (`@octavius/connector`).
- **Potential Value:** **High**. Allows Octavius to import and export timelines from Premiere, DaVinci Resolve, Final Cut Pro, and Avid Media Composer natively.
- **Compatibility:** **High**. Pure Rust serialization crate.

---

### 8. Multi-Camera Editing Support (`crates/project/src/multicam.rs`, `crates/edit/src/multicam.rs`)
- **Category:** **1. Completely Missing in Octavius**.
- **FilmCraft Implementation:**
  - Multi-camera source sequences, angle switching, audio follow video, and multi-cam cut commands.
- **Octavius Status:** Completely absent.
- **Potential Value:** **Medium** (High value for podcast and interview editors).
- **Compatibility:** **Requires UI Support**. Backend can be adopted immediately, but UI requires a multi-angle switcher monitor.

---

### 9. Exact Rational Timebase & Tick Representation (`crates/time`)
- **Category:** **4. Internal Architectural Upgrades**.
- **FilmCraft Implementation:**
  - `Tick(i64)` with 254,016,000,000 ticks per second. Zero floating-point rounding errors across 23.976, 24, 25, 29.97, 30, 59.94, and 60 fps.
- **Octavius Status:** Uses floating-point milliseconds (`f64`), causing subtle sub-frame drift on long timelines.
- **Potential Value:** **High**. Guarantees mathematical perfection across long-form video projects.
- **Compatibility:** **Requires Adapter**. Adapter required at Tauri IPC boundary to map `Tick` to milliseconds for the React UI.

---

### 10. `egui` User Interface (`crates/ui-egui`)
- **Category:** **5. Irrelevant to Octavius**.
- **FilmCraft Implementation:**
  - Immediate-mode desktop UI built with `egui` 0.36.
- **Octavius Status:** Not applicable. Octavius possesses a superior Next.js / React 18 UI with custom CSS design, rich controls, and animations.
- **Potential Value:** **Zero / Irrelevant**.
- **Compatibility:** **Incompatible**. Do NOT adopt.

---

## 3. Summary Table: FilmCraft-Exclusive Functionality

| Feature | FilmCraft Implementation Location | Octavius Status | Potential Value | Compatibility |
|---|---|---|---|---|
| **Render-Bar Segment Cost Engine** | `crates/render/src/preview.rs` | Missing (LRU only) | Critical (Fixes stutter) | High (Internal Engine) |
| **ProRes Disk Preview Caching** | `crates/render/src/preview.rs` | Missing | Critical (Smooth scrub) | High (Filesystem cache) |
| **Complete Edit Algebra** | `crates/edit/src/lib.rs` | Less Capable (Basic ops) | Critical (Professional NLE)| Direct (Replaces reducer)|
| **Sync-Lock Protection** | `crates/edit/src/lib.rs` | Missing | High (Prevents de-sync) | Direct |
| **All 6 Trim Modes (Slip/Slide/etc.)**| `crates/edit/src/lib.rs` | Missing (Edge only) | High (Editing velocity) | Direct |
| **In-Process Container Demuxers**| `crates/codecs`, `isobmff`, `matroska`| Less Capable (FFmpeg CLI)| High (Zero-latency scrub)| High (Replaces decoder) |
| **GOP-Aware Video Frame Cache** | `crates/codecs/src/gop.rs` | Missing | High (Memory efficiency) | High |
| **EBU R128 Audio Loudness Meter**| `crates/audio-dsp/src/loudness.rs`| Missing | High (Broadcast standard) | High (Standalone crate) |
| **Smart Audio Ducking** | `crates/audio-dsp/src/ducking.rs` | Missing | High (Creator velocity) | High (Standalone crate) |
| **DAW Mixer & Track Buses** | `crates/project/src/mixer.rs` | Less Capable | High (Audio control) | High |
| **SIMD Video Scopes (Parade/CIE)** | `crates/scopes/src/paint.rs` | Less Capable (JS Canvas) | High (Eliminates UI lag) | High (Emits raw buffers) |
| **3D LUTs & ACES Color Spaces** | `crates/color/src/lib.rs` | Less Capable (1D WebGL) | High (Color grading) | High (Render pipeline) |
| **Broadcast Subtitles (608/SCC)** | `crates/captions/src/` | Missing (VTT/SRT only) | Medium (Enterprise/Gov) | Direct (Data parser) |
| **Multi-Format Interchange (OTIO/AAF)**| `crates/interchange/src/` | Less Capable (FCP7 TS) | High (Cross-NLE workflows)| Direct (Data parser) |
| **Multi-Camera Sequences** | `crates/edit/src/multicam.rs` | Missing | Medium (Podcasts/Interviews)| Requires UI panel |
| **Exact Integer Tick Timebase** | `crates/time/src/lib.rs` | Less Capable (`f64` ms) | High (Zero drift) | Requires TS Adapter |
| **egui Immediate-Mode UI** | `crates/ui-egui/` | Not Applicable (React UI)| None (Irrelevant) | Incompatible (DO NOT USE) |
