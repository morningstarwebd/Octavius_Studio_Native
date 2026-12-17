# OCTAVIUS PROFESSIONAL QUALITY AUDIT

Subsystem-by-subsystem, source-level investigation of Octavius Studio against professional NLE quality standards (capability reference: Premiere Pro, DaVinci Resolve).

- **Date:** 2026-12-16
- **Repository:** `D:\Octavius_Studio_Native` (HEAD `838c75a0f`)
- **Mode:** read-only. No production code was modified.
- **Evidence rule:** findings are derived from source code (`.rs`, `.ts`, `.tsx`, `WGSL`), exact `file:line`/symbols/commits. Documentation was used only to locate code and is never treated as evidence. Where docs and code disagree, code wins.
- **Verification limit:** no build, test suite, benchmark, or media fixture run was executed in this session. Every claim below is a **static source finding**; runtime claims are marked and deferred to `OCTAVIUS_MEDIA_QUALITY_BASELINE.md`. The companion inventory is `OCTAVIUS_SUBSYSTEM_COVERAGE_MATRIX.md` (83 discovered subsystems).

Defect classes used throughout (Part F of the brief):

| Class | Meaning |
|---|---|
| A | Already sufficiently professional |
| B | Functionally correct, needs algorithmic refinement |
| C | Current architecture limits achievable quality |
| D | Current technology/library inadequate |
| E | Missing functionality limits professional workflow |
| F | Preview and export use inconsistent processing paths |
| G | Quality lost through conversions / precision / synchronization / intermediates |
| H | Insufficient evidence for a conclusion |

---

# PART A — ENGINEERING BASELINE (AS BUILT)

## A.1 Component topology

| Layer | Technology | Evidence |
|---|---|---|
| Editor UI | Next.js 15 / React / TypeScript, 1,012 TS/TSX files (7.4 MB) | `apps/editor-ui/src` |
| Native shell | Tauri 2, 272 registered commands | `apps/desktop/src-tauri/src/app.rs:15-402` |
| Editing engine | Rust `octavius-core` + `octavius-app` | `rust/engine/crates/octavius-core`, `octavius-app` |
| Persistence / history | `octavius-format` (atomic, autosave, recovery) + `octavius-vcs` (226 files, 106 test files) | `rust/engine/crates/octavius-format/src/lib.rs`, `octavius-vcs` |
| Render / export stack | Rust `rust/export`: runtime, evaluation, renderer, gpu (wgpu/WGSL), decoder, encoder, muxer, audio, color, mask-intel | `rust/export/crates` |
| Media backends | GStreamer (preview decode), FFmpeg CLI (export decode/encode/mux/validate), bundled binaries | `rust/export/crates/decoder/src/gstreamer_provider.rs`, `video_provider.rs`, `apps/desktop/src-tauri/src/app.rs:456-480` |
| GPU | wgpu (Rust native) + WebGPU/WebGL2 blit in the webview | `rust/export/crates/gpu`, `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx` |

There are two Rust workspaces: `rust/engine` (19 crates) and `rust/export` (20 crates). `rust/export` is **not** a member of `rust/engine`; the shell consumes it through path dependencies (`rust/engine/Cargo.toml` workspace notes). The Tauri shell depends on both.

## A.2 Preview path (traced)

1. UI transport command → `apps/desktop/src-tauri/src/playback_clock.rs` / `octavius-playback::PlaybackEngine` (monotonic anchored clock, `rust/engine/crates/octavius-playback/src/engine.rs:9-30,330-360`).
2. Preview worker: `apps/desktop/src-tauri/src/preview_pipeline/` builds a render request at sequence geometry × quality (`settings.rs:12-45`).
3. Decode: GStreamer `decodebin → videoconvert/videoscale → appsink` producing **RGBA8**, with a D3D11-memory caps path (`rust/export/crates/decoder/src/gstreamer_provider.rs:915-978`); bounded 2-buffer appsink, two pipeline windows, per-window seek epochs.
4. Evaluation + render: `octavius-playback::scene::context` constructs `EvaluationEngine` and `RenderPipeline` from `ner-evaluation` / `ner-renderer` (`rust/engine/crates/octavius-playback/src/scene/context.rs:6-10,127-145`) — the **same** crates the export pipeline uses.
5. Presentation: RGBA frame over IPC to the webview, uploaded to a WebGPU (or WebGL2) canvas (`apps/editor-ui/src/features/editor/player/preview-blit-renderers.ts:137-160,226-300`), or native child HWND surface (`apps/desktop/src-tauri/src/preview_surface/win32.rs`).

## A.3 Export path (traced)

`octavius_export_start` (`apps/desktop/src-tauri/src/commands/export.rs:810`) → `ExportManager` FIFO worker → `run_export_job` (`rust/export/crates/runtime/src/pipeline.rs:173-985`):

1. Matte staging validation, preflight against `CapabilityRegistry` (`pipeline.rs:236-276`).
2. Transition fail-closed gate (`pipeline.rs:278-312`).
3. Asset preload + source audit (`pipeline.rs:314-330`).
4. Audio mix rendered in bounded windows to a temp f32 file (`pipeline.rs:332-477`).
5. Evaluation engine + font store + backend selection (GPU preferred unless per-frame CPU-only transitions/effects) (`pipeline.rs:482-597`).
6. Provider map per clip (independent decoder cursors for conflicting clips) (`pipeline.rs:622-688`).
7. Frame loop: `frame_time_ms` exact rational time → `eval_engine.evaluate` → `pipeline.render_frame_timed` → encode/write (`pipeline.rs:749-843`).
8. Mux (streaming FFmpeg handle or buffered sequence), then `ffprobe` validation of picture and sound, then **atomic promotion** of the temp file (`pipeline.rs:845-949`).

