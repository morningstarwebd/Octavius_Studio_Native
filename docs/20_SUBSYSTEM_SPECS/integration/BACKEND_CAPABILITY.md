# Backend Capability (explicit per-backend status)

Statuses: Implemented / Equivalent (parity evidence) / Approximate /
Unsupported / Legacy-protected.

## Batch A distort (9) — honest status

| Kind | CPU | GPU | Policy |
|---|---|---|---|
| twirl, wave-warp, lens-distortion, magnify, mirror, offset, spherize, turbulent-displace, corner-pin | Implemented (vendored kernels, tested) | Approximate (legacy generic CSS-FX `fx_*` path, `executor.rs:6634+`) | Export: capability-aware selection forces CPU when these kinds require correctness; GPU port is follow-up with parity proof. No silent swap. |

## Batch B blur (4) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| bokeh-blur, channel-blur, compound-blur (own-luminance), focus-blur | Implemented (`vendor/blur.rs` + `apply_*`, `cpu_supported`) | Unsupported (not in `gpu_supported`; preflight forces CPU, proven by `test_batch_bc_kinds_force_cpu_backend_explicitly`) | TS defs + Rust registry (54 rows), panel controls, defaults | Native loop runs real kernels (dispatch e2e); browser CSS shows blur() stand-in | Same `apply_effects` path as export frames (dispatch e2e); preflight selects CPU | Compound cross-track `layer>0` explicitly Unsupported. |

## Batch C keying (5) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| ultra-key (routed `vfx/color.rs` impl: projection matte, setting multipliers, highlight/shadow, choke/soften cleanup, limit-spill), color-key, luma-key, alpha-adjust, logo-cutout | Implemented (`vendor/keying.rs` + `vendor/color.rs` + `apply_*`) | Unsupported (forces CPU) | TS defs + Rust registry (63 rows), only donor-consumed controls exposed | Native loop runs real kernels; browser CSS intentionally empty (same precedent as corner-pin) | Same dispatch path; keyframe animation verified through evaluation | `track_matte` (needs second layer/track) explicitly Unsupported pending matte-family interface. Donor `thin`/`contrast`/`mid_point`/`desaturate`/`range`/`spill_luma`/`cc_*` absent from the donor def or never consumed. |

## Wave 1 image-control + transform (9) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| black-white, color-pass, gamma-correction, channel-mix, color-replace, horizontal-flip, vertical-flip (+alpha-adjust, logo-cutout counted above) | Implemented (`vendor/color.rs` donor `FxOp` math + `apply_*`) | Unsupported (forces CPU) | TS defs + Rust registry (63 rows) | Native loop runs real kernels; browser CSS shows stand-ins where meaningful (`grayscale(1)`, `scaleX(-1)`), empty otherwise | Same dispatch path; params verified through evaluation | Param-less donor ops (black-white, flips) expose no controls by design. |

## Wave 3 stylize + stroke (7) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| brush-strokes, color-emboss, roughen-edges, mosaic, find-edges, strobe, stroke | Implemented (`vendor/stylize.rs` + `apply_*`, `cpu_supported`) | Unsupported (not in `gpu_supported`; preflight forces CPU, proven by `test_wave3_stylize_kinds_force_cpu_backend_explicitly`) | TS defs + Rust registry (70 rows); the `stylize` category left the disabled gate now that all 10 kinds have real kernels | Native loop runs real kernels (dispatch e2e); browser CSS intentionally empty except stroke (`drop-shadow` stand-in) | Same `apply_effects` path as export frames; strobe gate precomputed from clip-local time at evaluation | Mosaic `sharp` not exposed (never consumed by either donor impl). Donor OBSOLETE `emboss`/`median`/`replicate`/`bevel_alpha` and LEGACY `alpha_glow`/`ramp` not adopted. `lighting-effects` stays host-native Approximate (single-light subset of the donor 5-light + bump model). Posterize verified Equivalent (same encoded-space quantization; CPU clamp widened 32 → 255 to match donor def max and the GPU shader). |

