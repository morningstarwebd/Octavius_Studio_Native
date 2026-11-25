# 01_TEXT — Exhaustive research: Text editing surface (React/TypeScript → GPUUI conversion reference)

Base: `D:\Octavius_Studio_Native\apps\editor-ui\src\`

Files read in full (8 requested + 4 supporting files read for the preview/data-flow explanation):

| # | Requested file | Role |
|---|---|---|
| 1 | `features/editor/panels/text-properties-panel.tsx` | The **Text** right-hand properties panel (201 lines). Container + dispatch hub. |
| 2 | `features/editor/panels/components/text-section.tsx` | "Edit" collapsible: text box, font/weight/face/size, presets, treatments (542 lines). |
| 3 | `features/editor/menu-item/texts.tsx` | "Add text" insert menu item (154 lines). Engine-first ADD_CLIP path. |
| 4 | `features/editor/utils/text.ts` | Pure text measurement / HTML→plain-text utilities (215 lines). No JSX. |
| 5 | `features/editor/panels/components/format-section.tsx` | "Format" collapsible: Bold/Italic/Underline/Strike/Align/Case (199 lines). |
| 6 | `features/editor/panels/components/spacing-section.tsx` | "Spacing" collapsible: Letter/Word/Line-H ranges (49 lines). |
| 7 | `features/editor/panels/components/layout-section.tsx` | "Layout" collapsible: caption word layout (171 lines). |
| 8 | `features/editor/panels/components/appearance-section.tsx` | "Styling" collapsible: colors/effects/opacity (629 lines). |

Supporting files consulted: `features/editor/engine/engine-provider.tsx`, `features/editor/engine/engine-core/reducer.ts`, `features/editor/player/styles/part_01.ts`, `features/editor/panels/utils/caption-text.ts`, `components/ui/section-renderer.tsx`, `features/editor/panels/subtitle-edit-panel.tsx`, `features/editor/player/native-preview.ts`, `features/editor/scene/native-preview-surface.tsx`.

> Pixel expansion key used throughout (Tailwind JIT): `px-1`=4px, `px-1.5`=6px, `px-2`=8px, `px-3`=12px, `px-4`=16px, `py-0.5`=2px, `py-1`=4px, `py-1.5`=6px, `p-2`=8px, `p-4`=16px, `gap-1`=4px, `gap-1.5`=6px, `gap-2`=8px, `w-2/h-2`=8px, `w-2.5/h-2.5`=10px, `w-3/h-3`=12px, `w-3.5/h-3.5`=14px, `w-4/h-4`=16px, `h-5`=20px, `h-6`=24px, `h-7/w-7`=28px, `h-8`=32px, `w-12`=48px, `w-28`=112px, `w-32`=128px, `w-44`=176px, `w-60`=240px, `w-64`=256px, `h-0.5`=2px, `rounded-[5px]`=5px, `rounded-md`=6px, `rounded-sm`=2px, `leading-4`=16px, `text-[8px]`=8px, `text-[9px]`=9px, `text-[10px]`=10px, `text-[11px]`=11px, `max-w-[80px]`=80px, `w-[52px]`=52px, `w-[64px]`=64px, `w-[72px]`=72px, `w-[280px]`=280px, `w-[266px]`=266px, `min-h-[84px]`=84px, `min-h-[180px]`=180px, `max-h-[320px]`=320px, `max-h-72`=288px, `z-[300]`=z-index 300, `-rotate-90` = -90°.

---

## 1. `text-properties-panel.tsx` — the Text panel container

### 1.1 Imports (verbatim component names)
`Clock` (lucide-react); `updateTransform`, `setTextBehindRotoscopeSubject` (engine/commands); `useEngineDispatch`, `useEngineSelector` (engine/engine-provider); selectors `selectActiveClip`, `selectSelection`, `selectActiveRotoscopeSubject`, `selectSendTextBehindRotoscopeSubject`; `engineStore`; `loadFonts`; `mergeEffects`; `Switch`; `Tooltip`, `TooltipContent`, `TooltipProvider`, `TooltipTrigger`; `AlertTriangle`, `Scissors` (lucide); sections `AnimationsSection`, `BackgroundSection`, `ColorsSection`, `EffectsSection`, `FormatSection`, `PresetsSection`, `TextSection`, `TransformSection`.

**Dead imports / dead locals (verbatim):** `setTextBehindRotoscopeSubject`, `Switch`, `Tooltip*` (all four), `AlertTriangle`, `Scissors` are imported but **never used in any JSX**. Locals `rotoscopeSubject` (line 33) and `sendBehind` (line 34) are computed from selectors but **never referenced**. **There is no "Send behind rotoscope subject" toggle rendered in this panel.**

### 1.2 State / selector reads (exact)
- `clip = useEngineSelector(selectActiveClip)`
- `selection = useEngineSelector(selectSelection)`
- `allClips = useEngineSelector((p: any) => p.clips || {})`
- `activeClip = clip ?? (selection.length > 0 ? allClips[selection[0]] ?? null : null)` — for multi-selection the **first selected clip** is the display model.
- `clipId = activeClip?.id ?? null`
- `selectedClipIds = selection.length > 0 ? selection : (clipId ? [clipId] : [])`
- `engineDispatch = useEngineDispatch()`

`useEffect` (deps `[activeClip?.id]`): if `activeClip?.details?.fontUrl && activeClip?.details?.fontFamily` → `loadFonts([{ family: activeClip.details.fontFamily, url: activeClip.details.fontUrl }])`.

### 1.3 Dispatch functions / EditorCommands (exact)
`dispatchEdit(property: string | Record<string,unknown>, value?: any)`:
- if `selectedClipIds.length === 0` → return (no-op).
- If `property` is a non-null object → treat as atomic patch: for each id dispatch `{ type: "UPDATE_CLIP", payload: { clipId: id, details: patch } }`, then return.
- `safeValue`: if `typeof value === "number"` → `Number.isFinite(value) ? value : 0`.
- For each id:
  - if `property === "effects"` and `safeValue` is object → read `currentEffects = engineStore.getState().clips[id]?.details?.effects ?? {}`; dispatch `{ type: "UPDATE_CLIP", payload: { clipId: id, details: { effects: mergeEffects(currentEffects, safeValue) } } }`. (Wholesale effects replacement is deliberately avoided to preserve shadow/glow/stroke/outline.)
  - else dispatch `{ type: "UPDATE_CLIP", payload: { clipId: id, details: { [property]: safeValue } } }`.

`handleTransform(property: string, value: number)`: for each selected id dispatch `updateTransform(id, { [property]: value })` → editor command `{ type: "UPDATE_CLIP", payload: { clipId, transform: patch } }`.

### 1.4 JSX — default / nothing selected (verbatim)
```tsx
<div className="flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center">
  <Clock className="w-4 h-4 opacity-40" />
  <p>Select a text or caption clip</p>
</div>
```
- Root: flex column, items center, justify center, `h-full`=100%, muted-foreground, 9px, `gap-1`=4px, `px-2`=8px, centered text.
- Icon: `Clock` 16×16 (`w-4 h-4`), opacity 0.4.
- String: **"Select a text or caption clip"**. No sections render at all.

### 1.5 JSX — caption clip branch (`activeClip.type === "caption"`), verbatim
```tsx
<div className="flex flex-col h-full min-h-0">
  <div className="flex items-center justify-between px-1.5 py-1.5 border-b border-border/35 shrink-0">
    <span className="text-[10px] font-medium truncate max-w-[80px]" title={activeClip.name ?? "Subtitle"}>
      {activeClip.name ?? "Subtitle"}
    </span>
    <span className="text-[8px] text-muted-foreground shrink-0">{activeClip.type?.toUpperCase()}</span>
  </div>
  <div className="flex-1 flex flex-col items-center justify-center text-muted-foreground text-[9px] gap-1 px-2 text-center">
    <p>Subtitle / caption layers are edited in the Subtitle tab.</p>
  </div>
</div>
```
- Header: flex row justify-between, `px-1.5`=6px, `py-1.5`=6px, bottom border 1px `border-border/35`, `shrink-0`.
- Name span: 10px, medium, truncate, `max-w-[80px]`=80px, `title` attr = `activeClip.name ?? "Subtitle"`, display = same.
- Type span: 8px, muted, uppercase → e.g. **"CAPTION"**.
- Body: flex-1, centered, muted, 9px, `gap-1`=4px, `px-2`=8px.
- String: **"Subtitle / caption layers are edited in the Subtitle tab."**
- No icon in this branch. No sections render.

### 1.6 JSX — normal text clip branch (verbatim structure)
```tsx
<div className="flex flex-col h-full overflow-hidden text-foreground text-[10px] gap-[2px] leading-[12px] px-[4px]">
  <div className="flex items-center justify-between px-1.5 py-1.5 border-b border-border/35 shrink-0">
    <span className="text-[10px] font-medium truncate max-w-[80px]"
      title={selectedClipIds.length > 1 ? `${selectedClipIds.length} clips` : (activeClip.name ?? "Text")}>
      {selectedClipIds.length > 1 ? `${selectedClipIds.length} clips` : (activeClip.name ?? "Text")}
    </span>
    <span className="text-[8px] text-muted-foreground shrink-0">{activeClip.type?.toUpperCase()}</span>
  </div>
  <div className="flex-1 overflow-y-auto overflow-x-hidden no-scrollbar">
    <TextSection clipId={clipId} details={details} onPropertyChange={dispatchEdit} />
    <PresetsSection clipId={clipId} clip={activeClip} details={details} onPropertyChange={dispatchEdit} />
    <FormatSection details={details} onPropertyChange={dispatchEdit} />
    <ColorsSection details={details} onPropertyChange={dispatchEdit} />
    <EffectsSection details={details} onPropertyChange={dispatchEdit} />
    <BackgroundSection details={details} onPropertyChange={dispatchEdit} />
    <TransformSection clipId={clipId} clip={activeClip} onTransformChange={handleTransform} onPropertyChange={dispatchEdit} />
    <AnimationsSection clipId={clipId} clip={activeClip} />
  </div>
