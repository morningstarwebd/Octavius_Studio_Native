# 03. FILMCRAFT COMPLETE IMPLEMENTATION INVENTORY

**Document ID:** `EXPEDITION-DOC-03`  
**Investigation Type:** FilmCraft Subsystem Audit & Capability Matrix  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Reference Project:** FilmCraft (`filmcraft-main/filmcraft-main`)  
**Date of Audit:** October 2026  

---

## 1. Subsystem-by-Subsystem Technical Audit

### 1. Core Document & Project Model (`crates/project`)
- **Key Types:** `Project`, `ProjectItem`, `ItemKind` (`Media`, `Sequence`, `Subclip`, `AdjustmentLayer`, `Graphic`), `Bin`, `Sequence`, `Track`, `TrackItem`, `Transition`, `Marker`.
- **Identifiers:** Typed transparent 64-bit integer wrappers: `ItemId(u64)`, `BinId(u64)`, `TrackId(u64)`, `ClipId(u64)`, `TransitionId(u64)`, `MarkerId(u64)`.
- **Time Representation:** High-precision integer ticks (`Tick(i64)`) via `filmcraft-time`. Timeline position: `start: Tick`, duration: `duration: Tick`, media offset: `source_in: Tick`. Fractional framerates represented as exact rationals (`FrameRate`).
- **Completeness:** **Fully Implemented**. Clean-room equivalent of Premiere Pro's project hierarchy.
- **Runtime Integration:** Production-integrated throughout the FilmCraft workspace.

### 2. Timeline Algebra & Edit Operations (`crates/edit`)
- **Key Modules:** `edit::split_track_at`, `overwrite`, `insert`, `lift`, `extract`, `ripple_delete`, `trims` (Regular, Ripple, Roll, Slip, Slide, Rate Stretch).
- **Sync-Locking:** Comprehensive track sync-lock preservation. `EditError::SyncLockConflict(String)` prevents ripple operations from desynchronizing unlocked audio/video tracks.
- **Keyframe Invariance:** All keyframes are stored in media time (`Tick`), ensuring that splits, regular trims, and slips never require keyframe translation or recalculation.
- **Completeness:** **Fully Implemented**. 944 lines of mathematically rigorous editing logic.

### 3. Command System, Session & Undo (`crates/engine`)
- **Key Types:** `Session`, `CommandSpec`, `command_specs()`, `find(id)`.
- **Registry:** 3,288 lines defining every Premiere-style menu command, shortcut, parameter schema, and enablement predicate (`can_undo`, `has_selection`, `has_edit_points`).
- **Undo/Redo:** Copy-on-write `Arc<Project>` snapshots managed by `History`. Undos are zero-copy pointer swaps; background renderers holding previous `Arc<Project>` instances remain thread-safe.
- **Completeness:** **Fully Implemented**.

### 4. Composition & Rendering Architecture (`crates/render`)
- **Key Types:** `Scene`, `Segment`, `plan::RenderPlan`, `Compositor`, `gpufx`.
- **Render-Bar Estimation:** Implements Premiere Pro's render bar (`preview.rs`). Calculates per-frame execution cost (`cost_ms`) across decoders, CPU fallbacks, and standard effects. Marks timeline segments **red** (exceeds realtime budget), **yellow** (realtime unrendered), **green** (cached ProRes preview), or **no-bar** (native passthrough).
- **Content Hashing:** 128-bit FNV-1a hash (`Segment::hash`) uniquely identifies picture state relative to segment start. Ripple edits preserve render cache tags.
- **Completeness:** **Fully Implemented**.

### 5. GPU Shaders & Acceleration (`crates/gpu`)
- **Technology:** `wgpu` (WebGPU for Rust) with native WGSL shaders.
- **Shaders:** `composite.wgsl` (layer blending, premultiplied alpha math), `fx.wgsl` (transforms, corner-pin, crop), `lut.wgsl` (3D LUT tetrahedral sampling), `mask.wgsl` (Bezier mask rasterization).
- **Completeness:** **Fully Implemented**.

