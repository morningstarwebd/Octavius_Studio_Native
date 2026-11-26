# GPU Shader Full Coverage & GPU-Usage Plan

**Status:** plan only — no source changes made for this plan.  
**Author session:** `ULT-20261126-UI-INTEGRATED`  
**Date:** 2026-11-26  
**Related:** `PRODUCTION_READINESS_EXPORT_FINAL.md`, `EXPORT_QC_REVIEW.md`

---

## 1. Executive summary

The integrated export pipeline is Rust-only. Inside it there are **two render backends**: a wgpu/GPU executor and a CPU software rasteriser. The GPU executor works correctly when the project only uses effects it has shaders for — a dedicated text-only export (`anim_test.mp4`, 437 frames) measured **32 sampled GPU frames / 0 CPU frames**.

The full stress project (4 h timeline, 640 individually placed features) was forced onto the **CPU backend for the entire export**:

```
14:42:27.696  [PIPELINE] Backend forced to CPU by preflight — GPU skipped
```

Cause: **the GPU shader generator only covers 52 of the 128 renderable effect kinds.** The other 76 have no WGSL implementation and fall through to:

```rust
// gpu/src/executor/effects/shader.rs:966-968
other_kind => bail!("[GPU] Unsupported effect '{}'. Preflight bug.", other_kind)
```

Backend selection is **all-or-nothing per job**, so one missing shader disables the GPU for all 3,839 frames. Combined with an unoptimised debug build and several radius-driven O(radius²) CPU kernels (`median` = 37 s for one frame), the export ran at **3.94 fps**.

**Goal of this plan:** give every renderable effect a GPU path, keep the GPU session alive when only a few CPU-only features remain, and prove with real events and frame hashes that the same 640-feature export runs mostly on GPU with identical output.

---

## 2. Verified current state (evidence)

| Fact | Value | Evidence |
|---|---|---|
| Renderable effect kinds | 128 | `ner_renderer::CPU_EFFECT_KINDS`, `renderer/src/types.rs:321-466`; extracted to `07_RAW/.../cpu_effect_kinds.txt` |
| Kinds with a GPU shader arm | **52** | string arms in `gpu/src/executor/effects/shader.rs:76-965` |
| Kinds with no GPU shader | **76** | diff written to `07_RAW/.../no_gpu_shader_kinds.txt` |
| GPU registry entries | 51 | `preflight/src/capability/profiles_backends.rs:9-124` |
| WGSL validation test coverage | 52 hand-listed kinds | `gpu/src/executor/tests.rs:154-207` |
| Backend decision point | all-or-nothing | `runtime/src/pipeline.rs:414-431`; duplicate `job.rs:789` |
| `force_cpu` implemented at | `renderer/src/pipeline.rs:394` | GPU never initialized |
| Existing per-frame CPU routing | transitions / time-interp / recordly | `renderer/src/pipeline.rs:928-930` |
| Existing GPU→CPU error fallback | safety net | `renderer/src/pipeline.rs:1219-1226` |
| Forensic cross-backend parity | `gpu_readback` vs CPU reference | `renderer/src/pipeline.rs:1230-1244` |
| Final export backend mix | 256 CPU / 2 GPU (sampled) | `logs/tauri_shell_qc4.log`, window 14:42–14:59 |
| Simple export backend mix | 32 GPU / 0 CPU (sampled) | same log, window 15:02–15:04 |

### 2.1 The 52 effects with a GPU shader (baseline — must keep working)

`brightness, contrast, saturate, saturation, hue-rotate, sepia, grayscale, invert, tint, blur, gaussian-blur, sharpen, color-balance, extract, lumetri-color, asc-cdl, brightness-contrast, levels, procamp, posterize, video-limiter, lighting-effects, glow, camera-blur, directional-blur, unsharp-mask, reduce-interlace-flicker, lens-distortion, magnify, mirror, offset, spherize, turbulent-displace, twirl, wave-warp, fi-camera-shake-fx, fi-alpha-fx, fi-blur-fx, fi-vignette-fx, fi-mosaic-fx, fi-rounded-crop-fx, fi-stroke-fx, fi-long-shadow-fx, fi-echo-glow-fx, fi-edge-glow-fx, fi-rgb-split-fx, fi-bokeh-blur-fx, fi-focus-blur-fx, fi-glint-fx, fi-light-leaks-fx, fi-volumetric-rays-fx, fi-wonder-glow-fx`

