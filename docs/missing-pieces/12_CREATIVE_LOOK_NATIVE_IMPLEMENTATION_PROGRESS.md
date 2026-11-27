# 12 — Creative Look Batch 2 implementation progress

**Status: BATCH 2 EXIT CRITERIA MET. Stopped here for review; Batch 3 is not authorized.**
Phase A audit: [`11_CREATIVE_LOOK_NATIVE_EQUIVALENCE_AUDIT.md`](11_CREATIVE_LOOK_NATIVE_EQUIVALENCE_AUDIT.md).
Batch 1 authority: [`10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md`](10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md).
No commits or pushes. No donor code, donor dependency, preset, keyframe,
input-LUT or output-transform change was introduced.

---

## 1. Five-look implementation inventory

| Semantic id | CSS definition audited | Native implementation | CPU | WGSL | Intensity contract |
|---|---|---|---|---|---|
| `cinematic` | `contrast(1.15) saturate(0.85) sepia(0.12)` | `ner_color::look::full` code 1 | `color/src/look.rs` → `renderer/src/lumetri.rs` (after hue/sat curves) | `lc_look_full` / `lc_apply_look` in `gpu/.../shader.rs` | 0 identity, 50 half, 100 full |
| `vintage` | `sepia(0.5) contrast(0.9) saturate(0.8) brightness(1.05)` | code 2 | same | same | same |
| `vibrant` | `saturate(1.5) contrast(1.15)` | code 3 | same | same | same |
| `muted` | `saturate(0.6) contrast(1.1)` | code 4 | same | same | same |
| `high-contrast` | `contrast(1.4) brightness(1.1)` | code 5 | same | same | same |

The pure math lives in `rust/export/crates/color/src/look.rs` (Octavius-owned,
no FilmCraft code). It implements the CSS component functions on display-encoded
RGB with a clamp after each operation, then blends with
`c + (look(c) - c) * (intensity / 100)`. Non-finite or unknown inputs fail
closed to identity. `code()` maps the semantic ID from the Batch 1 authority to
an *internal* shader selector; the selector is not persisted, exposed in UI, or
used as an identity.

Pipeline position: **Basic → Curves → Creative Look → remaining creative**.
CPU at `renderer/src/lumetri.rs` after the hue/sat curve block and before
creative sharpen; WGSL at `shader.rs` after the same block and before creative
sharpen. No existing section order was changed.

---

## 2. CSS-to-native equivalence decisions

- Operations compose in the exact CSS order, using CSS Rec.709 matrix
  constants, on the same display-encoded values the renderer already uses at
  that stage. No second colour-management path was added.
- Intensity is a **display-domain output blend**, not matrix interpolation and
  not an assumption that RGB interpolation is universally correct; the blend
  is explicitly defined and unit-tested at 0, 50 and 100.
- `muted` stays a desaturation + contrast look; no lift/compress was borrowed
  from `faded`. `high-contrast` clipping at 1.0 is retained as expected CSS
  behaviour and documented.
- The five CSS strings were removed from both the effect rack's `buildFilter`
  (`categories/color.ts`) and the unused `processLumetriColor` mirror
  (`video-effects-utils.ts`). A source search found no remaining CSS literals
  for these five looks.
- The old CSS mirror computed `intMult` and never used it. There was therefore
  no prior visual intensity behaviour to preserve; the native 0–100 semantics
  are new and verified by tests.

---

## 3. Rust / WGSL references

- Math and semantic mapping: `rust/export/crates/color/src/look.rs` (`code`,
  `apply_code`, `apply`, `IMPLEMENTED_IDS`, private CSS component functions).
- Params: `EffectParams.lumetri_creative_look` (u8 internal selector) and
  `lumetri_creative_look_intensity` (f32, 0–100) in
  `evaluation/src/types/effects/params.rs`; defaults in `defaults.rs`; bridge
  resolution in `effect_eval/bridges.rs` (nested `creative.look` /
  `creative.intensity` / `creative.enabled`, with legacy flat fallbacks) and
  `types/effects/from_browser.rs`.
- CPU stage: `renderer/src/lumetri.rs` (after hue/sat curves).
- WGSL stage: `gpu/src/executor/effects/shader.rs` helpers `lc_clamp3`,
  `lc_brightness`, `lc_contrast`, `lc_mat3`, `lc_saturate`, `lc_sepia`,
  `lc_look_full`, `lc_apply_look`; invoked from the lumetri fragment body.
