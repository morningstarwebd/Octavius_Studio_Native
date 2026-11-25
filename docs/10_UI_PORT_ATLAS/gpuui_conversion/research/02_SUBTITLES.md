# 02 — SUBTITLES / CAPTIONS: exhaustive React→GPUI research

Source of truth: current TypeScript under `apps/editor-ui/src` (read in full on 2026-11-23):
- `features/editor/panels/subtitle-panel.tsx` (123 lines)
- `features/editor/panels/subtitle-edit-panel.tsx` (569 lines)
- `features/editor/panels/caption-preview.tsx` (713 lines)
- `features/editor/panels/caption-review-panel.tsx` (209 lines)
- `features/editor/panels/components/caption-settings-section.tsx` (126 lines)
- `features/editor/panels/components/caption-colors-section.tsx` (129 lines)
- `features/editor/panels/utils/caption-text.ts` (85 lines)
- `features/editor/panels/utils/per-word-effects.ts` (68 lines)
- `features/editor/utils/captions.ts` (182 lines)

Supporting files read in full or in targeted slices to resolve "verbatim/default" questions:
`panels/components/{text,transform,layout,format,colors,spacing,effect}-section*.tsx`,
`panels/components/{effects-section,background-section}/{index,part_01,part_02}.tsx`,
`player/styles/part_01.ts` (`calculateTextStyles`), `render/shared/caption-layout.ts`,
`render/shared/caption-box-style.ts`, `engine/commands/part_01.ts`, `engine/commands/part_02.ts`,
`constants/constants.ts`, `menu-item/captions.tsx`, plus Rust `evaluation/src/word_resolve.rs`
and `typography_eval/builder.rs` for the native render path. No inference from screenshots.

---

## 0. Tailwind → pixel expansion key used throughout this document

| Class | px | Class | px |
|---|---|---|---|
| `text-[8px]` | 8 | `gap-0` | 0 |
| `text-[9px]` | 9 | `gap-1` | 4 |
| `text-[10px]` | 10 | `gap-1.5` | 6 |
| `text-[11px]` | 11 | `gap-2` | 8 |
| `text-xs` | 12 | `px-1` | 4 |
| `text-sm` | 14 | `px-1.5` | 6 |
| `h-2`, `w-2` | 8 | `px-2` | 8 |
| `h-2.5` | 10 | `px-3` | 12 |
| `h-3`, `w-3` | 12 | `px-4` | 16 |
| `h-3.5`, `w-3.5` | 14 | `py-0.5` | 2 |
| `h-4`, `w-4` | 16 | `py-1` | 4 |
| `h-5`, `w-5` | 20 | `py-1.5` | 6 |
| `h-6` | 24 | `py-2` | 8 |
| `h-7` | 28 | `p-0` | 0 |
| `h-8` | 32 | `p-1.5` | 6 |
| `h-9` | 36 | `p-2` | 8 |
| `w-12` | 48 | `p-4` | 16 |
| `w-14` | 56 | `pl-6` | 24 |
| `w-20` | 80 | `pl-8` | 32 |
| `w-28` | 112 | `pt-1` | 4 |
| `w-32` | 128 | `pt-2` | 8 |
| `w-44` | 176 | `pt-4` | 16 |
| `w-64` | 256 | `mt-0.5` | 2 |
| `w-[46px]` | 46 | `mt-1` | 4 |
| `w-[52px]` | 52 | `mt-1.5` | 6 |
| `w-[64px]` | 64 | `mt-2` | 8 |
| `w-[72px]` | 72 | `mt-3` | 12 |
| `w-[80px]`, `max-w-[80px]` | 80 | `mb-0.5` | 2 |
| `w-[260px]` | 260 | `min-h-[84px]` | 84 |
| `w-[266px]` | 266 | `min-h-[180px]` | 180 |
| `w-[280px]` | 280 | `max-h-[320px]` | 320 |
| `h-0.5` | 2 | `max-h-72` | 288 |
| `z-[300]` | z-index 300 | `rounded-[5px]` | radius 5 |
| `rounded-md` | radius 6 | `border-l-2` | border-left 2 |

Colors are verbatim from source: `border-border/30` = theme border 30% alpha,
`border-border/20` = 20%, `border-white/[0.06]` = rgba(255,255,255,0.06),
`border-[rgba(255,255,255,0.05)]` = rgba(255,255,255,0.05),
`border-[rgba(255,255,255,0.04)]` = rgba(255,255,255,0.04),
`bg-white/[0.02]` = rgba(255,255,255,0.02), `bg-white/[0.05]` = rgba(255,255,255,0.05),
`hover:bg-white/5` = rgba(255,255,255,0.05), `bg-[#1C1C21]`, `bg-[#202027]`, `bg-zinc-900`,
`bg-[#171a21]` (preview stage), `bg-popover` (theme), `text-muted-foreground` (theme),
`text-zinc-{300,400,500,600,700}`, `ring-blue-500/30`, `border-blue-500/60`, `bg-blue-500/10`.

---

## 1. `subtitle-panel.tsx` — the outer Subtitle panel (3 tabs)

### 1.1 JSX blocks and exact classes/strings

**Empty state (`captionClipIds.length === 0`), verbatim:**
```jsx
<div className="flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center">
  <Clock className="w-4 h-4 opacity-40" />
  <p>Select a caption clip to edit subtitles</p>
</div>
```
- Root: `flex` + `flex-col` + `items-center` + `justify-center` + `h-full` (100% height) +
  `text-muted-foreground` + `text-[9px]` (9px) + `gap-1` (4px) + `px-2` (8px left/right) +
  `text-center`.
- Icon: **`Clock`**, `w-4 h-4` = 16×16px, `opacity-40` (0.4 opacity). No other icon in this file.
- Exact label: **"Select a caption clip to edit subtitles"**. This is the ONLY default empty state
  in this file (no caption clips at all → full panel replaced by this message).
- No tabs render in the empty state.

**Populated root, verbatim:**
```jsx
<div className="flex flex-col h-full min-h-0 overflow-hidden">
  <Tabs defaultValue="edit" className="flex flex-col h-full">
    <TabsList className="studio-tabbar flex-none px-3 justify-start gap-0 h-auto border-b border-[rgba(255,255,255,0.05)] rounded-none bg-transparent shrink-0">
      <TabsTrigger value="edit"       className="text-[11px] h-9 px-4 rounded-none font-medium">Edit</TabsTrigger>
      <TabsTrigger value="animations" className="text-[11px] h-9 px-4 rounded-none font-medium">Animations</TabsTrigger>
      <TabsTrigger value="presets"    className="text-[11px] h-9 px-4 rounded-none font-medium">Presets</TabsTrigger>
    </TabsList>
    ...
  </Tabs>
</div>
```
- Root: `flex flex-col h-full min-h-0 overflow-hidden` = column flex, height 100%, min-height 0, overflow hidden.
- `Tabs`: `defaultValue="edit"` (default active tab = **Edit**), `className="flex flex-col h-full"`.
- `TabsList`: `studio-tabbar flex-none px-3 (12px) justify-start gap-0 h-auto border-b border-[rgba(255,255,255,0.05)] rounded-none bg-transparent shrink-0`.
- Each `TabsTrigger`: `text-[11px]` (11px), `h-9` (36px), `px-4` (16px), `rounded-none`, `font-medium`.

**Tab contents (verbatim classes):**
- `<TabsContent value="edit" className="flex-1 overflow-hidden mt-0">` →
  inner `<div className="flex flex-col h-full overflow-hidden" style={{ color:"#d2c4b3", fontSize:"10px", gap:"0px", letterSpacing:"0", lineHeight:"12px", padding:"0px 0px" }}>`
  - Inline style overrides: color **#d2c4b3**, font-size **10px**, gap **0px**, letter-spacing **0**,
    line-height **12px**, padding **0px 0px**.
  - Header row: `<div className="flex items-center justify-between px-3 py-1.5 border-b border-[rgba(255,255,255,0.04)] shrink-0">`
    - `<span className="text-[10px] font-medium truncate max-w-[80px]" title={…}>` — text =
      `` `${captionClipIds.length} captions` `` when >1 selected, else `clip?.name ?? "Subtitle"`.
      `title` uses the same string. 10px font, max-width 80px, truncated.
    - `<span className="text-[8px] text-muted-foreground shrink-0">SUBTITLE</span>` — exact uppercase
      label **"SUBTITLE"**, 8px.
  - Edit panel host: `<div className="flex-1 min-h-0 overflow-hidden flex flex-col">` containing
    `<SubtitleEditPanel clipIds={captionClipIds} details={clipDetails} />`.
