# Vendor directory: FilmCraft donor copies

## Decision (explicit, per instruction)

Octavius **copies** selected donor algorithm modules into this directory.
It does **not** depend on the `filmcraft-main` folder: no `Cargo.toml`
path dependency, no `use filmcraft_*`, no relative-path include. The donor
folder remains in the repo only as the read-only upstream reference.

| Approach | Verdict | Why |
|---|---|---|
| Move donor files wholesale | Rejected | Imports donor project/time/pixel/render assumptions; risks a second pipeline. |
| Depend on donor crates as local dependencies | Rejected per owner instruction | Owner requires zero dependence on the `filmcraft-main` folder. |
| **Copy needed modules here with attribution (chosen)** | **Adopted** | Genuine reuse of the working algorithms, isolated behind Octavius adapters, upstream traceable. |
| Reimplement from scratch | Only where donor has no working feature | Genuine optical-flow interpolation (donor renders it as frame blending — `filmcraft-main/crates/render/src/lib.rs:582`); anything else missing upstream. |

For each future module report: donor path + lines, vendored path, adaptation
diff, license, upstream commit, tests. No module lands without all six.

## Provenance

| Vendored file | Donor source | Upstream lines | License |
|---|---|---|---|
| `twirl.rs` | `filmcraft-main/crates/render/src/effects.rs` (`"twirl"` arm) + `point()` helper | 62-69, 209-224 | MIT OR Apache-2.0 |
| `warp.rs` | `vfx/distort.rs` (H3 math), `vfx/mod.rs` (smoothstep, blend_simple, noise) | distort.rs:9-45; mod.rs:230-263, 287-357 | MIT OR Apache-2.0 |
| `wave.rs` | `effects.rs` (`"wave_warp"` arm) | 225-236 | MIT OR Apache-2.0 |
| `lens.rs` | `effects.rs` (`"lens_distortion"` arm) | 237-250 | MIT OR Apache-2.0 |
| `spherize.rs` | `vfx/distort.rs` (`spherize`) | 95-112 | MIT OR Apache-2.0 |
| `mirror.rs` | `gpufx.rs` (Mirror/Offset eval + apply) | 372-383, 634-665 | MIT OR Apache-2.0 |
| `magnify.rs` | `vfx/distort.rs` (`magnify`) | 62-93 | MIT OR Apache-2.0 |
| `turbulent.rs` | `vfx/distort.rs` (`turbulent_displace`) | 114-177 | MIT OR Apache-2.0 |
| `cornerpin.rs` | `vfx/distort.rs` (`corner_pin`) | 47-60 | MIT OR Apache-2.0 |
| `blur.rs` | `vfx/blur.rs` (bokeh/channel/compound/focus math) + `effects.rs:699-812` (gaussian) | blur.rs:1-195 | MIT OR Apache-2.0 |
| `keying.rs` | `vfx/color.rs` (`ultra_key`, routed impl) + `render/src/effects.rs` (`key()`, luma arm) | color.rs:261-365; effects.rs:72-78, 327-347, 530-576 | MIT OR Apache-2.0 |
| `color.rs` | `render/src/gpufx.rs` (BlackWhite/ColorPass/Gamma/ChannelMix/ColorReplace/AlphaAdjust/HFlip/VFlip eval+apply) + `vfx/color.rs` (`logo_cutout`) + `color/src/lib.rs` (ycbcr/hsl/eotf) | gpufx.rs:225-420, 490-713; color.rs:223-259 | MIT OR Apache-2.0 |
| `stylize.rs` | `vfx/stylize.rs` (brush_strokes, color_emboss, roughen_edges, stroke + edt_1d/distance_to) + `vfx/distort.rs` (mosaic) + `effects.rs` (mosaic, find_edges, strobe arms) + `vfx/mod.rs` (luma/lerp3/smoothstep/over/hash/noise3/fbm) + `image.rs` (bilinear-clamped) + `color/src/lib.rs` (eotf/luma709) | stylize.rs:11-157, 202-303; distort.rs:489-522; effects.rs:60-86, 136-165, 199-208; mod.rs:223-409; image.rs:64-81; color:180-186, 252-254 | MIT OR Apache-2.0 |
| `lights.rs` | `vfx/lights.rs` (echo/edge/glint/leaks/rgb-split/volumetric/wonder/flare + helpers) + `effects.rs` (gaussian box core) + `image.rs` (downsample2, transparent sampling) + shared scalars from `stylize.rs` (same donor originals) | lights.rs:1-383; effects.rs:699-802; image.rs:43-62, 121-136 | MIT OR Apache-2.0 |
| `generate.rs` | `vfx/stylize.rs` (`gradient`) + `effects.rs` (`four_color_gradient` arm) | stylize.rs:305-338; effects.rs:348-367 | MIT OR Apache-2.0 |
| `perspective.rs` | `vfx/stylize.rs` (`long_shadow`) + `effects.rs` (`basic_3d`, `drop_shadow` arms) | stylize.rs:159-200; effects.rs:251-306 | MIT OR Apache-2.0 |
| `transform.rs` | `vfx/distort.rs` (rotate_3d, grow, move_fx, spin, wiggle, camera_shake, spacer, round_rect_sdf) + `vfx/mod.rs` (ease, clip_progress, noise1) + `geom/src/lib.rs` (Affine) | distort.rs:180-386; mod.rs:359-362, 429-449; geom:86-148 | MIT OR Apache-2.0 |
| `color.rs` (Batch 4 additions) | `vfx/color.rs` (`vignette`, `cineon`/`cineon_value`, `noise`) + `effects.rs` (`hash3`) | color.rs:193-218, 398-436, 439-471; effects.rs:80-88 | MIT OR Apache-2.0 |
| `rounded_crop.rs` | `vfx/distort.rs` (`rounded_crop`) + `round_rect_sdf` (restated from `transform.rs`) + `vfx/mod.rs` (`over`) | distort.rs:389-416, 362-370; mod.rs:266-272 | MIT OR Apache-2.0 |
| `clone.rs` | `vfx/distort.rs` (`clone_fx`) + `image.rs` (`sample_bilinear`, transparent outside) | distort.rs:419-448; image.rs:41-62 | MIT OR Apache-2.0 |
| `auto_align.rs` | `vfx/distort.rs` (`auto_align`) + `vfx/mod.rs` (`affine_warp`) + `image.rs` (`transformed`) | distort.rs:452-487; mod.rs:412-417; image.rs:83-118 | MIT OR Apache-2.0 |
| `adopted.rs` | `render/src/effects.rs` (grid/circle/replicate/median/ramp/fill_over arms) + `render/src/gpufx.rs` (crop/edge_feather/leave_color/change_to_color/transform eval + apply) + `crates/geom/src/lib.rs` (2-D affine convention) | effects.rs:186-197, 348-429, 474-528, 849-867; gpufx.rs:202-220, 251-268, 323-369, 521-543; geom:86-145 | MIT OR Apache-2.0 |
| `temporal.rs` | `render/src/vfx/temporal.rs` (posterize_time, echo, combine_echoes) | temporal.rs:14-117 | MIT OR Apache-2.0 |
| `geom.rs` | `crates/geom/src/lib.rs` (Vec2, Affine: translate/rotate/scale/motion/apply/inverse) | geom/src/lib.rs:1-148 | MIT OR Apache-2.0 |
| `track_donor.rs` | Octavius-original - the mask-tracking method (Shi-Tomasi features, pyramidal Lucas-Kanade, RANSAC/Umeyama fit) is implemented from the cited papers' equations, not copied from the donor | — | MIT (workspace) |
| `transitions/mod.rs` | `render/src/transitions/mod.rs` (the shared helper block: luma, mix, smoothstep, add_light, scale4, fbm, perceptual_luma, Tx) + `vfx/mod.rs` | transitions/mod.rs:195-300; vfx/mod.rs (shared scalars) | MIT OR Apache-2.0 |
| `transitions/frame.rs` | `render/src/image.rs` (`Image`, the three samplers) + `render/src/transitions/mod.rs` (`Tx`, `paint`) | image.rs:25-118; transitions/mod.rs:87-207 | MIT OR Apache-2.0 |
| `transitions/wipe.rs` | `render/src/transitions/wipe.rs` (full file: the field wipe engine, the star metric, the shape metrics) | wipe.rs:1-272 | MIT OR Apache-2.0 |
| `transitions/motion.rs` | `render/src/transitions/motion.rs` (full file: the motion transitions) | motion.rs:1-701 | MIT OR Apache-2.0 |
| `transitions/lights.rs` | `render/src/transitions/lights.rs` (full file: the lights and blurs family) | lights.rs:1-266 | MIT OR Apache-2.0 |
| `transitions/grunge.rs` | `render/src/transitions/grunge.rs` (full file: the grunge and distort family) | grunge.rs:1-220 | MIT OR Apache-2.0 |
| `transitions/special.rs` | `render/src/transitions/special.rs` (full file: the immersive, smart-tools and text families) | special.rs:1-185 | MIT OR Apache-2.0 |
| `transitions/legacy.rs` | `render/src/transitions/legacy.rs` (full file: the legacy compatibility kernels and the `_legacy` aliases) | legacy.rs:1-260 | MIT OR Apache-2.0 |
| `transitions/cards.rs` | `render/src/transitions/cards.rs` (full file: the textured 3D quads under a perspective camera) | cards.rs:1-103 | MIT OR Apache-2.0 |
| `transitions/dissolve.rs` | `render/src/transitions/dissolve.rs` (full file) | dissolve.rs:1-99 | MIT OR Apache-2.0 |
| `mod.rs` | Octavius-original (no donor code) | — | MIT (workspace) |