</div>
```
- Root: flex column, `h-full`=100%, overflow hidden, foreground, 10px, `gap-[2px]`=2px, `leading-[12px]`=12px, `px-[4px]`=4px.
- Header: same as 1.5 but title/display = `` `${selectedClipIds.length} clips` `` when multi-selected (e.g. **"3 clips"**), else `activeClip.name ?? "Text"` (default name fallback **"Text"**); type span uppercase (e.g. **"TEXT"**).
- Scroll area: flex-1, `overflow-y-auto`, `overflow-x-hidden`, `no-scrollbar`.
- **Section order (exact, 8 sections):** TextSection → PresetsSection → FormatSection → ColorsSection → EffectsSection → BackgroundSection → TransformSection → AnimationsSection.
- All writes funnel through `dispatchEdit` (→ `UPDATE_CLIP details`); TransformSection additionally gets `handleTransform` (→ `UPDATE_CLIP transform`). AnimationsSection gets no change callback.
- `details = (activeClip.details ?? {}) as Record<string, any>`.

---

## 2. `text-section.tsx` — "Edit" collapsible

### 2.1 Preset data (verbatim, exact values)

`TYPOGRAPHY_PRESETS: QuickStyle[]` — 6 entries. Comment: "Typography presets — weight/transform/color only. Never touch decorations."
| label / chip | preview (React.CSSProperties) | isActive(d) | apply(_d, cb) |
|---|---|---|---|
| **Title** | `fontWeight:700, letterSpacing:"0.06em", textTransform:"uppercase"` | `String(d.fontWeight)==="700" && d.textTransform==="uppercase" && d.color==="#ffffff"` | cb color `#ffffff`, fontWeight `700`, textTransform `uppercase` |
| **Heading** | `fontWeight:700` | `String(d.fontWeight)==="700" && (d.textTransform??"none")==="none" && d.color==="#ffffff"` | cb color `#ffffff`, fontWeight `700`, textTransform `none` |
| **Subtitle** | `fontWeight:500, color:"#aaaaaa"` | `String(d.fontWeight)==="500" && d.color==="#aaaaaa"` | cb color `#aaaaaa`, fontWeight `500`, textTransform `none` |
| **Body** | `fontWeight:400` | `String(d.fontWeight??"400")==="400" && d.color==="#ffffff" && (d.textTransform??"none")==="none"` | cb color `#ffffff`, fontWeight `400`, textTransform `none` |
| **Impact** | `fontWeight:900, textTransform:"uppercase"` | `String(d.fontWeight)==="900" && d.textTransform==="uppercase"` | cb color `#ffffff`, fontWeight `900`, textTransform `uppercase` |
| **Elegant** | `fontWeight:300, color:"#d4af37", fontStyle:"italic"` | `String(d.fontWeight)==="300" && d.color==="#d4af37"` | cb color `#d4af37`, fontWeight `300`, fontStyle `normal`, textTransform `none` |

`DECORATIVE_TREATMENTS: QuickStyle[]` — 5 entries. Comment: "Decorative treatments — strokes, boxes, transforms only."
| label / chip | preview | isActive(d) | apply(d, cb) |
|---|---|---|---|
| **Bold White** | `fontWeight:700` | `["700","800","900","bold"].includes(String(d.fontWeight)) && d.color==="#ffffff"` | cb color `#ffffff`, fontWeight `700`, textTransform `none` |
| **Uppercase** | `fontWeight:700, textTransform:"uppercase"` | `d.textTransform==="uppercase" && ["700","800","900","bold"].includes(String(d.fontWeight))` | cb fontWeight `700`, textTransform `uppercase` |
| **Glow Border** | `color:"#00ffff", borderWidth:1, borderColor:"#00ffff"` | `d.effects?.stroke?.enabled===true && d.effects?.stroke?.layers?.[0]?.color==="#00ffff"` | cb color `#00ffff`, fontWeight `d.fontWeight??"400"`, `effects` = `{ stroke:{enabled:true,layers:[{color:"#00ffff",width:2,opacity:1}]}, shadow:{enabled:false,layers:[]}, glow:{enabled:false,layers:[]}, outline:{enabled:false,layers:[]} }` |
| **Yellow Highlight** | `backgroundColor:"#ffde00", color:"#000000", fontWeight:700` | `d.boxBackgroundEnabled===true && d.boxColor==="#ffde00"` | cb color `#000000`, fontWeight `700`, boxBackgroundEnabled `true`, boxColor `#ffde00`, boxOpacity `1`, boxStyle `solid`, boxRadius = number?d.boxRadius:8, boxRadiusLinked `true`, effects all disabled (same shape as Glow Border), backgroundColor `"transparent"` |
| **Red Border** | `borderWidth:2, borderColor:"#ff3333"` | `d.effects?.stroke?.enabled===true && d.effects?.stroke?.layers?.[0]?.color==="#ff3333"` | cb color `#ffffff`, effects = `{ stroke:{enabled:true,layers:[{color:"#ff3333",width:4,opacity:1}]}, shadow/glow/outline disabled }` |

### 2.2 Component state & derived defaults (exact)
- `isOpen = useState(true)` → **"Edit" section is OPEN by default**.
- `fontPickerOpen = useState(false)`, `editorExpanded = useState(false)` (textarea 84px until expanded).
- `useFontLibrary()` → `favorites`, `recentlyUsed`, `activeCategory`, `searchQuery`, `toggleFavorite`, `addToRecentlyUsed`, `setActiveCategory`, `setSearchQuery`, `isFavorite`.
- `fontFamily = details.fontFamily || "Inter Variable"`; `fontSize = details.fontSize || 120`; `text = details.text ?? "Heading and some body"`; `fontWeight = String(details.fontWeight || "400")`; `fontStyle = details.fontStyle || "normal"`.
- `filteredFonts`: excludes `font.source === "unavailable"`; matches `activeCategory` (`"all"` | `"favorites"` via favorites.includes | `"recent"` via recentlyUsed.includes | `font.category === activeCategory`) AND case-insensitive `font.name.includes(searchQuery)`.
- `activeFontDef` (useMemo): find by lowercase name or id, else fallback id `"inter"`, else `FONT_DEFINITIONS[0]`. Comment: "user wants up to 17 entries (9 weights x {regular, italic})".
- `weightLabel(w)` mapping: regular/normal→"Regular", medium→"Medium", semibold→"Semibold", extrabold→"Extrabold", black→"Black", thin→"Thin", extralight/extra-light→"Extra Light", light→"Light", bold→"Bold"; numeric `n`: ≤100 Thin, ≤200 Extra Light, ≤300 Light, ≤400 Regular, ≤500 Medium, ≤600 Semibold, ≤700 Bold, ≤800 Extrabold, else Black.
- `currentFaceLabel` = `weightLabel(fontWeight)` + `" Italic"` if `fontStyle === "italic"`.

### 2.3 JSX — root + collapsible header (verbatim)
```tsx
<div className="border-b border-border/30">
  <button type="button" onClick={() => setIsOpen(!isOpen)}
    className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer">
    {isOpen ? <ChevronDown className="w-2 h-2 shrink-0" /> : <ChevronRight className="w-2 h-2 shrink-0" />}
    <span className="truncate">Edit</span>
  </button>
{isOpen && (
  <div className="pb-1 px-1.5">
```
- Root: `border-b border-border/30` (1px bottom border, 30% opacity).
- Header button: flex, `gap-1`=4px, w-full, `px-1.5`=6px, `py-1`=4px, 10px, medium, muted-foreground, hover:text-white, transition-colors, cursor-pointer.
- Chevron icons `ChevronDown`/`ChevronRight` 8×8 (`w-2 h-2`), `shrink-0`. Label **"Edit"**.
- Body: `pb-1 px-1.5` = 4px bottom, 6px horizontal.

