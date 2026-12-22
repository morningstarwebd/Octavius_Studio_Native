# OCTAVIUS COMPLETE CAPABILITY MATRIX

Every discovered capability, its implementation status and its limitation.
Status vocabulary: **Reachable** (fully implemented and reachable) · **Integration-unverified** ·
**Partial** · **Unused** · **Mock/placeholder** · **Duplicated** · **Legacy** ·
**Broken/inconsistent** · **Unverified** (no runtime evidence).

Evidence anchors point into `drafts/01-09` (each with `file:line` detail) and to files read
by the lead.

## A. Editing and timeline

| Capability | Status | Evidence / limitation |
|---|---|---|
| Timeline core: tracks, clips, ruler, playhead, markers | Reachable | draft 01 #10; `timeline.tsx:690-770` |
| Clip move drag (deadzone, snap, auto-scroll, new-track affordance, Escape cancel, one native batch) | Reachable | draft 01 #11; `timeline-drag-session.ts:160-524` |
| Trim: normal, ripple, recovery; rate/reverse aware | Reachable | draft 01 #12, 02 §4.2; `trim.rs:8-296` |
| Split/razor at hover or playhead | Reachable | draft 01 #13; `clips.rs:396-535` |
| Ripple delete (plan → apply, stale-plan refusal, linked scope) | Reachable | draft 02 §4.5; `ripple_delete/planner.rs` |
| Overwrite resolution on drop | Reachable | draft 01 #16, 02 §4.3 |
| Roll / slip / slide operations | Unused in production | Registry marks them TestOnly; no production producer (draft 02 §3.2) |
| Multitrack editing, track order, paired V/A tracks | Reachable | draft 02 §2.2 |
| Linked clip groups | Reachable | `reducer/clips.rs:194-207` |
| Nested/compound sequences (merged clips) | Partial | Model supports recursive `merged_clip_data`; GPU nested path diverges (draft 05 P1) |
| Track lock / mute / hidden / solo | Reachable | draft 02 §2.2; central lock guard `reduce.rs:33-40` |
| Playback speed / reverse | Broken-inconsistent | Three speed models coexist (draft 02 #2) |
| Frame accuracy / rational timebase | Reachable | `time.rs:10-12`; Tick 254,016,000,000/s |
| Keyframes (tracks, panel, curve editor) | Reachable | draft 01 #18; three representations coexist (draft 02 §2.5) |
| Transition create/edit/resize | Reachable | draft 01 #17; 70 defs (see E) |
| Transition parameter keyframing | Missing | No keyframe path for transition params (draft 02 §6.2, 05 D14) |
| Markers (timeline and source) | Reachable | `reduce.rs:952-1017` |
| Selection / multi-selection | Reachable | `reduce.rs:472-487` |
| Undo/redo | Reachable, limited | 120-entry / 64 MiB cap; most edits store whole-project snapshots (draft 02 §5) |
| Clipboard copy/cut/paste | Reachable; fenced bug | `COPY_SELECTION` no-op through fenced API (draft 03 D1) |
| Timeline navigation / zoom / scroll | Reachable | `reduce.rs:488-513` |
| Large-timeline performance | Unverified | No benchmark executed |

## B. Media management

| Capability | Status | Evidence / limitation |
|---|---|---|
| Import pipeline (native asset store, SHA-256 content-addressed) | Reachable (desktop only) | `asset_store.rs:126-160`; browser ingest throws (`native-ingest.ts:60-66`) |
| Media probing (ffprobe subprocess) | Reachable | draft 04 |
| Metadata extraction | Reachable | draft 04 |
| Thumbnail generation | Unused in Rust | No Rust callers found (draft 04) |
| Waveform generation | Reachable | `octavius_audio_waveform_*` commands |
| Proxy handling / relink registry | Partial/unused | Registry has no Rust callers (draft 04) |
| Missing-media handling, legacy storage modes | Reachable | `persistence_ops.rs:283-336` |
| Media cache (preview cache, frame cache) | Reachable | draft 04; 10 GiB LRU preview cache disabled by default |
| Asset references / lifecycle / deletion | Reachable | draft 04, 08 |
| Background processing (extraction, clipping worker) | Reachable | `clipping_worker.rs`; `upload-store.ts:839-1087` |
| Large-file handling | Partial | Streaming ingest with one-pass hash; performance unverified |
| Supported media formats | Unverified matrix | Wide via FFmpeg/GStreamer; exact list not established |
| Variable frame rate | Partial | PTS tables in `time_convert.rs:145-348`; end-to-end VFR unverified |
| A/V sync | Reachable (video-anchored) | draft 04 |
| Multi-project media reuse | Reachable | Content addressing |

## C. Playback and preview

| Capability | Status | Evidence / limitation |
|---|---|---|
| Program-monitor decode (GStreamer) | Reachable | Exclusive video decoder for program monitor; no FFmpeg preview fallback (draft 04) |
| Probe/thumbnail/WAV/preview-cache decode (FFmpeg subprocess) | Reachable | draft 04 |
| Frame scheduling (newest-wins), 4-slot ring with fences | Reachable | draft 04 |
| Playback clock, A/V sync, preroll | Reachable | `playback_clock.rs` (693 lines read); 500 ms preroll cap (`state/core.rs:34`) |
| Seek / scrub | Reachable | draft 04 |
| Preview quality governor / degradation ladder | Reachable | draft 04 |
| WebGPU preview canvas with WebGL2 fallback (ORPV v2) | Reachable | `webgpu-preview-canvas.tsx:1-110` |
| Native HWND preview surface | Experimental | Env-gated `OCTAVIUS_NATIVE_PREVIEW_SURFACE` (draft 01 #33) |
| Source monitor | Reachable (desktop) | dt clock with blocking decode (draft 04) |
| Dropped-frame handling / stability | Unverified | Instrumentation exists in Rust; final paint latency unmeasured |
| Memory bounds | Reachable | ORPV retention 64 MiB soft / 256 MiB hard (draft 04) |

## D. Rendering and compositing

| Capability | Status | Evidence / limitation |
|---|---|---|
| Scene evaluation → EvaluatedFrame | Reachable | `evaluation/src/lib.rs:75-254` |
| Render-graph DAG (14 node kinds), validation, cycles | Reachable | `render-graph/src/{types,validate}.rs` |
| CPU renderer (TimelineRenderer) | Reachable | `renderer/src/timeline/core.rs:297` |
| GPU renderer (wgpu executor) | Reachable | `gpu/src/executor/core.rs:203-362` |
| Per-frame CPU/GPU routing by feature support | Reachable | `pipeline.rs:301-411` |
| Compositing, alpha (straight/premultiplied), 28 blend modes | Reachable; parity risks | `color.rs:110-337`; additive blend differs CPU/GPU (draft 05 P7) |
| Masks (oval/rect/custom/matte, combine modes) | Reachable; divergence | CPU source-space vs GPU box-space (draft 05 P2) |
| Transform / crop / opacity | Reachable | `builder.rs:502-680` |
| Group/nested compositing | Broken-inconsistent | Merged-clip GPU path diverges (draft 05 P1) |
| Working precision RGBA8 default / RGBA16F quality | Reachable | `render-graph/src/types.rs:18-48` |
| FP16 quality profile | Partial | Only 6 transition kinds qualified; no CPU fallback (draft 05 P4) |
| HDR rendering | Missing at output | Renderer output SDR Rec.709 only (draft 05 §5.2) |
| Intermediate buffers, texture pooling, readback ring | Reachable | `readback_ring.rs:30-59`; 64/32/0 MB pools |
| Render caching / scheduling | Reachable | drafts 04, 05 |
| Preview/export consistency | Unverified / divergent paths | Same evaluation core; divergent kernels |

## E. Effects and transitions

Counts are source-derived (draft 02 §6, draft 05 §3-4).

| Capability | Status | Evidence / limitation |
|---|---|---|
| Video effect catalogue | 120 definitions (17 FilmImpact disabled) | `effects_registry/mod.rs:35-156`; 415 controls, 254 animatable |
| CPU effect kernels | 113 kinds | `renderer/src/timeline/effects.rs:226-1559` |
| GPU effect shaders | 106 kinds (52 legacy + 54 through 7 generic family bodies) | `gpu/executor/effects/coverage.rs:22-81` — approximation risk |
| CPU-only effects | 22 kinds by contract | `protocol/src/effect_backends.rs:9-105` |
| Effect parameters | 552-field flat struct; GPU uniform 248 f32 | `evaluation/.../params.rs:4`; `gpu/.../params.rs:14-17` |
| Effect keyframing | Reachable | `bridges.rs:207-236`; flat-map limitation (draft 05 D13) |
| Transition catalogue | 70 defs, 195 controls, 15 disabled | `transitions_registry.rs`; `enabled_transitions()` = 52 (asserted `transitions.rs:560`) |
| GPU transitions | 48 kinds (list) | `animation.rs:48-97`; 3 listed have no GPU arm (draft 05 P5) |
| CPU transitions | 121 implemented; 85 CPU-only | `transitions.rs:496-722` |
| Verified transition list | Dirty data | 155 entries / 133 unique / 22 duplicates (draft 05 D1) |
| Vendored donor transition kernels | 128 kinds across 7 modules | `renderer/src/vendor/transitions/` |
| Effect/transition UI browser | Reachable | "stub"/"analysis" effects shown disabled (draft 01 #20) |
| Effect mask support | Reachable | Mask node attached after transform |
| Fallback behaviour | RGBA8 CPU fallback; FP16 hard error | `pipeline.rs:1544-1624` |

## F. Colour science and grading

| Capability | Status | Evidence / limitation |
|---|---|---|
| Colour-management library: transfer functions, 8 log curves, 10 gamuts, 16 source spaces, 3 working spaces, tone mapping | Reachable (library) | `color/src/{lib,log,spaces,transform}.rs` |
| LUT 1D/3D parse/apply/bake | Implemented; not wired to render graph | No user-LUT stage (draft 05 D11) |
| Global grading pass (45 params, CPU+GPU ports) | Reachable | `grading.rs:20-72`; `gpu/shaders/grading.rs` |
| Lumetri effect (modules, looks, clamps) | Reachable | `renderer/src/lumetri.rs:295-764`; 7 modules |
| White balance / exposure / contrast / saturation / curves / wheels | Reachable in both systems | Semantics disagree between them (draft 05 D6) |
| HDR tools | Library only | `GradeSpace` not wired to grading kernels (draft 05 §5.1) |
| Scopes: waveform, parade, histogram, vectorscope | Reachable; limited | `scopes.rs:42-120`; 8-bit SDR only; Tauri scopes command untested |
| Bit depth | RGBA8 / FP16 working | `renderer/src/frame.rs:21-32` |
| CPU/GPU colour consistency | Unverified; two PQ normalisations | `color/lib.rs:276` vs `color/transform.rs:25,43` (draft 05 D5) |
| Export colour accuracy | Partial | SDR Rec.709; RGB→YUV matrix left to FFmpeg defaults (draft 07) |

## G. Audio

| Capability | Status | Evidence / limitation |
|---|---|---|
| Audio decode (Symphonia; FFmpeg extraction) | Reachable | draft 06 |
| Mixing / AudioSession (seekable per-clip mixer) | Reachable | `state/core.rs:70-84`; draft 06 |
| DSP rack: 31 SoundCraft plugins, ~50 rack effect kinds mapped to real stages | Reachable | `plugins.rs:20-52`; `rack/builder.rs:320-572` |
| Effects: EQ, compressor, limiter, denoise, reverb etc. | Reachable (real DSP) | draft 06 |
| Master true-peak limiter (−1 dBTP, 4× polyphase) | Reachable | `master_limiter.rs:1-80` |
| RNNoise noise reduction | Reachable but narrowly wired | Only `octavius-audio-lab-core` (`process.rs:155-170`); export rack `noise-reduction` is a different algorithm |
| Resampling | Reachable; duplicated | Two resamplers across render paths (draft 06) |
| Automation / keyframes | Reachable | draft 06 |
| Crossfades / clip fades | Reachable | draft 06 |
| Multichannel handling | Partial | Unverified beyond stereo in inspected path |
| Playback/export continuity | Partial | cpal underrun path feature-gated; unverified |
| Real-time performance | Unverified | No audio benchmark executed |

## H. Captions, text and graphics

| Capability | Status | Evidence / limitation |
|---|---|---|
| Text clip creation, text model, animation gallery (12 animations) | Reachable | `text.rs:24-278`; duplicated creation logic in UI |
| Fonts: 991 faces / 187 families / 124 definitions | Reachable | `fonts_registry/*` |
| Typography rendering (rustybuzz shaping + ab_glyph) | Reachable | `rust/export` typography IR; `renderer/src/fonts.rs` |
| Caption templates (31 templates, 8 categories) | Reachable | `caption_templates_registry.rs:10-87` |
| Local transcription (whisper.cpp via whisper-rs) | Reachable | draft 06; model download commands |
| Word-level timing with provenance (Whisper/ForcedAlignment/Interpolated) | Reachable | `word.rs:8-52` |
| Forced alignment | Unused/reserved | Not linked (draft 06) |
| LLM caption refinement | Mock (identity stub) | draft 06 |
| Language detection / multilingual | Partial | Implemented; quality unverified |
| Caption editing panel | Reachable | `subtitle-panel.tsx`; `subtitle-edit-panel.tsx` |
| Caption import SRT/VTT | Reachable | `caption-file-import.ts` |
| Export fidelity of captions | Unverified | draft 06 |

## I. Export and encoding

| Capability | Status | Evidence / limitation |
|---|---|---|
| Export architecture | Two pipelines | Streaming `pipeline.rs` (desktop) vs buffered legacy WS `job.rs` (draft 07) |
| In-house encoder | Unimplemented | `VideoEncoderBackend` trait with zero impls; FFmpeg subprocess does all encoding (draft 07) |
| Codec surface | FFmpeg-dependent | 26 video codecs / 15 containers / 9 audio codecs in rulebook, runtime-probed |
| Hardware acceleration | Partial | Fallback-only; `AccelMode` accepted and never read (draft 07) |
| Resolution / fps / bitrate / quality settings | Reachable | draft 07 |
| Audio encoding | Reachable via FFmpeg | AAC/MP3/PCM/FLAC/Opus/Vorbis/AC-3/E-AC-3/ALAC |
| Muxing | Reachable | `mp4` crate + FFmpeg paths (draft 07) |
| Progress / cancel / watchdog | Reachable | `export_watchdog.rs`; cancel checked every 10 frames on WS path |
| Error recovery / atomic promote | Reachable | backup-swap promotion (draft 07) |
| Output extension correctness | Broken | MXF/AVI/FLV/TS/Ogg/EXR/DPX/Targa collapse to `.mp4`; sequence exports cannot pass save dialog |
| Bake job | Broken | Silently substitutes a `lavfi` placeholder and reports success |
| Presets / ExportPause | Advertised only | No implementation (draft 07) |
| Preview/export parity | Unverified | Same core, different kernels/paths |
| Throughput / memory | Partial | Streaming path constant-memory; WS path buffers all frames |

## J. AI and intelligent editing

| Capability | Status | Evidence / limitation |
|---|---|---|
| AI gateway (providers, streaming, credentials, tracing) | Reachable | draft 09; 6 presets + custom; keyring vault |
| Agent X tool registry and editor tools | Reachable | draft 01 #39-40; 50 tool files |
| Natural-language editing via agent tools | Reachable | Task-level native batches (one undo entry) |
| Media search (Pexels) | Reachable (desktop) | Pexels only; web fallback route missing (draft 01 #41) |
| Browser agent (Chromium + CDP) | Reachable (desktop) | draft 09; research budgets/path policy |
| Automatic captions / transcription | Reachable (local whisper) | draft 06 |
| Speaker handling | Unverified | Not established in inspected sources |
| Highlight detection / clipping | Reachable | Clipping worker (draft 06) |
| Rotoscoping / segmentation / mask intelligence | Reachable with fallback | SAM 2.1 Tiny ONNX + heuristic fallback (draft 05 §2.10); engine identity not reported to user |
| Object tracking / mask tracking | Reachable | `octavius_mask_track_sequence`, `mask_tracking.rs` |
| Scene detection | Unverified | Not established in Rust sources |
| Model management / download | Reachable | caption model commands |
| Offline inference | Reachable | whisper local; ONNX local |
| Hardware acceleration for inference | Partial | ORT DirectML/CPU; unverified on host |
| Agent execution boundaries | Reachable | Browser budgets, path policies, consent gates (draft 09) |

## K. UX and application interaction

| Capability | Status | Evidence / limitation |
|---|---|---|
| App shell, routes, providers, boot | Reachable | draft 01 #1; `/edit/[...id]` ignores id (D-10) |
| Responsive layout ≥1024 px / <1024 px | Partial | Below 1024 px no timeline, project panel or effect controls (D-03) |
| Resizable panels + fullscreen/floating expansion | Reachable | draft 01 #3-4 |
| Workspace save/restore | Partial | Visibility only, no sizes (D-09) |
| Project/media panel | Reachable | draft 01 #6 |
| Program/source monitors, transport | Reachable | draft 01 #30-32; grid props ignored |
| Effect Controls inspector | Reachable | Unreachable inner empty state (draft 01 #19) |
| Colour workspace / Lumetri panel | Reachable | draft 01 #21 |
| Audio Lab, audio graph, session health HUD | Reachable | draft 01 #23-25 |
| Captions panel / preview | Reachable | draft 01 #26-29 |
| Export workspace | Reachable (desktop) | draft 01 #43-45 |
| Project management Save/Open/Save As | Reachable (desktop) | draft 01 #47 |
| New Project | Partial | `octavius_new_project` never called; identity not reset (D-05) |
| Preferences | Partial | 5 of 10 categories are placeholders (draft 01 #57) |
| Keyboard shortcuts | Broken-inconsistent | 12 registered vs 29 ad-hoc listeners + 34 JSX handlers (D-07) |
| Context menus | Duplicated | 4 implementations (D-08) |
| Drag and drop | Duplicated | 3 mechanisms (draft 01 #61) |
| Accessibility | Partial | 304 aria attributes; modal focus traps missing; no a11y tests (draft 01 #66) |
| Loading/error/empty states | Partially consistent | Many panel-specific implementations (draft 01 #65) |
| VCS / History / Save Version UI | Broken-inconsistent | Kill switch makes actions no-ops with misleading messages (D-01) |
| Crash recovery dialog | Broken-inconsistent | Goes through disabled VCS client (draft 01 #54) |

## L. Reliability, architecture and engineering quality

| Capability | Status | Evidence / limitation |
|---|---|---|
| Single authoritative store + transaction fences/receipts | Reachable | draft 03 §2 |
| Lock ordering documented | Partial | Two lock-held-across-work paths; recovery→store inverse order (draft 03 §5.2) |
| Panic-free central paths | Reachable | Zero unwrap/expect/panic in dispatch/project/core/transport (draft 03 §5.4) |
| NaN panic surface on user data | Partial | `timeline_view.rs:274`; `timeline_ops/markers.rs:40,80` |
| Persistence integrity (atomic writes, capability tokens, schema gate) | Reachable | draft 03 §4 |
| Recovery correctness | Partial | Boot hydrate skips gate; saved_revision gap; silent start failure (D2/D3/D8) |
| VCS integrity (hash verify, fsync, CAS refs, crash recovery) | Reachable (library) | draft 08; kill-switched in production shell |
| Concurrency safety | Partial/unverified | Cross-process asset rename window; out-of-order revision events possible |
| Test declarations (~9,539) | Present | Not executed here; frontend tests not run by CI (D-04) |
| CI coverage | Partial | 4 workflows; UI only typechecked |
| Duplicate implementations | Structural debt | See architecture §10 |
| Dead/legacy code | Present | Slint-era modules, unused ops modules, dead fields (drafts 01-03) |
| Build reliability | Unverified | whisper-rs bindgen/libclang historically blocks shell builds (context docs); no build run here |