- `<TabsContent value="animations" className="flex-1 overflow-hidden mt-0">` → `<AnimationGalleryPanel />`.
- `<TabsContent value="presets" className="flex-1 overflow-hidden mt-0">` → `<PresetGalleryPanel />`.

### 1.2 Sub-panels / tabs count and names
**3 tabs**, in order: **Edit** (`edit`, default), **Animations** (`animations`), **Presets** (`presets`).
The Edit tab hosts `SubtitleEditPanel` with its own 8 section components (see §2). The Animations
and Presets tabs are mounted from sibling gallery components (not part of the 9 target files).

### 1.3 Caption-clip selection logic (which clips get edited)
`captionClipIds` = useMemo over `[selection, clipId, allClips]`:
1. If `selection.length > 0`: every selected id whose `allClips[id]?.type === "caption"`.
2. If none: `clipId` (active clip) when its type is `"caption"`.
3. If still none: **every** clip in `allClips` with `type === "caption"`.
`clipDetails` passed to the edit panel = `allClips[firstCaptionId]?.details || {}` (only the FIRST
caption's details are used to initialize the shared property display; property writes broadcast to all).
Hooks: `useEngineSelector(selectActiveClip)`, `useEngineActiveId()`, `useEngineSelector(selectSelection)`,
`useEngineSelector((p:any) => p.clips || {})`. No commands dispatched in this file.

---

## 2. `subtitle-edit-panel.tsx` — property editor (0 tabs, 8 stacked collapsible sections)

### 2.1 State, selection model, multi-edit semantics
- Props: `{ clipIds: string[]; details: Record<string, any> }`.
- `safeClipIds` normalizes string→[string]; `firstClipId = safeClipIds[0] ?? ''`.
- `clipsMap = useEngineSelector(selectClipsMap)`; `firstClip = clipsMap[firstClipId]`.
- `selection` state: `{ type: "caption" | "line" | "word" | "multi-word"; wordIndices: number[]; lineIndex?: number }`,
  initially **`{ type: "caption", wordIndices: [] }`**.
- 3 `useEffect`s:
  1. If `safeClipIds.length > 1`, force selection back to caption-level (multi-edit guard).
  2. When `details.appliedTemplateId` changes (preset applied), force caption-level.
  3. When `details.words.length` changes (text re-tokenized), clamp indices to `[0, wordCount)`;
     if none survive, fall back to caption-level.
- `hasWordSelection = selection.type !== "caption" && selection.wordIndices.length > 0`.

### 2.2 Root JSX (verbatim)
```jsx
<ScrollArea className="flex-1 overflow-y-auto overflow-x-hidden no-scrollbar">
  <div className="flex flex-col gap-1 py-1">
    ...8 sections...
  </div>
</ScrollArea>
```
- `ScrollArea`: flex-1, `overflow-y-auto`, `overflow-x-hidden`, custom `no-scrollbar` (scrollbar hidden).
- Container: `flex flex-col gap-1 (4px) py-1 (4px top/bottom)`.

**Text section host block (verbatim):**
```jsx
<TextSection
  clipId={firstClipId}
  details={resolvedDetails}
  onPropertyChange={updateProp}
  showQuickStyles={false}
  beforeContent={
    <div className="border-b border-border/30 pb-2 mb-1">
      <div className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground">
        <span className="truncate">Caption Preview</span>
      </div>
      <CaptionPreview clipId={firstClipId} details={resolvedDetails}
        selection={selection} onSelectionChange={setSelection} />
    </div>
  }
/>
```
- `beforeContent` wrapper: `border-b border-border/30 pb-2 (8px) mb-1 (4px)`.
- Label row: `flex items-center gap-1 (4px) w-full px-1.5 (6px) py-1 (4px) text-[10px] (10px) font-medium text-muted-foreground`;
  exact label **"Caption Preview"**, truncated.
- **`showQuickStyles={false}`** — typography presets/treatments are intentionally hidden in the
  subtitle panel (they remain in the generic text panel where `showQuickStyles` defaults true).

The remaining 7 sections are direct children with only props, no wrapper JSX:
`TransformSection` (clipId, clip, onTransformChange=handleTransform, onPropertyChange=updateProp),
`LayoutSection` (details, onPropertyChange, selection), `FormatSection`, `ColorsSection`,
`BackgroundSection`, `SpacingSection`, `EffectsSection` (all details + onPropertyChange only).
Order: **Text(+Preview), Transform, Layout, Format, Colors, Background, Spacing, Effects**.

### 2.3 Broadcast helpers and every dispatched EditorCommand
- `dispatch = useEngineDispatch()`.
- `dispatchToAll(patch)` → for each id: `dispatch(updateDetails(id, patch))`.
- `dispatchToAllTransform(patch)` → for each id: `dispatch(updateTransform(id, patch))`.
  Note: X/Y/rotate/scaleX for a word selection are routed through `dispatchToAll` into per-word
  detail maps; only global transform goes through `updateTransform`.
- `updateProp(keyOrPatch, outerValue?)`: accepts a **string key** or a **patch object**.
  - Single-key fast path: if a word is selected and the key is in the per-word map → write
    `details[mapKey][wordIndex] = value` for every selected index and `dispatchToAll({[mapKey]: next})`.
  - Batch path (>1 key, e.g. Curve slider writes 5 box-radius keys at once): group keys by
    map target, deep-merge for `wordBackgrounds`, first-value for the other maps, then ONE
    `dispatchToAll(combined)`.
  - `effects` patches: per-word path normalizes `shadow/glow/stroke/outline` via
    `applyEffectMaster(normalizeEffectLayers(...), enabled !== false)` into `wordShadows`,
    `wordGlows`, `wordStrokes`, `wordOutlines`; global path merges into `details.effects`.
  - Otherwise `dispatchToAll({ [key]: value })`.
- `handleTransform(property, value)`: word-selected X/Y/rotate/scaleX → per-word maps
  `wordXs` / `wordYs` / `wordRotations` / `wordScales`; else `dispatchToAllTransform({[property]:value})`.
- `handleOpacity(value)`: normalizes `/100` clamped to `[0,1]`, then
  `dispatchToAllTransform({ opacity: normalized })`.
- EditorCommand shapes (from `engine/commands/part_01.ts`, `part_02.ts`):
  - `updateDetails(id, patch)` → `{ type: "UPDATE_CLIP", payload: { clipId: id, details: patch } }`.
  - `updateTransform(id, patch)` → `{ type: "UPDATE_CLIP", payload: { clipId: id, transform: patch } }`.
  - `selectClip(id)` → `setSelection([id])` → `{ type: "SET_SELECTION", payload: { clipIds: [id] } }`.
  - `setPlayhead(timeMs)` → `{ type: "SET_PLAYHEAD", payload: { timeMs: Math.max(0, timeMs) } }`.
  No add/delete/split commands are dispatched in any of the 9 target files.

### 2.4 Per-key → per-word map table (verbatim, both paths identical)
| global key | per-word map |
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
| `transform.x` | `wordXs` |
| `transform.y` | `wordYs` |
| `transform.rotate` | `wordRotations` |
| `transform.scaleX` | `wordScales` |
| `boxBackgroundEnabled`, `boxColor`, `boxOpacity`, `boxPaddingX`, `boxPaddingY`, `boxRadius`, `boxRadiusTL`, `boxRadiusTR`, `boxRadiusBL`, `boxRadiusBR`, `boxRadiusLinked`, `boxBlur`, `boxBorderWidth`, `boxBorderColor`, `boxShadow2`, `boxStyle`, `boxGradientColorA`, `boxGradientColorB`, `boxGradientAngle`, `boxGradientType` | **`wordBackgrounds`** (per-index object holding the full box config) |
| `effects.shadow/glow/stroke/outline` | `wordShadows` / `wordGlows` / `wordStrokes` / `wordOutlines` |

`resolvedDetails` overlays the FIRST selected word's values (`pw(map, global) = map?.[first] ?? global`)
for all of the above plus `boxKeys` from `wordBackgrounds[first]`, and resolves
`wordShadows/Glows/Strokes/Outlines` into `resolvedEffects` via `resolvePerWordEffect`.

---

## 3. `caption-preview.tsx` — the DOM "Caption Preview" inside the Edit tab

### 3.1 Geometry, scaling and stage
- `text = details.text ?? ""`, `words = details.words ?? []`, `lineBreaks = details.lineBreaks ?? []`.
- `captionContainerWidth = details.width ?? 800` (read but not used for scale — see next).
- `fontSize = details.fontSize ?? 64`; `lineHeightStr = String(details.lineHeight ?? "1.2")`,
  `"normal"` → 1.2, else `parseFloat(...) || 1.2`; `wordSpacingPx = parseFloat(String(details.wordSpacing ?? "0")) || 0`.
- `PREVIEW_CAPTION_WIDTH = 800` FIXED reference; `scale = containerWidth === 0 ? 1 : min(1, containerWidth / 800)`;
  `scaledFontSize = round(fontSize * scale)`; `scaledLineHeight = round(scaledFontSize * lineHeight)`.
- `ResizeObserver` on the stage sets `containerWidth` from `entry.contentRect.width`.
- Stage root (verbatim):
```jsx
<div ref={containerRef}
  className="relative w-full rounded flex items-center justify-center"
  style={{ minHeight: panelMinHeight, padding: "12px", backgroundColor: "#171a21" }}
  tabIndex={0}
  onKeyDown={(e) => { if (e.key === "Escape") onSelectionChange({ type: "caption", wordIndices: [] }); }}>
```
  - `relative w-full rounded flex items-center justify-center`; inline min-height computed below,
    **padding 12px**, background **#171a21**. `tabIndex=0`. **Escape** clears selection to caption-level.
- `panelMinHeight = max(120, min(200, contentNeededHeight))` where
  `contentNeededHeight = estimatedRowsForHeight * scaledLineHeight + (isLineLevel ? 0 : 2*roundedPadYForHeight + 2*roundedBorderForHeight) + 24`
  ("24" = outer 12px padding each side); `estimatedRowsForHeight = max(1, ceil(wordsForHeight / max(1, floor(800 / max(1, scaledFontSize*5)))))`;
  `wordsForHeight = effectiveWords.length || 1`.
- Fit-to-panel zoom: `fitScale = min(1, availW / neededW)` where `availW = container.clientWidth - 24`,
  `neededW = max(el.scrollWidth, maxWordW + 16)` measured over `[data-word-index]` spans; applied as
  `transform: scale(fitScale)` with `transformOrigin: "center center"`. Re-measured on ResizeObserver
  of both text element and stage, and on `document.fonts.ready`.

### 3.2 Word/line derivation
- `effectiveWords`: if `words.length > 0` use them; else derive ONE synthetic word from the first
  whitespace token of `text` with `{word: first, start:0, end:1000}` (unifies the "Caption" fresh-clip
  case with the word-rows path).
- `wordRows`: if `lineBreaks` empty → one row; else slice `effectiveWords` at each break index,
  filter empty rows; each row carries `startIndex` so word indices remain absolute.
- `findWordIndex(target)` uses `closest("[data-word-index]")`.

### 3.3 Selection interactions (all click handlers, exact behavior)
- `handleTextClick` on the whole text block:
  - Click on line gutter (`closest("[data-line-index]")`) → `onSelectionChange({ type:"line", wordIndices:[all row indices], lineIndex: rowIdx })`.
  - Click on a word with **Shift**: toggle that index in `selection.wordIndices`, sort ascending;
    empty → `{type:"caption", wordIndices:[]}`; 1 → `{type:"word"}`; >1 → `{type:"multi-word"}`.
  - Click on a word without Shift → `{type:"word", wordIndices:[wordIdx]}`.
  - Click on empty space → `{type:"caption", wordIndices:[]}`.
- Each word `<span>` has its own `onClick` with `e.stopPropagation()` implementing the same
  Shift-toggle logic; both the outline wrapper span and inner span carry
  `data-word-index={wordIndex}` and `data-row-index={rowIdx}`.
- Gutter button (verbatim):
```jsx
<button type="button" data-line-index={rowIdx} aria-label={`Select line ${rowIdx + 1}`}
  className="cursor-pointer bg-transparent border-l-2 border-transparent hover:border-white/20"
  style={{ position:"absolute", left:"-20px", top:0, bottom:0, width:"16px", padding:"0 4px" }} />
```
  - 16px wide hit strip, 20px left of the row, transparent 2px left border turning white/20 on hover,
    label "Select line N".

### 3.4 Rendered blocks — verbatim styles
Text block (`effectiveWords.length > 0`), inline style:
```js
{
  ...effectiveTextStyle, ...containerBoxStyle,
  fontSize: scaledFontSize, lineHeight: scaledLineHeight,
  textAlign: effectiveTextStyle.textAlign ?? "center",
  maxWidth: "100%", overflowWrap: "break-word", pointerEvents: "auto", userSelect: "none",
  display: "flex", flexDirection: "column", gap: 0,
  outline: isCaptionSelected ? "2px solid #4ea1ff" : undefined,
  borderRadius: isCaptionSelected ? "6px" : undefined,
  alignItems: align === "center" ? "center" : align === "right" ? "flex-end" : "flex-start",
  transform: fitScale < 1 ? `scale(${fitScale})` : undefined,
  transformOrigin: "center center",
}
```
- `isCaptionSelected = selection.type === "caption" && selection.wordIndices.length === 0` →
  blue 2px outline `**#4ea1ff**` and 6px radius.
- `effectiveTextStyle` = `calculateTextStyles(details)` with gradient props stripped when any
  `wordGradients` exist (`backgroundImage`, `backgroundClip`, `WebkitBackgroundClip`,
  `WebkitTextFillColor` set to `undefined`).

Row div inline style:
```js
{ display:"flex", flexDirection:"row", flexWrap:"wrap", alignItems:"center",
  gap: wordSpacingPx > 0 ? "0px" : "2px",
  justifyContent: justifyContentForAlign(resolveLineAlignment(details, rowWordIndices).align),
  width:"100%", position:"relative" }
```
- Alignment resolution: `wordTextAligns[idx]` override (lowest index in row wins, values
  `left|center|right|justify`) else global `textAlign` (default `"center"`); CSS mapping
  `center→center`, `right→flex-end`, `justify→space-between`, else `flex-start`.

Word span inline style (complete field list):
```js
{
  display:"inline-block", flex:"0 0 auto", lineHeight:"normal",
  color: resolvedGrad ? "transparent" : (perWordColors[i] ?? details.color ?? "#ffffff"),
  fontWeight: perWordWeights[i], fontStyle: perWordFontStyles[i],
  textDecoration: perWordDecorations[i], textTransform: perWordTextTransforms[i],
  fontFamily: perWordFontFamilies[i], letterSpacing: perWordLetterSpacings[i],
  opacity: perWordOpacities[i],
  fontSize: perWordSizes[i] ? `${perWordSizes[i]*scale}px` : undefined,
  transform: perWordRotations[i] ? `rotate(${perWordRotations[i]}deg)` : undefined,
  textShadow: buildWordTextShadow(i),
  WebkitTextStroke: wordStroke ? `${wordStroke.width*scale}px ${wordStroke.color}` : undefined,
  paintOrder: wordStroke ? "stroke fill" : undefined,
  padding: `${max(1,round(1*scale))}px ${max(2,round(2*scale))}px`,
  border: isSelected ? "1px solid #4ea1ff" : "1px solid transparent",
  borderRadius: "4px", cursor: "pointer",
  ...(per-word box background block if wbg?.boxBackgroundEnabled),
  backgroundImage: resolvedGrad ? gradientBg : undefined,
  backgroundClip: resolvedGrad ? "text" : undefined,
  WebkitBackgroundClip: resolvedGrad ? "text" : undefined,
}
```
- Selected word border: **1px solid #4ea1ff**; unselected transparent 1px; radius 4px.
- Per-word gradient fallback: `linear-gradient(${angle ?? 90}deg, ${colorA || "#ffffff"}, ${colorB || "#c4b5fd"})`
  or radial `radial-gradient(circle, …)`; resolved per-word first, then global `textGradient.enabled`.

### 3.5 Per-word effect rendering math (verbatim defaults)
- `hexToRgba(color, opacity)`: 3- or 6-digit hex → `rgba(r, g, b, o)` with `o` clamped `[0,1]`;
  non-hex passed through; empty → `"transparent"`.
- Shadow layers (`normalizeEffectLayers`): skip `enabled === false`; color default `#000000` @ opacity `0.5`;
  string `${x ?? 0}px ${y ?? 0}px ${blur ?? 0}px ${color}`.
- Glow layers: skip disabled; `intensity ?? 1`, `radius = blur ?? 18`, `spread ?? 0`,
  color default `#FFFFFF` @ opacity `1`; `r = min(radius,14)*intensity + spread`;
  emitted twice: `0 0 ${r}px ${color}, 0 0 ${r*0.4}px ${color}` (clamp ×0.4 stack).
- Global fallback (only when no per-word shadow/glow entry): `effects.shadow.enabled` layers and
  `effects.glow.enabled` layers with the same math.
- Stroke: first enabled layer → `{ width: l.width ?? 2, color: hexToRgba(l.color ?? "#000000", l.opacity ?? 1) }`;
  global `effects.stroke` fallback; `WebkitTextStroke` scaled by `scale`.
- Outline: same shape/width/color defaults; when present it wraps the word in an OUTER span with
  `{ WebkitTextStroke: `${width*scale}px ${color}`, paintOrder:"stroke fill", color:"transparent" }`
  and the inner span keeps the normal word style.
- Per-word background (when `wbg.boxBackgroundEnabled`): solid → `hexToRgba(c ?? "#000000", o ?? 1)`;
  glass → `rgba(255,255,255, o*0.15)`; gradient → linear/radial with A `#ffffff`, B `#c4b5fd`, angle 90;
  padding `${(boxPaddingY ?? 4)*scale}px ${(boxPaddingX ?? 8)*scale}px`;
  radius TL/TR/BR/BL each `(corner ?? boxRadius ?? 4)*scale`; border when `boxBorderWidth > 0`
  with default `#ffffff`; box-shadow `${bs.x??0}px ${bs.y??0}px ${bs.blur??0}px ${bs.color??"#000000"}`;
  backdropFilter blur (glass → `max(boxBlur ?? 0, 12)`).
- Global container box defaults (caption-preview, verbatim): `boxColor ?? "#000000"`,
  `boxOpacity = details.boxOpacity !== undefined ? Number(...) : **1**`, `boxPaddingX ?? 16`,
  `boxPaddingY ?? **8**`, `boxRadius ?? 8`, each corner falls back to `boxRadius`, `boxBlur ?? 0`,
  `boxBorderWidth ?? 0`, `boxBorderColor ?? "#ffffff"`, `boxStyle ?? "solid"`,
  gradient A `#ffffff`, B `#c4b5fd`, angle 90, type `"linear"`.
- `behaviorMode = details.wordBehavior?.mode ?? "plain"`;
  `isLineLevelMode = mode === "stackedLines" || mode === "doubleLine"` → container carries ONLY
  `borderRadius` + `boxShadow` from the box style (no padding/background), matching the player's
  per-row pills.
- Box style is computed by `buildCaptionBoxStyle({... scale})` from
  `render/shared/caption-box-style.ts`: when disabled returns `{}`; glass = `rgba(255,255,255, solidOpacity*0.15)`;
  solid = hex→rgba; gradient needs both colors; `rounded(v) = scale===1 ? v : max(1, round(v*scale))`;
  padding `${rounded(padY)}px ${rounded(padX)}px`; radius string `TL TR BR BL`.

### 3.6 Empty text fallback (verbatim)
```jsx
<div style={{ ...effectiveTextStyle, ...containerBoxStyle, fontSize: scaledFontSize,
  lineHeight: scaledLineHeight, maxWidth: "100%", overflowWrap: "break-word",
  display: "flex", flexDirection: "column", gap: 0, alignItems: …,
  transform: fitScale < 1 ? `scale(${fitScale})` : undefined, transformOrigin: "center center" }}
  className="text-zinc-400">
  {text || "Caption preview"}
</div>
```
- Exact placeholder string **"Caption preview"**, color `text-zinc-400`.

---

## 4. `caption-review-panel.tsx` — the Review list

### 4.1 Root and header (verbatim)
```jsx
<div className="flex flex-col h-full min-h-0">
  <div className="flex items-center justify-between px-2 py-1.5 border-b border-border/30 shrink-0">
    <span className="text-[10px] font-medium text-zinc-400">Review ({captionClips.length})</span>
  </div>
  <ScrollArea className="flex-1 min-h-0">
    <div className="flex flex-col gap-1.5 p-2">
      {captionClips.map(c => <CaptionReviewItem key={c.id} clip={c}
        isActive={activeClipId === c.id} onClick={() => handleSelect(c.id)} onTimeClick={handleSeek} />)}
    </div>
  </ScrollArea>
</div>
```
- Root: `flex flex-col h-full min-h-0`.
- Header: `flex items-center justify-between px-2 (8px) py-1.5 (6px) border-b border-border/30 shrink-0`.
  Label exact string **`Review (N)`** — 10px, font-medium, `text-zinc-400`, N = number of caption clips.
- Scroll list: `ScrollArea flex-1 min-h-0`; inner `flex flex-col gap-1.5 (6px) p-2 (8px)`.
- **Empty state: returns `null`** (component renders nothing when `captionClips.length === 0`).

### 4.2 Caption list row layout (verbatim)
Row root:
```jsx
<div className={`flex flex-col rounded-md border transition-[border-color,background-color,box-shadow] cursor-pointer ${
  isActive
    ? "border-blue-500/60 bg-blue-500/10 ring-1 ring-blue-500/30"
    : "border-border/20 bg-white/[0.02] hover:bg-white/[0.05] hover:border-border/40"
}`} onClick={onClick}>
```
- `flex-col`, `rounded-md` (6px radius), 1px border, transition on border/bg/shadow, pointer cursor.
- Active: `border-blue-500/60`, `bg-blue-500/10`, `ring-1` (1px) `ring-blue-500/30`.
- Inactive: `border-border/20`, `bg-white/[0.02]` (rgba(255,255,255,0.02)),
  hover `bg-white/[0.05]` + `border-border/40`.

**Time range sub-row:**
```jsx
<div className="flex items-center gap-1 px-2 py-1 border-b border-border/15">
  <button className="text-[8px] font-mono text-zinc-500 hover:text-zinc-300 transition-colors"
    onClick={(e)=>{ e.stopPropagation(); onTimeClick(clip.display.from); }} title="Seek to start">
    {formatTime(clip.display.from)}
  </button>
  <span className="text-[8px] text-zinc-700">→</span>
  <button className="text-[8px] font-mono text-zinc-500 hover:text-zinc-300 transition-colors"
    onClick={(e)=>{ e.stopPropagation(); onTimeClick(clip.display.to); }} title="Seek to end">
    {formatTime(clip.display.to)}
  </button>
  {clip.name && <span className="text-[8px] text-zinc-600 ml-auto truncate max-w-[80px]">{clip.name}</span>}
</div>
```
- Two 8px monospace time buttons (`formatTimeZeroPadded as formatTime` from `@/lib/format/time`),
  `title="Seek to start"` / `title="Seek to end"`; separator **`→`** (8px, zinc-700);
  optional clip name 8px zinc-600, `ml-auto`, max-width 80px, truncated.

**Text preview sub-row:**
```jsx
<div className="px-2 py-2">
  {words.length > 0 ? (
    <div style={previewStyle}>
      {words.map((w,i) => (
        <span key={i} style={{ color: isKw ? keywordColor : previewStyle.color,
                               fontWeight: isKw ? 800 : previewStyle.fontWeight }}>
          {w.word}{" "}
        </span>
      ))}
    </div>
  ) : (
    <p style={previewStyle}>{text || "Empty caption"}</p>
  )}
</div>
```
- `px-2 py-2` = 8px/8px. Exact fallback string **"Empty caption"**.
- Keyword/power word detection: `w.is_keyword || w.is_power` → color `keywordColor`, weight **800**;
  `keywordColor = d.isKeywordColor || d.activeColor || "#FFD700"` (gold).
- `previewStyle` inline (verbatim defaults): `fontFamily: d.fontFamily || "Inter"`,
  `fontWeight: d.fontWeight || 400`, `fontSize: "12px"`, `fontStyle: d.fontStyle || "normal"`,
  `textTransform: d.textTransform || "none"`, `letterSpacing: d.letterSpacing || "normal"`,
  `lineHeight: d.lineHeight || 1.2`, `textAlign: d.textAlign || "center"`,
  `color: d.color || "#FFFFFF"`, `textShadow: textShadows || undefined`,
  `WebkitTextStroke: d.borderWidth ? `${d.borderWidth}px ${d.borderColor || "transparent"}` : undefined`,
  `paintOrder: "stroke fill"`, `textDecoration: d.textDecoration || "none"`, `wordBreak: "break-word"`.
- `textShadows`: `boxShadow` → `${x}px ${y}px ${blur}px ${color}`; glow enabled →
  `0 0 ${radius ?? blur ?? 18}px ${color ?? "#c4b5fd"}`; joined with ", ".

### 4.3 Data selection, sorting and dispatched commands
- `captionClips`: all clips with `type === "caption"`, **sorted ascending by `display.from`**.
- `activeClipId`: if `selection.length === 1` → `selection[0]`; else active `clip?.id`; else `null`.
- `handleSelect(clipId)` → `dispatch(selectClip(clipId))` → `SET_SELECTION { clipIds:[clipId] }`.
- `handleSeek(timeMs)` → `dispatch(setPlayhead(timeMs))` → `SET_PLAYHEAD { timeMs: max(0,timeMs) }`.
- Time-button clicks call `e.stopPropagation()` so they seek without changing selection; row click selects.
- Hooks: `useEngineSelector(selectActiveClip)`, `useEngineSelector(selectSelection)`,
  `useEngineSelector((p:any)=>p.clips||{})`, `useEngineDispatch()`. `useMemo` for list/active id,
  `useCallback` for handlers. No Lucide icons in this file (the `→` is a literal character).

---

## 5. `components/caption-settings-section.tsx` — "Caption Settings" (collapsible, default OPEN)

### 5.1 Header (verbatim)
```jsx
<div className="border-b border-border/30">
  <div role="button" tabIndex={0} onClick={() => setIsOpen(!isOpen)}
    onKeyDown={(e) => e.key === 'Enter' && setIsOpen(!isOpen)}
    className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer">
    {isOpen ? <ChevronDown className="w-2 h-2 shrink-0" /> : <ChevronRight className="w-2 h-2 shrink-0" />}
    <span className="truncate">Caption Settings</span>
  </div>
```
- `isOpen` initial **`true`** (default expanded). Enter key toggles.
- Icons: **`ChevronDown` / `ChevronRight`**, each `w-2 h-2` = 8×8px, `shrink-0`.
- Header classes: `flex items-center gap-1 (4px) w-full px-1.5 (6px) py-1 (4px) text-[10px] (10px)
  font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer`.
- Exact label **"Caption Settings"**.
- Body when open: `<div className="pb-0.5 px-1.5">` = padding-bottom 2px, left/right 6px.

### 5.2 Four button-group rows (verbatim classes and options)
Every row: `<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">` =
flex, gap 4px, padding-y 2px, hover bg rgba(255,255,255,0.05), radius 4px.
Label span: `text-[10px] text-muted-foreground w-12 flex-none truncate` = 10px, width 48px.
Control wrapper: `flex-1 min-w-0` → inner `flex gap-1` (4px).

| # | Label | Options (verbatim values/labels) | Button classes | Default |
|---|---|---|---|---|
| 1 | **Lines** | `[1,2,3,4,5]` (numbers) | `h-5 w-5 p-0 text-[10px]` = 20×20px, 10px | `details.linesPerCaption || 2` |
| 2 | **Words** | `{value:"punctuationOrPause",label:"Auto"}`, `{value:"singleWord",label:"1"}`, `{value:"twoWords",label:"2"}` | `h-5 px-1 text-[9px] flex-1` = 20px high, 4px sides, 9px | `"punctuationOrPause"` |
| 3 | **Show** | `["page","line","word"]` (labels capitalized via `capitalize`) | `h-5 px-1 text-[9px] flex-1 capitalize` | `"page"` |
| 4 | **Anim** | `["none","fade","scale","slide"]` (capitalized) | `h-5 px-1 text-[9px] flex-1 capitalize` | `"none"` |

- All buttons: `size="sm"`, `variant = selected ? "secondary" : "ghost"`.
- Click handlers: `onPropertyChange("linesPerCaption", num)`, `onPropertyChange("wordsPerLine", option.value)`,
  `onPropertyChange("showObject", option)`, `onPropertyChange("animation", option)`.
- **No sliders, no select dropdowns, no color inputs, no Lucide icons beyond the header chevrons** in this file.

> Note: this component is NOT imported by `subtitle-edit-panel.tsx` (the active subtitle editor uses
> `LayoutSection` for layout/animation-ish behavior instead). It is documented because it was
> explicitly requested and is present in the panels/components folder.

---

## 6. `components/caption-colors-section.tsx` — "Caption Colors" (collapsible, default CLOSED)

### 6.1 Header (verbatim)
```jsx
<div className="border-b border-border/30">
  <div role="button" tabIndex={0} onClick={() => setIsOpen(!isOpen)}
    onKeyDown={(e) => e.key === 'Enter' && setIsOpen(!isOpen)}
    className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer">
    {isOpen ? <ChevronDown className="w-2 h-2 shrink-0" /> : <ChevronRight className="w-2 h-2 shrink-0" />}
    <span className="truncate">Caption Colors</span>
  </div>
```
- `isOpen` initial **`false`** (default collapsed). Enter toggles; `role="button"`, `tabIndex=0`.
- Icons: **`ChevronDown`/`ChevronRight`**, `w-2 h-2` = 8×8px.
- Label exact **"Caption Colors"**. Body: `<div className="pb-0.5 px-1.5">` (2px bottom, 6px sides).

### 6.2 ColorRow component (verbatim)
```jsx
<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
  <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">{label}</span>
  <div className="flex-1 min-w-0">
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <div className="relative">
          <div style={{ background: value }}
            className="absolute left-0.5 top-0.5 h-5 w-5 flex-none cursor-pointer rounded border border-border" />
          <Input className="pointer-events-none h-6 pl-8 text-[10px]" value={value} onChange={() => {}} />
        </div>
      </PopoverTrigger>
      <PopoverContent className="z-[300] w-[280px] p-4" side="bottom" align="end">
        <div className="flex w-[266px] cursor-grab justify-between rounded-t-lg bg-popover px-4 pt-4">
          <p className="text-sm font-bold">{title}</p>
          <X className="h-4 w-4 cursor-pointer text-muted-foreground" onClick={() => onOpenChange(false)} />
        </div>
        <ColorPicker value={value} format="hex" solid onChange={onChange} />
      </PopoverContent>
    </Popover>
  </div>
</div>
```
- Row: gap 4px, py 2px, hover rgba(255,255,255,0.05), radius 4px; label 10px, w-12 = 48px.
- Swatch: absolute `left:2px top:2px`, 20×20px (`h-5 w-5`), 4px radius (`rounded`), 1px border,
  background = current value.
- Hex text `Input`: `pointer-events-none h-6 pl-8 text-[10px]` = 24px high, 32px left padding, 10px font,
  read-only (`onChange={() => {}}`).
- Popover: `z-[300] w-[280px] p-4` = z-index 300, 280px wide, 16px padding, side bottom, align end.
- Popover header: `flex w-[266px] cursor-grab justify-between rounded-t-lg bg-popover px-4 pt-4`
  = 266px wide, 16px left/right + top padding; title `text-sm font-bold` (14px bold);
  close icon **`X`**, `h-4 w-4` = 16×16px, click sets open=false.
- `ColorPicker` props: `format="hex"`, `solid`, `onChange` — NO debounce prop, NO OK/Cancel buttons,
  changes are applied live.

### 6.3 Four color rows (exact labels, values, titles, handlers)
| Label | value expression | default | title string | onPropertyChange key |
|---|---|---|---|---|
| **Appeared** | `details.appearedColor \|\| "#ffffff"` | `#ffffff` | **"Appeared Color"** | `appearedColor` |
| **Active** | `details.activeColor \|\| "#ffffff"` | `#ffffff` | **"Active Color"** | `activeColor` |
| **Fill** | `details.activeFillColor \|\| "#ffffff"` | `#ffffff` | **"Active Fill Color"** | `activeFillColor` |
| **Emphasize** | `details.isKeywordColor \|\| "transparent"` | `"transparent"` | **"Emphasize Color"** | `isKeywordColor` |

Four independent `useState` booleans: `appearedColorOpen`, `activeColorOpen`, `activeFillColorOpen`,
`emphasizeColorOpen` (all initial `false`).
No sliders, no select dropdowns, no other icons in this file.

---

## 7. `utils/caption-text.ts` — re-tokenization (pure, no JSX)

- `CaptionWord = { word, start, end, is_keyword?, is_power? }`;
  `RetokenizedCaption = { words: CaptionWord[]; lineBreaks: number[] }`.
- `tokenize(text) = text.split(/\s+/).filter(Boolean)` (any whitespace run, drop empties).
- `retokenizeCaptionText(newText, previousWords)`:
  - Split new text on `"\n"` into lines; iterate lines.
  - Each token gets previous word's `start`/`end` **by position** (`prevIdx` increments across all lines);
    preserves `is_keyword`/`is_power` only when truthy.
  - No previous word → `{ word, start: Number.NaN, end: Number.NaN }` (NaN = "needs re-transcription").
  - After every non-trailing line that has ≥1 word, push `words.length` into `lineBreaks`
    (break index = index AFTER the last word of that line). Blank lines collapse (produce no break).
  - Called from `TextSection`'s Textarea `onChange`, which dispatches `text`, `words`, `lineBreaks`
    as three separate `onPropertyChange` calls (§8.1).

---

## 8. `utils/per-word-effects.ts` — pure normalization (no JSX)

Three historical effect representations are handled:
A) panel/object `{ enabled, layers:[...] }`; B) player array `[{enabled,...},...]`;
C) legacy single layer `{ enabled, ... }`.
- `normalizeEffectLayers(val): any[]` — array → itself; object with `.layers` array → `.layers`;
  any other truthy value → `[val]`; falsy → `[]`.
