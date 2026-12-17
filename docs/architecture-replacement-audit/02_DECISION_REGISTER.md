# C. DECISION REGISTER — REMOVE / REPLACE / CONSOLIDATE / RETAIN / INVESTIGATE

Each record follows the required seven-field format:
**1 Current architecture · 2 Professional reference architecture · 3 Remove · 4 Replace · 5 Retain · 6 Migration architecture · 7 Expected result.**

Status vocabulary: **REMOVE** (process should not exist) · **REPLACE** (established technology owns it) · **CONSOLIDATE** (multiple implementations become one) · **RETAIN** (custom justified) · **INVESTIGATE** (source inspection cannot decide; needs spike/measurement).

---

## R-01 · Media pipeline: demux, decode, seeking, timestamps

**Decision: CONSOLIDATE (GStreamer authoritative) + REMOVE (craft-* codecs/demuxers, per-frame FFmpeg spawn)**

1. **Current architecture** — Preview decodes through GStreamer `decodebin → videoconvert → appsink` with RGBA8 caps, two bounded windows, seek epochs (`ner-decoder/src/gstreamer_provider.rs`, 2,859 lines; caps at `:915-978`). Export decodes by spawning an FFmpeg CLI child per frame request with `-ss`, `-frames:v 1`, `-pix_fmt rgba` (`ner-decoder/src/video_provider.rs:507-560`). A third, entirely unused layer exists: `craft-media` (35,444 lines, 90 files: ISO-BMFF/MKV/MXF/MPEG-TS/Ogg/AVI/Bink/VMD demux+mux) and `craft-audio` (60,183 lines, 167 files: AAC/ALAC/AC3/MP3/Opus/Vorbis/FLAC/SBC codecs). **[SRC]**
2. **Professional reference** — Professional NLEs use one frame-accurate media pipeline per host (GStreamer, FFmpeg/libav, Media Foundation, or vendor SDKs) for demux/decode/seek/timestamp handling; codecs are library responsibilities, never product code. FFmpeg remains the standard for encode/mux/probe; GStreamer is the standard pipeline/clock/scheduling framework. **[DOC]/[REC]**
3. **Remove** — `craft-media` and `craft-audio` from the shell graph (after replacing the WAV I/O call site); the per-frame FFmpeg decode spawn in `video_provider.rs` once parity passes; `craft-xml` and `craft-docpath` once `craft-audio` is gone. **[SRC]**
4. **Replace** — Per-frame FFmpeg decode with a persistent GStreamer-backed `FrameProvider` (export path), reusing the existing two-window/seek-epoch design; FFmpeg stays for probe, encode, mux, and explicit codec fallback. **[REC]**
5. **Retain** — The `FrameProvider` seam; GStreamer preview provider; FFmpeg pinned binaries; audio decode via Symphonia (keep only if GStreamer audio decode shows a concrete gap). **[REC]**
6. **Migration architecture** — (a) Add GStreamer export provider behind a flag implementing the same trait; (b) parity harness compares frame identity, PTS, colour representation and random seeks between providers on 100-frame fixtures; (c) flip export default; (d) delete FFmpeg per-frame path; (e) replace `craft_audio::encode/decode(Wav, Float32)` with a ~100-line WAV writer or `ner-audio`; (f) delete `craft-audio`/`craft-media`/`craft-xml` and their Cargo entries. No dual pipeline remains after step (d).
7. **Expected result** — One decode path; removal of per-frame process spawn; ≈ 95k lines + 2 crates deleted; measurable seek/throughput improvement only after benchmark (not claimed here). **[REC]/[UNV]** for the performance delta.

---

## R-02 · Audio engine: mixing, DSP, analysis, delivery

**Decision: CONSOLIDATE (one mix graph + one DSP stack) + REPLACE (loudness analysis with libebur128) + REMOVE (transit, duplicate DSP)**

