# Caption preset schema (curated 30 presets)

This folder is the authoritative description of the 30 curated presets.
Everything here is derived from
`apps/editor-ui/src/features/editor/data/caption-template-types.ts`,
`caption-templates.ts`, `caption-template-apply.ts` and the native evaluator.

The 30 presets have been refined in place from the reviewed parameter list in
`caption_template_refiner.html`. Examples: font sizes capped for 9:16,
`bounce` replaced with `scalePop` / `slideUpImpact`, karaoke entries cut to
100 ms, glow radii reduced, hard shadows softened, minimal weights raised to
500, and glass blur raised to 16 with an inner stroke. `dull` is now named
`Lobster Soft` (its id is unchanged). No presets were added or removed.

| File | Purpose |
|---|---|
| `caption-template.schema.json` | JSON Schema (draft 2020-12) for one preset. Rejects unknown fields. |
| `curated-presets.json` | The exact 30 preset objects, source order, no derived values. |
| `README.md` | This document: parameter inventory, all 30 presets, and what each field actually drives. |

## Shape of a preset

A preset is one object with up to nine top-level fields:

- `id`, `name`, `category` - identity and gallery grouping.
- `typography` - font family, weight, size, line height, letter spacing, text transform, font style.
- `layout` - alignment, panel padding, corner radius, max width, line gap.
- `colors` - `text`, `background`, `highlight`, `secondary`, `muted`, `glow`.
- `effects` - **multiple styles can be embedded in one preset**: `shadow`, `glow`, `stroke`, `blur`, `backdropBlur` are independent and can coexist.
- `wordBehavior` - one `mode` (12 variants) plus optional active-word colour, inactive opacity, highlight background, break layout, and per-word typography override.
- `animation` - one `entry` (11 variants), `durationMs`, `perWordStaggerMs`, and a declared `easing`.

Required: `id`, `name`, `category`, `typography`, `colors`, `animation`.
All closed vocabularies (8 categories, 11 entries, 12 word modes) are enum-constrained in the schema.

## All 30 presets

