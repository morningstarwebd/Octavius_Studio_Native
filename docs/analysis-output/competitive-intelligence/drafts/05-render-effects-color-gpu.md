# 05 · Rendering, Compositing, Effects, Colour & GPU

- **Repository:** `D:\Octavius_Studio_Native` (Windows, PowerShell)
- **Agent role:** repo-inspection subagent (evidence-first reverse engineering)
- **Date:** 2026-12-22
- **Method:** source-only inspection. No build, no test run, no runtime capture. Line counts via PowerShell `Measure-Object -Line`; test counts by matching `#[test]` / `#[tokio::test]`; list sizes by parsing the Rust source with regex. Every claim below is anchored to a path and line range, or explicitly labelled an inference.
- **Write scope:** this file only. The repository was not modified.

Classification vocabulary used in this report: **Implemented**, **Implemented (partial)**, **Approximated**, **CPU-only**, **GPU-only**, **Registered-not-wired**, **Dead**, **Unknown**.

---

## 1. Scope & coverage ledger

### 1.1 In-scope areas and size

| Area | Path | Files | Lines | Inspection depth |
|---|---|---|---|---|
| Renderer (CPU + orchestration) | `rust/export/crates/renderer/src` | 80 | 39,492 | Sampled: ~14 files read in part or full |
| GPU executor (wgpu) | `rust/export/crates/gpu/src` | 43 | 20,941 | Sampled: ~13 files read in part |
| Render graph | `rust/export/crates/render-graph/src` | 4 | 2,192 | Sampled: `types.rs`, `builder.rs`, `validate.rs` |
| Effect kernels crate | `rust/export/crates/effects/src` | 3 | 1,707 | Sampled: `lib.rs`, `color_matrix.rs` |
| Colour science | `rust/export/crates/color/src` | 18 | 4,360 | Sampled: ~9 files; enum/table greps |
| Curves / easing | `rust/export/crates/curves/src` | 6 | 1,194 | Sampled: `lib.rs`, `easing.rs`, `sampler.rs` |
| Mask intelligence | `rust/export/crates/mask-intel/src` | 28 | 5,438 | Sampled: ~7 files read in part or full |
| Forensic | `rust/export/crates/forensic/src` | 8 | 2,810 | Sampled: ~5 files |
| Evaluation (scene evaluator) | `rust/export/crates/evaluation/src` | 86 | 39,979 | Sampled: ~15 files |
| Engine core (scoped files) | `rust/engine/crates/octavius-core/src` | 8 listed files | 6,023 | Sampled: all 8 at least by grep; 4 read substantially |
| Effect registry | `rust/engine/crates/octavius-core/src/effects_registry` | 17 | 8,302 | `mod.rs` full, `blur.rs`/`macros.rs` partial, counts by regex |
| Tauri commands | `apps/desktop/src-tauri/src/commands/{mask_intel,mattes,scopes}.rs` | 3 | 776 | `scopes.rs` full, `mask_intel.rs` partial, `mattes.rs` by grep |

Total in-scope source ≈ 147,000 lines. This report is a survey, not an exhaustive line-by-line audit; the ledger above records what was actually read.

### 1.2 Out of scope (referenced only as adjacent evidence)

- `rust/export/crates/{decoder,encoder,runtime,preflight,protocol,snapshot,audio,muxer,bootstrap,curves-wasm}`. The decoder owns the colour-management *input* stage and the encoder owns output; the protocol crate owns `effect_backends.rs`, quoted below because the renderer depends on it.
- `apps/editor-ui` (TypeScript authority for UI models and the browser preview), `verify/` (parity harness), `filmcraft-main` (donor), `native/`.
- No external research was required; this is a code-inventory mission.

### 1.3 What was NOT verified

No runtime behaviour was observed. Claims about unreachable code, pixel divergence, or skipped tests are source inferences and are labelled as such. The GPU paths were never executed on an adapter.

---

## 2. Architecture

### 2.1 End-to-end shape

```
snapshot (ProjectState)
  → EvaluationEngine.evaluate()                 (rust/export/crates/evaluation/src/lib.rs:75-254)
      → clip_eval (media time, transform, masks, effects, typography)
      → transition_eval (progress, opacity, pairing)
      → sort by z_index
      → EvaluatedFrame { clips, global_grading, background_color }
  → RenderPipeline.render_frame_timed()          (rust/export/crates/renderer/src/pipeline.rs:1143-1659)
      → RenderGraphBuilder.build_with_format()   (rust/export/crates/render-graph/src/builder.rs:32-434)
      → GPU: RenderGraphExecutor.execute_with_textures()   (rust/export/crates/gpu/src/executor/core.rs:203-362)
      → CPU: TimelineRenderer.render_frame_timed()         (rust/export/crates/renderer/src/timeline/core.rs:297)
      → RenderedFrame { rgba, profile, texture, before_texture, device_generation }
```

The evaluator is stateless apart from a cancellation flag (`evaluation/src/lib.rs:46-73`). The renderer is the single owner of both a GPU executor and a CPU `TimelineRenderer`, and chooses per frame.

### 2.2 Render graph model

`RenderGraph` is a serialisable DAG for exactly one output frame (`render-graph/src/types.rs:75-88`). Node variants (`types.rs:139-312`):

`Media`, `Copy`, `SolidColor`, `Shape`, `Transform`, `Crop`, `EffectStack`, `Transition`, `Composite`, `Adjustment`, `Text`, `MaskNode`, `GlobalGrading`, `Output`.