## Batch A adaptation notes (honest deltas vs donor)

- Octavius distort controls are a subset of donor params. Wired subset is
  implemented with verbatim donor math; unwired donor params are fixed at
  donor defaults (documented per kernel in code): magnify shape=Circle,
  mode=Normal, opacity=100%, feather=0; turbulent kind=Turbulent,
  pinning=Pin All, cycle off, seed=1; offset blend=0; mirror/spherize center
  = image center (donor default); spherize axis mode is an Octavius
  extension (donor has radius+center only); wave shapes square/triangle/noise
  extend the donor's sine-only warp with the same structure (noise uses the
  vendored donor fBm).
- Wave phase folds clip time at evaluation
  (`effect_eval.rs`: `seconds*speed*TAU + phase`), matching donor
  `phase = seconds*speed*TAU` (`effects.rs:229`).
- Corner pin is new to the Octavius registry (TS + Rust, 47 entries);
  percent corners default to identity.
- The `distort` category left the disabled panel gate (TS
  `DISABLED_EFFECT_CATEGORIES` + Rust `disabled_category`) now that every
  distort kind has a real CPU kernel. GPU still renders the legacy
  approximation (dual-written `fx_*` params preserve it byte-for-byte);
  the real GPU port is follow-up work, tracked openly — not a silent swap
  on CPU, where all preview/export pixels come from the vendored kernels.

