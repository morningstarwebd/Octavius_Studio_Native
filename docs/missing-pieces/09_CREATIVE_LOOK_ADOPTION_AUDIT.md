# 09 — Creative Look adoption audit (discovery only)

**Status: DISCOVERY / ARCHITECTURE ASSESSMENT. No implementation was performed.**
This document follows the closed colour-foundation milestone
([`08_AUDIT_CLOSURE_VERIFICATION.md`](08_AUDIT_CLOSURE_VERIFICATION.md)). It does
not reopen that audit and does not modify it. Nothing here was committed.

All donor line numbers refer to `filmcraft-main/`; all Octavius line numbers to
this repository. Claims are from source inspection, not from prior reports.

---

## 1. Executive summary

FilmCraft has **two separate look systems**, neither of which is a LUT asset:

1. **Creative ▸ Look** — eight procedural colour grades plus "None", stored as
   an integer choice index and blended by an intensity scalar
   (`crates/render/src/effects.rs:1048-1076`, `:1086-1129`).
2. **Lumetri presets** — eighteen *parameter snapshots* in four folders, keyed
   by case-insensitive name, with thumbnails rendered from the real Lumetri
   pipeline (`crates/render/src/lumetri_presets.rs:19-26,54,72-157,220-256`).

Octavius already has the **parameter vocabulary** for both (creative look,
intensity, color space, tints, vibrance, faded film, curves, wheels) and an
**implemented, CPU/WGSL-parity-checked creative-adjustments stage**. What is
missing is the look *application* itself: no native code reads `creative.look`
or `creative.intensity`, the browser preview's `intensity` variable is computed
and then unused, and the native export therefore drops the look entirely. This
is a real preview/export divergence, not just a missing feature.

The donor's look math is small, original (MIT/Apache-2.0), CPU-only and
display-encoded. It is a good candidate for direct extraction into `ner-color`,
**but** three decisions must precede code: (a) the donor's eight look labels do
not match Octavius's ten look labels; (b) the donor applies the look before
wheels/curves while Octavius's established order puts curves first; (c) the
donor's intensity range is 0..200 and animatable while Octavius's UI is 0..100
and its value is currently dead. The preset system, by contrast, needs no new
colour math — it is data that can be expressed with existing `EffectParams`
fields.

Recommended shape: semantic string IDs as the wire contract, pure look math in
`ner-color`, byte-exact CPU/WGSL parity, presets as a generated data table with
an option-authority test — in seven small batches (§10).

---

## 2. Donor architecture

### 2.1 Procedural Creative Look

`crates/render/src/effects.rs:1048-1076` — `pub fn apply_look(look: u32, c: [f32;3]) -> [f32;3]`,
documented as "our own procedural grades (no third-party LUTs), applied on
display-encoded colour". Shared helpers at `:1050-1055`: Rec.709 luma
`l = 0.2126c₀ + 0.7152c₁ + 0.0722c₂`, `mix(a,b,k)`, and
`s_curve(v,k) = x + (x²(3−2x)−x)k, x = v.clamp(0,1)`.

| Index | Label (`crates/project/src/effect.rs:418-426`) | Transform (`effects.rs`) | Line |
|---:|---|---|---|
| 0 | None | identity (`_ => c`) | `:1074` |
| 1 | Teal & Orange | shadow `[0,.08,.1]`, high `[.1,.04,-.06]`, then `s_curve(·,0.35)` | `:1057-1063` |
| 2 | Warm Film | `[c₀*1.06+.02, c₁*1.0+.01, c₂*0.9]`, `mix(c,[l,l,l],.15)`, `v*.94+.04` | `:1064-1067` |
| 3 | Cool Blue | `[c₀*.9, c₁*.98, c₂*1.1+.02]`, `s_curve(·,0.2)` | `:1068` |
| 4 | Bleach Bypass | `mix(c,[l,l,l],.55)`, `s_curve(·,0.6)` | `:1069` |
| 5 | Faded Matte | `mix(c,[l,l,l],.25)`, `v*.84+.08` | `:1070` |
| 6 | Monochrome | `[l,l,l]`, `s_curve(·,0.3)` | `:1071` |
| 7 | Golden Hour | `[c₀*1.1+.03, c₁*1.02+.01, c₂*.82]`, `s_curve(·,0.15)` | `:1072` |
| 8 | Night | `[c₀*.75, c₁*.85, c₂*1.15]`, `v*.8` | `:1073` |

