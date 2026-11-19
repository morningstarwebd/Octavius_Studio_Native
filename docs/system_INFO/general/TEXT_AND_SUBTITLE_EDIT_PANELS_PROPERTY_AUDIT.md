# Text & Subtitle Edit Panels — Complete Property Architecture Audit

> Read-only exploration of `video-editor/src/features/editor`: the **Text Properties
> panel**, the **Subtitle panel** (Edit tab), every editable property, the technology
> behind each control, and the exact mechanism by which each property is applied to
> rendered text/subtitles. No code was modified.

Root: `D:\caption-tool-master\video-editor\src\features\editor`

---

## 1. Entry points & routing

| Panel | File | Edits clip type | Sections (top → bottom) |
|---|---|---|---|
| **Text Properties Panel** | `panels/text-properties-panel.tsx` | `type === "text"` only. Caption clips show "Subtitle / caption layers are edited in the Subtitle tab." | Text, Format, Colors, Effects, Background, Transform, Animations, Presets |
| **Subtitle Panel** (tabs: Edit / Animations / Presets) | `panels/subtitle-panel.tsx` → `panels/subtitle-edit-panel.tsx` | `type === "caption"` only (resolved from selection → active clip → all caption clips) | CaptionPreview, Text, Transform, Layout, Format, Colors, Background, Spacing, Effects |

Animations and Presets tabs of the Subtitle panel reuse `animation-gallery-panel.tsx` and
`preset-gallery-panel.tsx`.

Both panels are thin dispatchers:

- Every slider/toggle/picker calls `onPropertyChange(key, value)` → dispatch
  `UPDATE_CLIP` → writes the key into the clip's **`details`** object (a flat
  string-keyed bag serialized into snapshots/export).
- Transform values go through `engineDispatch(updateTransform(id, {key: value}))`
  → clip-level `transform` (not `details`).
- Numeric values are sanitized (`Number.isFinite(value) ? value : 0`) before dispatch
  in `text-properties-panel.tsx:52-55`.
- `effects` patches are merged (`mergeEffects` in `panels/utils/per-word-effects.ts`)
  instead of replaced wholesale — otherwise editing one effect would erase the others
  (`text-properties-panel.tsx:62-73`).

---

## 2. Technology stack

| Concern | Technology |
|---|---|
| UI layer | React function components, Tailwind CSS, shadcn/ui primitives (`Slider`, `ToggleGroup`, `Popover`, `Switch`, `Textarea`, `ScrollArea`, `Button`, `Input`), lucide icons |
| Custom widgets | `slider-input-row.tsx` (slider + numeric input + reset), `panel-switch.tsx`, `ColorChip`/`ColorRow` (hex input + `components/color-picker` popover with pending-value / OK / Cancel flow) |
| State | Engine reducer (`engineDispatch`, `UPDATE_CLIP`), `engine-provider` selectors (`selectActiveClip`, `selectSelection`, `selectClipsMap`, `selectCanvasSize`); Zustand stores `store/use-font-library.ts` (categories, favorites, recents) and `store/use-keyframe-store.ts` (animatable-property keyframes) |
| Font loading | `utils/fonts.loadFonts([{ family, url }])` — runtime `@font-face` injection; catalog in `data/font-definitions.ts` (`FONT_DEFINITIONS`, `FONT_CATEGORIES`) |
| Preview rendering | **Remotion** (`Sequence`, `AbsoluteFill`, `useCurrentFrame`, `useVideoConfig`) — text is pure DOM/CSS |
| Shared render logic | `player/styles.ts` (`calculateTextStyles`, `calculateContainerStyles`), `player/items/caption-word-renderer.tsx` (per-word caption engine), `render/shared/caption-word-evaluator.ts` + `caption-layout.ts` + `caption-box-style.ts` (single source of truth for PREVIEW and EXPORT) |
| Export mirror | The Rust `native-export-runtime` evaluator consumes the same `details` bag (TextRenderIR contract, `docs/TRANSFORM_CONTRACT.md`) |

