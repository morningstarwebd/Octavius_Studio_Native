# Snapshot Audit: Coordinate System, Effect Params, Transition Metadata

## 1. Coordinate System

**Finding (SUPERSEDED):** This section previously claimed `Transform.x/y` is
the clip **center position**. That was an early CPU-only-renderer observation
and does **not** match the current snapshot adapter, the GPU transform shader,
or the browser.

**Current contract:** `Transform.x/y` is the **canvas-absolute anchor point
position**; the box top-left derives as `x - box_width*anchorX`,
`y - box_height*anchorY`, and scale applies about the anchor. See
[`TRANSFORM_CONTRACT.md`](./TRANSFORM_CONTRACT.md) — the single source of
truth. (Note: the evaluator historically ignored the transform for
text/caption entirely; that violation is being closed.)

**Action:** Point all coordinate reasoning at `TRANSFORM_CONTRACT.md`. The
`Transform` node in RenderGraph carries the canonical `x/y/anchor/scale`; text
`bounds`/word positions are final canvas-absolute values from the evaluator.

---

## 2. Effect Parameter Naming

**Finding:** Effect parameter names from the browser editor are normalized once into a canonical factor-space struct (`EffectParams`, identity = 1.0) after keyframe resolution:

Snapshot: `Effect.params: HashMap<String, serde_json::Value>`
→ keyframe sampling in `effect_eval.rs`
→ `EffectParams::from_browser(kind, &params)` normalizes browser units → factor space
→ consumed identically by CPU (`renderer/src/lib.rs` `apply_effects`) and GPU (`executor.rs` `build_effect_params`)

**Known browser parameter names (from video-effects.ts) and normalization:**

| Effect Kind | Browser keys | `from_browser` normalization |
|-------------|-------------|------------------------------|
| brightness | `brightness` (0..200, 100=identity) | `/100` |
| contrast | `contrast` (0..200, 100=identity) | `/100` |
| saturation | `saturation` (0..200, 100=identity) | `/100` |
| hue-rotate | `hueRotate`/`hue` (degrees) | degrees kept |
| sepia | `amount` (0..100) | `/100` |
| grayscale | `grayscale` (0..1) | as-is |
| invert | `invertAmount` (0..100) | `/100` |
| blur/gaussian-blur | `bluriness`/`radius` (px) | px kept |
| sharpen | `sharpenAmount` (0..100) | `/100` |
| tint | `colorR/colorG/colorB` (0..255), `tintAmount` (0..100) | `/255`, `/100` |
| color-balance | `shadowRed/Green/Blue`, `midtoneRed/Green/Blue`, `highlightRed/Green/Blue` | as-is |
| extract | `blackInput`, `whiteInput`, `softness`, `invert` | black/white as 0..255, softness `/200` |
| lumetri-color | `exposure`, `contrast`, `highlights`, `shadows`, `whites`, `blacks`, `saturation` | as-is |
| asc-cdl | `slopeR/G/B`, `offsetR/G/B`, `powerR/G/B`, `saturation` | as-is |

Note: `saturate` is a legacy kind used only by old browser render paths (`canvas-renderer.ts`, `render-instruction-builder.ts`); modern defs use kind `saturation`. Tint hex `mapBlack`/`mapWhite` is converted to numeric `colorR/G/B` in the browser GPU path (`gpu-video-wrapper.tsx`), so snapshots never carry hex.

**Verdict:** Normalization is centralized in `EffectParams::from_browser`. CPU and GPU renderers consume the same canonical struct — no per-backend key mapping.

**Action:** Any new effect must add a `from_browser` arm and matching CPU/GPU readers; the WGSL shaders read canonical slots (`p0..p11`) produced by `build_effect_params`.

**Color-space contract for effects:** CPU effects and GPU effect shaders both operate in byte space (matching the browser preview). GPU shaders recover stored bytes via `linear_to_srgb(textureSample(...))` and pre-decode the result with `srgb_to_linear(...)` before the sRGB store. Transitions/blends remain linear-space per their documented contracts.

---

## 3. Transition Metadata

**Finding:** Transitions carry `kind` (string identifier), `duration_ms`, `alignment` (start/end/center), `easing`, and arbitrary `params`. The evaluation engine handles dissolve-style transitions via opacity. Non-dissolve transitions are recognized but have no visual logic.

**Verification:**
- `ExportTransition.kind` → `Transition.kind`: Direct pass-through (project_state.rs:190-198)
- `ExportTransition.params` → `Transition.params`: Direct pass-through
- `ExportTransition.alignment` → `Transition.alignment`: Direct pass-through
- `ExportTransition.easing` → `Transition.easing`: Direct pass-through

**Known transition kinds used by the browser** (from transition-shaders.ts analysis):
- Dissolve family: `fade`, `cross-dissolve`, `additive-dissolve`, `non-additive-dissolve`, `film-dissolve`, `dip-to-black`, `dip-to-white`, `morph-cut`
- Wipe family: `wipe`, `band-wipe`, `barn-doors`, `checker-wipe`, `checkerboard`, `clockWipe`, `inset`, `paint-splatter`, `pinwheel`, `radial-wipe`, `random-blocks`, `random-wipe`, `spiral-boxes`, `venetian-blinds`, `wedge-wipe`, `zig-zag-blocks`
- Slide/push: `slide`, `push`, `center-split`, `whip`, `band-slide`
- Iris: `iris-round`, `iris-box`, `iris-diamond`, `iris-cross`
- Zoom: `cross-zoom`
- Page: `page-peel`, `page-turn`
- FI transitions: ~60 variants

**Verdict:** Transition kinds are preserved. Non-dissolve transitions are recognized but unevaluated at the GPU level. This is acceptable for Phase C (narrow slice only supports dissolve).

**Action:** TransitionNode in RenderGraph carries `kind` + `params` for future non-dissolve shader ports.

---

## 4. Missing: Color Space Metadata

**Finding:** The snapshot has NO color space metadata. No `color_space`, `transfer`, `primaries`, `range`, or `matrix_coefficients` fields exist.

**Implication:** The renderer assumes sRGB/Rec.709 for everything. This is correct for most SDR content but must be explicitly documented.

**Action:**
- Added `color_space: Option<String>` should be added to ExportSnapshot (default None = Unspecified)
- Resolution: probe source container metadata at decode time via FFmpeg
- Working pipeline: linear sRGB for all effect/compositing math
- Output: sRGB for encoder

---

## 5. Missing: Source Timebase/VFR

**Finding:** `ExportClip` has `source_fps: Option<f64>` and `source_duration: Option<f64>`. These survive to `Clip.source_fps` and `Clip.source_duration`.

**Verdict:** CFR path is well-supported. VFR is not explicitly handled but the PTS field in `VideoFrame.pts_ms` provides the raw data.

**Action:** For CFR: `source_frame = (local_time_ms * source_fps / 1000).round() as u64` is valid.
For VFR: use PTS-based selection when `source_fps` is None or source is flagged as VFR.

---

## 6. Alpha/Compositing Contract

**Finding:** The existing renderer uses straight alpha throughout. The additive-dissolve path converts to/from linear sRGB.

**Contract for GPU path:** Use premultiplied alpha in the working pipeline to avoid dark halos around transformed/blended content. Convert at boundaries (upload: straight→premultiplied, readback: premultiplied→straight).