### 6. Video Effects (`crates/render/src/vfx`)
- **Modules:** `blur.rs`, `color.rs`, `distort.rs`, `lights.rs`, `stylize.rs`, `temporal.rs`, `text.rs`.
- **Catalog:** 125 distinct video effects matching Premiere Pro's Standard and Obsolete catalogs.
- **Completeness:** **Fully Implemented** (CPU software kernels and GPU WGSL shaders).

### 7. Transitions (`crates/render/src/transitions`)
- **Modules:** `wipe.rs`, `dissolve.rs`, `motion.rs`, `lights.rs`, `grunge.rs`, `special.rs`, `cards.rs`, `legacy.rs`.
- **Catalog:** 112 transition kinds operating on linear-light premultiplied `f32` RGBA buffers (`Image`).
- **Completeness:** **Fully Implemented**.

### 8. Keyframe Engine (`crates/project/src/keyframe.rs`)
- **Key Types:** `ParamValue` (`Float`, `Vec2`, `Color`, `Bool`, `Choice`, `Text`, `Curve`, `Path`), `Interpolation` (`Linear`, `Hold`, `Bezier`, `AutoBezier`, `ContinuousBezier`, `EaseIn`, `EaseOut`), `Keyframe`, `Param`.
- **Storage:** Keyframes are owned directly by the `Param` struct on the `EffectInstance`, not stored in a disconnected side-table.
- **Temporal Handles:** Bezier curves evaluated via `in_influence` and `out_influence` (default 33.3%).
- **Completeness:** **Fully Implemented**.

### 9. Media & Codec Suite (`crates/codecs`, `media`, format crates)
- **Container Demuxers:**
  - `filmcraft-isobmff`: ISO Base Media File Format (MP4, MOV, 3GP).
  - `filmcraft-matroska`: MKV, WebM parser.
  - `filmcraft-mxf`: Material Exchange Format (OP1a, OP-Atom, Avid MXF).
  - `filmcraft-cfb`: Compound File Binary format.
  - `filmcraft-mpegts`: MPEG-2 Transport Stream (`.ts`, `.m2ts`, `.mts`) and Program Stream (`.mpg`, `.vob`).
- **Video Decoders:**
  - `filmcraft-h264`, `hevc`, `vp9`, `prores`, `dnx`, `apv`, `av1`.
  - OS Hardware Decoders: `codecs/src/hw.rs` integrates DirectX Video Acceleration (DXVA2/D3D11VA on Windows) and VideoToolbox (macOS).
- **Audio Decoders:** `filmcraft-aac`, `ac3`, `ogg` (Opus & Vorbis), `audio::AudioFileSource` (MP3, FLAC, WAV).
- **GOP Random Access:** `codecs/src/gop.rs` provides GOP-aware decoding. Seeks to the preceding keyframe and decodes forward, populating a shared LRU frame budget (`FRAME_BUDGET`).
- **External Binaries:** **Zero**. Completely self-contained within Rust.
- **Completeness:** **Fully Implemented**.

### 10. Audio Processing & DSP (`crates/audio-dsp`)
- **Modules:** `loudness.rs` (EBU R128 and ITU-R BS.1770-4 momentary, short-term, integrated LUFS and true-peak), `biquad.rs` (parametric EQ, high/low shelf, notch), `ducking.rs` (sidechain music ducking under dialog), `effects/dynamics.rs` (compressor, limiter, gate, expander), `effects/reverbs.rs`, `effects/declick.rs`.
- **DAW Mixer:** `filmcraft-project::mixer::MixerStrip` provides master tracks, submix buses, track sends, and volume/pan automation curves (`crates/render/src/mixer.rs`).
- **Completeness:** **Fully Implemented**.