### 2.4 JSX — Text Box block (verbatim)
```tsx
{beforeContent}
<div className="flex flex-col gap-1.5 py-1 hover:bg-white/5 rounded group">
  <div className="flex items-center justify-between gap-1">
    <span className="text-[10px] text-muted-foreground truncate">Text Box</span>
    <div className="flex items-center gap-2">
      <span className="text-[8px] tabular-nums text-muted-foreground/50">{String(text).length} characters</span>
      <button type="button" onClick={() => setEditorExpanded((v) => !v)} aria-pressed={editorExpanded}
        title={editorExpanded ? "Collapse editor" : "Expand editor"}
        className="flex h-4 w-4 items-center justify-center rounded text-muted-foreground/50 transition-colors hover:text-foreground">
        {editorExpanded ? <ChevronDown className="h-3 w-3" /> : <ChevronRight className="h-3 w-3 -rotate-90" />}
      </button>
    </div>
  </div>
  <Textarea value={text} onChange={(e) => {
      const newText = e.target.value;
      const prevWords = (details.words as {word:string;start:number;end:number}[] | undefined) ?? [];
      const { words, lineBreaks } = retokenizeCaptionText(newText, prevWords);
      onPropertyChange("text", newText);
      onPropertyChange("words", words);
      onPropertyChange("lineBreaks", lineBreaks);
    }}
    className={cn("resize-none border border-white/[0.06] bg-[#1C1C21] px-2 py-1.5 text-[11px] leading-4 transition-colors focus-visible:border-[rgba(167,139,250,0.5)] focus-visible:ring-0",
      editorExpanded ? "min-h-[180px]" : "min-h-[84px]")}
    placeholder="Enter text" />
</div>
```
- `beforeContent` slot: rendered only when passed (subtitle panel injects the Caption Preview; default undefined in Text panel).
- Row: flex column, `gap-1.5`=6px, `py-1`=4px, hover `bg-white/5` (5% white), rounded, `group`.
- Label string **"Text Box"** (10px muted, truncate).
- Character counter string: `` `${String(text).length} characters` `` e.g. **"22 characters"** (8px tabular-nums, muted/50).
- Expand button: 16×16 (`h-4 w-4`), rounded, muted/50, hover:text-foreground; `aria-pressed={editorExpanded}`; `title` = **"Collapse editor"** when expanded else **"Expand editor"**; icon `ChevronDown` 12px when expanded, `ChevronRight` 12px with `-rotate-90` (-90°) when collapsed.
- Textarea: 11px, `leading-4`=16px, `px-2`=8px, `py-1.5`=6px, bg `#1C1C21`, 1px border `rgba(255,255,255,0.06)`, focus border `rgba(167,139,250,0.5)` / no ring, resize-none; min-height **84px** collapsed / **180px** expanded; placeholder **"Enter text"**.
- Textarea onChange dispatches **three** property writes: `text`, `words`, `lineBreaks` (via `retokenizeCaptionText`).

### 2.5 JSX — Font family row (verbatim structure)
- Row classes: `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group` — gap 4px, py 2px.
- Label span: `text-[10px] text-muted-foreground w-12 flex-none truncate` (10px, 48px) = **"Font"**.
- Trigger: `<Popover open={fontPickerOpen} onOpenChange={setFontPickerOpen}>`; `<PopoverTrigger asChild>` → `<Button variant="secondary" className="flex h-7 w-full items-center justify-between rounded-md border border-white/[0.06] bg-[#202027] px-2 text-[11px] text-white/85 transition-colors hover:border-white/[0.14]">` — 28px tall, 8px px, 11px, bg `#202027`, radius 6px, border 1px rgba(255,255,255,.06), hover border rgba(255,255,255,.14). Contents: `<span className="truncate">{currentFontName}</span>` (default **"Inter Variable"**) + `<ChevronDown className="w-2 h-2 text-muted-foreground" />` (8px).
- `PopoverContent className="z-[300] w-64 p-0" side="bottom" align="start"` — 256px wide, z 300.
  - Search area: `p-2 border-b border-border/30` (8px). Wrapper `relative`. `<Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3 text-muted-foreground" />` — icon 12px, left 8px, vertically centered. `<Input placeholder="Search fonts..." value={searchQuery} onChange={(e)=>setSearchQuery(e.target.value)} className="h-6 text-[10px] pl-6" />` — 24px tall, 10px, `pl-6`=24px, placeholder **"Search fonts..."**.
  - Category tabs: `flex gap-1 mt-2 overflow-x-auto no-scrollbar`; one per `FONT_CATEGORIES`: `<Button key={cat.id} variant={activeCategory===cat.id ? "secondary" : "ghost"} size="sm" className="h-5 px-2 text-[9px] flex-none" onClick={()=>setActiveCategory(cat.id)}>{cat.name}</Button>` — 20px tall, 8px px, 9px text; active = secondary, inactive = ghost.
  - Font list: `max-h-[320px] overflow-y-auto` (320px). Each font row: `flex items-center gap-2 px-2 py-1 hover:bg-zinc-800/50 cursor-pointer` (gap 8px, px 8px, py 4px); `onClick` = `async () => { if (font.url) await loadFonts([{family:font.name,url:font.url}]); onPropertyChange("fontFamily", font.name); if (font.url) onPropertyChange("fontUrl", font.url); addToRecentlyUsed(font.id); setFontPickerOpen(false); }`.
    - Preview swatch: `w-[72px] h-8 rounded flex items-center justify-center text-[10px] font-bold text-white bg-zinc-700 overflow-hidden flex-none` (72×32px, 10px bold) with `title={font.name}`, `style={{fontFamily:font.name}}`, text **"AaBbCcDd"**.
    - Name span `text-[11px] truncate` `style={{fontFamily:font.name}}` = `{font.name}`.
    - Category span `text-[8px] text-muted-foreground truncate` = `{font.category}`.
    - Star button: `onClick={(e)=>{e.stopPropagation(); toggleFavorite(font.id);}}` `className="text-muted-foreground/60 transition-colors hover:text-white"` `aria-pressed={isFavorite(font.id)}` `aria-label={isFavorite(font.id) ? "Remove from favorites" : "Add to favorites"}`; `<Star className={cn("h-3.5 w-3.5", isFavorite(font.id) && "fill-[#A78BFA] text-[#A78BFA]")} strokeWidth={1.8} />` — 14px, strokeWidth 1.8, filled `#A78BFA` when favorite. **No size prop; size is via class h-3.5 w-3.5.**

### 2.6 JSX — Weight row
- Same row/label classes; label **"Weight"** (48px).
- Uncontrolled `<Popover>`; trigger Button identical to 2.5 (28px, bg `#202027`, 11px); contents `<span className="truncate">{fontWeight}</span>` (e.g. **"400"**) + ChevronDown 8px.
- `PopoverContent className="z-[300] w-28 p-0" side="bottom" align="start"` (112px).
- 9 options literal array `["100","200","300","400","500","600","700","800","900"]`; each `<div key={weight} onClick={()=>onPropertyChange("fontWeight", weight)} className="flex h-6 cursor-pointer items-center px-2 text-[10px] text-zinc-200 hover:bg-zinc-800/50" style={{fontWeight:weight}}>{weight}</div>` — 24px tall, 8px px, 10px, hover bg zinc-800/50.

### 2.7 JSX — Face row
- Label **"Face"** (48px); trigger shows `<span className="truncate">{currentFaceLabel}</span>` (e.g. **"Bold Italic"**) + ChevronDown 8px, same Button classes.
- `PopoverContent className="z-[300] w-44 p-0 max-h-72 overflow-y-auto" side="bottom" align="start"` (176px wide, max 288px tall).
- Options: `(activeFontDef?.weights ?? ["400"]).flatMap((w) => ...)`:
  - Regular entry: key `base` (= `weightLabel(w)`), `onClick` → `onPropertyChange("fontWeight", w)` + `onPropertyChange("fontStyle","normal")`; class `"flex h-6 cursor-pointer items-center px-2 text-[10px] text-zinc-200 hover:bg-zinc-800/50 justify-between " + (String(fontWeight)===w && fontStyle==="normal" ? "bg-emerald-500/15 text-emerald-300" : "")`; `style={{fontWeight:w}}`; content `<span>{base}</span>`; when active `<Check className="h-2.5 w-2.5 text-emerald-300" strokeWidth={2.2} aria-hidden />` (10px, strokeWidth 2.2).
  - Italic entry (only if `activeFontDef?.italic`): key `base + " Italic"`, adds `italic` class and `fontStyle:"italic"`, onClick → fontWeight w + fontStyle `"italic"`, label `{base + " Italic"}`, Check icon same.
  - If no italic support, returns `[regularEntry]` only.

### 2.8 JSX — Size row + slider
- Label **"Size"** (48px).
- Content `flex-1 min-w-0 flex items-center gap-1` (4px gap).
  - Minus `<Button variant="ghost" className="h-7 w-7 p-0 hover:bg-white/[0.06]" onClick={()=>onPropertyChange("fontSize", Math.max(1, Number(fontSize)-1))}><Minus className="h-3 w-3" /></Button>` — 28×28, icon 12px.
  - `<NumericField className="w-[64px] flex-none justify-end" value={Number(fontSize)||120} onChange={(v)=>onPropertyChange("fontSize", Math.round(v))} min={1} max={1000} step={1} unit="px" ariaLabel="Font size" />` — 64px wide.
  - Plus `<Button variant="ghost" className="h-7 w-7 p-0 hover:bg-white/[0.06]" onClick={()=>onPropertyChange("fontSize", Number(fontSize)+1)}><Plus className="h-3 w-3" /></Button>` — 28×28, icon 12px (no upper clamp in the button).