No `SceneIR` symbol exists anywhere in the current tree (repository-wide search: 0 hits). The historical "SceneIR compiled but not consumed" failure mode therefore does not describe the current architecture; the export consumes `ProjectState` directly.

## A.4 Authority model

In the desktop shell, Rust is the authoritative project owner. The TypeScript reducer still runs synchronously as an **optimistic preview**; `bridge/dispatch-facade.ts:4-43` states that under `native-authority` the local stacks are non-undoable and the Rust revision supersedes them at the next hydrate boundary. The native command store (`octavius_app::dispatch::Store`) owns undo/redo.

---

# PART B — SUBSYSTEM FINDINGS

## 1. Typography and text rendering

**What exists.** Production text uses Skia (`skia-safe`) with rustybuzz shaping and ttf-parser metadata. Backend selection is in `rust/export/crates/evaluation/src/text_renderer/pipeline.rs:106-127`; the environment variable is read once via `OnceLock`, and the default is `!cfg!(test)` (`pipeline.rs:113`). Shaping is per word: `shape_word` parses the face, applies the `wght` variation, runs `rustybuzz::shape`, and emits fractional glyph advances/offsets (`skia_paint.rs:88-127`). Painting builds a Skia `TextBlob` with subpixel positioning and no hinting, rasterizes on a CPU N32-premul surface, reads back, and composites (`skia_paint.rs:235-249,578-611`). The GPU executor uploads the CPU-rasterized text texture (`rust/export/crates/gpu/src/executor/text.rs:128-135`).

| ID | Finding | Evidence | Class | Root cause |
|---|---|---|---|---|
| T-01 | Layout and paint use **different advance models**: layout measures per-character `ab_glyph` advances; Skia paints rustybuzz-shaped advances. Word boxes (background, padding, underline) can mismatch glyph extents after kerning/ligatures. | `font_store.rs:390-392` vs `skia_paint.rs:428-432` | F + B | The shaped advance is computed only inside the Skia painter; the evaluator's measure path was never migrated. |
| T-02 | **Variable-font typeface cache key ignores weight** (`bytes.as_ptr()` only). The first weight loaded for a font file is reused for every later weight; shaping sets the correct `wght` but the blob's typeface is the cached one. | `skia_paint.rs:50-76` | B (defect) | Cache key must include the variation coordinates. |
| T-03 | **Outline/stroke path ignores the variation axis**: `glyph_path` uses a face parsed at default variation while the fill blob is variation-cloned. | `skia_paint.rs:129-145,521,535` vs `:69-76` | G | Two face instances with different variation state. |
| T-04 | **No font fallback chain / script itemisation.** One font file per word shapes the whole word; unsupported glyphs become `.notdef`. The bundled set has no Devanagari (`bundled_fonts.rs:60-66`); Devanagari only works when the family is snapshot-loaded. | `skia_paint.rs:96-112,403` | E + C | Single-face shaping; no per-run font selection. |
| T-05 | **Skia path drops features the legacy path implements:** letter/word spacing (`word_run.rs:63-80`), synthetic bold and italic shear (`pipeline.rs:341-343`, `word_run.rs:179-183`), skew X/Y (`word_run.rs:57-58,96-97`), per-word blur (`pipeline.rs:240,643-663`), container/dynamic transforms and per-word dynamic scale/rotation/opacity (`pipeline.rs:199-233`). | Skia painter reads only `visible`, `reveal_x`, rotation, `anim_opacity` (`skia_paint.rs:388-472`) | E + F | Incremental port; features not migrated when Skia became default. |
| T-06 | **Unit tests exercise the legacy backend, not production.** `cfg(test)` defaults to legacy, so the Skia painter has only its own module tests (5 asserting, 2 printing probes) while the main text test suite runs `render_text` on legacy. | `pipeline.rs:113`; `text_renderer/tests/mod.rs` | F (verification) | Backend default keyed on `cfg(test)`. |
| T-07 | Decorations are per-word hardcoded rects; no line-continuous underline/overline run; diagnostic flags gate decoration rendering. Outline stroke semantics (`width × 2.0`, centred) are unverified against the legacy half-dilation. | `skia_paint.rs:559-572`; `word_run.rs:435-458` | H + F | Port of a subset; no pixel-level parity fixture. |
| T-08 | Shaping runs twice per word (probe for centring, then final), and faces are re-parsed per call; a bad font byte can `expect()` in `shape_word` where the caller otherwise skips gracefully. | `skia_paint.rs:96-97,428,432,416-419` | B | Probe/final split. |
| T-09 | Glow/shadow allocate a full mask surface, blur, and read back per word per layer; one full-frame readback allocation per `render_text` call. No post-adoption performance measurement exists in code. | `skia_paint.rs:276-315,580` | B + C | Legacy mask-blur model replicated. |

**Strengths (A).** Complex-script shaping correctness (Devanagari conjuncts) is a genuine rustybuzz capability; fractional subpixel positioning and unhinted coverage are deliberate; font resolution is deterministic and weight-aware (`font_store.rs:266-304`); CTL tests load Noto Sans Devanagari (`evaluation/tests/torture_pipeline.rs:724`).

