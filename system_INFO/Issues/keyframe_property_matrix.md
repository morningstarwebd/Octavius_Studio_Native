# Keyframe Property Capability Matrix

Master acceptance matrix for the canonical keyframe system
(see `Issues/keyframe_system_implementation.md` §41–42 + review additions).
Status legend: **Done** = shipped & tested · **Partial** = some backends ·
**Fix** = broken wiring repaired · **Next** = next phase · **—** = n/a.

## Built-in clip properties

| Property | Type | Preview | Browser export | Native export | Graph UI | Status |
|---|---|---|---|---|---|---|
| Position X/Y | number | ✅ | ✅ | ✅ | ✅ | Done |
| Scale (+X/Y) | number | ✅ | ✅ | ✅ | ✅ | Done |
| Rotation | number | ✅ | ✅ | ✅ | ✅ | Done |
| Anchor X/Y | number | ✅ | ✅ | ✅ | ✅ | Done |
| Opacity | number | ✅ | ✅ | ✅ | ✅ | Done |
| Crop L/R/T/B | number | ❌ → Next | ✅ | ✅ | Next | Partial |
| Volume | number | ❌ → Next | ✅ (WebAudio automation) | ⚠️ static only | Next | Partial |
| Time remap (speed) | number | ✅ (LUT seek) | deferred passthrough | ✅ (integration) | Next | Done |

## Effect parameters (generic `effect.{effectId}.{param}` system)

All effects below route through: registry-derived definitions → generic
stopwatch (`effect-keyframe-control.tsx`) → RAF sampler → effect-param
override map → `gpuEffects` merge → GPU/CSS renderers → snapshot
canonicalization (`effect.*` prefix passthrough) → native `effect_eval.rs`.

| Effect family | Params animated | Preview | Export | Native | Status |
|---|---|---|---|---|---|
| Gaussian Blur | bluriness (+dimensions/repeatEdgePixels as discrete) | ✅ GPU | ✅ | ✅ | Fix→Done |
| Camera Blur | blurPercent | ✅ GPU | ✅ | ✅ | Fix→Done |
| Directional Blur | angle, blurLength | ✅ GPU | ✅ | ✅ | Fix→Done |
| Reduce Interlace Flicker | softness | ✅ GPU | ✅ | ✅ | Fix→Done |
| Unsharp Mask | amount, radius, threshold | ✅ GPU | ✅ | ✅ | Fix→Done |
| Tint | mapBlack/mapWhite/tintAmount | ✅ GPU | ✅ | ✅ | Fix→Done |
| Extract | blackInput, whiteInput, softness, invert(discrete) | ✅ GPU | ✅ | ✅ | Fix→Done |
| Sharpen | sharpenAmount | ✅ GPU | ✅ | ✅ | Done |
| Brightness / Contrast / Saturation (adjustment layer values) | value | ✅ (transform-adjacent path) | ✅ | ✅ | Done |
| Levels | 5 params | Next (CSS-only preview) | ✅ | ✅ | Next |
| ProcAmp | brightness/contrast/saturation/hue | Next | ✅ | ✅ | Next |
| Lighting Effects | intensity, ambient, type(discrete), color | Next | ✅ | ✅ | Next |
| ASC CDL | slope/offset/power RGB, saturation | Next | ✅ | ✅ | Next |
| Color Balance | 9-way + preserveLuminosity(discrete), viewMode(enum) | Next | ✅ | ✅ | Next |
| Video Limiter | maxLuma, minLuma | Next | ✅ | ✅ | Next |
| Invert | invertAmount | Next | ✅ | ✅ | Next |
| Posterize / Sepia / Glow | levels / amount / amount+radius | Next | ✅ | ✅ | Next |
| Distort (lens/magnify/mirror/offset/spherize/turbulent/twirl/wave) | per catalogue | ❌ (no native renderer) | warn-preserve | ❌ recognized, unsupported | Blocked on renderers |
| Film Impact (`fi-*`, 17 fx) | excluded by spec §15 | — | — | — | Excluded |

## Lumetri Color (`cc-lumetri`)