- `resolvePerWordEffect(map, wordIndex)` → `{enabled, layers} | undefined`:
  `undefined` when the map has no entry; `enabled = layers.length > 0 && layers.some(l => l?.enabled !== false)`.
- `applyEffectMaster(layers, enabled)` → `enabled ? layers : layers.map(l => ({...l, enabled: false}))`
  (never mutates input); the player has no master flag, so "off" disables every layer.
- `mergeEffects(current, patch)` → `{ ...(current ?? {}), ...(patch ?? {}) }`.

---

## 9. Sliders, color inputs, selects, controls of the rendered Edit panel (via sections)

These components are rendered directly by `subtitle-edit-panel.tsx`, so their defaults are part of
the subtitle UI. All `SliderInputRow` sliders are in `panels/components/slider-input-row.tsx`
(label 10px, slider + numeric field + reset on hover). Section headers use `SectionShell`
(`title`, `defaultOpen`, optional `enabled` switch and `actions`).

### 9.1 Text section (`text-section.tsx`, default OPEN, header "Edit")
- Header button classes: `flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium
  text-muted-foreground hover:text-white transition-colors cursor-pointer`; chevrons `w-2 h-2` (8px).
- Body: `pb-1 px-1.5` (4px bottom, 6px sides).
- **Textarea geometry (verbatim)**:
  ```jsx
  <Textarea value={text} onChange={…}
    className={cn("resize-none border border-white/[0.06] bg-[#1C1C21] px-2 py-1.5 text-[11px] leading-4 transition-colors focus-visible:border-[rgba(167,139,250,0.5)] focus-visible:ring-0",
      editorExpanded ? "min-h-[180px]" : "min-h-[84px]")}
    placeholder="Enter text" />
  ```
  - `resize-none`, border rgba(255,255,255,0.06), bg **#1C1C21**, padding 8px/6px, font **11px**,
    line-height `leading-4` = **16px**, focus border rgba(167,139,250,0.5), focus ring removed.
  - Collapsed min-height **84px**; expanded (toggle button `aria-pressed`) min-height **180px**.
  - Toggle button: `h-4 w-4` (16×16), title **"Expand editor"** / **"Collapse editor"**, icons
    `ChevronDown h-3 w-3` / `ChevronRight h-3 w-3 -rotate-90` (12px).
  - Character counter: `{String(text).length} characters` — `text-[8px] tabular-nums text-muted-foreground/50`.
  - Section label **"Text Box"** (10px). Default text when no details: `"Heading and some body"`.
  - `onChange` → `retokenizeCaptionText(newText, details.words ?? [])`, then three dispatches:
    `onPropertyChange("text", newText)`, `onPropertyChange("words", words)`,
    `onPropertyChange("lineBreaks", lineBreaks)`.