- Uniforms: `gpu/src/executor/effects/params.rs` writes selector and intensity
  into `l_hsl_d.z` / `l_hsl_d.w` (float slots 70/71, previously padding). The
  uniform struct did not grow.

---

## 4. Preview / export integration changes

Phase A established that the Program Monitor paints Rust-rendered RGBA
(`native-preview-surface.tsx:88-91`, `webgpu-preview-canvas.tsx:6-13`) and that
export calls the same `RenderPipeline` (`runtime/src/job.rs:1033,1056`). The
CSS filter chain had no live consumer. Changes were therefore limited to the
native path; no export engine file was modified.

Verification is behavioural, not just shared-ID reasoning:

- `creative_look_export_matches_preview_and_changes_pixels` (`runtime/src/baseline_recovery_tests.rs`):
  renders disabled / none / active looks through the preview renderer, asserts
  disabled == none and active != none, then runs the normal export job, decodes
  frame 0 with ffmpeg and compares it to the preview frame.
  Observed: **110966-byte mp4**, mean preview/export difference **1.971**.
- Existing input-LUT export smoke and legacy E2E still pass, so LUT behaviour
  is unchanged.
- Source search confirmed no CSS filter remains responsible for the five looks.

---

## 5. CPU/GPU parity results

`golden_creative_look_cpu_gpu_parity` in
`integration-tests/tests/golden_parity_test.rs` adds **41 cases** at 128×128:

- 5 looks × intensities 0 / 50 / 100 on neutral grey;
- 5 looks × full strength on saturated red, shadow `#1a1a1a`, midtone
  `#666666`, highlight `#e6e6e6`, skin `#c68642`;
- a `none` baseline and a disabled-look identity check on both backends.

Tolerance: **mean ≤ 1 LSB and max ≤ 7 LSB**, identical to the existing curve
gate; it was not loosened. Observed maximum across all look cases was **1 LSB**
(most cases 0). The tolerance accounts only for f32 math versus texture
quantization. Unit tests in `ner-color` additionally assert exact CSS-formula
values, midpoint blending, identity/unknown fail-closed, finiteness and 0..1
bounds.

A first version of this gate used the full Phase B effect stack at 32×32 and
diverged by mean 2.939 / max 35. Investigation showed the divergence came from
the stacked 2-texel sharpen stage and resolution mismatch, not the look (the
existing full-stack gate uses a minimal effect object at 128×128). The harness
was corrected to a minimal curve + look snapshot at 128×128; no tolerance or
expected output was changed.

`ner-gpu::every_effect_kind_generates_valid_wgsl` passes, so the new WGSL
helpers parse and validate.

---

## 6. Regression test results

All Rust commands used `-j 1`; full console output in
`verify/batch2_regression.log`.