**Preview/export parity.** Three text surfaces exist: the static DOM caption dock (no playhead input), the native monitor (same renderer as export), and export. The dock is intentionally static but it uses a different layout/look pipeline.

## 2. Video decoding and media ingestion

| ID | Finding | Evidence | Class | Root cause |
|---|---|---|---|---|
| V-01 | **Two different decoders**: preview uses GStreamer exclusively (fail-closed, no FFmpeg fallback: `apps/desktop/src-tauri/src/app.rs:456-480`), export uses **FFmpeg CLI subprocesses**, one seek/spawn per frame request with caching ladders. | `rust/export/crates/decoder/src/video_provider.rs:250-550` | C + D | Export predates the GStreamer integration and was not migrated. |
| V-02 | Export decode is a process spawn on the render-critical path (`-ss … -i … -vf scale=…`). The code itself documents 341 ms / 449 ms media fetches and 936 ms transition frames. Caches mitigate but do not remove the cost. | `video_provider.rs:80-120,507-550` | C | No streaming decoder/session reused across frames. |
| V-03 | Decoder outputs **RGBA8**; no 10-bit, P010, or HDR format path is negotiated. | `gstreamer_provider.rs:915-978`; `video_provider.rs:550` | C | Pipeline texture formats are 8-bit throughout. |
| V-04 | **Source colour metadata is not propagated into the colour pipeline.** The probe extracts codec/profile/pixel format (`ffmpeg.rs:61-65`) but no primaries/transfer/matrix `ColorInfo` is constructed in decoder or renderer; the colour pipeline defaults to sRGB/Rec.709 (`renderer/src/pipeline.rs:444-521`). HDR PQ/HLG sources have no tone-map input metadata. | repository search: `ColorInfo` appears only in `rust/export/crates/color` and built-in LUT mapping | E + G | Colour metadata never crosses the decode→render boundary. |
| V-05 | Scaling relies on FFmpeg `scale=` defaults (swscale bilinear) for export and `videoscale` for preview; no explicit high-quality scaler flags. | `video_provider.rs:550` | B | Default scaler selection. |
| V-06 | Hardware decode is optional (`-hwaccel`) and not proven in this session; interlaced/VFR handling is not evidenced in code paths inspected. | `video_provider.rs:524` | H | Requires runtime/media fixtures. |
| V-07 | GStreamer preview buffering is genuinely engineered: two bounded windows, non-dropping appsink, seek epochs, EOS hold, replay-jump policy, in-place seek when caps suffice. | `gstreamer_provider.rs:9-18,40,152-210,624-780` | A | — |

## 3. Audio engine

**What exists.** Native Rust audio: Symphonia decode, `rubato::SincFixedIn` resampling (`rust/export/crates/audio/src/lib.rs:357`), f32 mixing, a dynamics/effects rack, per-clip/range effects and automation with cubic-bezier presets (`audio/src/automation.rs:149-163`), BS.1770-style integrated loudness with gating and LRA (`audio/src/analysis/loudness.rs:1-12,37-41,136-140`), true peak via 4× windowed-sinc oversampling (`loudness.rs:469-475`), pan, meters, and a real-time `AudioSession` streaming worker (`octavius-playback/src/audio_session.rs`).

| ID | Finding | Evidence | Class | Root cause |
|---|---|---|---|---|
| AU-01 | **Mixer sums without any delivery-stage ceiling.** The mix is pure summation times master volume (clamped 0..4), explicitly "NO per-sample soft clip"; the comment claims the ceiling is enforced at the master/delivery stage, but the muxer only encodes (AAC/PCM) and no limiter is applied there. | `audio/src/lib.rs:1722-1734,1967,2041-2047,2559-2560`; `muxer/src/profiles.rs:1390-1398` | E + B | Master bus limiter/true-peak stage was never implemented; only an optional rack effect (`rack/adopted/mastering.rs:97-158`). |
| AU-02 | Master volume can amplify to 4× (+12 dB) with no clip guard. | `audio/src/lib.rs:1722,1967` | B | Gain staging has no ceiling. |
| AU-03 | **Preview and export drive different audio engines**: live playback uses the streaming `AudioSession` worker; export uses the offline `AudioMixer` windowed renderer. They share the `ner-audio` DSP but not the graph driver. | `octavius-playback/src/audio_session.rs` vs `audio/src/lib.rs:392-407` | F + H | Two integration layers; parity is asserted by design, not measured here. |
| AU-04 | Resampling quality is good (rubato sinc), but per-clip conversion runs through a fixed `SincFixedIn` with default parameters; no test measures aliasing/THD against a reference resampler. | `audio/src/lib.rs:351-372` | B + H | Parameter choice not qualified. |
| AU-05 | `audio_session.rs` is **10,289 lines in one file** (the largest in the repo), containing ring buffers, prep lanes, reuse cache, meters, taps, and transport. | `octavius-playback/src/audio_session.rs` | C (maintainability) | No module decomposition. |
| AU-06 | Loudness/true-peak analysis exists but is not applied as a delivery gate (no auto-normalisation or warning on over-target loudness). | `loudness.rs` exported; pipeline never calls it | E | Analysis is a library capability, not a pipeline stage. |