- Font picker popover: trigger `h-7 w-full` (28px), bg `#202027`, border white/0.06, `text-[11px]`;
  popover `z-[300] w-64 p-0` (256px), search Input `placeholder="Search fonts..."`, `h-6 text-[10px] pl-6`;
  category chips `h-5 px-2 text-[9px]`; font rows `px-2 py-1`, swatch `w-[72px] h-8` with `AaBbCcDd`;
  **`Star`** icon `h-3.5 w-3.5` strokeWidth 1.8, filled `#A78BFA` when favorite,
  aria-label "Add to favorites"/"Remove from favorites"; `Check h-2.5 w-2.5` on face rows.
  Icons: `ChevronDown`, `ChevronRight`, `Minus`, `Plus`, `Search`, `Star`, `Check`.
- Weight dropdown values: `"100"…"900"` (9 values), rows `h-6 text-[10px]`.
- Face dropdown: derived from `activeFontDef.weights` × {regular, italic} (up to 17 entries),
  active row `bg-emerald-500/15 text-emerald-300`.
- Font size: `Minus` button `h-7 w-7` → `max(1, fontSize-1)`; `NumericField w-[64px]` unit `"px"`,
  min 1 max 1000 step 1, default display `Number(fontSize)||120`; `Plus` button → `fontSize+1`;
  below it a `Slider` `min=8 max=200 step=1 value=[fontSize] className="flex-1 h-0.5"` (2px track).
