# React editor layout — measured ground truth for the GPUI port

Every value below was read from the React/TypeScript source of the **Edit** workspace
in `apps/editor-ui/src/features/editor/`. Nothing in this file is inferred from a
screenshot or chosen for convenience. The GPUI port must match these values; where
the current GPUI code differs, the GPUI code is wrong.

Source files (all paths relative to `apps/editor-ui/src/features/editor/`):

| Source | Governs |
|---|---|
| `editor.tsx` | top-level workspaces and outer 3-column split |
| `layout/editor-areas.tsx` | center vertical split + timeline internals |
| `layout/sidebar-panels.tsx` | left/right sidebars, panel wrappers |
| `layout/resizable-panel-wrapper.tsx` | double-click expansion chrome |
| `layout/use-panel-fullscreen-animation.ts`, `panels/panel-expand-animation.ts` | expanded rect math |
| `panel-visibility-context.tsx` | the nine panels and their defaults |
| `layout/genie-panel.tsx` | min-size percentage, `data-genie-panel` |
| `navbar.tsx`, `menu-bar.tsx` | navbar and Window menu |
| `panels/source-control-panel.tsx` | Source Monitor |
| `panels/project-panel.tsx` | Project/Media panel |
| `panels/transition-panel.tsx` | Keyframe Panel (top-right) |
| `panels/effect-controls-panel.tsx`, `effect-controls/effect-controls-inner.tsx` | Effect Controls |
| `panels/keyframe-editor-strip.tsx`, `panels/keyframe-strip-ruler.tsx` | Keyframe Editor strip |
| `panels/video-scopes-panel/part_01.tsx` | Video Scopes floating window |
| `media-toolbar.tsx`, `editing-toolbar.tsx` | timeline toolbars |
| `timeline/timeline.tsx`, `ruler.tsx`, `header.tsx`, `timeline-header-toolbar.tsx`, `timeline-tracks-layer.tsx`, `timeline-track-headers-column.tsx`, `playhead.tsx`, `timeline-constants.ts`, `timeline-geometry-hook.ts`, `timeline-scroll-sync-hook.ts` | timeline |
| `engine/time-scale.ts` | zoom → pixels-per-second |

Colors come from `globals.css`: `.studio-shell` bg `#101014` text `#E6E6EC`;
`.studio-panel` bg `#17171C` border `#34343E`; `.studio-panel-muted` bg `#141419`
border `#2E2E37`; `.studio-tabbar` bg `#1B1B21` border `#34343E`.

---

## 1. Workspaces and outer shell (`editor.tsx`)

`studio-shell flex h-screen flex-col overflow-hidden bg-background`.
Navbar is a sibling above a `flex flex-1 min-h-0 overflow-hidden z-0 pt-2` root —
**8px top padding** (`pt-2`) above the panel group.

Four workspaces: `edit`, `color`, `audio`, `agenting`. The GPUI port currently
only implements `edit`; the others are full-screen distinct workspaces and are
out of scope for the Edit-shell parity pass but must not be faked.

Edit workspace outer `ResizablePanelGroup direction="horizontal"`:

| Panel | id | defaultSize | minSize | present when |
|---|---|---|---|---|
| Left sidebar | `left-sidebar` | 25 | `useMinSizePx(300)` → `min(40, 300/vw*100)` % | `sourceMonitor \|\| projectPanel` |
| handle | — | `w-2` = **8px** | — | between left and center |
| Center | `center-area` | 55 | 20 | always |
| handle | — | `w-2` = **8px** | — | between center and right |
| Effect Controls | `effect-controls` | 20 | 10 | `effectControls` |
| AI chat | `ai-chat` | 24 | 15 | `aiChat` (default off) |

The **handles are 8px, not 2px**. The GPUI gap of 2px is wrong.

## 2. Center area (`layout/editor-areas.tsx`)

Vertical `ResizablePanelGroup`:

| Row | id | defaultSize | minSize |
|---|---|---|---|
| top | `center-top` | 60 | 10 |
| handle | — | `h-2` = **8px** | — |
| timeline | `timeline` | 40 (100 if top hidden) | 10 |

Top row is horizontal: `preview` defaultSize **100 if no keyframePanel else 70**,
minSize 20; handle `w-2` = 8px; `keyframePanel` defaultSize **30**, minSize 10.

Program Monitor label: `absolute left-3 top-2` = **left 12px, top 8px**,
`text-[11px] font-medium text-foreground/90`, text **"Program Monitor"**.
The GPUI label "Preview" at 10px is wrong on both text and position.

