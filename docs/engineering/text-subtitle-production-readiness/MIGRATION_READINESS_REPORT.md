# Migration Readiness Report

Date: 2026-12-07 · Branch `gstreamer` · HEAD `b4c943ded` · No Git operations; no project data modified.

Evidence: source inspection of the current tree; runtime results only for the commands in §8. The full caption lifecycle is **not** verified.

## 1. Property inventory (legacy representations)

Storage prefix `details.` unless noted. All are index-keyed maps unless stated.

| Group | Properties | Read paths | Write paths | Preview consumer | Native/export consumer | Identity dependency | Semantic comparison |
|---|---|---|---|---|---|---|---|
| Typography | `wordColors`, `wordWeights`, `wordFontStyles`, `wordFontFamilies`, `wordSizes`, `wordLetterSpacings`, `wordWordSpacings`, `wordTextTransforms`, `wordTextAligns`, `wordDecorations` | `subtitle-edit-panel.tsx` resolvedDetails; `caption-preview.tsx`; `typography_eval` | `subtitle-edit-panel.tsx` updateProp; template apply clears | CaptionPreview | `word_resolve.rs`, `typography_eval` | Yes: index → word | Yes |
| Fill | `wordGradients` | CaptionPreview; export fill resolution | updateProp; template apply | CaptionPreview | `TextGradient` | Yes | Yes |
| Geometry | `wordXs`, `wordYs`, `wordRotations`, `wordScales`, `wordOpacities` | CaptionPreview; export word layout | updateProp; template apply | CaptionPreview | `WordLayout` | Yes | Yes |
| Background | `wordBackgrounds` (per-word box object) | CaptionPreview; export `WordBox` | updateProp; template apply | CaptionPreview | `word_box.rs` | Yes | Yes |
| Effects | `wordShadows`, `wordGlows`, `wordStrokes`, `wordOutlines` | CaptionPreview; export effect resolution | updateProp; template apply | CaptionPreview | `word_resolve` canonical effects | Yes | Yes |

Non-map aliases (same property, competing carriers):

| Property family | Carriers | Notes |
|---|---|---|
| Glow | `details.glow` ↔ `details.effects.glow.layers` ↔ `wordGlows` | Legacy flat object vs layered canonical |
| Shadow | `details.boxShadow` ↔ `details.effects.shadow.layers` ↔ `details.boxShadow2` (box) ↔ `wordShadows` | Three different meanings for "shadow" |
| Stroke | `details.borderWidth/borderColor` ↔ `details.effects.stroke.layers` ↔ `wordStrokes` | |
| Outline | `details.effects.outline.layers` ↔ `wordOutlines` | No legacy flat outline |
| Background | `details.backgroundColor` ↔ `details.box*` ↔ `wordBackgrounds` | Box fill vs container fill |
| Gradient | `details.gradientEnabled/Type/Angle/Stops` ↔ `details.textGradient` ↔ `wordGradients` | Two text-gradient models |
| Transform | `clip.transform.*` ↔ `details.xPos/yPos/scaleX/scaleY/rotation/anchor` | Clip field vs detail bag |
| Opacity | `clip.transform.opacity` ↔ `details.opacity` ↔ `wordOpacities` | |
| Animation | `details.animation` ↔ `details.animations.{in,out}` ↔ template `animation.entry` | Three shapes |
| Words | `details.words` ↔ `clip.metadata.words` | Duplicated timing list |
| Caption records | `Project.captions` ↔ caption clips on caption tracks | `Project.captions` has no editor writer found |

## 2. Synthetic fixture inventory

`apps/editor-ui/tests/fixtures/caption-migration/legacy-captions.ts` (every key verified in current source):

1. `basic-caption` — flat styling, colors, border, width.
2. `complex-typography` — font, weight, style, decoration, transform, spacing, text gradient.
3. `multi-word-overrides` — all 21 word maps populated (including effect maps and per-word box).
4. `repeated-words-ambiguous` — two identical words with identical timing.
5. `mixed-animations-karaoke` — `animation`, `animations.in/out`, karaoke colors, stagger.
6. `gradient-background-transform-aliases` — legacy gradient, box gradient/glass fields, glow, box shadow, `xPos/yPos/scale/rotation/anchor`, layered effects, template id.
7. `missing-and-unknown-fields` — unknown nested keys, empty map.
8. `malformed-legacy-data` — non-numeric font size, non-integer/negative/out-of-range map keys, invalid line break.
9. `LEGACY_CAPTION_PROJECT` — 2 caption tracks and 3 caption clips for multi-track checks.

## 3. Identity confidence rules