Of these, 25 share one generic CSS-FX body at `shader.rs:830-860`.

### 2.2 The 76 effects with no GPU shader (the work list)

**Blur / glow (4):** `bokeh-blur, channel-blur, compound-blur, focus-blur` (plain `glow` already has a shader)

**Keying / matte (5):** `ultra-key, color-key, luma-key, alpha-adjust, logo-cutout`

**Colour / grade (12):** `black-white, color-pass, gamma-correction, channel-mix, color-replace, cineon-converter, noise, gradient, four-color-gradient, leave-color, change-to-color, vignette`

**Geometry / transform (9):** `horizontal-flip, vertical-flip, transform, rotate-3d, basic-3d, crop, corner-pin, auto-align, spacer`

**Spatial / generative (14):** `grid, circle, checkerboard, cell-pattern, clone, replicate, ramp, edge-feather, paint-bucket, bevel-alpha, alpha-glow, median, rounded-crop, ellipse`

**Stylize / impact (22):** `lightning, posterize-time, echo, linear-wipe, brush-strokes, color-emboss, roughen-edges, mosaic, find-edges, strobe, stroke, echo-glow, edge-glow, glint, light-leaks, rgb-split, volumetric-rays, wonder-glow, lens-flare, long-shadow, drop-shadow, block-dissolve`

**Motion (6):** `grow, shrink, move, spin, wiggle, camera-shake`

**Text burn-in (4):** `simple-text, timecode, clip-name, metadata-burnin`

Group total = 4 + 5 + 12 + 9 + 14 + 22 + 6 + 4 = **76** (matches the authoritative file).

> The exact authoritative list is `07_RAW/ULT-20261126-UI-INTEGRATED/no_gpu_shader_kinds.txt` — use the file, not this grouping, when writing code.

---

## 3. Goals and success criteria

1. **Coverage:** every kind in `CPU_EFFECT_KINDS` either has a GPU shader arm **or** is in an explicit, pinned `CPU_ONLY_KINDS` allow-list with a written reason.
2. **Backend usage:** the 640-feature export samples majority-GPU (`backend=GPU` on most `PIPELINE_TIMING` lines), and no `Backend forced to CPU by preflight` line appears unless every remaining feature is genuinely CPU-only.
3. **Correctness:** all 640 feature frames remain distinct and non-black after the switch; GPU output matches CPU output within the existing forensic tolerance.
4. **No regression:** 46/46 export contract tests, preflight parity, GPU WGSL validation, and browser typecheck all green.
5. **Performance:** measured frames/sec on a **release** build is reported with real terminal events; no arbitrary timers.

---

## 4. Architecture recap — how an effect reaches the GPU

```
project JSON
  -> evaluator (EffectOp { kind, params, masks, pipeline_stage })
  -> render graph EffectStack node
  -> gpu executor pipelines/effects.rs:449  effect_pipeline()
       -> shader.rs:6    effect_fragment_shader(effect) -> WGSL body string
       -> params.rs:6    build_effect_params(effect)    -> 248 f32 uniform buffer
  -> wgpu render pass -> readback (optional) -> encoder
```

Both files dispatch on the same string: `effect.kind.as_str()`. **A shader arm without a params arm renders with zero uniforms and silently produces wrong pixels** — so they must be added in the same change.

Uniform layout (`shader.rs:11-39`): `p0..p19` scalars plus the Lumetri vec4 block; total 248 floats / 992 bytes.

---

## 5. Phase 1 — Alias plain effects to existing `fi-*` shaders