Timeline panel internals: `MediaToolbar` (full width) → row of `EditingToolbar`
(tool rail) + timeline → optional `<KeyframeEditorStrip>`.
A `w-1.5` = **6px** `cursor-col-resize` edge overlay sits at the right of the
timeline lane area.

## 3. Panels (`panel-visibility-context.tsx`)

Nine booleans, defaults:

```
sourceMonitor true, projectPanel true, effectControls true, preview true,
keyframePanel true, timeline true, videoScopes false, rotoscopePanel false,
aiChat false
```

Window menu (right-aligned checkmark, stays open on toggle) exact order:
`Workspace ▸` (Editing / Agenting / Color / Effects* / Assembly* / Audio /
Learning* / — / Reset to Saved Layout*), then `Source Monitor`, `Project Panel`,
`Preview`, `Effect Controls`, `Keyframe Panel`, `Timeline`, `—`, `Video Scopes`,
`—`, `Rotoscope Panel`, `—`, `Browser`. (`*` = disabled.)

The top-right panel is **`keyframePanel`** and its content is `TransitionPanel`.
The GPUI name "Transition" is only the first tab, not the panel identity.

## 4. Navbar (`navbar.tsx`) — h-12 = 48px

CSS grid `320px | 1fr | 320px`, `px-3` = 12px.

- Left: logo 32×40, title **"Octavius Studio"** `text-[14px] font-semibold`,
  undo/redo 36px icons visible only at ≥2xl.
- Center: menu bar (`File Edit Clip Sequence Markers Graphics & Titles View Window Help`),
  1×20px divider with `mx-2`, then workspace pill group:
  `Edit` (Pencil), `Agenting` (Sparkles), `Color` (Palette), `Audio` (AudioWaveform),
  each 12px text, `px-3 py-1.5`, 6px radius; active `bg-primary/15 text-primary`.
- Right: optional VCS cluster, **Agent X** button (32px tall, 12px text),
  **Export** button (32px tall, bg `#A78BFA`, text `#1B1430`, 13px, 16px h-pad).

The GPUI navbar says **"Download"** and has a single cycling pill — both wrong.
It must say **"Export"** and show all four workspace pills.

Menu header buttons: `px-2.5 py-1 text-[11px]`; open = `bg-white/15 text-white`.
Dropdown: `min-w-[260px]`, `py-1`; rows `px-3 py-1.5 text-xs`, checkmark 12px
`text-primary` on the **right**.

## 5. Source Monitor (`panels/source-control-panel.tsx`)

```
studio-panel flex flex-col h-full overflow-hidden
  header:     flex items-center justify-between px-3 py-1.5 border-b
              text "Source: {name | No clip selected}" text-[11px]
  media:      relative flex-1 bg-black/55 flex items-center justify-center
              min-h-[120px] px-3 py-3
              empty: Film w-8 h-8 opacity-25 + "Select a media asset to open in Source" text-[10px]
  timecode:   px-3 py-1.5 border-t
              grid-cols-[1fr_auto_1fr] gap-2 mb-1
              left/right text-[10px], center text-[16px]
              no source → "--:--:--:--" in all three (muted/40)
  scrubber:   relative h-6 (24px) bg-[#18181D] rounded-full, border, ticks, playhead
  frame row:  flex justify-between mt-0.5, text-[9px]: "0" / "Frame -- / --" / "--"
  transport:  flex justify-center gap-1 px-2 py-1.5 border-t
              buttons h-7 w-7 (28px): [ | SkipBack | Play/Pause | SkipForward | ]
              separators w-px h-4 mx-0.5; volume, video-icon, mute (h-6 w-6)
```

GPUI currently shows "Drop media here" with a large square glyph and
`00:00:00:00` / `0 … 0`. Both must change to the exact strings above.

## 6. Media / Project panel (`panels/project-panel.tsx`)

Tab bar (auto height): **Media**, **Effects** (2 tabs), `py-2 text-[11px]`,
active bottom border 2px `border-primary`.

Media toolbar: `gap-1.5 px-2 py-2 border-b border-border/30`;
search `h-8 rounded-md pl-8 text-[12px] bg-[#202027] border-[#34343E]`,
placeholder **"Search assets…"**; buttons **Import** and **Record** (label only
at ≥xl) `px-2.5 py-1.5 text-[11px]`; view toggles 32×28 List/Grid.

Empty state: Upload `w-6 h-6` opacity 40; **"Import media to get started"**
`text-[12px] font-medium`; **"Videos, images and audio — or drag files anywhere
in this panel."** `text-[11px] max-w-[220px]`; button **"Import media"**
`h-7 px-3 bg-[#A78BFA] text-[#1B1430]`.

