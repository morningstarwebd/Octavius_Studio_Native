# 02 — Colour adoption: implementation details

Scope chosen by the user: **all mature parts, phased colour-first**. This
document covers the phases actually implemented. Remaining phases are in
[`04_REMAINING_WORK.md`](04_REMAINING_WORK.md).

No bridge, wrapper, subprocess or external adapter exists. Donor source was
copied into Octavius crates and compiled into the native engine. Licence check:
`filmcraft-main/LICENSE-MIT` and `LICENSE-APACHE` — dual MIT/Apache-2.0,
permissive. Provenance is recorded in
`rust/export/crates/color/ADOPTION.md`.

---

## Phase 1 — New `ner-color` crate

**Registration:** `rust/export/Cargo.toml` gained workspace member
`crates/color` and workspace dependency `ner-color = { path = "crates/color" }`.

### Donor → target file map

| FilmCraft source | Octavius target | Notes |
|---|---|---|
| `crates/color/src/lib.rs` | `crates/color/src/lib.rs` | Enums `Matrix`, `Transfer`, `Primaries`, `Range`, `ColorInfo`, `HdrMetadata`; sRGB/PQ/HLG transfer functions; YUV↔RGB; HSL; hex; cached transfer tables. |
| `crates/color/src/grade.rs` | `crates/color/src/grade.rs` | `GradeSpace::{Sdr, Pq, Hlg}` encode/decode, HDR-white normalisation, speculars above 1. |
| `crates/color/src/log.rs` | `crates/color/src/log.rs` | 8 camera log curves + published reference-value tests. |
| `crates/color/src/spaces.rs` | `src/spaces.rs` + `src/spaces_tests.rs` | 10 gamuts, 16 colour spaces, 3 working spaces, SMPTE RP 177 matrices. |
| `crates/color/src/transform.rs` | `src/transform.rs` + `src/transform_tests.rs` | `DecodeTable`, `InputTransform`, `OutputTransform`, BT.2390 EETF, gamut compression/desaturation. |
| `crates/color/src/lut.rs` | `src/lut/{mod,cube,threedl,tests}.rs` | `.cube`/`.3dl` parse/write, tetrahedral interpolation. Split across modules only. |

Files were split solely to satisfy the Octavius ≤400-line rule. Formulas,
constants, wire ids, labels, error messages and tests are unchanged. Largest
new file is 343 lines.

### Engineering posture preserved

The crate carries the donor's fail-closed lint:

```rust
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used,
    clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable))]
```

Rust `impl` blocks were distributed across the LUT submodules without changing
behaviour; private helpers remain visible to child modules.

### Test evidence

All 26 donor tests were ported verbatim. They cover: YUV round-trip, limited
range levels, sRGB/PQ/HLG round trips, HSL and hex round trips, ITU matrices,
BT.2087 gamut conversion, log-curve published code values, `.cube` (1D/3D/shaper)
and `.3dl` round trips, tetrahedral interpolation against a brute-force oracle,
BT.2390 properties, tone-map hue preservation and gamut compression.

---

## Phase 2 — Input LUTs: from state-only to real pixel transforms

### The gap being closed

Before this work, `basicCorrection.inputLut` was persisted and displayed in the
UI but no Rust code read it. Ten of twelve offered options were complete
no-ops natively. The donor has real log→Rec.709 transforms for eight curves.

### New authority: `crates/color/src/builtin.rs`

`INPUT_LUT_OPTIONS` is the single owner of the mapping from persisted wire
values to donor colour spaces. It contains 14 slots: the 12 legacy wire values
(so old projects still round-trip) plus two new donor-backed options
(`arri-logc4`, `apple-log`).

Active mappings:

| Wire value | Donor `ColorSpace` |
|---|---|
| `arri-logc` | `LogC3Awg3` |
| `arri-logc2-rec709` | `CLog2CinemaGamut` |
| `sony-slog` | `SLog3SGamut3Cine` |
| `canon-clog`, `canon-clog3` | `CLog3CinemaGamut` |
| `panasonic-vlog` | `VLogVGamut` |
| `dji-dlog` | `DLogDGamut` |
| `arri-logc4` | `LogC4Awg4` |
| `apple-log` | `AppleLog` |

**Fail-closed rule:** `sony-slog2`, `red-log`, `red-log3g` and `fuji-flog`
retain their old numeric slots but carry `None`, so
`input_lut_color_space(index)` returns `None` and the renderer does nothing.
No approximation of a different camera curve is performed. Unknown wire
values map to slot 0 (`none`, identity).

### Data flow (four hops, all native)

```
UI <select value="basicCorrection.inputLut">
  → effect.params["basicCorrection"]["inputLut"]  (string)
  → ner_evaluation::effect_eval::bridges.rs
        ner_color::builtin::input_lut_index(wire) → f64 slot "__lumetri_input_lut"
  → EffectParams::from_browser reads the numeric slot into
        EffectParams.lumetri_input_lut: f32
  → ner_renderer::lumetri::apply_lumetri_full
        ner_color::builtin::input_lut_color_space(index)
        → InputTransform::new(cs, Range::Limited, &ColorPipeline::REC709, None)
        → per pixel: t.convert(rgb) then linear_to_srgb → written bytes
```