### Rationale
Several plain kinds are visually the same kernel as a FilmImpact kind that already has a shader in the generic CSS-FX arm. This is a routing + param-mapping change, not new shader math.

### Candidate aliases

| Plain kind | Existing shader arm |
|---|---|
| `edge-glow` | `fi-edge-glow-fx` |
| `wonder-glow` | `fi-wonder-glow-fx` |
| `bokeh-blur` | `fi-bokeh-blur-fx` |
| `focus-blur` | `fi-focus-blur-fx` |
| `glint` | `fi-glint-fx` |
| `light-leaks` | `fi-light-leaks-fx` |
| `rgb-split` | `fi-rgb-split-fx` |
| `volumetric-rays` | `fi-volumetric-rays-fx` |
| `echo-glow` | `fi-echo-glow-fx` |
| `camera-shake` | `fi-camera-shake-fx` |
| `long-shadow` | `fi-long-shadow-fx` |
| `mosaic` | `fi-mosaic-fx` |
| `stroke` | `fi-stroke-fx` |
| `rounded-crop` | `fi-rounded-crop-fx` |
| `vignette` | `fi-vignette-fx` |
| `alpha-glow` | `fi-alpha-fx` |

### Steps
1. `gpu/src/executor/effects/shader.rs:836-860` — append each plain kind to the generic arm's `|` chain.
2. `gpu/src/executor/effects/params.rs` — add an arm for each plain kind that packs the same float slots as its `fi-*` twin. Copy the twin's arm exactly; verify with a unit test comparing the two buffers on identical `EffectParams`.
3. `preflight/src/capability/profiles_backends.rs::gpu_supported()` — insert the corresponding `EffectKind` variants.
4. `gpu/src/executor/tests.rs` — add the kinds to the validation list (or switch to derived list — see Phase 4).
5. Run `cargo test -p ner-gpu` and the alias-buffer parity test.

### Acceptance
`cargo test -p ner-gpu` green; `effect_fragment_shader` succeeds for all 16 alias kinds; params buffers match their twins bit-for-bit for default params.

---

## 6. Phase 2 — New shaders for the remaining kinds

### 6.1 Implementation conventions

- One WGSL `let body = match ...` arm per family, not per kind where math is shared.
- Sample with `sample_byte(input.uv)` and emit with `emit_byte(rgb, a)` so byte-space parity with the CPU renderer is preserved (`shader.rs:49-73`).
- Use `params.pN` only; never read source JSON in the shader.
- Every shader arm **must** have a matching `params.rs` arm. Add them together.
- Radius-driven loops must clamp radius to a safe maximum (CPU kernels clamp to 16 px) to prevent a GPU-side stall.

### 6.2 Family designs

**A. Simple colour / grade** — `black-white, color-pass, gamma-correction, channel-mix, color-replace, cineon-converter, noise, gradient, four-color-gradient, leave-color, change-to-color, vignette`
Single `sample_byte` plus per-channel arithmetic. `noise` needs a deterministic hash from UV + seed so output is stable frame to frame. `vignette` is a radial darkening from UV distance to centre.

**B. Keying / matte** — `ultra-key, color-key, luma-key, alpha-adjust, logo-cutout`
Compute chroma/luma distance from a target colour, map through softness to alpha, multiply existing alpha. `logo-cutout` and `alpha-adjust` are alpha-only transforms.

**C. Geometry / UV remap** — `horizontal-flip, vertical-flip, transform, rotate-3d, basic-3d, crop, corner-pin, auto-align, spacer`
Change `input.uv` before sampling. Handle out-of-range UV by clamping or emitting transparent black per the CPU kernel. `corner-pin` needs a 4-point projective map (pass corners via `p0..p7`). `spacer` is an identity passthrough.

**D. Blur family** — `channel-blur, compound-blur, glow variants`
Looped multi-tap blur with per-axis radius. Prefer two 1-D passes inside one shader where possible; otherwise keep tap count bounded.

