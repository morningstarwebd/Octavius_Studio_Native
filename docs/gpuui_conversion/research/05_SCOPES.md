# 05 — SCOPES: exhaustive React/TypeScript research

Source of truth: current code under `apps/editor-ui/src`. No inference from screenshots.
All files below were read in full. Base path for every relative path:
`D:\Octavius_Studio_Native\apps\editor-ui\src\features\editor\panels\`.

## 0. File inventory read

| # | File | Role |
|---|------|------|
| 1 | `video-scopes-panel/part_01.tsx` | Floating "Video Scopes" window (chrome, drag, resize, settings, layout, render loop) |
| 2 | `video-scopes/compute-scopes.ts` | Frame capture + `ScopeData` computation (Rec.709) |
| 3 | `video-scopes/render-scopes.ts` | Canvas2D draw functions shared by panel/grid/embedded |
| 4 | `color-workspace/scopes/cie-gamut-scope.tsx` | Static CIE 1931 gamut plot (240×130) |
| 5 | `color-workspace/scopes/false-color-scope.tsx` | False-color IRE transform (240×130) |
| 6 | `color-workspace/scopes/histogram-scope.tsx` | Histogram area chart (240×130) |
| 7 | `color-workspace/scopes/parade-scope.tsx` | RGB Parade density (240×130) |
| 8 | `color-workspace/scopes/vectorscope-scope.tsx` | Vectorscope polar plot (240×130) |
| 9 | `color-workspace/scopes/waveform-scope.tsx` | Waveform density (240×130) |
| 10 | `color-workspace/scopes/scopes-grid-6up.tsx` | 2 cols × 3 rows "6 Up" container + header |
| 11 | `color-workspace/scopes/scope-synth.ts` | Synthetic fallback `ScopeData` generator |
| 12 | `color-workspace/embedded-scopes.tsx` | Single-canvas tabbed scope viewer, ResizeObserver-sized |
| 13 | `color-workspace/scopes-grid.tsx` | 4-up ("4 Up") color-workspace scope panel, shadcn Select |

There are **two independent scope systems** that share only the compute/render layer
(files 2–3):

* **System A — floating window**: `VideoScopesPanel` (file 1) uses `compute-scopes.ts` +
  `render-scopes.ts` directly, with dynamic canvas sizes, 4 layouts, toggles, drag/resize.
* **System B — color workspace**: six React card components (files 4–9) with fixed
  240×130 canvases, composed by the 6-up grid (file 10), `ScopesGrid` 4-up (file 13),
  or `EmbeddedScopes` (file 12). The card components draw with their own inline math
  (NOT `render-scopes.ts`); only files 12 and 13 use `render-scopes.ts`.

---

# PART A — Floating window (`video-scopes-panel/part_01.tsx`)

## A1. State, defaults, initial geometry

| State | Initial value | Notes |
|-------|---------------|-------|
| `pos` | `{ x: 80, y: 80 }` | applied as `style.left`, `style.top` |
| `size` | `{ width: 600, height: 500 }` | `minWidth: 300`, `minHeight: 250` |
| `layout` | `"2x2"` (`LayoutMode = "2x2" | "horizontal" | "vertical" | "single"`) | settings dropdown |
| `showSettings` | `false` | settings bar hidden initially |
| `scopes` | see below | four configurable scopes |
| `showVideoScopes` | `useEngineSelector(s => s.ui?.showVideoScopes ?? false)` | default false |
| `isPlaying` | `useEngineSelector(s => s.ui?.isPlaying ?? false)` | default false |
| `panelVisibility` | from `usePanelVisibility()`; `shouldShow = showVideoScopes || panelVisibility.videoScopes` | panel hidden by default |
| `selectedPanel` | from `usePanelSelection()`; `isSelected = selectedPanel === "videoScopes"` | selection ring |

Default scope toggles (order matters for grid pairing):

| id | label (checkbox) | enabled |
|----|------------------|---------|
| `waveform` | "Waveform (Luma)" | **true** |
| `rgbParade` | "RGB Parade" | **true** |
| `vectorscope` | "Vectorscope YUV" | **true** |
| `histogram` | "Histogram" | **false** |

So by default 3 scopes are on (waveform, rgbParade, vectorscope) and Histogram is off.

`SCOPE_HEADERS` presentational title/tag map (fallback to `scope.label` for unknown ids):

| id | title | tag |
|----|-------|-----|
| `waveform` | "Waveform" | "Luma" |
| `rgbParade` | "RGB Parade" | — |
| `vectorscope` | "Vectorscope" | "YUV" |
| `histogram` | "Histogram" | — |

Refs: `canvasRefs: useRef<Map<string, HTMLCanvasElement>>`, `rafRef`,
`dragging`/`dragStart {x,y,px,py}`, `resizing`/`resizeStart {x,y,w,h}`, `panelRef`.
`enabledScopes = useMemo(() => scopes.filter(s => s.enabled), [scopes])`.

## A2. Window chrome / geometry (verbatim classes + px expansion)

Root container:

```
fixed z-[100] flex flex-col rounded-lg border border-border shadow-2xl overflow-hidden bg-[#111214]
style: { left: pos.x, top: pos.y, width: size.width, height: size.height, minWidth: 300, minHeight: 250 }
onClick: handlePanelClick
```
* `rounded-lg` = 8px corner radius. `bg-[#111214]` = rgb(17,18,20). `border-border` = theme token.
* `z-[100]` = z-index 100. Shadow = `shadow-2xl`.

Selection ring (only when `isSelected`):

```
absolute inset-0 pointer-events-none ring-1 ring-[rgba(167,139,250,0.45)] ring-inset z-50 rounded-lg
```
1px inset violet ring `rgba(167,139,250,0.45)`.

### Header / title bar (draggable)

```
flex items-center justify-between px-3 py-1.5 bg-background border-b border-border cursor-move select-none shrink-0
onMouseDown: onDragStart
```
* `px-3` = 12px horizontal, `py-1.5` = 6px vertical padding → natural title-bar height
  ≈ 6 + 16 (text-xs line) + 6 = **~28px** (no fixed height set).
* Left group `flex items-center gap-2` (8px gap):
  * `<Move className="w-3 h-3 text-muted-foreground" />` — 12×12 lucide `Move` icon.
  * `<span className="text-xs font-medium text-foreground">Video Scopes</span>` — 12px text.
* Right group `flex items-center gap-1` (4px gap):
  * **Settings button**: `p-1 rounded hover:bg-muted transition-colors` (4px padding, 6px radius),
    `onClick={e => { e.stopPropagation(); setShowSettings(v => !v); }}`;
    icon `<Settings className="w-3.5 h-3.5 text-muted-foreground" />` — 14×14 lucide `Settings`.
  * **X button**: `p-1 rounded hover:bg-destructive/20 transition-colors`,
    `onClick={e => { e.stopPropagation(); close(); }}`;
    icon `<X className="w-3.5 h-3.5 text-muted-foreground" />` — 14×14 lucide `X`.

### Settings bar (only when `showSettings === true`)

```
flex flex-wrap items-center gap-3 px-3 py-2 bg-background/80 border-b border-border shrink-0
```
`gap-3` = 12px, `px-3` = 12px, `py-2` = 8px.

**Layout selector** (`flex items-center gap-1.5`, 6px gap):
* label `<span className="text-[11px] text-muted-foreground">Layout</span>`
* `<select value={layout} onChange={e => setLayout(e.target.value as LayoutMode)}`
  class `bg-card text-foreground text-[11px] rounded-md px-2 py-1 border border-border outline-none`
  (rounded-md = 6px, px-2 = 8px, py-1 = 4px, 11px text)
* Options (exact value → label):
  * `"2x2"` → **"2×2 Grid"** (× is U+00D7 multiplication sign, not "x")
  * `"horizontal"` → **"Horizontal"**
  * `"vertical"` → **"Vertical"**
  * `"single"` → **"Single"**

**Scope toggles** (`flex items-center gap-3`, 12px gap), one per `scopes` entry:
```
<label className="flex items-center gap-1 cursor-pointer">
  <input type="checkbox" checked={s.enabled} onChange={() => toggleScope(s.id)}
         className="w-3 h-3 accent-primary" />
  <span className="text-[11px] text-muted-foreground">{s.label}</span>
</label>
```
Toggle labels shown: **"Waveform (Luma)", "RGB Parade", "Vectorscope YUV", "Histogram"**.
Checkbox 12×12, accent color = theme `primary`.

### Scope render area

```
flex-1 overflow-y-auto overflow-x-hidden no-scrollbar
style: { minHeight: 0 }
```
* When `enabledScopes.length === 0`: centered text
  `flex items-center justify-center h-full text-[11px] text-muted-foreground`
  → literal **"Enable a scope from settings"**.
* Grid `<div style={getGridStyle()}>` holds cards.

Each scope card:
```
flex flex-col rounded-md border border-border/40 bg-[#0D0E10] overflow-hidden
```
Card header:
```
flex items-center justify-between px-2 py-1 border-b border-border/40
```
* title `<span className="text-[10px] font-medium text-foreground/70 uppercase tracking-[0.1em]">`
  → `SCOPE_HEADERS[id]?.title ?? scope.label`
* optional tag `<span className="text-[9px] uppercase tracking-[0.1em] text-muted-foreground/50">`
  → `SCOPE_HEADERS[id].tag` ("Luma" / "YUV")

Canvas element per scope:
```
ref = callback that sets/deletes canvasRefs.current[id]
width={canvasSize.w} height={canvasSize.h}
className="w-full"
style={{ display: "block" }}
```
Note: the CSS width is 100% of the card, but the backing-store size is the computed
`canvasSize` (no DPR scaling, no ResizeObserver here).

## A3. Layout grid CSS (`getGridStyle`) — exact pixel gaps

`const padding = 6;` (6px) in both grid style and canvas sizing.

| Layout | CSS returned | Gap | Padding |
|--------|--------------|-----|---------|
| `"2x2"` | `display:"grid"`, `gridTemplateColumns:"1fr 1fr"`, `gap:padding`, `padding` | **6px** | **6px** |
| `"horizontal"` | `display:"grid"`, `gridTemplateColumns:\`repeat(${Math.max(enabledScopes.length,1)}, 1fr)\``, `gap:padding`, `padding` | **6px** | **6px** |
| `"vertical"` | `display:"flex"`, `flexDirection:"column"`, `gap:padding`, `padding` | **6px** | **6px** |
| `"single"` | `display:"flex"`, `flexDirection:"column"`, `padding` (no gap) | 0 | **6px** |

`getGridStyle` deps: `[layout, enabledScopes.length]`.

## A4. Canvas size math (`getScopeCanvasSize`) with default numbers

```
padding = 6
innerW = size.width - padding*2 - 8        // -8 = scrollbar allowance
       = 600 - 12 - 8 = 580 (at default size)
```

**Vectorscope is always square** (circular plot):
* `2x2` or total<=1: `cols = total<=1 ? 1 : 2`; `cellW = floor((innerW - padding*(cols-1))/cols)`;
  return `{w: cellW, h: cellW}`.
  Default: `floor((580-6)/2) = 287` → **287×287**.
* `horizontal`: `cellW = floor((innerW - padding*(total-1))/total)`; square.
  Default total=3 → `floor((580-12)/3)=189` → **189×189**.
* `vertical`: `{w: innerW, h: innerW}` → **580×580**.
* `single`: `{w: innerW, h: innerW}` → **580×580**.

**Partner-row height equalization** (so cards in a row share geometry):
* `2x2` and total>1: partner = `enabledScopes[idx % 2 === 0 ? idx+1 : idx-1]`;
  if `partner.id === "vectorscope"` → `rowH = floor((innerW - padding)/2)` (default `floor(574/2)=287`).
* `horizontal` and total>1: if any enabled scope is vectorscope →
  `rowH = floor((innerW - padding*(total-1))/total)` (default 189).

**Non-vectorscope cell size:**
* `2x2`/total<=1: `cols = total<=1?1:2`; `cellW = floor((innerW - padding*(cols-1))/cols)` (=287);
  `cellH = rowH ?? floor(cellW*0.75)` (4:3 aspect → `floor(287*0.75)=215`).
* `horizontal`: `cellW = floor((innerW - padding*(total-1))/total)`; `cellH = rowH ?? floor(cellW*0.75)`.
* `vertical`: `{w: innerW, h: floor(innerW*0.6)}` → **580×348** (0.6 aspect).
* `single`: `{w: innerW, h: floor(innerW*0.7)}` → **580×406** (0.7 aspect).

Default 2×2 result with enabled order `[waveform, rgbParade, vectorscope, histogram-disabled]`,
so `enabledScopes = [waveform, rgbParade, vectorscope]`:
* idx0 waveform partner idx1 rgbParade → no vectorscope partner → `{w:287,h:215}`
* idx1 rgbParade partner idx0 waveform → `{w:287,h:215}`
* idx2 vectorscope square → `{w:287,h:287}`
* (if histogram were enabled it would be idx3 with partner idx2 vectorscope → `{w:287,h:287}`)

Deps: `[layout, size.width, enabledScopes]`.

## A5. Resize grip (verbatim)

```
<div className="absolute bottom-0 right-0 w-4 h-4 cursor-nwse-resize shrink-0"
     onMouseDown={onResizeStart}>
  <svg className="w-4 h-4 text-muted-foreground/50" viewBox="0 0 16 16">
    <path d="M14 16L16 14M10 16L16 10M6 16L16 6"
          stroke="currentColor" strokeWidth="1" fill="none" />
  </svg>
</div>
```
16×16 hit area, bottom-right, diagonal 3-line grip; cursor `nwse-resize`;
path color = `text-muted-foreground/50`; `strokeWidth=1`, `fill=none`.

## A6. Every handler in `part_01.tsx`

1. **`handlePanelClick(e: React.MouseEvent)`** — `e.stopPropagation()`;
   `setSelectedPanel("videoScopes")`. Root div `onClick`.
2. **`close()`** — `try { togglePanelAnimated("videoScopes"); } catch { void dispatchEditorCommand(setShowVideoScopes(false)); setPanelVisible("videoScopes", false); }`.
   Invoked by X button. `dispatchEditorCommand` imported from `../../bridge/dispatch-facade`;
   `setShowVideoScopes` from `../../engine/commands`.
3. **`toggleScope(id: string)`** — `setScopes(prev => prev.map(s => s.id === id ? {...s, enabled: !s.enabled} : s))`.
   Invoked by each settings checkbox.
4. **`onDragStart(e: React.MouseEvent)`** — `e.preventDefault()`;
   `dragging.current = true`;
   `dragStart.current = { x: e.clientX, y: e.clientY, px: pos.x, py: pos.y }`.
   Header `onMouseDown`.
5. **Global `onMove(e: MouseEvent)`** (in mount `useEffect`, deps `[]`):
   * if `dragging.current`: `dx = e.clientX-dragStart.x`, `dy = e.clientY-dragStart.y`;
     `pendingPos = { x: dragStart.px+dx, y: dragStart.py+dy }`.
   * if `resizing.current`: `dx = e.clientX-resizeStart.x`, `dy = e.clientY-resizeStart.y`;
     `pendingSize = { width: Math.max(300, resizeStart.w+dx), height: Math.max(250, resizeStart.h+dy) }`.
   * rAF-throttled `flush()` applies `setPos`/`setSize`; only one rAF in flight.
6. **Global `onUp()`** — `dragging.current = false; resizing.current = false;`.
   Cleanup: cancel rAF + remove `mousemove`/`mouseup` listeners.
7. **`onResizeStart(e: React.MouseEvent)`** — `e.preventDefault(); e.stopPropagation();`
   `resizing.current = true`;
   `resizeStart.current = { x: e.clientX, y: e.clientY, w: size.width, h: size.height }`.
   Resize grip `onMouseDown`.
8. **Settings button onClick** — `e.stopPropagation(); setShowSettings(v => !v)`.
9. **X button onClick** — `e.stopPropagation(); close()`.
10. **`<select>` onChange** — `setLayout(e.target.value as LayoutMode)`.
11. **Render-loop effect** (deps `[shouldShow, enabledScopes, isPlaying]`):
    * early-return if `!shouldShow`.
    * locals `running`, `inflight`, `lastSequence: number|null`, `paintedEmpty`.
    * `paint(scopeData)`: for each enabled scope, get `canvasRefs.current.get(id)` → 2D context;
      dispatch: `drawVectorscope(ctx, scopeData, w)` (note: only `w` passed — square),
      `drawWaveform(ctx, scopeData.waveform, w, h)`,
      `drawRGBParade(ctx, scopeData.rgbParade, w, h)`,
      `drawHistogram(ctx, scopeData.histogram, w, h)`.
    * `renderLoop()`: if `!inflight`, set inflight, `await captureFrameForScopes().then(({image,sequence}) => ...)`;
      if no image and `!paintedEmpty` → `paintedEmpty=true; paint(getScopeData())` (empty-state
      grid/vectorscope rings); if image → reset paintedEmpty, skip if `sequence === lastSequence`,
      else `lastSequence=sequence; paint(computeScopes(image))`.
    * Throttle: if `isPlaying`, `setTimeout(() => { rafRef.current = requestAnimationFrame(renderLoop); }, 66)`
      (~15 fps); else plain `requestAnimationFrame`.
    * Cleanup: `running=false; cancelAnimationFrame(rafRef.current)`.
12. **Canvas ref callback** (per card): `el ? canvasRefs.current.set(scope.id, el) : canvasRefs.current.delete(scope.id)`.

---

# PART B — `video-scopes/compute-scopes.ts`

## B1. Constants and `ScopeData` shape

```
CAPTURE_WIDTH  = 320
CAPTURE_HEIGHT = 180   // 16:9 at 320px
```
`ScopeData` (pre-allocated singleton via `getScopeData()`, reused across all consumers):

| Field | Type | Size |
|-------|------|------|
| `waveform` | `Uint16Array` | `320*256 = 81,920` cells; `[col*256 + brightness]` = pixel count at (column, brightness) |
| `rgbParade` | `[Uint16Array, Uint16Array, Uint16Array]` | 3 × 81,920 (same density map per channel, pre-binned into 1/3 columns) |
| `vectorscopeU`, `vectorscopeV` | `Float32Array` | 8,192 each (Rec.709 U/V raw pairs) |
| `vectorscopeLength` | number | valid sample count |
| `histogram` | `[Uint32Array, Uint32Array, Uint32Array, Uint32Array]` | 4 × 256 bins: R, G, B, Luma |

## B2. Capture pipeline (native-first, DOM fallback)

`captureFrameForScopes(): Promise<{image: ImageData|null, sequence: number|null}>`
1. Dynamic `import("../../preview-readback/preview-readback")` →
   `sampleNativeFrameThrottled()` and `frameToImageData(native)`.
   On success returns `{ image: downscaleToScopeResolution(frameToImageData(native)), sequence: native.sequence }`.
   Errors fall through (try/catch).
2. `captureFromDomPreview()` fallback:
   * queries all `HTMLVideoElement`s via `document.querySelectorAll("video")`;
   * picks first `isDrawableSurface(el)` → `rect.width>=2 && rect.height>=2 && el.readyState>=2 && el.videoWidth>0`;
   * scratch canvas set to 320×180, `fillStyle="#000"`, `fillRect`, `drawImage(source,0,0,320,180)`,
     `getImageData(0,0,320,180)`;
   * returns `{ image, sequence: null }` (no delivery sequence → recompute each tick).
   * WebGPU canvas deliberately NOT sampled (backing store unreadable by 2D context).
3. If nothing available → `{ image: null, sequence: null }`.

`downscaleToScopeResolution(source)`: if `source.width <= 320` return unchanged; else
`h = max(1, round(source.height * 320 / source.width))`; uses `scratchCtx()` to hold full
frame (`putImageData`), `offscreen` canvas (`willReadFrequently:true`) sized 320×h, `drawImage`
scaled, returns `getImageData(0,0,320,h)`. Rationale: `computeScopes` is O(pixels) ~10 writes/pixel.

## B3. `computeScopes(imageData)` — exact math

Constants: `colScale = CAPTURE_WIDTH / width`, `pixelCount = width*height`,
`vsStep = max(1, floor(pixelCount/8192))`.

Per pixel `i`, `px = i % width`, `idx = i*4`, `r,g,b = data[idx..idx+2]`:

```
Rn=r/255; Gn=g/255; Bn=b/255
Y  = 0.2126*Rn + 0.7152*Gn + 0.0722*Bn     // Rec.709 luma, [0,1]
Y_ire  = Y * 100                              // 0-100 IRE
lumaBin = min(255, round(Y_ire * 2.55))       // 256-bin map
col     = min(round(px*colScale), 319)         // waveform column
```

* **Waveform**: `scope.waveform[col*256 + lumaBin]++` (density cloud, one pixel per source pixel).
* **RGB Parade**: each channel into its own third of the 320 columns:
  ```
  colR = min(round((px*colScale)/3), 319)
  colG = min(round((px*colScale)/3 + 320/3), 319)
  colB = min(round((px*colScale)/3 + 2*320/3), 319)
  scope.rgbParade[0][colR*256 + r]++;
  scope.rgbParade[1][colG*256 + g]++;
  scope.rgbParade[2][colB*256 + b]++;
  ```
  (uses raw 8-bit `r/g/b` as the brightness bin, not luma.)
* **Histogram**: `histogram[0][r]++`, `[1][g]++`, `[2][b]++`;
  luma `[3][min(255, round(Y*255))]++` (0–255 scale so X-axis matches RGB).
* **Vectorscope** (sampled every `vsStep` pixel, max 8192):
  ```
  U = 0.492 * (Bn - Y)
  V = 0.877 * (Rn - Y)
  ```
  stored into `vectorscopeU[vsIdx]`, `vectorscopeV[vsIdx]`; `vectorscopeLength = vsIdx`.

All buffers are `.fill(0)` at the start of each `computeScopes`.

---

# PART C — `video-scopes/render-scopes.ts` (Canvas2D drawing math + tokens)

## C1. Shared tokens/constants

```
BG               = [13, 14, 16]                 // #0D0E10 (scope inner surface)
GRID_COLOR       = "rgba(255,255,255,0.06)"
GRID_COLOR_STRONG= "rgba(255,255,255,0.08)"
LABEL_COLOR      = "rgba(255,255,255,0.38)"
FONT             = "11px Inter, system-ui, sans-serif"
```

`drawIREGrid(ctx,w,h,steps=4,maxIRE=100)`: horizontal lines at `y=(i/steps)*h` for
`i=0..steps`, `GRID_COLOR`, `lineWidth=0.5`; labels `LABEL_COLOR`, `FONT`, `textAlign="left"`,
`ire = maxIRE-(i/steps)*maxIRE`, `y=(i/steps)*h+3`, `fillText(\`${Math.round(ire)} IRE\`, 2, y)`
→ labels "100 IRE","75 IRE","50 IRE","25 IRE","0 IRE" top→bottom.

`renderDensityCloud(imgData,w,h,bufW,density,color)`: finds `maxVal` (min 1);
`colScale=bufW/w`; for each canvas `cx`, `srcCol=min(round(cx*colScale),bufW-1)`; for each `cy`,
`bin = round(((h-1-cy)/(h-1))*255)` (y=0 top=brightest); `count=density[srcCol*256+bin]`;
if `count>0`, `intensity=min(1, log(1+count)/log(1+maxVal))` (log scale);
additive `imgData[pi+c] += round(color[c]*intensity)`, alpha=255.

## C2. Waveform (`drawWaveform`)

Fill `rgb(13,14,16)` → `drawIREGrid(ctx,w,h)` (4 steps, 100 IRE) → `getImageData` →
`renderDensityCloud(..., bufW=320, density, color=[64,228,128])` **green** → `putImageData`.
Colors: background #0D0E10, grid white 6%, labels white 38%, cloud rgb(64,228,128).

## C3. RGB Parade (`drawRGBParade`)

Fill BG; 5 horizontal lines at `y=(i/4)*h` (`GRID_COLOR`, 0.5); vertical dividers at
`third*i` for `i=1,2` where `third=floor(w/3)` (`GRID_COLOR_STRONG`, 0.5) → **3 columns**.
Channel labels `LABEL_COLOR`, `FONT`, `textAlign="center"`: "R" at `third*0.5`, "G" at
`third*1.5`, "B" at `third*2.5`, all at `y=10`. No IRE labels (raw 0–255 plotted).
Per-cloud colors: `[238,82,82]` red, `[82,224,110]` green, `[86,150,244]` blue.
Each channel rendered via `renderDensityCloud(...,320,channels[ch],colors[ch])` (compute has
already put data into 1/3-column bins). Additive blending onto shared ImageData.

## C4. Vectorscope (`drawVectorscope(ctx, scopeData, size)`)

```
VS_PADDING = 16
SKIN_LINE_DEG = 31   // comment says "103° I-line" but the constant used is 31
maxUV = 0.877        // max |V|; max |U| = 0.492
cx = cy = size/2
maxRadius = (size - VS_PADDING*2)/2 = size/2 - 16
```

* Fill BG `size×size`.
* **Saturation rings** i=1..4: `r=(i/4)*maxRadius` (25/50/75/100%), `GRID_COLOR`, 0.5.
* **Crosshair**: horizontal and vertical through center, `GRID_COLOR`, 0.5.
* **Skin tone line**: `strokeStyle="rgba(232,182,130,0.2)"`, `lineWidth=1`, angle
  `(SKIN_LINE_DEG*PI)/180`, from center to `(cx+cos*maxRadius, cy-sin*maxRadius)`.
* **Target boxes** (`TARGETS`, `FONT`, center-aligned, `globalAlpha=0.45`, placed at
  `0.85*maxRadius`, label at `y+3`):

  | angle | color | label |
  |-------|-------|-------|
  | 9 | `#e08a8a` | R |
  | 151 | `#8ad0a0` | G |
  | 262 | `#8aa8e0` | B |
  | 189 | `#66c9c9` | Cy |
  | 331 | `#d08ad0` | Mg |
  | 82 | `#d0c88a` | Yl |

* **Axis labels** (`LABEL_COLOR`): "U-" at `(cx, cy-maxRadius-3)`; "U+" at `(cx, cy+maxRadius+9)`;
  "V+" at `(cx+maxRadius+3, cy+3)` (left-aligned); "V- at `(cx-maxRadius-3, cy+3)` (right-aligned).
* **Sample cloud**: if `vectorscopeLength===0` return. For each U,V:
  `normR = sqrt(U²+V²)/maxUV`; skip `>1`; `angle=atan2(-U,V)`;
  `px=round(cx+cos(angle)*normR*maxRadius)`, `py=round(cy-sin(angle)*normR*maxRadius)`;
  additive **R+35, G+125, B+35**, alpha 255; then 4 diagonal neighbors `(dx,dy)=(-1,+1)`
  additive **R+12, G+45, B+12** (2×2 dot). `putImageData`.
  (Cloud color is green-dominant: rgb(35,125,35) core.)

## C5. Histogram (`drawHistogram`)

`padX=8`; fill BG. Grid 5 horizontal lines i=0..4 at `y=(i/4)*h`, from `padX` to `w-padX`,
`GRID_COLOR`, 0.5. Baseline `GRID_COLOR_STRONG`, `lineWidth=1`, from `(padX,h-0.5)` to
`(w-padX,h-0.5)`. Labels (`LABEL_COLOR`, `FONT`, centered): "0" at `(8,h-2)`, "255" at
`(w-14,h-2)`, "Black" at `(24,h-11)`, "White" at `(w-24,h-11)`.
Channel fills:

| channel | fill color |
|---------|-----------|
| R | `rgba(238,82,82,0.48)` |
| G | `rgba(82,224,110,0.48)` |
| B | `rgba(86,150,244,0.48)` |
| Luma | `rgba(255,255,255,0.35)` |

For ch 0..3: find peak `max` across 256 bins (min 1); `beginPath`, `moveTo(padX,h)`;
for `i=0..255`: `x=padX+(i/255)*(w-padX*2)`, `y=h-(data[i]/max)*h*0.95`; `lineTo`;
then `lineTo(w-padX,h)`, `closePath`, `fill()`. Filled area chart, later channels overlay earlier.

---

# PART D — Color-workspace scope card components (files 4–9)

## D1. Shared shell (identical in all six cards)

```
outer:  flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none
header: h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0
title:  text-[8px] font-semibold tracking-wide text-zinc-200
button: text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors  (title attr = options tooltip)
canvas wrap: flex-1 w-full h-full relative overflow-hidden bg-[#07080c]
canvas: width={240} height={130} className="w-full h-full block"
```
*`h-4.5` = 18px; `px-1.5` = 6px; `p-0.5` = 2px; `rounded-[2px]` = 2px;
bg `#0a0b10`=rgb(10,11,16), border `#1b1c24`, header `#12131a`, plot `#07080c`.*

**Every card's canvas backing store is exactly 240×130** (`width={240} height={130}`),
CSS-stretched to fill. Header icon is 10×10 (`w-2.5 h-2.5`).

| Component | Header title | Header icon / button `title` |
|-----------|--------------|------------------------------|
| `WaveformScope` | "Waveform (Luma)" | `SlidersHorizontal` / "Waveform Settings" |
| `ParadeScope` | "Parade (RGB)" | `ChevronDown` / "Parade Options" |
| `VectorscopeScope` | "Vectorscope" | `SlidersHorizontal` / "Vectorscope Settings" |
| `HistogramScope` | "Histogram" | `ChevronDown` / "Histogram Options" |
| `CIEGamutScope` | "CIE 1931 (Gamut)" | `ChevronDown` / "Gamut Options" |
| `FalseColorScope` | "False Color" | `ChevronDown` / "False Color Options" |

Buttons have **no onClick** (visual only). Canvas drawing uses `useEffect` with `[data]`
(for the four data-driven scopes), `[]` (CIE static), or its own timer loop (False Color).

## D2. `waveform-scope.tsx` drawing

BG `#07080c`. IRE grid `rgba(255,255,255,0.07)`, 0.5, font `7px monospace`:
`[0,25,50,75,100]` → `y = h - (ire/100)*(h-16) - 8`; line `(22,y)→(w,y)`;
label `rgba(255,255,255,0.35)` text `${ire}` at `(4,y+2.5)`.
Vertical grid `f=0.25,0.5,0.75` → `(f*w,0)→(f*w,h)`.
Density: `data.waveform`, `bufW=320`, `colScale=320/w`; `maxVal` scan `i+=2`;
for `cx=22..w`, `srcCol=min(round(cx*colScale),319)`; `bin=min(255,max(0,round(((h-1-cy)/(h-1))*255)))`;
`intensity=min(1,(count/maxVal)^0.42)`; `core=round(255*intensity)`, `glow=round(230*intensity)`;
pixel `r=core, g=core, b=glow, a=min(255,round(220*intensity+35))`.
→ **silver-white phosphor** with slightly blue glow. `putImageData`.

## D3. `parade-scope.tsx` drawing

BG `#07080c`; `channelWidth=w/3`; colors `[255,48,48]` red, `[34,215,94]` green,
`[30,140,255]` blue. Dividers `rgba(255,255,255,0.08)` 0.6 at `c*channelWidth` (c=1,2);
horizontal IRE lines `[0,25,50,75,100]` at `y=h-(ire/100)*(h-16)-8` from `0→w` (same style).
`bufSliceWidth = 320/3 = 106.66` cols/channel.
For c 0..2: `startX=round(c*channelWidth)`, `endX=round((c+1)*channelWidth)`;
`colStartIdx=floor(c*bufSliceWidth)`, `colEndIdx=min(320,ceil((c+1)*bufSliceWidth))`;
`maxVal` over that col range, bins `0..255 step 2`; for `cx` in `[startX,endX)`:
`normCol=(cx-startX)/(channelWidth||1)`, `srcCol=min(319,max(0,floor(colStartIdx+normCol*bufSliceWidth)))`;
for `cy`: `bin=min(255,max(0,round(((h-1-cy)/(h-1))*255)))`; `count=density[srcCol*256+bin]`;
`intensity=min(1,(count/maxVal)^0.44)`; additive `color*intensity`,
`a=min(255,round(230*intensity+25))`. `putImageData`.

## D4. `vectorscope-scope.tsx` drawing (color-workspace variant — DIFFERENT from render-scopes.ts)

BG `#07080c`; `cx=w/2`, `cy=h/2`, `radius=min(w,h)*0.44`.
* Outer + 75% circles `rgba(255,255,255,0.14)`, 0.8.
* Crosshairs `rgba(255,255,255,0.08)`, 0.5; diagonals at `a=45,135,225,315` (loop `a=45; a<360; a+=90`).
* Skin line ~122° NW: `save`, `strokeStyle=rgba(255,185,130,0.45)`, `setLineDash([2,3])`,
  `skinAngle=122°`, center → `(cx - sin*radius*0.95, cy + cos*radius*0.95)`; `restore`.
* **Targets** (6 boxes 6×6 at `0.75*radius`, `strokeRect(tx-3,ty-3,6,6)` with
  `rgba(255,214,10,0.5)`, label `7px monospace` `rgba(255,255,255,0.55)` at `(tx+4,ty+2.5)`):

  | name | angle | color (declared) |
  |------|-------|------------------|
  | R | 104 | `#ff453a` |
  | Mg | 61 | `#bf5af2` |
  | B | 347 | `#0a84ff` |
  | Cy | 284 | `#64d2ff` |
  | G | 241 | `#30d158` |
  | Yl | 167 | `#ffd60a` |

  (the `color` field is declared in the target array but the box stroke is hard-coded
  `rgba(255,214,10,0.5)`.)
* **Central golden bloom**: radial gradient center `(cx,cy)` r=1 → `(cx,cy)` r=`radius*0.28`:
  stops `0 rgba(255,255,255,0.95)`, `0.2 rgba(254,240,138,0.85)`,
  `0.5 rgba(245,158,11,0.55)`, `1 rgba(245,158,11,0)`; filled circle r=`radius*0.28`.
* **UV cloud**: for each sample `px=cx+u*radius*1.7`, `py=cy-v*radius*1.7`;
  `dist=sqrt(u²+v²)`; `fillStyle = dist<0.15 ? "rgba(254,243,199,0.65)" : "rgba(245,158,11,0.4)"`;
  `fillRect(px,py,1.2,1.2)`.

## D5. `histogram-scope.tsx` drawing (color-workspace variant)

BG `#07080c`; `padLeft=14`, `plotW=w-padLeft-4 = w-18`.
Y-axis line `rgba(255,255,255,0.25)` 0.8 from `(padLeft,4)` to `(padLeft,h-4)`.
Vertical grid `rgba(255,255,255,0.06)` 0.5 at `x=padLeft+frac*plotW` for
`frac ∈ {0.25,0.5,0.75,1.0}`, `y=4..h-4`.
Channels (only R,G,B; luma NOT drawn here):

| ch | fill | border | data |
|----|------|--------|------|
| R | `rgba(239,68,68,0.65)` | `#ef4444` | `histogram[0]` |
| G | `rgba(34,197,94,0.55)` | `#22c55e` | `histogram[1]` |
| B | `rgba(37,99,235,0.65)` | `#3b82f6` | `histogram[2]` |

`maxVal` over 3×256 bins (min 1); `ctx.globalCompositeOperation="screen"`;
per channel: `fillStyle=color`, `strokeStyle=border`, `lineWidth=1`, `moveTo(padLeft,h-4)`;
`step=256/plotW`; for `px=0; px<=plotW; px+=2`: `bin=min(255,floor(px*step))`,
`val=data[bin]||0`, `norm=Math.pow(val/maxVal,0.75)`, `y=h-4-norm*(h-18)`,
`lineTo(padLeft+px,y)`; then `lineTo(padLeft+plotW,h-4)`, `closePath`, `fill`, `stroke`.
Restore `globalCompositeOperation="source-over"`.

## D6. `cie-gamut-scope.tsx` drawing (static, no data prop, `useEffect([])`)

BG `#07080c`. Pads: `padLeft=18`, `padBottom=14`, `padTop=6`, `padRight=8`;
`plotW=w-padLeft-padRight = w-26`, `plotH=h-padTop-padBottom = h-20`.
Grid `rgba(255,255,255,0.08)` 0.5; font `6.5px monospace`; text `rgba(255,255,255,0.35)`.
Y ticks `["0.8","0.6","0.4","0.2","0.0"]`: `y=padTop+(i/4)*plotH`, line `padLeft→padLeft+plotW`,
label at `(2,y+2)`. X ticks `["0.0","0.2","0.4","0.6","0.8"]`: `x=padLeft+(i/4)*plotW`,
line `(x,padTop)→(x,padTop+plotH)`, label at `(x-4,h-3)`.
**Spectral locus** (16 points, closed):
```
[0.174,0.005],[0.150,0.020],[0.100,0.100],[0.050,0.300],
[0.020,0.500],[0.060,0.680],[0.120,0.750],[0.180,0.780],
[0.280,0.750],[0.400,0.600],[0.550,0.420],[0.650,0.330],
[0.700,0.280],[0.550,0.200],[0.350,0.100],[0.200,0.020]
```
mapped `px=padLeft+(lx/0.8)*plotW`, `py=padTop+plotH-(ly/0.9)*plotH`; stroke `#4ade80`, 1.2.
**Rec.709 triangle** vertices (chromaticity → plot coords with /0.8 and /0.9):
R `(0.64,0.33)`, G `(0.30,0.60)`, B `(0.15,0.06)`. Gradient from `B` to `(R.x,G.y)` with
stops `0 rgba(37,99,235,0.85)`, `0.3 rgba(6,182,212,0.85)`, `0.6 rgba(34,197,94,0.85)`,
`0.85 rgba(234,179,8,0.85)`, `1 rgba(239,68,68,0.85)`; fill; stroke `rgba(255,255,255,0.85)` 1.2.
Red corner dot at R: `fillStyle #ef4444`, arc r=3, then stroke `#ffffff` 1.
**White point D65** at `(0.3127,0.3290)`: `fillStyle #ffffff`, arc r=2.5, fill.

## D7. `false-color-scope.tsx` drawing (timer loop, 400ms)

Own loop: `running`, `inflight`, `timer: NodeJS.Timeout`; after each render
`timer = setTimeout(render, 400)` → **~2.5 fps**, not rAF. Cleanup `running=false; clearTimeout(timer)`.
Canvas 240×130. BG `#07080c`.
If a real frame is available (`captureFrameForScopes()`), nearest-neighbor sample
`sx=floor(dx/w*sw)` clamped, `sy=floor(dy/h*sh)` clamped; `luma=0.2126*r+0.7152*g+0.0722*b`
(on raw 0–255 values); **false-color IRE mapping** (defaults `fr,fg,fb = 30,27,75`):

| condition | RGB | meaning (comment) |
|-----------|-----|-------------------|
| `luma>240` | `239,68,68` | 100+ IRE (Red clip) |
| `>210` | `245,158,11` | 90 IRE (Orange) |
| `>170` | `251,113,133` | 70 IRE (Pink skin high) |
| `>130` | `34,197,94` | 55 IRE (Green skin mid) |
| `>95` | `6,182,212` | 40 IRE (18% Gray) |
| `>45` | `59,130,246` | 20 IRE (Blue fill) |
| else | `126,34,206` | 0 IRE (Purple shadow) |

Fallback synthetic "character" frame when no image: bg `#0284c7`; radial gradient at
`(0.3w,0.4h)` r=10→`0.5w`: `#eab308`→`#22c55e`→`transparent`; hair arc at `(0.7w,0.45h)` r=26
`#eab308`; face ellipse `(0.69w,0.48h)` 16×20 `#fb7185`; skin ellipse `(0.67w,0.50h)` 12×14
`#22c55e`; torso polygon `#ca8a04`; tie polygon `#2563eb`.

---

# PART E — `scopes/scope-synth.ts` (synthetic fallback data)

`generateSyntheticScopeData(): ScopeData` — allocates fresh buffers identical in size to
`getScopeData()` (waveform/rgbParade Uint16 320×256, U/V Float32 8192, histogram 4×Uint32 256).
`sliceWidth=320/3`.
* **Waveform** per col: `xNorm=col/320`; `baseLuma = sin(xNorm*PI)*115 + 55 + sin(xNorm*14)*20 + cos(xNorm*5)*15`;
  `spread=24+cos(xNorm*7)*12`; `s=-spread..spread step 2`:
  `bin=clamp(round(baseLuma+s),0,255)`, `density=round((1-|s|/spread)*60)`,
  `waveform[col*256+bin] = min(65535, +density)`.
* **Parade** per channel c: `startCol=floor(c*sliceWidth)`, `endCol=min(320,ceil((c+1)*sliceWidth))`,
  `norm=(col-startCol)/sliceWidth`; `chLuma`: c0 `sin(norm*PI)*120+65+sin(norm*12)*18`;
  c1 `sin(norm*PI)*110+52+sin(norm*12)*15`; c2 `sin(norm*PI)*105+45+cos(norm*10)*16`;
  `spread=22+cos(norm*6)*10`; density `round((1-|s|/spread)*55)`.
* **Vectorscope**: `count=4096`; `angle=(122+(rand-0.5)*32)*PI/180`;
  `radius=Math.pow(rand,1.6)*0.52`; `U=-sin(angle)*radius+(rand-0.5)*0.04`;
  `V=cos(angle)*radius+(rand-0.5)*0.04`. VectorscopeLength=4096.
* **Histogram** per bin 0..255 (Gaussian sums):
  `valR=exp(-((bin-145)/40)^2)*3600 + exp(-((bin-65)/28)^2)*2100`;
  `valG=exp(-((bin-120)/45)^2)*3100 + exp(-((bin-48)/24)^2)*1600`;
  `valB=exp(-((bin-95)/50)^2)*2800 + exp(-((bin-38)/18)^2)*2300`;
  `valL=(valR+valG+valB)/3`.

---

# PART F — `scopes-grid-6up.tsx` (2×3 grid)

* State: `scopeLayout` initial **"Parade"**; `scopeData` initial `generateSyntheticScopeData()`.
* Dropdown `<select value={scopeLayout} onChange={e => setScopeLayout(e.target.value)}>`
  options: **"Parade", "6 Up", "Waveform", "Vectorscope", "Histogram"**
  (value === label; `h-4.5`=18px, `bg-[#1b1d24]`, border `#2e313d`, `text-[9px]`).
  **Important:** changing this select only updates state — the JSX always renders all six cards
  (no conditional), so the selector is currently non-functional for layout.
* `useScopeCapture<ScopeData | null>({ mode: "raf", sample, onFrame })`:
  `sample` first tries `fetchNativeScopes()` (from `./native-scopes-client`); if `native.data`
  returns `{value: native.data, sequence: native.sequence}`; else `captureFrameForScopes()` →
  if no image `{value:null, sequence, valid:false}` else `{value:computeScopes(image), sequence}`;
  `onFrame: data => { if (data) setScopeData(data); }`. The hook owns rAF loop, in-flight guard,
  stale-sequence rejection and cleanup.
* Container: `h-full flex flex-col bg-[#101115] border-r border-[#23252b] text-[10px] select-none overflow-hidden`.
* Header: `flex items-center justify-between px-2 py-1 border-b border-[#23252b] bg-[#14151b] flex-shrink-0`;
  left `span "Scopes"` `font-semibold text-zinc-200 text-[10.5px]` + the select; right two buttons:
  `Grid` (title "Grid Toggle") and `Maximize2` (title "Expand Scopes"), both
  `p-0.5 text-zinc-400 hover:text-zinc-200 transition-colors`, icon `w-3.5 h-3.5` (14px).
  **No onClick handlers** on either button.
* **6-up grid** (exact gap): `flex-1 grid grid-cols-2 grid-rows-3 gap-[1px] bg-[#1d1f28] p-[1px] overflow-hidden`
  → **2 columns × 3 rows, 1px gap, 1px padding**, container bg `#1d1f28` (shows through as the gap color).
* Children in order (row-major): `WaveformScope`, `ParadeScope`, `VectorscopeScope`,
  `HistogramScope`, `CIEGamutScope`, `FalseColorScope` — each receives `data={scopeData}`
  except CIE and False Color (no props).

---

# PART G — `embedded-scopes.tsx` (tabbed single canvas)

* `activeScope` initial **"waveform"**; `ScopeType = "waveform" | "parade" | "vectorscope" | "histogram"`.
* `SCOPE_TYPES` tab labels: **"Waveform", "Parade", "Vectorscope", "Histogram"**.
* `isPlaying` selector; refs: `canvasRef`, `rafRef`, `scopeDataRef`, `inflightRef`, `lastSequenceRef`.
* `renderLoop` (`useCallback` deps `[activeScope, isPlaying]`): capture with in-flight guard and
  stale-sequence rejection → `scopeDataRef.current = computeScopes(image)`; if `w<1||h<1` skip draw
  and rAF again; fill `ctx` with `"rgb(13,14,16)"` (note: differs from card bg `#07080c`);
  `data = scopeDataRef.current ?? getScopeData()`; switch on `activeScope`:
  `drawWaveform(ctx,data.waveform,w,h)` / `drawRGBParade(ctx,data.rgbParade,w,h)` /
  `drawVectorscope(ctx,data,Math.min(w,h))` / `drawHistogram(ctx,data.histogram,w,h)`.
  Throttle ~15fps while playing (`setTimeout 66 → rAF`) else plain rAF.
* `useEffect` starts/cancels the rAF on `[renderLoop]`.
* **Canvas sizing**: no fixed width/height attributes; `ResizeObserver` on container sets
  `canvas.width = round(rect.width)`, `canvas.height = round(rect.height)`.
* UI: `h-full flex flex-col`; tab bar `flex gap-1 px-2 py-1 border-b border-border/30`;
  each button `onClick={() => setActiveScope(type)}`,
  `px-2 py-0.5 text-[10px] rounded`; active `bg-primary text-primary-foreground`,
  inactive `text-muted-foreground hover:text-foreground`. Canvas wrapper `flex-1 min-h-0`,
  canvas `className="w-full h-full"`.

---

# PART H — `scopes-grid.tsx` (4-up Color Workspace panel)

* `LayoutMode = "row" | ScopeType`; `layout` initial **"row"** ("4 Up").
* `LAYOUT_OPTIONS` (shadcn `Select` items): `row→"4 Up"`, `waveform→"Waveform"`,
  `parade→"RGB Parade"`, `vectorscope→"Vectorscope"`, `histogram→"Histogram"`.
* Module-level shared mutable `cachedScopeData: ScopeData | null` (written by capture loop,
  read by each `ScopeCell` draw callback).
* Capture loop `useEffect([])`: `running`, `inflight`, `lastSequence`;
  `captureFrameForScopes().then(({image,sequence}) => ...)` with sequence dedupe →
  `cachedScopeData = computeScopes(image)`; plain rAF. Comment: replaced old module-level
  `ensureCapture()` that ran an infinite rAF from import time.
* `ResizeObserver` → `grid = {w,h}` (initial `{w:0,h:0}`).
* Visibility flags: `showAll = layout === "row"`; `showWave = showAll || layout === "waveform"`;
  likewise parade/vectorscope/histogram. `visibleCount` = number true (4 in row mode).
* `cellSize(key)`: showAll → `{ w: floor(grid.w / visibleCount), h: grid.h }`;
  if `layout === key` → `{ w: grid.w, h: grid.h }`; else `{ w:0, h:0 }`.
* `setScope(s)`: if `showAll` → `setLayout(s)`; else `setLayout(cur => cur === s ? "row" : s)`
  (tapping the same tab returns to 4-up).
* Draw callbacks `drawWave/drawParade/drawVectorscopeFn/drawHistogramFn` use
  `cachedScopeData ?? getScopeData()`; vectorscope uses `drawVectorscope(ctx, data, Math.min(w,h))`.
* `ScopeCell`: own rAF loop fills `"rgb(13,14,16)"` then `draw(ctx,w,h)` if `cachedScopeData`;
  `useEffect` sets `canvas.width=size.w`, `canvas.height=size.h`. Wrapper
  `flex flex-col bg-[rgb(17,17,20)] border border-border/30 rounded-sm overflow-hidden min-w-0 min-h-0`;
  header `px-2 py-0.5 text-[9px] uppercase tracking-wide text-muted-foreground bg-card/70 border-b border-border/30 flex-shrink-0`;
  canvas wrapper `flex-1 min-h-0 min-w-0`; canvas `className="w-full h-full"`.
  Titles: "Waveform", "RGB Parade", "Vectorscope", "Histogram".
* Panel UI: `h-full flex flex-col bg-card`; header
  `flex items-center justify-between px-2 py-1 border-b border-border/40 text-[10px] flex-shrink-0`.
  Left: "Scopes" + `ScopeTab`s (Waveform active when `showAll||layout==="waveform"`; Parade/
  Vectorscope/Histogram active when `layout===` them; each `onClick={() => setScope(...)}`).
  Right: shadcn `<Select value={layout} onValueChange={v => setLayout(v as LayoutMode)}>` with
  trigger `h-5 text-[10px] w-[100px]`, items `text-[10px]`; `Camera` button (title "Snapshot")
  and `BellRing` button (title "Alerts"), both `p-1 rounded text-muted-foreground hover:text-foreground`,
  icons `w-3.5 h-3.5`. **No onClick** on the two buttons.
* Grid container: showAll → `flex-1 grid gap-1 p-1 min-h-0` with
  `style={{ gridTemplateColumns: "repeat(4, minmax(0, 1fr))" }}` → **4 columns, gap 4px, padding 4px**;
  otherwise `flex-1 p-1 min-h-0` (single scope).
* `ScopeTab` button: `px-2 py-0.5 rounded text-[10px]`, active `bg-primary text-primary-foreground`,
  else `text-muted-foreground hover:text-foreground`.

---

# PART I — Consolidated reference tables

## I1. Layout grids and pixel gaps

| Surface | Layout | Grid | Gap | Padding |
|---------|--------|------|-----|---------|
| VideoScopesPanel | 2x2 | `1fr 1fr` | 6px | 6px (+8px scrollbar allowance in canvas math) |
| VideoScopesPanel | horizontal | `repeat(n,1fr)` | 6px | 6px |
| VideoScopesPanel | vertical | flex column | 6px | 6px |
| VideoScopesPanel | single | flex column | 0 | 6px |
| ScopesGrid6Up | fixed | 2 cols × 3 rows | **1px** (`gap-[1px]`) | **1px** (`p-[1px]`), bg `#1d1f28` |
| ScopesGrid (color) | 4 Up | `repeat(4, minmax(0,1fr))` | **4px** (`gap-1`) | **4px** (`p-1`) |
| ScopesGrid (color) | single | flex block | — | 4px (`p-1`) |
| EmbeddedScopes | n/a | single canvas, ResizeObserver | — | tab bar `px-2 py-1` |

## I2. Canvas sizes

| Surface | Canvas backing store |
|---------|----------------------|
| VideoScopesPanel | dynamic; default 2×2: waveform/parade 287×215, vectorscope 287×287 (see §A4 for all layouts) |
| Six cards (files 4–9) | fixed **240×130** each |
| ScopesGrid (color) `ScopeCell` | set from `cellSize()`; in row mode `{floor(grid.w/4), grid.h}` |
| EmbeddedScopes | ResizeObserver → container rect (no intrinsic size) |

## I3. Color tokens quick map

* Floating panel: window bg `#111214`, scope card bg `#0D0E10`, header `bg-background`,
  selection ring `rgba(167,139,250,0.45)`, destructive hover `bg-destructive/20`, primary accent.
* `render-scopes.ts`: BG #0D0E10, grid `rgba(255,255,255,0.06)` / `0.08`, labels `0.38`,
  wave green `(64,228,128)`, parade RGB `(238,82,82)/(82,224,110)/(86,150,244)`,
  vectorscope cloud additive `(35,125,35)`, skin `(232,182,130,0.2)`, histogram fills
  `rgba(238,82,82,0.48)/(82,224,110,0.48)/(86,150,244,0.48)/(255,255,255,0.35)`.
* Six cards: shell `#0a0b10`, border `#1b1c24`, header `#12131a`, plot `#07080c`,
  text `text-zinc-200/300/500`, 6-up container `#101115`, its header `#14151b`,
  6-up gap `#1d1f28`, 6-up select `bg-[#1b1d24]` border `#2e313d`.

## I4. Defaults recap

* Floating window hidden by default (`showVideoScopes=false`, `panelVisibility.videoScopes` off);
  when shown: position (80,80), size 600×500, min 300×250, layout "2x2", settings collapsed,
  Waveform/Parade/Vectorscope ON, Histogram OFF.
* 6-up grid: dropdown "Parade" (non-functional), always renders 6 cards seeded with synthetic data.
* Color `ScopesGrid`: layout "row"/"4 Up" showing all four scopes.
* EmbeddedScopes: active tab "waveform".

## I5. Handlers inventory (all files)

| File | Handler | Trigger | Effect |
|------|---------|---------|--------|
| part_01 | `handlePanelClick` | root `onClick` | select panel |
| part_01 | `close` | X button | animated hide, fallback command+visibility |
| part_01 | `toggleScope` | checkbox `onChange` | flip scope.enabled |
| part_01 | `onDragStart` | header `onMouseDown` | begin drag |
| part_01 | global `onMove` | window mousemove | rAF-throttled setPos/setSize (clamped ≥300×250) |
| part_01 | global `onUp` | window mouseup | end drag/resize |
| part_01 | `onResizeStart` | grip `onMouseDown` | begin resize |
| part_01 | settings button `onClick` | button | toggle showSettings |
| part_01 | select `onChange` | dropdown | setLayout |
| part_01 | canvas ref callback | ref | register/unregister canvas |
| part_01 | render loop effect | rAF/timer | capture→compute→paint, 15fps while playing |
| cie/false-color/histogram/parade/vectorscope/waveform | `useEffect` draw | data change / timer | redraw 240×130 canvas |
| 6-up | select `onChange` | dropdown | setScopeLayout (no visual effect) |
| 6-up | `useScopeCapture` sample/onFrame | rAF | fetch native/DOM scopes → setScopeData |
| embedded | tab `onClick` | button | setActiveScope |
| embedded | `renderLoop` | rAF | capture, draw active scope |
| embedded | ResizeObserver | container resize | resize canvas |
| scopes-grid (color) | capture `tick` | rAF | fill cachedScopeData |
| scopes-grid (color) | ResizeObserver | container resize | setGrid {w,h} |
| scopes-grid (color) | `ScopeTab.onClick` | tab | setScope (toggle back to row) |
| scopes-grid (color) | Select `onValueChange` | dropdown | setLayout |
| scopes-grid (color) | `ScopeCell` loop | rAF | draw from cached data |
| scopes-grid (color) | `ScopeCell` size effect | size prop | set canvas w/h |

Non-interactive (no onClick despite button styling): all six card header option buttons,
6-up `Grid`/`Maximize2`, color-grid `Camera`/`BellRing`.

## I6. Notes for GPUI port

* Two separate visual languages: the floating window uses theme tokens + 6px gaps and dynamic
  canvas sizes; the color-workspace cards use hard-coded hex palette, 240×130 canvases, 18px
  headers and (for 6-up) 1px gaps. Preserve both verbatim.
* Vectorscope exists in two mathematically different forms: `render-scopes.ts` (polar Rec.709,
  4 saturation rings, target angles 9/151/262/189/331/82, green cloud) vs
  `vectorscope-scope.tsx` (radius 0.44×min, 2 circles, target angles 104/61/347/284/241/167,
  golden bloom + amber cloud). Do not unify.
* Histogram likewise: `render-scopes.ts` draws 4 filled channels incl. Luma with `padX=8` and
  `0.95` height scale; `histogram-scope.tsx` draws only RGB with `padLeft=14`, `pow(norm,0.75)`,
  and `screen` compositing.
* Capture is shared and rate-limited (`sampleNativeFrameThrottled`); all loops guard with
  `inflight` and dedupe on `sequence`. DOM fallback uses first drawable `<video>` downscaled
  to 320×180. WebGPU canvas is intentionally not sampled.