## Wave 3 Batch 2 lights (8) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| echo-glow, edge-glow, glint, light-leaks, rgb-split, volumetric-rays, wonder-glow, lens-flare | Implemented (`vendor/lights.rs` + `apply_*`, `cpu_supported`) | Unsupported (not in `gpu_supported`; preflight forces CPU, proven by `test_wave3_lights_kinds_force_cpu_backend_explicitly`) | TS defs + Rust registry (78 rows) in a new `lights` panel category; only donor-consumed controls exposed | Native loop runs real kernels (dispatch e2e); browser CSS intentionally empty (no honest CSS approximation exists) | Same `apply_effects` path as export frames; leak clock (`seconds * speed`) precomputed from clip-local time at evaluation, keyframable | Donor gaussian box core vendored verbatim for glow falloffs (`sigma <= 0.3` identity kept). `lens_flare` — previously absent from DONOR_MATRIX (generator gap) — now adopted with all 7 donor params. |

## Wave 3 Batch 3 generate + perspective (5) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| gradient, four-color-gradient, long-shadow, drop-shadow, basic-3d | Implemented (`vendor/generate.rs` + `vendor/perspective.rs` + `apply_*`, `cpu_supported`) | Unsupported (not in `gpu_supported`; preflight forces CPU, proven by `test_wave3_generate_perspective_kinds_force_cpu_backend_explicitly`) | TS defs + Rust registry (83 rows) in the existing `generate` / `perspective` categories; only donor-consumed controls exposed | Native loop runs real kernels (dispatch e2e); browser CSS empty except drop-shadow (`drop-shadow()` stand-in) | Same `apply_effects` path as export frames; no time-varying params (all five are static per frame) beyond standard keyframing | Drop-shadow and basic-3d adopt their pre-existing capability kinds (which had string mappings but no backend) instead of duplicating kinds. Drop-shadow/basic-3d translation samples transparent outside like the donor (not the edge-clamped Batch A helper). |

## Transform presets (8) — wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| grow, shrink, move, spin, wiggle, camera-shake, rotate-3d, spacer | Implemented (`vendor/transform.rs` + `apply_*`, `cpu_supported`) | Unsupported (not in `gpu_supported`; preflight forces CPU) | TS defs + Rust registry (**91 rows**) in the existing `transform` category | Native loop runs real kernels (dispatch e2e, 15 transform unit tests) | Same `apply_effects` path | Clip-progress easing (`from`/`to`/`amount`) and animation clocks (`seconds * frequency`) resolved at evaluation from clip-local time, so kernels stay pure pixel functions and keyframes animate. Motion blur renders the donor's N=5 taps by averaging warps. `rotate_3d` uses the true inverse-perspective map (not a 2D rotation alias). |
| auto_reframe, warp_stabilizer | Deferred | Deferred | Not adopted | — | — | Require multi-frame source access + analysis caches (temporal interface, separate wave). Donor impls verified real (`temporal.rs:151-218`, `:238-437`); the host has no temporal source interface yet, so adopting them as single-frame kernels would remove their essential functionality. |

## Wave 3 Batch 4 (6) - wired end to end, CPU-only

| Kind | CPU | GPU | UI/Registry | Preview | Export | Policy |
|---|---|---|---|---|---|---|
| vignette, cineon-converter, noise (`vendor/color.rs`), rounded-crop (`vendor/rounded_crop.rs`), clone (`vendor/clone.rs`), auto-align (`vendor/auto_align.rs`) | Implemented (donor-faithful kernels + 14 vendor unit tests, `cpu_supported`) | Unsupported (not in `gpu_supported`; preflight forces CPU, proven by `test_wave3_batch4_kinds_force_cpu_backend_explicitly`) | TS defs + Rust registry (**97 rows**) in the existing `color-correction` / `utility` / `noise-grain` / `image-control` categories | Native loop runs real kernels (dispatch e2e); browser CSS intentionally empty (no honest CSS approximation exists for a print-density model, per-frame grain, or an alpha-bbox translate) | Same `apply_effects` path; `noise` frame index resolved from clip-local seconds at evaluation (donor `cx.seconds * 30`), never wall clock | Donor-faithful by construction: `rounded_crop` premultiplies by the feather alpha exactly as the donor (border band, then alpha scale); `clone` uses the donor's common-scale tile resample and the 1x1 early-out; `auto_align` takes donor choice indices (None/Left/Center/Right, None/Top/Center/Bottom) and moves the alpha bounding box; `vignette`/`cineon`/`noise` run in encoded (sRGB) space exactly as the donor's `enc`/`dec` bracket, which on Octavius's sRGB buffers needs no colour conversion at all. |