---

## 3. Property inventory — by section

### A. Text / Edit section — `components/text-section.tsx`

| Property | `details` key(s) | Sub-manipulations / options | Applied via (preview) |
|---|---|---|---|
| Text content | `text` (+ retokenized `words[]`, `lineBreaks[]`) | textarea edit; **Enter creates a real line break** (stored in `lineBreaks`); timestamps preserved across retokenize | `utils/caption-text.retokenizeCaptionText(newText, prevWords)`; renderer splits on `lineBreaks` indices |
| Font family | `fontFamily`, `fontUrl` | searchable popover picker, category tabs, favorites (★), recently-used, live preview swatch ("AaBbCcDd") | `loadFonts` (`@font-face` from URL) → CSS `font-family` |
| Font weight | `fontWeight` | dropdown 100–900 (9 steps) | CSS `font-weight` |
| Font face | `fontWeight` + `fontStyle` | combined "Face" picker: every available weight × {Regular, Italic} from the active font definition ("Bold Italic", "Thin Italic", …) | writes both keys together |
| Font size | `fontSize` | numeric input (min 1, max 1000) + stepper buttons + slider (8–200) | CSS `font-size` |
| Quick styles (Text panel only) | batch writes `color`, `fontWeight`, `textTransform`, `borderWidth`, `borderColor`, `backgroundColor` | 11 one-click styles: Title, Heading, Subtitle, Body, Impact, Elegant, Bold White, Uppercase, Glow Border, Yellow Highlight, Red Border | `applyQuickStyle` resets defaults first, then applies style keys |

### B. Format section — `components/format-section.tsx`

> Split out of the old Appearance/Text section specifically to avoid a ToggleGroup
> bug where toggling Bold cleared the underline/strike state.

| Property | key | Options | Preview output |
|---|---|---|---|
| Bold | `fontWeight` | multi-toggle → `"700"` / `"400"` | CSS `font-weight` |
| Italic | `fontStyle` | multi-toggle → `"italic"` / `"normal"` | CSS `font-style` |
| Underline / Strikethrough | `textDecoration` | multi-toggle, space-joined (`"underline line-through"` or `"none"`) | CSS `text-decoration` |
| Alignment | `textAlign` | left / center / right / justify | CSS `text-align`; **justify is remapped to flex `space-between`** on caption rows (CSS text-align has no effect on flex children) |
| Case | `textTransform` | none ("As Typed") / uppercase / lowercase / capitalize | CSS `text-transform` |

### C. Colors section — `components/colors-section.tsx`

| Property | key | Sub-options | Preview output (`player/styles.ts`) |
|---|---|---|---|
| Fill color | `color` | solid hex via full color picker popover (pending value + OK/Cancel) | CSS `color` |
| Gradient enable | `textGradient.enabled` | switch | swaps fill from solid to gradient |
| Gradient color A | `textGradient.colorA` | color picker (defaults to current `color`) | gradient stop 1 |
| Gradient color B | `textGradient.colorB` | color picker (default `#c4b5fd`) | gradient stop 2 |
| Gradient type | `textGradient.type` | linear / radial | `linear-gradient(angle, A, B)` or `radial-gradient(circle, A, B)` |
| Gradient angle | `textGradient.angle` | slider + numeric, 0–360° (linear only) | gradient direction |

**Application mechanism** (`styles.ts:325-328`): gradient becomes
`backgroundImage: gradient`, `backgroundClip: text`, `WebkitBackgroundClip: text`,
`WebkitTextFillColor: transparent` — CSS background-clip text fill.

### D. Effects section — `components/effects-section.tsx`

Each of the four effects is stored under nested `details.effects.<name>` as
`{ enabled: boolean, layers: [...] }`. UI supports **multi-layer** per effect with
add/remove layer buttons. **Per-word variants** exist (see §6):
`wordShadows` / `wordGlows` / `wordStrokes` / `wordOutlines`. Helper functions
`applyEffectMaster` + `normalizeEffectLayers` in `panels/utils/per-word-effects.ts`.