Footer: **Create New** `h-? px-3 py-2 w-full rounded-md bg-[#202027] border-[#34343E]`
with `Plus w-3.5`. Create menu: **Folder**, **Adjustment Layer**, **Color Matte**.

GPUI currently shows "Import videos, images, and audio to get started." and
"Click to import" — both wrong.

## 7. Effect Controls (`sidebar-panels.tsx` + `effect-controls-inner.tsx`)

Four tabs, in order: **Effect Controls**, **Text**, **Subtitle**, **Recording**.
Tab bar `h-9` = **36px**, `px-1`, `text-[10px]`. GPUI has only three tabs.

Empty state (no clip): `Clock w-4 h-4 opacity-40` +
**"Select a clip to see properties"** `text-[9px]`.

Panel root: `flex flex-col h-full`, padding `0 8px`, gap 2px, font 10px,
line-height 12px. Header `px-1.5 py-1.5 border-b border-border/35`: clip name
10px + type badge 9px. Body `flex-1 overflow-y-auto overflow-x-hidden no-scrollbar`.

`PropertyRow`: label `w-[72px] text-[10px] text-muted-foreground/80`, slider
`h-0.5` (2px), numeric `w-[52px]`, unit `w-6` 9px, reset `RotateCcw w-2`.
Section order: Colormatte → Motion → Opacity → Adjustments → Audio → Crop →
Applied Effects → Clip Info.

## 8. Keyframe Panel (top-right) (`panels/transition-panel.tsx`)

Tabs, exact order and labels: **Transitions**, **Keyframes**, **Curve**
(10px, `h-9` = 36px bar). Default **Transitions**.

Transition browser empty/browse body is `AdoptedTransitionBrowser` — a searchable
list of groups. Transition edit view header `h-12` = 48px; body
`min-h-0 flex-1 overflow-y-auto`. Placement control labels: **Start / Center /
End** (3-column, `h-7`); **Duration** (numeric `w-[76px]`); **Motion** →
**Easing** options `Linear`, `Ease In`, `Ease Out`, `Ease In Out`, `Ease In Out Cubic`;
**Reverse direction**; **Advanced controls (N)** collapsed by default.

## 9. Timeline (`timeline/*`)

Constants:

```
TIMELINE_RULER_HEIGHT = 28
TRACK_HEIGHT = 36
TRACK_LABEL_WIDTH = 140
GROUP_SEPARATOR_HEIGHT = 4
DEFAULT fps = 30
zoomToPixelsPerMs(zoom) = zoom / 10  → default zoom 0.1 = 10 px/sec
timelineWidth = max(maxTime*ppm, 1000)
timelineInnerHeight = max(Σ lane heights + 4*(groups-1), 200)
```

**Header (`timeline-header-toolbar.tsx` + `header.tsx`):** fixed 50px header +
fixed **24px quick bar** (snap Magnet then marker Bookmark, `p-1 gap-1`).
Header buttons: Clear (XCircle), Delete, "Split at Playhead" (Scissors),
Duplicate (Copy), "Generate Captions" (Captions), labels hidden below 1100px.
Center transport: prev/play/next, `[` / `]`, timecode `HH:MM:SS:FF` min-width 82px,
duration, `Frame N`. Right zoom: ZoomOut, range slider `w-14`, ZoomIn, Fit.

GPUI header is 40px with glyph buttons and `MM:SS` timecode — wrong.

**Ruler:** 28px canvas. Minor interval from ladder
`[0.01,0.02,0.05,0.1,0.25,0.5,1,2,5,10,15,30,60]` chosen so spacing ≥7px;
label interval ≥72px; label color `#B9B9C4`, `10px Inter`; major line y=14→28
`rgba(255,255,255,0.22)`, medium y=18→28 `0.10`, minor y=21→28 `0.05`.
Labels are `HH:MM:SS:FF` (`00:00:00:00`, not `00:00`).
Ruler is **outside** the scroll container and redraws from live `scrollLeft`.

**Lanes:** single `overflow-auto` scroller (`data-timeline`) in the right pane;
the 140px track-header column is a fixed sibling (not sticky) whose `scrollTop`
is mirrored programmatically. Groups order `subtitle, text, video, audio`;
non-audio groups reversed. Lane height 36, group separator 4. Clip height
`laneHeight - 1`.

**Playhead:** `#EF4444`, 1px line + 12×10 diamond at top, root 14px wide with
`translateX(-6px)`, `left = round(timeMs*ppm*100)/100 - scrollLeft`. Lives in an
overlay above the scroller (`z-30/50`). GPUI uses a 1.5px line and no diamond.