`EffectParams` is `Copy`; the numeric index keeps it `Copy`. The owning wire
table lives in `ner-color`, so the mapping cannot drift between evaluation and
rendering.

### UI correction

To avoid offering options that do nothing, the Input LUT selector now lists
only donor-backed curves in all three places:

- `apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts`
- `apps/editor-ui/src/features/editor/panels/components/lumetri-color/basic-section.tsx`
- `rust/engine/crates/octavius-core/src/lumetri_registry.rs`
  (`LUMETRI_INPUT_LUT_OPTIONS_JSON`, option count 12 → 10)

The corresponding inventory test in `octavius-core/src/lumetri.rs` now asserts
the JSON option count against `LUMETRI_INPUT_LUT_OPTION_COUNT` instead of a
hard-coded 12, so the two cannot drift again.

### Single colour-science authority

`renderer/src/vendor/color.rs` now re-exports `srgb_to_linear`,
`linear_to_srgb` and `luma709` from `ner-color` instead of duplicating the
formulas.

---

## Phase 3 — Monotone-cubic tone curves

### The gap being closed

Octavius evaluated RGB tone curves with straight segments through ≤8 points.
The donor uses monotone cubic (Fritsch–Carlson) sampled into a 1,024-entry LUT,
which is smooth and cannot overshoot between control points.

### Implementation

- New `crates/color/src/curve.rs` ports `curve_lut`, periodic `hue_lut` and a
  `sample_lut` helper. Donor identity/monotonicity/periodicity test preserved.
- `renderer/src/lumetri.rs`:
  - `eval_rgb_curve` (piecewise-linear) was replaced by `rgb_curve_lut`, which
    anchors the Octavius flat point store at (0,0) and (1,1) and builds a
    1,024-entry monotone LUT once per frame.
  - Master and per-channel LUTs replace the old in-loop interpolation.
  - An empty LUT means the section is inactive and is exactly identity.

### Behavioural notes

- HSL curves and animation/easing curves were **not** changed.
- The WGSL Lumetri shader still uses its original piecewise-linear curve, so
  CPU/GPU parity for this specific change is not claimed (see §04).

---

## Tests added for this adoption

| Test | What it proves |
|---|---|
| `ner_color::builtin::tests::wire_values_have_stable_indices` | Persisted wire values keep stable slots. |
| `ner_color::builtin::tests::unsupported_and_unknown_values_fail_closed` | Legacy unsupported values carry no transform; unknown → identity. |
| `ner_color::builtin::tests::every_active_option_maps_to_a_real_donor_curve` | Every active option maps to a real log colour space. |
| `ner_color::curve::tests::identity_and_monotone` | Donor identity, monotonicity and hue periodicity parity. |
| `evaluation_test::effect_canonicalization::test_evaluate_effect_lumetri_input_lut_string_select_reaches_params` | Nested and legacy flat string selects reach `EffectParams`; unsupported legacy value has no transform. |
| `renderer::tests::input_lut_tests::input_lut_applies_a_real_log_to_rec709_transform` | S-Log3 mid-grey byte changes through the real pixel path; alpha untouched. |
| `renderer::tests::input_lut_tests::input_lut_fails_closed_for_unknown_and_unsupported_values` | Out-of-range and unsupported indices are identity. |
| `renderer::tests::curve_adoption_tests::rgb_curve_uses_monotone_cubic_lut` | Tone curve changes pixels; alpha untouched. |
| `renderer::tests::curve_adoption_tests::empty_curve_is_identity` | Inactive curve is exactly identity. |

## Phase 4 (started) — GPU curve parity

`gpu/src/executor/effects/shader.rs::lc_rgb_curve` now implements the same
Fritsch–Carlson tangent/hermite math as `ner_color::curve::curve_lut`, replacing
the old piecewise-linear WGSL function. No bind-group or `EffectParams` layout
changed — the curve points are already packed in the existing uniform.

A new golden test
(`integration-tests/tests/golden_parity_test.rs::golden_lumetri_rgb_curve_cpu_gpu_parity`)
renders the donor-style 3-point master curve on both backends and asserts the
project's 1 LSB mean / 7 LSB max tolerance. Measured result is **byte-exact**
(`mean=0.000, max=0`), and naga validation passes for every effect kind.

Note: the CPU samples a 1,024-entry LUT while the GPU evaluates the cubic
analytically; byte equality was nevertheless observed on the golden 128×128
frame. The tolerance assertion remains as the regression guard.

## Deliberately not adopted (documented, not stubbed)

- **DJI D-Log M**: the donor itself does not implement it (DJI publishes only
  conversion LUTs). No placeholder was added.
- Donor's GPU LUT path is 3D-only; 1D shapers stay CPU-side.
- Donor audio wiring defects listed in §01 §2.4 were not copied.