| Effect | Per-layer fields (defaults) | Preview output (`styles.ts` / `caption-word-renderer.tsx`) |
|---|---|---|
| **Text Shadow** | `color` (#000000), `opacity` (0–100%), `x` (±50px), `y` (±50px), `blur` (0–50px) | `text-shadow: Xpx Ypx Blur rgba()` — one entry per enabled layer |
| **Glow** | `color` (#FFFFFF), `blur` (0–50px), `intensity` (0–300%), `spread` (0–50px), `opacity` (0–100%) | **doubled** text-shadow: `0 0 blur*intensity, 0 0 blur*0.5*intensity` (caption path clamps radius to 14px) |
| **Stroke** | `color` (#000000), `width`/thickness (0–20px, step .5), `opacity` (0–100%) | `-webkit-text-stroke: Wpx color` + `paint-order: stroke fill` (first enabled layer wins) |
| **Outline** | `color` (#000000), `width` (0–20px), `offset` (0–30px), `opacity` (0–100%) | **outer wrapper span** with `WebkitTextStroke` + `color: transparent` (layer order text → stroke → outline; comma-list WebkitTextStroke is unreliable across browsers) |

Legacy fallbacks read in the same resolution chain: `details.boxShadow`
(single shadow), `details.glow` (single glow), `details.borderWidth` +
`details.borderColor` (legacy stroke).

Per-layer opacity is baked into the color via `applyOpacityToColor(color, opacity)` →
`rgba(r, g, b, o)` (accepts #rgb/#rrggbb/rgb()/rgba()).

### E. Background section — `components/background-section.tsx`

Master enable: `boxBackgroundEnabled` (in-header switch). Fill type: `boxStyle`
`solid | gradient | glass`.

| Sub-property | key | Range | Preview output |
|---|---|---|---|
| Fill color (solid) | `boxColor` | hex + picker | `background-color` |
| Opacity | `boxOpacity` | 0–100% | applied via `applyOpacityToColor` → rgba |
| Padding X | `boxPaddingX` | 0–120px | `padding` horizontal |
| Padding Y | `boxPaddingY` | 0–120px | `padding` vertical |
| Corner radius (linked) | `boxRadius` | 0–120px | `border-radius` uniform (writes all 4 corners) |
| Corner radius (unlinked) | `boxRadiusTL/TR/BL/BR` | each 0–120px | `border-radius: TL TR BR BL` |
| Radius link toggle | `boxRadiusLinked` | switch | toggles unified vs per-corner; re-linking copies TL → all |
| Glass blur | `boxBlur` | 0–40px | `backdrop-filter: blur()` (glass style: min 12px) |
| Border width | `boxBorderWidth` | 0–10px | `border: Wpx solid color` |
| Border color | `boxBorderColor` | hex | (visible when width > 0) |
| Gradient fill | `boxGradientType` (linear/radial), `boxGradientColorA`, `boxGradientColorB`, `boxGradientAngle` (0–360) | fill type = "gradient" | `background-image: linear/radial-gradient(...)` |
| Background shadow | `boxShadow2` `{enabled, color, x, y, blur, opacity}` | offsets ±50px, blur 0–50px, opacity 0–100% | `box-shadow` (collapsible sub-section) |
| Reset to defaults | — | one button | writes the full default set back |

### F. Transform section — `components/transform-section.tsx` (keyframe-animatable)

| Property | key | Range | Notes |
|---|---|---|---|
| Quick position | sets `transform.y` | Top (-0.4·H) / Center (0) / Bottom (0.3·H) | presets relative to canvas height |
| Position X | `transform.x` | ±4000px | per-row keyframe button (Diamond) + auto-keyframe on drag |
| Position Y | `transform.y` | ±4000px | same |
| Scale | `transform.scaleX` (mirrors `scaleY`) | 1–500% | uniform scale |
| Rotation | `transform.rotate` | ±360° | |
| Anchor X | `transform.anchorX` | 0–100% | → `transform-origin` |
| Anchor Y | `transform.anchorY` | 0–100% | → `transform-origin` |
| Opacity (subtitle panel) | `transform.opacity` | 0–100% → 0–1 | container CSS `opacity` |

Keyframes stored via `store/use-keyframe-store.ts` (`hasKeyframes`, `addKeyframe`,
`getValue`, `PROPERTY_DEFAULTS`); slider writes auto-add a keyframe at the current
playhead if the property is already animated. Container-level filters also live here
(`details.blur/brightness/contrast/saturate` → CSS `filter`).

CSS order in `calculateContainerStyles`: `scale(...)` → `translate(x, y)` → `rotate(deg)`.

### G. Spacing section — `components/spacing-section.tsx` (subtitles only)

| Property | key | Range | Preview output |
|---|---|---|---|
| Letter spacing | `letterSpacing` | -5 to 20, step 0.1; written as `"Npx"` | CSS `letter-spacing` (retroPixel mode forces 2px) |
| Word spacing | `wordSpacing` | -5 to 20 → `"Npx"` | **not** CSS `word-spacing` — applied as per-word `margin-right` (word-spacing has no effect on flex children); flex `gap` set to 0 when > 0 |
| Line height | `lineHeight` | 0.5–3, multiplier string | CSS `line-height` (container default 1.2) |

### H. Layout section — `components/layout-section.tsx` (subtitles only) → `wordBehavior`

Writes into `details.wordBehavior`, read by the renderer for caption layout modes.

| Property | key / value | Effect |
|---|---|---|
| Mode | `layoutMode` + `mode`: `straight` / `break` | straight = default sentence flow; break = power word centered on its own line, regular words split above/below (max 3 lines) |
| Power word | `words[i].is_power` toggle | shown when a word is selected in CaptionPreview; drives break layout + keyword highlight color |
| Break style | `breakMode`: `centre` / `splash` | centre = 3 centered lines; splash = offset upper/lower rows |
| Isolate power word | `isolatePower` | keep power word alone on center line |
| Balance lines | `balance` | balance regular words equally above/below |
| Power size | `breakRowScale` (40–100%) | scales non-power rows in break mode (default 0.6 — the "small / BIG / small" preset look) |

**Renderer behavior modes** (`wordBehavior.mode`, set by presets/templates) drive
per-word resolution functions in `caption-word-renderer.tsx`:

| mode | `getWordColor` | `getWordOpacity` | `getWordBackground` | padding / radius |
|---|---|---|---|---|
| `plain` | active → activeColor; appeared → appearedColor; else base | animation base | — | `0 0.2em` |
| `currentWord` | active → activeWordColor; appeared → appearedColor | base | — | `0 0.2em` |
| `keywordHighlight` | keyword/power → isKeywordColor or activeWordColor; else base | base; weight auto-bumped to 800 | — | `0 0.2em` |
| `bubbleHighlight` | power/keyword → activeWordColor; else base | base | power/keyword → `rgba(72,166,128,1)` (or highlightBackground) | `2px 8px` / `999px` |
| `singleWordPunch` | power/keyword → #FFFFFF | base | power/keyword → `rgba(244,134,1,1)` | `4px 12px` / `6px` |
| `blurInactive` | base | future words → inactiveWordOpacity (0.4) | — | inactive settled words get `filter: blur(wordBlurAmount ?? blur ?? 3)` |
| `glass` | base | active → 1, else 0.7 | — | — |
| `splitBlocks` | active → activeColor | base | active → `rgba(255,255,255,0.1)` | radius 4px; container keeps ONE unified background |
| `stackedLines` / `doubleLine` | — | — | line-level divs paint their own backgrounds (split at midpoint for doubleLine) | — |
| `retroPixel` | — | — | — | forces `letter-spacing: 2px` |

`doubleLine` also dims the inactive line (sequential line highlight).

### I. Animations section — `components/animations-section.tsx` (Text panel, `type === "text"` only)

Writes `details.animations.{in,out,loop}.name`. Frame-based CSS animations implemented
in `player/animated/css-keyframes.ts` (`resolveGalleryAnimation`,
`computeFrameBasedStyle`) with 14 in / 12 loop / 11 out definitions under
`player/animated/text-animated-types/` (type-writer, domino-dreams, beatiful-question,
glitch, wave, 3d-rotate, heartbeat, vogue, handwriting, …).

| Sub-property | key | Default |
|---|---|---|
| Duration | `animDurationMs` | 250ms (per-animation default) |
| Stagger | `perWordStaggerMs` | 40ms |
| Impact intensity | `impactIntensity` | 0.5 |
| Motion variability | `motionVariability` | 0.5 |
| Animated word subset | `animatedWordIndices[]` | [] (empty = whole clip wrapper) |
| Clear | sets `animations` to `{in:null, out:null, loop:null}` | — |

Caption word timing (separate path): `details.animation` + `animationDuration` +
`perWordStaggerMs` feed the shared headless evaluator
`render/shared/caption-word-evaluator.evaluateWordAnimationAtFrame` — **single
source of truth for BOTH preview and export** (returns opacity/scale/translate/blur
per word per frame).

### J. Presets section — `components/presets-section.tsx` (Text panel)

14 `TEXT_PRESETS` from `control-item/floating-controls/text-preset-picker.ts` —
Clean, Inverse, Black Stroke, White Stroke, Purple Pill, Caption, Blue Pop,
Shadow Punch, Mint Block, Neon Glow, Offset Green, Retro Gold, Comic, Cloud Stroke
plus "None". `applyPreset(preset, clip)` batches writes: color, backgroundColor,
borderRadius, borderWidth, borderColor, boxShadow.

---

## 4. Global vs per-word override system (Caption/Special)

The **Subtitle Edit panel** has a capability the Text panel lacks: **selection
scoping** via `CaptionPreview` (`panels/caption-preview.tsx`):

- Selection types: `caption` | `line` | `word` | `multi-word` (with `wordIndices[]`).
- Multi-clip selection (>1 caption) drops per-word selection and broadcasts the same
  patch to every selected clip (`dispatchToAll`).
- Text edits that re-tokenize words clamp the selection to surviving indices.
- Applying a preset (`appliedTemplateId` change) resets selection to caption-level.

`updateProp` (`subtitle-edit-panel.tsx:149-282`) routes every write: whole-caption
selection writes global `details.<key>`; word selection writes the per-word map:

| Global key | Per-word map (keyed by word index) |
|---|---|
| `color` | `wordColors` |
| `fontWeight` | `wordWeights` |
| `fontStyle` | `wordFontStyles` |
| `fontFamily` | `wordFontFamilies` |
| `textDecoration` | `wordDecorations` |
| `fontSize` | `wordSizes` |
| `letterSpacing` | `wordLetterSpacings` |
| `wordSpacing` | `wordWordSpacings` |
| `opacity` | `wordOpacities` |
| `textTransform` | `wordTextTransforms` |
| `textAlign` | `wordTextAligns` |
| `textGradient` | `wordGradients` |
| `transform.x / y / rotate / scaleX` | `wordXs` / `wordYs` / `wordRotations` / `wordScales` |
| all 20 `box*` keys | `wordBackgrounds` (nested object per index) |
| `effects.shadow/glow/stroke/outline` | `wordShadows` / `wordGlows` / `wordStrokes` / `wordOutlines` |

`resolvedDetails` overlays the selected word's overrides onto the global details so
every section component displays the effective value. The renderer (`CaptionWord`
memoized component) resolves precedence at paint time:
**per-word map value → global detail → behavior-mode default**.

---

## 5. Render chain — how properties physically reach pixels (Preview)

```
UPDATE_CLIP action
   → clip.details (flat key/value bag) + clip.transform
   → engine store re-render

BaseSequence (player/base-sequence.tsx)
   → calculateContainerStyles(details, crop, {backgroundColor,...}, type, canvas, transform)
       • transform → CSS transform: scale() → translate() → rotate()  [order locked]
       • transform-origin ← anchorX/anchorY
       • clip opacity ← transform.opacity ?? details.opacity
       • container filter: blur/brightness/contrast/saturate + appliedEffects
   → <AbsoluteFill style={containerStyle}> inside <Sequence> (Remotion timing)

Caption clip (player/items/caption.tsx)
   → CaptionWordRenderer (player/items/caption-word-renderer.tsx)
       • words[] laid out as flex rows; justify ← textAlign
         (justify → space-between; per-word textAlign overrides resolve line alignment)
       • auto-shrink: straight-layout rows that overflow get CSS-scaled down
         (min 0.5) without touching per-word transforms
       • per word → <span> with getWordColor / getWordOpacity / getWordBackground /
         getWordPadding / getWordBorderRadius by wordBehavior.mode
       • per-word CSS: color/opacity/transform (anim + wordXs/Ys/rotations/scales)/
         textShadow (shadow+glow layers)/WebkitTextStroke/gradient background-clip/
         border/backdrop-filter/letter-spacing/font-*/text-decoration/word-blur
       • outline via nested transparent-fill wrapper span (text → stroke → outline)
       • break layout: max 3 lines around power word (computeBreakLineBreaks)
       • animation state: shared headless caption-word-evaluator (frame-based) +
         settled-state singleton fast path (React.memo skips re-render)

Text clip (player/items/text.tsx)
   → calculateTextStyles(details) [single CSS map: fonts, gradient text-fill,
     text-shadow, stroke, box background, decoration, spacing, maxWidth]
   → MotionText | per-word animated spans (animatedWordIndices) | HandwritingText

Export (native-export-runtime, Rust)
   → same details bag → TextRenderIR → EvaluatedTypography → RenderGraph →
     CPU/GPU raster (contract: docs/TRANSFORM_CONTRACT.md)
```

---

## 6. File index

### Panels
- `panels/text-properties-panel.tsx` — Text clip editor (8 sections)
- `panels/subtitle-panel.tsx` — Subtitle tab shell (Edit / Animations / Presets)
- `panels/subtitle-edit-panel.tsx` — Caption editor with per-word selection routing
- `panels/caption-preview.tsx` — interactive caption preview (word/line selection)
- `panels/caption-review-panel.tsx`, `panels/animation-gallery-panel.tsx`, `panels/preset-gallery-panel.tsx`

### Section components (`panels/components/`)
- `text-section.tsx`, `format-section.tsx`, `colors-section.tsx`, `effects-section.tsx`,
  `background-section.tsx`, `transform-section.tsx`, `spacing-section.tsx`,
  `layout-section.tsx`, `animations-section.tsx`, `presets-section.tsx`
- shared: `slider-input-row.tsx`, `panel-switch.tsx`, `collapsible-section.tsx`

### Panel helpers
- `panels/utils/per-word-effects.ts` — `mergeEffects`, `applyEffectMaster`, `normalizeEffectLayers`, `resolvePerWordEffect`
- `panels/utils/caption-text.ts` — `retokenizeCaptionText` (text ↔ words[] + lineBreaks[])

### Player / renderer
- `player/base-sequence.tsx` — Sequence wrapper + container styles
- `player/styles.ts` — `calculateTextStyles`, `calculateContainerStyles` (CSS emission)
- `player/items/text.tsx`, `player/items/caption.tsx`, `player/items/caption-word-renderer.tsx` (per-word caption engine, ~1550 lines)
- `player/motion-text.tsx`, `player/animated/css-keyframes.ts`, `player/animated/text-animated-types/*` (14 in / 12 loop / 11 out)
- `render/shared/caption-word-evaluator.ts`, `caption-layout.ts`, `caption-box-style.ts` — shared preview/export logic

### Stores / data
- `store/use-font-library.ts`, `store/use-keyframe-store.ts`
- `data/font-definitions.ts`
- `control-item/floating-controls/text-preset-picker.ts` — `TEXT_PRESETS`, `applyPreset`
