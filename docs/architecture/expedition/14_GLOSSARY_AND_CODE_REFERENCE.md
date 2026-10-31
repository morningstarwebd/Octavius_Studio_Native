# 14. GLOSSARY AND CODE REFERENCE

**Document ID:** `EXPEDITION-DOC-14`  
**Investigation Type:** Architectural Glossary, Symbol Dictionary & Cross-Reference  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Reference Project:** FilmCraft  
**Date of Audit:** October 2026  

---

## 1. Domain Terminology Glossary

- **ACES (Academy Color Encoding System):** A global standard for color management across motion picture production. FilmCraft implements ACEScc and ACEScg in `filmcraft-color`.
- **Clip-Local Time:** Timestamp measured relative to the in-point of an individual clip ($0.0 = \text{clip display.from}$). Used by Octavius for keyframe evaluation.
- **Decoder Cursor Isolation:** Architecture ensuring that seeking or decoding frames for timeline preview does not disrupt or reposition the decoder cursor used by an active background export task.
- **Donor:** Internal project terminology referencing the `filmcraft-main` repository, from which 81 effect/transition kernels and tracking algorithms were originally adapted.
- **EBU R128:** European standard for audio loudness normalization based on ITU-R BS.1770. Implemented in `filmcraft-audio-dsp::loudness`.
- **FNV-1a Hash:** Fowler–Noll–Vo non-cryptographic 128-bit hash function used by FilmCraft's preview cache to track timeline segment state.
- **GOP (Group of Pictures):** A sequence of inter-frame compressed video frames bounded by IDR keyframes. FilmCraft's `codecs::gop` caches entire GOPs in memory for fast random-access scrubbing.
- **J-Cut / L-Cut:** Split edits where the audio begins before the video changes (J-cut) or the video changes while audio from the previous shot continues (L-cut).
- **Lucas-Kanade (LK) Optical Flow:** Differential optical flow algorithm used in Octavius (`ner-renderer/src/vendor/track_donor.rs` and `apps/desktop/src-tauri/src/mask_tracking.rs`) for feature-point tracking.
- **Matte Revision Chain:** Octavius-exclusive data structure (`apps/editor-ui/src/features/editor/rotoscope/browser/revision-chain.ts`) tracking interactive AI segmentation corrections across video frames.
- **Media-Time Keyframes:** Keyframes whose timestamps are stored relative to the source media's timeline (`source_in`) rather than the sequence timeline. Ensures that splits and regular trims never require shifting keyframe timestamps.
- **Optimistic UI Projection:** Front-end design pattern where the user interface updates immediately during interactive gestures without waiting for native IPC round-trip confirmation.
- **Power Words:** Words within dialog transcripts identified by NLP models (Sentence-Transformers) as carrying significant emotional or thematic weight, triggering visual kinetic caption animations.
- **RANSAC (Random Sample Consensus):** Iterative algorithm used in mask tracking to fit a robust affine transform while rejecting outlier feature vectors.
- **Rate Stretch Tool:** Timeline editing tool that alters clip playback speed to fit an authored timeline duration gap.
- **Render-Bar Segment:** Contiguous region of a sequence bounded by layer cuts whose compositing cost is evaluated as Red (unrenderable in real time), Yellow (real-time native), Green (rendered preview cache), or No-bar (native pass-through).
- **Ripple Delete:** Editing operation that removes an item and automatically closes the resulting gap by shifting downstream clips left.
- **Roll Edit:** Bidirectional trim modifying the out-point of an outgoing clip and the in-point of an incoming clip simultaneously without altering sequence duration.
- **Slip Edit:** Editing operation that shifts the source media in/out points of a clip while leaving its timeline position and duration unchanged.
- **Slide Edit:** Editing operation that moves a clip along the timeline while adjusting the adjacent clips' head and tail boundaries to accommodate the movement.
- **Sync-Lock:** Track property ensuring that edits (such as ripple deletes or inserts) on one track simultaneously shift clips on other tracks to preserve audio/video synchronization.
- **Tick:** High-precision integer time unit ($1 \text{ second} = 254,016,000,000 \text{ ticks}$) implemented in `filmcraft-time` to eliminate floating-point drift.
- **WebView2 SharedBuffer:** Direct inter-process memory sharing bridge (`apps/desktop/src-tauri/src/preview_sink.rs`) passing raw RGBA frames from Rust into the webview canvas texture without serialization.
- **XMEML:** XML format representing Final Cut Pro 7 interchange projects, supported by Octavius (`@octavius/connector`) and FilmCraft (`filmcraft-interchange::fcp7`).

