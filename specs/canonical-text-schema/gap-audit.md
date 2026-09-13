# Typography Export â€” Gap Audit

Baseline established on commit `c6d787dd` (2026-08-22, Windows, local GPU adapter).

## Capability matrix (technology Ã— status)

| Technology | Preview reference | Rust evaluator | Native renderer | Parity |
|---|---|---|---|---|
| Content / timing | `caption-layout.ts` | âœ… `typography_eval::parse_word_data` | âœ… | âœ… |
| Layout | `caption-layout.ts` | âœ… `layout_caption_ts_parity` | âœ… | âš  see F1/F2 |
| Word overrides | per-word maps | âœ… `word_resolve.rs` (~100 keys) | âœ… | âœ… |
| Caption karaoke animation | TS evaluator | âœ… `word_animation.rs` | âœ… (anim_* fields) | âœ… |
| Solid fill / stroke / shadow / glow / gradient / boxes | CSS via `styles.ts` | âœ… `text_render_ir.rs` | âœ… `text_renderer.rs` | âœ… |
| Geometry (block transform) | computed style | âœ… | âœ… CPU temp-buffer + GPU TRANSFORM | âœ… |
| **Gallery in/out/loop** (`animations.*`) | `css-keyframes.ts:405` + `AnimationOverlay.tsx:46` | âœ… **NEW** `typography/animation/gallery.rs` | âœ… **NEW** dynamic-state consumption in `render_text` | âš  golden JSON pending (P3) |
| **Per-word gallery entry** (`animatedWordIndices`) | `text.tsx:53-84` | âœ… **NEW** same module | âœ… | âš  pending (P3) |
| **Typewriter reveal** (`clipPath inset`) | `css-keyframes.ts` case `typewriter` | âœ… **NEW** `typography/reveal.rs` | âœ… pixel-exact column cut in `composite_glyph` | âš  pending (P3) |
| Handwriting (SVG stroke draw) | `HandwritingText.tsx` | âŒ DEFERRED | âŒ | capability gap (F4) |
| Degraded 3D modes (`flipEntry`, `flip`) | perspective rotateY | fade-only fallback + warning recorded in `TypographyDynamicState.warnings` | â€” | explicit degradation |

## Pre-existing failures at baseline (NOT caused by typography work)

Verified by stash-and-rerun on clean HEAD:

| Test | Baseline | After this work | Root cause |
|---|---|---|---|
| `canonical_parity_all_fixtures` | 0/71 | **53/71** | Was NOT font metrics (both sides use identical `lenÃ—sizeÃ—0.6` heuristics). Real cause: TS canonical evaluator placed caption words contiguously â€” no inter-word space â€” while native baked `space_advance` into positions. **RESOLVED**: space policy ported into `caption-word-evaluator.ts` (line width includes `(n-1)` gaps; word advance includes space), goldens regenerated via `CANONICAL_GOLDEN_WRITE=1`. Remaining 18 failures are a distinct family, see F3. |
| `caption_template_suite_resolves` | FAIL | improved (same family as above; residual = F3) | ditto |
| `golden_clip_transform_parity` | FAIL | FAIL | L5 backend: CPU canvas background alpha=255 vs GPU alpha=0 outside block â†’ bbox comparison counts background as painted. Environment/adapter-dependent. Not typography. |
| `e2e_torture_cpu_to_mp4`, `e2e_unsupported_project_rejected` | FAIL | FAIL | Not typography; pre-existing. |
| `gpu_unknown_transition_errors` | FAIL | FAIL | GPU env. |

### F3 â€” clip-level box properties vs per-word canonical emission (OPEN, contract decision)

Remaining 18 canonical failures (`composite/kitchen-sink`, `effects/multi-layer`,
`typography/{background-box, background-gradient, box-model, radial-gradient,
stroke-glow}`): Rust emits clip-level `backgroundColor`/`backgroundOpacity`
into per-word canonical entries while the TS golden writer leaves word-level
fields null (its registry maps these keys to *typography* level only). Same
class existed before this work (suite was 0/71). This is a canonical-contract
decision â€” which level owns box properties â€” and must be settled explicitly
(either TS writer gains the same propagation, or native stops emitting it),
then goldens regenerated once. Deliberately NOT changed silently here.

## Fixed during this work

1. **Layout bug** (`typography_eval.rs` `layout_caption_ts_parity`): line width excluded
   inter-word space advances while word positions included them â†’ centered/right-aligned
   lines mis-shifted by half the missing spaces. Now includes `(n-1) * (space_advance +
   word_spacing)` â€” matches the sibling `layout_with_style_full` path and flex-row
   centering semantics.
   - Fixes `layout_preserves_inter_word_space`.