- Slider row: `<div className="flex items-center gap-1 py-0.5">` + empty 48px label spacer + `<Slider min={8} max={200} step={1} value={[fontSize]} onValueChange={([v])=>onPropertyChange("fontSize", v)} className="flex-1 h-0.5" />` — **min 8, max 200, step 1**, value from `fontSize` (default 120), track height 2px.
  - Note: NumericField range (1–1000) differs from slider range (8–200).

### 2.9 JSX — Presets & Treatments (rendered only when `showQuickStyles` is true; default true; subtitle panel passes `false`)
- Presets row: `flex items-start gap-1 py-0.5`; label span `w-12 flex-none pt-1 text-[10px] text-muted-foreground truncate` (48px, pt 4px) = **"Presets"**; grid `flex-1 min-w-0 grid grid-cols-3 gap-1` (3 columns, 4px gap), 6 buttons.
- Treatments row: label **"Treatments"**; container `flex-1 min-w-0 flex flex-wrap gap-1`; 5 buttons.
- Both button classes: `"h-7 rounded-[5px] border px-1.5 text-[10px] font-medium transition-colors"` (presets px 6px) or `"h-7 rounded-[5px] border px-2 text-[10px] font-medium transition-colors"` (treatments px 8px), plus:
  - active → `"border-[rgba(167,139,250,0.55)] bg-[rgba(167,139,250,0.14)] text-white"`
  - inactive → `"border-white/[0.06] bg-white/[0.03] text-white/65 hover:border-white/[0.12] hover:bg-white/[0.05] hover:text-white"`
  - 28px tall, 5px radius; `aria-pressed={active}`; `style={preset.preview}` / `style={treatment.preview}`; `onClick={() => preset.apply(details, onPropertyChange)}` / `treatment.apply(...)`; label = `preset.chip` / `treatment.chip`.

### 2.10 Icons in text-section.tsx (all exact)
`ChevronDown` (w-2 h-2 header 8px; h-3 w-3 expand 12px), `ChevronRight` (w-2 h-2 8px; h-3 w-3 -rotate-90), `Search` (w-3 h-3 12px), `Star` (h-3.5 w-3.5 14px, strokeWidth 1.8), `Minus` (h-3 w-3 12px), `Plus` (h-3 w-3 12px), `Check` (h-2.5 w-2.5 10px, strokeWidth 2.2). Imported list also includes `Check`, `Star`, `Search`, `Minus`, `Plus`, `ChevronDown`, `ChevronRight` (all used).

---

## 3. `menu-item/texts.tsx` — "Add text" insertion

### 3.1 Rendered JSX (verbatim)
```tsx
<div className="flex flex-1 flex-col">
  <div className="flex flex-col gap-2 p-4">
    <Draggable
      data={TEXT_ADD_PAYLOAD}
      renderCustomPreview={<Button variant="secondary" className="w-60">Add text</Button>}
      shouldDisplayPreview={!isDraggingOverTimeline}
    >
      <div onClick={handleAddText} className={cn(buttonVariants({ variant: "default" }), "cursor-pointer")}>
        Add text
      </div>
    </Draggable>
  </div>
</div>
```
- Root: `flex flex-1 flex-col`; inner `flex flex-col gap-2 p-4` → gap 8px, padding 16px.
- Drag preview (shown when **not** dragging over timeline): `<Button variant="secondary" className="w-60">` → width 240px, label **"Add text"**.
- Click target: default `buttonVariants({variant:"default"})` + `cursor-pointer`, label **"Add text"**, `onClick={handleAddText}`.
- No Lucide icons, no sliders, no inputs in this file.

### 3.2 Handlers (exact)
- `handleAddText` → `void insertClipToEngine({ type:"text", name:"Text", display:{from:0,to:5000}, trim:{from:0,to:5000}, details:{ ...TEXT_ADD_PAYLOAD.details, text:"Heading and some body" } })`.
- `handleAddAudio` and `handleAddImage` are **defined but not rendered** (no JSX). Audio: type audio, name "Music", 0–10000ms, src `https://cdn.designcombo.dev/preset76.mp3`, volume 100. Image: type image, name "Shape", 0–5000ms, src `https://cdn.designcombo.dev/rect-gray.png`, width 200, height 200.

### 3.3 `insertClipToEngine` (exact logic)
- `trackGroup`: audio→"audio"; text|caption→"text"; else "video".
- For `clipType === "text"`: reads `selectActiveRotoscopeSubject(state)` and `selectSendTextBehindRotoscopeSubject(state)`. If a subject exists AND toggle on → `selectRotoscopeSourceTrack(state)` + `selectTrackAboveRotoscopeSubject(state)`; if sourceTrack exists → `await dispatchEditorCommand(insertTrackAbove(sourceTrack.id))`, re-read state, order tracks, find source index, pick track at `srcIdx - 1` if it exists and isn't the upperText track. **This is where the "send text behind rotoscoped subject" behavior lives — in insertion, not the panel.**
- Else: `selectTracksByGroup(trackGroup)(state)` first track; if none → `createTrack("text"|"audio"|"video", {order:0})` + `await dispatchEditorCommand(addTrack(track))`.
- Timing: `playheadTime = state.ui?.playheadTime ?? 0`; `startMs = playheadTime`; `dur = (display.to - display.from) || 5000`; `clipId = nanoid()`.
- Centering: `canvasSize = selectCanvasSize(state)`; `textWidth = details.width || 600`; `textHeight = details.fontSize || 120`; for text/caption `posX = (canvasSize.width - textWidth)/2`, `posY = (canvasSize.height - textHeight)/2` (else 0,0).
- Clip object: `{ id, trackId: track.id, appliedEffects:[], effectIds:[], keyframeIds:[], transform:{ x:posX, y:posY, scaleX:1, scaleY:1, rotate:0, opacity:1, flipX:false, flipY:false, anchorX:0.5, anchorY:0.5 }, ...clipPartial, display:{ from:startMs, to:startMs+dur } }`.
- Final: `await dispatchEditorCommands([addClip(clip, track.id), selectClip(clipId)])`.

---

## 4. `features/editor/utils/text.ts` — pure utilities (no JSX, no event handlers)

Types:
- `BaseProps = { family:string; fontSize:string; lineHeight:string; text:string; fontWeight:string; letterSpacing:string; textShadow:string; webkitTextStroke:string; id?:string; textTransform:string }`
- `TextHeightProps = BaseProps & { width:string }`

Functions (verbatim behavior):
1. `htmlToPlainText(html:string):string` — `document.createElement("div")`, sets innerHTML; iterates childNodes: `<BR>` → push `""`; `<DIV>`/`<P>` → push `el.textContent?.replace(/\u00A0/g,"") || ""`; TEXT_NODE → push `child.textContent || ""`; joins with `"\n"`.
2. `sanitizeHtmlRemoveHeights(html:string):string` — `new DOMParser().parseFromString(html,"text/html")`; recursively `element.style.removeProperty("height")` on every element under `doc.body`; returns `doc.body.innerHTML`.
3. `calculateTextHeight(props:TextHeightProps)` — creates div; `cleanText = sanitizeHtmlRemoveHeights(text)`; `div.innerHTML = cleanText || "a"`; styles: `whiteSpace:"normal"`, `overflowWrap:"break-word"`, `wordSpacing:"normal"`, `wordBreak:"normal"`, `width`, `fontSize`, `fontFamily`, `lineHeight`, `fontWeight`, `letterSpacing`, `top:"100"`, `left:"100"` (verbatim, no unit), `webkitTextStroke`, `textShadow`, `textTransform`, `backgroundColor:"red"`, `minWidth:\`${1}ch\``; appends to body, reads `div.clientHeight`, removes div, returns height.
4. `calculateCaptionHeight(props:TextHeightProps)` — same idea but `visibility:"hidden"`, no wordSpacing, `height:"fit-content"`, `position:"absolute"`, `top/left:"100"`, no backgroundColor, `minWidth:1ch`; returns `clientHeight`.
5. `calculateMinWidth(props: Omit<TextHeightProps,"width">)` — `visibility:"hidden"`, `whiteSpace:"pre-wrap"`, `overflowWrap:"break-word"`, `height:"fit-content"`, `position:"absolute"`, `top/left:"100"`, `width:"0px"`, `minWidth:1ch`; sets `div.innerText = "aaa"; div.textContent = "aaa";` returns `clientWidth`.

These are DOM measurement helpers (legacy-style); they do not render JSX and are not directly imported by the 8 target panel files (text-section imports `retokenizeCaptionText` from a different module, `utils/caption-text.ts`).

---

## 5. `format-section.tsx` — "Format" collapsible

### 5.1 Container (verbatim)
`<SectionShell title="Format" defaultOpen>` — **OPEN by default**. `SectionShell` (from `components/ui/section-renderer.tsx`) renders header `<div className="border-b border-border/30">` (1px bottom border), button `<button type="button" onClick={toggle} aria-expanded={isOpen} className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer">` with chevron `ChevronDown`/`ChevronRight` `w-2 h-2` (8px) and `<span className="truncate">{title}</span>` = **"Format"**; body wrapper default `bodyClassName="pb-1 px-1.5"` (4px bottom, 6px horizontal).