- Quick styles/treatments are hidden here (`showQuickStyles={false}`), but when shown they are
  `TYPOGRAPHY_PRESETS` = [Title, Heading, Subtitle, Body, Impact, Elegant] and `DECORATIVE_TREATMENTS`
  = [Bold White, Uppercase, Glow Border, Yellow Highlight, Red Border] with specific color/weight
  presets (see source lines 37–54). **Not rendered in the subtitle panel.**

### 9.2 Transform section (`transform-section.tsx`, default CLOSED, header "Transform")
- Header: `role="button"`, `flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium
  text-muted-foreground hover:text-white transition-colors cursor-pointer`; chevrons `w-2 h-2` (8px).
- Body `pb-1 px-1.5`. Position row: label `w-14` (56px); three buttons Top/Center/Bottom with
  `offsetRatio = { top:-0.4, center:0, bottom:0.3 }` multiplied by canvas height (default 1080),
  writing `onTransformChange("y", targetY)`. Active button `bg-emerald-500/20 text-emerald-400`.
- PropertyRow layout: `flex items-center gap-1 px-1.5 py-0.5 hover:bg-white/5 rounded group`;
  label `text-[10px] w-12` (48px); `Slider` `h-0.5` (2px); `NumericField w-[52px]` precision 1;
  unit `text-[9px] w-3` (12px); reset button `RotateCcw w-2 h-2` (8px), opacity 0→100% on group hover.
  Keyframe stopwatch (`ParamStopwatch`) with add/remove at playhead; auto-keyframe when animated.
