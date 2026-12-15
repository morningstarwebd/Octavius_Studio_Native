# TXT-021 — N5 investigation: preset animation evaluator routing bypass

**Status: INVESTIGATION COMPLETE. No correction implemented (separate
authorisation required).** Protocol `TXT-018_PROTOCOL.md`. Identity at
investigation: `6fda2109ff7a` frozen (contracts-only diff from
`ea3f5ff9d581`); repro tests added after freeze (identity re-recorded at
close — see ledger).

## Root cause (proven by reads + RED repro)
1. Applier writes ONLY gallery shape:
   `animations:{in:{name:entry},out:null,loop:null}` + `animDurationMs`
   (`caption-template-apply.ts:244-253`). Legacy `animation`/
   `animationDuration` keys are never written (TXT-002 retired them).
2. `AnimationConfig::from_clip` (`animation_eval/config.rs:54-94`):
   `gallery = Some(...)` whenever the `animations` OBJECT exists (even
   all-null); template kind/duration come only from legacy keys
   (`:96-110`, defaults none/200ms).
3. `evaluate_word_animation` (`typography_eval/builder.rs:713-716`):
   `if let Some(gallery) = config.gallery { return evaluate_gallery_word(...) }`
   — template evaluator unreachable for every applier-produced clip.
4. `resolve_gallery_animation` (`animation_eval/styles.rs:33-71`, 32 keys)
   contains NO corpus names → `None` → `FrameStyle::STATIC`
   (and gallery `WordAnimState.blur` hardcoded 0.0, `builder.rs:834`).

## RED reproduction (isolates routing)
`typography_eval/tests.rs` trio (this slice, test-only):
- `txt021_applier_shaped_softfocus_animates_repro` **FAILED** —
  `anim_opacity=1` (static) at t=100ms/400ms entry, expected <1 with blur>0.
- `txt021_legacy_shaped_softfocus_animates_control` PASS — same
  animation via legacy shape animates (evaluator capable).
- `txt021_applier_shaped_fadein_animates_via_gallery_control` PASS —
  applier shape with gallery-known name animates (shape itself fine).
Full suite: **385 passed / 1 failed** (only the intentional repro),
exit 101 (`evidence/TXT-021-rust-eval-full.log`).
Cause is routing + alias absence — not the evaluator, not the applier
shape generically, not serialization (details bag verified verbatim in
fixture construction matching applier output).

## Affected-name inventory
Template union 12; corpus-used 10. Per name — Gallery alias? /
Rust template evaluator? / TS frame switch? / TS canvas tile?
| Name | Gallery | Template | TS switch | Canvas |
|---|---|---|---|---|
| none | — (STATIC correct) | ✓ | — | — |
| fadeIn | ✓ fadeIn | ✓ | ✓ (impact easing) | ✓ |
| slideUp | ✓ slideUp | ✓ (30px) | ✓ (60px flow) | ✓ |
| scalePop | ✗ STATIC | ✓ easeOutBack | ✗ {} | ✓ linear |
| bounce | ✗ STATIC | ✓ easeOutBounce | ✗ {} | ✓ |
| pulseGlow | ✗ STATIC | ✓ | ✗ {} | ✓ scale-only |
| wordReveal | ✗ STATIC | ✓ blur+opacity | ✗ {} | ✓ opacity-only |
| karaoke | ✗ STATIC | ✓ | ✗ {} | ✓ |
| typeIn | ✗ STATIC | ✓ opacity | ✗ {} | ✗ static |
| slideUpImpact | ✗ STATIC | ✓ | ✗ {} | ✗ static |
| staggeredLineReveal | ✗ STATIC | ✓ | ✗ {} | ✓ (xPos-mutation defect) |
| softFocus | ✗ STATIC | ✓ blur+scale | ✗ {} | ✓ linear |

8 of 10 corpus-used names are STATIC in Rust evaluation for
applier-shaped clips; fadeIn/slideUp animate but under GALLERY semantics
(whole-text in/out/loop phases, impact/flow easings, 60px slide) that
differ from template semantics (plain fade, 30px slide, frame-quantised
per-word). Even the "working" two are not template-faithful.

## Preview vs export paths (same clip, applier-shaped)
- TS dock CaptionPreview: **no animation code at all** (grep 0 hits,
  spot-verified) → settled/static for every name.
- TS anim cards: gallery 12 only (wall-clock RAF); corpus names never
  iterated. TS preset canvas tiles: linear approximations, 2 static.
- Rust native preview + export share evaluation: routing above →
  corpus STATIC; fadeIn/slideUp via gallery. Legacy-shaped saved clips
  DO animate in Rust (template) while TS dock still static →
  preview≠export for legacy clips too (opposite direction).
- N6 double-fold (anim_* × dynamic) sits downstream — interaction with
  any routing fix must be decided in the correction slice (out of scope here).

## Existing coverage of the integrated path
- `caption_animation_is_frame_based_and_settles` (typography_eval tests):
  legacy shape only. `word_animation` unit tests: evaluator direct.
  `animation_eval` tests (35): gallery config/resolve/frame direct —
  zero corpus names (grep). Gallery dynamic tests: gallery names.
  TS `bodoni-radiance-template`: applier patch SHAPE only.
  Goldens: settled samples only (D14).
**No pre-existing test routes an applier-shaped corpus clip through
layout/evaluation.** The txt021 trio is the first.

## Proposed minimal correction (NOT implemented — needs authorisation)
**Option A (recommended): precedence-by-resolvability in
`evaluate_word_animation`** (`typography_eval/builder.rs:713-716`):
enter gallery branch only when the gallery config actually resolves
(in/out/loop name resolves via `resolve_gallery_animation`, or
per-word indices present); otherwise fall through to template
evaluation with entry = `animations.in.name`, duration =
`animDurationMs ?? animationDuration ?? 200`, stagger =
`perWordStaggerMs` (already shared). Preserves today's behaviour for
gallery-known names and both-shape clips; corpus names reach the
template evaluator (incl. blur channel gallery cannot express).
**Option B:** config-level fallback in `from_clip` (template.kind :=
in_name when gallery unresolvable) — equivalent effect, different seat;
choose one seat, not both.
Rejected: applier dual-writing legacy keys (two owners; gallery
precedence still blocks); extending gallery alias/FrameStyle with
corpus semantics (duplicates evaluator, no blur channel, constant drift).
Risks to pin in correction slice: both-shape clips (certification
fixture carries both — gallery must still win when resolvable);
in_name=null all-null animations object (today blocks template —
new behaviour would template-evaluate "none" = settled, equivalent);
N6 dynamic fold interaction; TS-side static dock/cards remain separate
defects (D10 TS half) not fixed by Rust routing.

## Required tests for the correction slice (when authorised)
1. txt021 trio green (applier-corpus animates; controls unchanged).
2. Per-name mid-animation assertions for all 8 affected names
   (opacity/scale/offset/blur channels per template constants).
3. Both-shape precedence pin (gallery wins when resolvable).
4. Settled-state regression (post-animation values identical) +
   full ner-evaluation + golden 62/62 (settled samples must not move).
5. Export-path frame evidence (mid-animation frame from exported MP4
   differs from settled) — runtime leg, per protocol.

## Dimension states (investigation slice)
Source FAIL (routing proven) · Unit FAIL-by-design (1 intentional RED
repro; 385 pass) · Contract/golden unchanged (not re-run needs no regen;
suite unaffected — settled samples) · Integration FAIL reproduced ·
Browser/native/visual/export/perf NOT TESTED in this slice (prior
campaign evidence stands, labelled). N6/N9/migration untouched.
**STOP: implementation awaits separate authorisation.**