### 5.2 Derived defaults (exact)
`fontWeight = String(details.fontWeight || "400")`; `fontStyle = details.fontStyle || "normal"`; `textDecoration = details.textDecoration || "none"`; `textAlign = details.textAlign || "center"`; `lineHeight = details.lineHeight || "normal"`; `letterSpacing = String(details.letterSpacing ?? "0").replace(/px$/,"")`; `wordSpacing = String(details.wordSpacing ?? "0").replace(/px$/,"")`; `textTransform = details.textTransform || "none"`; `decorationValues = textDecoration.split(" ").filter(Boolean)`.
Note: `letterSpacing`/`wordSpacing`/`lineHeight` are read here but **no controls render them in this file** — they're consumed by SpacingSection.

### 5.3 Rows (all verbatim)
Common row: `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group` (gap 4px, py 2px, hover 5% white). Label span: `text-[10px] text-muted-foreground w-12 flex-none truncate` (10px, 48px). Content: `flex-1 min-w-0`.

**Style row** — label **"Style"**:
```tsx
<ToggleGroup type="multiple"
  value={[ fontWeight === "700" || fontWeight === "bold" ? "bold" : "", fontStyle === "italic" ? "italic" : "" ].filter(Boolean)}
  onValueChange={(v)=>{ onPropertyChange("fontWeight", v.includes("bold") ? "700" : "400"); onPropertyChange("fontStyle", v.includes("italic") ? "italic" : "normal"); }}
  className="grid grid-cols-2 gap-1">
  <ToggleGroupItem value="bold" className="h-6 px-2" title="Bold"><Bold className="w-3 h-3" /></ToggleGroupItem>
  <ToggleGroupItem value="italic" className="h-6 px-2" title="Italic"><Italic className="w-3 h-3" /></ToggleGroupItem>
</ToggleGroup>
```
- `ToggleGroup` = `StudioSegmentedControl`, `ToggleGroupItem` = `StudioSegmentedItem` (from `@/components/ui/studio`). Items 24px tall (`h-6`), 8px px (`px-2`), 2-column grid, 4px gap. Icons 12px.

**Decor row** — label **"Decor"**:
```tsx
<ToggleGroup type="multiple"
  value={decorationValues.filter((v:string)=>v==="underline" || v==="line-through")}
  onValueChange={(v)=>onPropertyChange("textDecoration", v.join(" ") || "none")}
  className="grid grid-cols-2 gap-1">
  <ToggleGroupItem value="underline" className="h-6 px-2" title="Underline"><Underline className="w-3 h-3" /></ToggleGroupItem>
  <ToggleGroupItem value="line-through" className="h-6 px-2" title="Strike"><Strikethrough className="w-3 h-3" /></ToggleGroupItem>
</ToggleGroup>
```
- Icons 12px; writes `"underline line-through"` combos or `"none"`.

**Align row** — label **"Align"**:
```tsx
<ToggleGroup type="single" value={textAlign}
  onValueChange={(v)=> v && onPropertyChange("textAlign", v)} className="grid grid-cols-3">
  <ToggleGroupItem value="left" className="h-6 px-2" title="Align left"><AlignLeft className="w-3 h-3" /></ToggleGroupItem>
  <ToggleGroupItem value="center" className="h-6 px-2" title="Align center"><AlignCenter className="w-3 h-3" /></ToggleGroupItem>
  <ToggleGroupItem value="right" className="h-6 px-2" title="Align right"><AlignRight className="w-3 h-3" /></ToggleGroupItem>
</ToggleGroup>
```
- 3-column grid (no gap), default value `"center"`. Icons 12px.

**Case row** — label **"Case"**:
```tsx
<Popover>
  <PopoverTrigger asChild>
    <Button variant="secondary" className="flex h-7 w-full items-center justify-between rounded-md border border-white/[0.06] bg-[#202027] px-2 text-[11px] text-white/85 transition-colors hover:border-white/[0.14]">
      <span className="truncate">{textTransform === "none" ? "As Typed" : textTransform}</span>
      <ChevronDown className="w-2 h-2 text-muted-foreground" />
    </Button>
  </PopoverTrigger>
  <PopoverContent className="z-[300] w-32 p-0" side="bottom" align="start">
    {["none","uppercase","lowercase","capitalize"].map((option)=>(
      <div key={option} onClick={()=>onPropertyChange("textTransform", option)}
        className="flex h-6 cursor-pointer items-center px-2 text-[10px] text-zinc-200 hover:bg-zinc-800/50">
        {option === "none" ? "As Typed" : option}
      </div>
    ))}
  </PopoverContent>
</Popover>
```
- Trigger 28px, bg `#202027`, 11px; display **"As Typed"** when none, else the raw value (`uppercase`/`lowercase`/`capitalize`); ChevronDown 8px.
- Popover 128px (`w-32`), z 300; 4 options, each 24px tall, 8px px, 10px; visible labels **"As Typed"** / **"uppercase"** / **"lowercase"** / **"capitalize"**.

### 5.4 Icons in format-section.tsx (all lucide-react)
`AlignCenter`, `AlignLeft`, `AlignRight`, `Bold`, `ChevronDown`, `Italic`, `Strikethrough`, `Underline` — all `w-3 h-3` (12px) except `ChevronDown` `w-2 h-2` (8px).

---

## 6. `spacing-section.tsx` — "Spacing" collapsible

### 6.1 Spec (verbatim)
```tsx
const SPACING_SECTION: SectionSpec = {
  title: "Spacing",
  fields: [
    { kind: "range", key: "letterSpacing", label: "Letter", min: -5, max: 20, step: 0.1, defaultValue: 0 },
    { kind: "range", key: "wordSpacing", label: "Word", min: -5, max: 20, step: 0.1, defaultValue: 0 },
    { kind: "range", key: "lineHeight", label: "Line H", min: 0.5, max: 3, step: 0.1, defaultValue: 1.5 },
  ],
};
```
**No `defaultOpen` in the spec → `SectionShell defaultOpen` defaults to `false` → "Spacing" is CLOSED by default.** Header title **"Spacing"**.

### 6.2 Read / write / reset (exact)
- `read(key)`: if `key === "lineHeight" && details.lineHeight === "normal"` → `1.5`; else `Number.parseFloat(String(details[key] ?? SPACING_FALLBACK[key])) || SPACING_FALLBACK[key]`.
- `write(key, value)`: `onPropertyChange(key, key === "lineHeight" ? String(value) : \`${value}px\`)`.
- `reset(key, defaultValue)`: `onPropertyChange(key, key === "lineHeight" ? String(defaultValue) : \`${defaultValue}px\`)`.
- `SPACING_FALLBACK = { letterSpacing: 0, wordSpacing: 0, lineHeight: 1.5 }`.
- Rendering: `<SectionRenderer section={SPACING_SECTION} read={read} write={write} reset={reset} />`. SectionRenderer maps fields to `FieldRow` with `precision={2}`, `onChange={(v)=>write(field.key,v)}`, `onReset={()=>reset(field.key,field.defaultValue)}` (FieldRow lives in section-renderer.tsx, outside these 8 files).

### 6.3 Units summary
`letterSpacing`/`wordSpacing` written with **`px` suffix**; `lineHeight` written as a **unitless string**. Ranges: Letter -5..20 step .1 default 0; Word -5..20 step .1 default 0; Line H 0.5..3 step .1 default 1.5.

---

## 7. `layout-section.tsx` — "Layout" collapsible

### 7.1 Container + defaults (exact)
`<SectionShell title="Layout" defaultOpen>` → **OPEN by default**, header **"Layout"**, body `pb-1 px-1.5` (4px bottom, 6px side).
Types: `type LayoutMode = "straight" | "break"`, `type BreakMode = "splash" | "centre"`.
- `wb = details.wordBehavior ?? {}`
- `layoutMode = wb.layoutMode ?? (wb.mode === "break" ? "break" : "straight")` → **default "straight"**
- `breakMode = wb.breakMode ?? "centre"` → **default "centre"**
- `isolate = wb.isolatePower !== false` → **default true**
- `balance = wb.balance !== false` → **default true**
- `breakRowScale = typeof wb.breakRowScale === "number" ? wb.breakRowScale : 0.6` → **default 0.6**
- `words = details.words ?? []` (each `{word,start,end,is_power?,is_keyword?}`)
- `writeBehavior(patch)`: `next = {...wb, ...patch}`; if `patch.layoutMode` → `next.mode = patch.layoutMode === "break" ? "break" : "straight"`; `onPropertyChange("wordBehavior", next)`.
- `hasWordSelection = selection && selection.type !== "caption" && selection.wordIndices.length > 0`; `selectedWordIndex = first`; `isSelectedPower = selectedWord?.is_power === true`.
- `togglePowerWord()`: maps words, toggles `is_power` at selected index, `onPropertyChange("words", updated)`.

### 7.2 Rows (verbatim)
Common row: `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group`; label `text-[10px] text-muted-foreground w-12 flex-none truncate` (48px); content `flex-1 min-w-0`.

- **Mode** — label **"Mode"**: `<select value={layoutMode} onChange={(e)=>writeBehavior({layoutMode: e.target.value as LayoutMode})} className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1">` (24px tall, 10px, bg zinc-900, 1px border border-border/40, 4px px). Options: `<option value="straight">Straight</option>`, `<option value="break">Break</option>` — visible **"Straight"** / **"Break"**.