- Rows (label, property, value source, min, max, step, unit):
  - Position X → `x`, `transform.x ?? 0`, -4000…4000, 1, `"px"`
  - Position Y → `y`, `transform.y ?? 0`, -4000…4000, 1, `"px"`
  - Scale → `scaleX/scaleY`, `(scaleX*100)||100`, 1…500, 1, `"%"`
  - Rotation → `rotate`, `transform.rotate ?? 0`, -360…360, 1, `"°"`
  - Anchor X → `anchorX`, `(anchorX*100)||50`, 0…100, 1, `"%"`
  - Anchor Y → `anchorY`, `(anchorY*100)||50`, 0…100, 1, `"%"`
- `PROPERTY_DEFAULTS` used on reset; reset also clears all keyframes of that property.

### 9.3 Layout section (`layout-section.tsx`, `SectionShell title="Layout" defaultOpen`)
- Mode select (native `<select className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1">`,
  24px high, 10px): options **`straight` ("Straight"), `break` ("Break")**; default derived from
  `wordBehavior.layoutMode ?? (mode === "break" ? "break" : "straight")`. Writes `wordBehavior`
  (also sets `mode`).
- Power-row visible only with a word selection: label **"Power"**, selected word text, button text
  **`"Power ★"`** when `is_power` else **`"Set Power"`**; clicking toggles `words[i].is_power` and
  writes the whole `words` array.
- When mode = `break`: Break select options **`centre` ("Centre"), `splash` ("Splash")**, default `"centre"`;
  switches **"Isolate Power Word"** (`isolatePower`, default true) and **"Balance Lines"** (`balance`,
  default true); slider row **"Power Size"** min 40 max 100 step 1 unit `%`, default `60`,
  writes `breakRowScale = v/100` (default 0.6), reset → 0.6.

### 9.4 Format section (`format-section.tsx`, `SectionShell title="Format" defaultOpen`)
All rows use `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group`, label `w-12` 10px.
- **Style** toggle group (`type="multiple"`, grid-cols-2): items `bold` (icon **`Bold w-3 h-3`**,
  title "Bold") and `italic` (icon **`Italic w-3 h-3`**, title "Italic"); item classes `h-6 px-2`
  (24px). State derived from `fontWeight === "700"|"bold"` and `fontStyle === "italic"`; writes
  `fontWeight "700"/"400"` and `fontStyle "italic"/"normal"`.