## Capability registry parity - two export defects fixed in this adoption

Both defects below abort the export BEFORE the first frame is rendered. Both
now have tests that fail if the regression returns.

| Defect | Mechanism | Fix | Guard |
|---|---|---|---|
| **Phase 0 blind spot** | `CapabilityRegistry::with_currently_supported()` - the registry `runtime/src/job.rs:305` uses for the fatal preflight - omitted 50 shipped kinds that `cpu_supported()` already had (bokeh-blur ... vignette, rounded-crop, clone, auto-align, ...). `check_snapshot` turns a missing kind into `IssueSeverity::Unsupported`, which `job.rs:335-343` treats as blocking: `PIPELINE_ERROR`, zero frames rendered. The pre-existing e2e harness used `analyze_project_requirements` (the correct registries), which is why it never caught this. | All 50 added to `with_currently_supported()`; new `EffectKind::CornerPin` added (it previously existed in NO registry) and round-tripped. | `preflight/tests/export_capability_parity.rs` iterates the new `ner_renderer::CPU_EFFECT_KINDS` (the authoritative dispatch table) and asserts every kind resolves and is supported in the LIVE registry. `tests/phase0_export_gate_guard.rs` reproduces `job.rs` Phase 0 verbatim per kind. |
| **Audio-rack blind spot** | 23 audio-chain kinds lived ONLY in `with_currently_supported()`. The backend-selection analyser (`job.rs:789`) reads `cpu_supported()`/`gpu_supported()`, so an audio effect landed in BOTH unsupported lists -> `gpu_supported == false` AND `cpu_supported == false` -> `preferred_backend() == None` -> `job.rs:803-811` aborts with "no backend can handle this project". 3 of them (`chorus`, `flanger`, `phaser`) had no `EffectKind` variant at all and hit the unknown-effect branch. | All 23 added to `cpu_supported()` (the native audio mixer processes them, so this is honest, not a workaround); `EffectKind::AudioChorus/AudioFlanger/AudioPhaser` added with `as_str`/`from_str` round-trips. | `export_capability_parity.rs::audio_chain_kinds_are_cpu_implemented` and `phase0_export_gate_guard.rs::audio_rack_effect_selects_cpu_backend_instead_of_aborting`, asserting `cpu_supported` and `preferred_backend() == Some("cpu")` per kind. |

`with_currently_supported()` is now the union of the CPU backend's effect set and
the audio-rack kinds; `cpu_supported()` is the CPU backend's effect set;
`gpu_supported()` is the subset with WGSL shaders. The invariant is enforced by
test rather than by hand-maintenance.

## Editor integration (all 97 kinds) - audited against the running workflow

| Contract | Status |
|---|---|
| Apply → Effect Control Panel | Verified: `tests/effect-panel-contract.test.ts` proves every kind resolves by `kind`, has a real panel category, and no def is control-less unless declared param-less. Apply seeds each control's own default (`effects-tab.tsx:268`); the panel header's reset restores exactly that set. |
| Control types ↔ value types | Verified: `range`→number (in declared range), `select`→a real option value, `color`→hex, `toggle`→boolean — for every control of every kind. |
| Panel gate | Verified: `isEffectDisabled` equals `DISABLED_EFFECT_CATEGORIES` membership for every def. Enabled: blur-sharpen, adjust, color-correction, image-control, keying, transform, distort, stylize, lights, generate, perspective, utility, channel. |
| Keyframes | Verified: only `range` controls are animatable (panel gate) and the stopwatch dispatches `addAtPlayhead`; the preview shows the playhead-evaluated value. |
| Transition parameter contract | Typed project bag (`number \| string \| boolean`) ↔ numeric uniform bag, with ONE sanctioned crossing: `transitions/params.ts::encodeTransitionParams` (TS) / `transitions::encode_transition_params` (Rust). The unsafe `as Record<string, number>` cast was removed from both transition UIs; a colour string can no longer reach `gl.uniform1f` as NaN. The native store's `Transition.params` is now `HashMap<String, serde_json::Value>`, and its apply-time defaults keep their authored type (previously every non-numeric default silently became `0.0`). |
| Real-media verification | **Not yet performed.** Automated coverage is unit/integration level only. Desktop-app and MP4-bake verification is the deferred Phase 3+4 pass; manual steps live in `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_PROCEDURE.md`. |