- **Power** — rendered ONLY when `hasWordSelection`: label **"Power"**; content `flex-1 min-w-0 flex items-center gap-1`: selected word span `text-[10px] text-zinc-300 truncate flex-1 min-w-0` = `{selectedWord?.word ?? ""}`; button `onClick={togglePowerWord}` with class `"h-5 px-2 rounded-sm text-[9px] transition-colors flex-none " + (isSelectedPower ? "bg-amber-500/20 text-amber-400 border border-amber-500/30" : "bg-white/5 text-zinc-400 border border-white/10 hover:bg-white/10")` → 20px tall, 8px px, 9px; text `isSelectedPower ? "Power ?" : "Set Power"` (exact strings **"Power ?"** and **"Set Power"**).

- **Break block** — rendered ONLY when `layoutMode === "break"`:
  - **Break** row: label **"Break"**; `<select value={breakMode} onChange={(e)=>writeBehavior({breakMode:e.target.value as BreakMode})} className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1">`; options `<option value="centre">Centre</option>`, `<option value="splash">Splash</option>` — visible **"Centre"** / **"Splash"**.
  - **Isolate Power Word** row: `flex items-center justify-between px-1.5 py-0.5` (6px side, 2px vertical), span `text-[10px] text-muted-foreground` = **"Isolate Power Word"**, `<PanelSwitch checked={isolate} onCheckedChange={(v)=>writeBehavior({isolatePower:v})} />`.
  - **Balance Lines** row: same classes, span **"Balance Lines"**, `<PanelSwitch checked={balance} onCheckedChange={(v)=>writeBehavior({balance:v})} />`.
  - **Power Size** block: `<div className="py-0.5">` (2px) containing `<SliderInputRow label="Power Size" value={Math.round(breakRowScale*100)} min={40} max={100} step={1} unit="%" defaultValue={60} onChange={(v)=>writeBehavior({breakRowScale:v/100})} onReset={()=>writeBehavior({breakRowScale:0.6})} />` — **min 40, max 100, step 1, unit %, default display 60** (backing value 0.6). `SliderInputRow` is from `./slider-input-row` (outside these 8 files).

### 7.3 Icons / controls
No Lucide icons in this file. Controls: 2 native `<select>`s, 1 toggle button (Set Power / Power ?), 2 `PanelSwitch`es, 1 `SliderInputRow`. Events: all writes go through `writeBehavior` → `onPropertyChange("wordBehavior", next)` (or `onPropertyChange("words", updated)` for power toggle).

---

## 8. `appearance-section.tsx` — "Styling" collapsible

### 8.1 `ColorRow` subcomponent (verbatim)
```tsx
<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
  <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">{label}</span>
  <div className="flex-1 min-w-0">
    <Popover open={open} onOpenChange={handleOpen}>
      <PopoverTrigger asChild>
        <div className="relative">
          <div style={{ background: value === "transparent"
              ? "repeating-conic-gradient(#808080 0% 25%, transparent 0% 50%) 50% / 8px 8px"
              : value }}
            className="absolute left-0.5 top-0.5 h-5 w-5 flex-none cursor-pointer rounded border border-border" />
          <Input className="pointer-events-none h-6 pl-8 text-[10px]" value={value} onChange={() => {}} />
        </div>
      </PopoverTrigger>
      <PopoverContent className="z-[300] w-[280px] p-4" side="bottom" align="end">
        <div className="flex w-[266px] cursor-grab justify-between rounded-t-lg bg-popover px-4 pt-4">
          <p className="text-sm font-bold">{title}</p>
          <X className="h-4 w-4 cursor-pointer text-muted-foreground" onClick={() => onOpenChange(false)} />
        </div>
        <ColorPicker value={pendingValue === "transparent" ? "#000000" : pendingValue}
          format="hex" solid onChange={(v: string) => setPendingValue(v)} debounce={false} />
        <div className="flex justify-end gap-2 mt-3 pt-2 border-t border-border/30">
          <button type="button" onClick={()=>{ setPendingValue(value); onOpenChange(false); }}
            className="px-3 py-1 text-[10px] rounded bg-zinc-800 text-zinc-300 hover:bg-zinc-700 transition-colors">Cancel</button>
          <button type="button" onClick={()=>{ onChange(pendingValue); onOpenChange(false); }}
            className="px-3 py-1 text-[10px] rounded bg-blue-600 text-white hover:bg-blue-500 transition-colors">OK</button>
        </div>
      </PopoverContent>
    </Popover>
  </div>
</div>
```
- Row: gap 4px, py 2px, hover bg-white/5; label 10px, 48px.
- Swatch: 20×20 (`h-5 w-5`), `left-0.5 top-0.5`=2px, rounded, 1px border-border; "transparent" → checkerboard `repeating-conic-gradient(#808080 0% 25%, transparent 0% 50%) 50% / 8px 8px` (8px squares).
- Input: 24px tall (`h-6`), `pl-8`=32px, 10px, pointer-events-none, value = raw string (e.g. `#ffffff`, `transparent`), no-op onChange.
- Popover: 280px wide, `p-4`=16px, z 300, side bottom, align **end**.
  - Header: 266px wide, cursor-grab, bg-popover, `px-4 pt-4`=16px; `<p className="text-sm font-bold">{title}</p>` (14px bold); `X` icon 16×16 (`h-4 w-4`) cursor-pointer muted, onClick closes.
  - `ColorPicker` from `@/components/color-picker`: `format="hex"`, `solid`, `debounce={false}`, value = `pendingValue` with `"transparent"` → `"#000000"`.
  - Footer: `mt-3`=12px, `pt-2`=8px, border-top 1px, gap 8px; **Cancel** button `px-3 py-1`=12px/4px, 10px, bg-zinc-800, hover bg-zinc-700 → revert + close; **OK** button same size, bg-blue-600, hover bg-blue-500 → `onChange(pendingValue)` + close.
- `handleOpen(isOpen)`: if opening, `setPendingValue(value)`; then `onOpenChange(isOpen)`.

### 8.2 AppearanceSection state & derived defaults (exact)
Popover states (all `useState(false)`): `isOpen` (**"Styling" CLOSED by default**), `fillColorOpen`, `gradientColorAOpen`, `gradientColorBOpen`, `bgColorOpen`, `strokeColorOpen`, `shadowColorOpen`, `glowColorOpen`.
- `color = details.color || "#ffffff"`
- `backgroundColor = details.backgroundColor || "transparent"`
- `borderColor = details.borderColor || "#000000"`
- `borderWidth = details.borderWidth || 0`
- `borderRadius = details.borderRadius || 0`
- `boxShadow = details.boxShadow || { color:"#000000", x:0, y:0, blur:0 }`
- `opacity = details.opacity !== undefined ? Math.round(details.opacity*100) : 100`
- `gradient = details.textGradient || { enabled:false, type:"linear", colorA:color, colorB:"#c4b5fd", angle:90 }`
- `innerShadow = details.innerShadow || { enabled:false, color:"#000000", x:0, y:2, blur:8, opacity:40 }`
- `glow = details.glow || { enabled:false, color:"#c4b5fd", blur:18, opacity:70 }`
- `shadowEnabled = Boolean(details.shadowEnabled ?? (boxShadow.x || boxShadow.y || boxShadow.blur))`
- `strokeEnabled = Boolean(details.strokeEnabled ?? borderWidth > 0)`
- `backgroundEnabled = backgroundColor !== "transparent"`

Props: `clipId` (declared but **unused in JSX**), `details`, `onPropertyChange`, `onOpacityChange`.

### 8.3 Root + header (verbatim)
```tsx
<div className="border-b border-border/30">
  <button type="button" onClick={() => setIsOpen(!isOpen)}
    className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer">
    {isOpen ? <ChevronDown className="w-2 h-2 shrink-0" /> : <ChevronRight className="w-2 h-2 shrink-0" />}
    <span className="truncate">Styling</span>
  </button>
{isOpen && (<div className="pb-1 px-1.5">
```
- Header chevrons 8px; label **"Styling"**; body 4px bottom / 6px side.

### 8.4 Rows in order (exact strings, controls, min/max/step/default/unit)
All standard rows use `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group`, 48px label span (10px muted), `flex-1 min-w-0` content. NumericFields are `className="w-[52px] flex-none justify-end"` (52px) unless noted.

1. **Fill** — `<ColorRow label="Fill" title="Fill" value={color} .../>`; onChange: if `typeof v === "string" && v.includes("gradient")` → `onPropertyChange("textGradient", {...gradient, enabled:true, gradient:v})`; else `onPropertyChange("color", v)`.
2. **Gradient** — span text-[10px] = `gradient.enabled ? gradient.type : "Off"` (**"Off"** / **"linear"** / **"radial"**); `<PanelSwitch checked={Boolean(gradient.enabled)} onCheckedChange={(checked)=>onPropertyChange("textGradient",{...gradient, enabled:checked})} />`.
3. If `gradient.enabled`:
   - **Type** — two buttons `flex-1 px-2 py-0.5 text-[9px] rounded border transition-colors` (8px/2px, 9px). Active `bg-emerald-500/20 border-emerald-500/30 text-emerald-400`, inactive `bg-white/5 border-white/10 text-zinc-500 hover:bg-white/10`. Labels **"Linear"** → `type:"linear"`, **"Radial"** → `type:"radial"`.
   - **Color A** — ColorRow label **"Color A"** title **"Gradient Color A"** value `gradient.colorA` → `textGradient.colorA`.
   - **Color B** — ColorRow label **"Color B"** title **"Gradient Color B"** value `gradient.colorB` → `textGradient.colorB`.
   - **Angle** — `<Slider value={[gradient.angle]} min={0} max={360} step={1} onValueChange={([v])=>onPropertyChange("textGradient",{...gradient,angle:v})} />`; `<NumericField value={Number(gradient.angle)||90} min={0} max={360} step={1} unit="°" ariaLabel="Gradient angle" .../>` — **0–360, step 1, default 90, unit degrees**.