| ID | Name | Category | Font | Weight / Size | Transform | Effects | Word mode / layout | Entry | Duration ms | Stagger ms | Panel |
|---|---|---|---|---|---|---|---|---|---:|---:|---|
| `kalakar-glow` | Kalakar Glow | neon | Bebas Neue | 400 / 104 | uppercase | glow(22) | keywordHighlight / break | slideUpImpact | 200 | - | - |
| `kalakar` | Kalakar | neon | Bebas Neue | 400 / 100 | uppercase | glow(10) | keywordHighlight / break | slideUpImpact | 180 | - | - |
| `deep-glow` | Deep Glow | neon | Bebas Neue | 400 / 100 | uppercase | glow(24) | plain / - | pulseGlow | 300 | - | - |
| `kalakar-word` | Kalakar Word | neon | Bebas Neue | 400 / 88 | uppercase | blur(6) | blurInactive / break | wordReveal | 300 | 70 | - |
| `kalakar-shadow` | Kalakar Shadow | bold | Bebas Neue | 400 / 96 | uppercase | shadow(4) | keywordHighlight / break | slideUpImpact | 200 | - | - |
| `hormozi-style` | Hormozi Style | bold | Bebas Neue | 400 / 112 | uppercase | shadow(8), stroke(0.03) | plain / - | scalePop | 180 | - | - |
| `double-trouble` | Double Trouble | bold | Bebas Neue | 400 / 88 | uppercase | - | doubleLine / - | staggeredLineReveal | 260 | 50 | rgba(0,0,0,0.85) |
| `devin-jatho` | Devin Jatho | bold | Bebas Neue | 400 / 108 | uppercase | shadow(6) | plain / - | scalePop | 160 | - | - |
| `black-punch` | Black Punch | bold | Luckiest Guy | 400 / 110 | uppercase | stroke(0.04), shadow(3) | plain / - | scalePop | 180 | - | - |
| `tabahi` | Tabahi | bold | Luckiest Guy | 400 / 108 | uppercase | stroke(0.05), shadow(3) | plain / - | slideUpImpact | 180 | - | - |
| `seedha-saadha` | Seedha Saadha | bold | Luckiest Guy | 400 / 100 | uppercase | stroke(0.04), shadow(4) | plain / - | scalePop | 180 | - | - |
| `ziada` | Ziada | bold | Bebas Neue | 400 / 80 | uppercase | - | stackedLines / - | staggeredLineReveal | 220 | 60 | rgba(10,10,10,0.9) |
| `mota` | Mota | bold | Bebas Neue | 400 / 92 | uppercase | - | keywordHighlight / - | karaoke | 100 | - | - |
| `ali-abdaal` | Ali Abdaal | minimal | Poppins | 600 / 72 | none | - | splitBlocks / - | slideUp | 160 | - | rgba(255,255,255,0.95) |
| `clean-motion` | Clean Motion | minimal | Inter | 500 / 68 | none | - | plain / - | fadeIn | 120 | - | - |
| `clean-glow-style` | Clean Glow Style | minimal | Inter | 500 / 64 | none | glow(10) | plain / - | fadeIn | 130 | - | - |
| `kalakar-clean` | Kalakar Clean | minimal | Inter | 500 / 68 | none | shadow(1) | plain / - | fadeIn | 140 | - | - |
| `search-bar` | Search Bar | minimal | Bebas Neue | 400 / 76 | uppercase | - | plain / - | slideUp | 160 | - | rgba(0,0,0,0.88) |
| `dull` | Lobster Soft | minimal | Lobster | 400 / 84 | none | stroke(0.04), shadow(3) | plain / - | wordReveal | 180 | 50 | - |
| `bubble-style` | Bubble Style | viral | Bebas Neue | 400 / 92 | none | - | bubbleHighlight / - | scalePop | 140 | - | - |
| `editing-skool` | Editing Skool | viral | Bebas Neue | 400 / 100 | uppercase | - | singleWordPunch / - | scalePop | 130 | - | #F48601 |
| `mr-beast-style-1` | Mr Beast Style 1 | viral | Luckiest Guy | 400 / 110 | uppercase | stroke(0.055), shadow(2) | plain / - | scalePop | 180 | - | - |
| `mr-beast-style-2` | Mr Beast Style 2 | viral | Bebas Neue | 400 / 108 | uppercase | stroke(0.03), shadow(2) | plain / - | scalePop | 180 | - | - |
| `highlighted-word` | Highlighted Word | viral | Bebas Neue | 400 / 92 | none | - | keywordHighlight / - | karaoke | 100 | - | - |
| `top-up` | Top Up | viral | Bebas Neue | 400 / 92 | none | - | keywordHighlight / - | karaoke | 100 | - | - |
| `zero-gravity` | Zero Gravity | viral | Bebas Neue | 400 / 88 | none | - | stackedLines / - | staggeredLineReveal | 200 | 55 | #E5325E |
| `delhi` | Delhi | cinematic | Inter | 300 / 60 | none | glow(20) | keywordHighlight / - | fadeIn | 250 | - | - |
| `iman-gadzhi` | Iman Gadzhi | creator | Poppins | 700 / 80 | none | shadow(2) | plain / - | slideUp | 160 | - | - |
| `pixelated-word` | Pixelated Word | retro | VT323 | 400 / 92 | uppercase | glow(8) | retroPixel / - | typeIn | 90 | - | - |
| `liquid-glass` | Liquid Glass | glass | Poppins | 400 / 64 | none | backdropBlur(16), stroke(0.0078125) | glass / - | fadeIn | 180 | - | - |

## What each field actually drives

`buildTemplateDetailsPatch` (`apps/editor-ui/src/features/editor/data/caption-template-apply.ts`)
converts a preset into flat `clip.details`. The native mirror lives in
`rust/engine/crates/octavius-core/src/caption_templates.rs` and uses slightly
different defaults (`animationDuration` 150, `perWordStaggerMs` 70 when unset).