- **Decor** toggle group: `underline` (**`Underline w-3 h-3`**, title "Underline") and
  `line-through` (**`Strikethrough w-3 h-3`**, title "Strike"); writes `textDecoration` joined with
  spaces or `"none"`.
- **Align** toggle group (`type="single"`, grid-cols-3): `left` (**`AlignLeft`**), `center`
  (**`AlignCenter`**), `right` (**`AlignRight`**), all `w-3 h-3`, item `h-6 px-2`, titles
  "Align left"/"Align center"/"Align right". Default `textAlign = "center"`.
- **Case** dropdown trigger `h-7 w-full` + `ChevronDown w-2 h-2`; popover `z-[300] w-32 p-0`;
  options **`none` ("As Typed"), `uppercase`, `lowercase`, `capitalize`**, rows `h-6 text-[10px]`.

### 9.5 Colors section (`colors-section.tsx`, header "Colors", default OPEN)
- Header button identical classes/chevrons `w-2 h-2`; body `pb-1 px-1.5`.
- **ColorRow** (local, distinct from caption-colors-section): swatch absolute `left-0.5 top-0.5 h-5 w-5`
  with checkerboard `repeating-conic-gradient(#808080 0% 25%, transparent 0% 50%) 50% / 8px 8px`
  for transparent; Input `pointer-events-none h-6 pl-8 text-[10px]`;
  popover `z-[300] w-[280px] p-4`, header `w-[266px] text-sm font-bold`, **`X h-4 w-4`**;
  `ColorPicker value format="hex" solid debounce={false}`; footer buttons **"Cancel"**
  (`bg-zinc-800`) and **"OK"** (`bg-blue-600`), both `px-3 py-1 text-[10px]`. Pending value pattern
  (changes applied only on OK; Cancel restores).
- Rows: **Fill** (key `color`, default `#ffffff`, title "Fill"); when Gradient enabled: **Color A**
  (default `color`, title "Gradient A"), **Color B** (default `#c4b5fd`, title "Gradient B").
- Gradient switch `PanelSwitch`, default from `textGradient.enabled` (fallback object:
  `{enabled:false, type:"linear", colorA:color, colorB:"#c4b5fd", angle:90}`).
- Type select options **`linear` ("Linear"), `radial` ("Radial")**, `h-6 w-full text-[10px]`.
- Angle: `Slider min=0 max=360 step=1 value=[angle ?? 90] className="flex-1 h-0.5"` plus
  `NumericField w-[46px] unit="°" min=0 max=360 step=1` (ariaLabel "Gradient angle"), shown only for linear.

### 9.6 Background section (`background-section/{index,part_01,part_02}.tsx`, `SectionShell title="Background" defaultOpen`)
- Header has `enabled={bgEnabled}` with a `PanelSwitch` action. `bodyClassName="flex flex-col gap-0.5 pb-1"`.
- Defaults (verbatim): `boxStyle ?? "solid"`, `boxColor ?? "#000000"`, `boxOpacity ?? 0.8`,
  `boxPaddingX ?? 16`, `boxPaddingY ?? 8`, `boxRadius ?? 8`, corners fall back to `boxRadius`,
  `boxBlur ?? 0`, `boxBorderWidth ?? 0`, `boxBorderColor ?? "#ffffff"`,
  `boxShadow2 ?? {enabled:false, color:"#000000", x:0, y:2, blur:8, opacity:0.5}`,
  gradient A `#ffffff`, B `#c4b5fd`, angle 90, type `"linear"`.
- Enabling the switch stamps `boxColor="#000000"` if missing/transparent and `boxOpacity=0.8`
  if undefined/0 before setting `boxBackgroundEnabled=true`.
- **Fill** select: `solid`/`gradient`/`glass` (labels Solid/Gradient/Glass). Choosing gradient stamps
  all four gradient defaults so the native export gate sees colors.
- Solid: ColorChip + HexInput (`w-20`=80px, `h-5`=20px, `text-[10px] font-mono`, only commits on
  `/^#[0-9A-Fa-f]{6}$/`, reverts invalid on blur). Popover `w-[260px] p-3`, side left, title `text-xs font-medium`,
  **`X w-3 h-3`**, Cancel/OK buttons.
- Gradient: Type select `linear`/`radial`; Color A / Color B ColorChip+HexInput; Angle slider
  min 0 max 360 step 1 unit `deg`, default 90 (linear only).
- Glass: Blur slider min 0 max 40 step 1 unit `px`, default 12 (glass only).
- Always: **Opacity** 0–100 step 1 `%` default 80 (writes /100); **Pad X** 0–120 default 16;
  **Pad Y** 0–120 default 8; **Curve** 0–120 default 8 (when corners linked; writes all 5 radius
  keys atomically) or **TL/TR/BL/BR** each 0–120 default=`boxRadius` (when unlinked);
  **Blur** 0–40 default 0; **Border** 0–10 default 0 plus border ColorChip/HexInput when >0;
  link/unlink button `h-5 w-5` with **`Link2`/`Unlink` w-3 h-3** icons, titles "Unlink corners"/"Link corners".
- Reset button exact label **"Reset to defaults"** — writes the full default object above.
- NOTE: Background Shadow (boxShadow2) UI was removed; only reset clears it. Outline effect UI was
  also removed from the Effects section (native parsing kept for backward compatibility).

### 9.7 Spacing section (`spacing-section.tsx`, `SectionRenderer` from `section-renderer`)
`SectionSpec` title **"Spacing"**, three `range` fields:
| label | key | min | max | step | defaultValue | write format |
|---|---|---|---|---|---|---|
| Letter | `letterSpacing` | -5 | 20 | 0.1 | 0 | `"${v}px"` |
| Word | `wordSpacing` | -5 | 20 | 0.1 | 0 | `"${v}px"` |
| Line H | `lineHeight` | 0.5 | 3 | 0.1 | 1.5 | `String(v)` |

`"normal"` lineHeight reads as 1.5. Fallback map mirrors the defaults.

### 9.8 Effects section (`effects-section/{index,part_01,part_02}.tsx`, `SectionShell title="Effects" defaultOpen`)
`openRow` state: `"shadow" | "glow" | "stroke" | null`, initial **`null`** (all layers collapsed).
**EffectLayerRow** (`part_01.tsx`): border-bottom rows; header button
`flex items-center gap-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors flex-1 text-left`
with chevrons `w-2 h-2` (8px), title, optional `(N layers)` label (`text-[9px]`) when >1 layer,
and a `PanelSwitch`; expanded body `pb-1 px-1.5 flex flex-col gap-0.5`; add button exact label
**"+ Add Layer"** (`mt-1 h-6 w-full text-[10px] rounded border border-dashed border-white/20`).
Layer card: `border border-border/20 rounded p-1.5 mb-1 flex flex-col gap-0.5`; header
`Layer {i+1}` (`text-[9px]`) + **"Remove"** button (red-300) shown only when >1 layer.
`ColorChip` = 20×20px swatch (`w-5 h-5 rounded-sm border border-white/20`, checkerboard for
transparent), popover `w-[260px] p-3` side left with Cancel/OK; `HexInput` as in §9.6.
Effect types, row titles, defaults and sliders:
- **Text Shadow** — layer `{x:2, y:2, blur:4, color:"#000000", opacity:0.5, enabled:true}`;
  sliders: Opacity 0–100 % default 50, Pos X -50…50 px default 2, Pos Y -50…50 px default 2,
  Blur 0–50 px default 4.
- **Glow** — layer `{color:"#FFFFFF", blur:18, intensity:1, spread:0, opacity:1, enabled:true}`;
  sliders: Blur 0–50 px default 18, Intensity 0–300 % default 100, Spread 0–50 px default 0,
  Opacity 0–100 % default 100.
- **Stroke** — layer `{color:"#000000", width:2, opacity:1, enabled:true}`;
  sliders: Thickness 0–20 px step 0.5 default 2, Opacity 0–100 % default 100.
- **Outline** — UI removed (comment at part_02.tsx line 131); native parsing retained.
Every update deep-merges at `details.effects` level so sibling effects are preserved.

---

## 10. How captions are drawn onto the video preview + default styling