**E. Spatial / generative** — `grid, circle, checkerboard, cell-pattern, clone, replicate, ramp, edge-feather, paint-bucket, bevel-alpha, alpha-glow, median, ellipse`
Pattern functions of UV. `median` needs a small sorting network over a clamped neighbourhood — GPU-parallel, so it removes the 37 s/frame CPU pathology.

**F. Stylize / impact** — `lightning, linear-wipe, brush-strokes, color-emboss, roughen-edges, find-edges, strobe, lens-flare, drop-shadow, block-dissolve, long-shadow`
UV offset / gradient / edge-detect bodies. Reuse the generic CSS-FX body where the CPU `apply_css_fx` chain already defines equivalent semantics.

**G. Motion** — `grow, shrink, move, spin, wiggle`
All are UV scale/translate/rotate driven by a phase parameter. One shared body.

### 6.3 Deferred to the CPU-only allow-list

These cannot be single-sample fragment shaders without new infrastructure:

| Kind(s) | Reason | Future GPU path |
|---|---|---|
| `posterize-time`, `echo` | need neighbouring frames; GPU executor currently decodes one frame per media node | pass a previous-frame texture into the effect pipeline |
| `simple-text`, `timecode`, `clip-name`, `metadata-burnin` | need glyph rasterisation | upload a CPU-built glyph atlas once, sample it in the shader |

These four groups are the **only** entries allowed in `CPU_ONLY_KINDS`, with the reason recorded beside them.

### Acceptance
`cargo test -p ner-gpu` green; `every_effect_kind_generates_valid_wgsl` passes for every aliased/new kind (naga parse + validate); no kind falls into the `bail!("Unsupported effect")` arm except the pinned allow-list.

---

## 7. Phase 3 — Backend selection and per-frame routing

### 7.1 Problem
`CapabilityReport::preferred_backend()` returns `"cpu"` if the GPU lacks **any** requirement. `runtime/src/pipeline.rs:414` then passes `Some(Backend::Cpu)`, and `renderer/src/pipeline.rs:394` sets `force_cpu`, so GPU is never initialized.

### 7.2 Existing precedent
There is already a hybrid mode for transitions: `gpu_gaps_are_per_frame_cpu_transitions()` (`preflight/src/capability/types.rs:98`) keeps the GPU session alive and `cpu_only_transition_in_frame()` (`renderer/src/pipeline.rs:300`) routes just those frames to CPU.

### 7.3 Changes

1. **`preflight/src/capability/types.rs`** — generalise:
   ```
   gpu_gaps_are_per_frame_cpu_transitions()
     -> gpu_gaps_are_per_frame_cpu_capabilities()
   ```
   Return true when every GPU-unsupported feature is in `CPU_ONLY_KINDS` (or otherwise CPU-implementable).

2. **`runtime/src/pipeline.rs:414` and `runtime/src/job.rs:789`** — use the new predicate so `prefer_backend` stays `None` (auto/GPU) for hybrid projects.

3. **`renderer/src/pipeline.rs:928`** — add to the `cpu_only_features` OR-chain:
   ```
   cpu_only_effect_in_frame(evaluated)
   ```
   which walks visible clips' effects and returns true if any kind is in `CPU_ONLY_KINDS`.

4. Pass the `CPU_ONLY_KINDS` set into `RenderPipeline` at construction (or reference a shared static) so the check needs no per-frame allocation.

5. Keep the error fallback at `renderer/src/pipeline.rs:1219` as the last line of defence.

### 7.4 Expected result
For the 640-feature matrix: frames containing `posterize-time`, `echo`, or the 4 text burn-in kinds go to CPU; all other frames stay on GPU. Since those kinds occupy a small fraction of the timeline, the sampled backend mix should flip from ~100% CPU to GPU-dominant.

---

## 8. Phase 4 — Regression guards

Every guard must be **mutation-checked**: break it, confirm the test reddens, restore, confirm green. A guard that stays green when broken asserts the wrong thing.

