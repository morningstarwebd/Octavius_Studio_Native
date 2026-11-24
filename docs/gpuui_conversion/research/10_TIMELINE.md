# 10 — TIMELINE: exhaustive source inventory for GPUUI conversion

> Source base: `D:\Octavius_Studio_Native\apps\editor-ui\src\features\editor\`
> Every value below is transcribed **verbatim** from the listed files. Where a
> number is expressed as a Tailwind utility (e.g. `w-1.5`) the literal class is
> given plus its pixel expansion. No behaviour is inferred from files that were
> not read; cross-file references that were not part of the read set are noted
> as "out of scope" where relevant.

## 0. Files read (in full)

| # | Path (relative to base) | Lines |
|---|---|---|
| 1 | `timeline/timeline.tsx` | 708 |
| 2 | `timeline/header.tsx` (listed twice in the brief; same file) | 952 |
| 3 | `timeline/ruler.tsx` | 404 |
| 4 | `timeline/playhead.tsx` | 414 |
| 5 | `timeline/timeline-tracks-layer.tsx` | 309 |
| 6 | `timeline/track-headers/part_01.tsx` | 54 |
| 7 | `timeline/track-headers/part_02.tsx` | 526 |
| 8 | `timeline/interactive-waveform.tsx` | 570 |
| 9 | `timeline/items/timeline-clip.tsx` | 195 |
| 10 | `timeline/items/audio-waveform.tsx` | 314 |
| 11 | `timeline/items/clip-spectrogram.tsx` | 210 |
| 12 | `timeline/timeline-overlays-layer.tsx` | 163 |
| 13 | `timeline/clip-context-menu.tsx` | 347 |
| 14 | `timeline/timeline-context-menu-manager.tsx` | 398 |
| 15 | `timeline/preview-render-bar.tsx` | 152 |
| 16 | `timeline-toolbar.tsx` (at `features/editor/` root) | 236 |
| 17 | `timeline/timeline-constants.ts` | 26 |
| 18 | `timeline/timeline-drop-helpers.ts` | 383 |
| 19 | `timeline/timeline-geometry-hook.ts` | 135 |

(19 unique files; the brief listed 20 entries with `timeline/header.tsx` duplicated.)

---

## 1. Canonical pixel constants (verbatim)

### 1.1 `timeline/timeline-constants.ts`
```ts
export const TIMELINE_RULER_HEIGHT = 28;
export const TIMELINE_RULER_COLLAPSED_HEIGHT = 0;
export function timelineRulerHeight(visible: boolean): number {
  return visible ? TIMELINE_RULER_HEIGHT : TIMELINE_RULER_COLLAPSED_HEIGHT;
}
```
Comment (verbatim intent): the ruler height used to be declared twice —
`RULER_HEIGHT` in `ruler.tsx` and `RULER_H` in `playhead.tsx` (the playhead copy
was unused). All ruler-relative positioning imports from this file.

### 1.2 `timeline/timeline-drop-helpers.ts`
```ts
export const TRACK_HEIGHT = 36;
export const TRACK_LABEL_WIDTH = 140;
export const GROUP_SEPARATOR_HEIGHT = 4;
```
`FILE_TYPE_TO_TRACK_GROUP` (verbatim map):
```
video→video, image→video, audio→audio, text→text, caption→subtitle,
adjustment→video, colormatte→video, overlay→video, shape→video, transition→video
```
`getTrackGroupForFileType()` falls back to `"video"`.
`TRACK_GROUP_HOVER_COLOR` (verbatim):
```
video:    "rgba(77, 82, 217, 0.25)"
audio:    "rgba(84, 227, 168, 0.25)"
text:     "rgba(124, 92, 255, 0.25)"
subtitle: "rgba(163, 163, 163, 0.25)"
```

### 1.3 Other literal pixel constants
- `header.tsx`: root height `50px`; LiveTimecode `minWidth: "82px"`; duration
  timecode `minWidth: "50px"`; generated-caption modal `w-[360px] p-6`;
  spinner `w-12 h-12` (48×48); progress bar `h-1.5` (6px); zoom slider
  `w-14 h-0.5` (56×2px).
- `timeline.tsx`: header toolbar wrapper `bg-[#0b0c0c]`, `minWidth: 0`,
  `maxWidth: "100%"`; track-header column `minSegmentHeight={audioOnly ? 64 : 24}`;
  default lane height `audioOnly ? 64 : 36`; transition `visualWidth = Math.max(t.durationMs * pixelsPerMs, 8)`;
  transition top `trackTop + clipHeight * 0.2`, height `clipHeight * 0.6`;
  transition label font `text-[8px]`; transition resize handles `w-1` (4px);
  drag ghost passed to overlays is `{ x: 0, y: 0, width: 0, height: 36, visible: false }`.
- `ruler.tsx`: tick-row constants `LABEL_Y = 2`, `MAJOR_TOP = 14`,
  `MEDIUM_TOP = 18`, `MINOR_TOP = 21`; canvas width floor
  `Math.max(dimensions.width - trackLabelWidth, 100)`; default `trackLabelWidth = 140`,
  default `zoom = 0.1`; label gutter `bg-[#151619]`.
- `playhead.tsx`: `DRAG_THRESHOLD = 3` (px); `CACHE_BAR_H = 4` (declared, unused in file);
  head width `14px`, `translateX(-6px)`; head diamond `12×10`; line `w-px` (1px);
  color `"#EF4444"`.
- `timeline-tracks-layer.tsx`: group separator `style={{ height: 4 }}` with
  `border-b border-border`; clip height `clipHeight - 1`; `waveformWidth =
  Math.round(Math.max(width, 2) / 4) * 4`; `isVerySmall = width < 8` is in the
  clip component; clip width floor `Math.max(width, 2)`.
- `timeline-clip.tsx`: trim handles `w-1.5` (6px) `h-full`, `z-20`;
  `borderRadius: isVerySmall ? 2 : 3`; `borderWidth: isVerySmall ? "0px" :
  isSelected ? "1.5px" : "1px"`; label shown only `width >= 40`, `text-[9px]`,
  `px-1.5 py-0.5`.
- `audio-waveform.tsx`: `SAMPLES_PER_PX = 1`, `MIN_SAMPLES = 32`,
  `MAX_SAMPLES = 800`, `POINTS_PER_CYCLE = 4`; LRU `maxEntries = 256`,
  `maxBytes = 64 * 1024 * 1024`, base bytes `1024`; `maxH = height * 0.42`,
  `cy = height / 2`.
- `interactive-waveform.tsx`: `HANDLE_WIDTH = 8`, `MIN_TRIM_MS = 100`,
  `canvasHeight = 160`; `maxBarH = canvasHeight * 0.42`; region border 1px.
- `clip-spectrogram.tsx`: `FMIN = 20`, `FMAX = 16000`; DPR clamp
  `Math.max(1, Math.min(2, window.devicePixelRatio || 1))`; FFT start 1024,
  cap 8192.
- `preview-render-bar.tsx`: `BAR_HEIGHT = 3`, `ROW_HEIGHT = 3`.
- `clip-context-menu.tsx`: `submenuWidth = 140`, viewport `gutter = 8`,
  menu `min-w-[220px] max-h-[70vh]`, scrollbar 4px.
- `timeline-toolbar.tsx`: tool buttons `w-8 h-8` (32×32), icons `w-3.5 h-3.5`
  (14px), separator `w-6 h-px my-1`.

### 1.4 Tailwind → px expansion table (literal classes used)
| Class | px | Where |
|---|---|---|
| `h-7` / `w-7` | 28 | header transport/mark buttons |
| `h-6` / `w-6` | 24 | zoom buttons, toolbar separator width |
| `w-14` | 56 | zoom range input |
| `h-0.5` / `h-px` | 2 / 1 | zoom slider / separators |
| `px-2` | 8 each side | header buttons, menu items |
| `px-0.5` | 2 each side | header group, toolbar column |
| `gap-0.5` | 2 | header groups, toolbar column |
| `gap-1` | 4 | header transport, zoom |
| `gap-2` | 8 | header outer, menu rows |
| `px-2.5` | 10 each side | track header row |
| `w-1` / `w-1.5` | 4 / 6 | transition handle / clip trim handle, resize bar |
| `w-2.5` / `h-2.5` | 10 | resize knobs |
| `w-3` / `h-3` | 12 | track-header icons, menu icons, swatches |
| `w-3.5` / `h-3.5` | 14 | toolbar icons |
| `w-4` | 16 | solo button, menu check column |
| `w-8` / `h-8` | 32 | toolbar tool buttons |
| `w-12` / `h-12` | 48 | caption spinner |
| `translate-x-[3px]` | 3 | resize knobs |
| `text-[8px]`, `text-[9px]`, `text-[10px]`, `text-[11px]`, `text-xs`, `text-sm` | 8/9/10/11/12/14 | labels throughout |
| `ring-1`, `ring-1.5` via `ring-[1.5px]`, `ring-2` | 1 / 1.5 / 2 | selection / snap / drag-over |
| `z-[25]`, `z-[26]`, `z-30`, `z-40`, `z-45` (style), `z-50`, `z-[10001]`, `z-[110]`, `z-[10050]` | stacking | overlays, menus, modals |

---

## 2. `header.tsx` — top transport/edit toolbar (952 lines)

### 2.1 Root container
```tsx
<div className="@container" style={{ position: "relative", height: "50px", flex: "none", width: "100%", minWidth: "0" }}>
  <div className="flex h-full w-full items-center"
       style={{ color: "#E6E6EC", letterSpacing: "0", lineHeight: "24px" }}>
    <div className="flex h-full w-full min-w-0 items-center gap-2 px-2">
```
Three flex groups: left edit group, center transport group (`flex-1`), right
zoom group (`shrink-0`). Left group `flex items-center gap-0.5 px-0.5 shrink-0 min-w-0`.

### 2.2 Buttons in exact DOM order (left group)
All are `<Button variant="outline" size="sm">` unless stated. Common class:
`flex items-center gap-1 px-2 h-7 text-[11px] font-medium border border-[#34343E] bg-[#202027] hover:bg-[#292932] hover:border-[#3F3F4B] transition-colors`.
1. **Clear timeline** — icon `<XCircle size={13} />`; `className` adds
   `justify-center` (no `gap-1`/label); `title="Clear timeline"`,
   `aria-label="Clear timeline"`; `onClick={doClearAll}` → `confirmEditor("Clear all tracks and clips from timeline?")` then `engineDispatch(clearAll())`.
2. **Delete** — `<Trash size={11} />` + `<span className="hidden @[1100px]:block">Delete</span>`;
   `disabled={!engineSelection.length}`; `title="Delete selected clip (Del)"`;
   `doActiveDelete` → `engineDispatch(deleteClips(engineSelection))`.
3. **Split at Playhead** — `<Scissors size={11} />` + span
   `"Split at Playhead"` (`hidden @[1100px]:block`); `disabled={!engineSelection.length}`;
   `title="Split at Playhead (S)"`; `doActiveSplit` → firstSelectedClipId →
   `guardedSplitClip(state.clips, clipId, getCurrentTime())` → dispatch.
4. **Duplicate** — `<Copy size={11} />` + span `"Duplicate"`; disabled on empty;
   `title="Duplicate selected clip"`; `doClone` → `cloneClip(engineSelection[0])`.
5. **Generate Captions** — `<Captions size={12} />` + span
   `"Generate Captions"` (`hidden @[1100px]:inline`); `title="Generate Captions"`,
   `aria-label="Generate Captions"`; click scans clips for first video/audio,
   sets `selectedMediaName` (default `"Untitled"`) / `selectedMediaType`, opens
   `<AutoCaptionModal>`.

### 2.3 Center group — transport
`flex items-center justify-center flex-1 min-w-0 gap-0.5`; inner
`flex items-center gap-1`:
6. **Previous Frame** — `<ChevronLeft size={14} />`; `variant="ghost" size="icon"`,
   `className="h-7 w-7 rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]"`;
   `title="Previous Frame (Left Arrow)"`; `handleFrameBack`.
7. **Play/Pause** — same button class; icon is `<IconPlayerPauseFilled size={14} />`
   when playing else `<IconPlayerPlayFilled size={14} />`
   (both are inline SVGs, `width={size}`, `viewBox="0 0 24 24"`, `fill="currentColor"`,
   pause has two rounded bar paths); `title={isPlaying ? "Pause (Space)" : "Play (Space)"}`;
   `onClick={() => isPlaying ? handlePause() : handlePlay()}`.
8. **Next Frame** — `<ChevronRight size={14} />`; `title="Next Frame (Right Arrow)"`;
   `handleFrameForward`.

Mark In/Out cluster — wrapper
`flex items-center gap-0.5 ml-1 pl-1 border-l border-[rgba(255,255,255,0.06)]`,
`title="Mark In/Out sets the work-area range. Click again to clear."`:
9. **Mark In** — literal text `[`; `variant="ghost" size="sm"`,
   `h-7 w-7 shrink-0 font-mono text-[10px] rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]`
   + conditional `"!text-white"` when `markIn != null`;
   `title="Mark In (I) - set the work-area start to the current playhead"`;
   `handleMarkIn` (toggles to null if `Math.abs(current - ph) < 1`).
10. **Mark Out** — literal text `]`; identical classes/conditional on `markOut`;
    `title="Mark Out (O) - set the work-area end to the current playhead"`;
    `handleMarkOut`.

Timecode cluster — `text-xs font-light flex ml-2 shrink-0`, `minWidth: "0px"`:
11. **LiveTimecode** — leaf, `minWidth: "82px"`, `id="video-current-time"`,
    `formatTimecode(playheadTime || 0, fps || 30)`, class
    `studio-timecode font-medium text-zinc-100 tabular-nums`.
12. **"|"** — `hidden @[1100px]:inline px-0.5 text-muted-foreground`.
13. **Duration timecode** — `hidden @[1100px]:flex`, `minWidth: "50px"`,
    `formatTimecode(computedDuration, safeFps)` where
    `computedDuration = Math.round(naturalEndMs > 0 ? naturalEndMs : sequenceDuration)`.
14. **LiveFrameCounter** — `Frame {currentFrame}`, `currentFrame = Math.floor((playheadMs / 1000) * fps)`,
    class `hidden @[1100px]:inline-block px-1 text-muted-foreground text-[10px] ml-1 tabular-nums`.

### 2.4 Right group — `ZoomControl` (buttons in order)
`flex items-center gap-1`, color `#E6E6EC`, inner color `var(--pc-text-secondary)`.
15. **Zoom Out** — `<Button size="icon" variant="ghost" className="h-6 w-6" title="Zoom Out">`
    with `<ZoomOut size={12} />`; `handleZoomOut = Math.max(ZOOM_MIN, zoom * 0.75)`.
16. **Zoom slider** — `<input type="range" min={0} max={20} step={1} value={zoomIndex}
    className="w-14 h-0.5 accent-primary" aria-label="Timeline zoom">`; wrapper
    `title={`Timeline zoom ${Math.round(zoom * 100)}%`}`.
17. **Zoom In** — `<ZoomIn size={12} />`, `title="Zoom In"`,
    `handleZoomIn = Math.min(ZOOM_MAX, zoom * 1.5)`.
18. **Fit** — inline `<svg width="12" height="12" viewBox="0 0 24 24">` with a single
    `fill="currentColor"` corner-brackets path; `title="Fit"`;
    `handleZoomFit = onZoomChange(fitZoom(duration))`.

Zoom math (verbatim):
```ts
const zoomIndex = Math.round((Math.log10(zoom) - Math.log10(ZOOM_MIN)) /
  (Math.log10(ZOOM_MAX) - Math.log10(ZOOM_MIN)) * 20);
const newZoom = ZOOM_MIN * Math.pow(ZOOM_MAX / ZOOM_MIN, idx / 20);
```
Comment: `zoom = pixels per 100ms, so zoom=1 means 1000 pixels/second`.

### 2.5 Header handlers / EditorCommands
- `handlePlay`: mark-in/out snap (if `ph < markIn` seek markIn; if `ph >= markOut`
  seek `inMs ?? 0`), `engineDispatch(setPlayhead(..., { skipHistory: true }))`,
  `driveNativeTransport({type:"seek", timeMs, ...})`, `driveNativeAudio seek`,
  `setEnginePlaying(true)` if not native-driving, then `driveNativeTransport({type:"play"})`
  and `driveNativeAudio play`.
- `handlePause`: `setEnginePlaying(false)` + native transport/audio `pause`.
- `handleFrameBack`: `frameMs = 1000 / safeFps`, `newMs = Math.max(markIn ?? 0, currentMs - frameMs)`,
  `setPlayhead(newMs)`, native `stepFrames frames:-1`, audio `seek newMs`.
- `handleFrameForward`: `newMs = Math.min(markOut ?? Infinity, currentMs + frameMs)`,
  `stepFrames frames:1`, audio seek.
- `handleMarkIn` / `handleMarkOut`: `setMarkIn(ph)` / `setMarkOut(ph)` or null.
- Keyboard (window listener, ignores `HTMLInputElement`/`HTMLTextAreaElement`):
  `ArrowLeft`→frame back, `ArrowRight`→frame forward, `" "`→play/pause,
  `i`/`I`→mark in, `o`/`O`→mark out; every case calls `e.preventDefault()`.
- Mark loop `engineStore.subscribe` (when markOut != null): if playing and
  `ph >= markOut && markIn != null` → `setPlayhead(markIn, {skipHistory:true})`.
- `handleZoomChange` → `engineDispatch(setZoom(newZoom))`.
- Imported EditorCommand creators used: `deleteClips`, `clearAll`, `setZoom`,
  `setPlayhead`, `setPlaying`, `setMarkIn`, `setMarkOut`, `addTrack`, `addClip`,
  `setSelection`; plus `cloneClip`, `setEnginePlaying` alias, `guardedSplitClip`,
  raw `{type:"ADD_MARKER"}` is in timeline.tsx (not here). `dispatchEditorCommands(createCmds)`
  for caption batch (addTrack/addClip).
- `PREVIEW_RENDER_IN_TO_OUT_EVENT` keyboard Enter handler is in `timeline.tsx`, not here.

### 2.6 Auto-caption pipeline constants (header)
- `intensityMap = {1:"light", 2:"medium", 3:"aggressive"}`; default `"medium"`.
- Backend: `ensureBackendRunning()`, `POST ${CAPTION_BACKEND.BASE_URL}${CAPTION_BACKEND.JOBS}`
  with FormData `file`, `words_per_line`, `intensity`, `target_lang`; poll
  `${BASE_URL}/api/jobs/${jobId}` every `1500` ms; fetch `/segments`.
- Font: `fontFamily: "Inter-Bold"`, `fontSize: 32`, URL
  `https://fonts.gstatic.com/s/inter/v13/UcCO3FwrK3iLTeHuS_fvQtMwCp50KnMw2boKoduKmMEVuFuYAZ9hiA.woff2`.
- `defaultHighlightColor = "#A0D83E"`; word behavior mode `currentWord`,
  active/highlight `#A0D83E`, inactive opacity `0.4`; effects glow radius `18`
  intensity `1`, stroke width `0.06` color `#000000`, blur amount `2`.
- Caption clip: `type:"caption"`, `name:"Caption"`, `transform {x:0,y:0,scaleX:1,scaleY:1,rotate:0,opacity:1,flipX:false,flipY:false,anchorX:0.5,anchorY:0.5}`,
  `details` adds `appearedColor:"#FFFFFF"`, `activeColor:"#A0D83E"`,
  `activeFillColor:"transparent"`, `color:"#FFFFFF"`, `borderColor:"#000000"`,
  `borderWidth:2`; `appliedEffects:[]`, `effectIds:[]`, `keyframeIds:[]`.
- Status strings: "Checking caption engine…", "Uploading media…", "Processing audio…",
  "Retrieving segments…", "Generating captions…", "Captions added successfully!";
  timeouts 4000/3000/1500 ms. Modal overlay `fixed inset-0 z-[10050] bg-black/60`.

---

## 3. `timeline-toolbar.tsx` — left vertical tool rail (236 lines)

Container: `flex bg-[#0E0E12] border-r border-[rgba(255,255,255,0.05)] h-full overflow-hidden`.
Column: `flex flex-col items-center py-2 px-0.5 gap-0.5 flex-1`.
Each button: `w-8 h-8 flex items-center justify-center rounded-lg transition-[color,background-color,border-color] duration-150`.
Active: `bg-[#292932] text-foreground ring-1 ring-[rgba(167,139,250,0.4)]`.
Inactive: `text-[#9A9AA3] hover:text-foreground hover:bg-[rgba(255,255,255,0.04)]`.
Title template: `` `${tool.label}${tool.shortcut ? ` (${tool.shortcut})` : ""}` ``.

### Tools in array order (all icons `w-3.5 h-3.5`)
| # | id | icon | label | shortcut |
|---|---|---|---|---|
| 1 | `select` | MousePointer2 | Selection | V |
| 2 | `cut` | Scissors | Cut | C |
| 3 | `rippleEdit` | ArrowRightLeft | Ripple Edit | B |
| 4 | `trackSelect` | List | Track Select | A |
| 5 | `slip` | MoveHorizontal | Slip | Y |
| 6 | `pen` | Pen | Pen | P |
| 7 | `rectangle` | Square | Rectangle | R |
| 8 | `hand` | Hand | Hand | H |
| 9 | `text` | Type | Text | T |

Separator: `<div className="w-6 h-px bg-border my-1" />`.
10. **Delete** button — `<Trash2 className="w-3.5 h-3.5" />`, `title="Delete (Del)"`,
    `disabled={selectionLength === 0}`; enabled class
    `text-muted-foreground hover:bg-destructive/20 hover:text-destructive`;
    disabled `text-muted-foreground/30 cursor-not-allowed`; `onClick={doDelete}`.

### Handlers / commands
- `doSplit`, `doSplitAtPlayhead`: `guardedSplitClip` with first selected id or
  `selectClipAtPlayhead(state)?.id`, dispatch result.
- `doDelete`: splits selection into transition ids (`removeTransition(id)`) and
  clip ids (`deleteClips(clipIds)`); comment "engineDispatch IS the facade".
- `doAddText`: finds best text track (or creates `createTrack("text", { name: "T1", order: ordered.length })`);
  clip: `display {from:startMs, to:startMs+5000}`, `trim {from:0,to:5000}`,
  `details {text:"New Text", fontSize:80, color:"#ffffff", fontFamily:"Roboto", textAlign:"center"}`,
  transform default (rotate 0, opacity 1, flipX/Y false, anchor 0.5/0.5),
  `appliedEffects:[] effectIds:[] keyframeIds:[]`; dispatches `addTrack`, `addClip`, `selectClip`.
- `handleToolClick(id)`: sets local active tool, calls `onToolChange?.(id)`,
  and clicking `text` triggers `doAddText()`.
- Keyboard: `v` select; `c` — if already cut, `doSplitAtPlayhead()`, else switch
  to cut; `b` rippleEdit; `a` trackSelect; `y` slip; `p` pen; `r` rectangle;
  `h` hand; `t` `doAddText()`; `delete`/`backspace` `doDelete()`.
- Local constants declared but unused in render: `ACTIVE_SPLIT`, `LAYER_DELETE`,
  `TIMELINE_SCALE_CHANGED`, `ADD_TEXT` (string event names).

---

## 4. `ruler.tsx` — canvas ruler + scrub (404 lines)

### 4.1 State/derived
- `trackLabelWidth = 140` default; `visible = true`; `zoomState = state.ui?.zoom ?? 0.1`;
  `sequenceFps = fpsRaw > 0 && Number.isFinite(fpsRaw) ? fpsRaw : 30`;
  `pixelsPerMs = zoomToPixelsPerMs(zoom)`, `pixelsPerSecond = pixelsPerMs * 1000`.
- `dimensions = { width: 0, height: TIMELINE_RULER_HEIGHT }`; ResizeObserver
  updates width only (height always 28).

### 4.2 Tick/label math (verbatim)
```ts
const minorInterval = pickNiceInterval(pixelsPerSecond, 7);
const labelInterval  = pickNiceInterval(pixelsPerSecond, 72);
let mediumInterval: number | null = null;
for (const iv of NICE_INTERVALS_SECONDS) {
  if (iv <= minorInterval) continue;
  if (iv >= labelInterval) break;
  if (iv * pixelsPerSecond >= 18) { mediumInterval = iv; break; }
}
const startSec = Math.max(0, scrollLeftVal / pixelsPerSecond);
const endSec   = (scrollLeftVal + canvasWidth) / pixelsPerSecond;
const toHund = (s: number) => Math.round(s * 100);
const minorHund = toHund(minorInterval);
const labelHund = toHund(labelInterval);
const mediumHund = mediumInterval !== null ? toHund(mediumInterval) : null;
const startHund = Math.ceil((toHund(startSec) / minorHund)) * minorHund;
const endHund   = Math.ceil(toHund(endSec) / minorHund) * minorHund;
```
Loop `for (let h = startHund; h <= endHund; h += minorHund)`:
- `seconds = h / 100`; `x = seconds * pixelsPerSecond - scrollLeftVal`;
- skip if `x < -1 || x > canvasWidth + 1`;
- `isLabel = h % labelHund === 0`;
  `isMedium = !isLabel && mediumHund !== null && h % mediumHund === 0`;
- `qx = Math.round(x) + 0.5` (device-pixel quantization, offset 0.5).

Draw styles:
- **Label**: `formatTimecode(seconds*1000, sequenceFps)`; fill `#B9B9C4`;
  font `"10px Inter, -apple-system, BlinkMacSystemFont, sans-serif"`;
  `textBaseline = "top"`; `fillText(label, qx + 2.5, LABEL_Y)`; major line
  `rgba(255,255,255,0.22)`, `lineWidth=1`, from `(qx, MAJOR_TOP=14)` to `canvasHeight`.
- **Medium**: `rgba(255,255,255,0.10)`, `lineWidth=1`, from `MEDIUM_TOP=18`.
- **Minor**: `rgba(255,255,255,0.05)`, `lineWidth=1`, from `MINOR_TOP=21`.
- Canvas bitmap: `canvas.width = canvasWidth * dpr`, `canvas.height = canvasHeight * dpr`,
  reallocated only when width/height/DPR change; `ctx.setTransform(dpr,0,0,dpr,0,0)`;
  `clearRect(0,0,canvasWidth,canvasHeight)`.

### 4.3 Mark In/Out indicators on ruler
For each (markIn, markOut): `markX = (mark / 1000) * pixelsPerSecond - scrollLeftVal`;
if `0 <= markX <= canvasWidth`, `qx = Math.round(markX) + 0.5`:
- filled triangle: `fillStyle "rgba(255, 255, 255, 0.95)"`;
  `moveTo(qx-4, 0) → lineTo(qx+4, 0) → lineTo(qx, 6) → closePath → fill()`
  (downward-pointing triangle spanning 8px wide, 6px tall).
- vertical line: `strokeStyle "rgba(255, 255, 255, 0.7)"`, `lineWidth = 1.5`,
  from `(qx, 6)` to `(qx, canvasHeight)`.

### 4.4 Container/canvas DOM
- Container: `shrink-0 bg-[#0e0f10] border-b border-border/30 flex relative`,
  `width:"100%"`, `height: ${timelineRulerHeight(visible)}px`, `cursor:"pointer"`,
  `overflow:"hidden"`, `transition:"height 0.15s ease"`. Comment: collapsed ruler
  has NO height; canvas keeps full height and is clipped.
- Optional label gutter when `trackLabelWidth > 0`: `bg-[#151619] border-r border-border/35 shrink-0`,
  `width: ${trackLabelWidth}px`.
- Canvas: `display:block, flex:1, height:"100%", touchAction:"none", userSelect:"none"`.
- Children (marker pins) wrapper: `absolute top-0 left-0 h-full`, width 100%,
  `marginLeft: trackLabelWidth`, `pointerEvents:"none"`; inner
  `style={{ marginLeft: -scrollLeft }}`.

### 4.5 Scrub handlers / commands
- `performRulerSeek(clientX, origin)`: `actualScrollLeft = scrollContainerRef?.current?.scrollLeft ?? scrollLeft`;
  `rect = canvasRef.current.getBoundingClientRect()`; `x = clientX - rect.left`;
  `clickPosition = x + actualScrollLeft`; return null if `< 0`;
  `clampMax = Math.max(sequenceDuration, naturalEndMs)`;
  `timeMs = Math.min(clampMax, pxToMs(clickPosition, pixelsPerMs))`;
  dispatch `setPlayhead(timeMs)`, `driveNativeTransport({type:"seek", timeMs, origin})`,
  `driveNativeAudio({type:"seek", timeMs})`, `noteNativeSeek()`.
- `handlePointerDown`: sets `dragScrubbingRef=true`, `dragMovedRef=false`,
  `lastClientXRef=e.clientX`, `beginNativeSeek()`, pointer capture, synchronous
  `performRulerSeek(e.clientX, "ruler")`.
- `handlePointerMove`: marks `dragMovedRef=true` on x change, throttled seek (rAF).
- `endDrag`: sets drag flag false first (drops stale throttled seeks), releases
  capture, `origin = dragMovedRef.current ? "rulerDrag" : "rulerClick"`,
  `performRulerSeek(lastClientXRef.current, origin)`, `noteUserSeekCommitted()`,
  `finishNativeSeek()`, `pvLog(...)`, resume native transport+audio if `resume`.
- There is deliberately **no `onClick`** handler.
- Imports `useRafScrollSync` for pixel-locked scroll; prop-driven draw is fallback.

---

## 5. `playhead.tsx` — playhead geometry + drag (414 lines)

### 5.1 Geometry
- `headLeft(timeMs, pixelsPerMs) = Math.round(msToPx(timeMs, pixelsPerMs) * 100) / 100`.
- `color = "#EF4444"`.
- `overlayMode` branch (used by `timeline.tsx`):
  - root: `absolute z-50 pointer-events-auto`, `top:0, bottom:0, width:"14px"`,
    `cursor`, `transform:"translateX(-6px)"`, `left` written imperatively
    (`applyLeft`), **not** in style object.
  - head diamond: `absolute left-1/2 -translate-x-1/2 z-10`, `top:0`,
    `width:12, height:10`, `backgroundColor: color`,
    `clipPath:"polygon(50% 100%, 0 0, 100% 0)"`,
    `boxShadow:"0 1px 6px rgba(239,68,68,0.5)"` (inverted triangle/diamond head).
  - line: `absolute left-1/2 -translate-x-1/2 w-px`, `top:0, bottom:0`,
    `backgroundColor: color`, `boxShadow:"none"`.
  - full-height invisible grab area: `absolute inset-0` with `cursor`.
- Non-overlay branch: `absolute top-0 bottom-0 z-50`, `width:"14px"`,
  `transform:"translateX(-6px)"`; child `w-px h-full mx-auto` colored line.
- Cursor: `isDragging ? "grabbing" : "col-resize"`.
- `overlayOffsetRef.current = overlayMode ? -scrollLeft : 0` — head left compensates
  for scroll so it stays locked to ruler.

### 5.2 Drag/seek physics
- `DRAG_THRESHOLD = 3` px radial (`Math.hypot(dx, dy) < DRAG_THRESHOLD` ignores move).
- `newTimeMs = Math.min(Math.max(naturalEndMs, duration), Math.max(0, startTimeMs + deltaX / pixelsPerMs))`
  (both mouse and touch).
- `throttledSeek` (rAF) dispatches `setPlayhead(newTimeMs)`, native transport
  `seek origin:"playheadDrag"`, native audio seek, `noteNativeSeek()`; guarded by
  `isMouseDownRef.current`.
- Release commits exact `lastSeekMsRef.current` synchronously, then
  `finishNativeSeek()`, resume play if it was playing, else `refreshNativePreviewNow()`.
- Click (no drag) → `handlePlayheadClick()`: if `activeTool === "razor"`, find
  `selectClipAtPlayhead(state)` and dispatch `guardedSplitClip(state.clips, clip.id, playheadMs)`;
  otherwise no-op.
- Global document listeners: `mousemove`, `mouseup`, `touchmove`, `touchend`, `touchcancel`.
- `reactOwnsLeftRef` gives `left` ownership to drag; store subscription writes it
  imperatively otherwise; `useLayoutEffect` reapplies for drag/scroll/zoom.
- Unmount cleanup calls `finishNativeSeekSession()` twice (guarded + unconditional)
  so the transport is not suppressed app-wide.

---

## 6. `timeline.tsx` — master coordinator (708 lines)

### 6.1 Layout / structure
```tsx
<div className="flex flex-col h-full w-full bg-[#0b0c0c]" style={{ minWidth: 0, maxWidth: "100%", cursor: getToolCursor(activeTool) }} onMouseMove onMouseUp>
  {!audioOnly && <TimelineHeaderToolbar ... />}
  <div className="flex flex-1 min-h-0 overflow-hidden">
    <TimelineTrackHeadersColumn showRulers hideTimecode={audioOnly} minSegmentHeight={audioOnly ? 64 : 24} ... />
    <div className="flex-1 min-w-0 flex flex-col relative">
      <div className="absolute inset-0 pointer-events-none z-30" ...><Playhead overlayMode /></div>
      <Ruler ...><TimelineMarkersLayer /></Ruler>
      <PreviewRenderBar ... />
      <div ref={timelineRef} className="flex-1 min-w-0 overflow-auto relative" data-timeline ...>
        <div className={`flex-1 relative bg-[#0B0B0E] min-h-full h-full ${isDragOver ? "bg-primary/5 ring-2 ring-primary/30" : ""}`}
             data-timeline-seek-surface onPointerDown/Move/Up/Cancel onContextMenu>
          <div ref={timelineContentRef} data-timeline-content className="relative"
               style={{ width: timelineWidth, minWidth: "100%", minHeight: timelineInnerHeight, position: "relative" }}>
            <TimelineTracksLayer ... />
            {transitions.map(...)}
            <TimelineOverlaysLayer ... />
            {audioTool && <AudioRangeOverlay ... />}
          </div>
          <TimelineContextMenuManager ... />
        </div>
      </div>
    </div>
  </div>
</div>
```
Scroll container is `timelineRef` (`overflow-auto`); `timelineContentRef` is the
wide inner canvas. The playhead overlay is positioned above the scroll with
`position:absolute inset-0 z-30 pointer-events-none` and gets live `scrollLeft`
via `ScrollAwareOverlay`.

### 6.2 State defaults (verbatim)
- `audioOnly = false`; `fps = selectFps || 30`; `activeTool = s.ui?.activeTool ?? "select"`;
  `markIn/markOut = null`; `localSnapEnabled = true`; `showRulers = true`;
  `segmentHeights = {}`; `hoveredTrackId = null`; `isDragOver = false`;
  `dropError = null`; `clipContextMenu = null`; `dragGhost visible:false height:36`.
- `getTrackHeight(group) = segmentHeights[group] ?? (audioOnly ? 64 : 36)`.
- Audio Workspace: `snapEnabled = audioOnly ? audioSnapEnabled : localSnapEnabled`
  (single snap authority; toolbar magnet writes `audio-editor-store.snapEnabled`).

### 6.3 Seek contract (explicit in comments)
`SEEK_EXCLUSION = 'button, [role="button"], input, select, a, [data-no-seek], [data-timeline-chrome], .track-header, .clip, [draggable="true"]'`.
Only `[data-timeline-seek-surface]` (lane background) starts a seek; press to
seek, drag to scrub, release resumes playback if it was playing. Chrome (toolbar,
headers, zoom, scrollbars) excluded.
- `laneTimeFromClientX`: `x = clientX - rect.left + container.scrollLeft`;
  `endMs = max(finite naturalEnd, finite duration)`;
  `t = pxToMs(x, pixelsPerMs)`; return `max(0, endMs > 0 ? min(endMs, t) : t)`.
  No label-gutter subtraction (gutter is outside this area).
- Pointer-down: requires `e.button === 0`, not hand tool, passes exclusion check;
  `noteUserSeekCommitted()`, pointer capture, `beginNativeSeek()`, `performLaneSeek`.
- Move: rAF-throttled while `laneSeekRef.current`.
- Release: exact `laneTimeFromClientX(e.clientX)`, `performLaneSeek`,
  `driveNativeAudio seek`, `finishNativeSeek()` resume logic; if `activeTool==="select"`
  clears selection, if `"trackSelect"` calls `trackForwardSelection(..., {originTimeMs, allTracks:true})`.

### 6.4 Hand tool pan
`handleMouseMove`: if `activeTool === "hand" && e.buttons === 1`, accumulates
`panPendingDeltaRef += e.clientX - panLastXRef.current`, schedules rAF `runPanFlush`;
flush sets `el.scrollLeft = Math.max(0, el.scrollLeft - delta)` and
`timelineScrollSync.set(el.scrollLeft)`. `closeDragBatch()` on mouseup cancels
pending rAF and flushes.

### 6.5 Transition rendering (verbatim math)
For each transition `t`:
- `outClip = clipById.get(t.outgoingClipId)`; `trackTop = trackPositions.get(outClip.trackId)`;
  `clipHeight = trackInfoById.get(...)?.height ?? 36`.
- `visualWidth = Math.max(t.durationMs * pixelsPerMs, 8)`.
- `cutPx = outClip.display.to * pixelsPerMs`.
- `transLeft = alignment === "center" ? cutPx - visualWidth/2 : alignment === "start" ? cutPx : cutPx - visualWidth`.
- Wrapper: `absolute z-10 cursor-pointer select-none`, `data-no-seek`,
  `left`, `width`, `top: ${trackTop + clipHeight * 0.2}px`,
  `height: ${clipHeight * 0.6}px`, `borderStyle:"solid"`,
  `borderColor: selection.includes(t.id) ? "rgba(255,255,255,0.9)" : "rgba(245,158,11,0.6)"`,
  `borderWidth: "2px"|"1px"`; click selects `[t.id]`.
- Label: `w-full h-full rounded-sm flex flex-col items-center justify-center text-[8px] font-medium truncate px-1 gap-px bg-white/60 text-gray-900` showing `t.kind`.
- Left/right resize handles: `absolute left-0|right-0 top-0 w-1 h-full cursor-ew-resize hover:bg-amber-400/50 rounded-l-sm|r-sm`;
  mousedown begins engine + native batch; `updateTransition(t.id, { durationMs:
  Math.max(100, startDur ± (me.clientX - startX) / pixelsPerMs) })`; mouseup ends
  batch `"Resize transition"` + native batchEnd. Left handle `+`, right handle `-`.

### 6.6 Handlers / EditorCommands in coordinator
- `handleCopy`: clipboard via `setClipboard`, `nativeContentRouter.copyToClipboard(ids)`.
- `handlePaste`: native shell → `pasteFromClipboard(playhead)` → `getProject` →
  `hydrateFromNativeProject`; fallback `pasteTimelineLocally` (deep-clones each
  buffered clip with new `nanoid`, shifts by `playhead - minFrom`, clears
  `linkGroupId`, `addClip`, batch `"Paste clips"`, `setSelection(newIds)`, native
  batchBegin/dispatch/batchEnd with batchCancel on error).
- `handleCut`: copies then `dispatch({type:"DELETE_CLIP", payload:{clipIds: ids}})`.
- `handleDrop` / `prepareMediaDrop` / `placeMediaDrop` / `handleSpecialDrop`:
  media placement with preview-track commit/cleanup, `removeTrack` on failure.
- `activateMediaDropPreview`: `durationMs` fallback `5000`, computes drop time via
  `pxToMs`, `widthPx = durationMs * pixelsPerMs`, `x = msToPx(dropTimeMs, pixelsPerMs)`;
  new-track preview only when over virtual lane (`PREVIEW_TRACK_ID`), video vs
  audio identity, affordance zone via `computePushZoneKind`.
- Keyboard Enter (no modifiers, not in input/button) → `PREVIEW_RENDER_IN_TO_OUT_EVENT`
  with mark-derived `{fromMs,toMs}`.
- `toggle-rulers` custom event → `setShowRulers(detail)`.
- `ADD_MARKER` dispatch in header toolbar callback: marker
  `{ id: nanoid(), timeMs: playhead ?? 0, label: `Marker ${Date.now()}`, color: "color4", type: "sequence" }`.
- Clip interactions imported from `useTimelineClipInteractions`; ripple from
  `useTimelineRippleActions`; drag from `useTimelineDragSession`; scroll sync from
  `useTimelineScrollSync` + `timelineScrollSync`.

---

## 7. `timeline-tracks-layer.tsx` — lanes, separators, clip placement (309 lines)

### 7.1 Type colors (verbatim `getTypeColor`)
```ts
video:   "bg-[#8B6FE8]/25 border-[#A78BFA]/40 text-[#C9B8FA]"
audio:   "bg-[#5B7290]/25 border-[#7A8CA3]/45 text-[#A9BCCF]"
image:   "bg-[#7C5CFF]/20 border-[#A78BFA]/35 text-[#C4B5FD]"
text:    "bg-[#B45309]/25 border-[#D97706]/40 text-[#E7C58A]"
default: "bg-[#6E6E79]/20 border-[#8E8E9A]/35 text-[#C9C9D1]"
```
`VALID_LANE_TINT` (drag-time, soft): video `rgba(77, 82, 217, 0.12)`,
audio `rgba(84, 227, 168, 0.12)`, text `rgba(124, 92, 255, 0.12)`,
subtitle `rgba(163, 163, 163, 0.12)`.

### 7.2 Group separators / lanes
- Groups from `getTrackGroups(displayTracks)` in order `subtitle, text, video, audio`;
  non-audio groups reversed (visual tracks grow upward).
- Separator for `groupIndex > 0`: `className="border-b border-border"` `style={{ height: 4 }}`.
- Each normal lane: `border-b border-border/35 transition-colors`, `height: trackHeight`,
  `overflow:"hidden"`, `data-track-id`, `data-track-top`, `data-track-group`.
- Hover during drag: invalid → `bg-red-500/15`; valid hovered →
  `TRACK_GROUP_HOVER_COLOR[trackGroup]` else `bg-primary/20`, plus
  `ring-1 ring-inset ring-white/20`; valid non-hovered →
  `VALID_LANE_TINT[group] ?? "rgba(77,82,217,0.12)"`.
- Preview lane (`PREVIEW_TRACK_ID`) → `<NewTrackPreviewLane>` with label
  `track.name ?? previewState.identity?.name ?? "V?"`, `isAudio = (track.type ?? "video") === "audio"`.

### 7.3 Empty state (default)
```tsx
{tracks.length === 0 && (
  <div className="absolute inset-0 flex items-center justify-center text-muted-foreground text-sm">
    No tracks yet. Add media to create tracks.
  </div>
)}
```

### 7.4 Clip geometry (verbatim)
- `clipHeight = trackInfo?.height ?? getTrackHeight("video")`;
  `displayY = trackPositions.get(clip.trackId) ?? 0`.
- `left = Math.round(clip.display.from * pixelsPerMs * 100) / 100`.
- `width = Math.round((clip.display.to - clip.display.from) * pixelsPerMs * 100) / 100`.
- `isClipEnabled = clip.details?.enabled !== false`.
- `clipLabelColor = clip.label ? LABEL_COLORS[clip.label] : undefined`.
- `waveformWidth = isAudio ? Math.round(Math.max(width, 2) / 4) * 4 : 0`.
- `hasRecordly = !isAudio && clip.details?.recordly != null`.
- `height` passed to clip = `clipHeight - 1`.
- `typeColorClass` fallback `"bg-gray-600/30 border-gray-500/50 text-gray-200"`.
- `label = clip.name || clip.type`.
- `showTrimHandles = width >= 8 && (audioTool ? audioTool === "move" : activeTool === "select" || activeTool === "rippleEdit")`.
- `cursorClass`: dragging+self → `cursor-grabbing`; audioTool → `move`?`cursor-grab`:`cursor-crosshair`;
  else select/rippleEdit → `cursor-grab`; else `cursor-pointer`.

---

## 8. `items/timeline-clip.tsx` — clip body (195 lines)

### 8.1 Root style (verbatim)
- Class: `` `clip absolute text-white select-none ${labelColor ? "" : isAudio ? "border-[#7A8CA3]" : typeColorClass} ${isSnapBoundary ? "ring-[1.5px] ring-white" : ""} ${cursorClass}` ``.
- Inline style:
  - `left: ${left}px`, `width: ${Math.max(width, 2)}px`, `height`, `top: ${top}px`;
  - `opacity: enabled ? 1 : 0.35`;
  - `borderRadius: isVerySmall ? 2 : 3`;
  - `borderWidth: isVerySmall ? "0px" : isSelected ? "1.5px" : "1px"`;
  - `borderStyle: "solid"`;
  - `borderColor: isVerySmall ? "transparent" : isSelected ? "rgba(230, 230, 236, 0.85)" : labelColor || undefined`;
  - `backgroundColor: labelColor ? `${labelColor}D0` : isAudio ? "rgba(26, 32, 41, 0.9)" : undefined`
    (`D0` = 81% alpha hex suffix);
  - `overflow: "hidden"`, `zIndex: isSelected ? 5 : undefined`;
  - `boxShadow`: isVerySmall → undefined; isSelected →
    `"inset 0 1px 0 rgba(255,255,255,0.14)"`; isAudio →
    `"inset 0 1px 0 rgba(255,255,255,0.08)"`; else
    `"inset 0 1px 0 rgba(255,255,255,0.12)"`;
  - `transition: "opacity 0.15s ease, box-shadow 0.15s ease"`.
- Handlers: `onClick`, `onDoubleClick` (optional), `onContextMenu` (preventDefault +
  `onClick`), `onMouseDown`, `onMouseMove`, `onMouseLeave`.

### 8.2 Trim handles (fade/snap-adjacent edge furniture)
Two `<div>` when `showTrimHandles`:
`absolute left-0|right-0 top-0 w-1.5 h-full cursor-ew-resize z-20 hover:bg-amber-400/70 rounded-l-sm|r-sm`,
`title="Drag to trim · Hold Shift to extend beyond source selection"`,
`onMouseDown={(e) => onTrimStart(clipId, "left"|"right", e)}`.
(No per-clip fade triangles are drawn in this file; the fade curves live in
`interactive-waveform.tsx` and the ruler/mark triangles in `ruler.tsx`.)

### 8.3 Layered content order
1. `isAudio && audioViewMode === "spectrogram"` → `<ClipSpectrogram width={width} height={height} />`.
2. `isAudio && audioViewMode === "combined"` → spectrogram + wrapper
   `absolute inset-0 opacity-70 pointer-events-none` containing
   `<AudioWaveform width={waveformWidth} height={height} />`.
3. `isAudio && (!audioViewMode || audioViewMode === "waveform") && waveformWidth > 0`
   → `<AudioWaveform width={waveformWidth} height={height} />`.
4. `hasRecordly && !isAudio` → `<ZoomRegionOverlay clipId pixelsPerMs />`.
5. Label when `width >= 40`: `title={label}`,
   `px-1.5 py-0.5 text-[9px] truncate font-medium leading-tight overflow-hidden relative z-10`.

---

## 9. `items/audio-waveform.tsx` — waveform drawing math (314 lines)

### 9.1 Sampling / cache
- `SAMPLES_PER_PX = 1`, `MIN_SAMPLES = 32`, `MAX_SAMPLES = 800`, `POINTS_PER_CYCLE = 4`.
- Two `WaveformLruCache` instances (web + native) with `maxEntries = 256`,
  `maxBytes = 64 * 1024 * 1024`, per-entry base `1024` bytes plus channel
  `byteLength`s; LRU eviction while size ≥ maxEntries or bytes exceed cap.
- `loadAudioData(src)` via `getAudioData`; native path via
  `nativeWaveformClient.readAudioBytes(nativePath)` → `base64ToBlob` → object URL →
  `getAudioData` → revoke; native authority first, fallback to `src`.
- `numberOfSamples = Math.min(MAX_SAMPLES, Math.max(MIN_SAMPLES, Math.floor(width * SAMPLES_PER_PX)))`;
  `durationMs = display.to - display.from`, `startTimeSec = trim.from / 1000`;
  `getWaveformPortion({ audioData, startTimeInSeconds, durationInSeconds, numberOfSamples, normalize: false })`;
  manual peak normalization `mult = max > 0 ? 1 / max : 0`.

### 9.2 Path construction (verbatim)
- `maxH = height * 0.42`, `cy = height / 2`, `sampleWidth = width / samples.length`.
- For each sample: `amp = Math.max(0.5, (samples[i].amplitude || 0) * maxH)`;
  `x0 = i * sampleWidth`; for `j = 0..3`: `t = j / POINTS_PER_CYCLE`,
  `x = x0 + t * sampleWidth`, `y = cy + Math.sin(t * Math.PI * 2) * amp`.
- Catmull-Rom → cubic Bezier: `cp1x = p1.x + (p2.x - p0.x)/6`,
  `cp1y = p1.y + (p2.y - p0.y)/6`, `cp2x = p2.x - (p3.x - p1.x)/6`,
  `cp2y = p2.y - (p3.y - p1.y)/6`; path starts `M${pts[0][0]},${pts[0][1]}`,
  then ` C...` per segment.
- SVG: `width`, `height`, `viewBox="0 0 ${width} ${height}"`,
  `className="absolute inset-0 pointer-events-none"`, `preserveAspectRatio="none"`.
- Path: `fill="none"`, `stroke="rgba(169, 188, 207, 0.8)"`, `strokeWidth="1"`,
  `strokeLinecap="round"`, `strokeLinejoin="round"`. Returns `null` if no samples.

---

## 10. `items/clip-spectrogram.tsx` — spectrogram (210 lines)

- `FMIN = 20`, `FMAX = 16000`.
- Color ramp `STOPS` (dB → RGB), verbatim:
  `[-95,[8,9,14]], [-75,[30,24,54]], [-60,[64,44,110]], [-45,[124,74,196]], [-30,[167,139,250]], [-18,[221,214,254]], [0,[255,255,255]]`.
  `dbToColor` linearly interpolates between stops (rounded).
- Frequency mapping: `freqAtY(y,h) = FMIN * pow(FMAX/FMIN, 1 - clamp(y/h,0,1))`;
  `yAtFreq(f,h) = (1 - log(f/FMIN)/log(FMAX/FMIN)) * h`.
- Canvas: DPR `Math.max(1, Math.min(2, devicePixelRatio||1))`, `w=max(1,floor(width))`,
  `h=max(1,floor(height))`, `canvas.width=floor(w*dpr)` etc., `setTransform(dpr,0,0,dpr,0,0)`;
  background `#08090C`. No data → `"No PCM data"`,
  `rgba(255,255,255,0.35)`, `10px ui-monospace, monospace`, centered.
- Window: `trimFrom = floor(trim.from/1000*sr)`,
  `trimToRaw = floor((trim.to ?? data.duration*1000)/1000*sr)`,
  `total = min(channelWaveforms[0].length, max(0, trimToRaw - trimFrom))`;
  downmix to mono by averaging across channels.
- FFT: `hop = max(1, floor(total/w))`; `fftSize = 1024; while (fftSize < min(8192, hop*2)) fftSize <<= 1`;
  Hann window; `bins = fftSize >> 1`; `fMaxEff = min(FMAX, sr/2)`.
- Per column: `start = col*hop`, fill real/imag with `mono[start+i]*win[i]`,
  `fftRadix2`; per row `f = freqAtY(y,h)`, if `f > fMaxEff` fill `#08090C`;
  else `bin = min(bins-1, floor(f*fftSize/sr))`,
  `db = magnitudeDb(real[bin], imag[bin], -95)`, color `rgb(r,g,b)`, `fillRect(col,y,1,1)`.
- Selection drag: canvas class `absolute inset-0 w-full h-full cursor-crosshair touch-none`.
  `dragToSelection` clamps x/y to rect. `applySpectralDrag`:
  `visible = max(1, display.to - display.from)`;
  `t0 = min(x)/rect.width*visible`, `t1 = max(x)/rect.width*visible`;
  `fHi = freqAtY(min(y))`, `fLo = freqAtY(max(y))`;
  `setRangeSelection({clipId, startMs:t0, endMs:max(t0+1,t1)})`;
  if tool !== `"envelope"`, `setSpectralSelection({lowHz:max(FMIN,floor(fLo)), highHz:min(FMAX,ceil(fHi))})`.
  `pointerdown` dispatches `setSelection([clipId])`, captures pointer; move updates;
  up/cancel clear `dragRef`. `onMouseDown`/`onClick` stopPropagation.

---

## 11. `interactive-waveform.tsx` — Auto Cut Silence waveform (570 lines)

### 11.1 Resampling & geometry
- `canvasHeight = 160`, `HANDLE_WIDTH = 8`, `MIN_TRIM_MS = 100`.
- Amplitude resample to 1 value/pixel: for `px`, `start = floor(px/canvasWidth*peaks.length)`,
  `end = max(start+1, min(peaks.length, floor((px+1)/canvasWidth*peaks.length)))`,
  `amps[px] = max(peaks[start..end-1])`.
- `msToX(ms) = ms/totalDurationMs * canvasWidth` (0 if duration ≤ 0);
  `xToMs(x) = x/canvasWidth * totalDurationMs` (0 if width ≤ 0).
- Canvas `dpr`, `canvas.width = canvasWidth*dpr`, `canvas.height = canvasHeight*dpr`, `ctx.scale(dpr,dpr)`.

### 11.2 Drawing order & colors (verbatim)
1. Background `fillStyle "#0E0E12"` full rect. `cy = canvasHeight/2`, `maxBarH = canvasHeight*0.42`.
2. **Region overlays (behind waveform)**: `x = msToX(region.startMs)`,
   `w = max(1, msToX(region.endMs) - x)`.
   - `speech` → `rgba(74, 222, 128, 0.18)`
   - `excluded` → `rgba(113, 113, 122, 0.12)`
   - `action === "remove"` → `rgba(239, 68, 68, 0.18)`
   - else → `rgba(234, 179, 8, 0.15)`
   - For `remove && !excluded`: top/bottom 1px borders `rgba(239, 68, 68, 0.4)`.
3. **Waveform bars**: `barWidth = max(1, canvasWidth/amplitudeData.length)`;
   `barH = max(1, amp*maxBarH)`; `x = i*barWidth`. Bar color by region at
   `ms = xToMs(x)`: speech `rgba(74,222,128,0.6)`, excluded `rgba(160,160,170,0.35)`,
   remove `rgba(239,68,68,0.55)`, other `rgba(234,179,8,0.5)`, no region
   `rgba(255,255,255,0.45)`. Mirrored from center:
   `fillRect(x, cy-barH, barWidth*0.8, barH)` and `fillRect(x, cy, barWidth*0.8, barH)`.
4. **Center line**: `rgba(255, 255, 255, 0.08)`, `lineWidth = 0.5`, from (0,cy) to (canvasWidth,cy).
5. **Fade curves at segment junctions** (when `fadeInMs>0 || fadeOutMs>0`):
   `keepRegions = regions.filter(action==="keep" && !excluded).sort(by startMs)`;
   fade-in for all but first: `fadePixels = (fadeInMs/totalDurationMs)*canvasWidth`,
   `fadeEndX = min(regionStartX+fadePixels, regionEndX)`,
   `fadeInShape(regionStartX, canvasHeight, fadeEndX, 0)`;
   fade-out for all but last: `fadeStartX = max(regionEndX - fadePixels, regionStartX)`,
   `fadeOutShape(fadeStartX, 0, regionEndX, canvasHeight)`.
   Both drawn with `strokeStyle "rgba(197, 174, 255, 0.7)"`, `lineWidth=2`,
   `quadraticCurveTo(fade.cx, fade.cy, fade.x1, fade.y1)`, plus fill
   `rgba(197, 174, 255, 0.08)` closed down to canvas bottom.
6. **Trim dimming**: `trimStartX = msToX(trimStartMs)`,
   `trimEndX = msToX(totalDurationMs - trimEndMs)`; left/right outside regions
   filled `rgba(0, 0, 0, 0.5)`.
7. **Playhead**: if `playheadMs >= 0`, `phX = msToX(playheadMs)`;
   line `#EF4444`, `lineWidth=2`, from (phX,0) to (phX,canvasHeight);
   diamond `#EF4444`: `moveTo(phX,0) → lineTo(phX-4,-4) → lineTo(phX+4,-4) → closePath → fill`.

### 11.3 Interaction
- `HANDLE_WIDTH + 4` (12px) proximity to trimStartX/trimEndX begins
  `dragging = "trim-start"|"trim-end"`.
- Region click (`getRegionAtMs`, `type !== "speech"`) → `onRegionToggle(region.id)`;
  otherwise `onSeek(ms)`.
- Trim update: start `newStart = max(0, min(ms, totalDurationMs - trimEndMs - MIN_TRIM_MS))`;
  end `maxEnd = totalDurationMs - trimStartMs - MIN_TRIM_MS`,
  `newTrimEnd = max(0, min(totalDurationMs - ms, maxEnd))`.
- Cursor: `ew-resize` near handles; `pointer` over toggleable region; else `default`.
- SVG overlay (pointer-events-none) draws two trim `<rect>`s:
  `x = trimStartX|trimEndX - HANDLE_WIDTH/2`, `width = 8`, `height = 160`,
  `fill="#C4B5FD"`, `rx=2`, `opacity=0.9`, class `pointer-events-auto cursor-ew-resize`;
  grip lines at `x ± 1`, `y = cy ± 8`, `stroke="rgba(0,0,0,0.4)"`, `strokeWidth=1`.
- Labels: start at `trimStartX + 8/2 + 4`, end at `trimEndX - 8/2 - 4` with
  `textAnchor="end"`, `y = canvasHeight - 6`, `fill="#C4B5FD"`, `fontSize=10`,
  `fontFamily="monospace"`, text `formatMs(...)` (`m:ss`, seconds zero-padded).

---

## 12. Track headers — `part_01.tsx` + `part_02.tsx` (54 + 526 lines)

### 12.1 Label assignment (`part_01.tsx`)
- Group buckets `{ subtitle, video, text, audio }`; iteration order
  `["subtitle", "text", "video", "audio"]`.
- Visual groups (`video`/`text`/`subtitle`) are reversed; `audio` keeps order.
- Format badge: `format === "mono" ? " · Mono" : format === "adaptive" ? " · Adaptive" : format === "5.1" ? " · 5.1" : ""`.
- Final label: `` `${track.name}${badge}` ``.

### 12.2 Header controls (`part_02.tsx`)
Root: `w-full h-auto relative group`, `onContextMenu`, optional `minHeight: contentMinHeight`.
`defaultLaneHeight = 36`. Group separator (index > 0):
`border-b border-border`, `style={{ height: 4 }}`.

Header row classes (verbatim):
```
flex items-center justify-between px-2.5 border-b border-[#2E2E37] bg-[#141419] cursor-pointer hover:bg-[#181820]
```
plus `track.locked && "opacity-50"`,
`selectedTrackId === track.id && "ring-1 ring-inset ring-[#A78BFA]/60 bg-[#191922]"`.
Height = `getTrackHeight(group)`. Click → `audioStore.setSelectedTrackId(track.id)`.
Label: `text-[11px] font-semibold text-[#D4D4DC]`.

Control cluster `flex items-center gap-0.5`, in order:
1. **Hide/Show** button — `p-0.5 rounded transition-colors`; hidden:
   `text-red-400 hover:bg-white/10`; visible: `text-muted-foreground/50 hover:text-muted-foreground hover:bg-white/5`.
   Icon for audio: `VolumeX`/`Volume2` (`w-3 h-3`); for visual: `EyeOff`/`Eye` (`w-3 h-3`).
   Title audio: `"Enable track audio"`/`"Disable track audio"`; visual:
   `"Show track"`/`"Hide track"`. Handler `toggleHide` → `updateTrack(id,{hidden:!hidden})`.
2. **Lock/Unlock** button — same base classes; locked:
   `text-gray-400 hover:bg-white/10`; unlocked: `text-muted-foreground/50 ...`.
   Icon `Lock`/`Unlock` `w-3 h-3`; title `"Unlock track"`/`"Lock track"`;
   `toggleLock` → `updateTrack(id,{locked:!locked})`.
3. **Solo** (audio only) — text `S`, `p-0.5 rounded transition-colors text-[9px] font-bold w-4` (16px);
   soloed `text-[#A78BFA] hover:bg-white/10`; else `text-muted-foreground/50 hover:text-[#A78BFA] hover:bg-white/5`;
   title `"Unsolo track"`/`"Solo track"`; `toggleSolo` → `updateTrack(id,{solo:!(solo??false)})`.
4. **Mute** (audio only) — text `M`, `text-[9px] font-medium`; muted
   `text-red-400 hover:bg-white/10`; else `text-muted-foreground/50 ...`;
   title `"Unmute track"`/`"Mute track"`; `toggleMute` → `updateTrack(id,{muted:!muted})`.

### 12.3 Group height resize handle
`absolute right-0 cursor-row-resize opacity-0 group-hover:opacity-100 transition-opacity z-10`,
height = `groupHeight = groupTracks.length * getTrackHeight(group)`, top/bottom 0.
Children: `absolute right-0 top-2 bottom-2 w-1 bg-primary/50 hover:bg-primary rounded-full`
and two knobs `absolute top-0|bottom-0 right-0 translate-x-[3px] w-2.5 h-2.5 rounded-full bg-primary/70 hover:bg-primary border border-border/50`.
Mouse-down: cumulative delta `pendingDelta = startY - moveEvt.clientY`, rAF-coalesced
`onSegmentResize(group, pendingDelta)`, `onSegmentResizeStart(group)` at start;
listeners removed on mouseup.

### 12.4 Track-header handlers / commands
- `toggleSolo/toggleLock/toggleMute/toggleHide` → `updateTrack` (commands).
- `handleAddTrack`: counts tracks, highest V/A number, `createTrack("video", {name:`V${n+1}`, order: videoTracks.length})` → `addTrack`.
- `handleDeleteTracks(config)`: one `engineStore.beginBatch()` + native batch;
  prefix per group `V/A/T/S`; deletes highest index first, renumbers following
  tracks (`name` and `order`), `removeTrack`; ends batch `"Delete tracks"`.
- `handleToggleAllVideoOutput` / `handleToggleAllAudioOutput`: `updateTrack(id,{hidden:!hidden})`
  for all matching type.
- Custom window events: `opentrackmodal`, `opendeletetrackmodal` open modals.
- `ContextMenu` props: `onAddTrack`, `onDeleteTrack`, `onToggleAllVideoOutput`, `onToggleAllAudioOutput`.
- `AddTracksModal`: one batch; `addTracksOfType(type: "video"|"audio"|"submix", amount, placement, format?)`;
  formats `"stereo"|"mono"|"adaptive"|"5.1"`; placement `"At End"` or `"After Vx"`;
  renumber contiguously; `createTrack`, `addTrack`, `updateTrack`. `addMergedTracksOfGroup`
  for text/subtitle (prefixes T/S, create types `text`/`caption`).
- `DeleteTrackModal` → `handleDeleteTracks`.
- Out-of-scope imports present: `AddTracksModal`, `DeleteTrackModal`, `ContextMenu`, `NewTrackPreviewHeaderRow`, `useAudioEditor`.

---

## 13. `timeline-overlays-layer.tsx` — overlays (163 lines)

- **Razor cut-line + frame badge** (when `razorHover?.visible`): line
  `absolute z-40 pointer-events-none`, `left: razorHover.x`, `top: razorHover.top`,
  `width:1`, `height: razorHover.height`, `backgroundColor:"rgba(255,255,255,0.95)"`,
  `boxShadow:"0 0 0 1px rgba(0,0,0,0.65), 0 0 6px rgba(255,255,255,0.45)"`.
  Badge `absolute z-40 ... px-1 py-px rounded-sm text-[9px] font-mono`,
  `left: razorHover.x+4`, `top: max(0, razorHover.top-14)`,
  `backgroundColor:"rgba(255,255,255,0.92)"`, `color:"rgba(0,0,0,0.85)"`,
  `boxShadow:"0 0 0 1px rgba(0,0,0,0.5)"`, `whiteSpace:"nowrap"`, text `F{frame}`.
- **Mark In/Out range** (markIn < markOut): `left: markIn*pixelsPerMs`,
  `width:(markOut-markIn)*pixelsPerMs`, `height:"100%"`,
  `backgroundColor:"rgba(59, 130, 246, 0.08)"`,
  `borderTop/bottom:"1px solid rgba(59, 130, 246, 0.4)"`, `zIndex:2`.
- **Mark In/Out lines**: each `left: mark*pixelsPerMs`, `width:"2px"`,
  `height:"100%"`, `backgroundColor:"rgba(255, 255, 255, 0.85)"`, `zIndex:45`.
- **Drop ghost** (when `dragGhost.visible`): `z-30 pointer-events-none rounded-sm border-2 border-dashed border-blue-400/70 bg-blue-400/10`,
  `left/top`, `width: max(dragGhost.width,20)`, `height`; label
  `px-1.5 py-0.5 text-[8px] text-blue-300 font-medium truncate` — text `"Drop here"`.
- **Ripple preview**: for each region `left = r.from*pixelsPerMs`,
  `width = max(2,(r.to-r.from)*pixelsPerMs)`, `secs = ((r.to-r.from)/1000).toFixed(1)`.
  Region `z-[25] bg-[rgba(255,70,80,0.15)] border-x border-[rgba(255,70,80,0.55)]`;
  badge `absolute -top-[1px] left-1/2 -translate-x-1/2 ... rounded-b bg-[#FF4D5D] px-1.5 py-0.5 text-[9px] font-semibold leading-none text-white shadow`,
  text `← {secs}s will be removed →`. Top-right chip
  `absolute top-1 right-2 z-[26] ... hidden sm:flex ... bg-[#111116] border border-[#272731] text-[9px] font-medium text-[#B7C7D8]`
  with pulsing dot `bg-[#FF4D5D] animate-pulse` — text `"Preview — no changes yet"`.

---

## 14. `clip-context-menu.tsx` — menu definition (347 lines)

### 14.1 Colors & sizing
`LABEL_COLORS` (verbatim): aqua `#7CD9C5`, blue `#5B8FF9`, cyan `#22D3EE`,
green `#34D399`, magenta `#D946EF`, merged `#FF6B9D`, olive `#A3B565`,
orange `#F59E0B`, purple `#A78BFA`, red `#EF4444`, rose `#FB7185`, sky `#38BDF8`,
tan `#D6B58D`, yellow `#FACC15`.
`LABEL_NAME_TO_KEY`: Aqua→aqua, Blue→blue, Cyan→cyan, Green→green,
Magenta→magenta, Olive→olive, Orange→orange, Purple→purple, Red→red,
Rose→rose, "Sky Blue"→sky, Tan→tan, Yellow→yellow.
`submenuWidth = 140`; `gutter = 8`; menu `fixed z-[10001] min-w-[220px] max-h-[70vh] bg-sidebar border border-border rounded-md shadow-xl py-1 overflow-y-auto scrollbar-thin animate-in fade-in slide-in-from-top-1 duration-100`;
scrollbar CSS `width:4px`, track transparent, thumb `#333` radius `2px`;
viewport clamp `x: max(gutter, min(x, innerWidth-rect.width-gutter))`, same for y.
Submenu `fixed z-[110] ... min-w-[140px]`, placed at `right+4` or `left-4-140`.
Menu item button `w-full px-2 py-1 flex items-center justify-between text-xs`;
disabled `opacity-40 cursor-not-allowed`, enabled `hover:bg-white/5`; check icon
`h-3 w-3 text-[#A78BFA]` strokeWidth `2.2`; item icons `w-3 h-3 text-muted-foreground`;
swatch `w-3 h-3 rounded-sm border border-white/20`; submenu arrow `▶`.

### 14.2 Menu items in exact order
1. Cut (Scissors, onCut)
2. Copy (Copy, onCopy)
3. Paste (Clipboard, onPaste)
4. Paste Attributes... (Clipboard, **disabled**)
— separator —
5. Remove Attributes... (**disabled**)
6. Clear (Trash2, onClear)
7. Ripple Delete (Move, onRippleDelete)
— separator —
8. Render Previews In-to-Out (onRenderInToOut)
— separator —
9. Auto Cut Silence (Scissors, onAutoCutSilence) — disabled if clipType text/image/caption
10. Rotoscope Subject... (Scissors, onRotoscope) — disabled if clipType !== video
— separator —
11. Enable (Eye/EyeOff, checked=isEnabled, onToggleEnable)
12. Link (Link2/Unlink, checked=isLinked, onToggleLink)
13. Group (Layers, onGroup, disabled if !onGroup)
14. Ungroup (Unlink, onUngroup, disabled if !onUngroup)
— separator —
15. Select Track Clips (Layers, onSelectTrackClips)
16. Add Track... (Plus, onAddTrack)
— separator —
17. Synchronize (**disabled**)
18. Merge Clips... (Merge, onMerge, disabled if !isMergeable)
19. Unmerge (Merge, onUnmerge, disabled if !isUnmergeable)
20. Nest... (Layers2, onNest)
21. Make Subsequence (**disabled**)
— separator —
22. Label (submenu) — Aqua, Blue, Cyan, Green, Magenta, Olive, Orange, Purple,
    Red, Rose, Sky Blue, Tan, Yellow, separator, None (empty string)
— separator —
23. Speed/Duration... (Clock, onSpeedDuration)
— separator —
24. Scale to Frame Size (onScaleToFrame)
25. Fit to Frame (onFitToFrame)
26. Fill Frame (**disabled**)
27. Adjustment Layer (**disabled**)
— separator —
28. Rename... (onRename)
Note (verbatim comment): `onRender`/`onRestoreUnrendered` are gone with the WebM
segment cache. Portal target `document.body`; Escape and outside-pointerdown close.

---

## 15. `timeline-context-menu-manager.tsx` — context menu wiring (398 lines)

### 15.1 Local state
`autoCutClipId`, `renameTarget {clipId,name}`, `renameValue`,
`speedTarget {clipId,rate,durationMs}`, `speedValue` (default 1). Renaming,
speed and auto-cut overlays are mutually exclusive by construction.

### 15.2 Handlers / EditorCommands (verbatim)
- `handleGroup` — requires ≥2 selected, `dispatch(linkClips(ids))`.
- `handleUngroup` — requires ≥1, `dispatch(unlinkClips(ids))`.
- `handleRenderInToOut` — dispatches `PREVIEW_RENDER_IN_TO_OUT_EVENT` with
  mark-derived `{fromMs,toMs}` (min/max for both marks).
- `openRename`/`confirmRename` — trims value; if non-empty and changed,
  `dispatch({type:"UPDATE_CLIP", payload:{clipId, name:v}})`.
- `openSpeedDialog`/`confirmSpeed` — `rate = details.playbackRate ?? 1`,
  `durationMs = display.to - display.from`; clamps
  `Math.max(0.1, Math.min(4, Number(speedValue)||1))`; `dispatch(setPlaybackRate(clipId, clamped))`.
- `applyScale(mode)`: source dims from clip details or uploads; fallback
  `1920/1080`; sequence canvas fallback `1920/1080`;
  `sCover = max(canvasW/srcW, canvasH/srcH)`, `sContain = min(...)`;
  `dispatch(updateTransform(cid,{scaleX:s, scaleY:s, x:0, y:0}))`.
- `onClear` → `DELETE_CLIP` with `[id]`.
- `onRippleDelete` → regions from marks (both present and unequal) else >1
  selection else single clip; `requestAnimationFrame(() => doRipple(captured))`.
- `onToggleEnable` → for clip and linked ids (`getLinkedClipIds`), `UPDATE_CLIP`
  with `details:{enabled: newEnabled}`.
- `onToggleLink` → `unlinkClips`/`linkClips(selection)` if ≥2 selected.
- `onLabel(color)` → `setClipLabel(clipId, color || undefined)` for each selected.
- `onSelectTrackClips` → `setSelection(track.clipIds)`.
- `onAddTrack` → `window.dispatchEvent(new CustomEvent("opentrackmodal"))`.
- `onRotoscope` → raw `SET_SELECTION` + `setRotoscopePanelOpen(true)` + attempt
  `window.__panelToggleAnimated?.("rotoscopePanel")`.
- `onMerge` → `mergeClips(sel)` only if exactly 2 selected; `onUnmerge` → `unmergeClip(id)`.
- `isGrouped` — ≥2 ids all sharing first clip's `linkGroupId`.
- `isMergeable` — exactly 2 selected, same `trackId` and `type`, touching
  `first.display.to === second.display.from`, and (for video/audio) no
  `appliedEffects` on either.
- `isUnmergeable` — clip `isMerged && appliedEffects.length === 0`.
- Modals rendered: `AutoCutSilencePanel`, `RippleDeletePreviewPanel` (when
  `ripplePreview && rippleProject`), `RenameDialog`, `SpeedDialog`.

---

## 16. `preview-render-bar.tsx` — render-status strip (152 lines)

- `BAR_HEIGHT = 3`, `ROW_HEIGHT = 3`.
- `PREVIEW_RENDER_BAR_COLORS`: ready `#10b981` (emerald "green bar"), rendering
  `#f59e0b`, queued `rgba(245, 158, 11, 0.5)`, stale `#0ea5e9`, failed `#ef4444`,
  cancelled `#ef4444`, missing `rgba(255, 255, 255, 0.05)`, unknown same.
  `segmentColor(state)` falls back to `unknown`.
- Canvas: DPR-correct bitmap reallocated only on width/DPR change;
  `canvas.width = width*dpr`, `canvas.height = ROW_HEIGHT*dpr`, style width/height
  in CSS px; `setTransform(dpr,0,0,dpr,0,0)`; `clearRect`.
  Inert when `!status || !status.enabled || status.segments.length === 0` → zero pixels.
- Per segment: `x0 = frameToPx(seg.startFrame, fps, pixelsPerMs, scrollLeftVal)`,
  `x1 = frameToPx(seg.endFrameExclusive, ...)`; skip offscreen; clamp/round;
  `fillRect(clamped0, 0, clamped1-clamped0, BAR_HEIGHT)` with `segmentColor(seg.state)`.
- Container: `relative shrink-0 bg-[#0E0E12]`, `height: ROW_HEIGHT`, `minWidth: 0`,
  `overflow:"hidden"`; inner `absolute inset-0`; canvas class `block`;
  title `status?.enabled ? `Preview cache: ${readyFrames}/${knownFrames} frames ready` : "Preview cache disabled"`.
- `readyFrames`/`knownFrames` sums of `totalFrames`. Off-shell status null → strip has no colored pixels (zero-height visually).

---

## 17. `timeline-geometry-hook.ts` — layout math (135 lines)

- `displayTracks`: when preview active/collapsing/affordance, splices a virtual lane
  `{ id: PREVIEW_TRACK_ID, type: kind, group: kind, name: identity?.name ?? (kind==="audio"?"A?":"V?"), locked:false }`.
  Video ghost spliced after last video lane (paints on top); audio ghost after last
  audio lane, or after last video lane if none, or unshifted for video with no lanes.
- `timelineInnerHeight`: for each group add `GROUP_SEPARATOR_HEIGHT` when `groups > 0`,
  then `(segmentHeights[group] ?? 36) * gt.length`; returns `Math.max(total, 200)`.
- `trackPositions`: `y = 0`; each later group adds 4px separator; per track
  `pos.set(track.id, y); y += getTrackHeight(group)`.
- `trackInfoById`: `{ group, height: getTrackHeight(group), locked: track.locked || false }`.
- `clipById`: map of all clips.
- `maxTime = Math.max(naturalEndMs > 0 ? naturalEndMs : sequenceDuration > 0 ? sequenceDuration : 10000, 10000)`.
- `timelineWidth = Math.max(maxTime * pixelsPerMs, 1000)`.
- Comment: leaving separators out of height "shortened the canvas and left the
  last lane's clips unclickable in the overflow area."

---

## 18. `timeline-drop-helpers.ts` — hit-testing & drop handlers (383 lines)

### 18.1 Constants/validators
`TRACK_HEIGHT=36`, `TRACK_LABEL_WIDTH=140`, `GROUP_SEPARATOR_HEIGHT=4`;
`FILE_TYPE_TO_TRACK_GROUP`, `TRACK_GROUP_HOVER_COLOR` (§1.2).
- `getTrackGroupForFileType(type)` fallback `"video"`.
- `isTrackValidForFileType(trackGroup, fileType)` → strict equality of required group.
- `getFileTypeFromDrag(dragData)`: null → `"video"`; `mediaType`; `type==="track-item"`→
  `fileType||"video"`; else `type||fileType||"video"`.
- `getDragTiming`: duration precedence `durationMs` > `duration*1000` > `display.to*1000` > `5000`;
  calls `resolveMediaInsertionRange` for source in/out and placed duration.
- `getTrackGroups`: same grouping order/reversal as §7.2.

### 18.2 Hit testing
- `detectTrackFromMousePosition(clientY, timelineElement, displayTracks, segmentHeights)`:
  `trackAreaTop = rect.top` (+ `50` fallback when no scroll container),
  `scrollTop`, `relativeY = clientY - trackAreaTop + scrollTop`;
  walks groups adding 4px separator after first, `trackHeight = segmentHeights[group] ?? 36`;
  returns `{trackId, trackGroup}` where `relativeY ∈ [cumulativeY, cumulativeY+trackHeight)`.
- `resolveLiveTrackInfo`: prefers nearest `[data-track-id]` lane (excluding
  `PREVIEW_TRACK_ID`), else falls back to `detectTrackFromMousePosition`.
- `resolveTimelineContent`: `contentRef.current ?? querySelector("[data-timeline-content]") ?? timelineElement`.

### 18.3 Drop handlers / commands
- `handleTransitionDrop`: filters video clips (`type !== audio && !== transition`)
  sorted by `display.from`; `x = clientX - rect.left + timelineScrollSync.get()`,
  `dropTimeMs = x>0 ? pxToMs(x,pixelsPerMs) : 0`; `kind = dragData.kind||id||"cross-dissolve"`;
  `transDurationMs = (dragData.duration||1)*1000`; skips disabled transitions;
  finds nearest junction within `3000` ms → `applyTransition(outgoing.id, incoming.id, kind, transDurationMs)`;
  else nearest clip edge within `3000` ms → `applyTransition(edgeClip.id, null, ...)`;
  non-visual targets → `toast.error("Transitions apply to video or image clips only")`.
- `handleEffectDrop`: finds clip at drop time (hovered lane first, then any);
  missing → `setDropError("Drop the effect onto a clip")`.
  Audio effect requires `getAudioEffectDef(kind)` status not `stub`/`analysis` and
  uses `defaultAudioParams(def)`; video effect uses `getEffectDef(kind)` controls'
  `default` values. Failure → `setDropError(`Cannot apply "${kind}" to this clip`)`.
  `pickApplyTargetClip(...)` with `preferredType` audio/video; dispatches raw
  `{type:"APPLY_EFFECT", payload:{clipId, effect:{id:newEffectId(kind), kind, params, enabled:true}}}`
  and `{type:"SET_SELECTION", payload:{clipIds:[clipId]}}`.

---

## 19. Scroll containers & synchronization (cross-file)

- **Horizontal scroll owner**: `timelineRef` div in `timeline.tsx`
  (`className="flex-1 min-w-0 overflow-auto relative"`, `data-timeline`). Its
  `scrollLeft` is the single source for all time→pixel surfaces.
- **`ScrollAwareOverlay`** wraps `Playhead` and `Ruler`, passing live `scrollLeft`
  so both stay pixel-locked while scrolling; playhead overlay is in a
  `pointer-events-none z-30` absolute layer above the scroll container.
- **`useRafScrollSync(scrollContainerRef, drewScrollLeftRef, draw)`** is used by
  `ruler.tsx` and `preview-render-bar.tsx`: reads actual `scrollLeft` at rAF
  cadence, redraws canvases without React re-render; DPR/width change triggers
  bitmap reallocation only.
- **`useTimelineScrollSync({ timelineRef, trackHeadersRef, zoom, tracks, segmentHeights })`**
  in `timeline.tsx` keeps the left track-header column vertically aligned with
  the lane canvas. **`timelineScrollSync`** module is written by pan flush and
  read by transition/effect drop hit-testing (`timelineScrollSync.get()`).
- Ruler seek reads `scrollContainerRef.current.scrollLeft` at seek time (not the
  prop) to avoid lag; lane seek reads `container.scrollLeft` directly.
- Playhead overlay offset is `-scrollLeft`; non-overlay playhead uses absolute
  position inside the wide content.
- Marker pins layer shifts by `marginLeft: -scrollLeft`.
- Vertical: `timelineInnerHeight` and `trackPositions` both add 4px per group
  separator so headers/lanes/geometry agree.

---

## 20. Default / empty state (verbatim values)

- No tracks → centered text `"No tracks yet. Add media to create tracks."`
  (`text-muted-foreground text-sm`, `absolute inset-0 flex items-center justify-center`).
- `timelineWidth` minimum `1000` px; `timelineInnerHeight` minimum `200` px.
- Track label gutter default `140` px; `TRACK_HEIGHT` / default lane height `36`
  px (`64` in audio-only mode); group separator `4` px.
- Ruler visible by default (`showRulers = true`), height `28` px (0 when collapsed).
- Snap enabled by default (`localSnapEnabled = true`); `activeTool = "select"`;
  playhead `0`; markIn/markOut `null`; selection empty; zoom state default `0.1`
  in Ruler; `fps || 30`.
- Preview render bar draws nothing unless native status is enabled with segments;
  `ready: #10b981`, etc.
- Transition minimum duration on resize `100` ms; minimum visual width `8` px.
- Clip minimum rendered width `2` px; `isVerySmall` threshold `8` px; label only
  at width ≥ `40` px; trim handles only at width ≥ `8` px with select/rippleEdit
  (or audioTool `move`).
- Drop fallback media duration `5000` ms; transition snap tolerance `3000` ms;
  auto-caption clip duration fallback `2000` ms; text clip `5000` ms.
- Spectrogram fallback canvas `#08090C` with `"No PCM data"`; waveform returns
  `null` when no samples; InteractiveWaveform empty peaks → zero-length Float32Array.

---

## 21. Consolidated EditorCommand / event index

EditorCommand creators & raw command types dispatched across the read set:
`setSelection`, `setPlayhead`, `setZoom`, `setPlaying`/`setEnginePlaying`,
`setMarkIn`, `setMarkOut`, `addClip`, `deleteClips`, `cloneClip`, `clearAll`,
`removeTrack`, `addTrack`, `updateTrack`, `updateTransition`, `removeTransition`,
`applyTransition`, `linkClips`, `unlinkClips`, `mergeClips`, `unmergeClip`,
`setClipLabel`, `setRotoscopePanelOpen`, `setPlaybackRate`, `updateTransform`,
`selectClip`, `guardedSplitClip` (split-guard wrapper), `setClipboard`/`getClipboard`
(clipboard module, not an EditorCommand).
Raw `{type, payload}` commands: `DELETE_CLIP`, `UPDATE_CLIP`, `SET_SELECTION`,
`ADD_MARKER` (timeline.tsx header callback), `APPLY_EFFECT` (drop helpers).

Custom window events: `toggle-rulers`, `opentrackmodal`, `opendeletetrackmodal`,
`PREVIEW_RENDER_IN_TO_OUT_EVENT`.

Native transport/audio drivers invoked: `driveNativeTransport` with types
`seek` (origins `timelineClick`, `ruler`, `rulerDrag`, `rulerClick`, `playheadDrag`),
`play`, `pause`, `stepFrames` (±1); `driveNativeAudio` with `seek`, `play`, `pause`;
seek-session helpers `beginNativeSeek`, `finishNativeSeek`, `noteNativeSeek`,
`noteUserSeekCommitted`, `finishNativeSeekSession`, `refreshNativePreviewNow`.

Native content/persistence bridge: `nativeContentRouter` (`copyToClipboard`,
`pasteFromClipboard`, `batchBegin`, `batchEnd`, `batchCancel`, `dispatch`),
`nativePersistenceClient.getProject`, `hydrateFromNativeProject`,
`nativeWaveformClient.readAudioBytes`, `placeMediaDrop`, `prepareMediaDrop`.

---

## 22. Conversion-critical notes (no loose summarization)

1. **Two rulers of truth are deliberately unified** — `TIMELINE_RULER_HEIGHT = 28`
   is canonical; `playhead.tsx` retains only a dead `CACHE_BAR_H = 4`.
2. **Playhead `left` is imperatively owned** — a GPUUI port must not put `left`
   in React style or it will fight the store writer (per-file comment).
3. **All seeks are synchronous multi-leg** (engine store + native transport +
   native audio) with rAF-throttled move + exact release commit; late throttled
   samples are explicitly dropped to avoid re-pausing playback.
4. **Waveform samples are normalized with a manual loop** because Remotion's
   `Math.max(...array)` overflows V8 for large counts (`normalize:false`).
5. **Spectrogram frequency axis is logarithmic 20 Hz→16 kHz**, with capped
   Nyquist and a 7-stop deep-navy→white dB ramp.
6. **Clip type colors are Tailwind utility strings** (e.g.
   `bg-[#8B6FE8]/25 border-[#A78BFA]/40 text-[#C9B8FA]`); label colors are raw
   hex with `D0` alpha suffix on clip background (`${labelColor}D0`).
7. **Selection visual language**: `borderWidth 1.5px` +
   `borderColor rgba(230,230,236,0.85)` + inset top highlight + `zIndex 5`;
   snap boundary adds `ring-[1.5px] ring-white`; disabled clips `opacity 0.35`.
8. **Track control widths** are tiny: icons `12px`, solo text `16px` wide at
   `9px` font, header row `10px` horizontal padding — GPUUI equivalents must
   preserve these exact hit areas.
9. **Batch gestures** (paste, add/delete tracks, caption generation, transition
   resize) wrap one local `beginBatch/endBatch` and one native
   `batchBegin/batchEnd` pair — do not split into per-item commands.
10. **Out-of-scope but referenced** (not read, so not inventoried):
    `timeline-header-toolbar.tsx`, `timeline-track-headers-column.tsx`,
    `timeline-clip-interactions.tsx`, `timeline-drag-session.tsx`,
    `timeline-scroll-sync-hook.ts`, `timeline-ruler-overlay.tsx`,
    `track-preview-lane.tsx`, `scroll-sync.ts`, `time-scale.ts`,
    `lib/timeline-math.ts`, `audio-range-overlay.tsx`, `timeline-dialogs.tsx`,
    `context-menu.tsx`, `add-tracks-modal.tsx`, `delete-track-modal.tsx`,
    `auto-cut-silence-panel.tsx`, `spectrogram-fft.ts`, `audio-data-loader.ts`.
    Their constants/handlers are **not** claimed here.