## Wave 3 adaptation notes (honest deltas vs donor)

- The `stylize` category left the disabled panel gate (same two files)
  now that all 10 kinds have real kernels: posterize/sepia/glow were
  already fully supported; brush-strokes, color-emboss, roughen-edges,
  mosaic, find-edges, strobe and stroke are new donor ports.
- Mosaic `sharp` (donor def) is NOT exposed: neither donor implementation
  reads it. The vfx `softness` param is exposed (donor `distort::mosaic`
  consumes it).
- Strobe's gate (`seconds % period < duration`) is evaluated at
  evaluation time from clip-local time, so the kernel stays a pure pixel
  function and keyframed period/duration animate correctly.
- Roughen `influence` is stored 0..100 (panel percent) and divided back
  to the donor's 0..1 factor in the kernel; evolution is stored in
  degrees and divided by 360 to the donor's turns.
- Roughen depth and any alpha-plane blur run through the host Gaussian
  on a u8 plane (radius = sigma rounded, donor `sigma <= 0.3` identity
  kept); the donor blurs f32. Visually identical, documented here.
- Stroke's `distance_to` EDT is verbatim (Felzenszwalb & Huttenlocher),
  sequential rather than rayon-parallel; same values.
- Posterize CPU clamp widened 32 → 255 (donor def absolute max): the old
  cap diverged from the GPU shader inside the panel's own 2..64 range.

## Wave 3 Batch 2 adaptation notes (honest deltas vs donor)

- New `lights` panel category (TS `EffectCategory` + order + labels; Rust
  category is a plain string): the 8 donor LIGHTS effects with real CPU
  kernels. The `film-impact-lights` gate is untouched (FI presets stay
  disabled approximations).