`apply_look` does **not** clamp; clamping happens only when a look is baked:
`Lut3d::from_fn(33, |c| apply_look(n,c).map(|v| v.clamp(0.0,1.0)))`
(`crates/render/src/luts.rs:76`).

Wire and parameter model (`crates/project/src/effect.rs`):
`creative_on` bool `:417`; `look` choice, default index 0, `animatable: false`
`:418-426`; `look_lut` text, empty default, non-animatable `:427`;
`look_intensity` float 100, min/max 0..200, **animatable** `:428`; helpers `b`,
`ch`, `txt`, `fs` at `:184-226`. Choice/bool keyframes do not interpolate
(`crates/project/src/keyframe.rs:268-270`).

### 2.2 Where the look is applied

`crates/render/src/effects.rs:597-697` (`lumetri`) runs basic correction and
the first creative pass in a `GradeSpace`. The advanced section
`lumetri_advanced` (`:1078-1180`) then:

- resolves an optional look LUT: `if creative_on { resolve(cx.project, text(e,"look_lut")) }` (`:1086`);
- uses the procedural look only when no LUT: `if creative_on && look_lut.is_none() { choice(e,"look") } else { 0 }` (`:1087`);
- computes `look_k = f(e,"look_intensity",cx)/100.0` (`:1088`);
- blends in display/grade space: `v = v + (lk - v) * look_k` (`:1123-1125` for LUT, `:1126-1129` for procedural).

Intensity 0 = identity, 100 = full look, 200 = extrapolation past the look.
`creative_on = false` disables both look and look LUT. After the look: colour
wheels (`:1130-1141`) → RGB/luma curves (`:1142-1153`) → HSL curves
(`:1154-1177`) → `gs.decode` (`:1178`).

`effects::apply` tries GPU ops first (`:97`) then CPU `lumetri` (`:102`), but
there is **no GPU implementation of Lumetri or the look** — targeted searches in
`crates/gpu/src/{fx.rs,fx.wgsl,composite.wgsl,lut.wgsl,mask.wgsl}` and
`crates/render/src/plan.rs` found none. `GpuLut` is published
(`crates/gpu/src/lib.rs:44`) but only used by its own test
(`crates/gpu/src/tests.rs:157-184`). Donor look is CPU-only.

UI: `crates/ui-egui/src/panels/lumetri.rs:92-121` — choices from the effect
definition (`:97-100`), look combo `:104`, `set(...,"look",json!(i))` `:110`,
LUT combo `:115` (built from `builtin`s whose id starts with `look-` at
`:289-295`), intensity slider `:116`. Engine commands `lumetri.presets`,
`.applyPreset`, `.presetThumbnails` at `crates/engine/src/color.rs:48-55`.

### 2.3 Lumetri presets

`crates/render/src/lumetri_presets.rs`:
`LumetriPreset { folder, name, description, params: Vec<(&str, ParamValue)> }`
(`:19-26`); `FOLDERS = ["Cinematic","Film Emulation","Monochrome","Technical"]`
(`:54`); `presets()` `:72-152`; `find(name)` is case-insensitive, name is the
only key (`:155-157`); `instance()` builds a real `lumetri` effect and
overwrites only the listed params (`:28-50`). `thumbnail()` renders the real
pipeline over a procedural `preview_image` (`:159-235`); `grid()` `:239-256`.

