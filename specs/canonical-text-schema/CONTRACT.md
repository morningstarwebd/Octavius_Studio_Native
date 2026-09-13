# Canonical Text Schema — Container Contract (F3 Decision)

**Status: CLOSED — decided 2026-08-22, enforced by `tests/tests/canonical_contract_test.rs`**

## Question

Should clip-level box/background properties be represented on per-word
canonical entries?

> Do not change either side just to make 71/71 green. Establish the semantic
> contract first.

## Evidence gathered

1. **DOM preview** (`caption-word-renderer.tsx`): clip-level background is
   painted **per-container by default** (one box behind the block; per-line
   in `stackedLines`/`doubleLine`). Word-level boxes appear only through
   explicit `wordBoxes`/`wordBackgrounds` overrides or the
   `singleWordPunch`/`bubbleHighlight` fallback that deliberately copies the
   container color onto sibling words.
2. **Canvas renderer** (`canvas-renderer.ts`): collapses uniform word
   backgrounds into a single container rect; draws separate word rects only
   when word colors differ (i.e., overrides).
3. **TS canonical evaluator** (`caption-word-evaluator.ts:
   resolvedWordToCanonical`): emits word-level `backgroundColor` gated on
   `boxBackgroundEnabled || explicit override`; a bare legacy
   `backgroundColor` stays null on words (container-only).
4. The native renderer collapses the same way (`caption_group_box` path);
   canonical emission is independent of that rendering optimization.

## Decision

The canonical schema describes **resolved state**, with two distinct
property families:

### 1. Glyph paint → materialized on every word

`stroke`, `glow`, `shadow`, `fillGradient` are carried identically on
`canonicalTypography` AND every `canonicalWords[i]`.

Rationale: rendering is per-glyph/per-word. Consumers must be able to paint
any word without re-deriving inheritance rules. Uniformity across words is
the normal case and is cheap (repeated values).

Sources (identical chains on both levels):
- stroke: `effects.stroke.layers[0]` when enabled; else `borderWidth`/`borderColor`
- glow: `glow{enabled,...}` or `effects.glow.layers[0]`
- shadow: `boxShadow2` **only when `enabled === true`** (preview switch);
  else legacy `boxShadow`
- fillGradient: `textGradient.enabled`
- letterSpacing: effective value (per-word override > clip value;
  `retroPixel` forces 2px when unset — mirrors the DOM preview's
  `resolvedLetterSpacing`). Word width includes `len × letterSpacing`
  (CSS applies spacing after every character).

### 2. Box/background → word-scoped only when actually word-scoped

Word entries carry `backgroundColor`/`backgroundOpacity`/`borderRadius`/
`padding`/`border`/`backgroundGradient` **only when**:
- `boxBackgroundEnabled === true` (caption box feature on), or
- an explicit per-word `wordBoxes`/`wordBackgrounds` entry exists for that index,
- and the resolved color is not `"transparent"`.

A bare legacy `backgroundColor` is **container state**: it surfaces on
`canonicalTypography.backgroundColor` only; words stay null. Forcing it into
words would contaminate the schema just to satisfy a representation.

Caption box keys (`boxColor`, `boxOpacity`, `boxRadius*`, `boxPadding*`,
`boxBorder*`, `boxStyle`, `boxShadow2`) never surface at the typography
level — with one exception: `boxGradientType` →
`canonicalTypography.backgroundGradient` (both sides agree).

### 3. Typography level mirrors legacy text keys only

`backgroundColor`, `backgroundOpacity`, `borderRadius`,
`padding`/`containerPaddingX/Y`, `boxShadow` map straight onto
`canonicalTypography`. Everything else derives from rule 1 and the single
gradient exception above.

### Renderer independence

The native renderer may collapse uniform word boxes into one container rect
(`caption_group_box`) — visual equivalence is preserved. Canonical output
remains per-word resolved regardless of that optimization; the renderer must
not dictate canonical shape.

## Implementation

| Side | Location |
|---|---|
| TS reference | `caption-word-evaluator.ts:resolvedWordToCanonical`, `tests/helpers/canonical-parity-utils.ts:typographyInputFromDetails` |
| Rust typography level | `crates/evaluation/src/canonical.rs:typography_to_canonical_with_details` |
| Rust word level | `crates/evaluation/src/word_resolve.rs:glyph_paint_from_details` + `word_box_state_from_details` |
| Regression gate | `native-export-runtime/tests/tests/canonical_contract_test.rs` (4 cases) |
| Parity gate | 71/71 fixture samples + 30/30 caption templates |

## Consequence

F3 closed. There are no remaining typography-attributable parity failures.
Do not reopen this decision without new preview-semantics evidence.
