# TXT-024 — N6 correction: single-producer gate at clip_eval

## Safeguards executed before code (in recorded order)
- **S1 Producer-A consumption** (builder.rs:723-741 pre-fix): gallery iff
  per-word-targeted OR any phase name `resolve_gallery_animation`
  (styles.rs:33-71) resolves; else template fallthrough (TXT-022).
- **S2 Resolver equivalence**: A-table (styles, 32 keys) vs B-table
  (`resolve_gallery` gallery.rs:183-205, 40 keys→13 Modes) differ by
  7 B-only loop/shake names — helper built ONLY on the two existing
  resolver fns, equivalence pinned by enumeration test over both tables
  + corpus 12 + edge values × targeted on/off (`txt024_gallery_route_*`).
  STOP condition not triggered: equivalence holds by construction
  (same fns) and by enumeration.
- **S3 Exceptions from source**: typewriter (A STATIC no-op vs B reveal
  cuts gallery.rs:498-519) and flip/flipEntry (B degraded fade +
  `gallery-3d` warning, `parity_verified:false` gallery.rs:153-164)
  keep Producer B.

## Correction
- `animation_eval/pipeline.rs`: `GalleryRoute` +
  `gallery_route(config)` — `GallerySkipDynamic` (A consumed gallery,
  no exception), `GalleryKeepDynamic` (A consumed + typewriter/flip
  exception), `TemplateFallback(Option<String>)`.
- `typography_eval/builder.rs`: branch replaced by route consumption
  (behaviour-identical to TXT-022 predicate; entry override preserved).
- `clip_eval/typography.rs`: `evaluate_dynamic` skipped ONLY on
  `GallerySkipDynamic`. Renderer fold untouched (no dedup seat).
- Execution-vs-effective-fold distinction preserved: corpus shapes keep
  Producer B executing with identity values (asserted in tests).

## Red→green evidence
- RED pre-fix: gate tests 4 fail (fadeIn/per-word/both-shape dynamic
  present; pixel differs) / 4 pass (corpus identity, legacy None,
  typewriter kept, flip kept) — `TXT-024-red.log`; helper tests compile-RED.
- Post-fix: **txt024 10/10 PASS** incl. pixel test (mid-fadeIn gated
  render == dynamic-cleared single-producer render, ≠ settled);
  full ner-evaluation **408 lib + 110 PASS**; golden **62/62 PASS
  unchanged**; phase0 PASS.
- Existing expectation updated (approved semantics change, contract
  allowed-paths amended mid-slice per TXT-017 precedent):
  `typography_e2e_test.rs` L2 asserted Producer-B container opacity —
  now asserts Producer-A `anim_opacity` progression
  (f1=0.4876, f4=1.0, f8=0.9201) + dynamic skipped. L4/L6 unchanged PASS.

## Dimension states
Source PASS · Unit PASS · Contract PASS (golden untouched 62/62) ·
Integration PARTIAL (evaluation+render harness proven; dedicated
exported-frame pixel diff NOT TESTED) · Browser/native NOT TESTED ·
Visual not_verified (harness alpha equality is measurement, not visual
qualification) · Export regression PASS (phase0/typography_e2e),
fidelity NOT TESTED · Performance NOT TESTED.
N5 suites (txt021/txt022) green throughout, unmodified. N9 untouched.