4. **Stroke** — span `strokeEnabled ? \`${borderWidth}px\` : "Off"`; switch → `onPropertyChange("strokeEnabled", checked)` AND `onPropertyChange("borderWidth", checked ? Math.max(2, borderWidth) : 0)` (enabling forces ≥2px).
   - If `strokeEnabled`:
     - **Stroke** ColorRow label/title **"Stroke"** value `borderColor` → `borderColor`.
     - **Width** — `<Slider value={[borderWidth]} min={0} max={48} step={1} .../>`; `<NumericField value={Number(borderWidth)||0} min={0} max={48} step={1} ariaLabel="Border width" .../>` — **0–48, step 1, default 0, no unit**.
5. **Shadow** — span `shadowEnabled ? "On" : "Off"`; switch → `shadowEnabled` + `boxShadow` (`checked ? {...boxShadow, y:boxShadow.y||8, blur:boxShadow.blur||16} : {...boxShadow,x:0,y:0,blur:0}`).
   - If `shadowEnabled`:
     - **Shadow** ColorRow label/title **"Shadow"** value `boxShadow.color` → `boxShadow.color`.
     - For `key` of `["x","y","blur"]`: label span `text-[10px] text-muted-foreground w-12 flex-none truncate capitalize` = `key` (**"x"**/**"y"**/**"blur"** with capitalize); `<Slider value={[boxShadow[key]||0]} min={key==="blur"?0:-60} max={key==="blur"?120:60} step={1} onValueChange={([v])=>onPropertyChange("boxShadow",{...boxShadow,[key]:v})} />` — **x/y: -60..60 step 1; blur: 0..120 step 1**; `<NumericField value={Number(boxShadow[key])||0} ariaLabel={\`Shadow ${key}\`} />` — **no min/max/step/unit**.
