# F-08-Alias Progress Report — GPU Generic Shader vs CPU Donor Kernels for Alias Effect Kinds

| Field | Value |
|---|---|
| Implementation | F-08-Alias (scoped follow-up to F-08) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 15:45:24 +05:30 (IST) |
| Status | **Source-fixed (one defect class, 16 kinds) · Unit-tested (executed, incl. actual GPU execution in ner-gpu tests) · Not runtime-qualified** |
| Next step | Awaiting review. No further finding started. |

## 1. Exact alias inventory and GPU/CPU mapping

Scope = the 16 plain alias kinds in `ner_gpu` coverage
(`ALIAS_KINDS`): edge-glow, wonder-glow, bokeh-blur, focus-blur, glint,
light-leaks, rgb-split, volumetric-rays, echo-glow, camera-shake,
long-shadow, mosaic, stroke, rounded-crop, vignette, alpha-glow.

| Kind | GPU implementation (before) | CPU implementation | Params filled by `from_browser` |
|---|---|---|---|
| echo-glow | Generic CSS-FX body (blur/vignette stages) | Donor layered glow `apply_echo_glow` (lights) | `echo_*` donor fields |
| long-shadow | Generic body (no shadow stage exists) | Donor `apply_long_shadow` (subject-matte cast) | `long_*` |
| mosaic | Generic body (coord quantization via `fx_mosaic_block`) | Donor `apply_mosaic` (block kernel, bx/by/softness) | `mosaic_bx/by/soft` |
| vignette | Generic vignette stage (`fx_vignette_*`) | Donor `apply_vignette` (amount/midpoint/roundness/feather/color) | `vignette_*` |
| camera-shake | Generic body (geom translate slots) | Donor shake kernel (`shake_*`, time-varying) | `shake_*` |
| edge-glow / glint / light-leaks / rgb-split / volumetric-rays / wonder-glow / bokeh-blur / focus-blur / stroke / rounded-crop / alpha-glow | Generic body | Respective donor kernels (lights/stylize/color/rounded-crop/transform vendors) | Donor fields (`edge_*`, `glint_*`, `leaks_*`, …, `stroke_*`, `aglow_*`) |

GPU generic packing (`executor/effects/params.rs`) reads **only** generic
fields for these kinds: `fx_opacity, fx_scale, fx_flip_x, fx_translate,
fx_rotate_deg, blur_radius, brightness, saturation, hue_rotate_deg,
fx_mosaic_block, fx_corner_radius_pct, fx_vignette_amount/mid,
fx_ring_size_px/color`. `from_browser` fills **none** of those for plain
kinds (verified arm-by-arm); defaults are identity
(fx_opacity 1.0, fx_scale 1.0, blur 0, brightness/saturation 1,
fx_mosaic_block 0, vignette 0, ring 0). Colour/alpha conventions of the
generic body itself: byte-space sample → stages → `emit_byte(clamp)`
with alpha preserved through blur averaging and opacity scaling —
conventional, but unreachable with donor params.

## 2. Equivalence determination

**Demonstrated mismatch (systematic, all 16 kinds):** GPU parsed the same
`EffectParams` through the generic pack, found only identity defaults,
and rendered a no-op (geometry/color stages all gated off at defaults).
CPU rendered the full donor effect from donor fields. Same kind + params
⇒ GPU: no effect; CPU: full effect. Visible consequence: on GPU machines
both preview and export silently drop these 16 effects; on CPU-only
machines both render them — output depends on machine, and neither path
warns. (This is also why it survived: same-machine preview==export, both
wrong identically on GPU.)

**Proven equivalent (spot-checked, unchanged):** simple color effects'
param semantics (brightness factor identity, contrast factor solving
with ≤½–1 LSB pivot delta, saturate mix formula) — from F-08 inventory;
Levels per F-07.

**Not established without GPU execution residuals:** fi-* kinds'
generic-vs-CPU-checks (fi-echo-glow-fi-long-shadow donor exceptions on
CPU vs generic GPU — recorded §6; needs rendered comparison).

## 3. Remediation (one defect class, existing routing mechanism)

Plain alias kinds are now pinned CPU-only through the established
per-frame routing contract — the same mechanism as the six temporal/text
kinds — instead of claiming a generic shader that cannot express them:

- `ner-protocol effect_backends.rs`: +16 entries in
  `GPU_UNSUPPORTED_EFFECTS` with per-kind reasons.
- `ner-gpu coverage.rs`: `ALIAS_KINDS` emptied (documented why).
- `ner-gpu shader.rs` + `params.rs`: plain alias patterns removed from
  the generic arm/pack (fi-* kinds unchanged).
