# 04. FEATURE-BY-FEATURE COMPARISON

**Document ID:** `EXPEDITION-DOC-04`  
**Investigation Type:** Cross-Repository Subsystem Audit & Comparative Assessment  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Reference Project:** FilmCraft  
**Date of Audit:** October 2026  

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical donor-vs-host snapshot. Its present-tense Octavius audio verdicts are corrected inline above (the doc predates the 28+-kind rack, the native `AudioSession` preview, and native BS.1770-4 loudness). Remaining truths as of 2026-11-09: **no buses, no submixes, no sends/ducking** (FilmCraft retains real advantages there); FilmCraft's `filmcraft-audio-dsp` is still unused; **no per-effect CPU costs, dropout rates, underrun telemetry, or min-spec hardware are measured anywhere in this repo**; only recorded audio cost numbers are the 18.22 s fixture whole-project mix ≈ 2.6 s CPU and the N27 buffer-load logs; hardware unrecorded. The "ADOPT FILMCRAFT" recommendation below was not executed and is reopened by this addendum, not endorsed.

---

## 1. Subsystem Deep-Dive Comparisons

### 1. Timeline Model and Timebase Representation

```text
Octavius Studio:
  Timebase: f64 milliseconds (display { from: f64, to: f64 }, trim { from: f64, to: f64 })
  Precision: Floating-point ms. Susceptible to IEEE-754 drift on long timelines (>1 hour).
  Keyframes: Clip-local ms. Keyframes must be explicitly shifted or scaled on trims/splits.

FilmCraft:
  Timebase: Tick(i64) integer sequence ticks (TICKS_PER_SECOND = 254,016,000,000).
  Precision: Sub-sample / exact frame boundaries across any rational framerate (23.976, 24, 25, 29.97, 30, 59.94, 60).
  Keyframes: Media ticks (source_in relative). Trims and splits never shift keyframe timestamps.
```

- **Functional Equivalence:** Both models position clips on multi-track timelines and calculate active clips at a playhead timestamp.
- **Completeness:** FilmCraft is strictly superior. Integer ticks avoid rounding errors when converting between 23.976 fps (NTSC telecine), 29.97 fps drop-frame, and 48 kHz audio sample boundaries.
- **Architectural Quality:** FilmCraft's media-time keyframe invariance eliminates complex split/trim translation logic that currently requires dedicated guard files in Octavius (`apps/editor-ui/src/features/editor/engine/split-guard.ts`).
- **Compatibility:** **Requires Substantial Adaptation**. Octavius UI expects `{ from: ms, to: ms }`. A translation adapter (`tick_to_ms` / `ms_to_tick`) is required at the IPC boundary.
- **Recommendation:** **ADAPT FILMCRAFT**. Adopt FilmCraft's `filmcraft-time` (`Tick`) and media-time keyframes internally inside the native engine; expose floating-point milliseconds to the TypeScript UI.

---

### 2. Timeline Editing Operations & Algebra

- **Octavius Implementation:**
  - Reducer functions in `rust/engine/crates/octavius-core/src/reducer/` (`clips.rs`, `tracks.rs`, `trim.rs`, `ripple_delete/`).
  - Supports: Add, Move, Remove, Split, Trim edge, and Ripple Delete (across all unlocked tracks or selected tracks).
  - Limitations: Lacks true Overwrite semantics (clobbering overlapping clips under cursor), lacks Insert (pushing downstream clips on sync-locked tracks), lacks dedicated Roll, Slip, Slide, and Rate Stretch tools.
- **FilmCraft Implementation:**
  - `filmcraft-main/filmcraft-main/crates/edit/src/lib.rs` (944 lines).
  - Implements complete Premiere Pro edit algebra: Overwrite, Insert, Lift, Extract, Ripple Delete (with sync-lock verification), and all 6 trim modes (Regular, Ripple, Roll, Slip, Slide, Rate Stretch).
  - Error handling: Returns typed `EditError::SyncLockConflict(track_name)` if an edit would disrupt synchronization on locked tracks.
- **Comparison & Verdict:**
  - FilmCraft's editing engine is mathematically complete and handles corner cases (J-cuts, L-cuts, linked audio/video splits) that cause edge-case bugs in Octavius.
- **Recommendation:** **ADOPT FILMCRAFT**. Replace the simplistic `octavius-core` reducer functions with FilmCraft's `filmcraft-edit` algebra.

---

### 3. Media Ingestion, Decoding and Probing