- Shared scalars (smoothstep, hash01, fbm, eotf, luma) are imported from
  `stylize.rs`, not duplicated: one donor original, cited in both files.
  Only lights-specific math (streak, ghosts, EDT-free glow plumbing,
  screen blend, gaussian box core) lives in `lights.rs`.
- The donor gaussian (3 box passes/axis, `repeat_edge=false` on glow
  paths, `sigma <= 0.3` identity) is vendored as `gaussian_f32`,
  sequential rather than rayon-parallel; same values.
- Light-leak clock `t = seconds * speed` is precomputed at evaluation
  from clip-local time (like strobe's gate and wave phase), so the kernel
  stays a pure pixel function and keyframed speed animates.
- Volumetric downsample pyramid (`while w > 960`, 2×2 box average) and
  the 48-tap radial gather are verbatim; the final upscale uses the same
  bilinear-clamped resampling as the donor `Affine::scale` path.
- RGB split runs in u8 sRGB with the host edge-clamped sampler (offsets
  only, no colour math): identical to donor sampling up to u8 rounding.

## Wave 3 Batch 3 adaptation notes (honest deltas vs donor)

- Gradient auto points are the donor defaults as host defaults
  (start 50/0, end 50/100 — `effect/vfx.rs:64-65`); no NaN concept needed.
- Four-color `fill_over` compositing (colour AND alpha lerp at opacity)
  is verbatim, including the fixed 0.25/0.75 anchors and the
  `1 + blend/100` exponent.
- Long-shadow doubling loop, fade shaping and the 0.6-sigma soften are
  verbatim; the loop is sequential rather than rayon-parallel.
- Drop-shadow translation samples transparent outside (donor
  `transformed`), NOT the edge-clamped Batch A warp helper — a deliberate
  difference, documented here and at the kernel.
- Basic 3D uses the host zero-pad sampler for the transparent-outside
  donor semantics (1px boundary-band approximation, documented at the
  sampler); `None` rays render transparent via an explicit branch.

## Transform presets adaptation notes (honest deltas vs donor)

- All eight presets (grow, shrink, move, spin, wiggle, camera_shake,
  rotate_3d, spacer) render in **u8 sRGB** through the host zero-pad
  sampler, not linear-premult f32: these are geometric transforms, so
  there is no colour math to preserve, and the donor's own `place`/
  `transformed` path also samples in the buffer's native format
  (`image.rs:83-118` operates on premultiplied f32, but only resampling —
  no EOTF). One sub-LSB difference vs a linear pipeline: spacer's
  background fill composites in sRGB (documented at the kernel).
- Clip-progress easing (`from`/`to`/`amount` ramps) and the animation
  clocks (`seconds * frequency`) are resolved at **evaluation** from
  clip-local time (`effect_eval.rs`, `set_clip_duration_ms` from
  `clip_eval.rs`), exactly like Batch 2's leak clock and the strobe gate.
  Kernels stay pure pixel functions and keyframed params animate.
- Motion blur (move, camera_shake) renders the donor's N=5 taps by
  averaging warps — sequential, not rayon-parallel; same values.
- `rotate_3d` uses the **true** inverse-perspective map, not a 2D
  rotation: `rot_x/rot_y/rot_z/perspective/z/hide_back` are all consumed.
- `spacer` folds `uniform` into `left` before layout (donor
  `distort.rs:337`), then fits + scales + rounded-rect alpha + fill.
- `auto_reframe` and `warp_stabilizer` are NOT adopted here: they need
  multi-frame source access and analysis caches (temporal interface,
  separate wave). Documented in BACKEND_CAPABILITY.md.

## Transition port adaptation notes (honest deltas vs donor)

- **The donor's transitions are IMAGE-LEVEL.** They paint a whole frame and
  resample A and B away from the current pixel - a mosaic samples at a block
  centre, a wipe samples along a scalar FIELD, a card flip samples a warped
  quad. Octavius's ORIGINAL transition path was per-pixel (one pixel of A and
  one pixel of B in, one pixel out), so a donor transition could not be
  expressed in it at all.
  The renderer already had an image-level path
  (`apply_transition_frame`, used by `whip` / `cross-zoom` / `band-slide`),
  and the donor ports use it: `vendor/transitions/frame.rs` provides the
  donor's `Image` (linear-light premultiplied `f32`) and its three samplers,
  and `vendor/transitions/mod.rs::apply_frame` dispatches each ported module
  in the donor's own order.