- Working formats: `Rgba8Srgb` (straight alpha, sRGB, 4 B/px) and `Rgba16FloatLinear` (premultiplied, linear Rec.709, 8 B/px) (`types.rs:18-48`). The graph's `alpha_mode`/`color_space` must agree with `working_format`; `validate()` enforces the contract (`validate.rs:106-114`).
- `CompositeLayer` carries blend mode, opacity, z-index, source/dest rects, a `source_has_alpha` flag, a dissolve seed, and an `order_rank` tiebreaker for additive dissolves (`types.rs:427-485`).
- Validation covers duplicate node ids, missing output, dangling ports, NaN values, negative dimensions, empty composites and cycles (`validate.rs:104-198`, Kahn's algorithm at `416-471`).
- A second, strict invariant checks that every `RenderNode::Text` carries exactly the IR-derived `EvaluatedTypography` (`validate.rs:360-414`).

The builder constructs, per visible clip, a chain that is approximately `source → effects → crop → transform → mask → composite layer` (`builder.rs:75`, media case `502-549`, mask attachment `328-330`). Effects run in source space before crop/transform (R0-B1, `builder.rs:513-517`). Placement rects ride on the composite layer, not on the transform node (`types.rs:191-217`).

### 2.3 CPU renderer

`TimelineRenderer` composites clips into an RGBA8 canvas. Its core per-pixel work is in `renderer/src/timeline/composite/media.rs:14-368`:

- inverse transform map, crop test, mask coverage in source coordinates (`media.rs:176-220`),
- bilinear zero-pad sampling (`media.rs:225`),
- blend: an additive fast path (`media.rs:256-290`) and the general path (`media.rs:291-353`) routed through `composite_blend` (`renderer/src/color.rs:270-337`).

`composite_blend` explicitly blends in **linear light** for every mode, converting sRGB bytes → linear, applying the W3C-style blend, then re-encoding (`color.rs:287-337`). It implements all 28 `BlendMode` variants (`color.rs:110-265`; enum at `evaluation/src/types/compositing.rs:55-84`).

### 2.4 GPU executor (wgpu)

- Device acquisition requests the high-performance adapter and returns `Ok(None)` when none exists (`gpu/src/device.rs:90-113`). The device is shared via an `Arc` handle block with a process-unique `device_generation` (`device.rs:37-88`).
- `execute_to_textures` validates the graph, dispatches to the FP16 executor for `Rgba16FloatLinear`, otherwise executes nodes in topological order (`executor/core.rs:203-309`).
- Texture pooling is pressure-aware (64 MB normal / 32 MB elevated / 0 critical) (`executor/core.rs:349-362`).
- Readback buffers are pooled in a bounded ring of 4 (`gpu/src/readback_ring.rs:30-59`), with memory admission/reclaimer hooks.
- The "last good media" texture cache is bounded at 256 MB / 8 entries (`gpu/src/resource_budget.rs:19-32`).

### 2.5 Backend selection and per-frame routing

`Backend { Gpu, Cpu }` records *initialisation*; `last_backend` records what actually rendered (`renderer/src/pipeline.rs:278-291`, `473-519`, `878-883`).

The RGBA8 path routes a frame to the CPU compositor when it contains a feature the GPU cannot render (`pipeline.rs:301-411`):

| Trigger | Predicate | Evidence |
|---|---|---|
| CPU-only transition | `transition_requires_cpu_renderer` | `pipeline.rs:301-309` |
| CPU-only effect | `is_gpu_unsupported_effect` | `pipeline.rs:316-324` |
| Time interpolation / frame blend | non-sampling interpolation, or Frame Sampling + blend > 0 | `pipeline.rs:330-369` |
| FilmCraft Input LUT | `lumetri_input_lut` maps to a real colour space | `pipeline.rs:344-355` |

The GPU executes when not cancelled and no CPU-only feature is present (`pipeline.rs:1240-1246`). On GPU failure the RGBA8 profile logs and falls through to CPU (`pipeline.rs:1544-1561`); the FP16 quality profile **never falls back** and returns an error (`pipeline.rs:1545-1553`, `1615-1624`). The FP16 profile rejects CPU-only features up front (`pipeline.rs:401-411`, `1226-1239`).

### 2.6 Alpha and colour representation

| Stage | Representation | Evidence |
|---|---|---|
| Renderer RGBA8 output | sRGB full-range Rec.709, **straight** alpha | `renderer/src/frame.rs:21-25` |
| FP16 working frame | linear Rec.709, **premultiplied** alpha | `renderer/src/frame.rs:27-32` |
| Canonical frame formats | `Rgba8`, `Bgra8`, `Rgba16`, `Rgba16Float`, `Rgba32Float` | `color/src/frame.rs:49-59` |
| Alpha modes | `Opaque`, `Straight`, `Premultiplied` | `color/src/frame.rs:102-108` |

The empty-readback case is rejected as `BufferSizeMismatch`, never silently accepted (`frame.rs:10-13`, test `182-192`). Export conversion requires a GPU-only FP16 frame from the same device generation and reads back only delivery pixels (`pipeline.rs:783-797`).

### 2.7 Masks, mattes, composites

- Mask geometry: oval / rectangle / custom polygon, feather, corner radius, opacity, expansion, inversion, combine mode, optional matte input, Bézier path and path keyframes (`evaluation/src/types/mask.rs:3-67`).
- Combine semantics are After-Effects-compatible: `None, Add, Subtract, Intersect, Lighten, Darken, Difference` with stable wire indices (`mask-intel/src/combine.rs:9-110`). Empty stack = coverage 1.0 (`combine.rs:112-120`).
- The CPU applies mask coverage in source space (`composite/media.rs:209-220`).
- The GPU has a dedicated `MaskNode` and a `render_mask` that resolves matte bindings before any pass (`gpu/src/executor/composite.rs:6-33`), uploads R8/R16F matte textures keyed by `(set, pts, format, size, refine)` (`executor/matte_texture.rs:16-76`), and supports geometry, sampled matte, or constant 0/1 modes.
- Group compositing: `Composite` node with ordered layers (`types.rs:257-261`); merged/nested clips are discussed in §6.

### 2.8 Transitions

Transition evaluation computes overlap, handles, progress and easing (`evaluation/src/transition_eval.rs:10-197`, `372-383`, `492-762`), then either renders a two-input `Transition` node or applies per-side opacity for the two-layer dissolve path (`transition_eval.rs:671-762`). Additive dissolve keeps the outgoing opacity at 1.0 (`728-736`).

Kind resolution is centralised (`evaluation/src/types/transitions.rs:21-38`):

- `resolve_transition_kind` = strict; returns `Some` only if the kind is in `SUPPORTED_TRANSITION_KINDS` or `CPU_ONLY_TRANSITION_KINDS`.
- `normalize_transition_kind` = last-resort internal helper with a cross-dissolve fallback (`49-51`, fallback constant `animation.rs:283`).
- A large alias table maps legacy/donor spellings to canonical `ocx-*` ids (`transitions.rs:56-380`-ish).

The render graph builder rejects unknown kinds with a typed `UnsupportedTransitionKind` rather than substituting a dissolve (`render-graph/src/types.rs:386-400`; `builder.rs:239-244`). The GPU executor also bails on an unknown kind (`gpu/src/executor/transitions.rs:125-133`) and on a known kind it has no shader for (`1713-1718`).

### 2.9 Colour grading architecture

Two independent grading systems coexist and both have CPU and GPU implementations:

1. **Global grading pass** (`RenderNode::GlobalGrading`): 45-field `GlobalGradingParams` (`evaluation/src/grading.rs:20-72`), parsed from browser JSON (`grading.rs:193-281`), a 992-byte-ish uniform (`grading.rs:283`), CPU per-pixel port (`renderer/src/grading.rs:29-447`) and WGSL port (`gpu/src/shaders/grading.rs:24-297`). Parameters include white balance, exposure, contrast, highlights/shadows/whites/blacks, wheels, creative saturation, vibrance, faded film, sharpen, tints, RGB curves, HSL secondary, vignette.
2. **Lumetri effect** (`ocx-color-grade`): a huge parameter set on `EffectParams`, CPU kernel `renderer/src/lumetri.rs:295-764`, GPU shader in `gpu/src/executor/effects/shader.rs` (Lumetri uniform block at `44-78`), source model in `octavius-core/src/lumetri.rs` + generated `lumetri_registry.rs` (7 modules, 11 creative looks, 10 UI LUT options, 5 colour spaces, 39 clamps).

In addition, the adopted `ner-color` crate provides a full colour-management library (`color/src/lib.rs`), used at the decode/canonical boundary and by the Input LUT stage, not by either grading kernel.

### 2.10 Evaluation, forensic and mask-intelligence subsystems

- **Evaluation**: scene evaluator plus canonical text pipeline, typography IR, keyframe sampling, effect/mask/transition evaluation, provider routing. Extensively tested (§8).
- **Forensic**: opt-in (`EXPORT_FORENSIC=1`, level 1-4, frame set, output dir) stage recorder and validator (`forensic/src/config.rs:48-88`). It records JSON/RGBA/hashes, runs first-divergence comparison, and is wired into the renderer for canonical, renderer-input, render-node, GPU readback, CPU reference and final-frame stages (`renderer/src/pipeline.rs:1175-1208`, `1337-1350`, `1564-1613`). Default pixel pairs include CPU-raster↔GPU-upload, CPU-raster↔GPU-readback, GPU-readback↔CPU-reference and final↔readback (`forensic/src/config.rs:90-121`).
- **Mask intelligence**: a backend-agnostic mask contract (asset/registry/cache/store/combine/matte input) plus a real SAM 2.1 Tiny ONNX pipeline (`mask-intel/src/sam2_engine.rs:30-69`), ONNX Runtime probing (`ort_probe.rs:27-80`), preprocessing, VOS memory bank, staging, and worker/session types. When no checkpoint is present the engine falls back to a heuristic colour/radius segmenter (`inference.rs:59-71`, `294-348`).

---

## 3. Effect inventory evidence

### 3.1 Counts by layer

| Layer | Location | Count | Classification | Evidence |
|---|---|---|---|---|
| UI catalogue (TS-derived) | `octavius-core/src/effects_registry/mod.rs:35-156` | **120** `VideoEffectDef` entries | Implemented catalogue | Comment `1-6` says 120 of 122 (temporal `posterize-time` and `echo` excluded) |
| Registry controls | `effects_registry/**.rs` | **415** controls | Implemented | 255 Range, 55 Color, 51 Select, 53 Toggle, 2 Text (regex count) |
| Animatable controls | same | **254** `animatable: true`, 160 `false` | UI-only metadata | Flag consumed by editor automation, not by the engine (`octavius-core/src/effects.rs:48-63`; no consumer in `keyframes.rs`) |
| Disabled-category defs | same | **17** of 120 | Implemented but product-disabled | `disabled_category: true`; the reducer still applies them (`effects.rs:93-98`) |
| CPU dispatch | `renderer/src/timeline/effects.rs:226-1559` | **113** unique kinds / 112 arm lines | Implemented | Monolithic `match effect.kind`; every catalogue kind has an arm (verified by set comparison) |
| GPU shaders | `gpu/src/executor/effects/shader.rs:7-19` + `coverage.rs:22-42` | **106** kinds = 52 legacy + 54 family | Implemented | `has_shader_for` at `effects/mod.rs:12-16` |
| Shared GPU family bodies | `coverage_shaders.rs` | **7** WGSL bodies for 54 kinds | Approximated generic cores | `coverage.rs:56-81` maps kinds to `COLOR_BODY`, `KEY_BODY`, `GEOMETRY_BODY`, `BLUR_BODY`, `SPATIAL_BODY`, `STYLIZE_BODY`, `MOTION_BODY` |
| CPU-only pinned | `protocol/src/effect_backends.rs:9-105` | **22** kinds | CPU-only by contract | 2 temporal (`posterize-time`, `echo`), 4 text burn-ins, 16 plain aliases |
| Parameter contract | `evaluation/src/types/effects/params.rs:4` | **552** fields in one flat `Copy` struct | Implemented | Counted by struct-field regex |
| GPU uniform | `gpu/src/executor/effects/params.rs:14-17` | **248 f32 = 992 B** | Implemented | Only packed fields are visible to WGSL |

### 3.2 Registry vs implementation reconciliation

| Question | Result | Evidence |
|---|---|---|
| Catalogue kinds with a CPU arm | 120 / 120 | Set comparison of registry `kind:` strings vs `timeline/effects.rs` |
| Catalogue kinds with a GPU shader | 100 / 120 | 20 absent: 16 plain aliases (pinned CPU-only) + 4 text burn-ins (`simple-text`, `timecode`, `clip-name`, `metadata-burnin`) |
| GPU shader kinds not in catalogue | 6 | `blur`, `grayscale`, `hue-rotate`, `reduce-interlace-flicker`, `saturate`, `video-limiter` — alias spellings canonicalised in `effect_eval/bridges.rs:11-33` |
| Catalogue effect with no renderer at all | 0 | All have a CPU arm |
| CPU dispatch kinds with no GPU shader | 28-ish | 22 pinned + `posterize-time`/`echo` already counted; remainder are aliases |

### 3.3 Keyframing

- Effect parameters are keyframed through the generic track system by property path `effect.{effectId}.{param}` (`evaluation/src/effect_eval/bridges.rs:207-236`).
- Nested (dotted) Lumetri paths are sampled separately and re-flattened (`bridges.rs:238-292`).
- Interpolation is preset-aware through `ner_curves::segment_progress`; the legacy tuple shim is documented as unable to see presets (`bridges.rs:217-226`; `curves/src/sampler.rs:25-45`).
- The sampler supports hold/step, bezier variants with handles, presets, and named easings (`sampler.rs:25-45`), with binary search and documented boundary rules (`sampler.rs:47-80`).
- Limitation: the flat-parameter loop iterates `params.clone()` (the already-materialised map). A keyframe track for a parameter absent from the static map is not sampled (`bridges.rs:209-236`).
- Transition controls have **no** `animatable` field and no keyframe path; transition params are static per transition (`octavius-core/src/transitions_registry.rs` control struct; no `transition.` keyframe prefix anywhere in the Rust tree).

### 3.4 Registry entries with no implementation (effects)

No catalogue effect lacks a CPU implementation. The actual gaps are GPU-side and are explicitly pinned:

- 16 alias kinds are CPU-only because the generic GPU shader packed only `fx_*` fields while CPU donor kernels read donor fields (`protocol/src/effect_backends.rs:34-104`; `coverage.rs:10-19`).
- 4 text burn-ins need glyph rasterisation, which the GPU effect executor does not have (`effect_backends.rs:18-32`).
- 2 temporal effects need neighbouring frames (`effect_backends.rs:10-17`).

That is a defensible, documented split rather than silent absence. The risk is the *approximation* of the 54 family-shader kinds, not missing entries (§6).

---

## 4. Transition inventory evidence

### 4.1 Counts by layer

| Layer | Location | Count | Classification | Evidence |
|---|---|---|---|---|
| UI catalogue `VIDEO_TRANSITIONS` | `octavius-core/src/transitions_registry.rs:3189-3257` | **67** defs | Implemented catalogue | Header says source-exact from TS (`1-11`) |
| Adopted catalogue | `transitions_registry.rs:3466-3467` | **3** defs (`linear-wipe`, `soft-wipe`, `neon-wipe`) | Implemented | `ADOPTED_VIDEO_TRANSITIONS` |
| Total transition defs | file | **70** | Implemented | Regex count `pub static T_*: VideoTransitionDef` |
| Transition controls | file | **195** | Implemented | 138 Range, 51 Select, 5 Color, 1 Toggle |
| Enabled / disabled defs | file | **55 / 15** | Product state | `disabled: true/false` |
| Defs with direction | file | **2** | Implemented | `has_direction: true` |
| Known editor universe | `evaluation/src/transition_catalog.rs:17-151` | **69** kinds | Contract | Family map mirror |
| GPU-renderable list | `evaluation/src/types/animation.rs:48-97` | **48** kinds | Implemented (claimed) | `SUPPORTED_TRANSITION_KINDS` |
| CPU-only list | `evaluation/src/types/transitions.rs:636-722` | **85** kinds | CPU-only | `CPU_ONLY_TRANSITION_KINDS` |
| CPU-implemented list | `transitions.rs:496-619` | **121** kinds | Implemented | `CPU_IMPLEMENTED_TRANSITION_KINDS` |
| Verified-fidelity list | `animation.rs:122-278` | **155 entries, 133 unique, 22 duplicates** | Contract (dirty) | `VERIFIED_TRANSITION_KINDS` |
| Vendored donor kernels | `renderer/src/vendor/transitions/` | **128** kinds across 7 modules | Implemented (adopted) | `KINDS` lists: dissolve 6, grunge 10, legacy 27, lights 16, motion 42, special 11, wipe 16; cards exposes a different const |

List invariants verified by script: `SUPPORTED ∩ CPU_ONLY = ∅`; `CPU_ONLY ⊆ CPU_IMPLEMENTED`; every `VERIFIED` kind is in `SUPPORTED ∪ CPU_ONLY`. This matches the documented CI gate (`transitions.rs:620-635`).

### 4.2 GPU transition shader entry points

`gpu/src/shaders/` contains roughly 50 `@fragment`/`fs_` definitions: `transitions.rs` (50 matches), `wipes.rs` (20), `dissolve.rs` (12), `iris.rs` (10), `motion.rs` (12) — counts include helper pairs, so the real entry-point count is lower, on the order of ~50. Dispatch is by kind guard:

- `CORE_WIPE_KINDS` + `mask_wipe_variant` (`executor/types.rs:471-498`) for a parameterised mask-wipe core,
- `WIPE_KINDS` for bespoke wipe shaders (`executor/transitions.rs:689-...`),
- `CORE_TRANSFORM_KINDS` (`types.rs:501-516`),
- `PERSPECTIVE_KINDS` (`types.rs:522-530`),
- `DISTORTION_KINDS` (`types.rs:538-...`),
- explicit arms for iris/dissolve/dip/page-turn/mosaic/film etc. (`executor/transitions.rs:829-1711`).

FP16 is a separate, much smaller dispatch: only `fade`, `ocx-cross-dissolve`, `ocx-additive-dissolve`, `ocx-non-additive-dissolve`, `ocx-film-dissolve`, `ocx-dip-to-black`, `ocx-dip-to-white` are qualified (`executor/fp16.rs:37-45`); anything else errors "not qualified for the FP16 renderer" (`fp16.rs:1188-1192`).

### 4.3 Gaps and inconsistencies

| Finding | Evidence | Classification |
|---|---|---|
| 3 kinds are in `SUPPORTED_TRANSITION_KINDS` but appear nowhere in the GPU transition source: `ocx-pinwheel`, `ocx-spiral-boxes`, `ocx-wedge-wipe` | Set comparison of `animation.rs:48-97` against `gpu/src/executor/{transitions,types,fp16}.rs` | **Defect (source-level)** |
| `CORE_WIPE_KINDS` stores bare names (`inset`, `pinwheel`, …) but the guard runs on the canonicalised kind (`ocx-inset`, …), so the branch appears unreachable | `executor/types.rs:471-478` vs `executor/transitions.rs:125-136` | **Suspected dead path** |
| `ocx-blur-to-color` has a GPU shader but no CPU kernel (its `fi_cpu_spelling` is absent from the CPU list) | `transitions.rs:724-752`; comment `724-730` | GPU-only |
| 22 duplicate entries in `VERIFIED_TRANSITION_KINDS` | Script output; `animation.rs:122-278` | **Defect (data hygiene)** |
| CPU fallback for an unknown/unimplemented kind silently cross-dissolves while GPU bails | `renderer/src/transitions.rs:671-683` vs `gpu/executor/transitions.rs:125-133`, `1713-1718` | Preview/export divergence |
| Only 6 transition kinds are FP16-qualified | `executor/fp16.rs:37-45` | Implemented (partial) |
| Only 2 transition defs expose a direction control despite many directional wipes | `transitions_registry.rs` (`has_direction: true` ×2) | UX limitation |

---

## 5. Colour pipeline

### 5.1 Colour-management library (`ner-color`)

| Capability | Evidence | Status |
|---|---|---|
| Transfer functions sRGB, BT.709, linear, PQ (ST 2084), HLG | `color/src/lib.rs:88-129`, `269-284` | Implemented |
| 8 camera log curves: S-Log3, V-Log, C-Log2, C-Log3, LogC3, LogC4, Apple Log, D-Log | `color/src/log.rs:22-38` | Implemented |
| 10 RGB gamuts (709, 2020, P3-D65, S-Gamut3(.Cine), V-Gamut, Cinema Gamut, AWG3/4, D-Gamut) | `color/src/spaces.rs:20-55` | Implemented |
| 16 source colour spaces | `spaces.rs:147-190` | Implemented |
| 3 working spaces: Rec.709, Rec.2100 PQ, Rec.2100 HLG | `spaces.rs:300-339` | Implemented |
| Input transform (decode table + gamut matrix + BT.2390 tone map + gamut compress) | `color/src/transform.rs:179-269` | Implemented |
| Output transform + tone mapping | `transform.rs:287-...` | Implemented |
| HDR grading signal (`GradeSpace` SDR/PQ/HLG) | `color/src/grade.rs:18-101` | Implemented in library, **not wired** into the renderer's grading kernels |
| 1D/3D LUT parse/apply/bake (`.cube`, `.3dl`) | `color/src/lut/{mod,cube,threedl}.rs` | Implemented, but only tests + the built-in Input LUT selection consume it; **no render-graph LUT stage** exists (`render-graph/src/builder.rs` has no `Lut` node; `EffectParams` has only `lumetri_input_lut: f32`) |

### 5.2 Colour findings

1. **Two different PQ normalisations in one crate.**
   - `color/src/lib.rs:276` decodes PQ as `pq_eotf(v) * 100.0` (100 nits = 1.0).
   - `color/src/transform.rs:25,43` uses `REFERENCE_WHITE_NITS = 203.0` (`pq_eotf(v) * 10_000 / 203`).
   Both are used in different stages; the same PQ code value therefore means different linear values depending on which helper is called. Classification: **Defect (colour consistency)**.

2. **BT.709 transfer is decoded with the sRGB curve.**
   `Transfer::Bt709` maps to `srgb_to_linear` (`lib.rs:273-274`) with a comment asserting Premiere treats Rec.709 as display gamma 2.4. This is a deliberate approximation, but the comment and the code disagree (sRGB ≈ 2.2 piecewise, not 2.4). Classification: **Approximated**.

3. **Renderer output is SDR Rec.709 only.**
   `RENDERER_OUTPUT_COLOR = SRGB_FULL` (sRGB transfer, Rec.709 primaries) and the FP16 working colour is `LINEAR_REC709_FULL` (`renderer/src/frame.rs:21-32`). Canonical frames are stamped with `HdrMetadata::default()` (`frame.rs:66-68`), i.e. no mastering display / MaxCLL even when the source carried it. HDR colour science exists in `ner-color` but is not plumbed through the render/export frame contract. Classification: **Implemented (SDR only)**.

4. **Exposure/contrast/white-balance semantics disagree between the two grading systems.**
   - Global grading: exposure is stop-based `2^exposure` (`renderer/src/grading.rs:69`), contrast scales around 0.5 by `1 + contrast` (`75-77`), temperature offsets channels by `0.01` (`61-63`).
   - Lumetri: exposure is `1 + exposure*0.05` (`renderer/src/lumetri.rs:405-410`), contrast `1 + contrast*0.0004` (`411-414`), temperature `0.0008 / -0.001` (`394-397`).
   The same slider label means very different things in the two paths. Classification: **Defect (semantic inconsistency)**.

5. **Input LUT is CPU-only and its labels do not always match the curve used.**
   `builtin.rs:21-36` maps `arri-logc2-rec709` to `CLog2CinemaGamut`, `canon-clog` to CLog3 and `sony-slog` to SLog3. Four legacy wire values are intentionally unimplemented. The pipeline routes frames with an active Input LUT to the CPU (`renderer/src/pipeline.rs:344-355`); FP16 rejects them (`401-411`). Classification: **CPU-only / Approximated**.

6. **Creative looks have two parallel implementations.**
   `ner_color::look` (5 native looks, `look.rs:17-35`) is mirrored by WGSL `lc_apply_look` (`gpu/src/executor/effects/shader.rs:1032-1064`) and both are invoked from the two grading kernels. This is a duplicate-maintenance surface. Classification: **Implemented, duplicated**.

7. **Global grading is a second, independent full grading engine** with its own CPU and GPU ports (45 parameters; §2.9). CPU and WGSL are hand-maintained twins. Classification: **Implemented, parity unverified**.

### 5.3 Scopes

`octavius-core/src/scopes.rs:42-120` computes waveform (320×256), RGB parade, 4-channel histogram and a subsampled vectorscope (up to 8192 points) from an RGBA8 capture scaled to 320 px. It is a real implementation with 5 unit tests (`154-210`), Rec.709 luma (`90`). Limits: 8-bit SDR input only, no HDR/linear-aware modes, no colourised waveform, no YCbCr waveform; the Tauri command (`apps/desktop/src-tauri/src/commands/scopes.rs:28-75`) adds sequence caching and "keep last non-blank" behaviour and has **no tests of its own**.

---

## 6. CPU/GPU parity risks

Ranked by likely visual impact. All are source-level inferences unless labelled verified.

| # | Risk | Evidence | Impact | Confidence |
|---|---|---|---|---|
| P1 | **Merged-clip (nested group) GPU path diverges from CPU.** CPU filters entries by their `display` window, offsets local time (`local - display.from + trim.from`), applies entry effects and `entry.transform.opacity`. The graph builder emits *every* entry as a layer at `trim.from`, with no entry effects, `BlendMode::Normal`, and `opacity` from `details.opacity`. | CPU: `renderer/src/timeline/clips.rs:1246-1425` (window `1259-1260`, time `1266`, effects `1374-1382`, opacity `1403`). GPU: `render-graph/src/builder.rs:1135-1243` (no window filter, `local_time_ms: entry.trim.from` at `1185`, `effects: vec![]` at `1178`). | Wrong frames/content in nested sequences on GPU; CPU/GPU exports differ. | High (source), unverified at runtime |
| P2 | **Clip masks use different coordinate spaces.** CPU evaluates mask coverage at fractional *source* coordinates after the inverse transform. GPU applies `MaskNode` to the transformed box. They agree for translation/scale but diverge under rotation and flip. No test combines mask + transform. | CPU: `composite/media.rs:176-220`. GPU: builder attaches masks after `build_clip_source` (`builder.rs:328-330`, transform inside `502-680`). | Rotated/flipped masked clips differ between backends. | Medium-High |
| P3 | **54 GPU effect kinds are 7 generic family shaders, while CPU uses dedicated kernels.** "Supported" is not "same algorithm". | `gpu/src/executor/effects/coverage.rs:22-81`; CPU arms `timeline/effects.rs:226-1559` | Colour/geometry drift over a large fraction of the catalogue. | High |
| P4 | **FP16 quality profile is extremely narrow for transitions and has no fallback.** Only 6 transition kinds qualify; anything else fails the frame. | `executor/fp16.rs:37-45`, `1188-1192`; `pipeline.rs:1615-1624` | Quality export cannot render most transitions. | High (source-exact) |
| P5 | **3 transitions advertised as GPU-supported have no GPU arm.** RGBA8 falls back to CPU (slow but correct); FP16 fails. | `animation.rs:48-97` vs `gpu/executor/{transitions,types,fp16}.rs` | Advertised capability is wrong; FP16 frame failure. | High |
| P6 | **Dual transition implementations (CPU host kernel vs GPU shader) for overlapping kinds.** e.g. `wipe`, `ocx-checkerboard`, `ocx-cross-dissolve` exist on both sides, written independently. Only 2 kinds are covered by the parity probe. | CPU `renderer/src/transitions.rs:29-684`; GPU `executor/transitions.rs:829-1711`; parity `renderer/src/tests/eo08_4_parity_tests.rs:197-203` | Silent algorithmic drift. | Medium |
| P7 | **Additive blend is not the same operation.** CPU additive is `dst + src*opacity` with an independent alpha write; GPU maps `additive_blend` to `BlendMode::LinearDodge` (clamped W3C blend). | CPU `composite/media.rs:256-290`; builder `builder.rs:333-340`; GPU `shaders/composite.rs:38-121` | Different highlight roll-off/alpha on additive dissolves. | Medium |
| P8 | **Two FP16→RGBA8 conversions at the preview boundary.** When a frame has both a texture and CPU bytes, the texture goes through the GPU `convert_fp16_for_preview` shader and the bytes through `CanonicalFrame::to_rgba8_srgb_straight`; the two can disagree. | `pipeline.rs:753-778` | Preview shows one value, CPU/forensic reference another. | Medium |
| P9 | **RGBA8 GPU per-frame fallback is silent to the user.** A failed GPU frame returns CPU pixels but the pipeline still reports `Backend::Cpu` only internally. | `pipeline.rs:1544-1561`, `1629-1658` | Performance cliff, not wrong pixels. | Low-Medium |
| P10 | **Blend-mode arithmetic is nearly but not exactly identical.** CPU rounds with `+0.5` into u8; GPU writes through an sRGB attachment with hardware rounding. CPU and GPU both linearise, so the big historical gamma mismatch is fixed (F-03). | CPU `color.rs:270-337`, `composite/media.rs:327-351`; GPU `shaders/composite.rs:156-261` | ≤1 LSB differences. | Low |

---

## 7. Defects, stubs and dead code

| ID | Item | Evidence | Severity |
|---|---|---|---|
| D1 | 22 duplicate entries in `VERIFIED_TRANSITION_KINDS` | `animation.rs:122-278`; list has 155 entries / 133 unique | Medium (any count from the raw list is wrong) |
| D2 | 3 `SUPPORTED` transitions absent from GPU code | P5 above | High |
| D3 | `CORE_WIPE_KINDS` guard likely unreachable (bare vs canonical names) | `executor/types.rs:471-478`; `executor/transitions.rs:125-136` | Medium (dead code) if confirmed |
| D4 | Merged-clip GPU/CPU divergence | P1 above | High |
| D5 | Two PQ normalisations in `ner-color` | `lib.rs:276` vs `transform.rs:25,43` | Medium |
| D6 | Exposure/contrast/white-balance unit mismatch between global grading and Lumetri | `grading.rs:61-77` vs `lumetri.rs:394-414` | Medium |
| D7 | Stale Lumetri uniform-size comment: WGSL header says "976 bytes total" (`shader.rs:54`), packer says 248 floats = 992 bytes (`params.rs:14-17`), and the struct arithmetic gives 992 | `shader.rs:54-73` vs `params.rs:14-17` | Low (documentation) |
| D8 | Three leftover reference files in source tree: `_media_body.txt`, `_original_reference.txt`, `_transition_body.txt` | `renderer/src/timeline/composite/` | Low (hygiene) |
| D9 | `ner-effects` registry layer removed; crate now only blur + colour matrix | `effects/src/lib.rs:4-6` | Informational |
| D10 | `PipelineStage` is evaluated and serialised but not consumed by either renderer for ordering | Set/grep across `rust/export`; only types, builder mapping, evaluation set and tests reference it | Low (dead semantics) |
| D11 | `lut.` Lumetri path is translated (`octavius-core/src/lumetri.rs:42-76`) but no native LUT field or kernel consumes it | `EffectParams` has only `lumetri_input_lut`; `renderer/src/lumetri.rs` has no user-LUT application | Low-Medium (registered-not-wired) |
| D12 | `animatable` is UI-only; the engine samples any track | `octavius-core/src/effects.rs:48-63`; no consumer in `keyframes.rs` | Informational |
| D13 | Flat-parameter keyframe loop cannot animate a parameter absent from the static map | `effect_eval/bridges.rs:209-236` | Low |
| D14 | Transition parameters cannot be keyframed at all | No `animatable` on `TransitionControl`; no `transition.` keyframe prefix | Medium (feature gap) |
| D15 | Tauri command modules have zero tests | `mask_intel.rs`, `mattes.rs`, `scopes.rs` test counts = 0 | Medium |
| D16 | GPU tests and parity gates **silently pass** when no adapter is available | `gpu/tests/executor_test/helpers.rs:4-16`; `renderer/src/tests/eo08_4_parity_tests.rs:155-161`, `206-213` | High for test integrity: green without evidence |
| D17 | `octavius_mask_segment_frame` constructs a fresh engine per call and substitutes a 128×128 grey image when the clip/frame cannot be fetched | `apps/desktop/src-tauri/src/commands/mask_intel.rs:46-82` | Medium |
| D18 | Mask-intel falls back to a heuristic segmenter when checkpoints are absent, with the same command surface | `mask-intel/src/inference.rs:59-71`, `162-164`, `294-348` | Informational (documented fallback) but users cannot tell from the response which engine ran |

No `todo!()`, `unimplemented!()`, `FIXME` or `HACK` markers were found in the in-scope Rust sources (a full-tree grep matched only comments and test placeholders).

---

## 8. Test evidence

| Suite | Unit tests (`src`) | Integration tests (`tests/`) | What it actually proves | Gap |
|---|---|---|---|---|
| `renderer` | 471 | 8 | Extensive CPU compositing, transform, mask, temporal, transition, profile tests | GPU/CPU parity only 3 effects + 2 transitions; parity returns early without adapter |
| `gpu` | 42 | 77 | Executor solids, some effects, masks, media streaming, transitions | Adapter-dependent and skipped without GPU; only ~9 effect cases and ~19 transition cases |
| `render-graph` | 1 | 47 | Builder round-trips, build errors, node shapes | Only 1 in-src test; merged-clip parity not covered |
| `effects` | 21 | 0 | Blur + colour-matrix kernels | Small surface |
| `color` | 65 | 0 | Transfer functions, spaces, transforms, frame, LUT round-trips | PQ normalisation inconsistency has no cross-module test |
| `curves` | 19 | 0 | Easing catalog, sampler, bezier | Parity with TS is fixture-based outside this crate |
| `mask-intel` | 36 | 41 | Providers, staging, combine, directory mattes | SAM2 inference itself is not unit-tested (needs model files) |
| `forensic` | 21 | 0 | Recorder, validators, comparison | — |
| `evaluation` | 436 | 110 | Effect/mask/transition/keyframe/text/typography evaluation | Merged-clip GPU path is not compared against CPU evaluation |
| `octavius-core` | 341 total | 0 | Registry consistency, transitions, masks, scopes, Lumetri, reducer | Registry defaults are not cross-checked against `EffectParams::default()` |
| Tauri commands | 0 | 0 | Nothing | All three command modules untested |

Notable positive test facts:

- Transition list invariants are asserted in `transition_catalog.rs:242-278`.
- CPU-only effect routing and FP16 rejection are tested in `renderer/src/tests/rendering_profile_tests.rs:165-250`.
- FP16 temporal blending and text rasterisation are tested (`rendering_profile_tests.rs:370-520`).
- Easing parity vectors are asserted (`transition_eval.rs:908-951`).

---

## 9. Open questions

1. **Merged clips on GPU** — is `merged_clip_data` pre-filtered to the active display window somewhere upstream (snapshot bridge), which would make P1 only about effects/opacity rather than wrong content? Source inspection found no filtering in `evaluation/src/clip_eval.rs:131-150`, but the snapshot producer was out of scope.
2. **`CORE_WIPE_KINDS`** — is there a caller that passes the bare donor id (e.g. a test or the FP16 path)? Production `render_transition` canonicalises first, so the branch looks dead; a runtime trace would settle it.
3. **The 3 GPU-missing transitions** (`ocx-pinwheel`, `ocx-spiral-boxes`, `ocx-wedge-wipe`) — are they deliberately CPU-only in practice, and should they move to `CPU_ONLY_TRANSITION_KINDS`?
4. **PQ normalisation** — which of the two conventions is authoritative for the export pipeline, and is the other only a legacy helper?
5. **Input LUT label/curve mapping** — is `arri-logc2-rec709 → CLog2CinemaGamut` intentional (closest available donor curve) or a mislabel?
6. **Mask + transform semantics** — which backend is the reference for rotated masked clips (CPU source-space or GPU box-space)? No test or doc pins it.
7. **HDR** — is Rec.2100 working-space support intended to reach the renderer, or is it a colour-library-only capability for a future phase? The renderer frame contract is Rec.709 SDR today.
8. **FP16 transition coverage** — are the other ~42 GPU-supported transitions planned for FP16, or is the quality profile deliberately dissolve-only?
9. **`ocx-blur-to-color`** on CPU-only machines — does preflight block it, or does export silently cross-dissolve? The CPU list says it is unimplemented; the CPU fallback would dissolve.
10. **LUT 1D/3D** — is there an intended user-LUT stage in the product, or is the LUT module currently library-only? No consumer was found in scope.

---

## Appendix A · File/line anchors used in this report

```
rust/export/crates/renderer/src/{lib.rs, pipeline.rs, frame.rs, color.rs, grading.rs, lumetri.rs, transitions.rs}
rust/export/crates/renderer/src/timeline/{clips.rs, core.rs, effects.rs, composite/media.rs, composite/transition.rs}
rust/export/crates/renderer/src/vendor/{mod.rs, transitions/mod.rs, transitions/*}
rust/export/crates/gpu/src/{lib.rs, device.rs, parity_probe.rs, readback_ring.rs, resource_budget.rs}
rust/export/crates/gpu/src/executor/{core.rs, composite.rs, transitions.rs, types.rs, fp16.rs, matte_texture.rs, effects/mod.rs, effects/coverage.rs, effects/coverage_shaders.rs, effects/shader.rs, effects/params.rs, pipelines/effects.rs}
rust/export/crates/gpu/src/shaders/{composite.rs, grading.rs, transitions.rs, wipes.rs, dissolve.rs, iris.rs, motion.rs}
rust/export/crates/gpu/tests/executor_test/{helpers.rs, solids_and_effects.rs, transitions.rs}
rust/export/crates/render-graph/src/{types.rs, builder.rs, validate.rs}
rust/export/crates/effects/src/{lib.rs, color_matrix.rs}
rust/export/crates/color/src/{lib.rs, spaces.rs, builtin.rs, look.rs, grade.rs, log.rs, transform.rs, frame.rs, lut/*}
rust/export/crates/curves/src/{lib.rs, easing.rs, sampler.rs}
rust/export/crates/mask-intel/src/{lib.rs, registry.rs, combine.rs, matte_input.rs, inference.rs, sam2_engine.rs, ort_probe.rs}
rust/export/crates/forensic/src/{lib.rs, config.rs, compare.rs, property_trace.rs, validators.rs}
rust/export/crates/evaluation/src/{lib.rs, effect_domain.rs, keyframe_eval.rs, grading.rs}
rust/export/crates/evaluation/src/types/{compositing.rs, mask.rs, transitions.rs, animation.rs, effects/params.rs, effects/from_browser.rs}
rust/export/crates/evaluation/src/{effect_eval/bridges.rs, effect_eval/evaluator.rs, transition_eval.rs, transition_catalog.rs, feature_registry.rs, text_render_ir/parity.rs}
rust/export/crates/protocol/src/effect_backends.rs   (adjacent dependency, quoted)
rust/engine/crates/octavius-core/src/{effects.rs, lumetri.rs, lumetri_registry.rs, masks.rs, masks_matte.rs, scopes.rs, transitions.rs, transitions_registry.rs}
rust/engine/crates/octavius-core/src/effects_registry/*
apps/desktop/src-tauri/src/commands/{mask_intel.rs, mattes.rs, scopes.rs}
```