## Wave 3 verification corrections (inventory method)

| Finding | Record |
|---|---|---|
| `grow`/`shrink` have real donor impls (`distort::grow`, clip-progress animated scale) | Verified real; belong to the transform wave, not Wave 3. Prior NO-IMPL was an inventory-regex artifact (multi-id dispatch arms). |
| All 11 VR effects have real donor impls (`immersive.rs`, spherical-aware) | Verified real; not adopted — no host immersive pipeline. Deferred with reason, not "unsupported". |
| `lens_flare` was absent from DONOR_MATRIX | Generator regex missed `vfx::`-qualified categories (17 defs); fixed, matrix regenerated (donor effects 108 → 125). Queued for the lights batch. |
| Host `fi-*` looks vs donor same-name effects | NOT equivalent: fi kinds are one generic CSS stage (`apply_css_fx`), disabled presets. Donor algorithms adopted as full kinds. |
| Host `lighting-effects` vs donor `lighting_effects` | NOT equivalent: host is a single-light simplification; donor is 5-light + gloss + bump. Host recorded Approximate; full port deferred. |

## Transitions - current coverage (audited)

| Aspect | Status |
|---|---|
| Registered transitions | **67**, identical in TS (`video-transitions.ts:617`) and Rust (`transitions_registry.rs`), including id/kind/family. 15 carry `disabled: true` (the two disabled fixture categories). |
| Panel / typed params | `transitions/params.ts::encodeTransitionParams` is the single sanctioned TS typed-bag -> numeric-uniform crossing (range verbatim, select -> option INDEX, toggle -> 1/0, color -> `<key>R/G/B` 0..255 + packed `<key>N`). No per-family encoder exists and none is needed: every family uses the same per-control-type path. Preview throws `UnsupportedTransitionError` for an unknown or family-less kind - it never falls back to fade. |
| Real pixel implementations | **32 CPU kinds** (`renderer/src/lib.rs::apply_transition_pixel` 29 arms + `apply_transition_frame` 3 arms) and **70 of 71 GPU kinds** (`gpu/src/executor.rs::render_transition`). `SUPPORTED_TRANSITION_KINDS` = 71; `VERIFIED_TRANSITION_KINDS` (the export gate) = 69; the set difference is `rectangle` and `star`, which render but fail the export gate LOUDLY with a named `UNSUPPORTED_TRANSITION` error - no silent substitution. |
| CPU-vs-GPU guard | `runtime/src/job.rs:855-874` bails when no GPU is available and a transition is in `SUPPORTED_TRANSITION_KINDS` but NOT in `CPU_IMPLEMENTED_TRANSITION_KINDS`. This is the correct fail-loud behaviour for the 39 kinds that are GPU-only: they never silently degrade to cross-dissolve. |
| Unadopted donor families | Donor has 112 defs in 12 families (84 panel + 21 legacy + 7 obsolete). Host adopts 67. The genuinely MISSING families are **Lights & Blurs (16 donor defs** - `vtransition.rs:209-236) and **Text (2** - `:271-278). Legacy (21) and Obsolete (7) are hidden in the donor panel and are not adopted, matching the effects policy. |
| Known soft spot | `ner-render-graph/src/builder.rs:197` calls `normalize_transition_kind`, which maps an unknown kind to `cross-dissolve` with NO log. It is currently unreachable for any registered kind (all 67 are in `SUPPORTED_TRANSITION_KINDS`), but it is the one silent substitution left in the export path and should be made loud. |

## Masks - current coverage (audited)