### 11. Color Management & Video Scopes (`crates/color`, `crates/scopes`)
- **Color Spaces:** Rec.709, Rec.2020, sRGB, DCI-P3, ACEScg, ACEScc, ARRI LogC3, ARRI LogC4, Sony S-Log3, Canon Log 2/3, Panasonic V-Log, REDWideGamutRGB.
- **3D LUTs:** `.cube` parser and tetrahedral 3D interpolation.
- **Video Scopes:** Pure Rust SIMD / GPU scopes (`crates/scopes/src/paint.rs`):
  - Luma Waveform (IRE scale).
  - RGB Parade & YCbCr Parade.
  - Vectorscope (75% / 100% color bars targets).
  - Histogram (RGB & Luma).
  - CIE 1931 xy Chromaticity Diagram.
- **Completeness:** **Fully Implemented**.

### 12. Captions & Speech-to-Text (`crates/captions`, `crates/speech`)
- **Broadcast Captions:** Parsers and writers for CEA-608 (Line 21 closed captions), SCC, MCC (MacCaption), SRT, WebVTT, STL (EBU Subtitling), and TTML.
- **Speech STT:** `filmcraft-speech` incorporates an in-process Rust Whisper model (`whisper/model.rs`, `whisper/tokenizer.rs`, `mel.rs`, `vad.rs`, `diarize.rs`) for offline voice transcription and diarization.
- **Completeness:** **Fully Implemented**.

### 13. Project Interchange (`crates/interchange`)
- **Supported Formats:** Final Cut Pro 7 XML (XMEML), Final Cut Pro X XML (FCPXML), CMX 3600 EDL, OpenTimelineIO (`otio.rs`), Avid Log Exchange (`ale.rs`), Advanced Authoring Format (`aaf/`), Open Media Framework (`omf/`).
- **Completeness:** **Fully Implemented**.

### 14. Export & Rendering Pipeline (`crates/export`)
- **Pipeline:** Multi-threaded export scheduler (`pipeline.rs`) supporting pacing, hardware encoding, multi-channel audio layout, and MXF/MP4 container packaging.
- **Encoders:** `filmcraft-h264enc` (pure Rust H.264 baseline/main/high encoder), ProRes, DNx, plus hardware encoder bindings.
- **Completeness:** **Fully Implemented**.

### 15. User Interface (`crates/ui-egui`)
- **Technology:** Immediate-mode GUI built with `egui` 0.36 and `eframe`.
- **Panels:** Project bin, Source monitor, Program monitor, Timeline with track headers, Effect Controls, Lumetri Color, Essential Sound, Captions/Transcript, Markers, Scopes.
- **Completeness:** **Complete for functional testing; NOT suitable for Octavius UI replacement**.

---

## 2. Complete FilmCraft Feature Inventory Table