### 10.1 Two rendering surfaces
1. **Mini "Caption Preview" inside the Edit tab** — pure DOM/React, `caption-preview.tsx` (§3).
   It uses `calculateTextStyles(details)` (`player/styles/part_01.ts`),
   `buildCaptionBoxStyle()` and `resolveLineAlignment()/justifyContentForAlign()` so it matches the
   full-size renderer. Word spans are rendered as `display:flex; flexWrap:wrap` rows with absolute
   per-word overrides from the `word*` maps; gradients use `background-clip:text`.
2. **Actual video preview / export** — the evaluated scene is produced in Rust
   (`rust/export/crates/evaluation/src/typography_eval/*`, `word_resolve.rs`) and drawn by the
   native render path (WebGPU/native preview canvas in `player/webgpu-preview-canvas.tsx` and the
   `render-graph` crate). The legacy TS `player/items/caption*.tsx` files no longer exist in the
   working tree (migration manifest lines 634–638 map them to `crates/octavius-playback/src/engine.rs`).
   `caption-layout.ts` documents that only alignment primitives remain in TS; the semantic layout
   evaluator moved to native, while the DOM preview uses CSS flex layout. `wordBehavior.mode`
   default is `"plain"` in the native builder (`builder.rs:85–92`); manual line breaks come from
   `details.lineBreaks` (`builder.rs:118–129`).

### 10.2 Default styling — freshly generated caption (`utils/captions.ts`, `generateCaption`)
Verbatim `details` object (font info/options supplied by caller):
| field | default |
|---|---|
| `appearedColor` | `"#FFFFFF"` |
| `activeColor` | `"#50FF12"` (bright green) |
| `activeFillColor` | `"#7E12FF"` (purple) |
| `color` | `"#DADADA"` (light grey) |
| `backgroundColor` | `"transparent"` |
| `borderColor` | `"#000000"` |
| `borderWidth` | `5` |
| `text` | `captionLine.text` |
| `scaleX`, `scaleY` | `DEFAULT_CAPTION_SCALE` = **0.85** (`constants/constants.ts:22`) |
| `fontSize` | `fontInfo.fontSize` |
| `width` | `options.containerWidth` |
| `fontFamily`, `fontUrl` | from `fontInfo` |
| `textAlign` | `"center"` |
| `linesPerCaption` | `options.linesPerCaption` |
| `words` | from transcription; `start`/`end` converted seconds→ms (×1000) |
| `lineBreaks` | from `captionLine.lineBreaks` |
Clip: `type:"caption"`, `name:"Caption"`, `display.from/to` from `options.displayFrom + line.start/end*1000`,
`trim {from:0, to:displayTo-displayFrom}`, metadata `{sourceUrl, parentId}`.
`createCaptionLines` breaks lines when `currentLine.width + wordWidth > containerWidth - 100` or the
previous text ends with `"."`; new caption set after `linesPerCaption` lines or a sentence advance.

### 10.3 Default styling — manual "add caption" (`menu-item/captions.tsx:117–130`, `media-toolbar.tsx:478–482`)
- `type:"caption"`, `name:"Caption"` (default), display from playhead (or supplied), `to = from + 2000` ms,
  `trim {from:0, to:to-from}`.
- transform: `{x:0, y:0, scaleX:0.85, scaleY:0.85, rotate:0, opacity:1, flipX:false, flipY:false, anchorX:0.5, anchorY:0.5}`.
- details (fresh empty caption in media toolbar): `{ text:"Caption", fontSize:60, color:"#ffffff", textAlign:"center", scaleX:0.85, scaleY:0.85 }`.
- `Caption Preview` mini-panel fallback: `fontSize=64`, `color="#ffffff"`, `textAlign="center"`,
  `lineHeight=1.2`, `width=800` when details omitted; placeholder text **"Caption preview"**.
- `TextSection` fallback when no details: `fontFamily="Inter Variable"`, `fontSize=120`, text
  `"Heading and some body"`, weight `"400"`, style `"normal"`.

### 10.4 Default styling — `calculateTextStyles` (player text style calculator)
Verbatim fallbacks in the returned `React.CSSProperties`:
`position:"relative"`, `textDecoration: details.textDecoration||"none"`,
`WebkitTextStroke` from effects.stroke or `borderWidth>0`, `paintOrder:"stroke fill"`,
`textShadow` from shadow/glow stacks (or `filter: drop-shadow(...)` for gradient fills),
`fontFamily: details.fontFamily || "Inter"`, `fontWeight: details.fontWeight || "normal"`,
`fontStyle: details.fontStyle || "normal"`, `lineHeight: details.lineHeight || "normal"`,
`letterSpacing: details.letterSpacing || "normal"`, `wordSpacing: details.wordSpacing || "normal"`,
`wordWrap: details.wordWrap || "break-word"`, `wordBreak: details.wordBreak || "normal"`,
`textTransform: details.textTransform || "none"`, `fontSize: details.fontSize || "16px"`,
`textAlign: details.textAlign || "left"`, `color: details.color || "#000000"`,
`direction: details.direction || "ltr"`, `writingMode: details.writingMode || "horizontal-tb"`,
`maxWidth: details.maxWidth || details.width || 600` (the 600px value mentioned in caption-preview's
comment), `backgroundImage` from box gradient or text gradient,
`backgroundClip/WebkitBackgroundClip:"text"` + `WebkitTextFillColor:"transparent"` when gradient enabled.
Box background in this generic helper: `boxOpacity ?? **0.8**` (NOTE: differs from the caption
mini-preview's `?? 1`, which intentionally mirrors the caption word renderer), `boxPaddingX ?? 16`,
`boxPaddingY ?? 8`, `boxRadius ?? 8`, `boxBlur ?? 0`, `boxBorderWidth ?? 0`, `boxBorderColor ?? "#ffffff"`,
padding `${padY}px ${padX}px`, `width:"fit-content"`, `display:"block"`, auto margins for center/right.
Shadow color default `#000000` @ opacity 0.5; glow color default `#c4b5fd` @ opacity 1, blur 18.

### 10.5 Position
Captions are centered at y=0 in the base composition; `transform.y` is an absolute pixel translation
applied via `translateY()` (`transform-section.tsx` comments, lines 214–220). The Position presets
map `top → -0.4*canvasHeight`, `center → 0`, `bottom → +0.3*canvasHeight` (default canvas height 1080).
`anchorX/anchorY` default 0.5/0.5 (center anchor). `transform.x/y` default 0. `textAlign` default
`"center"` (fresh caption) while the generic text calculator defaults `"left"`.

---

## 11. Interaction / command inventory (single compact checklist)

**No add-caption, delete-caption, split, or undo command is dispatched in any of the 9 target files.**
All writes are `UPDATE_CLIP` (details/transform) plus these two selectors' commands from the Review panel:
- `caption-review-panel.tsx`: `selectClip` → `SET_SELECTION`; `setPlayhead` → `SET_PLAYHEAD`.
- `subtitle-panel.tsx`: none (read-only selectors).
- `subtitle-edit-panel.tsx`: `updateDetails` (per clip in selection, possibly per-word maps) and
  `updateTransform` (global x/y/scaleX/scaleY/anchor/rotate/opacity).
- `caption-preview.tsx`: only `onSelectionChange(setSelection)` — local React state, no engine dispatch.
- Section components: only `onPropertyChange`/`onTransformChange` callbacks that ultimately call
  `updateProp`/`handleTransform` above.

**Delete / add**: none in these 9 files. The word-layer "Remove" button in the Effects section and
"+ Add Layer" button remove/add effect **layers** inside `details.effects.*.layers` (or per-word
effect maps), not captions. Text re-tokenization can shrink/grow `details.words`; there is no
separate word add/delete UI.

**Edit interactions summary**: click word / shift-click multi-word / click line gutter / click empty
space / Escape to clear (§3.3); textarea typing re-tokenizes (§8); button groups and dropdowns for
lines/words/show/anim (§5) and color popovers with OK/Cancel (§6, §9.5, §9.6, §9.8); sliders and
numeric fields with hover reset on every property row (§9); power-word toggle (§9.3); link/unlink
corner radii (§9.6); panel switches for background, gradient, isolate/balance, effect enable (§9.3–9.8).

**Everything rendered in these files is collapsible except the tab bar, header rows, preview stage,
and list rows.** Default open/closed: Caption Settings = OPEN, Caption Colors = CLOSED, Text = OPEN,
Transform = CLOSED, Layout = OPEN, Format = OPEN, Colors = OPEN, Background = OPEN, Spacing = OPEN
(SectionRenderer default unspecified → treat as open per SectionShell usage), Effects = OPEN with all
effect rows CLOSED.