**Strengths.** Real DSP rather than a UI façade; standards-based loudness and true peak; sample math in export slicing is integer-exact (`runtime/src/pipeline.rs:119-169`); audio failures fail the export by name and video-embedded audio gaps are warned (`pipeline.rs:409-477`).

## 4. Colour management and grading

**What exists.** A serious colour-science crate: linear-light working space, YUV matrices (BT.601/709/2020), transfer functions (BT.709, sRGB, PQ, HLG), primaries/gamut matrices, log curves, BT.2390 EETF tone mapping, gamut compression, 1D/3D LUTs (`rust/export/crates/color/src/lib.rs:1-15`, `transform.rs:21-230`, `spaces.rs`). Compositing is described as linear-light premultiplied f32 in the sequence working space.

| ID | Finding | Evidence | Class | Root cause |
|---|---|---|---|---|
| CO-01 | **Global grading is display-referred u8 math, not linear-light.** `apply_global_grading` reads `r0/255.0`, clamps after white balance, applies exposure as a gamma-space multiply, contrast around 0.5, and writes u8. | `renderer/src/grading.rs:29-...` | B + G | Ported UI-style math; the `ner-color` linear pipeline is not on this path. |
| CO-02 | Every grading stage clamps to [0,1] in 8-bit space, destroying highlight headroom before later stages run. | `grading.rs` (`r.clamp(0.0,1.0)` after white balance) | G | No float intermediate. |
| CO-03 | The colour crate's correct transforms are used only for input-LUT mapping and pipeline colour-space plumbing (`renderer/src/pipeline.rs:348-372,827,990`), not for the primary grade. | `pipeline.rs:348`; `lumetri.rs:308` | C | Two parallel colour systems. |
| CO-04 | No source metadata → no HDR/SDR management in practice (see V-04). HDR output is not achievable with 8-bit intermediates. | see V-04; `capabilities/src/lib.rs:54-58` | E + C | Pipeline format ceiling. |
| CO-05 | No OpenColorIO (or equivalent) config-driven colour management; spaces are a fixed Rust enum. | `color/src/lib.rs:74-149` | B/C | Custom colour model. |
| CO-06 | LUT interpolation exists (`Lut1d`, `Lut3d`, `.cube` parsing); correctness against reference LUTs is unit-tested (`transform_tests.rs`, `spaces_tests.rs`). | `color/src/lut.rs` | A | — |

## 5. GPU effects engine

**What exists.** wgpu executor with WGSL shader modules for composite, mask, transitions, wipes, iris, dissolve, motion, grading, and effects (`rust/export/crates/gpu/src/shaders/`). Blend modes include the W3C set plus Premiere linear-light extensions (`renderer/src/color.rs:192-239`). CPU donor ports exist for effects and transitions (`renderer/src/timeline/effects.rs`).

| ID | Finding | Evidence | Class | Root cause |
|---|---|---|---|---|
| FX-01 | **All GPU intermediate render targets are 8-bit `Rgba8UnormSrgb`.** No `Rgba16Float`/`Rgba32Float` target exists in the GPU crate (format search: only RGBA8 plus R8/R16F matte textures). Every effect/composite pass quantises to 8-bit sRGB. | `gpu/src/executor/passes.rs:69,317,433`; `transitions.rs:1760`; `transform.rs:510`; `composite.rs:370` | C + G | Texture format choice baked into the executor/pool. |
| FX-02 | The CPU compositor is likewise a u8 canvas: blend modes convert sRGB→linear, blend, and encode back to u8 per layer, so stacking N layers costs N 8-bit round trips. | `renderer/src/types.rs:8` (`rgba: Vec<u8>`); `renderer/src/color.rs:287-334` | G | u8 frame contract. |
| FX-03 | The CPU effect path contains explicit "Unsupported effect … Preflight bug" arms (`renderer/src/timeline/effects.rs:1546`), i.e. some effect kinds are GPU-only. Preflight must block them on a CPU-only host; whether it does for every such kind is not proven here. | `effects.rs:228-234,1487-1546` | F + H | Two effect implementations with different coverage. |
| FX-04 | Blur on the CPU is a 3-box-pass approximation of a Gaussian on u8 (`effects/src/blur.rs:1-33,60-101`). It is O(1) per pixel and a documented approximation, not an exact Gaussian. | `blur.rs:60-101` | B | Performance-driven approximation. |
| FX-05 | GPU and CPU paths are routed per frame/kind by the renderer, so a given effect is intended to use one algorithm, never two different ones in one frame (`renderer/src/pipeline.rs:292-320`). | `pipeline.rs:292-320` | A (design) | — |

## 6. Transitions and temporal processing

| ID | Finding | Evidence | Class |
|---|---|---|---|
| TR-01 | `SUPPORTED_TRANSITION_KINDS` contains 96 kind strings (counted from the literal); `CPU_ONLY_TRANSITION_KINDS` is empty (`&[]`). | `evaluation/src/types/animation.rs:48`; `types/transitions.rs:636` | A |
| TR-02 | Unverified transition kinds **reject the export in preflight** instead of degrading to cross-dissolve, and the gate is shared by preflight and dispatch. | `runtime/src/pipeline.rs:278-312`; `transitions.rs:21-50` | A |
| TR-03 | A forgiving `normalize_transition_kind` cross-dissolve fallback still exists for one internal dispatch site; new code is required to use the strict resolver. | `types/transitions.rs:49-60` | B (risk) |
| TR-04 | Transition frames can force the whole frame onto the CPU compositor when a kind has a donor CPU kernel but no WGSL shader; the renderer keeps only that window on CPU. | `renderer/src/pipeline.rs:292-310` | A (bounded) |
| TR-05 | Transition blending and progress are evaluated per frame from exact rational time; easing is applied through the evaluator. | `runtime/src/pipeline.rs:119-123,771` | A |