**Scroll sync:** one external `scrollLeft` store; ruler/markers/playhead read it;
playhead follows at 75% viewport and re-centers at 25%; zoom preserves the
viewport-centre time anchor; wheel with both deltas locks to the dominant axis.

## 10. Media toolbar (`media-toolbar.tsx`)

Bar `py-2 px-2 gap-2 bg-[#0d0e0f]/95 border-b border-border/30`; inner centred
`gap-2 px-4`. Buttons are **32×32px**, `rounded-lg`, bg `#1B1B22`,
border `rgba(255,255,255,0.06)`, colour `#9A9AA3`, 14px icons:

`Upload`, `Type`, `Video`, `Captions`, `Images`, `Audio`, `Snapshot`,
`Volume` (dynamic), `AudioWaveform` (Waveform), `Diamond` (Keyframes).

The last button toggles the Keyframe Editor strip. The GPUI media toolbar is a
different set of glyphs and must be replaced.

## 11. Editing toolbar / tool rail (`editing-toolbar.tsx`)

Rail `w-11` = **44px**, `py-2 px-0.5`, bg `#141419`, right border `#2E2E37`.
Buttons **32×32px**, `rounded-lg`, active bg `#292932` + 1px ring
`rgba(167,139,250,0.4)`, 16px icons. Tools in order:

1. `select` MousePointer2 (V)
2. `trackSelect` List (A)
3. `rippleEdit` ArrowRightLeft (B)
4. `razor` Scissors (C)
— separator before #5 —
5. `pen` Pen (P)
6. `rectangle` Square (R)
— separator before #7 —
7. `hand` Hand (H)
8. `text` Type (T)

Separators: `h-px w-5 bg-white/10 my-0.5` (20×1px). GPUI currently puts
separators before indices 5 and 7 — off by one — and uses text glyphs.

## 12. Keyframe Editor strip (`keyframe-editor-strip.tsx`)

Numeric constants:

```
LEFT_COL_PX = 176
MIN_HEIGHT = 150, MAX_HEIGHT = 320, DEFAULT_HEIGHT = 210
HEADER_H = 30, LANE_H = 26, RULER_H = 22
pxPerSecond default 150, clamp [20, 1400]
```

Root `flex-none border-t border-[#2E2E37] bg-[#141419] flex flex-col`,
height `min(stateHeight, 42%)`. 5px drag handle with a 3×40px pill.
Header 30px: Diamond 12px, "Keyframe Editor" 9px uppercase, dot, clip name,
buttons 24×24 (prev, +, next, trash), timecode 10px, zoom buttons, X close.
Body `overflow-auto`; ruler 22px sticky with "Tracks" label in the 176px
gutter; lanes 26px with sticky 176px property button (Diamond 10px).
Playhead 1px purple line at `176 + playhead*(pps/1000)`.

GPUI's strip is 96px with three fake lanes and no ruler — wrong on every value.

## 13. Video Scopes (`panels/video-scopes-panel/part_01.tsx`)

**Floating `position: fixed` window** (not a dock overlay), initial **(80, 80)**,
**600×500px**, min **300×250px**, z-100, bg `#111214`, `rounded-lg`, shadow-2xl.
Title bar `px-3 py-1.5` (~24px): Move 12px + **"Video Scopes"** 12px; Settings
and X buttons 14px icons with `p-1`. Optional settings bar: Layout select with
**2×2 Grid / Horizontal / Vertical / Single**; toggles "Waveform (Luma)",
"RGB Parade", "Vectorscope YUV", "Histogram" (last off by default).
Scope card headers: Waveform/Luma, RGB Parade, Vectorscope/YUV, Histogram.
Grid gap/padding 6px. Bottom-right resize grip 16×16.

GPUI's 288×214 overlay at (70,24) is invented — replace with the real window.

## 14. Double-click expansion (`resizable-panel-wrapper.tsx`, `panel-expand-animation.ts`)

Floating ids: `sidepanel`, `timeline`, `scene`, `source`, `project`.
Non-floating ids (e.g. `effectControls`) use `fixed inset-0`.

Expanded rect for floating panels:

```
maxW     = 800 (timeline 1440), sideMargin = 56 (timeline 32)
maxH     = 700, vMargin = 120
w = min(maxW, max(360, vw - sideMargin))
h = min(700, max(320, vh - 120))
left = (vw - w)/2
top  = max(48 + 12, (vh - h)/2)
```

Scrim `fixed inset-0 bg-black/40 backdrop-blur-[6px]`; close button at
`absolute top-2 right-2`. Flight 420ms `cubic-bezier(0.16,1,0.3,1)`.
Double-click toggles; Escape closes.

GPUI expands the panel to fill the entire workspace with no scrim — wrong.