1. **Current architecture** — Live playback uses a 10,802-line `AudioSession` worker (`octavius-playback/src/audio_session.rs`) with ring buffers, prep lanes, reuse cache, meters, taps. Offline export uses `AudioMixer` (`ner-audio/src/lib.rs`, 3,587 lines; streaming windows in `ner-runtime/src/pipeline.rs:332-477`). Mixing is pure summation × master volume clamped 0..4, explicitly no soft clip (`lib.rs:1722,1732-1734`). A second DSP stack `soundcraft-dsp` (9,420 lines) is used only by `octavius-audio-lab-core`; a third (`transit-dsp`, 27,329 lines) is unused. Custom BS.1770 loudness + 4× true-peak exists (`ner-audio/analysis/loudness.rs`) but `ner-runtime` has **zero** references to loudness/true-peak/limiter. **[SRC]**
2. **Professional reference** — One audio graph definition executed by two hosts (real-time device clock vs offline block renderer); delivery/mastering is a separate stage with standards-based loudness (EBU R128 / BS.1770 via libebur128, ITU true-peak); creative mix is never silently altered. **[DOC]/[REC]**
3. **Remove** — Vendored transit tree (379,142 lines; shell deps at `Cargo.toml:114-115` have 0 code references); `soundcraft-dsp` as a separate stack (port its biquad/meter/spectrum into `ner-audio` or keep the one used by the product); duplicated decode/resample paths inside `audio_session.rs`; the equal-division sentence interpolation lives in captions (R-07). **[SRC]**
4. **Replace** — Custom loudness/true-peak with `libebur128` (MIT) **or** retain custom if it passes EBU Tech 3341/3342 test vectors (INVESTIGATE first, measure against reference vectors). Delivery protection is explicit, opt-in, bypassable, measured on the final decoded file. **[REC]**
5. **Retain** — Custom dynamics/effects rack (product-specific), rubato resampling (until GStreamer resampler measured), `rnnoise` (real library), pure-summation mix contract. **[REC]**
6. **Migration architecture** — (a) Extract a host-independent `MixPlan`/voice-graph description consumed by both live and offline hosts; (b) null-test harness (same project → live vs offline, sample-aligned residual < −60 dBFS); (c) unify DSP into one crate; (d) add delivery analysis stage (measure only) then optional limiter; (e) split `audio_session.rs` along the extracted seams; (f) delete transit deps and unused DSP. **[REC]**
7. **Expected result** — One DSP implementation, preview/export parity measurable, delivery loudness/true-peak reported on every export; deletion of ≈ 390k+ lines of unused/duplicate audio code. **[REC]**

---

## R-03 · Typography, text layout and fonts

**Decision: CONSOLIDATE (one shaping/layout/paint pipeline on Skia) + REPLACE (ICU4X for itemisation/bidi) + REMOVE (legacy painter)**