| # | Guard | Location | Invariant |
|---|---|---|---|
| 1 | Derive WGSL validation list from `CPU_EFFECT_KINDS` | `gpu/src/executor/tests.rs:154` | no effect kind can skip naga parse/validate |
| 2 | Shader arm ↔ params arm parity | new test in `gpu/src/executor/tests.rs` | every dispatched kind has a uniform-packing arm |
| 3 | GPU registry ↔ shader arms parity | new test in `preflight/tests/export_capability_parity.rs` | `gpu_supported()` exactly equals shader-generatable kinds |
| 4 | CPU-only allow-list is pinned and justified | new test | any non-GPU kind must be in `CPU_ONLY_KINDS` with a reason |
| 5 | Existing CPU dispatcher parity | `preflight/tests/export_capability_parity.rs` | unchanged, must stay green |
| 6 | Backend hybrid test | `runtime` / `renderer` tests | a project with one CPU-only effect keeps GPU session and routes only that frame to CPU |

---

## 9. Phase 5 — Verification and measurement

1. **Focused tests:** `cargo test -p ner-gpu`, `-p ner-preflight`, `-p ner-runtime`.
2. **Whole suite:** debug suite (correctness gate) + one release acceptance pass.
3. **Browser:** `pnpm --dir apps/editor-ui typecheck:browser`.
4. **Contract:** 46/46 export contract tests.
5. **Release build:** `cargo build --release` (the current binary is `target/debug`, unoptimised).
6. **Re-measure:** run the same 128 s / 640-feature export with `tools/export_event_driven.mjs`:
   - subscribe to `octavius://export-progress` / `octavius://export-done` before start
   - wait for the terminal event, never a timer
   - record job ID, `ok`, frames, bytes, SHA-256, measured fps, sampled backend counts
7. **Frame verification:** `tools/verify_full_catalog.mjs` — all 640 feature frames distinct and non-black.
8. **Cross-backend parity:** use the existing `gpu_readback` vs CPU reference capture at `renderer/src/pipeline.rs:1230` on a sample of frames from each family; assert agreement within the forensic tolerance.
9. **Report:** update `PRODUCTION_READINESS_EXPORT_FINAL.md` with before/after backend mix, fps, and any remaining CPU-only kinds.

---

## 10. Risk register

| Risk | Mitigation |
|---|---|
| Aliased shader produces different pixels than the CPU kernel | params-buffer parity test + forensic cross-backend capture before enabling |
| Param arm missing → zero uniforms | Phase 4 guard #2 |
| Registry drift → preflight disagrees with executor | Phase 4 guard #3 |
| Radius shaders stall the GPU | clamp radius; keep tap counts bounded; measure per-kind |
| Temporal/text effects silently dropped on GPU | pinned allow-list + per-frame CPU routing |
| Hybrid routing regresses frame correctness | full 640-frame verification + terminal event check |
| Debug-build numbers mistaken for release performance | label every number debug/release; never quote debug fps as final |

---

## 11. Execution order

```
Phase 1 (aliases + guard #2)
   -> Phase 2 (new shaders by family, params in same commit)
   -> Phase 4 (all guards, mutation-checked)
   -> Phase 3 (backend switch + per-frame routing)
   -> Phase 5 (tests + release build + re-measure + report)
```

Rationale: guards land **before** the backend switch, so the switch cannot be enabled on an unverified shader set. The release build is last so all correctness evidence is gathered on the same binary that is measured.

---

## 12. Decision log

| Question | Decision | Reason |
|---|---|---|
| Whitelist unsupported effects in preflight? | No | CPU has no kernel either; would move failure from Phase 0 to frame 0 |
| Force CPU for whole job? | Only when no hybrid path exists | One missing shader currently costs all frames; per-frame routing removes that |
| Write 76 bespoke shaders? | No — group by family, alias first | 16 aliases + ~9 family bodies cover most of the gap |
| GPU for temporal/text effects now? | No — pinned CPU-only list | Needs new texture/glyph infrastructure; defer with explicit justification |
| Optimise `median` on CPU instead? | Do both | Separable/parallel GPU path removes it; CPU fix still helps hybrid frames |
| Commit during this plan? | No | User has not requested a commit |