- **Octavius Implementation:**
  - Probing: Spawns external `ffprobe.exe` subprocesses via `tokio::process::Command` (`octavius-media/src/media_probe.rs`).
  - Decoding: Spawns external `ffmpeg.exe` processes (`ner-decoder/src/ffmpeg.rs`) to pipe uncompressed RGBA/YUV frames over stdout.
  - Bottlenecks: Heavy OS process creation overhead (50–100ms per spawn), high context-switch latency during rapid scrubbing, dependency on external binaries in `D:\Octavius_Archives\`.
- **FilmCraft Implementation:**
  - Demuxing: In-process pure-Rust container parsers (`filmcraft-isobmff`, `matroska`, `mxf`, `mpegts`).
  - Decoding: In-process pure-Rust decoders (`filmcraft-h264`, `hevc`, `prores`, `vp9`, `av1`) paired with OS hardware decoders (DirectX D3D11VA on Windows).
  - GOP Cache: `codecs/src/gop.rs` automatically seeks to preceding IDR keyframes, decodes the GOP forward, and caches all decoded frames in a shared LRU memory pool (`FRAME_BUDGET`).
- **Comparison & Verdict:**
  - FilmCraft's in-process decoding delivers instant zero-latency scrubbing without spawning child processes.
  - However, Octavius's FFmpeg fallback guarantees decoding of obscure formats/codecs that pure Rust does not yet cover.
- **Recommendation:** **COMBINE BOTH**. Adopt FilmCraft's in-process MP4/MOV/ProRes/H.264 decoders for high-performance timeline playback; retain Octavius's FFmpeg pipeline as a secondary fallback for exotic media formats.

---

### 4. Video Effects and Transition Kernels

- **Octavius Implementation:**
  - 81 effect and transition kernels were already vendored from FilmCraft into `rust/export/crates/renderer/src/vendor/` (`VENDOR.md`).
  - Adaptations: Octavius converted FilmCraft's linear-light premultiplied `f32` RGBA (`Image`) to sRGB `u8` straight alpha on the wire (`Frame`), flattened typed parameters into `HashMap<String, f64>`, and serialized inner loops (removing `rayon`).
- **FilmCraft Implementation:**
  - 125 effects and 112 transitions natively running in parallel with `rayon` across all CPU cores, plus hardware WGSL shaders in `crates/gpu/`.
- **Comparison & Verdict:**
  - Octavius already relies on FilmCraft as its donor. Maintaining detached, modified copies in `rust/export` creates maintenance drift.
- **Recommendation:** **CONSOLIDATE ON FILMCRAFT**. Standardize on FilmCraft's native `filmcraft-render` kernels and parallel execution model.

---

### 5. Preview Presentation & Display Pipeline

- **Octavius Implementation:**
  - Windows WebView2 SharedBuffer (`apps/desktop/src-tauri/src/preview_sink.rs`): Uses Win32/COM to allocate shared memory between Tauri and the webview.
  - Zero-copy: Delivery worker copies RGBA bytes into the shared buffer, which the browser uploads directly into a WebGL texture (`native-preview-scrub.ts`).
  - User Experience: Perfectly integrated into the React UI layout with pan, zoom, transform controls, and visual overlays.
- **FilmCraft Implementation:**
  - Renders directly into immediate-mode `egui` textures inside the desktop rendering loop.
- **Comparison & Verdict:**
  - FilmCraft's `egui` presentation is incompatible with the Octavius Next.js/React frontend. Octavius's WebView2 SharedBuffer is an exceptional, low-latency architecture specifically engineered for web-native hybrid NLEs.
- **Recommendation:** **RETAIN OCTAVIUS**. The WebView2 SharedBuffer preview sink must remain the presentation authority for the Octavius UI.

---

### 6. Timeline Playback & Render Bar Caching

- **Octavius Implementation:**
  - Transport clock in `octavius-playback` drives playhead ticks.
  - Preview cache: `octavius-preview-cache` stores decoded/rendered frames in an in-memory LRU cache keyed by clip ID and millisecond timestamp.
  - No background pre-rendering of complex timeline sections; scrub performance stutters on multi-layer composites.
- **FilmCraft Implementation:**
  - Premiere Pro render-bar model (`filmcraft-render::preview`): Divides timeline into `Segment`s based on layer cuts.
  - Cost Model: Calculates `cost_ms` per frame. Emits red/yellow/green render status.
  - Background Render: Users can trigger "Render In to Out", producing background ProRes preview files on disk. Cached sections play back at locked 60 fps.
  - FNV-1a Hashing: 128-bit hash ensures that moving a clip elsewhere on the timeline does not invalidate its rendered preview cache.
- **Comparison & Verdict:**
  - FilmCraft's render-bar and disk-backed ProRes preview cache solves Octavius's timeline stutter on multi-layered video tracks.
- **Recommendation:** **ADOPT FILMCRAFT**. Integrate FilmCraft's `Segment` cost evaluation and disk cache into Octavius's preview loop.

---

### 7. Audio Processing and Mixing

- **Octavius Implementation:** [2026-11-09: heavily grown since this writing — hand-written Rust rack in `ner-audio`; native `AudioSession` preview; BS.1770-4 loudness analysis; no FilmCraft adoption.]
  - Uses `symphonia` + `rubato` for audio decoding and resampling.
  - Ported 8 rack stages in `rust/export/crates/audio/src/rack/` (Gain, EQ, Dynamics). **[stale: 28+ kinds, see below.]**
  - Playback via `cpal`. Web fallback uses Web Audio API nodes. **[2026-11-09: native `AudioSession` is the audible preview; Web Audio is dev/test-only.]**
- **FilmCraft Implementation:**
  - `filmcraft-audio-dsp`: Comprehensive broadcast DSP crate. EBU R128 loudness metering, sidechain music ducking, convolution reverb, multiband compressor, de-clicking, parametric EQ.
  - Mixer: Full DAW mixing console (`MixerStrip`) with submixes, auxiliary sends, track volume/pan automation.
- **Comparison & Verdict:** [2026-11-09: stale on both sides — Octavius's rack now spans EQ family, compressor/gate/expander/limiter/tube/multiband dynamics, STFT NR, de-hum/de-click/fft filters, chorus/flanger/phaser, delay family, reverb (export + streaming live), speech-focus, saturation, BS.1770-4 loudness. FilmCraft overlap is now substantial in-kind, though FilmCraft's EBU R128 *delivery QC*, smart ducking, submix/send buses remain unimplemented in Octavius (there are no buses at all). No Octavius audio path has measured CPU cost, dropout data, or min-spec hardware verification.]
  - FilmCraft's audio DSP is professional broadcast quality; Octavius's audio capabilities are currently basic. **[stale — see addendum above.]**
- **Recommendation:** **ADOPT FILMCRAFT**. Replace Octavius's partial audio rack with `filmcraft-audio-dsp`. **[2026-11-09: NOT ADOPTED. All first-party DSP is hand-written scalar Rust; `filmcraft-audio-dsp` remains unused. The replace-vs-keep decision is reopened by this addendum, not endorsed.]**

---

### 8. Color Management & Video Scopes

- **Octavius Implementation:**
  - Video scopes computed in TypeScript/Canvas (`apps/editor-ui/src/features/editor/panels/video-scopes/compute-scopes.ts`), causing UI frame drops when open.
  - Color grading limited to simple WebGL shader uniforms and 1D color adjustments.
- **FilmCraft Implementation:**
  - `filmcraft-scopes`: Pure-Rust SIMD and GPU accelerated scopes (Waveform Luma, RGB/YCbCr Parade, Vectorscope, Histogram, CIE Chromaticity).
  - `filmcraft-color`: Full color management engine (ACES, Rec.2020, ARRI/Sony/Canon Log spaces) and 3D LUT tetrahedral interpolation.
- **Comparison & Verdict:**
  - FilmCraft's scopes and color management are vastly superior. Offloading scopes from JavaScript to native Rust SIMD will eliminate frontend lag.
- **Recommendation:** **ADOPT FILMCRAFT**. Move video scope computation and color grading to `filmcraft-scopes` and `filmcraft-color`.

---

### 9. Captions and Speech Processing

- **Octavius Implementation:**
  - Python microservice (`power-word-detection/`) running Faster-Whisper, WhisperX, and Sentence-Transformers for phonetic word alignment and emotional power-word tagging.
  - Rich frontend kinetic typography and animated caption templates.
- **FilmCraft Implementation:**
  - Pure-Rust Whisper STT model (`filmcraft-speech`).
  - Broad broadcast caption format support (`filmcraft-captions`): CEA-608, SCC, MCC, STL, TTML, SRT, VTT.
- **Comparison & Verdict:**
  - Both repositories excel in different areas: Octavius in creative AI kinetic typography; FilmCraft in broadcast standard subtitle formats.
- **Recommendation:** **COMBINE BOTH**. Retain Octavius's Python microservice for power-words; adopt FilmCraft's `filmcraft-captions` for professional broadcast subtitle import/export.

---

### 10. Project Interchange

- **Octavius Implementation:**
  - `@octavius/connector` (TypeScript) parses and generates FCP7 XML (XMEML).
- **FilmCraft Implementation:**
  - `filmcraft-interchange` (Pure Rust) supports FCP7 XML, FCPXML, CMX 3600 EDL, OpenTimelineIO (OTIO), Avid ALE, AAF, and OMF.
- **Recommendation:** **ADOPT FILMCRAFT**. Migrate interchange parsing to Rust; retain `@octavius/connector` as a CLI utility.

---

## 2. Master Comparative Feature Matrix

| Subsystem / Feature | Octavius Implementation | FilmCraft Implementation | Better Suited | Compatibility | Evidence (Files & Symbols) | Preliminary Recommendation |
|---|---|---|---|---|---|---|
| **User Interface** | Next.js 14 / React 18, Radix UI, Tailwind CSS | `egui` 0.36 immediate-mode GUI | **Octavius** | Direct (Protected UI) | `apps/editor-ui/src/features/editor/editor.tsx` | **KEEP OCTAVIUS** |
| **Project Model** | `model.rs` (ms, `f64`, UUIDs) | `crates/project` (`Tick(i64)`, `u64`) | **FilmCraft** | Adapter Required | `octavius-core/src/model.rs` vs `filmcraft-project/src/lib.rs` | **ADAPT FILMCRAFT** |
| **Edit Algebra** | `octavius-core/src/reducer/` | `crates/edit/src/lib.rs` | **FilmCraft** | High (Internal Engine) | `filmcraft-edit/src/lib.rs:90` (`split_track_at`) | **ADOPT FILMCRAFT** |
| **Trims & Sync-Lock** | Basic edge trim; no sync-lock | Regular/Ripple/Roll/Slip/Slide/Stretch | **FilmCraft** | High (Internal Engine) | `filmcraft-edit/src/lib.rs:38` (`SyncLockConflict`) | **ADOPT FILMCRAFT** |
| **Video Decoding** | CLI `ffmpeg.exe` subprocesses | In-process demuxers + decoders + DXVA2 | **FilmCraft** | High (Replaces decoder) | `ner-decoder/src/ffmpeg.rs` vs `filmcraft-codecs/src/lib.rs` | **COMBINE BOTH** |
| **Preview Sink** | WebView2 SharedBuffer (RGBA) | `egui` internal paint loop | **Octavius** | Native Shell Contract | `apps/desktop/src-tauri/src/preview_sink.rs:42` | **KEEP OCTAVIUS** |
| **Segment Render Cache**| In-memory frame LRU cache | FNV-1a 128-bit hash + ProRes disk cache| **FilmCraft** | High | `filmcraft-render/src/preview.rs:24` (`cost_ms`) | **ADOPT FILMCRAFT** |
| **Effects & Transitions**| 81 vendored FilmCraft kernels | 125 effects + 112 transitions (Rayon) | **FilmCraft** | Direct (Upstream Donor) | `rust/export/crates/renderer/src/vendor/VENDOR.md` | **ADOPT FILMCRAFT** |
| **Audio Processing** | 8 ported rack stages | EBU R128 loudness, ducking, DAW mixer | **FilmCraft** | High | `filmcraft-audio-dsp/src/loudness.rs` | **ADOPT FILMCRAFT** |
| **Color & Scopes** | WebGL shaders / TS Scopes | Lumetri HDR, 3D LUTs, SIMD Scopes | **FilmCraft** | High | `filmcraft-scopes/src/paint.rs` | **ADOPT FILMCRAFT** |
| **Captions & STT** | Python WhisperX + Power Words | Pure Rust Whisper + CEA-608/SCC/MCC | **Both** | Hybrid Architecture | `power-word-detection/backend` vs `filmcraft-speech` | **COMBINE BOTH** |
| **Rotoscope & Mattes** | Interactive SAM + revision chains | None (Bezier masks only) | **Octavius** | Exclusive to Octavius | `apps/editor-ui/src/features/editor/rotoscope/` | **KEEP OCTAVIUS** |
| **Mask Tracking** | Pyramidal Lucas-Kanade + RANSAC | RANSAC affine feature tracking | **Equivalent** | Already Integrated | `apps/desktop/src-tauri/src/mask_tracking.rs` | **KEEP OCTAVIUS** |
| **Agent X AI** | 185 tools + Embedded Chromium CDP | Basic MCP session hooks | **Octavius** | Exclusive to Octavius | `apps/desktop/src-tauri/src/browser/` | **KEEP OCTAVIUS** |
| **Screen Recording** | Windows GDI/Graphics Capture | None | **Octavius** | Exclusive to Octavius | `apps/desktop/src-tauri/src/commands/recording.rs` | **KEEP OCTAVIUS** |
| **Interchange** | FCP7 XML (TypeScript) | FCP7, FCPXML, EDL, OTIO, AAF, OMF | **FilmCraft** | High | `filmcraft-interchange/src/lib.rs` | **ADOPT FILMCRAFT** |