- `ner-preflight profiles_backends.rs`: 16 inserts removed from
  `gpu_supported()`; stale count docs updated (`types.rs`).
- Result at runtime: `cpu_only_effect_in_frame` routes frames containing
  these kinds to the CPU compositor in **both** preview and export
  (hybrid GPU session preserved for all other content); preflight
  `gpu_gaps_are_per_frame_cpu_capabilities` recognizes the gaps.
  GPU identity-rendering is now impossible for these kinds — they render
  donor-true everywhere.

Executable evidence that GPU execution was actually exercised in this
session: `ner-gpu` lib tests ran on this machine's adapter, including
`gpu_effects_keep_an_opaque_source_visible` (updated: plain `edge-glow`
replaced by still-GPU `fi-edge-glow-fx`, since edge-glow no longer has a
GPU path by design).

## 4. Files changed

9 files, +204/−82:

| File | Change |
|---|---|
| `rust/export/crates/protocol/src/effect_backends.rs` (+71) | 16 plain aliases pinned CPU-only with reasons |
| `rust/export/crates/gpu/src/executor/effects/coverage.rs` | `ALIAS_KINDS` emptied + rationale; module doc updated |
| `rust/export/crates/gpu/src/executor/effects/shader.rs` | Generic arm: plain aliases removed |
| `rust/export/crates/gpu/src/executor/effects/params.rs` | Generic pack: plain aliases removed |
| `rust/export/crates/gpu/src/executor/tests.rs` | Regression list: edge-glow → fi-edge-glow-fx |
| `rust/export/crates/preflight/src/capability/profiles_backends.rs` | 16 gpu_supported inserts removed |
| `rust/export/crates/preflight/src/capability/types.rs` | Hybrid-predicate doc updated |
| `rust/export/crates/preflight/tests/preflight_test.rs` | 5 wave/batch tests repartitioned to the new contract |
| `rust/export/crates/preflight/tests/export_capability_parity.rs` | New pinning test (16 kinds: no shader claim, pinned, CPU-yes/GPU-no) |

F-07 Levels, six CPU-only kinds, transition routing: untouched.

## 5. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Inventory: registry/coverage/packing/from_browser/defaults; set-compare GPU vs CPU kinds | Systematic identity-render mismatch demonstrated from source (params never reach shader) |
| 2 | Implement reroute (5 production sites) | Complete |
| 3 | `cargo test -p ner-preflight -p ner-gpu -p ner-protocol` | GPU lib regression failed on `edge-glow` (expected — test premise outdated by design) → updated test kind |
| 4 | Rerun combined suites | ner-gpu lib 17/17; preflight 5 tests failed (pinned old GPU-support expectations) → repartitioned to new contract |
| 5 | Rerun preflight+protocol; rerun 2 flaky media_streaming tests individually | preflight 60/60, protocol 54/54; cold-start pair passes individually (parallel-load flakes, unrelated) |
| 6 | Add pinning test; run it | **1/1 pass, executed** |

**Total attempts: 6.** Actual GPU execution: **yes** — `ner-gpu` lib tests
executed on this machine's wgpu adapter (17/17), including the updated
effect-stack regression. No pixel-level GPU-vs-CPU image comparison was
performed; equivalence now rests on identical routing to the same CPU
donor kernels (rendered by both paths), not on kernel-vs-shader math.

## 6. Residual unverified effects

1. **fi-echo-glow-fx / fi-long-shadow-fx:** CPU uses donor kernels
   (documented in dispatch comments as intentional native replacements);
   GPU uses the generic body with packed `amount→blur_radius` blends.
   Equivalence unproven — needs rendered comparison.
2. **fi-* generic vs CPU `apply_css_fx`:** designed as matching stage
   chains (comments assert parity); blur differs mechanically (GPU 5×5
   box vs CPU gaussian) — approximation-class difference, unmeasured.
3. **Alias donor kernels on GPU-present machines now always CPU-routed**
   per frame — performance cost accepted (documented mechanism), not
   measured here.
4. CPU/GPU kernel equivalence beyond alias scope (F-07 spot checks stand).

## 7. Qualification status

**Source-fixed · Unit-tested (executed, incl. real GPU adapter runs in
ner-gpu lib tests) · NOT runtime-qualified** (no preview/export rendered
pair compared in the live shell). General parity remains unproven beyond
the items inventoried in F-08 + this correction.

**Stopping here. No further finding started, pending review.**