---

## 2. Key Code Symbol Reference

### Octavius Studio Native Codebase

| Symbol | Symbol Type | File Location | Subsystem Description |
|---|---|---|---|
| `Project` | Struct | `rust/engine/crates/octavius-core/src/model.rs:108` | Canonical document model matching TypeScript project schema |
| `Clip` | Struct | `rust/engine/crates/octavius-core/src/model.rs:112` | Timeline clip instance with `display`, `trim`, `Transform`, `details` |
| `Transform` | Struct | `rust/engine/crates/octavius-core/src/model.rs:52` | Spatial transformation: `x`, `y`, `scale_x`, `scale_y`, `rotate`, `opacity` |
| `EditorCommand` | Enum | `rust/engine/crates/octavius-core/src/commands.rs:86` | SCREAMING_SNAKE action union (`ADD_CLIP`, `MOVE_CLIP`, `SPLIT_CLIP`, etc.) |
| `HistoryManager` | Struct | `rust/engine/crates/octavius-core/src/history.rs:32` | Native undo/redo stack manager with bounded state history |
| `Store` | Struct | `rust/engine/crates/octavius-app/src/dispatch.rs:45` | Thread-safe session container wrapping canonical `Project` state |
| `PreviewSink` | Trait | `apps/desktop/src-tauri/src/preview_sink.rs:65` | Abstract consumer receiving rendered preview frames |
| `SharedBufferSink` | Struct | `apps/desktop/src-tauri/src/preview_sink.rs:188` | Windows Win32/WebView2 COM zero-copy shared memory publisher |
| `PreviewRing` | Struct | `apps/desktop/src-tauri/src/preview_pipeline.rs:88` | Multi-slot ring buffer coordinating render workers and presentation |
| `ExportPipeline` | Struct | `rust/export/crates/runtime/src/pipeline.rs:55` | Offline multi-threaded rendering, encoding, and muxing scheduler |
| `ExportSnapshot` | Struct | `rust/export/crates/protocol/src/snapshot.rs:70` | Frozen JSON render contract describing active tracks, clips, and keyframes |
| `Compositor` | Struct | `rust/export/crates/renderer/src/compositor.rs:42` | Software and GPU layer compositing and transition evaluator |
| `dispatchEditorCommand` | Function | `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:65` | Single front-end dispatch gateway routing actions to TS or Rust |
| `nativeContentRouter` | Object | `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts:40` | Wraps and bundles commands for `invoke("octavius_dispatch")` |
| `track_donor` | Module | `rust/export/crates/renderer/src/vendor/track_donor.rs` | Pyramidal Lucas-Kanade optical flow and RANSAC affine tracking |

---

### FilmCraft Reference Codebase