## 7. Masking, segmentation, rotoscoping

**What exists.** SAM 2.1 Tiny Video ONNX with five graphs (vision encoder, mask decoder, memory encoder, memory attention, pointer/tpos), ONNX Runtime with DirectML and CPU fallback (`rust/export/crates/mask-intel/src/sam2_engine.rs:1-70`, `ort_sys.rs`), VOS memory (`vos_memory.rs`), recurrent propagation (`mask_intel.rs` track sequence), SDF-based matte refinement for feather/dilate/erode (`refine.rs`, `commands/mask_intel.rs:136-160`), and a donor optical-flow tracker writing `mask.<id>.*` keyframe tracks (`apps/desktop/src-tauri/src/mask_tracking.rs:1-80`).

| ID | Finding | Evidence | Class |
|---|---|---|---|
| MK-01 | Neural engine requires external ONNX checkpoints; none are bundled in the repository (no `*.onnx` tracked; default paths point at `checkpoints/sam2.1-tiny-video-onnx`). Without them an analytical fallback runs. | `mask-intel/src/inference.rs:60-69,162-166` | E |
| MK-02 | Supported prompt types are point, negative point, and box; scribbles are explicitly unsupported. | `inference.rs:78-83` | E (minor) |
| MK-03 | Temporal quality (IoU, boundary accuracy, flicker) has no measurement harness in the repository. Tracking loss is reported honestly as a state. | `mask_tracking.rs:28-31`; no metric code found | H |
| MK-04 | Refinement is SDF-based (feather/erode/dilate), not alpha matting or guided-filter based; hair-level matting quality is not evidenced. | `refine.rs` | B + H |
| MK-05 | DirectML is Windows-appropriate and offline; CPU fallback keeps the feature functional without a GPU. | `ort_sys.rs`, `sam2_engine.rs:36-46` | A |

## 8. Compositing and layer processing

| ID | Finding | Evidence | Class |
|---|---|---|---|
| CP-01 | Blend modes are implemented in both WGSL and CPU with a W3C colour formula path plus Premiere linear-light extensions; Normal blends in linear light. | `gpu/src/shaders/composite.rs:9-260`; `renderer/src/color.rs:192-334` | A |
| CP-02 | Alpha is stored **straight** (non-premultiplied) in the composite shader (`src is non-premultiplied alpha`) while the colour crate contract says premultiplied f32. The shader un-premultiplies by dividing by `out_a`. | `composite.rs:179-255` | B (inconsistency) |
| CP-03 | Intermediate surfaces are u8 (see FX-01/FX-02) so layer stacking loses precision at each step. | `passes.rs:69`; `types.rs:8` | G |
| CP-04 | Transform sampling is bilinear with no mipmaps or anisotropic filtering; rotation/scale aliasing is expected on high-frequency content. | `renderer/src/color.rs:462-520`; `transform.rs:510` | B |
| CP-15 | Z-ordering, opacity, source/dest rects, blend params, and order rank are all explicit in `CompositeLayer`. | `gpu/src/executor/composite.rs` | A |

## 9. Timeline and keyframe evaluation

| ID | Finding | Evidence | Class |
|---|---|---|---|
| TL-01 | Keyframes are structured tracks with binary-search segment evaluation, custom Bézier handles, preset easing, and typed payloads (`color`, `vector`, `bool`, `choice`, `text`, `curve`, `path`); unsupported typed domains are errors, never fabricated defaults. | `evaluation/src/keyframe_eval.rs:25-130` | A |
| TL-02 | Keyframe times are `f64` milliseconds and clip ranges are millisecond-based, not rational. Only the sequence timebase and export frame timestamps are exact rational. | `keyframe_eval.rs` (f64 `time`); `runtime/src/pipeline.rs:119-123` | B (precision model) |
| TL-03 | Frame timestamps in export are computed per frame from integer indices with an i128 numerator, never accumulated, never rounded from integer fps. | `runtime/src/pipeline.rs:111-123` | A |
| TL-04 | Editing operations (trim, split, ripple, overwrite, linked clips, merge) live in `octavius-app::timeline_ops` with extensive contract tests. | `octavius-app/src/timeline_ops/` (tests 1,459 lines) | A |
| TL-05 | Undo history is cost-ranked (clip delta / param diff / snapshot), 120 steps, 64 MiB byte budget, exactness contract for byte-for-byte round trip. | `octavius-core/src/history.rs:1-60,527-560` | A |
| TL-06 | Two independent reducers exist (TS `engine-core/reducer.ts` and Rust `octavius-core`), kept in parity by design; in the shell the TS one is a preview. | `dispatch-facade.ts:34-43` | B (dual implementation risk) |

## 10. Captions and subtitles

**What exists.** `octavius_captions_generate` command → ffmpeg 16 kHz mono extraction → whisper.cpp via `whisper-rs` → language detection → evidence-based word alignment → caption layers → editor placement with clip trim/speed mapping. Power words are a deterministic heuristic.