| Folder | Presets (name → changed params) | Lines |
|---|---|---|
| Cinematic | Teal Shadows, Warm Skin (`shadow_tint`, `highlight_tint`, `contrast=20`, `creative_sat=110`); Night Exterior (`temperature=-45`, `exposure=-0.9`, `contrast=15`, `creative_sat=70`, `shadow_tint`); Golden Dusk (`temperature=35`, `tint=8`, `highlights=-15`, `vibrance=20`, `highlight_tint`); Steel Blue (`temperature=-25`, `saturation=80`, `contrast=25`); Hard Sun (`contrast=45`, `shadows=-20`, `highlights=-25`, `vibrance=15`) | `:76-100` |
| Film Emulation | Faded Print (`faded_film=45`, `contrast=-10`, `creative_sat=85`); Silver Retention (`look=Choice(4)`, `look_intensity=80`); Cross Processed (`curve_red/green/blue`); Warm Negative (`look=Choice(2)`, `temperature=10`) | `:102-124` |
| Monochrome | Neutral Mono (`saturation=0`); Hard Mono (`saturation=0`, `contrast=60`, `blacks=-25`); Sepia Tone (`look=Choice(6)`, mid/highlight wheels); Cold Mono (`look=Choice(6)`, `wheel_midtones`) | `:126-139` |
| Technical | Lift Shadows; Protect Highlights; Half Saturation; Boost Vibrance; Legal Range Squeeze (`curve_luma=[[0,16/255],[1,235/255]]`) | `:141-150` |

Consumers: UI tree/grid (`crates/ui-egui/src/panels/effects.rs:189-205,209-289`)
and engine apply/thumbnails (`crates/engine/src/color.rs:344-404`).

### 2.4 Tests and fixtures found

- `lumetri_presets.rs:258-286` — `presets_are_valid_and_change_the_picture`:
  ≥16 presets, unique names, every param exists, each changes pixels by
  `> 0.004`, finite output, neutral mono, case-insensitive `find`.
- `luts.rs:143-160` — `builtins_generate_and_resolve` includes look-LUT ↔
  procedural parity (`:155-159`).
- `crates/golden/goldens/lumetri_presets_grid.png` via
  `crates/golden/tests/golden.rs:711-721`; related `lumetri_basic.png`,
  `lumetri_hdr_pq.png`.
- `crates/engine/src/color_tests.rs:73-77,198-227`;
  `crates/ui-egui/src/tests/color_ui.rs:294-326`.
- **No per-look golden image, no `apply_look` unit test, no GPU look test.**

---

## 3. Existing Octavius architecture

### 3.1 Colour foundation (already adopted, do not duplicate)

`rust/export/crates/color/src/lib.rs:19-36` exports `builtin`, `curve`, `grade`,
`log`, `lut`, `spaces`, `transform` plus `GradeSpace`, `ColorSpace`,
`Lut`/`Lut3d`, `InputTransform`/`OutputTransform`. Useful existing primitives:
`srgb_to_linear` / `linear_to_srgb` (`lib.rs:191,195`), `luma709` (`:262`),
`Lut3d::from_fn` (`lut/mod.rs:69`, `apply` at `:40,94,126`), and curve LUT
sampling (`curve.rs`). The compositor is linear-light premultiplied f32
(`lib.rs:10-12`). Input LUTs are CPU-routed by
`renderer/src/pipeline.rs::input_lut_requires_cpu` (closure evidence in doc 08).

### 3.2 Native evaluation bridge — the gap

`evaluation/src/effect_eval/params.rs:179-206` flattens
`creative.adjustments.{saturation,vibrance,fadedFilm,sharpen}`, the two tint
triplets and `tintBalance`. `evaluation/src/types/effects/from_browser.rs:117-131`
maps those into `EffectParams` fields defined at
`types/effects/params.rs:748-768` (`lumetri_creative_saturation`,
`lumetri_vibrance`, `lumetri_faded_film`, `lumetri_sharpen`, tints, balance).

