# ADOPTION MATRIX (authoritative — Phase 1 deliverable of FINAL_PLAN_FOR_INTEGRATION.md)

Generated counts are machine-reconciled (`python tools/gen-donor-matrix.py` →
`docs/20_SUBSYSTEM_SPECS/integration/DONOR_MATRIX.json`). Fidelity verdicts are from direct donor-vs-host
source comparison this turn, not registry counts. A name in a registry is not
proof of functionality.

## Reconciled counts (no more contradictions)

| Measure | Count | Source of truth |
|---|---|---|
| Donor effect ids (deduped, incl. VR/immersive) | 125 | `filmcraft-main/crates/project/src/effect{,/vfx}.rs` |
| Donor transition ids (incl. `_legacy` aliases) | 112 | `filmcraft-main/crates/project/src/vtransition.rs` |
| Donor audio ops | 55 | `filmcraft-main/crates/project/src/effect/audio.rs` |
| Host effect registry rows | 97 | `octavius-core/src/effects_registry.rs` + `VIDEO_EFFECTS` (TS asserts 97) |
| Host transition panel entries | 67 | `VIDEO_TRANSITIONS` |
| Host renderable transition kinds | 71 | `SUPPORTED_TRANSITION_KINDS` (evaluation/types.rs) |
| Host verified transition kinds | 69 | `VERIFIED_TRANSITION_KINDS` |
| Host CPU-implemented transitions | 32 | `CPU_IMPLEMENTED_TRANSITION_KINDS` |
| Donor transitions that are legacy aliases | 8+ | fold into base kinds, not separate adoptions |

Why the transition numbers differ: 112 donor ids include legacy aliases and
families never paneled (Lights & Blurs 16, Text 2); 67 is the panel; 71/69/32
are renderer capability tiers. They measure different things.

## Matrix statuses (`docs/20_SUBSYSTEM_SPECS/integration/DONOR_MATRIX.json`)

59 complete-vendored · 13 protected-working · 49 missing-adoptable ·
3 donor-alias rows · 1 registered-noop.

## Fidelity fixes landed this turn (Phase 2a)

- Noise grain hash is now verbatim donor `hash3` (`effects.rs:80-86`): the
  plane seed adds to the frame index before the mix. Same family, now the same
  pattern. `renderer/src/vendor/color.rs:182`.
- Rounded-crop border is now `lin(cv(border_color))` (`distort.rs:395`):
  0-255 sRGB normalized then linearized before compositing into the linear
  buffer. Previously raw sRGB rendered too bright (and 255x overshoot at
  defaults). `vendor/rounded_crop.rs`.
- Luma-key now ramps on the encode of the linear luma
  (`linear_to_srgb(luma709(linear))`, `effects.rs:335`), not luma-of-encoded.
  Identical on neutrals, correct on saturated colors (red 0.50 vs 0.21).
  `lib.rs:apply_luma_key`.
- Ultra-key now runs the full donor spill + color-correction stage
  (`vfx/color.rs:324-351`): range-blended limit, desaturation around
  post-spill luma, luma compensation, CC hue/sat/lum — plus matte contrast
  (`:319-322`). 8 new params (donor ids/defaults), 8 new panel controls,
  3 new unit tests. `vendor/keying.rs`, `lib.rs:apply_ultra_key`.
- Verified NO change needed (enc/dec cancels on display, traced end to end):
  alpha-adjust mask-only grey, ultra matte output grey.
- Tests: `ner-renderer` 200 passed (196 + 4 new), `ner-evaluation` green,
  TS `effect-panel-contract` 6/6 green.

## Conventions established (Phase 3, in progress)

- `[Rust]` label: `RUST_ADOPTED_EFFECT_KINDS` in `video-effects.ts` marks the
  81 non-`fi-*` panel kinds (every kind whose renderer runs vendored donor
  math). The 16 `fi-*` CSS-FX approximations stay unlabeled. Audio set is
  defined empty — no audio DSP is Rust-adopted yet, so no audio labels.
- Adopted Transitions panel: NOT YET BUILT. Divergent transitions (star,
  page-peel, cross-zoom) must be fixed or renamed before paneling under donor
  names. Missing families: Lights & Blurs (16), Text (2).

## Remaining gaps (checklist order)

1. Phase 2b: distort param exposure (magnify shape/feather/opacity/mode,
   spherize center, mirror center, offset blend, turbulent kind/seed/pinning);
   edge-sampling convention (transparent vs clamped); star/peel/zoom fixes.
2. Phase 4: disabled FilmImpact groups + missing utility/tool/stylize/VR —
   vendor real kernels per the established pattern, enable only when verified.
3. Phase 5: audio DSP — chorus/flanger/phaser (preview graph exists in
   webaudio, export `ner-audio` refuses loudly), then convolution/studio
   reverb, multitap/analog delay, multiband/tube compressor, graphic/scientific
   EQ per matrix `missing-adoptable` audio rows.
   **(2026-11-09: SUPERSEDED — all of the above are implemented in hand-written
   Rust inside `ner-audio` (`rust/export/crates/audio/src/rack/`): chorus/flanger/phaser
   (`modulation_and_filters.rs`), multitap/analog delay (`time_effects.rs`), multiband and
   tube compressors, graphic EQ (31-band), scientific filter, convolution reverb (export,
   `Reverb`) and streaming `ReverbLive` (live), delay, de-esser/de-hum/de-click,
   speech-focus, saturation. None of this is FilmCraft-adopted; the matrix above is a
   donor-adoption ledger, not the DSP state of the tree.)**
4. Phase 6: shared temporal frame-access (neighbor frames + analysis cache) →
   remap Nearest/Blend/Flow (donor "optical flow" is blending — do not
   mislabel), reverse playback.
5. Phase 7: mask tracking writing mask keyframes; wire Previous/Next/Play/Track
   /Settings; track-matte needs second-layer input (separate path).
6. Phase 8: stabilizer/reframe on the same infra (auto-align is single-frame
   bbox, not reframing); VR needs 360 plumbing.
7. Final: integrated MP4 proof per adopted item
   (add → tweak → keyframe → mask → preview → export → compare).