6. **Inner** — span `innerShadow.enabled ? "On" : "Off"`; switch → `onPropertyChange("innerShadow",{...innerShadow,enabled:checked})`. (No sub-controls are rendered for inner shadow's color/x/y/blur/opacity — they exist only in the default object.)
7. **Glow** — span `glow.enabled ? \`${glow.blur}px\` : "Off"`; switch → `onPropertyChange("glow",{...glow,enabled:checked})`.
   - If `glow.enabled`:
     - **Glow** ColorRow label **"Glow"** title **"Glow Color"** value `glow.color` → `glow.color`.
     - **Blur** — `<Slider value={[glow.blur]} min={0} max={50} step={1} .../>`; `<NumericField value={Number(glow.blur)||0} min={0} max={100} step={1} ariaLabel="Glow blur" .../>` — note slider max **50**, NumericField max **100**; default 18.
     - **Alpha** — `<Slider value={[glow.opacity]} min={0} max={100} step={1} .../>`; `<NumericField value={Number(glow.opacity)||0} min={0} max={1} step={0.01} precision={2} ariaLabel="Glow opacity" .../>` — **mismatch**: slider 0–100, numeric 0–1 step .01 precision 2; default 70 in the object (numeric field shows 70, out of its own 0–1 range).
8. **BG** — span `backgroundEnabled ? backgroundColor : "Off"`; switch → `onPropertyChange("backgroundColor", checked ? "#000000" : "transparent")`.
   - If `backgroundEnabled`:
     - **BG** ColorRow label **"BG"** title **"Background"** value `backgroundColor` → `backgroundColor`.
     - **Curve** — `<Slider value={[borderRadius]} min={0} max={100} step={1} .../>`; `<NumericField value={Number(borderRadius)||0} min={0} max={100} step={1} unit="px" ariaLabel="Border radius" .../>` — **0–100, step 1, default 0, unit px**.
9. **Opacity** — `<Slider value={[opacity]} min={0} max={100} step={1} onValueChange={([v])=>onOpacityChange(v)} />`; `<NumericField value={Number(opacity)||0} min={0} max={100} step={1} unit="%" ariaLabel="Fill opacity" onChange={(v)=>onOpacityChange(v)} />` — **0–100, step 1, default 100, unit %**. This is the only row that routes to `onOpacityChange` (a transform-style callback) instead of `onPropertyChange`.

### 8.5 Icons in appearance-section.tsx
`ChevronDown`, `ChevronRight` (8px each, `w-2 h-2`, `shrink-0`), `X` (16px, `h-4 w-4`). Imported but unused: `Input` is used; `ChevronDown/Right/X` used. No other Lucide icons.

---

## 9. Collapsible section inventory (header + DEFAULT state) — consolidated

| Section | Source file | Header label | Default state | Header chevron |
|---|---|---|---|---|
| Edit | text-section.tsx | **"Edit"** | **OPEN** (`useState(true)`) | ChevronDown/Right `w-2 h-2` 8px |
| Format | format-section.tsx | **"Format"** | **OPEN** (`SectionShell defaultOpen`) | ChevronDown/Right 8px |
| Layout | layout-section.tsx | **"Layout"** | **OPEN** (`SectionShell defaultOpen`) | ChevronDown/Right 8px |
| Spacing | spacing-section.tsx | **"Spacing"** | **CLOSED** (spec has no defaultOpen; SectionShell default false) | ChevronDown/Right 8px |
| Styling | appearance-section.tsx | **"Styling"** | **CLOSED** (`useState(false)`) | ChevronDown/Right 8px |

Other sections rendered by the Text panel but **not in the 8 requested files** (read for context only, not exhaustively documented here): PresetsSection, ColorsSection, EffectsSection, BackgroundSection, TransformSection, AnimationsSection.

`AppearanceSection` (this file) is **not rendered by `text-properties-panel.tsx`**; it is exported but has no `<AppearanceSection>` consumer with these props in the current tree (the only `<AppearanceSection bridge={bridge} />` match is a different recordly component). `SpacingSection` and `LayoutSection` are rendered by `subtitle-edit-panel.tsx` (lines 530, 555), **not** by the Text panel. `TextSection` and `FormatSection` are shared: Text panel (155, 168) and Subtitle edit panel (499, 537). In the Subtitle panel `TextSection` receives `showQuickStyles={false}` (so Presets/Treatments are hidden) and `beforeContent` = a **"Caption Preview"** block wrapping `<CaptionPreview clipId details selection onSelectionChange />` (classes `border-b border-border/30 pb-2 mb-1`; header row `flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground`, span truncate **"Caption Preview"**).

---

## 10. Default situation when nothing is selected

- `activeClip` is `null` → `text-properties-panel.tsx` returns the empty state from §1.4: a full-height, centered, muted 9px block with a 16px `Clock` icon at 40% opacity and the text **"Select a text or caption clip"**. **No section, label, control, or icon besides Clock renders; no dispatch occurs.**
- If the selection is a caption clip, §1.5 renders the name/type header and the message **"Subtitle / caption layers are edited in the Subtitle tab."** — again no editing controls.
- All interactive edits are gated by `selectedClipIds.length !== 0` in `dispatchEdit`/`handleTransform`, and by `activeClip` existing for the whole panel body, so no stray `UPDATE_CLIP` is emitted with an empty selection.
- When a normal text clip IS selected without explicit stored details, the visible defaults come from each section's fallbacks: text **"Heading and some body"**, font **"Inter Variable"**, size **120** (slider 8–200 / numeric 1–1000), fontWeight **"400"**, fontStyle **"normal"**, textAlign **"center"**, textDecoration **"none"**, textTransform **"none"** (shown as **"As Typed"**), letterSpacing/wordSpacing `0px`, lineHeight `"normal"`→1.5, color `#ffffff`, backgroundColor transparent, gradient/stroke/shadow/inner/glow all off, opacity 100, Layout straight/centre with isolate+balance on and Power Size 60%.

---

## 11. How text interacts with the video preview (what state feeds the player)

There are **two rendering paths**, both fed from the same engine state; the panel never writes to a legacy store.

### 11.1 Single source of truth: `engineStore` / `Project`
`text-properties-panel.tsx` reads the active clip via `useEngineSelector(selectActiveClip)` and `selectSelection`; `useEngineSelector` (engine-provider.tsx, lines 81–148) subscribes to `engineStore` via `store.subscribe`, runs the selector on every state change, and only sets state when the selected value is not shallow-equal. `selectActiveClip`/`selectSelection`/`selectAllClips` therefore deliver the clip object whose `details` bag is the model for every section.

### 11.2 Write path: panel → EditorCommand → reducer → details
Every control calls `onPropertyChange` = `dispatchEdit`, which dispatches `{ type: "UPDATE_CLIP", payload: { clipId, details: { <key>: <value> } } }` (plus the special `effects` merge and object-patch cases, §1.3). `useEngineDispatch()` (engine-provider.tsx, 150–176) routes **every** command through `bridge/dispatch-facade.ts` → `createEditorDispatcher(store.dispatch, nativeRouter)`: the command mutates the **local TypeScript mirror** and, in the Tauri shell, is **also forwarded to the Rust engine**. The reducer (engine-core/reducer.ts 864–889) applies `UPDATE_CLIP` as a shallow merge: `newDetails = { ...clip.details, ...details }`, then stores `state.clips[clipId].details = newDetails`. This is why writing `text` retokenizes and writes `words`/`lineBreaks` in the same onChange — `details.text`, `details.words`, `details.lineBreaks` all land together in the clip's details bag.

### 11.3 Native preview (the actual monitor/player)
`scene/native-preview-surface.tsx` reads `getWebGPUPreviewSnapshot()` (player/webgpu-preview-state.ts) and paints the frame delivered by the native (Rust/WebGPU) renderer. `player/native-preview.ts` (`getPreviewSurfaceState`, ~line 411) reports `live`/`waiting`/`off`/`no-shell`/`failed` based on that snapshot's status and frame freshness. The native engine re-renders whenever `UPDATE_CLIP` (and the rest of the command stream) arrives through the facade, so the text you type in the Text panel appears in the monitor via the native renderer's reconstruction of the clip from its `details` bag — **the panel itself does not push pixels**; it only mutates engine state.

### 11.4 CSS preview path (Subtitle tab thumbnail)
`player/styles/part_01.ts` exports `calculateTextStyles(details: IText["details"]): React.CSSProperties`. It reads exactly the keys the panels write:
- `textDecoration`, `WebkitTextStroke` (from structured `effects.stroke.layers` first, else legacy `borderWidth`/`borderColor`), `paintOrder:"stroke fill"`, `textShadow` (built from `effects.shadow.layers` / legacy `boxShadow` + `effects.glow.layers` / legacy `glow`), gradient fill via `backgroundClip:"text"` + `WebkitTextFillColor:"transparent"` + `backgroundImage` from `textGradient` (`gradient` string, or radial/linear from `colorA`/`colorB`/`angle`), `fontFamily` (default `"Inter"`), `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `wordSpacing`, `wordWrap` (default `"break-word"`), `wordBreak`, `textTransform`, `fontSize` (default `"16px"`), `textAlign` (default `"left"`), `color` (default `#000000`), box-background keys `boxBackgroundEnabled`/`boxColor`/`boxStyle`/`boxOpacity`/`boxPaddingX|Y`/`boxRadius*` (with `backdropFilter: blur(...)` for glass), `direction`, `writingMode`, `maxWidth = details.maxWidth || details.width || 600`.
- `calculateMediaStyles(details, crop, canvasSize)` handles crop/border/boxShadow for media clips.
- The only consumer of `calculateTextStyles` is `panels/caption-preview.tsx` (`const textStyle = calculateTextStyles(details)`, line 94) — the live Caption Preview injected as `beforeContent` into `TextSection` in the Subtitle edit panel (§9). So the CSS path is a **thumbnail/geometry preview for captions**, distinct from the native monitor.

### 11.5 Word-level text model (karaoke timing)
`panels/utils/caption-text.ts` `retokenizeCaptionText(newText, previousWords)` splits on `\n` then whitespace, preserves each word's `start`/`end` and `is_keyword`/`is_power` by position, assigns `NaN` timestamps to brand-new words ("needs re-transcription"), and records `lineBreaks` as indices in `words` **after** which a `<br/>` should be drawn (one per non-trailing non-empty line). `TextSection`'s textarea writes `text`, `words`, and `lineBreaks` together (§2.4). `panels/caption-preview.tsx` reads `details.text`, `details.words` and `details.lineBreaks` to draw the per-word preview; the header comment states "The `details.words` array that drives the player is structured (each word carries start/end timestamps) and must be regenerated every time the text changes." `render/shared/caption-layout.ts` (line ~21) notes per-word alignment indexes take precedence over global `details.textAlign`.

### 11.6 Rotoscope interaction (where it isn't)
The rotoscope "send behind subject" behavior is driven by `ui.sendTextBehindRotoscopeSubject` (default `false`, engine-core/factories.ts line 85; selector `selectSendTextBehindRotoscopeSubject` part_02.ts line 251 returns `p.ui?.sendTextBehindRotoscopeSubject ?? false`), and the command `setTextBehindRotoscopeSubject(enabled)` (commands/part_02.ts line 225; reducer part line 1421 sets `ui.sendTextBehindRotoscopeSubject = payload.enabled`). `menu-item/texts.tsx` **reads** those selectors at insertion time to place the new text track between the source video and the rotoscope subject (§3.3). The Text panel imports the toggle/selectors but does not render a switch for it — so, in these 8 files, text/rotoscope layering is an **insert-time** decision, not an editable panel control.

### 11.7 Summary of the state chain
```
TextSection / FormatSection / AppearanceSection … onChange
  → onPropertyChange = dispatchEdit  (text-properties-panel.tsx)
  → { type:"UPDATE_CLIP", payload:{ clipId, details:{ key:value } } }
  → useEngineDispatch → dispatch-facade → local engineStore reducer (shallow-merge details)
                                      ↘ Rust engine (Tauri shell)
  → engineStore.subscribe → useEngineSelector → all subscribed React components re-read clip.details
  → native WebGPU frame (monitor) re-rendered from the updated project snapshot
  → caption-preview.tsx → calculateTextStyles(details) for the Subtitle-tab thumbnail
```
Every value in §§2–8 (font family/size/weight/face, text + words + lineBreaks, colors, gradients, stroke/shadow/glow/box, letter/word/line spacing, alignment/case/decoration, wordBehavior layout, opacity) is stored under `state.clips[clipId].details` and is what ultimately feeds both preview surfaces.

---

## 12. Quick conversion checklist for GPUUI (verbatim inventory)

- **Expandable headers & defaults:** Edit OPEN, Format OPEN, Layout OPEN, Spacing CLOSED, Styling CLOSED; each header = 8px chevron + 10px medium muted label on a 1px bottom border, hover text→white.
- **All strings (exact):** "Select a text or caption clip"; "Subtitle"; "Subtitle / caption layers are edited in the Subtitle tab."; "Text"; "Edit"; "Text Box"; "N characters"; "Collapse editor"/"Expand editor"; "Enter text"; "Font"; "Search fonts..."; "AaBbCcDd"; "Add to favorites"/"Remove from favorites"; "Weight"; "Face"; "Regular/Medium/Semibold/Extrabold/Black/Thin/Extra Light/Light/Bold" (+" Italic"); "100".."900"; "Size"; "Presets"; "Title", "Heading", "Subtitle", "Body", "Impact", "Elegant"; "Treatments"; "Bold White", "Uppercase", "Glow Border", "Yellow Highlight", "Red Border"; "Add text"; "Format"; "Style" (Bold/Italic); "Decor" (Underline/Strike); "Align" (Align left/Align center/Align right); "Case" (As Typed/uppercase/lowercase/capitalize); "Spacing" (Letter/Word/Line H); "Layout" (Mode: Straight/Break; Power: Set Power/Power ?; Break: Centre/Splash; Isolate Power Word; Balance Lines; Power Size); "Styling" (Fill, Gradient, Type Linear/Radial, Color A, Color B, Angle, Stroke, Shadow, x/y/blur, Inner, Glow, Blur, Alpha, BG, Curve, Opacity; Cancel/OK); color popover titles Fill / Gradient Color A / Gradient Color B / Stroke / Shadow / Glow Color / Background.
- **All icons (name + px):** Clock 16 (opacity .4); ChevronDown/ChevronRight 8 (header), 12 (editor); Search 12; Star 14 (strokeWidth 1.8); Minus 12; Plus 12; Check 10 (strokeWidth 2.2); Bold/Italic/Underline/Strikethrough/AlignLeft/AlignCenter/AlignRight 12; X 16.
- **All numeric controls:** fontSize numeric 1–1000 step 1 unit px (default 120) + slider 8–200 step 1; angle 0–360 step 1 ° (default 90); borderWidth 0–48 step 1 (default 0); shadow x/y -60..60 step 1; shadow blur 0–120 step 1; glow blur slider 0–50 / numeric 0–100 step 1 (default 18); glow opacity slider 0–100 / numeric 0–1 step .01 precision 2 (default 70); borderRadius 0–100 step 1 px; opacity 0–100 step 1 % (default 100); letterSpacing/wordSpacing -5..20 step .1 default 0; lineHeight .5..3 step .1 default 1.5; Power Size 40–100 step 1 % default 60.
- **All event handlers:** `setIsOpen`, `setFontPickerOpen`, `setEditorExpanded`, `setSearchQuery`, `setActiveCategory`, `toggleFavorite`, `addToRecentlyUsed`, `loadFonts`, `retokenizeCaptionText` + 3× onPropertyChange, `onPropertyChange` for every key above, `handleTransform`, `writeBehavior`, `togglePowerWord`, `onOpacityChange`, `handleAddText` → `insertClipToEngine` → `insertTrackAbove`/`addTrack`/`addClip`/`selectClip` (all `UPDATE_CLIP` or the corresponding engine commands).
