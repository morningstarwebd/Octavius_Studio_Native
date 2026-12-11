# F-07 Progress Report — CPU Levels vs GPU Levels for Negative Normalized Values

| Field | Value |
|---|---|
| Implementation | F-07 |
| Date | 2026-12-11 |
| Report created | 2026-12-11 14:40:44 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested (executed) · GPU parity mathematically compared, NOT executed on GPU · Not runtime-qualified** |
| Next step | Awaiting review. Next per sequence: F-09. Not started. |

## 1. Exact root cause

CPU `apply_levels` (`rust/export/crates/effects/src/color_matrix.rs`) computed
the normalized base `(c/255 − inputBlack) / range` and applied
`powf(base, gamma_inv)` directly. For any input below the input-black point
the base is negative, and `negative.powf(fractional)` is NaN in Rust; the
 subsequent `(NaN * … + ob) * 255` clamped to NaN and cast `as u8` → **0**.
The GPU shader (`gpu/src/executor/effects/shader.rs` "levels") clamps the
base first — `pow(max(base, 0.0), gamma_inv)` — because WGSL `pow` is
undefined for `x < 0`, so below-black inputs map to the output-black level.
Same parameters + pixels ⇒ CPU 0 vs GPU outputBlack: visible divergence
whenever outputBlack > 0 (and at any gamma ≠ integer-valued exponent
outcome the paths disagreed in principle).

## 2. Mathematical behaviour chosen (and why)

Adopt the GPU contract verbatim — it is the established semantics
(`max(base, 0)` before pow, then `(ow−ob)` scale + `ob`, final clamp),
already documented in the shader with the WGSL-domain rationale:

- base `< 0` → clamped to 0 → `pow(0, γ⁻¹) = 0` (γ⁻¹ > 0 always, since
  γ ≥ 0.0001 by the existing guard) → output = outputBlack. Levels
  semantics preserved: below-black crushes to output black, it does not
  wrap, mirror, or zero out below the lifted black level.
- base `> 1` (above input white): NOT clamped above in either impl —
  `pow` extrapolates, final clamp handles gamut. Unchanged.
- Fractional-power domain error eliminated for every input byte; no NaN
  can arise from the gamma step.
- Parameter handling: CPU clamps the four level params to 0..1 after /255;
  GPU does not clamp params. Shared definitions bound all four to
  0..255 (gamma 0.1..4.0), so the clamps are no-ops inside the contract
  and were kept (defensive for out-of-contract callers without changing
  in-contract behaviour). Alpha channel untouched in both paths.

Change: three lines — `r.max(0.0).powf(…)`, `g.max(0.0).powf(…)`,
`b.max(0.0).powf(…)` — plus contract comment.

## 3. Files changed

| File | Change |
|---|---|
| `rust/export/crates/effects/src/color_matrix.rs` (+112/−3) | Base clamp ×3; new `levels_tests` module (6 tests) with independent `gpu_reference` restating the shader math |

GPU shader untouched (it is the contract source). No other effects changed.
EA/F-01/F-04 code untouched.

## 4. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Inspect CPU/GPU implementations + shared defs/defaults | Divergence isolated to missing base clamp; param ranges identical |
| 2 | Implement clamp + tests | Complete (one test-anchor edit retry: initial oldString used wrong blur args — test-file only) |
| 3 | `cargo test -p ner-effects levels` | **6/6 pass** |
| 4 | `cargo test -p ner-effects --lib` (full crate) | **23/23 pass** |

**Total attempts: 4.**

Coverage vs brief: negative normalized + fractional gamma → output black
(exact 51, pre-fix was 0) ✓ · zero base at input black ✓ · positive +
above-white vs GPU contract at γ ∈ {0.5, 1, 2.2, 4} ✓ · input white →
output white ✓ · identity levels endpoints exact, midtones vs reference ✓ ·
alpha preserved in every case ✓ · full 0..255 sweep × 5 (γ, ib) combos vs
independent GPU-math reference within u8 truncation (±1) ✓.

## 5. Parity claim boundary (explicit)

**CPU/GPU parity was mathematically compared, not executed on GPU.** The
tests restate the WGSL formula in Rust (`gpu_reference`) and pin CPU output
to it within ±1 LSB (truncation). No wgpu device was exercised; shader
compilation/dispatch of the levels arm was not re-run. The EA-02 residual
(`effect_eval/context.rs` internal fps rounding) is unrelated and untouched.

## 6. Remaining edge cases

1. **Out-of-contract params** (levels outside 0..255, gamma ≤ 0): CPU clamps
   params, GPU doesn't — divergence remains possible only outside the shared
   definition ranges (UI sliders + defaults are inside). Gamma ≤ 0 handled
   by existing `max(0.0001)` in both.
2. **Inverted levels** (inputWhite < inputBlack): range floors at 0.0001 in
   both; base sign flips — clamping matches shader textually; tested only
   via reference parity (not in sweep combos).
3. **f32 vs f32**: CPU f32 powf vs WGSL pow — last-ULP differences possible
   on GPU hardware; ±1 LSB tolerance absorbs them at u8 output, but this is
   asserted numerically, not measured on device.

## 7. State summary (eight-state rule)

Implemented (**source-fixed**) · Unit-tested: **executed, 6/6 new + 23/23
crate** · Contract-tested: CPU pinned to shader math reference ·
Integration-tested: no (no GPU dispatch run) · E2E-tested: no ·
Independently audited: no · Deferred: §6 items · **Not runtime-qualified:
yes — GPU parity mathematically compared only, not executed.**

**Stopping here. F-09 not started, pending review.**