A targeted search of all of `rust/export` for `creative.look`,
`creative.intensity`, `creative.colorSpace`, `creative.enabled` and `"look"`
returned **no matches**. Therefore native preview and export ignore the look
selection, intensity and colour-space choice completely. There is no
`lumetri_look` field in `EffectParams` and no GPU uniform slot for it; current
creative uniforms are `l_creative` (creativeSat, vibrance, fadedFilm, sharpen)
at `gpu/src/executor/effects/shader.rs:37`, `l_tint_a` `:38`, `l_tint_b` `:39`,
`l_vig_a[0] = tintBalance` `:40`.

### 3.3 CPU / WGSL creative adjustments (parity already proven)

- CPU: `renderer/src/lumetri.rs:584-628` — creative saturation, tint balance,
  shadow/highlight tints, vibrance, faded film; sharpen at `:499-508`.
- WGSL: `gpu/src/executor/effects/shader.rs:447-492` — identical formulas;
  sharpen at `:391-400`; documented order at `:292-295`.
- Golden coverage: `integration-tests/tests/golden_parity_test.rs:134-184`
  (global grading) and `:992-997` (per-clip creative block). Do not weaken
  these.

### 3.4 UI, options and interchange

- Model: `apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts:63-79`
  (`CreativeParams`), `:328-341` (`CREATIVE_LOOK_OPTIONS`, 11 entries),
  `:343-350` (`COLOR_SPACE_OPTIONS`).
- Panel: `panels/components/lumetri-color/creative-section.tsx:20-66` —
  hardcoded 11 look options and 5 colour spaces.
- Effect catalogue: `data/video-effects/categories/color.ts:267-277` — a
  **different, 9-entry** look list (missing `high-contrast` and `faded`);
  `:285-296` creative controls; `:488-534` CSS look mapping.
- Preview: `utils/video-effects-utils.ts:397-429` builds CSS filters;
  `color.ts:495` computes `const intMult = intensity / 100` but **never uses
  it**; `player/styles/part_02.ts:106` applies `filter: combinedFilters`.
  `lumetri-color` is listed as GPU-capable (`data/video-effects/constants.ts:35-60`)
  but the retired WebGL wrapper is no longer in this tree, so the CSS path is
  the surviving look implementation.
- Generated registry: `rust/engine/crates/octavius-core/src/lumetri_registry.rs:4,20,26`
  (11 looks, JSON option list). Generator:
  `rust/engine/tools/migration/extract-lumetri-inventory.cjs`.
- Interchange: `connector/src/types/snapshot.ts:78` stores
  `appliedEffects[].params` as `Record<string, unknown>`, so look values
  survive interchange as raw JSON; no typed creative look DTO exists.

---

## 4. Source-file mapping