| Command | Result |
|---|---|
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-color -j 1` | 35 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu -j 1` | 17 + 48 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu every_effect_kind_generates_valid_wgsl -j 1` | 1 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation --test evaluation_test -j 1` | 86 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib -j 1` | 451 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test golden_parity_test -j 1` | 10 passed (41 look cases inside the new test), EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test input_lut_e2e_test -j 1` | 1 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime color_lut_and_curve_export_matches_preview_and_forces_cpu -j 1` | 1 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime creative_look_export_matches_preview_and_changes_pixels -j 1` | 1 passed, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/creative-look-option-authority.test.ts` | 3 passed, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/input-lut-option-authority.test.ts` | 1 passed, EXIT 0 |
| `pnpm --dir apps/editor-ui typecheck` | EXIT 0 |

The full `octavius-core` suite was **not** run in this batch. Its previously
recorded result remains 231 passed / 2 unrelated failures (caption data and
keyframe D-001 work); those failures were not touched or hidden.

---

## 7. Remaining limitations

1. **No browser visual oracle.** The removed CSS strings were dead mirror code,
   so there is no live "old appearance" to compare against. Equivalence is to
   the audited CSS formulas, not to a rendered browser image.
2. **Other looks unchanged.** `bw`, `film`, `warm`, `cool` and `faded` still
   have CSS strings in dead mirror code and no native look application. They
   are outside Batch 2 scope and remain inert in native preview/export. Do not
   infer that every catalogue look now works natively.
3. **Approximate donor mappings** `film → warm_film` and `warm → golden_hour`
   (Batch 1) remain open for separate visual review; this batch did not alter
   them.
4. **`creative.colorSpace`** is still metadata-only. No output or working-space
   transform is performed, and no UI change was made here; users must not be
   led to believe it changes processing.
5. **Static intensity only.** No keyframe integration; keyframe workstream
   remains deferred.
6. **`look_lut`** remains explicitly deferred.
7. The numeric shader selector is an internal implementation detail derived
   from a semantic ID; if a future caller persists it, F-07-style drift becomes
   possible. Regression coverage for that migration is not part of this batch.

---

## 8. Exact files changed

| Path | Change |
|---|---|
| `rust/export/crates/color/src/look.rs` | **New** — five native looks, semantic mapping, CSS component math, unit tests. |
| `rust/export/crates/color/src/lib.rs` | Registered `look` module. |
| `rust/export/crates/evaluation/src/types/effects/params.rs` | Two new `EffectParams` fields. |
| `rust/export/crates/evaluation/src/types/effects/defaults.rs` | Identity / 100 defaults. |
| `rust/export/crates/evaluation/src/types/effects/from_browser.rs` | Reads look selector and intensity from flat params. |
| `rust/export/crates/evaluation/src/effect_eval/bridges.rs` | Resolves nested/legacy semantic look, intensity and enabled state. |
| `rust/export/crates/renderer/src/lumetri.rs` | CPU look stage after curves. |
| `rust/export/crates/gpu/src/executor/effects/params.rs` | Uniform slots 70/71. |
| `rust/export/crates/gpu/src/executor/effects/shader.rs` | WGSL look helpers, invocation, order comment. |
| `rust/export/crates/evaluation/tests/evaluation_test/effect_canonicalization.rs` | Bridge test for look/intensity/enabled. |
| `rust/export/tests/tests/golden_parity_test.rs` | 41-case CPU/GPU look parity gate. |
| `rust/export/crates/runtime/src/baseline_recovery_tests.rs` | Native export/preview look integration test. |
| `apps/editor-ui/src/features/editor/data/video-effects/categories/color.ts` | Removed five CSS look strings and dead `intMult`. |
| `apps/editor-ui/src/features/editor/utils/video-effects-utils.ts` | Removed five CSS look strings from the unused mirror. |
| `docs/missing-pieces/11_CREATIVE_LOOK_NATIVE_EQUIVALENCE_AUDIT.md` | Phase A audit. |
| `docs/missing-pieces/12_CREATIVE_LOOK_NATIVE_IMPLEMENTATION_PROGRESS.md` | This report. |
| `docs/missing-pieces/README.md` | Index entries for 11 and 12. |
| `verify/batch2_regression.log` | Serial regression evidence. |

---

## 9. Completion criteria assessment

| Criterion | Result |
|---|---|
| 1. Five native Octavius-owned implementations | **PASS** |
| 2. CPU and WGSL parity tests | **PASS** — 41 cases, max 1 LSB |
| 3. 0–100 intensity contract verified | **PASS** — unit + parity + disabled identity |
| 4. Preview/export no longer rely on CSS for these looks | **PASS** — static trace, source grep and behavioural export test |
| 5. Existing LUT/colour-pipeline behaviour unchanged | **PASS** — LUT E2E and colour export smoke green |
| 6. Targeted regressions pass | **PASS** — all commands EXIT 0 |
| 7. Documentation records evidence and limitations | **PASS** — this report |

**Batch 2 stop point reached.** Batch 3 (parameter bridge hardening / whatever
the programme plan assigns next) requires review and explicit authorization.

---

## Batch 3 addendum

Batch 3 audited and stabilized the parameter bridge rather than rebuilding it.
The only production change was a narrow policy fix in
`evaluation/src/effect_eval/bridges.rs`: a present-but-invalid `enabled` or
`intensity` now fails closed to identity, while absent controls keep the
canonical defaults. Parity intensities were extended to 0/25/50/75/100 (51
cases, maximum observed difference 1 LSB), a registry ↔ native-selector drift
guard was added, and a mid-intensity export case was verified. Full evidence and
the preserved limitations are in
[`13_CREATIVE_LOOK_PARAMETER_BRIDGE_VERIFICATION.md`](13_CREATIVE_LOOK_PARAMETER_BRIDGE_VERIFICATION.md).
Batch 2 conclusions and limitations above remain unchanged.
