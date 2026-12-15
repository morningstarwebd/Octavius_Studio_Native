# TXT-023 — N6 investigation: gallery double-fold producers & TXT-022 exposure

**Status: INVESTIGATION COMPLETE. No implementation changes (test-module
characterization only). Separate authorisation required for correction.**
Identity frozen at intake `f161f116308a` (contracts-only diff from
`1f1ca746936f`); close identity in ledger.

## Producers and fold (source-proven by reads)
- **Producer A** — layout `anim_*`: `evaluate_word_animation`
  (`typography_eval/builder.rs`, TXT-022 resolvability routing) via
  `evaluate_gallery_word` (whole/per-word) or template evaluator.
- **Producer B** — `dynamic`: `evaluate_dynamic` called
  **unconditionally** for every text clip (`clip_eval/typography.rs:236-242`);
  early-returns only when no `animations` names AND no word entry
  (`gallery.rs:405-411`); otherwise `typo.dynamic = Some(state)` even when
  every name is unresolvable (identity defaults,
  `types/typography.rs:86-133`). Container/per-word values active only
  when `resolve_gallery` resolves the phase name (`gallery.rs:431,447,464,533`).
- **Fold** — `text_renderer/pipeline.rs:157-205`: opacity =
  clip×anim×(ws×container); scale/rotation/offsets similarly composed.
  The renderer cannot tell which producer ran (struct doc admits this,
  `types/typography.rs:70-72`).

## Fold matrix: shape × routing state (source proof + runtime pins)
Runtime pins: `txt023_*` 7/7 PASS (`TXT-023-char2.log`) +
txt021/txt022 layout pins (N5 regression exit 0). "Effective" = non-identity
values on a channel.

| Shape | Pre-TXT-022 | Post-TXT-022 (current) |
|---|---|---|
| Gallery-resolvable whole-text (fadeIn applier) | A gallery active + B container active → **DOUBLE-FOLD** | **unchanged DOUBLE-FOLD** |
| Gallery per-word-targeted (`animatedWordIndices`) | A listed active + B listed active (+container) → **DOUBLE on listed words** | **unchanged** (targeted stays gallery) |
| Corpus-fallback (softFocus applier) | A STATIC + B Some(identity) → **no effective fold** | A template active + B Some(identity) → **SINGLE effective fold** |
| Legacy (`animation` key only) | A template active + B None → **SINGLE** | **unchanged SINGLE** |
| Both-shape resolvable (fadeIn + legacy) | A gallery + B gallery → **DOUBLE** (legacy ignored by both) | **unchanged DOUBLE** |
| Both-shape unresolvable (softFocus in + legacy) | A STATIC + B identity → none effective | A template(in_name) + B identity → **SINGLE effective** |
| Typewriter (gallery) | A STATIC-by-design + B reveal cuts → single effective (dynamic only) | unchanged |
| Flip/flipEntry (gallery) | A rotation+opacity active + B degraded fade → composed; opacity DOUBLE, rotation single | unchanged |
| No animation | A static + B None → **NO-FOLD** | unchanged |

**Answer to the exposure question:** TXT-022 changed exposure ONLY for
corpus-fallback shapes — from no-effective-fold (static×identity) to
single-effective-fold (template×identity). It did **not** create or remove
any double-fold: Producer B was not touched by TXT-022, and every
double-fold shape (gallery whole/per-word, both-shape resolvable, flip
opacity) is byte-identical in routing before/after. Producer B still
*executes* for corpus shapes post-fix (Some(identity) — runtime-proven by
`txt023_dynamic_corpus_softfocus_present_but_identity`), but multiplies by
1.0: execution ≠ effective fold. Both distinctions recorded per protocol.

## Runtime proof (this slice)
- Dynamic producer: corpus=Some(identity), fadeIn=active container,
  legacy=None, both-shape active, per-word listed active, typewriter cuts
  present — 6 gallery tests PASS.
- Layout producer: per-word targeted listed-only pin PASS
  (`txt023_layout_…`); txt021/txt022 suites exit 0 (N5 intact, untouched).
- Full ner-evaluation **398 lib + 110 PASS** exit 0; golden **62/62**
  exit 0 unchanged (`TXT-023-*.log`).

## Pixel-level impact: NOT TESTED
No renderer pixel measurement was run in this investigation. Source proof
shows opacity channels multiply (e.g. mid-fadeIn ≈ x·x), offsets add —
measurable pixel difference is *predicted* but unmeasured. Correction
slice must include a text_renderer harness measurement (render same clip
mid-frame with dynamic present vs suppressed; compare pixels) before any
visual-impact claim.

## Proposed minimal correction (NOT implemented — needs authorisation)
**Single-producer rule at the clip_eval seat:** skip `evaluate_dynamic`
when Producer A already consumed the gallery config — concretely, when
`AnimationConfig.gallery` is present AND (per-word-targeted OR any phase
name resolves) — EXCEPT the two channel-gap families Producer A cannot
express: typewriter reveal cuts (A is STATIC no-op for typewriter) and
flip/flipEntry degraded-fade+warning semantics (A emits 2D rotation).
Resolvability predicate must be ONE shared helper (animation_eval) used
by both builder routing and this gate — no duplicated tables (drift risk
that caused N5-class bugs). Corpus-fallback/legacy shapes: dynamic is
already identity/None → skipping changes nothing (asserted by pins).
Rejected: renderer-seat dedup flag on EvaluatedTypography (plumbing
through render-graph for a producer-side decision); removing Producer B
wholesale (typewriter cuts + 3D warnings are dynamic-only today).
Required correction-slice tests: per-shape fold-count pins become
single-fold assertions (fadeIn mid: final opacity == single-producer
value), typewriter cuts preserved, flip behaviour explicitly decided,
settled regression (golden 62/62 must NOT move — settled values are
identity-multiplied either way), pixel measurement pre/post.

## Dimension states
Source FAIL (double-fold proven for gallery shapes) · Unit PASS
(characterization pins green; they document current behaviour) ·
Contract PASS (golden 62/62 untouched) · Integration PARTIAL (producer
execution runtime-proven; end-to-end pixel NOT TESTED) · Browser/native/
visual/export-fidelity NOT TESTED · Performance NOT TESTED.
N5 intact (no reopening). N9/migration untouched.
**STOP: correction awaits separate authorisation.**