| Aspect | Status |
|---|---|
| Mask model | One model, one editor. Types `oval` / `rectangle` / `custom` (`octavius-core/src/masks.rs`, `MaskShape` in `evaluation/src/types/mask.rs`). One canonical editor (`control-item/common/mask-editor.tsx`); `panels/components/effect-mask-editor.tsx` is a thin wrapper reusing it for `effect.params.effectMasks`. Preview drawing honors its `drawingTarget`, so an effect-targeted pen/rect commits to that effect's `effectMasks` instead of the clip opacity bag. |
| Coverage | `Mask::coverage_at` and `combined_coverage` (`evaluation/src/types/mask.rs`). The stack folds in order with `CombineMode` (`none/add/subtract/intersect/lighten/darken/difference`); `lighten` (= `max`, the legacy union) is the default, so existing projects are unchanged. CPU, renderer and the native GPU mask shader all use the same formulas and `start()` seeding. No masks = 1.0. |
| Feather / expand / invert / opacity | All four implemented and tested: feather is an exact Gaussian-erf ramp (`feather_norm * elem_w * 0.5` as sigma); expand shifts the SDF for custom shapes and is folded into geometry at canonicalization for oval/rect; invert and opacity compose as documented. Rotation and rounded-rect corner radius are also implemented. |
| Mask tracking | Implemented in the shell: Shi-Tomasi + 4-level pyramidal Lucas-Kanade + forward-backward validation + RANSAC/Umeyama (`apps/desktop/src-tauri/src/mask_tracking.rs`), invoked via `octavius_track_mask` and consumed by `control-item/common/mask-tracking-actions.ts`. Affine channels are written as `mask.{id}.a|b|c|d|tx|ty` keyframe tracks; both preview (`player/mask-tracking.ts`) and export (`clip_eval::masks::apply_tracked_affine`) sample them. Tracking confidence (inlier count) is surfaced in the tracker status line. |
| Adjacent (not a substitute) | `panels/rotoscope/rotoscope-panel.tsx` offers MediaPipe "Auto Mask Frame / All Frames" plus brush refinement, but it bakes a matte into a CUT-OUT CLIP - it is not a temporal mask on the source, and the AI tool docs state the boundary explicitly (`ai/tools/mask-tools.ts`). Not a tracking path for the canonical mask model. |
| Mask Intelligence foundation | `rust/export/crates/mask-intel` (`ner-mask-intel`) defines the typed asset contract ahead of AI: `MaskAsset` / `MaskSource` (geometry, segmentation prompts, paint, tracked, matte sequence, composite), `MatteFrame` (R8/R16F soft alpha), `MatteFrameProvider` (timestamp-aware resolve), `MaskRegistry` (reference sharing across effects), `MatteStore` (persistent per-frame files) and `MatteCache` (revision-keyed, selective invalidation). Neural inference (ONNX/VOS) is intentionally not a dependency yet - the model backend is a feasibility-gated follow-up. |
| Matte-backed masks (Phase 2) | Each mask entry may carry an optional `MatteInput` (`evaluation/src/types/mask.rs`). Wire fields are additive (`clip_eval/masks.rs::parse_matte_input`): `matteSetId` (or `matteSet`), optional `matteAssetId` / `mattePtsUs`, `matteWidth`/`matteHeight`/`matteFormat` (`r8`/`r16f`), `matteAlpha` (`coverage`/`inverted`), `missingMatte` (`fail` default / `transparent` / `opaque`). The matte replaces only RAW shape coverage; opacity, inversion and combine mode then apply exactly as for geometry. Resolution happens once per stack (`ResolvedMaskStack::new`), so a missing frame fails before any pixel pass and a dimension/format mismatch is an error, never a rescale. The render graph carries it on `MaskParams.matte`; the CPU samples `MatteFrame::sample_norm` and the GPU uploads R8/R16F then bilinear-samples with the same `n*(size-1)` mapping. `RenderPipeline::set_matte_provider` installs one provider on both backends, so a matte set serves several effects. |
| Matte limitations | No AI/segmentation producer ships in this milestone: mattes are supplied by the host through `MatteFrameProvider` (`InMemoryMatteProvider` in tests). `mattePtsUs` defaults to clip-local evaluation time; mapping clip time to source time is the producer's responsibility. The browser preview keeps rendering the geometry path for matte entries (visual divergence is expected until it consumes mattes). CPU clip masks sample at pixel corners and the GPU shader at pixel centers - a pre-existing half-texel lattice difference at hard matte edges; interior coverage agrees within sRGB rounding (`renderer/src/tests/matte_mask_tests.rs`). |

## Optical flow

Donor renders optical-flow-labeled path as frame blending
(`filmcraft-main/crates/render/src/lib.rs:582`). Never represent blending
as genuine flow. True flow (estimation + interpolation over temporal
frames) is a separate typed interface, not yet implemented.