| Module | Params | Value domain | Preview | Native | Status |
|---|---|---|---|---|---|
| Basic Correction | temperature, tint, saturation, exposure, contrast, highlights, shadows, whites, blacks | number | partial (GPU uniforms exist) | flat 7-tuple only | Next |
| Basic Correction | inputLut | enum (discrete) | — | ❌ | Next |
| Creative | look (enum), intensity, fadedFilm, sharpen, vibrance, saturation, tintBalance | number/discrete | partial | ❌ nested gap | Complex |
| Curves | RGB ×4 + HueSat ×5 | curve (structured track) | — | ❌ | Complex |
| Color Wheels | shadows/midtones/highlights r,g,b + amounts | vector/color | wheels UI exists | ❌ nested gap | Complex |
| HSL Secondary | ranges, refine, correction group | structured | — | ❌ | Complex |
| Vignette | amount, midpoint, roundness, feather, invert(bool) | number+bool | ✅ uniforms | ❌ nested gap | Next |

**Native parity blocker:** `from_browser("lumetri-color")` flattens to
`lumetri:[f32;7]`. Nested modules must be flattened upstream or the protocol
extended before Lumetri keyframing can claim export parity.

## Masks / Transitions

| Area | Status |
|---|---|
| Mask feather/opacity/expansion/invert keyframes | Next (MaskSection params already flow through generic UPDATE_EFFECT) |
| Mask transform (position/scale/rotation) | Next |
| Mask path animation (vertex correspondence) | Complex — requires PathTrack model |

## System capabilities

| Capability | Status |
|---|---|
| Canonical clip-local timestamps (`getClipLocalTimeMs`) | Done — Date.now() eliminated from all stopwatch paths |
| Generic property paths (`effect.{id}.{param}`, nested dotted params) | Done |
| Property registry derived from `EffectControl.animatable` | Done (+ completeness tests) |
| Typed values: number / color / boolean-hold / enum-hold | Done (+ evaluator tests) |
| Per-segment interpolation (outgoing wins) | Done (+ tests) |
| Bezier handles preserved editor→snapshot→protocol(Rust serde) | Done |
| **Editable** bezier handles (graph editor drag → evaluator semantics) | Done (+ tests) |
| Deterministic duplicate-timestamp rule (last wins) | Done |
| Disable-animation policy (tracks removed; static value untouched) | Done, documented |
| Split: partition + right-half timeshift | Done (reducer + tests) |
| Clone (both paths): full deep copy with fresh ids | Done (reducer + tests) |
| Trim/move: clip-local times preserved | Done (tests) |
| Save→reload round-trip incl. handles | Done (tests) |
| Undo batching: drag = one history entry | Done (+ reducer test) |
| Store-of-truth hydration on load/undo | Done (engine subscription) |
| Sampling performance: sorted-check + binary search, no per-frame sort | Done |
| Effect-param PREVIEW integration — GPU kinds | Done (RAF → ref map → gpuEffects) |
| Effect-param PREVIEW integration — CSS-only kinds | Done (identity-preserving merge into filter path) |
| **Dynamic Keyframe Panel** (data-driven discovery, effect grouping, auto lanes) | Done (+ discovery tests) |
| Unified keyframe selection model (`KeyframeRef`, multi-select-ready) | Done |
| Lane double-click keyframe creation at canonical time | Done |
| Click-◆ selects AND seeks (panel ↔ controls ↔ graph sync) | Done |
| Copy/paste/duplicate (domain-compat, handles preserved) | Done (+ 12 tests) |
| Snapping (sibling keyframes → frame grid) in lane drags | Done |
| Multi-select drag | Next (selection model ready) |
| Curve tracks (Lumetri curves), Path tracks (masks) | Complex |
| Velocity graph / motion-path overlay | Next |
| Cross-system parity harness (JS vs Rust golden values) | Partial (golden harness exists for renders) |

## Regression gates used in this phase

- `npm test`: 694 tests, 693 pass, 0 fail (was 286 pass before this work)
- `tsc --noEmit`: 708 pre-existing repo errors → 708 after (7 fixed, 0 added)
- Rust: `cargo test -p ner-snapshot -p ner-preflight -p ner-evaluation --lib`: all green
