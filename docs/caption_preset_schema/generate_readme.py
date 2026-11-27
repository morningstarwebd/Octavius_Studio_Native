import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
d = json.load(open(os.path.join(HERE, "curated-presets.json"), encoding="utf-8"))

rows = []
for t in d["templates"]:
    ty = t["typography"]
    def effect_label(k, v):
        if isinstance(v, dict):
            detail = v.get("radius", v.get("width", v.get("amount", v.get("x", ""))))
        else:
            detail = v
        return f"{k}({detail})"
    effects = ", ".join(effect_label(k, v) for k, v in t.get("effects", {}).items()) or "-"
    wb = t.get("wordBehavior", {})
    layout = wb.get("layoutMode", "-")
    anim = t["animation"]
    rows.append(
        "| `{id}` | {name} | {cat} | {font} | {weight} / {size} | {transform} | {effects} | "
        "{mode} / {layout} | {entry} | {dur} | {stagger} | {bg} |".format(
            id=t["id"], name=t["name"], cat=t["category"], font=ty["fontFamily"],
            weight=ty.get("fontWeight", "-"), size=ty.get("fontSize", "-"),
            transform=ty.get("textTransform", "none"), effects=effects,
            mode=wb.get("mode", "plain"), layout=layout, entry=anim["entry"],
            dur=anim.get("durationMs", "-"), stagger=anim.get("perWordStaggerMs", "-"),
            bg=t["colors"].get("background", "-"))
    )

text = """# Caption preset schema (curated 30 presets)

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
""" + "\n".join(rows) + """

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
"""

open(os.path.join(HERE, "README.md"), "w", encoding="utf-8", newline="\n").write(text)
print("wrote README.md with", len(rows), "preset rows")