| FilmCraft capability | Donor implementation | Octavius destination | Work required | Classification |
|---|---|---|---|---|
| 8 procedural look formulas + identity | `render/src/effects.rs:1048-1076` `apply_look`, `s_curve`, luma | new `rust/export/crates/color/src/look.rs` (pure math, no engine deps) | Port formulas verbatim; semantic ID lookup; clamp only at LUT bake; unit table | **Reusable with adaptation** (display-encoded → linear boundary is caller's job) |
| Look choice wire (`u32` index + label array) | `project/src/effect.rs:418-426`; `render/src/luts.rs:40-46` | `model.ts::CREATIVE_LOOK_OPTIONS`, generated `lumetri_registry.rs`, `EffectParams` | Replace bare index with stable string IDs; legacy mapping; authority test | **Reusable with adaptation** (avoid donor's label-index coupling) |
| `look_intensity` 0..200, animatable, blend `v+(lk-v)*k` | `project/src/effect.rs:428`; `render/src/effects.rs:1088,1123-1129` | `EffectParams` + GPU uniform + CPU/WGSL stage + UI | New native field, bridge clamp, uniform slots, blend in both backends; widen UI to 200 | **Not implemented** natively; dead in UI |
| `creative_on` gate | `project/src/effect.rs:417`; `render/src/effects.rs:1086-1087` | `creative.enabled` (already in model/UI) | Bridge the flag; disabled ⇒ look and LUT both identity | **Reusable with adaptation** |
| `look_lut` string (`""`,`lib:`,`builtin:`), precedence over procedural | `render/src/luts.rs:1-8,40-46,76`; `effects.rs:1086,1123-1125` | `ner-color::lut` + renderer | Requires asset/library/UI and id resolution; no Octavius path exists | **Blocked by dependency** (defer) |
| 18 preset snapshots in 4 folders | `render/src/lumetri_presets.rs:19-26,72-157` | generated native data table + effect-catalogue presets | Port data only; map onto existing `EffectParams` keys; no new colour math | **Reusable with adaptation** |
| Preset thumbnails / grid | `lumetri_presets.rs:159-256`; `golden/goldens/lumetri_presets_grid.png` | UI preset grid + golden fixture | Adapt preview source; deterministic render | **Reusable with adaptation** |
| Preset commands (`presets`, `applyPreset`, thumbnails) | `engine/src/color.rs:48-55,344-404` | native command + reducer/bridge | Adapt to Octavius command surface; apply before intrinsic effects | **Reusable with adaptation** |
| Preset validity test | `lumetri_presets.rs:258-286` | new Rust test | Port assertions (uniqueness, params exist, pixel delta) | **Reusable with adaptation** |
| Builtin look-LUT ↔ procedural parity | `render/src/luts.rs:143-160` | new Rust test | Only after `look_lut` dependency is resolved | **Blocked by dependency** |
| `GradeSpace` encode/decode around transforms | `render/src/effects.rs:627-633,1109-1122` | `ner-color::GradeSpace` (`color/src/lib.rs:35`) | None — already adopted | **Already implemented** |
| sRGB helpers, Rec.709 luma | used at `effects.rs:1050,1052` | `color/src/lib.rs:191,195,262` | None | **Already implemented** |
| 3D LUT generation from a function | `render/src/luts.rs:76` | `color/src/lut/mod.rs:69` `Lut3d::from_fn` | None | **Already implemented** |
| Curves in the advanced chain | `render/src/effects.rs:1079-1177` | `renderer/src/lumetri.rs` + WGSL `lc_rgb_curve`, 7-case golden | None; preserve and do not duplicate | **Already implemented** |
| Creative adjustments (sat/vibrance/faded/tints/sharpen) | `render/src/effects.rs:665-679` | `renderer/src/lumetri.rs:499-508,584-628`; `shader.rs:391-400,447-492`; golden parity | None; keep as regression baseline | **Already implemented** |
| GPU look stage | **absent in donor** | `gpu/src/executor/effects/shader.rs` | New WGSL implementation + parity oracle derived from adopted CPU math | **Not applicable** (donor) / required natively |
| CPU↔WGSL parity golden | absent in donor | `integration-tests/tests/golden_parity_test.rs` | New look-specific cases | **New work** |
| Licence / attribution | dual MIT/Apache-2.0, `filmcraft-main/ATTRIBUTION.md:105-106` | crate notices + `ADOPTION.md` | Vendor notices for new adopted files | **Required** |

---

## 5. Capability gap analysis

1. **Critical — preview/export divergence.** CSS preview applies the look
   (`color.ts:497-534` → `video-effects-utils.ts:397-429` →
   `player/styles/part_02.ts:106`); native export reads no look field at all.
2. **Critical — intensity is inert.** `color.ts:495` computes `intMult` and
   never uses it; no native field either. Selecting 50 % and 100 % currently
   produces identical pixels everywhere.
3. **High — option authority divergence.** 11 looks in
   `model.ts:329-341`, the panel and the generated registry, but only 9 in
   `color.ts:267-277`. This is the same class of defect as the closed Input-LUT
   stale-list finding; it must be fixed as part of adoption, not left for a
   later audit.
4. **High — semantic mismatch.** Donor labels (Teal & Orange, Warm Film, Cool
   Blue, Bleach Bypass, Faded Matte, Monochrome, Golden Hour, Night) are not
   Octavius labels (Cinematic, Vintage, B&W, Vibrant, Muted, Film, Warm, Cool,
   High Contrast, Faded). A blind numeric-index port would bind unrelated
   semantics. This is the F-07 lesson applied to looks.
5. **High — order of operations.** Donor: input LUT → basic → look → wheels →
   curves. Octavius: basic → RGB curves → hue/sat curves → creative sharpen →
   wheels → tonal → creative → HSL → vignette
   (`types/effects/params.rs:748-752`, `renderer/src/lumetri.rs:6`). Inserting
   the look at the donor point would change existing pixels and break parity;
   inserting it at the established creative point preserves Octavius authority
   but differs from the donor. Needs a recorded decision.
6. **Medium — `creative.colorSpace`** is UI-only; semantics (working space vs
   output transform) are undefined natively. `ner-color::ColorSpace` and
   `OutputTransform` exist, but no wire path uses this field.
7. **Medium — keyframes.** Donor `look` is non-animatable; `look_intensity` is
   animatable 0..200. Octavius marks intensity animatable in the catalogue but
   has no native keyframe path for it. This is a look-scope decision only — the
   keyframe-system track stays dropped.
8. **Medium — look LUT** has no Octavius asset/library/UI path (parser exists
   in `ner-color::lut`); explicitly defer.
9. **Low — donor has no GPU look and no per-look golden.** Octavius's stricter
   parity requirement means the CPU implementation becomes the oracle; this
   must be stated in the verification record.
10. **Low — generic interchange.** `appliedEffects[].params` is untyped JSON
    (`connector/src/types/snapshot.ts:78`); values survive but there is no
    schema-level guarantee or unsupported-feature reporting for looks.

---

## 6. Dependency analysis

**Reusable without porting:** `ner-color::{GradeSpace, ColorSpace, Lut3d,
srgb_to_linear, linear_to_srgb, luma709, curve}`; existing CPU/WGSL creative
stages and their golden tests; the generated-registry tool chain.

**Donor dependencies that must NOT be ported:** `filmcraft_project::{ParamValue,
EffectInstance, find_effect}`, `filmcraft_render::Image`/`FxCtx`, `filmcraft_geom::Vec2`,
`filmcraft_time::Tick`, `rayon` per-row mapping
(`lumetri_presets.rs:10-16`, `effects.rs:8-12`). Extract pure functions instead;
Octavius already has equivalent image/effect/frame infrastructure.

**New work required:** semantic look ID authority shared by TS and Rust; two new
`EffectParams` fields (look ID + intensity) and a GPU uniform slot; CPU and WGSL
look stages; preset data table plus generated Rust mirror; a native command to
apply a preset by name; option-authority and parity tests.

**Blocked:** `look_lut` (`lib:`/`builtin:` resolution and user LUT import) — no
Octavius UI or asset ownership decision; must remain explicitly deferred.

**Licensing:** donor is dual MIT/Apache-2.0 with an attribution entry
(`filmcraft-main/ATTRIBUTION.md:105-106`): both the procedural looks and the
preset parameter sets/preview picture are recorded as contributor-original work,
not LUT files or Adobe-derived assets. FilmCraft's own `AGENTS.md` §1 forbids
Adobe artwork and requires attribution sidecars for assets; this adoption ports
code and parameter data only (no donor images), so the equivalent Octavius
record is the crate's LICENSE/NOTICE files plus an `ADOPTION.md` donor→target
map, as done for `crates/color`.

---

## 7. Proposed implementation architecture (not implemented)

1. **Pure math module.** `rust/export/crates/color/src/look.rs`:
   `pub enum CreativeLookId` / `pub fn apply_look(id, rgb: [f32;3]) -> [f32;3]`
   with the donor formulas verbatim, `luma709`, `s_curve` and the documented
   "display-encoded input" contract. Unknown ID → identity. No clamping inside
   the math; callers clamp only when baking a LUT. Keep ≤400 lines.
2. **Wire contract.** `creative.look` stays a string, but its authority becomes
   semantic IDs (e.g. `teal-orange`, `warm-film`, `monochrome`). Map legacy
   Octavius labels to the closest semantic look explicitly; never expose the
   internal index. Generate the Rust option list from the TS authority with the
   existing inventory generator; add a cross-UI test like
   `apps/editor-ui/tests/input-lut-option-authority.test.ts`.
3. **Param bridge.** Add `lumetri_creative_look` and
   `lumetri_creative_look_intensity` to `EffectParams` (defaults identity /
   100), parse `creative.look` + `creative.intensity` in
   `effect_eval/params.rs`, clamp intensity to 0..200 with a safe default for
   non-finite/unknown values, and honour `creative.enabled`.
4. **Color boundary.** Convert between the linear-light compositor and the
   display-encoded look domain with the already-adopted `GradeSpace`/
   `linear_to_srgb`/`srgb_to_linear` helpers — do not add a second colour
   management implementation.
5. **CPU stage.** Apply the look in `renderer/src/lumetri.rs` at the established
   creative position (recommendation: immediately before the existing
   creative saturation/tints block at `:584`, to preserve current pixels and
   parity), with blend `v + (lk - v) * (intensity/100)`. Record the deliberate
   divergence from donor order in a decision note.
6. **WGSL stage.** Mirror the same function and position in
   `gpu/src/executor/effects/shader.rs`; extend the uniform layout for look ID
   and intensity without disturbing existing slots. Both backends use one
   shared formula table.
7. **Presets.** Data-only table generated from a TS authority into a Rust
   constant; presets are names in four folders applying existing `EffectParams`
   keys. Apply by name via the existing command/reducer path. No preset
   introduces new colour math.
8. **UI.** Single option authority for all four look lists (model, panel,
   effect rack, generated Rust); actually apply `intensity` in the preview
   path; decide the 0..200 range before changing controls.
9. **Attribution.** Add donor notices and an `ADOPTION.md` map for the new
   files.

---

## 8. Test and verification plan

| Proof | Required test |
|---|---|
| Correct look application | Table test over all 8 donor looks + identity on known RGB triples, asserting exact donor formulas (including `s_curve`, luma weights, no internal clamp). |
| Parameter correctness | Semantic ID → expected formula; unknown/unset ID → identity; `creative.enabled=false` → identity for both look and look LUT. |
| Intensity / blending | 0 = identity, 100 = exact look, 200 = documented extrapolation; non-finite and out-of-range values clamp/fail closed; legacy string values unaffected. |
| CPU/GPU parity | Extend `golden_parity_test.rs` with look cases on solid grey, saturated and near-black/white frames at several intensities; same 1 LSB mean / 7 LSB max policy; include both linear and HDR grade spaces where applicable. |
| No regression | All current gates stay green: ner-color 30, ner-gpu 17+48, evaluation 85, renderer 451, golden parity 9, input-LUT E2E 1, export smoke 1, TS typecheck + option-authority 1. |
| Look option authority | Cross-check model/panel/effect-rack/generated Rust lists; assert the two currently missing effect-rack entries are restored; legacy values remain visible. |
| Presets | ≥18 unique names, four folders, every param exists, each preset changes pixels above the donor threshold, case-insensitive `find`, deterministic thumbnails; golden grid optional. |
| Native export integration | Real snapshot with look + intensity + curves → canonical export job → decode frame → compare preview and export on both backends; assert the look survives save/reload and interchange JSON. |
| Licensing | NOTICE/LICENSE files present and donor→target map updated. |

Not claimable without running: GUI-level browser E2E (browse binary absent),
mutation testing (inconclusive), full `octavius-core` green (two unrelated
failures remain visible), and any `look_lut` behaviour.

---

## 9. Risks and unresolved decisions

1. **Label set** — donor 8 looks vs Octavius 10 looks. Decision: adopt donor
   semantics with a documented legacy alias table, or keep Octavius labels and
   adapt formulas to them. Must be made before any code.
2. **Wire format** — string semantic IDs are recommended; numeric indices risk
   repeating F-07's slot-order problem. Legacy persisted values must remain
   readable.
3. **Order of operations** — donor look-before-curves vs Octavius
   curves-before-creative. Recommended: preserve Octavius order, record the
   divergence. Changing existing pixels requires explicit approval.
4. **Intensity** — donor 0..200 animatable vs Octavius dead 0..100. Decide
   range and animation semantics for this look scope only; keyframe-system work
   stays dropped.
5. **`creative.colorSpace`** — metadata vs actual output transform. No native
   consumer exists; do not invent one silently.
6. **`look_lut`** — blocked on asset/UI ownership; keep deferred and report
   explicitly as unsupported rather than silently ignoring it.
7. **Colour domain** — donor looks are display-encoded; Octavius compositor is
   linear premultiplied. A wrong boundary produces plausible but wrong pixels;
   both backends must share one conversion helper.
8. **No donor GPU oracle** — parity must be defined against the adopted CPU
   math, and that fact recorded.
9. **Option-list drift** — already present (9 vs 11); fix in the first batch.
10. **Licensing** — new donor-derived files need notices and attribution.
11. **Out of scope / preserved** — caption-template and keyframe D-001 test
    failures in `octavius-core` are unrelated and remain visible; no work on
    Scopes, Audio, Interchange or MOGRT was performed.

---

## 10. Recommended implementation sequence

No batch begins until the current discovery report is reviewed and the three
decisions in §9 items 1–3 are settled.

| Batch | Content | Exit evidence |
|---|---|---|
| **B1 — Decisions & authority** | Freeze label mapping, wire IDs, insertion order, intensity range; unify the 9/11 option lists. | Recorded decision note + cross-UI option-authority test passing. No pixel changes. |
| **B2 — Pure look math** | `ner-color/src/look.rs` with 8 looks + identity, donor-exact formulas, licence notices. | Unit table + all `ner-color` tests green. |
| **B3 — Wire & params** | New `EffectParams` fields, bridge parsing, `creative.enabled`, clamping, GPU uniform slots (look remains inactive in pixels). | Bridge/fail-closed tests; evaluation golden unchanged. |
| **B4 — CPU + WGSL application** | Look stage in both backends at the agreed position; parity goldens. | Byte-exact CPU↔WGSL look cases + existing 9 parity cases green. |
| **B5 — UI alignment** | Apply intensity in preview, single authority for all look selects, legacy values visible. | TS typecheck, option-authority test, browser preview evidence if available. |
| **B6 — Presets** | Generated native preset table, apply-by-name command, validity/thumbnail tests. | ≥18 unique presets, pixel-delta test, golden grid. |
| **B7 — Native export & closure** | Real-project export with look + curve, preview/export frame comparison, save/reload, independent re-audit. | Evidence document following doc 08's format; no regression gates red. |

**Deferred / separate:** `look_lut` and user `.cube`/`.3dl` UI (dependency
blocked); MOGRT (no donor); Scopes, Audio, Interchange (later workstreams).

**Discovery verdict:** the donor implementations are small and reusable, but
creative-look adoption is **not** a copy-and-compile task. The blocking work is
semantic (labels, wire IDs, insertion order) and parity (new WGSL stage with no
donor GPU oracle); the 18 presets are data-only and comparatively low risk. No
implementation was performed, so no completion claim is made.