1. **Current architecture** — Production default is Skia (`pipeline.rs:106-127`, `_ => !cfg!(test)` at `:113`), with rustybuzz shaping per word and CPU N32 rasterization (`skia_paint.rs`). A legacy painter (`word_run.rs` + `pipeline.rs`) still implements features Skia ignores: letter/word spacing, synthetic bold/italic, skew X/Y, per-word blur, container/dynamic transforms (`word_run.rs:45-97,166-215,247-252`). Layout measures per-character `ab_glyph` advances while paint uses shaped advances. Variable-font cache key is `bytes.as_ptr()` only (`skia_paint.rs:51`), ignoring weight. Bundled faces are Inter + JetBrains Mono only (`bundled_fonts.rs`), no fallback/itemisation. `skia-safe 0.159` is optional behind the `skia-paint` feature. **[SRC]**
2. **Professional reference** — One text engine computes itemisation (ICU), shaping (HarfBuzz/rustybuzz or Skia's paragraph layer), line breaking, measurement and painting; Skia's Paragraph API (SkParagraph) bundles shaping + layout + fallback; ICU4X provides Unicode script/bidi/line-break data in Rust, offline. **[DOC]/[REC]**
3. **Remove** — Legacy painter and its duplicate advance model after parity; the test-only legacy default (`!cfg!(test)`); DOM-only layout that diverges from renderer layout. **[SRC]/[REC]**
4. **Replace** — Custom measurement + per-word shaping with one shaped-run pipeline (Skia Paragraph if the crate feature is available — verify `skia-safe` paragraph feature **[UNV]** — or rustybuzz + ICU4X line breaking); custom font resolution with Skia `FontMgr` fallback chain + bundled Noto fallback set. **[REC]**
5. **Retain** — rustybuzz for complex-script shaping quality (already proven for Devanagari); Skia rasterization; deterministic font resolution; the text test fixtures. **[SRC]**
6. **Migration architecture** — (a) Golden-image fixtures for spacing/faux styles/skew/blur/container transforms; (b) implement missing properties in Skia or route explicitly with a logged reason; (c) run main text suite under `NER_TEXT_BACKEND=skia` in CI; (d) make measure and paint share one `shape_run`; (e) delete legacy painter. **[REC]**
7. **Expected result** — One text pipeline; word boxes match glyph extents; no silent property loss; test suite exercises the shipping backend. **[REC]**

---

## R-04 · Colour management, grading and precision

**Decision: REPLACE (OpenColorIO as colour-management framework) + CONSOLIDATE (one grading implementation, float working space)**

1. **Current architecture** — `ner-color` (2,814 lines) implements BT.601/709/2020 matrices, sRGB/BT.709/PQ/HLG transfers, BT.2390 tone mapping, gamut compression, 1D/3D LUTs. The primary grade bypasses it: `renderer/src/grading.rs:29+` reads `r0 as f32 / 255.0`, clamps after white balance, applies exposure as a gamma-space multiply, writes u8; a duplicate GPU grading shader exists (`ner-gpu/src/shaders/grading.rs`). `ColorInfo` has **zero** references outside `crates/color`; renderer defaults hardcode `ColorSpace::Srgb` (`pipeline.rs:444,474,521`). Frame contract is 8-bit throughout: GPU `Rgba8UnormSrgb` (`gpu/src/executor/passes.rs:69,317,433`), CPU `Rgba: Vec<u8>` (`renderer/src/types.rs:8`), decoder `-pix_fmt rgba` / `format=RGBA`. 10-bit profiles declared (`muxer/src/profiles.rs:126-150`). **[SRC]**
2. **Professional reference** — Colour management as a config-driven transform system (OpenColorIO, BSD-3-Clause): input transform → working space (scene-linear float) → creative grade → display/output transform; OCIO provides GPU and CPU processors from one config, so preview and export share transforms. Intermediates in FP16/FP32 (OpenEXR-style half-float); colour metadata travels from decode to encode. **[DOC]/[REC]**
3. **Remove** — u8 grading path (`renderer/src/grading.rs`), duplicate GPU grading math, hardcoded `ColorSpace::Srgb` defaults, 8-bit intermediate contract; `ner-color` transform tables once OCIO owns them (keep as unit-test reference during migration). **[SRC]/[REC]**
4. **Replace** — Custom colour management with OpenColorIO configs (ACES/Rec.709/Rec.2020-PQ/HLG); grading controls re-expressed once in a declared working space and rendered from one parameter set to both CPU and GPU (OCIO processors + one shader/CPU implementation of the grade ops). **[REC]**
5. **Retain** — The creative grade parameter model and UI; LUT `.cube` import (map into OCIO or keep parser); BT.2390 EETF as a fallback if OCIO config lacks it. **[REC]**
6. **Migration architecture** — (a) Define canonical frame contract: bit depth, primaries, transfer, matrix, range, working space, alpha convention, CPU/GPU intermediate format, output transform, final encoding; (b) vertical slice: decode 10-bit/HDR → OCIO input → linear grade → composite → OCIO display/output → encode → compare; (c) benchmark memory on 8 GB / GTX 1650; (d) migrate render passes to FP16 intermediates; (e) delete u8 path. **Qualification:** OCIO alone does not fix 8-bit — representation must change in the same programme. **[REC]**
7. **Expected result** — Correct grading math, metadata-aware HDR/SDR handling, one transform implementation for preview and export, 10-bit/HDR output with real precision. **[REC]/[UNV]** for ΔE/banding numbers until measured.

---

## R-05 · GPU rendering and compositing

**Decision: RETAIN wgpu + CONSOLIDATE compositing on GPU + REMOVE duplicated CPU kernels**

1. **Current architecture** — wgpu 0.19 executor + inline WGSL (`ner-gpu`, 17,358 lines, 38 files) plus a parallel CPU compositor (`ner-renderer`, 39,656 lines, 77 files) with its own 128 effect kinds (`renderer/src/timeline/effects.rs`, 1,606 lines), 121 transition kinds, blend modes and grading. Renderer routes per frame/kind between GPU and CPU (`pipeline.rs:292-320`). A `ner-render-graph` abstraction (2,480 lines) sits between evaluation and both backends. **[SRC]**
2. **Professional reference** — GPU-first compositor; CPU fallback limited to import/export compatibility or headless servers; one compositing implementation with a documented precision/alpha contract. **[REC]**
3. **Remove** — CPU effect/transition kernels once GPU parity is established; the per-frame hybrid routing; CPU grading/blend duplicates. **[REC]**
4. **Replace** — Nothing at the API level: keep wgpu (cross-platform, already integrated; Vulkan/D3D12 are backends, not replacements). **[REC]**
5. **Retain** — wgpu + WGSL, GPU capability probe, `ner-render-graph` **only if** it is shown to earn its keep (INVESTIGATE: 2,480 lines vs direct pass scheduling); CPU frame path only if a concrete no-GPU requirement exists. **[REC]**
6. **Migration architecture** — (a) Define GPU-authoritative contract (FP16 linear, alpha convention, output transform); (b) port CPU-only kinds (48 GPU + 85 CPU-only transitions, 105 GPU effects) to GPU shaders or retire them; (c) delete CPU kernels behind a feature flag; (d) re-evaluate render-graph. **[REC]**
7. **Expected result** — One compositor, one precision contract, elimination of ~15–25k lines of duplicate CPU kernels; predictable preview/export parity. **[REC]**

---

## R-06 · Effects & transitions architecture

**Decision: CONSOLIDATE (single registry + single execution model) + INVESTIGATE (OpenFX as external plugin boundary only)**

1. **Current architecture** — One transition kind is described in at least nine places: `evaluation/types/animation.rs` (SUPPORTED 48, VERIFIED 133), `evaluation/types/transitions.rs` (CPU_IMPLEMENTED 121, CPU_ONLY 85), `evaluation/transition_catalog.rs` (KNOWN_TRANSITIONS 133, stale comment says 69), `octavius-core/transitions_registry.rs` (3,467 generated lines), `ner-gpu/src/executor/transitions.rs` (1,820 lines of match arms), `ner-renderer` CPU arms, `ner-preflight/capability/transitions.rs`, and TS catalogs (`catalog-base.ts`, `catalog-legacy.ts`, `transitions-extended.ts`, `family-map.ts`). Effects: `EffectKind` 156 variants, `CPU_EFFECT_KINDS` 128, GPU registry 105, CPU registry 155 (incl. audio). **[SRC]**
2. **Professional reference** — One declarative effect/transition manifest drives UI metadata, capability reporting, validation, CPU/GPU dispatch and docs (codegen). OpenFX (BSD-3-Clause) is an industry plugin ABI for third-party effects hosts; it is a plugin boundary, not an internal implementation model. **[DOC]/[REC]**
3. **Remove** — Hand-maintained duplicate lists and generated-then-drifted registries; alias sprawl (`fade`/`ocx-*` duplicates). **[SRC]/[REC]**
4. **Replace** — Manual per-kind match arms with a data-driven parameter model + generic shader(s) where possible; keep explicit shaders only where a transition is mathematically distinct. **[REC]**
5. **Retain** — The product effect catalogue and parameter semantics; the GPU execution architecture; capability-preflight gate concept. **[REC]**
6. **Migration architecture** — (a) Author one manifest (JSON/TOML) as source of truth; (b) generate Rust enum, TS types, capability tables and dispatch skeletons; (c) parity tests assert manifest ↔ dispatch ↔ preflight; (d) delete old lists; (e) OpenFX host investigated only after internal model is stable. **[REC]**
7. **Expected result** — One place to add/change an effect or transition; no list drift; smaller registry footprint (the generated 100 KB registry becomes a build artifact). **[REC]**

---

## R-07 · Captions and speech alignment

**Decision: REPLACE (custom timing heuristics with an established forced aligner) + RETAIN whisper.cpp for ASR**

1. **Current architecture** — `octavius-captions` (4,694 lines, 42 files): whisper-rs 0.14 greedy `best_of: 1`; sentences split and timed by equal division (`pipeline.rs:198-204`); words matched by string evidence against Whisper token times, unmatched words interpolated evenly (`alignment/evidence.rs:163-232`); custom script-count language detector; a separate Python `power-word-detection` tool. **[SRC]**
2. **Professional reference** — ASR produces text/coarse segments; a dedicated forced aligner (CTC/wav2vec2/MMS-family ONNX model via ONNX Runtime, or whisper.cpp alignment facility) produces word boundaries; language/script ID via established models/data. Offline, local inference, no paid API. **[DOC]/[REC]**
3. **Remove** — Equal-division sentence timing and string-evidence interpolation as production alignment; Python tool from the product path. **[SRC]**
4. **Replace** — Custom alignment with an offline forced aligner through ONNX Runtime (already a dependency direction for masks) or an established whisper alignment mode; evaluate options against language coverage (English/Hindi/Hinglish), memory, CPU/GPU latency, licence. **[REC]/[UNV]**
5. **Retain** — whisper.cpp (`whisper-rs`) as the ASR engine unless measurement shows a better offline option; caption layer placement/trim mapping; deterministic power-word heuristic as optional post-processing. **[REC]**
6. **Migration architecture** — (a) Build the measurement harness first (WER/CER, boundary MAE, alignment-method distribution) on English/Hindi/Hinglish fixtures; (b) integrate aligner behind the existing alignment interface; (c) compare metrics; (d) delete interpolation path. **[REC]**
7. **Expected result** — Measured word-level accuracy instead of synthetic timing; removal of heuristics; no quality claim before the harness reports numbers. **[REC]/[UNV]**

---

## R-08 · Masking, rotoscoping and inference

**Decision: REPLACE (custom ONNX Runtime FFI with maintained bindings) + INVESTIGATE (OpenCV for mask ops/tracking) + RETAIN SAM2 design**

1. **Current architecture** — `ner-mask-intel` (6,413 lines, 28 files): SAM 2.1 Tiny Video ONNX graphs, custom `ort_sys.rs` (libloading C-API FFI), DirectML/CPU providers, VOS memory, SDF-based feather/dilate/erode refine, staging/GC; donor optical-flow tracker in shell `mask_tracking.rs`; no accuracy/flicker metric harness. **[SRC]**
2. **Professional reference** — ONNX Runtime through maintained Rust bindings (`ort` crate, MIT/Apache-2.0) instead of hand-written FFI; OpenCV (Apache-2.0) for morphology, distance transform, contour and classical tracking where applicable; model choice validated by IoU/boundary metrics. **[DOC]/[REC]**
3. **Remove** — Custom `ort_sys.rs` FFI layer once `ort` covers the same providers; custom SDF refine if OpenCV distance-transform/morphology matches it; ad-hoc tracker if OpenCV tracker performs. **[REC]**
4. **Replace** — ONNX Runtime bindings; mask refinement primitives. **[REC]**
5. **Retain** — SAM2 model integration design, prompt model (points/box), VOS memory, staging/cache architecture, honest tracking-loss states. **[SRC]**
6. **Migration architecture** — (a) Wrap inference behind an `InferenceBackend` trait; (b) swap FFI implementation to `ort` and compare outputs bit-for-bit/tolerance; (c) add metric harness; (d) evaluate refinement/tracking alternatives only after baseline. **[REC]**
7. **Expected result** — Less unsafe/FFI code, maintained runtime updates, measured mask quality. **[REC]/[UNV]**

---

## R-09 · Version control and project history

**Decision: INVESTIGATE (git-backed history vs custom VCS) — split generic plumbing from product-specific semantic merge**

1. **Current architecture** — `octavius-vcs` (27,934 lines, 123 files, 106 test files): content-addressed commits, DAG, transactions, repo locks, crash recovery, merge engine with unique-merge-base logic, conflict resolution map, combine/cherry-pick/revert operations (`operations/combine.rs:35-90`). UI combine dialog omits `expected_head_commit_id` and defaults conflicts to `"ours"` (`combine-dialog.tsx:108-128,222`). **[SRC]**
2. **Professional reference** — Git object model (gix/git2) for objects, refs, commits, branches, atomic ref updates, LFS for large binaries; semantic merge of a project document remains product-specific. **[DOC]/[REC]**
3. **Remove** — Generic object store/ref/transaction/crash-recovery machinery **if** the spike shows a library covers it with equivalent guarantees; redundant history layers (VCS recovery snapshots vs `octavius-format` autosave vs TS localStorage). **[REC]**
4. **Replace** — Generic VCS plumbing with Git-compatible storage (gix/git2) + LFS, or SQLite-backed snapshot store if Git's model does not fit project-level semantic diffs. **[REC]/[UNV]**
5. **Retain** — Semantic project merge, conflict model, branch/commit UX, historical preview read-only semantics; fix the combine stale-head/default-conflict defect regardless of storage decision. **[SRC]**
6. **Migration architecture** — (a) Split `octavius-vcs` API into `ObjectStore/Refs/Transaction` (generic) and `SemanticMerge/ConflictModel` (product); (b) spike gix behind the generic API; (c) measure code deleted vs guarantees lost; (d) only then commit to replacement. **[REC]**
7. **Expected result** — Either a large deletion (generic VCS → library) or a documented, evidence-based retention of custom VCS. **[REC]/[UNV]**

---

## R-10 · Project persistence, autosave and recovery

**Decision: INVESTIGATE (SQLite/transactional store) + CONSOLIDATE (one save authority) + RETAIN portable manifest**

1. **Current architecture** — `octavius-format` (1,808 lines): versioned JSON envelope, atomic write/fsync/rename, autosave rotation, recovery candidate containment; empty migration registry (`schema v1`). TS webview keeps `localStorage` autosave; native saves and VCS recovery snapshots are separate stores. **[SRC]**
2. **Professional reference** — SQLite (public domain) for transactional project/autosave/index storage; a portable manifest for interchange/export; one authoritative save path per document. **[DOC]/[REC]**
3. **Remove** — `localStorage` as a second project-state store; duplicate recovery paths once SQLite owns autosave/recovery. **[REC]**
4. **Replace** — Custom autosave/recovery/rotation machinery with SQLite transactions (WAL) where it reduces code and strengthens crash safety; keep JSON manifest for portability. **[REC]/[UNV]**
5. **Retain** — Versioned envelope, too-new rejection, candidate containment validation, atomic write for the portable manifest. **[SRC]**
6. **Migration architecture** — (a) Define which state is document vs session vs index; (b) prototype SQLite for autosave/recovery/index; (c) dual-write during transition; (d) remove localStorage mirror. **[REC]**
7. **Expected result** — One save authority, crash-safe autosave, less custom recovery code. **[REC]**

---

## R-11 · Playback, preview scheduling and presentation

**Decision: CONSOLIDATE (one presentation path) + INVESTIGATE (GStreamer pipeline clock/scheduling) + RETAIN bounded preview ring if measured necessary**

1. **Current architecture** — Custom `PlaybackEngine` monotonic anchored clock (`octavius-playback/src/engine.rs`); custom preview ring/scheduler/settings/snapshot/tap/timing/waker (`shell/src/preview_pipeline/`), `preview_render/`, Win32 child HWND `preview_surface/`, `preview_loop/`, `preview_scheduler.rs`, plus ≈ 18,434 lines of preview-related shell code; webview presentation via WebGPU/WebGL2 blit (`player/preview-blit-renderers.ts`); preview cache 5,410 lines. **[SRC]**
2. **Professional reference** — GStreamer provides pipeline clock, sink scheduling, audio/video sync and seeking; one presentation surface per window. **[DOC]/[REC]**
3. **Remove** — One of the two presentation paths (webview blit **or** native surface) after choosing; preview cache if GStreamer streaming decode makes it redundant (measure first). **[REC]/[UNV]**
4. **Replace** — Clock/sync/scheduling candidates: GStreamer pipeline clock + audio sink clock instead of custom anchor clock; evaluate against the measured behaviour of the current clock (43/126 ms play promotion etc. were measured on a debug build with a 320×240 fixture, `docs/DESKTOP_PLAYBACK_RUNTIME_QUALIFICATION.md`). **[DOC]/[UNV]**
5. **Retain** — Bounded frame ring / latest-wins mailbox if GStreamer appsink backpressure does not match required scrub latency; preview quality policy. **[REC]**
6. **Migration architecture** — (a) Spike a GStreamer playbin/pipeline playback path with appsink + audio sink; (b) compare seek latency, A/V sync, CPU/RSS against current qualification on the same release build/hardware; (c) choose one presentation path; (d) delete the loser. **[REC]**
7. **Expected result** — Fewer scheduling layers, one presentation path, measured decision on clock ownership. **[REC]/[UNV]**

---

## R-12 · UI state, command pipeline and IPC

**Decision: CONSOLIDATE (Rust single source of truth) + REMOVE (TS reducer twin)**

1. **Current architecture** — Rust authoritative store (`octavius-core` 61,639 lines/153 files, `octavius-app` 14,975 lines, `dispatch.rs` 2,191 lines) plus a TypeScript reducer twin (`engine-core/reducer.ts`, 2,324 lines/90 KB, `commands.ts`, `factories.ts`) kept as an optimistic preview; 272+ registered Tauri commands. **[SRC]**
2. **Professional reference** — Single authoritative document model; UI holds view/optimistic state, not a second reducer implementing the same command semantics. **[REC]**
3. **Remove** — TS reducer/command implementation after a thin optimistic layer replaces it; duplicate command metadata. **[REC]**
4. **Replace** — Nothing external; the replacement is architectural (Rust authority + typed events). **[REC]**
5. **Retain** — Tauri 2 shell, typed command bridge, single registration macro, native undo/history. **[SRC]**
6. **Migration architecture** — (a) Inventory TS commands that exist only in TS; (b) move any missing semantics to Rust; (c) replace optimistic reducer with optimistic patch/rollback layer keyed on Rust revisions; (d) delete TS reducer. **[REC]**
7. **Expected result** — One state machine; no behavioural drift between two reducers; smaller TS bundle and fewer parity tests needed. **[REC]**

---

## R-13 · Encoding, muxing and output validation

**Decision: RETAIN FFmpeg for encode/mux + REMOVE unused encoder/craft muxers**

1. **Current architecture** — Export encodes/muxes through bundled FFmpeg CLI (`ner-muxer` builds args and enforces codec/container legality, `profiles.rs` 1,821 lines); `ner-encoder` (947 lines) holds RGBA→YUV conversion the code notes as future work; `craft-media` contains another full set of muxers (unused). Output validated by ffprobe then atomically promoted (`ner-runtime/src/pipeline.rs:932,948`). **[SRC]**
2. **Professional reference** — One encoder/muxer path (FFmpeg/libav or GStreamer encodebin); legality rules as a thin product rulebook. **[REC]**
3. **Remove** — `ner-encoder` convert layer if unused; `craft-media` muxers; duplicate pixel-format handling. **[SRC]/[REC]**
4. **Replace** — Nothing: FFmpeg CLI is the established owner for encode/mux (single spawn per export, not per frame). **[REC]**
5. **Retain** — Legality profiles, FFmpeg pinning/hash verification, ffprobe validation, atomic promotion. **[SRC]**
6. **Migration architecture** — Delete unused layers; ensure the one encode path is the one validated by tests. **[REC]**
7. **Expected result** — One encoding path, less dead code. **[REC]**

---

## R-14 · Interchange (project/editorial exchange)

**Decision: INVESTIGATE (OpenTimelineIO) + REMOVE unused XML path**

1. **Current architecture** — Standalone TS connector writes XMEML (`connector/`, 57 files, 4,698 lines; not wired into the editor runtime); `craft-xml` (3,116 lines) is unused outside `craft-audio`; no OTIO. **[SRC]**
2. **Professional reference** — OpenTimelineIO (Apache-2.0) as editorial interchange with adapters; XMEML/AAF remain vendor formats. **[DOC]/[REC]**
3. **Remove** — `craft-xml`, `craft-docpath`; unwired connector if the product does not ship it. **[SRC]**
4. **Replace** — XMEML-only writer with OTIO-based export (C++ core via C ABI/FFI or a bundled offline helper) — feasibility depends on Rust/Tauri integration cost. **[REC]/[UNV]**
5. **Retain** — Existing XMEML adapter until OTIO round-trip proves lossless for the product's data. **[REC]**
6. **Migration architecture** — Round-trip diff report on representative projects before switching. **[REC]**
7. **Expected result** — One interchange standard; no unused XML layer. **[REC]**

---

## R-15 · Media assets, proxies and caches

**Decision: RETAIN asset store + ADD proxy generation (GStreamer/FFmpeg) + INVESTIGATE preview cache necessity**

1. **Current architecture** — `octavius-media` content-addressed store with SHA-256 identity, ffprobe metadata, magic sniffing; `octavius-preview-cache` chunk cache (5,410 lines); **no proxy module or command** (`app.rs` has no proxy command). **[SRC]**
2. **Professional reference** — Proxy generation on ingest (intra-frame H.264/ProRes Proxy) stored content-addressed; export always uses originals; offline editing on 4K/8K. **[DOC]/[REC]**
3. **Remove** — Preview cache only if GStreamer streaming makes it redundant (measure). **[REC]/[UNV]**
4. **Replace** — Proxy generation implemented on GStreamer/FFmpeg rather than custom encoders. **[REC]**
5. **Retain** — Asset store, content identity, metadata policy. **[SRC]**
6. **Migration architecture** — Add proxy table + generation command; enforce export-uses-original by construction. **[REC]**
7. **Expected result** — Missing professional capability added using existing media pipeline. **[REC]**

---

## R-16 · Diagnostics, resource management, developer tooling

**Decision: RETAIN (bounded) + REMOVE off-path Python tool from product tree**

1. **Current architecture** — PDH resource governor/telemetry, stage profiles, `ner-forensic` (3,007 lines) property trace; `tools/` bench/QC scripts; `power-word-detection/` Python tool. **[SRC]**
2. **Professional reference** — Keep diagnostics that gate quality; dev tools live outside the product architecture or in CI. **[REC]**
3. **Remove** — `power-word-detection/` from product path (retain as optional research asset if desired). **[REC]**
4. **Replace** — Nothing. **[REC]**
5. **Retain** — Resource governor, stage profiles, forensic validators. **[SRC]**
6. **Migration architecture** — None needed. **[REC]**
7. **Expected result** — Clearer product boundary. **[REC]**

---

## R-17 · Build, CI, packaging and repository hygiene

**Decision: ADD CI gates + REMOVE dead stubs/artifacts**

1. **Current architecture** — Two workflows: bridge-wiring gate (node scripts) and canonical-parity (two narrow `cargo test` invocations). No full workspace test, no TS test/typecheck, no build. Empty stub crates and empty app dirs; `verify/` 1,634 tracked files (~605 MB); packed git 2.58 GiB; packaging artifacts. **[SRC]**
2. **Professional reference** — PR gate: typecheck, targeted unit tests, clippy; nightly: full suites; hardware lane separate. **[REC]**
3. **Remove** — Empty stub crates/dirs; large tracked verification artifacts from git (move to external/LFS); packaging outputs from tracking. **[SRC]/[REC]**
4. **Replace** — Nothing. **[REC]**
5. **Retain** — Tauri bundling, existing gates. **[SRC]**
6. **Migration architecture** — Add CI in Wave 0 before any refactor so deletions are regression-guarded. **[REC]**
7. **Expected result** — Refactors and deletions are verifiable; repository shrinks. **[REC]**

---

## R-18 · Dead vendored code (Transit DAW engine)

**Decision: REMOVE (retain only the vendored `cpal` fork actually used)**

1. **Current architecture** — `rust/engine/vendor/transit` = 36 crates, 379,142 lines (engine, playback, mix, dsp, VST3/CLAP hosts, MIDI, sampler, granular, ASIO/JACK backends). Shell declares `transit-audio-backend` and `transit-audio-wasapi` (`Cargo.toml:114-115`) but **no source file references `transit_`**; the only used part is the `cpal` fork (`15,198` lines, referenced from shell/playback). **[SRC]**
2. **Professional reference** — Dependencies in the tree should be reachable from product code; an embedded DAW engine in an NLE audio path must be justified by a feature. **[REC]**
3. **Remove** — All transit crates except `cpal` (move cpal to a normal patch entry); remove the two unused shell deps and the workspace glob members. **[SRC]/[REC]**
4. **Replace** — Nothing. **[REC]**
5. **Retain** — Vendored `cpal` fork (reviewed WASAPI lifetime fixes) or upstream cpal if the fixes are upstreamed. **[REC]**
6. **Migration architecture** — Delete workspace members, remove deps, `cargo check` shell; no runtime change. **[REC]**
7. **Expected result** — −379k lines (≈ 36 crates) and faster clean builds; zero behaviour change. **[SRC]/[REC]**

---

## Decision summary

| ID | Subsystem | Decision | Primary deletion / replacement |
|---|---|---|---|
| R-01 | Media pipeline | CONSOLIDATE | GStreamer authoritative; delete per-frame FFmpeg decode; delete craft-audio/craft-media/craft-xml |
| R-02 | Audio engine | CONSOLIDATE + REPLACE | one graph + one DSP; libebur128; delete transit + soundcraft duplicate |
| R-03 | Typography | CONSOLIDATE + REPLACE | Skia paragraph + ICU4X; delete legacy painter |
| R-04 | Colour/grading | REPLACE | OCIO + FP16 linear; delete u8 grading path |
| R-05 | GPU compositing | RETAIN + CONSOLIDATE | GPU authoritative; delete CPU kernels |
| R-06 | Effects/transitions | CONSOLIDATE | one manifest → codegen; delete duplicate lists |
| R-07 | Captions | REPLACE | forced aligner; delete timing heuristics |
| R-08 | Masking | REPLACE + INVESTIGATE | `ort` crate + OpenCV eval; delete custom FFI |
| R-09 | Version control | INVESTIGATE | git/gix + LFS vs custom; split generic/semantic |
| R-10 | Persistence | INVESTIGATE | SQLite for autosave/recovery; keep JSON manifest |
| R-11 | Playback/preview | CONSOLIDATE + INVESTIGATE | one presentation path; evaluate GStreamer clock |
| R-12 | UI state/IPC | CONSOLIDATE | Rust authority; delete TS reducer twin |
| R-13 | Encoding/muxing | RETAIN | FFmpeg CLI; delete unused encoder/craft muxers |
| R-14 | Interchange | INVESTIGATE | OTIO; delete unused XML |
| R-15 | Assets/proxies | RETAIN + ADD | asset store; add proxies via GStreamer/FFmpeg |
| R-16 | Diagnostics/tools | RETAIN + REMOVE | keep governor/forensic; drop Python tool from product |
| R-17 | Build/CI/hygiene | ADD + REMOVE | CI gates; delete stubs/artifacts |
| R-18 | Transit vendor | REMOVE | delete 379k lines; keep cpal fork |