| ID | Finding | Evidence | Class |
|---|---|---|---|
| CA-01 | No measured transcription accuracy: WER/CER harness is `#[ignore]`d and fixtures are reference-only. | `octavius-captions/tests/eval_real_audio.rs:61-67,167-169` | H |
| CA-02 | Sentence windows are synthesized by equal division; only words matched by string evidence carry acoustic timing; unmatched words are interpolated evenly. | `pipeline.rs:198-204`; `alignment/evidence.rs:163-232` | G |
| CA-03 | Romanised Hindi (all ASCII) is classified as English by the script-count detector unless the user sets a target language. | `language.rs:5-7,26-28` | C + D |
| CA-04 | Decoding is greedy (`best_of: 1`) and Whisper token timestamps are explicitly labelled experimental. | `inference/whisper.rs:55-64` | D + B |
| CA-05 | The production refiner is the identity refiner. | `inference/mod.rs:156-159` | E |
| CA-06 | Timing precision is quantised (Whisper 10 ms centisecond units, `round3` ms, DTO truncation `(s*1000) as i64`). | `whisper.rs:26`; `commands/captions.rs:291-298` | G (small) |
| CA-07 | Caption layout/wrapping is not in the caption crate; the evaluator and the DOM preview each implement it, and the long-line export defect (unbounded box when `details.width` is absent) is a renderer-side layout gap. | `TXT-048` fixture table; `evaluation` word layout | F |

## 11. Export, encoding and muxing

| ID | Finding | Evidence | Class |
|---|---|---|---|
| EX-01 | The export pipeline is real, in-process, and consumes the evaluated graph; raw-footage-without-effects cannot happen by construction because every output frame comes from `eval_engine.evaluate` + `render_frame_timed`. | `runtime/src/pipeline.rs:749-843` | A |
| EX-02 | Missing in-range sources **block** the export by name; out-of-range sources warn only. | `pipeline.rs:660-688` | A |
| EX-03 | Audio-only clip render failures fail the export; zero rendered frames with audio clips present is a failure; embedded-audio gaps are named warnings. | `pipeline.rs:409-477` | A |
| EX-04 | Output is written to a temp path, probed for picture+sound, and atomically promoted; a failed/cancelled job cannot destroy the previous good output. | `pipeline.rs:716-949`; `validate.rs` | A |
| EX-05 | Encoding is delegated to the bundled FFmpeg CLI (libx264/prores etc.) with profile-aware pixel formats; RGBA→YUV is done by FFmpeg in the streaming path, not by `encoder::convert` (which the code notes is future work). | `muxer/src/profiles.rs:126-190,520`; `encoder/src/convert.rs:1-10` | B + D |
| EX-06 | Default delivery is H.264 8-bit 4:2:0; 10-bit pixel formats are declared for HEVC/ProRes but the render source is 8-bit RGBA, so 10-bit output cannot add precision. | `profiles.rs:126-150`; `capabilities/src/lib.rs:54-58` | G |
| EX-07 | Export throughput: per-frame decoder subprocess spawns (V-02) plus per-frame GPU readback (`rendered.rgba`) are architectural costs. No benchmark was run. | `pipeline.rs:803-837` | C + H |
| EX-08 | No multipass/2-pass bitrate control; CRF/profile based. Bitrate cap fields exist in config. | `profiles.rs`; `export_config` | B |
| EX-09 | Colours written to the container: `-color_range` and SAR are emitted; primaries/transfer/space come from the config strings when supplied, but the render did not process in that space. | `muxer/src/lib.rs:286-300`; `profiles.rs` | F + G |

## 12. Media assets and supporting systems

| ID | Finding | Evidence | Class |
|---|---|---|---|
| AS-01 | Content-addressed asset store with SHA-256 identity, magic-byte sniffing, ffprobe metadata, unknown-stays-unknown policy. | `octavius-media/src/lib.rs:1-40`; `store/upload-store.ts:647-661` | A |
| AS-02 | Preview cache is content-addressed with canonical hashing, dependency tracking, profiles, and a queue; not a naive path cache. | `octavius-preview-cache/src/canonical.rs:12-27`, `deps.rs`, `store.rs` | A |
| AS-03 | Decoded audio LRU cache is 128 MB (`audio/src/lib.rs:60-107`); frame cache exists in playback. | same | B |
| AS-04 | **Proxy generation does not exist.** No proxy module or command was found (repository search). Proxy/original switching is therefore an E-class gap for high-resolution offline editing. | repository search; `TAU-05` command list has no proxy command | E |
| AS-05 | Thumbnail and waveform generation exist (native thumbnail command; `waveform_peaks` min/max buckets). | `commands/media.rs`; `octavius-playback/src/audio_chain.rs:78` | A |
| AS-06 | Media relinking exists as asset path resolution (`resolve_clip_media`, `src_resolved_against_assets_dir`) but there is no interactive relink workflow command. | `octavius-media/src/source.rs` | B + E |
| AS-07 | Asset indexing is per-project; no global media database. | `AssetRegistry` | B |

## 13. Playback, preview and frame scheduling