| Preset field | Written to `clip.details` | Consumed by |
|---|---|---|
| `typography.fontFamily` | `fontFamily` | preview renderer, native typography evaluator |
| `typography.fontWeight` | `fontWeight` | preview renderer, evaluator |
| `typography.fontSize` | `fontSize` | preview renderer, evaluator; stroke width < 1 is resolved from it |
| `typography.lineHeight` | `lineHeight` | evaluator line layout |
| `typography.letterSpacing` | `letterSpacing` as `<n>px` | evaluator |
| `typography.textTransform` | `textTransform` | preview and evaluator |
| `typography.fontStyle` | `fontStyle` | evaluator |
| `colors.text` | `color`, fallback for `activeColor` / `appearedColor` | preview, evaluator |
| `colors.highlight` | `isKeywordColor`, fallback for `activeColor` | evaluator |
| `colors.muted` | `appearedColor` | evaluator |
| `colors.background` | `boxBackgroundEnabled`, `boxColor` | preview, evaluator |
| `colors.glow`, `colors.secondary` | nothing in the apply patch | declared only; use `effects.glow.color` instead |
| `effects.shadow` | `effects.shadow.layers[0]` (`x,y,blur,color,opacity`) | preview, native effect evaluation |
| `effects.glow` | `effects.glow.layers[0]` (`color,blur=radius,intensity`) | preview, native effect evaluation |
| `effects.stroke` | `effects.stroke.layers[0]`; width < 1 multiplied by font size | preview, evaluator |
| `effects.blur.amount` | `blur`, or `wordBlurAmount` for `blurInactive` | evaluator / per-word blur |
| `effects.backdropBlur` | `backdropBlur` | renderer where supported |
| `wordBehavior.mode` | `wordBehavior.mode` | `caption-preview.tsx`, native word resolver; also toggles `wordBlurAmount` |
| `wordBehavior.activeWordColor` | `activeColor` | evaluator |
| `wordBehavior.inactiveWordOpacity` | `inactiveWordOpacity` inside `wordBehavior` | native word resolver |
| `wordBehavior.highlightBackground` | `activeFillColor` | preview, evaluator |
| `wordBehavior.layoutMode` | `wordBehavior.layoutMode` | native typography builder inserts breaks around the power word when `break` |
| `wordBehavior.breakMode`, `breakRowScale`, `isolatePower`, `balance` | stored inside `wordBehavior` | no reader found in editor UI or native evaluator |
| `wordBehavior.activeTypography` | `wordFontFamilies`, `wordWeights`, `wordFontStyles`, `wordSizes` for keyword/power words | preview, native export |
| `animation.entry` | `animation` | preview loop and export evaluator |
| `animation.durationMs` | `animationDuration` | preview and export |
| `animation.perWordStaggerMs` | `perWordStaggerMs` | preview and export |
| `animation.easing` | nothing | declared only; evaluator uses its own easing per animation kind |
| `layout.align` | `textAlign` | renderer |
| `layout.borderRadius` | `borderRadius`, `boxRadius*` | renderer |
| `layout.containerPaddingX/Y` | `boxPaddingX/Y` | renderer |
| `layout.maxWidth`, `lineGap` | carried in the preset; not written by the apply patch | unused by the current apply path |

## Known gaps to consider when enhancing

- `animation.easing`, `colors.glow`, `colors.secondary`, `layout.maxWidth`, `layout.lineGap`,
  `breakMode`, `breakRowScale`, `isolatePower` and `balance` are declared but have no consumer.
- The gallery card preview (`preset-gallery-panel.tsx`) honours only a subset:
  background, font family/weight, `animation.entry/durationMs/perWordStaggerMs`,
  glow, stroke, shadow, and keyword/current active-word colour. It does not
  render `fontSize`, `textTransform`, bubble fills, inactive blur or break layout.
- One preset can embed several effect layers at once; the schema allows all
  five effect keys simultaneously and they are applied independently.

Validation used: all 30 entries in `curated-presets.json` validate against
`caption-template.schema.json` with 0 errors.

Implementation note: `stroke.width < 1` is interpreted as a fraction of
`typography.fontSize` by the apply patch. The glass inner edge is stored as
`0.0078125` so that `0.0078125 * 64 = 0.5px` at export time.