2. **Space-policy parity** (`caption-word-evaluator.ts` layout block): ported the same
   inter-word gap model into the TS canonical evaluator so goldens encode the preview
   semantics (words separated, line centered including gaps). Goldens regenerated.
   - Canonical parity: 0/71 â†’ 53/71; all animation/layout/word-override families now pass.
3. **Test assertion fix** (`feature_coverage_test::coverage_cpu_text_opacity`): asserted
   buffer alpha for clip opacity, but the frame contract is opaque alpha=255; opacity
   manifests as blend luminance. Assertion moved to luma â‰¤130.

## F3 â€” CLOSED (contract decision, 2026-08-22)

F3 decomposed into six concrete mismatches, all resolved on the Rust side to
match the TS reference semantics (goldens untouched):

| Mismatch | Resolution |
|---|---|
| Rust added container box props (`boxColor` etc.) to `canonicalTypography` | `typography_to_canonical_with_details`: typography level mirrors legacy keys only |
| Rust propagated legacy `backgroundColor` into words | Word background gated: `boxBackgroundEnabled \|\| per-word override`, transparent-gated |
| Rust missed glyph paint materialization (`effects.stroke`/glow/`textGradient`) | `glyph_paint_from_details`: stroke/glow/shadow/fillGradient identical on T-level + every word |
| Rust mapped `boxShadow2` without requiring `enabled` | Explicit `enabled: true` required (preview switch semantics) |
| Rust missed word-level `border` when group box suppressed `word_box` | Canonical word state derived from details, independent of renderer suppression |
| retroPixel letter-spacing missing from TS canonical width (found via template suite) | Ported DOM-preview forcing (2px) into TS evaluator; word widths now `lenÃ—0.6Ã—fs + lenÃ—ls`; suite regenerated |

Decision documented in **CONTRACT.md**; regression-enforced by
`tests/tests/canonical_contract_test.rs`. Final parity state:

- `canonical_parity_all_fixtures`: **71/71**
- `caption_template_suite_resolves`: **30/30**
- `ner-evaluation` lib: 203/203

## Gallery engine verification (Validation 1)

- Fixture: `tests/fixtures/gallery/gallery_golden.json` â€” 24,354 grid entries
  ({40 names} Ã— {41 progress} Ã— {reverse} Ã— {impact Ã—3} Ã— {variability Ã—3})
  generated from the actual preview math by `scripts/generate_gallery_golden.ts`.
- Rust comparison: `crates/evaluation/tests/gallery_golden_test.rs` â€” full-grid
  PASS at 1e-9 tolerance (non-degraded modes).
- **Caught & fixed a real bug**: `GalleryStyle` derived `Default` gave
  `scale: 0.0`; fade/slide/typewriter frames would have collapsed words to
  nothing. Manual `Default` impl with identity scale.
- Degraded 3D family (`flipEntry`/`flip`) is classified, not compared:
  capability records keep `parity_verified: false` forever (tested).

## Real MP4 validation (Validation 3) â€” PASS

`tests/tests/typography_e2e_test.rs::typography_animated_text_full_chain_to_mp4`
exercises every typography technology in one project (text clip: font/fill/
stroke/shadow/glow layers + gallery fadeIn/fadeOut + per-word entry; caption
clip: timed karaoke words + word animation) and verifies the full chain:

| Stage | Evidence |
|---|---|
| L2 evaluated state | f1 opacity=0.488 (mid-fade-in), f4=1.000 (settled), f8=0.920 (fade-out); caption word active-state flips at word boundary |
| L4/L5 rendered pixels | luma f0=0 < f4=2,949,829 > f9=1,121,810 (fadeIn/fadeOut visible in encoded pixels); text+stroke+glow lights 8,333 px |
| L6 encoded MP4 | real MP4 written via ffmpeg mux (34,563 bytes, non-trivial) |

## CERTIFIED (2026-08-22)

Typography export is PRODUCTION-CERTIFIED. Certification fixture:
native-export-runtime/tests/fixtures/certification/typography/ (see its README.md).
Architecture frozen — new features plug into the existing pipeline.
## Full-suite final state

14/20 integration suites green; every remaining failure reproduced on clean
HEAD (`transition_parity_all_18` included â€” 2 GPU-env cases, not typography).
Typography-attributable failures reduced from "everything" to a single open
contract decision (F3, 18 samples).

## Known limitation vs goldens (F2 â€” superseded)

The earlier "font-metric divergence" hypothesis was disproven during
investigation: measurers are identical on both sides; the real cause was the
space-policy conflict above (now resolved).