| Subsystem Domain | Specific Feature | Primary Crate | Key Structs / Traits | Public API Entry Points | Completeness | Runtime Status |
|---|---|---|---|---|---|---|
| **Document Model** | Project & sequence hierarchy | `filmcraft-project` | `Project`, `Sequence`, `TrackItem` | `Project::new()`, `Sequence::new()` | Complete | Production |
| **Timebase** | High-precision tick time | `filmcraft-time` | `Tick`, `TimeRange`, `FrameRate` | `Tick(i64)`, `FrameRate::fps24()` | Complete | Production |
| **Edit Algebra** | Overwrite, insert, ripple delete | `filmcraft-edit` | `EditCtx`, `TrimMode`, `Edge` | `overwrite()`, `insert()`, `ripple_delete()` | Complete | Production |
| **Trims** | Slip, slide, roll, rate stretch | `filmcraft-edit` | `TrimMode`, `EditError` | `trim_item()`, `slip_item()`, `slide_item()` | Complete | Production |
| **Command System** | Premiere menu commands | `filmcraft-engine` | `CommandSpec`, `Session` | `command_specs()`, `Session::execute()` | Complete | Production |
| **Undo / Redo** | Copy-on-write snapshots | `filmcraft-engine` | `History`, `Arc<Project>` | `Session::undo()`, `Session::redo()` | Complete | Production |
| **Demuxers** | MP4, MOV, MKV, MXF, TS | `filmcraft-codecs` | `Mp4Source`, `MkvSource`, `MxfSource` | `filmcraft_codecs::openers()` | Complete | Production |
| **Video Decoders** | H.264, HEVC, ProRes, VP9, AV1 | `filmcraft-codecs` | `VideoDecoder`, `DecodedFrame` | `VideoDecoder::decode()` | Complete | Production |
| **Hardware Decode**| DXVA2, D3D11VA, VideoToolbox | `filmcraft-codecs` | `HwDecoder`, `HwFrame` | `hw::create_hw_decoder()` | Complete | Production |
| **GOP Cache** | Seek cache for video frames | `filmcraft-codecs` | `GopCache`, `GopStats` | `gop::get_or_decode_frame()` | Complete | Production |
| **Audio Decoders** | AAC, AC3, Opus, MP3, FLAC | `filmcraft-codecs` | `AudioFileSource`, `AacDecoder` | `AudioSource::read_samples()` | Complete | Production |
| **Audio DSP** | Loudness, dynamics, EQ, reverb | `filmcraft-audio-dsp` | `LoudnessMeter`, `Biquad`, `Dynamics` | `loudness::measure_ebu_r128()` | Complete | Production |
| **Audio Mixer** | DAW track strips, submix, duck | `filmcraft-project` | `MixerStrip`, `TrackSend` | `render::mixer::render_audio()` | Complete | Production |
| **Render Bar** | Segment cost & ProRes cache | `filmcraft-render` | `Segment`, `RenderPlan` | `preview::estimate_segments()` | Complete | Production |
| **GPU Shaders** | wgpu layer blending, fx, lut | `filmcraft-gpu` | `GpuPipeline`, `TexturePool` | `GpuPipeline::composite()` | Complete | Production |
| **Color Spaces** | ACES, Rec.2020, Log gamuts | `filmcraft-color` | `ColorSpace`, `ColorTransform` | `ColorTransform::apply()` | Complete | Production |
| **3D LUTs** | .cube parser & tetrahedral int | `filmcraft-color` | `Lut3D`, `Tetrahedral` | `Lut3D::from_cube_str()` | Complete | Production |
| **Video Scopes** | Parade, Vectorscope, Histogram | `filmcraft-scopes` | `ScopeRenderer`, `Histogram` | `ScopeRenderer::render_parade()` | Complete | Production |
| **Video Effects** | 125 Premiere Pro filters | `filmcraft-render` | `EffectDef`, `EffectInstance` | `render::vfx::apply_effect()` | Complete | Production |
| **Transitions** | 112 video transition kernels | `filmcraft-render` | `TransitionDef`, `Image` | `render::transitions::paint()` | Complete | Production |
| **Keyframes** | Bezier curves with influence | `filmcraft-project` | `Param`, `Keyframe`, `ParamValue` | `Param::evaluate_at()` | Complete | Production |
| **Masks & Track** | Bezier mask paths & LK tracking| `filmcraft-project` | `Mask`, `MaskPath`, `TrackMethod` | `render::track::track_step()` | Complete | Production |
| **Subtitles** | CEA-608, SCC, MCC, SRT, VTT | `filmcraft-captions` | `CaptionTrack`, `CaptionFormat` | `captions::parse()`, `captions::emit()` | Complete | Production |
| **Speech STT** | Pure Rust Whisper inference | `filmcraft-speech` | `WhisperModel`, `Transcript` | `speech::transcribe()` | Complete | Production |
| **Interchange** | FCP7, FCPXML, EDL, OTIO, AAF | `filmcraft-interchange`| `Fcp7Project`, `OtioTimeline` | `interchange::import()`, `export()` | Complete | Production |
| **Video Export** | MP4, MXF container render | `filmcraft-export` | `ExportPipeline`, `ExportJob` | `export::run_export()` | Complete | Production |
| **Video Encoder** | Pure Rust H.264 encoder | `filmcraft-h264enc` | `H264Encoder`, `EncSettings` | `H264Encoder::encode_frame()` | Complete | Production |
| **User Interface** | egui 0.36 panels & controls | `filmcraft-ui-egui` | `FilmCraftApp`, `Panel` | `eframe::run_native()` | Complete | Production (`egui`) |