`assignWordIds` now returns `matchConfidence` per word:
- `confident` — unique best evidence (text + shift-adjusted overlap, or position when untimed).
- `ambiguous` — at least two candidates tied on evidence. A deterministic id is still assigned (same position, else earliest), but callers must treat the override as questionable.
- `unmatched` — no sufficient evidence; a fresh id is allocated that can never collide with a live or deleted id.

Rules: one id per live word; ids never reused; deleted ids reserved forever; punctuation changes are conservative (new identity); case and NFC-equivalent changes match; uniform shifts require ≥2 agreeing pairs.

## 4. Semantic-preservation coverage

`compareCaptionSemantics` compares every key recursively; ignored by default only `migratedFrom`, `migrationNotes`, `updatedAt`, `savedAt`. `legacy` is compared unless a caller explicitly ignores it. The 30-field matrix test covers text, words, line breaks, typography, fill/gradient, box, effects, two word maps, animation(s), transform aliases, opacity and template id.

The harness (`caption-migration-harness.test.ts`) asserts per fixture: every legacy map entry is accounted for exactly once; non-map and unknown fields survive; deleted-word overrides land in `legacyUnmatched`; reordering keeps overrides on the same word; repeated migration is idempotent; malformed maps never throw or lose entries; multi-track project objects are never mutated.

## 5. Migration failure and recovery design

| Condition | Behaviour |
|---|---|
| Invalid input (details not an object) | No migration; preserve bytes; report path; editor opens old data |
| Unsupported/newer schema version | Read-only preservation; never downgrade or drop fields |
| Partially migrated data | Detect `schemaVersion` + remaining legacy keys; merge idempotently; legacy retained until canonical equivalence is proven |
| Duplicate identities | Fail closed to `legacyUnmatched`; never guess which word owns the style |
| Conflicting aliases | Keep both; canonical wins at read; legacy retained with a warning naming both paths |
| Interrupted persistence | Write only through the existing candidate/atomic save (VCS publication gate); never in-place; a failed save leaves the original project untouched |
| Rollback/recovery | Pre-migration project copy + migration manifest; original recoverable version remains in VCS/backup |

Never overwrite the only recoverable copy: migration always produces a new version, with legacy data retained until an explicit retirement decision.

## 6. Performance measurements

Same machine, single run, synthetic data, ms per operation.

| Words | Greedy before optimization | Greedy after | Global after |
|---|---|---|---|
| 25 | 0.324 | 0.174 | 0.670 |
| 50 | 0.545 | 0.356 | 0.925 |
| 100 | 2.319 | 0.411 | 3.333 |
| 250 | 8.427 | 2.764 | 17.172 |
| 1000 | 127.722 | 31.412 | 286.983 |
| 1000 dense-repeated | 105.843 | not re-measured | not re-measured |

Evidence-based optimization: normalize each word once outside the O(n·m) inner loop and remove per-pair object/array allocation. ~4× faster at 1000 words, ~5.6× at 100. Realistic captions (≤100 words) are now sub-millisecond. Memory: greedy O(n+m); global DP holds two O(n·m) numeric matrices (≈16 MB at 1000×1000), another reason greedy is the default. Pathological 1000-word single captions remain the stress case; typical captions are far smaller.

## 7. Commands and outcomes

```
node --import tsx --test tests/word-identity.test.ts tests/caption-migration-harness.test.ts
→ 37 tests · 37 pass · 0 fail

node --import tsx --test <14 caption/text files incl. both above>
→ 159 tests · 159 pass · 0 fail

npm run typecheck
→ clean (after fixing test-only typing)
```

## 8. Shared-contract preparation (G9 still open)

Caption-domain adapter design prepared, not implemented:
- `CaptionDomainAdapter` reads/writes a namespaced caption payload (`clip.details.caption` + word overrides), with `diff/merge/restore/validate/write` like the existing VCS adapters. It must not create a third store: it either owns the caption namespace of `clip.details` or reads `Project.captions`, never both.
- Required from the state-machinery owner: (1) model slot and schema marker; (2) semantic command variants with one-undo batches; (3) Rust undo authority + revision/ack contract; (4) keyframe property-path aliases; (5) publication-gate validation hook; (6) confirmation that `clip.details` stays transport until migration; (7) Rust→TS DTO sync; (8) ownership of `snapshot-validator` and the `TextRenderIR` input contract.

## 9. Remaining blockers

1. G9 single-ownership decision (state-machinery workstream).
2. Authorized representative project fixtures (only synthetic data used).
3. Rust caption/typography suites not executed in this session.
4. No preview/export parity harness for caption styles yet.
5. No persistence round-trip (no project opened or saved).