| ID | Finding | Evidence | Class |
|---|---|---|---|
| PB-01 | Transport is a monotonic anchored clock: `playhead = anchor + elapsed * rate`, re-anchored on every transition, with audio-drift trimming. It does not accumulate per-tick deltas. | `octavius-playback/src/engine.rs:9-30,330-360` | A |
| PB-02 | Preview render ring has bounded capacity, latest-wins mailbox, ack/fetched backpressure, and a preroll promotion protocol tied to render identity (generation/revision/time/fps). | `apps/desktop/src-tauri/src/lib.rs:111-128`; `preview_pipeline/` | A |
| PB-03 | Interactive quality halves raster resolution while playing and renders full resolution when paused. This is a deliberate NLE trade-off, not a defect, but it means played-back frames are softer than exported frames. | `preview_pipeline/settings.rs:33-45` | A (policy) |
| PB-04 | WebGPU presentation has a capability self-test and a WebGL2 fallback; one canvas, one pipeline, RGBA8 upload. | `preview-blit-renderers.ts:157-226`; `webgpu-preview-canvas.tsx:27-29` | A |
| PB-05 | A/V sync error and dropped-frame counts are instrumented (`preview_perf_*`, `octavius_timeline_metrics`) but were not measured here. | `commands/preview.rs`, `system.rs` | H |

## 14. Project management, persistence, history and version control

| ID | Finding | Evidence | Class |
|---|---|---|---|
| PJ-01 | Versioned format envelope with legacy/bare acceptance, too-new rejection, migration registry, atomic write/fsync/rename, autosave rotation, recovery sessions with candidate containment validation. | `octavius-format/src/lib.rs:1-16,36-43`; `atomic.rs`; `autosave.rs`; `recovery.rs`; `commands/recovery_paths.rs:17-55` | A |
| PJ-02 | The schema is v1 with an **empty migration registry**; migration infrastructure exists but has never been exercised by a real migration. | `octavius-format/src/lib.rs:36-43` | B + H |
| PJ-03 | Cross-launch autosave in the webview is `localStorage`; native project saves and VCS recovery are separate. The code records this as a decision, but it means several save-ish artifacts can diverge (project file, pretty JSON, native store, recovery snapshots). | `editor-storage.ts:9,42-48`; `native-persistence-client.ts:18,42-43` | C |
| PJ-04 | `combine_branches` now uses `find_unique_merge_base` and fails closed on ambiguous bases and unrelated histories. | `octavius-vcs/src/operations/combine.rs:35-90` | A |
| PJ-05 | **Combine dialog never sends `expected_head_commit_id`** and initialises every conflict resolution to `"ours"`. A combine reviewed against a stale conflict list can silently discard the other side's changes. | `apps/editor-ui/src/features/editor/history/combine-dialog.tsx:101-132,222` | B (+ data-integrity risk) |
| PJ-06 | Historical preview is a pure read: VCS returns the historical project and never hydrates the live store (`historical-preview.ts:101-103`); restore/switch/rollback are explicit authoritative transitions. | `historical-preview.ts:60-145`; `history-workspace-modal.tsx:204-330` | A |
| PJ-07 | VCS has substantial crash/recovery testing (subprocess crash tests, journal integrity, M5 witness). | `octavius-vcs/tests/` (106 test files) | A |
| PJ-08 | Native history is authoritative in the shell, but the TS reducer runs in parallel as an optimistic mirror; reconciliation exists for declined commands, yet the two state machines must stay behaviourally identical. | `dispatch-facade.ts:34-43,98-120` | B + C |

## 15. Reliability, recovery, error handling

| ID | Finding | Evidence | Class |
|---|---|---|---|
| RL-01 | Fail-closed philosophy is implemented in export (missing sources, audio failure, transition rejection, matte staging) and in persistence (too-new schema, candidate validation). | `runtime/src/pipeline.rs:198-312,409-477,660-688`; `octavius-format` | A |
| RL-2 | Recovery candidates are validated for containment (absolute path, traversal, junction escape) before use. | `commands/recovery_paths.rs:17-55` | A |
| RL-3 | Error propagation to the UI exists for native dispatches (`onNativeError` default is `console.error`, and declined commands trigger reconciliation). Some UI paths still log to console only. | `dispatch-facade.ts:66-77`; `recovery-dialog.tsx:111-115` | B |
| RL-4 | Long-session stability, deadlocks, races, and leaks cannot be assessed statically; resource pressure/telemetry infrastructure exists to measure them. | `resource_governor.rs`, `resource_telemetry.rs` | H |

## 16. Application infrastructure, IPC, concurrency, diagnostics

| ID | Finding | Evidence | Class |
|---|---|---|---|
| IN-01 | 272 typed Tauri commands, one registration macro shared by production and IPC tests, no second command list. | `app.rs:8-405`; `tests/ipc_boundary_tests.rs:30` | A |
| IN-02 | Path handling is guarded (canonical containment in `path_guard.rs`, asset protocol scope in `tauri.conf.json`, CSP restricts sources). | `commands/path_guard.rs`; `tauri.conf.json` | A |
| IN-03 | Resource governor: PDH-sampled CPU/GPU/RAM, pressure tiers with dwell, reclamation only on tier change, test levers compiled out in release. | `resource_governor.rs:1-80`; `resource_telemetry.rs` | A |
| IN-04 | Logging uses `tracing` with env filters; perf snapshots and stage profiles are exported (`profile::StageGuard`). | `app.rs:410-434`; `runtime/src/profile.rs` | A |
| IN-05 | The browser host is a full Chromium/CEF integration with CDP perception and explicit permissions, and the AI gateway has a credential vault. Out of media scope, but real. | `apps/desktop/src-tauri/src/browser/`, `src/ai/` | A (breadth) |
| IN-06 | 7 empty crate directories and 4 empty app directories remain in the tree; no plugin system is implemented. | `octavius-plugins/`, `octavius-compat/`, `h264enc/`, `apps/native-gpui/` | E (plugin/extension capability) + repo hygiene |
| IN-07 | Build/package is real: Tauri bundles FFmpeg, GStreamer runtime, browser runtime, offline webview installer. | `tauri.conf.json` | A |
| IN-08 | CI is thin: only two workflows (bridge-wiring gate, canonical parity). No workflow builds the app or runs the Rust/TS test suites. | `.github/workflows/` | C |