- **`Tx` became `Ctx`.** The donor's `Tx` reads a typed `EffectInstance`;
  Octavius's transition parameters are a flat `HashMap<String, f64>`. The
  vendor's `Ctx` holds the parameter accessor (`Tx`) plus both frames, and
  derefs to it, so the donor's `t.num("angle")` reads as `c.num("angle")`
  and `t.sa(x, y)` as `c.sa(x, y)` - a one-word change per call site, with
  the maths untouched.
- **Colour space.** The donor's transitions paint in LINEAR-LIGHT
  PREMULTIPLIED `f32` images. Octavius's buffers are sRGB `u8` with straight
  alpha, so the bridge is: decode sRGB -> linear -> premultiply on the way
  in, unpremultiply -> encode sRGB on the way out (`decode` / `encode`).
- **PARAMETER DEFAULTS.** The donor's `Tx::value` returns the instance value
  and falls back to the DEFINITION default when the instance lacks the param
  (`e.param(id).or_else(def default)`). Octavius's transition parameters are a
  flat map that simply omits anything the panel did not send, so without
  `donor_default(kind, id)` an absent param reads as 0 and the donor's
  default is LOST (`burn_alpha` would burn with softness 0, not 25 %;
  `luma_fade` with a near-hard edge, not 20 %; `dip_to_color` with a white
  dip, not the donor's red; a star wipe with no points, not 5).
  The table is keyed by (donor transition id, parameter id) and matches
  EITHER spelling (`burn_alpha` / `burn-alpha`).
- **Colour keys.** Octavius's canonical transition colour convention is
  `{key}R` / `{key}G` / `{key}B` with 0..1 channels
  (`octavius-core/src/transitions.rs:264-282`, "matching the GLSL uniforms
  (`u_dipColor_r` and friends) and the WGSL dip colour"). `Tx::color` reads
  THAT convention. The retired `{id}_r` spelling could never match the
  encoder, so every colour silently fell back to white.
- **Working scale.** The donor's `Tx::unit()` is `hf / 1080`, where `hf` is
  the working height. Octavius's kernels run at native raster resolution, so
  the frame height IS the working height and `unit() == h / 1080` (the
  previous `1.0` made every unit-sized donor parameter too large by 1080/h).
- **CPU-only tier.** The donor's transitions are ported to the CPU first. A
  kind with a CPU kernel and no WGSL shader is a first-class tier
  (`ner_evaluation::CPU_ONLY_TRANSITION_KINDS`), NOT a gap: the export
  detects it and produces the donor's result. Only the frames inside that
  transition's window go to the CPU compositor
  (`pipeline::cpu_only_transition_in_frame`); the rest of the timeline still
  runs on the GPU, because sending a whole multi-minute export to CPU for one
  half-second adopted transition costs ~8x the frame rate. A kind in that tier
  LEAVES `SUPPORTED_TRANSITION_KINDS` (the
  GPU-renderable list) on purpose - the GPU would otherwise draw a DIFFERENT
  algorithm than the CPU, and the preview would not match the export.
- **Dead arm removed.** The pre-existing host `non-additive-dissolve` arm
  (a linear-space normalised blend with luma preservation) was shadowed by
  the donor arm and could never execute. It was also NOT the donor's
  algorithm - the donor scales A by 2(1-p) and B by 2p and lets the BRIGHTER
  one win. The dead arm is deleted; the donor arm is the only implementation.

Donor copyright: © 2026 ArtCraft Team and the FilmCraft contributors.
Full license texts: `LICENSE-MIT`, `LICENSE-APACHE` (exact copies).
Upstream repo: donor folder in this checkout (`filmcraft-main/`,
`Cargo.toml` version 0.4.0 at time of copy).

## Rules for this directory

1. Every file cites its donor path + line range at the top.
2. Behavior-preserving adaptations only (type boundary, units); any
   algorithmic change is a documented diff with its own test.
3. `Twirl::new` returns `None` for the identity case so callers provably
   skip work; `map()` holds the verbatim donor math.
4. Re-copy from upstream on donor updates; record the new line range.