| Symbol | Symbol Type | File Location | Subsystem Description |
|---|---|---|---|
| `Project` | Struct | `filmcraft-main/crates/project/src/lib.rs:5` | Tree of bins, flat map of `ProjectItem`s, copy-on-write `Arc` wrapper |
| `ProjectItem` | Struct | `filmcraft-main/crates/project/src/lib.rs:286` | Generic project entity (`Media`, `Sequence`, `Subclip`, `AdjustmentLayer`) |
| `Sequence` | Struct | `filmcraft-main/crates/project/src/lib.rs:710` | NLE sequence holding video/audio `Track`s, markers, and audio settings |
| `TrackItem` | Struct | `filmcraft-main/crates/project/src/lib.rs:497` | Clip instance on sequence track; owns `Param` effects and keyframes |
| `Tick` | Struct | `filmcraft-main/crates/time/src/lib.rs:14` | Integer timestamp representation ($254,016,000,000 \text{ ticks/sec}$) |
| `FrameRate` | Struct | `filmcraft-main/crates/time/src/lib.rs:88` | Rational frame rate representation (numerator / denominator) |
| `split_track_at` | Function | `filmcraft-main/crates/edit/src/lib.rs:93` | Splits track item at tick $t$, creating continuous media offset |
| `overwrite` | Function | `filmcraft-main/crates/edit/src/lib.rs:210` | Replaces underlying material on target tracks |
| `insert` | Function | `filmcraft-main/crates/edit/src/lib.rs:340` | Pushes material right on target and sync-locked tracks |
| `ripple_delete` | Function | `filmcraft-main/crates/edit/src/lib.rs:480` | Closes gaps across targeted tracks; enforces `SyncLockConflict` |
| `CommandSpec` | Struct | `filmcraft-main/crates/engine/src/commands.rs:23` | Premiere Pro menu command definition with enablement predicates |
| `Session` | Struct | `filmcraft-main/crates/engine/src/session.rs:45` | Engine session owning `Arc<Project>`, playback state, and command journal |
| `Segment` | Struct | `filmcraft-main/crates/render/src/preview.rs:70` | Contiguous render-bar region bounded by cuts; holds 128-bit FNV-1a hash |
| `cost_ms` | Function | `filmcraft-main/crates/render/src/preview.rs:115` | Estimates per-frame execution latency to assign Red/Yellow/Green bar |
| `LoudnessMeter` | Struct | `filmcraft-main/crates/audio-dsp/src/loudness.rs:35` | EBU R128 and ITU-R BS.1770-4 broadcast loudness metering |
| `ducking` | Function | `filmcraft-main/crates/audio-dsp/src/ducking.rs:42` | Automates music bed attenuation under dialog audio |
| `VideoDecoder` | Trait | `filmcraft-main/crates/codecs/src/video.rs:25` | Interface implemented by pure-Rust and OS hardware video decoders |
| `GopCache` | Struct | `filmcraft-main/crates/codecs/src/gop.rs:50` | Shared LRU cache buffering entire GOPs during video playback |
| `ScopeRenderer` | Struct | `filmcraft-main/crates/scopes/src/paint.rs:40` | SIMD/GPU accelerated Luma Waveform, Parade, Vectorscope rasterizer |

---

## 3. Cross-Repository Concept Map

| Industry NLE Concept | Octavius Studio Native | FilmCraft Reference | Architectural Alignment |
|---|---|---|---|
| **Timeline Time** | `display { from, to }` (ms `f64`) | `start: Tick`, `duration: Tick` (`i64`) | Convert at IPC boundary: $1\text{ms} = 2.54\times 10^8\text{t}$ |
| **Media Offset** | `trim { from, to }` (ms `f64`) | `source_in: Tick` (`i64`) | Source start mapping |
| **Playhead Marker** | `UiState.playheadMs: f64` | `Session.playhead: Tick` | Synchronized over Tauri transport clock |
| **Cut Operation** | `SPLIT_CLIP` (`reducer/trim.rs`) | `edit::split_track_at()` | FilmCraft preserves media-time keyframes |
| **Track Sync Locking**| Absent | `SyncLockConflict` check | Adopt FilmCraft sync-lock protection |
| **Preview Presentation**| Win32 WebView2 SharedBuffer | Immediate-mode `egui` textures | **Retain Octavius SharedBuffer** |
| **Render Cache** | In-memory frame LRU | Segment FNV-1a hash + ProRes disk cache | **Adopt FilmCraft Segment cache** |
| **Color Grading** | WebGL shader uniforms | Lumetri HDR + 3D LUTs (`.cube`) | **Adopt FilmCraft color engine** |
| **Audio Loudness** | None (Peak normalization) | EBU R128 Integrated / True-Peak | **Adopt FilmCraft audio-dsp** |
| **Smart Ducking** | None | Sidechain envelope follower | **Adopt FilmCraft audio-dsp** |
| **Video Scopes** | JavaScript Canvas pixel loops | Native SIMD / GPU rasterizer | **Adopt FilmCraft scopes** |
| **AI Rotoscoping** | SAM + disk-staged matte revisions | None | **Retain Octavius exclusive** |
| **Autonomous Agent** | Agent X + Chromium CDP host | Text MCP prompt hooks | **Retain Octavius exclusive** |
| **Screen Capture** | Win32 GDI / Graphics Capture | None | **Retain Octavius exclusive** |