## 17. Delivery, maintainability, code health

| ID | Finding | Evidence | Class |
|---|---|---|---|
| MN-01 | **File-length standard is widely violated**: 371 Rust files over 400 lines, 70 over 1,000, 3 over 3,000; `audio_session.rs` is 10,289 lines. TS has a 90 KB reducer and multiple 40-65 KB components. | measured across `rust/` (excluding vendor) and `apps/editor-ui/src` | C |
| MN-02 | Repository weight is 2.58 GiB of packed git objects with 1,634 tracked files under `verify/` (~605 MB working tree) and ~933 MB of packaging artifacts. | `git count-objects -vH` | C (delivery) |
| MN-03 | Test volume is high (VCS alone: 106 test files; export: 111 test files across crates) but not gated in CI (IN-08). | per-crate counts | B |
| MN-04 | `TODO` 8, `HACK` 1, `placeholder` 97, `mock` 37 in Rust; `placeholder` 110, `fake` 22, `coming soon` 5 in TS. Many are legitimate (test doubles, comments); no `todo!()`/`unimplemented!()` remain. | repository searches | B + H |

---

# PART C — CLASSIFICATION SUMMARY

| Class | Count of distinct findings | Representative IDs |
|---|---:|---|
| A (already professional) | 34 | export atomicity, undo history, VCS transaction safety, preview clock, keyframe sampling, BS.1770 analysis, connector paths |
| B (algorithmic/refinement) | 27 | T-02, AU-01, CO-01, FX-04, CP-02, CA-04, PJ-05 |
| C (architecture limits ceiling) | 18 | V-01, FX-01, AU-05, MN-01, EX-07 |
| D (technology inadequate) | 7 | V-02, CA-03, CA-04, EX-05 |
| E (missing professional capability) | 20 | T-04, T-05, V-04, MK-01, AS-04, AU-01, AU-06, IN-06 |
| F (preview/export inconsistency) | 12 | T-01, T-05, T-06, AU-03, FX-03, CA-07, EX-09 |
| G (precision/conversion/sync loss) | 16 | FX-01, FX-02, CO-01, CO-02, CP-03, EX-06, T-03, CA-02 |
| H (insufficient evidence) | 14 | V-06, MK-03, PB-05, RL-4, PJ-02 |

# PART D — ROOT-CAUSE CLUSTERS

1. **8-bit RGBA is the universal frame currency.** Decoder RGBA8 → GPU RGBA8 targets → CPU u8 canvas → encoder 8-bit. This single representation decision explains most G findings (banding, clipping, alpha precision, HDR impossibility, 10-bit output without 10-bit precision). Fixing individual effects without changing the intermediate format will not raise the ceiling.
2. **Colour metadata never crosses the decode→render boundary, and the primary grade bypasses the good colour crate.** The colour science exists but is not wired to where grading happens.
3. **Two parallel implementations per subsystem** (preview GStreamer vs export FFmpeg-CLI; `AudioSession` vs `AudioMixer`; TS reducer vs Rust reducer; Skia painter vs legacy layout). Parity is asserted by design in each case, and each pair is a source of F findings.
4. **Incremental ports leave feature gaps in the new default path** (Skia adoption dropped spacing/synthetic styles/container animation/blur; CPU effect arms missing).
5. **Unbounded file growth**: subsystem logic accumulated in single files instead of modules, against the project's own 400-line rule.
6. **Verification is broad but not gated**: many tests exist, but CI runs neither Rust nor TS suites, and the default text backend under test is not the production backend.
7. **Missing professional capabilities are explicit, not hidden**: no proxy generation, no plugin system, no master limiter, no measured caption/mask accuracy, no font fallback chain.

# PART E — WHAT COULD NOT BE VERIFIED

No runtime evidence was gathered in this session (read-only, no builds). Explicitly unanswered:

- Actual decode latency, dropped frames, seek accuracy, export throughput and memory on real media (`V-02`, `EX-07`, `PB-05`, `RL-4`).
- Caption WER/CER and boundary error (`CA-01`).
- Mask IoU, boundary accuracy and temporal flicker (`MK-03`).
- A/V synchronization error in milliseconds (`AU-03`, `PB-05`).
- HDR media end-to-end behaviour (`V-04`, `CO-04`).
- Accessibility conformance of 51 dialogs (`APP-UI-15`).
- Resampler aliasing and true-peak accuracy against reference signals (`AU-04`).
- Whether every GPU-only effect is blocked by preflight on CPU-only hosts (`FX-03`).

How to obtain each is specified in `OCTAVIUS_QUALITY_TEST_MATRIX.md`; current code-derived baseline constants are in `OCTAVIUS_MEDIA_QUALITY_BASELINE.md`.
