# All About the Front End

**Complete, pixel-accurate description of the Octavius Studio editor UI**
(the TypeScript / React / Next.js frontend that is wrapped by Tauri — *not* the GPUI frontend).

## Volumes in this folder

| Volume | File | What it contains |
|---|---|---|
| **1 — Geometry (this file)** | `ALL_ABOUT_FRONTEND.md` | Screen sizes, every panel's exact position/size/z-index, default vs hidden panels, split handles, control geometry table, sync map, evidence index, caveats |
| **2 — UX & Interactions** | `UX_AND_INTERACTIONS.md` | Default vs **expanded** panel forms, button appearance/icons/gradients/animations, all 9 menus + submenus, all context menus, every dialog, markers, shortcuts, state graphs |
| **3 — Effects** | `EFFECTS_CATALOG.md` | All 122 video / 45 audio effects, 112 transitions, 12 animations, 10 custom panels with every control, shared control math, applied-effects stack, masks, keyframes, presets, interconnections |
| **4 — Captions, Recording & Dialogs** | `CAPTIONS_RECORDING_AND_DIALOGS.md` | Auto Caption modal + pipeline, Subtitle/Text/Screen-Recording tabs, Add/Delete Track, marker editor, Find Clips, every other dialog |
| **5 — Missed items & stubs** | `MISSED_AND_STUBS.md` | What the geometry pass missed, disabled/no-op controls, orphaned components, native-shell-only surfaces, observed quirks, coverage verdict |
| **6 — Image atlas** | `IMAGE_ATLAS.md` | Every screenshot and crop grouped by area, with the exact source rectangle for each crop, plus the list of things that could not be imaged |
| **7 — Autonomous GPUI prompt** | `AUTONOMOUS_GPUI_PORT_PROMPT.md` | Copy-paste prompt for an AI agent to rebuild this exact UI/UX in GPUI + Rust from this folder |
| **8 — Deep UI audit & GPUI gap** | `DEEP_UI_AUDIT_AND_GPUI_GAP.md` | Live audit with real clips: all tabs/sub-tabs/drawers/menus + React ↔ GPUI comparison and refinement backlog |
| **9 — Refinement-to-parity prompt** | `AUTONOMOUS_REFINEMENT_TO_PARITY_PROMPT.md` | In-depth autonomous prompt: honest 25–35% baseline, drift sources, 10 work packages, parity ledger, acceptance gate |

Start here for "where is it / how big is it"; use Volume 2 for "how does it behave";
Volume 3 for "what effects exist"; Volume 4 for captions/recording/modals; Volume 5 for
"what actually works vs. what is a stub".

---

## 0. How this document was made (read this first)

| Item | Value |
|---|---|
| Frontend under study | `apps/editor-ui` (Next.js 16 + React 19 + Tailwind v4 + Radix/shadcn + react-resizable-panels v3) |
| Tauri wrapper | `apps/desktop` — loads `http://localhost:3000` in dev, `apps/editor-ui/out` in production |
| Tauri default window | **1600 × 900 CSS px**, resizable, not fullscreen (`apps/desktop/src-tauri/tauri.conf.json`) |
| Laptop screen actually used while capturing | **1536 × 864 physical px** (taskbar leaves a 1536 × 816 working area) |
| Build used for the captures | `apps/editor-ui/out` static export (mtime 2026-11-21, newer than the layout source files) |
| Measurement method | Live DOM `getBoundingClientRect()` + `getComputedStyle()` over Chrome DevTools Protocol at an exact `deviceScaleFactor = 1`, plus real screenshots via Edge headless and per-panel crops via `System.Drawing` |
| Primary capture | `screenshots/edit-workspace-1600x900-golden.png` (1600 × 900) |
| Laptop capture | `screenshots/laptop-screen-1536x864.png` (1536 × 864) |
| Machine-readable measurements | `measurements/*.json` |

**Source-of-truth rule used:** the running React build is the only truth; the older
`verify/n1-react-golden.png` and the prose in `docs/10_UI_PORT_ATLAS/gpuui_conversion/17_REACT_LAYOUT_GROUND_TRUTH.md`
are useful hints but disagree with the current build in several places (noted in §13).
Every number below was either read from the running DOM or read directly from source
and then confirmed in the DOM.

**Note on web mode vs. Tauri mode:** the captures were taken by serving the exact
static export over `http://localhost:3000`. Because `isNativeShell()` is false there,
native-only actions (importing media into the native store, VCS state, preview frame
delivery, browser-agent host) are inactive or return `null`. Layout, geometry, z-index,
menus, dropdowns, sliders, context menus and panel behaviour are the same code paths
as in the Tauri shell. Anything that needs the native shell is called out explicitly.

---

## 1. The mental picture in words (for someone who cannot see the screen)

Imagine a dark rectangle, **1600 px wide and 900 px tall** (the Tauri window).
Everything is dark charcoal; text is light grey; the accent colour is violet `#A78BFA`.

1. **Across the very top**, a **48 px tall bar** spans the full width (y = 0…47). It is
   the navbar. On its left is the product logo, then the words "Octavius Studio", then
   (on very wide windows) undo/redo. In the middle is a row of nine text menus
   (`File Edit Clip Sequence Markers Graphics & Titles View Window Help`), a thin
   vertical divider, and four pill-shaped workspace buttons (`Edit Agenting Color Audio`).
   On the right are a VCS status cluster (only in the native shell), an **Agent X**
   button and a violet **Export** button.

2. **Below that bar there is an 8 px empty gutter** (y = 48…55), so all working panels
   start at **y = 56** and run to the bottom edge, y = 900.

3. **The working area is split into three vertical columns** with two 8 px dark gutters:
   - a **left column** 396 px wide (x = 0…395),
   - a **middle column** 871 px wide (x = 404…1275),
   - a **right column** 317 px wide (x = 1283…1599).

4. **The left column** is split horizontally into an upper **Source Monitor**
   (396 × 486, top half) and a lower **Project / Media panel** (396 × 338), separated
   by a 16 px drag strip at y = 542…557.

5. **The middle column** is split horizontally into a top row (871 × 497, y = 56…552)
   and a **Timeline** (871 × 331, y = 569…899), separated by a 16 px drag strip at
   y = 553…568. The top row is itself split into the **Program Monitor / Preview**
   (604 × 497, left) and the **Keyframe Panel** (259 × 497, right) by an 8 px gutter at
   x = 1008…1015.

6. **The right column** is one tall **Effect Controls** panel (317 × 844) with a
   36 px tab strip at its top (`Effect Controls | Text | Subtitle | Recording`).

7. **Inside the Timeline**, a 49 px media toolbar runs along its top (10 square buttons),
   then a 44 px vertical tool rail runs down its left side (8 square tools), then the
   timeline header, ruler, track headers and clip lanes fill the rest.

8. **Floating above everything** (only when asked for) are: a 600 × 500 **Video Scopes**
   window at (80, 80) with z-index 100; a 1180 × 820 **Rotoscope** window anchored at
   (396, 924); a 220 px-wide **context menu**; an expanded-panel scrim at z-index 9998
   and the expanded panel at z-index 9999; and modal overlays at z-index 10060+.

That is the picture. The exact numbers follow.

---

## 2. Screen sizes and coordinate systems

### 2.1 Tauri default (the design target) — 1600 × 900

| Region | x | y | width | height | Notes |
|---|---:|---:|---:|---:|---|
| Whole viewport / `.studio-shell` | 0 | 0 | 1600 | 900 | `position: relative`, `z-index: 1`, bg `#101014` |
| Navbar | 0 | 0 | 1600 | 48 | `position: relative`, `z-index: 200`, bg `#17171C` |
| Layout root (`[data-genie-layout-root]`) | 0 | 48 | 1600 | 852 | `z-index: 0`, `padding-top: 8px` → panels begin at y=56 |
| Left column | 0 | 56 | 396 | 844 | 25% of the 1584 px available after the two 8 px handles |
| Handle (left ↔ centre) | 396 | 56 | 8 | 844 | horizontal drag handle |
| Centre column | 404 | 56 | 871.2 | 844 | 55% |
| Handle (centre ↔ right) | 1275.2 | 56 | 8 | 844 | horizontal drag handle |
| Right column | 1283.2 | 56 | 316.8 | 844 | 20% |

Percentages come from `editor.tsx`: `defaultSize = 25 / 55 / 20`; handles are
`w-2` = 8 px.  `(1600 − 16) × 0.25 = 396`, `× 0.55 = 871.2`, `× 0.20 = 316.8`.

### 2.2 Laptop screen actually used — 1536 × 864

| Region | x | y | width | height |
|---|---:|---:|---:|---:|
| Whole viewport | 0 | 0 | 1536 | 864 |
| Navbar | 0 | 0 | 1536 | 48 |
| Left column | 0 | 56 | 380 | 808 |
| Centre column | 388 | 56 | 836 | 808 |
| Right column | 1232 | 56 | 304 | 808 |
| Source Monitor | 0 | 56 | 380 | 464.92 |
| Project panel | 0 | 536.92 | 380 | 323.08 |
| Centre top | 388 | 56 | 836 | 475.2 |
| Preview | 388 | 56 | 579.59 | 475.2 |
| Keyframe panel | 975.59 | 56 | 248.41 | 475.2 |
| Timeline | 388 | 547.2 | 836 | 316.8 |

The proportions stay 25 / 55 / 20 and every panel keeps `y = 56`; only the absolute
pixels shrink. The minimum width of the left column is
`min(40, 300 / viewportWidth × 100)%` — i.e. at least 300 px, capped at 40%.

### 2.3 The split handles (drag seams)

| Handle | 1600 × 900 rect | Size | Cursor / behaviour |
|---|---|---:|---|
| Source ↔ Project (vertical group) | (0, 542.16) | 396 × **16** | `cursor-row-resize`; nominal `h-2` (8 px) is overridden by the library's `data-[panel-group-direction=vertical]:h-4` variant, so the real handle is **16 px** |
| Left ↔ Centre (horizontal group) | (396, 56) | **8** × 844 | `cursor-col-resize` |
| Preview ↔ Keyframe (horizontal) | (1008.23, 56) | **8** × 496.8 | `cursor-col-resize` |
| Centre-top ↔ Timeline (vertical) | (404, 552.8) | 871.2 × **16** | `cursor-row-resize` |
| Centre ↔ Right (horizontal) | (1275.2, 56) | **8** × 844 | `cursor-col-resize` |

Each `onLayout` dispatches an `editor-panel-layout` window event; resize is therefore
"in sync" with anything listening for that event (e.g. canvas/scene recalculation).

---

## 3. How many panels are there?

Three different counts are useful; all three are correct in their own sense:

| Counting method | Count | What it means |
|---|---:|---|
| Panel visibility flags (`PanelVisibility`) | **9** | `sourceMonitor`, `projectPanel`, `effectControls`, `preview`, `keyframePanel`, `timeline`, `videoScopes`, `rotoscopePanel`, `aiChat`. Defaults: the first six **true**; the last three **false**. |
| DOM `data-panel-id` panels, default Edit workspace | **9** | `left-sidebar`, `sourceMonitor`, `projectPanel`, `center-area`, `center-top`, `preview`, `keyframePanel`, `timeline`, `effect-controls`. (`left-sidebar` and `center-area`/`center-top` are structural containers.) |
| DOM `data-panel-id` panels, AI chat shown | **10** | adds `ai-chat` (default 24%, min 15%) |
| Toolbar/rail strips (not counted as panels) | **3** | navbar (48 px), media toolbar (49 px), editing tool rail (44 px) |
| Conditional overlays/drawers/menus | **8+** | Keyframe Editor strip, Video Scopes window, Rotoscope window, AI chat, 9 navbar menus, export popover, media-toolbar dropdowns, timeline context menu, shortcuts dialog |

`effect-controls` is the parent of four **tabs**, not four panels: Effect Controls,
Text, Subtitle, Recording. The `keyframePanel` has three tabs: Transitions, Keyframes,
Curve. The Project panel has two tabs: Media, Effects.

---

## 4. Z-index map (who sits on top of whom)

| z-index | Element | Purpose |
|---:|---|---|
| `auto` (stacking from parent) | all in-layout panels | normal flow inside `[data-genie-layout-root]` (`z-index: 0`) |
| `1` | `.studio-shell` | root isolation layer (`pc-app-bg { isolation: isolate }`) |
| `5` | selected timeline clip | raises the chosen clip above its lane |
| `10` | moveable `e/w` controls | scene resize handles |
| `20` | "Program Monitor" label | sits above the preview canvas |
| `30 / 50` | timeline playhead / overlays | above the clip lanes |
| `50` | panel selection ring, timeline resize edge, popover dropdowns in toolbars | thin highlight overlays |
| `100` | **Video Scopes floating window** | `fixed z-[100]` at (80,80) |
| `200` | **Navbar** | above all normal panels (so menus are not clipped) |
| `250 / 251` | Export popover / export-type submenu | above the navbar's own stacking context |
| `9998` | expanded-panel scrim | `fixed inset-0 bg-black/40 backdrop-blur-[6px]` |
| `9999` | expanded/floating panel | `fixed`, centred, 1440 × 700 for timeline |
| `10000` | menu header dropdowns (File…Help) and expanded-panel close button | custom menu layer |
| `10001` | timeline clip context menu | `fixed z-[10001] min-w-[220px]` |
| `10010` | media-toolbar volume-slider portal | anchored to the Volume button |
| `10060` | modal overlays (e.g. Keyboard Shortcuts) | `fixed inset-0 bg-black/40` |
| `10000` (Moveable) | `designcombo-scene-moveable .moveable-control` from `globals.css` | scene transform handles (separate subsystem) |

Important: the navbar is `z-200`, the Video Scopes window is only `z-100`. A menu
dropped from the navbar will therefore paint above the scopes window.

---

## 5. Panel-by-panel detail (Edit workspace)

Every rectangle below is at the 1600 × 900 Tauri default. Counts are live DOM counts
from `measurements/layout-1600x900.json`.

> **Two forms per panel:** the rectangles here are the **default docked** form. Every
> `ResizablePanelWrapper` also has an **expanded/floating** form (double-click, Escape to
> close) with its own geometry, scrim and z-index — see Volume 2 §1 and the measured
> timeline example in §6.5 below.

### 5.1 Navbar — `screenshots/edit-workspace-1600x900-golden.png`, crop `panels/01-navbar.png`
- **Rect:** (0, 0, 1600 × 48). **z:** 200. **Background:** `#17171C`. **Contains 17 buttons.**
- **Layout:** CSS grid `320px | 1fr | 320px`, horizontal padding 12 px.
- **Left cell:** logo box 32 × 40 at (12, 4); title "Octavius Studio" at 14 px semibold;
  undo/redo 36 px ghost icon buttons are only rendered at `≥ 2xl` width and use native
  history when in the shell.
- **Centre cell:** menu headers at x ≈ 354 (File), 399 (Edit), 441 (Clip), 488
  (Sequence), 558 (Markers), 624 (Graphics & Titles), 732 (View), 790 (Window),
  846 (Help); each `px-2.5 py-1 text-[11px]`. A 1 × 20 px divider with 8 px margins
  follows, then four pill buttons: **Edit** (x=905), **Agenting**, **Color**, **Audio**;
  each 28 px tall with 14 px icon + 12 px label, active pill gets `bg-primary/15`.
- **Right cell:** optional VCS cluster (branch badge, version pill, Saved/Unsaved dot,
  "Save Version", "History" — only when `vcsState` arrives from native), then
  **Agent X** (76.3 × 32 at x=1420.5) and **Export** (75.3 × 32 at x=1504.7,
  background `#A78BFA`, text `#1B1430`, 13 px). The Export button opens a popover
  (§8.4) with Export settings and MP4/JSON choice.
- **Sync:** workspace pills dispatch `setWorkspace`; the shell swaps the entire
  workspace (§11). Panel toggles in the Window menu and the visibility context are the
  same state object.

### 5.2 Left sidebar (container) — crop `panels/02-left-sidebar.png`
- **Rect:** (0, 56, 396 × 844). **16 buttons, 2 inputs** (sum of its two children).
- It is only mounted when `sourceMonitor || projectPanel` is true. It is a vertical
  `ResizablePanelGroup` with an 8 px nominal / 16 px real drag seam.

### 5.3 Source Monitor — crop `panels/03-source-monitor.png`
- **Rect:** (0, 56, 396 × 486.16). **8 buttons**, no canvas in the empty state.
- Structure, top to bottom:
  1. Header strip (0, 56, 396 × **29.5**): text `Source: No clip selected` at 11 px.
  2. Media/drop area: `flex-1`, min height **120 px**, `bg-black/55`, padding 12 px.
     Empty state = `Film` icon 32 × 32 at 25% opacity + text
     `Select a media asset to open in Source` at 10 px. Drag-over turns the ring blue.
  3. Timecode block `px-3 py-1.5` with a 3-column grid `1fr | auto | 1fr`, 8 px gap:
     left/right 10 px, centre 16 px. With no source all three read `--:--:--:--`.
  4. **Scrubber:** (12, 455.66, **372 × 24**) — rounded-full track, bg `#18181D`,
     1 px ticks (4 px minor, 8 px on whole seconds), 2 px In/Out markers and a 2 px
     violet playhead with a 10 × 6 px grip. Click/drag seeks frame-exactly.
  5. Frame row at 9 px: `0` | `Frame -- / --` | `--`.
  6. Transport strip: buttons `[`, SkipBack, Play/Pause, SkipForward, `]` — each
     **28 × 28 px** — then a 1 × 16 px separator, then three 24 × 24 px buttons
     (extract audio, extract video, mute) with 14 px icons.
- **Behaviour/shortcuts:** `I` sets In, `O` sets Out, `Space` toggles play, `←/→` step
  one frame — only while the Source panel is the selected panel and a source exists.
  In/Out playback loops between the two marks.
- **Sync:** the Source Monitor is independent of the timeline; dropping a clip here
  does not add it to the timeline until "Insert" / drag-to-timeline is used.
  The extracted-audio/insert actions create clips through `placeMediaDrop`.

### 5.4 Project / Media panel — crop `panels/04-project-panel.png`
- **Rect:** (0, 558.16, 396 × 337.84). **8 buttons, 2 inputs.**
- **Tab bar:** 2 tabs **Media | Effects**, height **35.5 px**, active bottom border 2 px
  violet, text 11 px, `py-2`. On the Effects tab the asset list is replaced by the
  transitions/effects browser.
- **Asset toolbar:** `gap-1.5 px-2 py-2`, bottom border; search field **~32 px tall**,
  bg `#202027`, border `#34343E`, placeholder `Search assets…`, 12 px text;
  **Import** and **Record** buttons (`px-2.5 py-1.5`, 11 px); two 32 × 28 px List/Grid
  view toggles (the rightmost icon at 360 px in the crop).
- **Empty state:** Upload icon 24 × 24 at 40% opacity; `Import media to get started`
  (12 px semibold); `Videos, images and audio — or drag files anywhere in this panel.`
  (11 px, max width 220 px); violet **Import media** button 28 px tall.
- **Footer:** full-width **Create New** button (x=8, y≈854, width≈380, padding 8/12),
  which opens a small menu with **Folder**, **Adjustment Layer**, **Color Matte**.
- **Sync:** this panel owns the asset library; the media toolbar's Videos/Images/Audio
  dropdowns read the same `useUploadStore` uploads.

### 5.5 Centre area (container) — crop `panels/05-center-area.png`
- **Rect:** (404, 56, 871.2 × 844). **56 buttons, 3 inputs, 3 canvases** (all children).
- Vertical split: top 60% (`center-top`, y=56…552.8), 16 px handle, timeline 40%
  (y=568.8…900).

### 5.6 Program Monitor / Preview — crop `panels/06-program-monitor-preview.png`
- **Rect:** (404, 56, 604.23 × 496.8). **14 buttons, 1 canvas.**
- **Program Monitor label:** (416, 64, 88.34 × 16.5), `z-index: 20`, 11 px, text exactly
  `Program Monitor` — 12 px from the panel's left edge, 8 px from its top.
- Empty state: dashed drop rectangle 208 × 208 px centred, violet **+** square 40 × 40,
  text `Click to upload` / `Import media from the Media panel` and, off-shell,
  `Preview is available in the desktop app`.
- **Player bar** along the bottom: speaker button, Play (24 px), next-frame, speaker,
  volume slider, timecode `00:00:00:00 / 00:00:10:00`, **Fit**, **Perf**, **Bal**,
  `100%` zoom popup. In the native shell the video comes from a composited native
  preview surface; in web mode it is the empty drop state.
- **Sync:** scene transforms and effect previews are driven by the engine store; the
  preview is read-only with respect to committed project state.

### 5.7 Keyframe Panel (top-right) — crop `panels/07-keyframe-panel.png`
- **Rect:** (1016.23, 56, 258.97 × 496.8). **3 buttons, 1 input.**
- 36 px tab strip (`h-9`, 10 px text): **Transitions | Keyframes | Curve**, default
  **Transitions**. (Measured tab rects: Transitions 1019→1105, Keyframes 1105→1186,
  Curve 1186→1267, each 29 px tall.)
- Transitions content: search box `Search transitions` (11 px, ~30 px tall), hint text,
  then a scrollable list of groups — **DISSOLVE** (Cross Dissolve, Dip to Black,
  Non-Additive Dissolve, Burn Alpha, Dip to Color, Luma Fade, Film Dissolve,
  Dip to White, Additive Dissolve (Legacy), Cross Dissolve (Legacy), Dip to Black
  (Legacy), Dip to White (Legacy), Film Dissolve (Legacy), Additive Dissolve,
  Blur Dissolve, Morph Cut, Mosaic), **WIPE** (Linear Wipe, Clock Wipe, Iris Round,
  Star Wipe, Radial Wipe, Iris Box, Iris Diamond, Iris Cross, Inset…) — each row at
  11 px with ~30 px height.
- Transition edit view (when a transition is selected): 48 px header; placement
  **Start / Center / End** (3 columns, 28 px); **Duration** numeric field 76 px wide;
  **Motion → Easing**: Linear, Ease In, Ease Out, Ease In Out, Ease In Out Cubic;
  **Reverse direction** toggle; **Advanced controls (N)** collapsed by default.
- **Sync:** this panel, the Keyframe Editor strip (§6.1) and the Curve tab all read the
  same keyframe store; editing in one updates the others.

### 5.8 Timeline — crop `panels/08-timeline.png`
- **Rect:** (404, 568.8, 871.2 × 331.2). **39 buttons, 2 inputs, 2 canvases.**
- Internals, in order:
  1. **Media toolbar** (5.8.1) 49 px, x=404…1275, y=568.8…617.8.
  2. A row containing the **44 px editing tool rail** (5.8.2) at x=404…447, then the
     timeline scroller/proper at x≈448…1275.
  3. Optional 32 px-wide vertical waveform meter (only when toggled on) and a
     `w-1.5` = **6 px** `cursor-col-resize` edge at the right of the lane area with
     `z-index: 50`.
  4. Optional Keyframe Editor strip at the bottom (§6.1).

#### 5.8.1 Media toolbar — crop `panels/09-media-toolbar.png`
- **Rect:** (404, 568.8, 871.2 × **49**). **10 buttons.** Background `#0d0e0f`/95,
  bottom border; buttons are **32 × 32 px**, 8 px radius, bg `#1B1B22`, border
  `rgba(255,255,255,0.06)`, icon 14 px, colour `#9A9AA3`; active button gets
  `bg #292932` + violet ring. Gap 8 px. Left-to-right at x ≈ 660, 700, 740, 780,
  820, 860, 900, 940, 980, 1020:
  1. Upload Media (`Upload`)
  2. Text (`Type`) — creates a 5 s text clip named "Text"/"New Text" and selects it
  3. Videos (`VideoIcon`) — dropdown
  4. Captions (`CaptionsIcon`) — creates a 5 s caption clip
  5. Images — dropdown
  6. Audio / Music — dropdown
  7. Snapshot (`Camera`)
  8. Volume (dynamic icon) — **click opens a vertical slider popover**; double-click mutes
  9. Waveform — toggles the 32 px meter and an info popover
  10. Keyframes (`Diamond`) — opens/closes the Keyframe Editor strip
- Hover popovers: Videos/Images/Audio dropdowns (§8.3), Waveform info popover, Volume slider.

#### 5.8.2 Editing tool rail — crop `panels/10-editing-toolbar.png`
- **Rect:** (404, 617.8, **44 × 282.2**). **8 buttons.** Background `#141419`,
  right border `#2E2E37`, padding `py-2 px-0.5`. Each tool button 32 × 32 px, 8 px
  radius, 16 px icon, active `bg #292932` + violet ring. Gap 4 px between buttons;
  **1 × 20 px** separators appear before tool 5 and tool 7. Tools, top to bottom:
  `V` Selection, `A` Track Select Forward, `B` Ripple Edit, `C` Razor, ──,
  `P` Pen, `R` Rectangle, ──, `H` Hand, `T` Text. The active tool also sets the global
  mouse cursor via `document.body.style.cursor` and `data-tool` on `<body>`.

#### 5.8.3 Timeline header, ruler, lanes, playhead
- **Header:** 50 px main row + **24 px quick bar**. Buttons 28 × 28 at y≈629:
  Clear, Delete, Split at Playhead (Scissors), Duplicate, Generate Captions;
  labels hide below 1100 px viewport. Centre transport: prev/play/next at x≈765/800/830,
  `[`/`]` timecode brackets at 868/898, timecode `00:00:00:00` in a 82 px min-width
  field (the live value measured at x=868, y=629), duration, `Frame 0`. Right: zoom-out,
  a **56 px wide** range slider, zoom-in, Fit (x≈1455).
- **Ruler:** 28 px tall canvas. Ticks from ladder
  `[0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60]` seconds choosing the
  first spacing ≥ 7 px; labels ≥ 72 px apart in `HH:MM:SS:FF` at 10 px, colour `#B9B9C4`.
  Major line 14→28 px at 22% white, medium 18→28 at 10%, minor 21→28 at 5%.
- **Lanes:** 36 px tall each, 4 px group separators, group order
  `subtitle, text, video, audio` (non-audio groups reversed). Track-header column is
  **140 px** wide and fixed; its `scrollTop` is mirrored to the lane scroller.
  Measured `data-timeline` scroller: (588, 723.8, 686.2 × 176.2).
- **Playhead:** 1 px red `#EF4444` line with a 12 × 10 px diamond at the top;
  root 14 px wide with `translateX(-6px)`, `left = round(timeMs×ppm×100)/100 − scrollLeft`.
- **Scroll sync:** one external `scrollLeft` store feeds ruler, markers and playhead;
  zoom keeps the viewport-centre time anchored; wheel with both deltas locks to the
  dominant axis.

### 5.9 Right sidebar — Effect Controls — crop `panels/11-effect-controls.png`
- **Rect:** (1283.2, 56, 316.8 × 844). **4 buttons** in the empty state.
- **Tab strip:** `.studio-tabbar`, height **35.5 px**, bg `#1B1B21`, 10 px labels,
  padding `px-1`. Tab rects: Effect Controls (1291→1368), Text (1376→1449),
  Subtitle (1449→1522), Recording (1522→1596). Selecting a tab sets `selectedPanel`
  and shows a 1 px violet selection ring (`z-50`).
- **Empty state:** a 28 × 28 px line-art icon, then `No clip selected` at 13 px semibold,
  then `Select a clip in the timeline to edit its properties and effects.` at 11 px.
- **Populated state** (after creating a text clip — `measurements/effect-controls-detail.json`,
  screenshot `screenshots/clip-selected-state.png`):
  - Clip header (1291.2, 100, 300.8 × 31): clip name 10 px + type badge 9 px.
  - Property rows: **36 px tall**, x=1291.2, width 300.8. Measured y positions:
    Position X 163, Position Y 199, Scale 235, Rotation 271, Anchor X 307,
    Anchor Y 343, Opacity 416 (32–36 px pitch).
  - Each row: label ~72 px at 10 px, **slider track 80.8 × 2 px** at x=1401.2,
    **7 × 7 px thumb** (e.g. x=1438.1 for value 0), numeric **input 52 × 28 px** at
    x=1488, unit 12 px, and a 16 × 16 reset icon (only on hover / when value ≠ default).
  - Numeric values measured: Position X 0, Y 0, Scale 85, Rotation 0, Anchor X 50,
    Anchor Y 50, Opacity 100.
  - Sections appear in this order: **TEXT → MOTION → OPACITY → ADJUSTMENTS → AUDIO →
    CROP → APPLIED EFFECTS → CLIP INFO** (Colormatte may precede Motion). Section
    headers are 9 px uppercase. Collapsible sections default open in this panel.
  - **21 buttons** in the populated state vs 4 in the empty state.
- **Sync:** every slider writes the shared project property through
  `dispatch-facade.ts`; the media-toolbar Volume slider edits the *same*
  `details.volume` field as the Effect Controls → Audio → Volume row, so the two stay
  in sync live. Keyframe stopwatches in these rows feed the keyframe store.

---

## 6. Hidden / conditional panels and drawers

### 6.1 Keyframe Editor strip — crop `panels/15-keyframe-editor-strip.png`
- Opened by the **Diamond** button in the media toolbar (button rect 1003.6, 576.8,
  32 × 32) or a navigator event; hidden by default.
- **Measured rect:** (404, 760.9, **871.2 × 139.1**). It is pinned to the bottom of the
  timeline panel. Height is `min(stateHeight, 42%)` with `DEFAULT_HEIGHT = 210`,
  `MIN 150`, `MAX 320`; here 42% of 331.2 = 139.1 px, so the 42% cap wins.
- **5 px** drag-to-resize handle at the top with a 40 × 3 px pill; **30 px** header;
  remaining **104 px** scrollable body. **8 buttons** in the header.
- Header contents: violet Diamond 12 px, `KEYFRAME EDITOR` 9 px uppercase, clip dot +
  name (or `No clip selected`), 14 px timecode, then 24 × 24 px buttons:
  previous keyframe, **+** add, next, trash, zoom out, zoom in, fit, **X** close.
- Constants: `LEFT_COL_PX = 176`, `LANE_H = 26`, `RULER_H = 22`,
  `pxPerSecond` default 150 clamped [20, 1400]. Body has a sticky 176 px property
  column (Diamond 10 px + label 10 px + count 8 px) and 26 px lanes; playhead is a
  1 px violet line at `176 + playhead × pps/1000`. Sticky ruler draws HH:MM:SS:FF.
- Empty text: `Select a clip to edit its animation tracks.`; with a clip but no
  animation: `No animated properties yet` plus a 9 px hint.

### 6.2 Video Scopes window — crop `panels/12-video-scopes-window.png`
- **Default OFF**; Window → Video Scopes. **Floating `position: fixed` window:**
  **(80, 80), 600 × 500 px, z-index 100**, min 300 × 250, bg `#111214`, 8 px radius,
  large shadow.
- Header ~24 px: Move icon 12 px + `Video Scopes` 12 px, gear and X buttons 14 px
  with 4 px padding; header is the drag handle; bottom-right 16 × 16 px resize grip.
- Settings bar (gear) at y≈116…158: `Layout` select at (134.6, 124, **92 × 30**) with
  options **2×2 Grid | Horizontal | Vertical | Single**; four 12 × 12 px checkboxes at
  y=133: Waveform (Luma) x=238.6 ✓, RGB Parade x=361 ✓, Vectorscope YUV x=452 ✓,
  Histogram x=572 ✗ (off by default).
- Scope canvases in 2×2 grid, gap/padding 6 px, measured:
  Waveform (88, 147, 288 × 215.7), RGB Parade (384, 147, 288 × 215.7),
  Vectorscope (88, 394.7, 288 × 288 — always square), empty fourth cell because
  Histogram is off. Card headers 10 px uppercase, tag `LUMA` / `YUV` 9 px.
- Rendering: one shared frame capture, ~15 fps while playing; recompute is skipped
  when the frame sequence has not advanced. Rec.709 grids, IRE lines, parade thirds,
  256-bin histogram, vectorscope locus are drawn on 2D canvases.
- **Sync:** reads the native preview frame when present; in web mode it paints an empty
  but correctly gridded scope surface instead of a blank rectangle.

### 6.3 Rotoscope panel — screenshot `screenshots/panel-rotoscope-open.png`
- **Default OFF**; Window → Rotoscope Panel. Measured container:
  `absolute top-6 right-6 z-50 w-[1180px] max-w-[98vw] h-[820px] max-h-[92vh]` →
  at 1600 × 900 it resolves to **(396, 924, 1180 × 820)**.
- **Important observed quirk:** the `GeniePanel` wrapper is a 0-height flex item placed
  after the shell content at y=900, so the panel's `top-6` anchors at y=924 — i.e. it
  opens **below the visible viewport** in this build. This is reported as observed,
  not corrected. Its content is reachable in the DOM: `Rotoscope`, empty-state text
  `Select a video clip on the timeline`, `Click a video clip in the timeline, then open
  Rotoscope from the Window menu…`, `no source`.
- Contains `react-draggable` header, tool buttons (Scissors, GripVertical, Brush,
  Eraser, MousePointer2, Loader2, Check, AlertTriangle, ChevronRight, Undo2, Redo2,
  ImageDown) and Radix sliders/tooltips.

### 6.4 Agent X / AI chat — screenshot `screenshots/panel-ai-chat-open.png`
- Off by default; navbar **Agent X** button (1420.5, 8, 76.3 × 32) toggles it.
- Adds a 10th `data-panel-id`: **ai-chat** at **(1295, 56, 305 × 844)** (default 24%,
  min 15%). When it opens, the other columns shrink: left 317.7, centre 699,
  effect controls 254.2.
- Content: header `Agent X` + BETA badge + overflow menu; warning strip
  `Configure an AI provider to enable Agent X` with **Connect**; heading
  `What would you like to do with your video?`; 5 quick-action cards (Edit My Video,
  Improve Audio, Add Captions, Color & Looks, Enhance Quality); Quick Actions grid
  (Remove silence, Make it shorter, Add background music, Cinematic look); prompt
  textarea at the bottom; 8 buttons, 1 textarea.
- Unlike the other eight panels, AI chat is **not animated by the genie system**
  (`ANIMATED` set excludes `aiChat`).

### 6.5 Double-click expansion — crop `panels/17-timeline-expanded.png`
- Any `ResizablePanelWrapper` expands on double-click (Escape or scrim click closes).
- **Timeline expanded:** scrim `fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px]`,
  panel becomes `fixed z-[9999]` at **(80, 100, 1440 × 700)** — formula
  `w = min(1440, max(360, vw−32))`, `h = min(700, max(320, vh−120))`,
  `left = (vw−w)/2`, `top = max(60, (vh−h)/2)`.
- Close button (X, 24 × 24) at (1487, 109), `z-[10000]`.
- Other floating ids (`sidepanel`, `scene`, `source`, `project`) use `maxW = 800`,
  `sideMargin = 56`; non-floating ids (e.g. `effectControls`) use `fixed inset-0`.
- Flight 420 ms `cubic-bezier(0.16, 1, 0.3, 1)`; content is clipped during flight;
  a placeholder keeps the original slot occupied.

---

## 7. Menus, dropdowns, context menus and dialogs (all captured)

Each menu was opened in the running editor; the JSON files contain the exact rect of
the container and every row. Screenshots are in `screenshots/`, crops in `panels/`.

### 7.1 Navbar menus (custom dropdown, class `absolute left-0 top-full z-[10000] min-w-[260px]`)
All nine containers are **260 px wide** and start at **y = 39.3**; each row is
**28 px tall** with 13 px text, right-aligned checkmark 12 px, `bg #202027`.

| Menu | Container x | Height | Rows | Screenshot | JSON |
|---|---:|---:|---:|---|---|
| File | 340 | 857 | 32 | `menu-file-open2.png` | `menu-File.json` |
| Edit | 380.3 | 486 | 18 | `menu-Edit-open.png` | `menu-Edit.json` |
| Clip | 421.9 | 297 | 11 | `menu-Clip-open.png` | `menu-Clip.json` |
| Sequence | 464 | 269 | 10 | `menu-Sequence-open.png` | `menu-Sequence.json` |
| Markers | 538.3 | 248 | 9 | `menu-Markers-open.png` | `menu-Markers.json` |
| Graphics & Titles | 603.5 | 164 | 6 | `menu-Graphics---Titles-open.png` | `menu-Graphics---Titles.json` |
| View | 713.6 | 220 | 8 | `menu-View-open.png` | `menu-View.json` |
| Window | 761.1 | 353 | 13 | `menu-window-open.png`, crop `13-window-menu.png` | `menu-Window.json` |
| Help | 825.2 | 143 | 5 | `menu-Help-open.png` | `menu-Help.json` |

**Window menu rows, in order** (checkmarks on the first six and Browser in the
observed web session): `Workspace ▸`, `Source Monitor`, `Project Panel`, `Preview`,
`Effect Controls`, `Keyframe Panel`, `Timeline`, ──, `Video Scopes`, ──,
`Rotoscope Panel`, ──, `Browser`. The menu stays open when a toggle is clicked.

**Workspace submenu** (`screenshots/menu-workspace-submenu.png`) expands inside the
same container: `Editing`, `Agenting`, `Color`, `Effects` (disabled), `Assembly`
(disabled), `Audio`, `Learning` (disabled), ──, `Reset to Saved Layout` (disabled).

**Help menu:** `Keyboard Shortcuts  Ctrl+Alt+K`, `User Guide`, `System Requirements`,
──, `About`.

### 7.2 Keyboard Shortcuts dialog — crop `panels/18-keyboard-shortcuts-dialog.png`
- Modal overlay `fixed inset-0 z-[10060] bg-black/40`, centred card
  **(590, 297.5, 420 × 305)**, `bg-popover`, 8 px radius, shadow.
- Text: `Keyboard Shortcuts`, then rows: Show keyboard shortcuts `Alt+Ctrl+K`;
  Exit fullscreen panel `Esc`; Find clips `Ctrl+F`; Redo `Ctrl+Shift+Z`;
  Redo (Ctrl+Y) `Ctrl+Y`; Undo `Ctrl+Z`; **Close** button.
  (`measurements/dialog-keyboard-shortcuts.json`.)

### 7.3 Media-toolbar dropdowns — crops `panels/19-videos-dropdown.png`
All three asset dropdowns open **below and centred on** their tool button, at
**y = 612.8**, **224 × 155 px**, `z-index 50`, 8 px radius, 8 px padding:

| Dropdown | Button (x,y,w,h) | Popover (x,y,w,h) | Contents |
|---|---|---|---|
| Videos | (723.6, 576.8, 32, 32) | (627.6, 612.8, 224, 155) | title `Videos` + X, `No videos uploaded`, violet `Upload Video` |
| Images | (803.6, 576.8, 32, 32) | (707.6, 612.8, 224, 155) | `Images`, `No images uploaded`, `Upload Image`; with files, a 3-column thumbnail grid |
| Audio | (843.6, 576.8, 32, 32) | (747.6, 612.8, 224, 155) | `Audio`, `No audio uploaded`, `Upload Audio` |
| Waveform | (963.6, 576.8, 32, 32) | (907.6, 612.8, **144 × 144.5**) | `WAVEFORM METER`, description, green `Meter visible` dot, `Hide Meter` |

### 7.4 Export popover — crop `panels/20-export-popover.png`
- Export button (1504.7, 8, 75.3 × 32) opens a popover at **(1340, 44, 240 × 152)**,
  `z-index 250`, bg `#14141A`. Contains label `Export settings`, a full-width
  type selector showing **MP4** (1357, 91, 206 × 36), and the violet **Export** button.
  The type submenu (`z-index 251`, width = trigger width) offers **MP4** and **JSON**,
  each 28 px tall.

### 7.5 Volume slider popover
- The Volume button is at (923.6, 576.8, 32 × 32), title
  `Volume — select a video or audio clip` in the empty state. Clicking it does
  **nothing until a video/audio clip is selected** (guarded by `hasVolumeClips`).
- When available, a portal renders `fixed z-[10010]` anchored to the button's top
  centre (`left = buttonCentreX`, `top = buttonTop − 4`, `translate(-50%,-100%)`).
- Slider widget: 28 px wide; value bubble 10 px mono, bg `#15151B`; track **3 × 96 px**,
  `#ffffff1f`; violet fill from the bottom; a 9 px unity tick at 50%; a **12 × 12 px**
  white circular thumb; range **0–200 %** (100 = unity); keyboard ↑/↓ step 1 (Shift 10),
  Home/End 0/200. One drag gesture = one undo entry (`beginBatch` / `endBatch("Volume")`).

### 7.6 Timeline context menu — crop `panels/16-timeline-context-menu.png`
- Right-clicking empty timeline lane space opens a `fixed z-[10001] min-w-[220px]
  max-h-[70vh] bg-sidebar border rounded-md shadow-xl py-1` menu. Observed at
  **(931, 276, 220 × 604.4)** when invoked at pixel (931, 812) — it was moved upward
  so it would fit in the 900 px viewport.
- 38 real items (plus an inline `<style>` node), in order:
  Cut, Copy, Paste, Paste Attributes…, ──, Remove Attributes…, Clear, Ripple Delete,
  ──, Render Previews In-to-Out, ──, Auto Cut Silence, Rotoscope Subject…, ──,
  Enable ✓, Link, Group, Ungroup, ──, Select Track Clips, Add Track…, ──,
  Synchronize, Merge Clips…, Unmerge, Nest…, Make Subsequence, ──, Label ▸,
  and further items (duration/frame-rate/stabilize/replace/analyse actions) below the
  visible scroll area. Disabled items are greyed (e.g. Paste Attributes…, Synchronize,
  Merge Clips…, Unmerge). Separators are 1 px lines.
- The menu's x follows the mouse; y is clamped to keep `max-h-[70vh]` inside the viewport.
- Right-clicking a **clip** selects it and opens the same manager with clip-specific
  state (`isEnabled`, `isLocked`, `isLinked`); right-clicking a **track header** opens
  the track menu.

---

## 8. Control geometry reference (the "sliders and dimensions" table)

| Control | Exact size | Where | Notes |
|---|---|---|---|
| Navbar height | 1600 × 48 | top | z 200 |
| Workspace pill | 75–97 × 28 | navbar centre | 14 px icon + 12 px text |
| Agent X / Export buttons | 76.3 × 32 / 75.3 × 32 | navbar right | Export bg `#A78BFA` |
| Menu header button | ~40 × 22 | navbar | 11 px text |
| Menu dropdown container | 260 px wide, rows 28 px | y=39.3 | z 10000 |
| Panel resize handle (horizontal group) | **8 px** wide | between columns | `cursor-col-resize` |
| Panel resize handle (vertical group) | **16 px** tall | between rows | `cursor-row-resize` |
| Media toolbar button | **32 × 32** | timeline top | 14 px icon, 8 px radius |
| Editing rail button | **32 × 32** | timeline left | 16 px icon, 8 px radius |
| Source transport buttons | 28 × 28 (main), 24 × 24 (extras) | source panel bottom | |
| Source scrubber | 372 × 24 | source panel | 1 px ticks, 2 px playhead |
| Effect-controls property row | 300.8 × 36 | right panel | 10 px label |
| Slider track (Radix default) | **80.8 × 2 px** | property rows | thumb **7 × 7 px** |
| Slider track (Studio variant) | 3 px | some audio/color panels | thumb 9 px, violet |
| Numeric field | **52 × 28 px** | property rows | monospace tabular |
| Reset icon | 16 × 16 (glyph 10 px) | property rows | hover reveal |
| Keyframe stopwatch | 18 × 18 (9 px Diamond) | property rows | click toggles, dbl-click removes |
| Keyframe strip header buttons | 24 × 24 | strip header | 8 of them |
| Keyframe strip lanes | 26 px tall, 176 px sticky gutter | strip body | pps 150 [20,1400] |
| Video Scopes window | 600 × 500 at (80,80) | floating | z 100, min 300 × 250 |
| Scope checkbox | 12 × 12 | settings bar | 11 px label |
| Rotoscope window | 1180 × 820 at (396,924) | floating | observed below viewport |
| Timeline ruler | 28 px tall | timeline | 10 px Inter labels |
| Track lane | 36 px tall, 140 px header column | timeline | 4 px group separator |
| Timeline playhead | 1 px line + 12 × 10 diamond | timeline overlay | `#EF4444`, z 30/50 |
| Timeline zoom slider | 56 px wide | header right | with − / + buttons |
| Vertical waveform meter | 32 px wide | timeline right | grad #22c55e→#eab308→#ef4444 |
| Context menu | 220 px min width, 28 px rows | cursor | z 10001 |
| Modal dialog | 420 × 305 | centred | overlay z 10060 |

---

## 9. What is in sync with what (very important for drawing the right mental model)

| Shared thing | Participants | Direction |
|---|---|---|
| **Panel visibility** (9 flags) | Window menu ↔ shell layout ↔ Video Scopes/Rotoscope wrappers ↔ Agent X button | one context; toggles animate via the genie system except AI chat |
| **Workspace** | Navbar pills ↔ Window › Workspace ↔ shell (edit/color/audio/agenting) | engine state; the whole workspace swaps |
| **Project / timeline data** | Timeline ↔ Program Monitor ↔ Effect Controls ↔ Keyframe Panel ↔ Keyframe strip ↔ Scopes | one engine store; native Rust is authoritative in the shell |
| **Keyframes** | Effect Controls stopwatch ↔ Keyframe Panel (Keyframes/Curve tabs) ↔ Keyframe Editor strip | one `useKeyframeStore`; edits in one appear in the others |
| **Volume** | Media-toolbar vertical slider ↔ Effect Controls → Audio → Volume | same `details.volume` 0–200 % field, live two-way |
| **Uploads** | Project panel list ↔ Videos/Images/Audio dropdowns ↔ Source Monitor drop target | `useUploadStore` + shared drag payload |
| **Playhead** | Timeline ruler/playhead ↔ Program Monitor ↔ Keyframe strip ↔ transport | engine `playheadTime`; native transport in the shell |
| **Panel layout** | All resizable panels | `editor-panel-layout` event on every `onLayout` |
| **Expanded panel** | Wrapper ↔ scrim ↔ placeholder ↔ close button | `FullscreenProvider`; Escape closes |
| **Not shared** | Source Monitor vs. Program Monitor; Source In/Out vs. timeline clip range | deliberately independent monitors |

**Author boundary:** UI state never overrides authoritative repository state. Commands
go through `dispatch-facade.ts → engineStore → nativeContentRouter → invokeNative("octavius_dispatch")`
and come back via `octavius://project-changed`. A native decline is reconciled with a
fresh `getProject()`. Previews are read-only and must not hydrate live stores.

---

## 10. The other three workspaces (full-screen, captured)

These are not overlays on Edit; selecting them replaces the whole working area below
the navbar (the navbar always stays).

### 10.1 Color workspace — `screenshots/workspace-color.png`
- Structure below the 48 px navbar: a narrow **left icon rail** (~44 px) with 9 tool
  icons; a **Gallery / LUTs / Looks / Presets / Stills / Versions** panel on the left
  (x≈34…316); a central **Viewer** (x≈324…975, y≈55…513) with waveform overlay, safe
  areas, centre cross, metadata HUD, transport bar; a **Scopes** column on the right
  (x≈980…1316) with Waveform, Parade, Vectorscope, Histogram, CIE 1931, False Colour;
  a far-right **Effects Stack / Library / Settings** column (x≈1320…1596); a horizontal
  **mini-timeline** across the middle (y≈514…579); a bottom tool tab row
  (`Primary Log Wheels Curves Color Match LUT Creative Qualifier Mask Window Tracking
  Stabilize Grain Lens Transform Color Space ACES Look Dev`) at y≈580…609; and a grid
  of grading cards (Basic Correction, Color Wheels, Curves, Color Range HSL,
  Mask & Window, Tracker, Lens & Transform, Animation Curve, Grade Stack) from
  y≈610 down to the bottom keyframe dock (y≈780…900).
- Screenshot is 1600 × 900 and shows many purple sliders/knobs — the richest workspace.

### 10.2 Audio workspace — `screenshots/workspace-audio.png`
- Below navbar: left vertical icon rail (~44 px), **Library / Project media** browser
  (x≈57…245) with Media/Effects/Presets tabs and a search field; top transport strip
  (x≈252…1290, y≈56…137) with play, timecode `00:00:00:00`, 48.0 kHz, 30 fps,
  duration, zoom and a 30 fps selector; a track lane area (y≈138…260) with A1;
  a **Channel Console / Insert Chain / Automation / Analysis / Meters** tab strip
  (y≈275…305) and four rack cards — Parametric EQ (with a large EQ curve canvas),
  Compressor (transfer curve), Limiter (knobs), Stereo (knobs + correlation metre);
  a bottom **mixer strip** (A1, A1, ST, Master) on the left (x≈57…297) and an
  **Analysis / Waveform / Spectrogram / Spectrum / 3D Analyzer / Loudness / Output /
  Split** dock filling the rest (y≈558…900). Right inspector:
  **Effect Chain — A1 • A1** (x≈1300…1596) with Effect/Clip/Channel/Project tabs,
  `No processor selected`, `Add Effect`, post-track output meter.

### 10.3 Agenting workspace — `screenshots/workspace-agenting.png`
- Below navbar: left **Agent X** column (x≈8…420) with BETA badge, Connect warning,
  heading `What would you like to do with your video?`, five action cards, Quick Actions
  grid and a prompt textarea; centre **Preview** panel (x≈440…1240, y≈58…530) with
  1080 × 1920 label, 9:16 selector, drop state and transport bar; right **Effect
  Control** panel (x≈1248…1596) with `No clip selected`; bottom Timeline spanning the
  centre+right (x≈440…1596, y≈552…900) with media toolbar, header buttons
  (Delete, Split at Playhead, Duplicate, Generate Captions) and tracks T1/V1/A1.

---

## 11. Evidence index (everything is inside `docs/10_UI_PORT_ATLAS/all-about-front-end/`)

```
ALL_ABOUT_FRONTEND.md                 <- this document
screenshots/                          <- 99 full-screen captures (1600x900 unless named)
  edit-workspace-1600x900-golden.png    authoritative default Edit view
  edit-workspace-1600x900.png           independent second capture of the same view
  laptop-screen-1536x864.png            laptop-native resolution
  menu-*.png                            all nine navbar menus + workspace submenu
  panel-*.png                           scopes, rotoscope, AI chat, keyframe strip
  dropdown-*.png                        videos/images/audio/waveform/volume
  popover-export-open.png               export popover
  context-menu-timeline.png             timeline right-click menu
  expansion-timeline.png                expanded timeline + scrim
  dialog-keyboard-shortcuts.png         modal dialog
  clip-selected-state.png               populated Effect Controls
  effect-controls-detail.png            sliders/numeric fields close-up
  workspace-{color,audio,agenting}.png  other workspaces
panels/                               <- 21 per-panel/drawer crops (exact source rect)
measurements/                         <- machine-readable geometry
  layout-1600x900.json                  every panel + key element rect, z, counts
  layout-1536x864.json                  same at laptop resolution
  menu-*.json                           container + every row rect for each menu
  panel-video-scopes{,-settings}.json   floating window, canvases, checkboxes
  panel-rotoscope.json                  rotoscope window rect + text
  panel-ai-chat.json                    AI chat panel + resulting column widths
  panel-keyframe-strip.json             strip header/body/handle rects
  context-menu-timeline.json            context menu + 39 items
  expansion-timeline.json               scrim, floating rect, close button
  dialog-keyboard-shortcuts.json        overlay + card rect
  dropdown-*.json, popover-export.json  dropdown/popover rects and items
  effect-controls-detail.json           property rows, sliders, inputs, sections
  clip-selected-state.json              populated inspector state
  menu-workspace-submenu.json           workspace submenu items
  modal-add-track.json, marker-editor.json, modal-auto-caption*.json,
  dialog-find-clips.json, effects-tab.json, right-tab-*.json,
  workspace-*.json                      additional captured states (Volumes 2–4)
```

See `UX_AND_INTERACTIONS.md`, `EFFECTS_CATALOG.md`, `CAPTIONS_RECORDING_AND_DIALOGS.md`
and `MISSED_AND_STUBS.md` for the behavioural layer; all screenshots and crops in this
folder are referenced from those volumes.

---

## 12. Caveats, discrepancies and honest limitations

1. **The old `verify/n1-react-golden.png` is stale.** It shows `Download`, `Preview`,
   `Drop media here`, `00:00` ruler labels and a different glyph set. Do not use it for
   geometry. The current strings are `Export`, `Program Monitor`, `Click to upload`,
   `00:00:00:00`.
2. **Vertical resize handles are 16 px, not 8 px.** The shared `ResizableHandle` has
   `w-4` plus a `data-[panel-group-direction=vertical]:h-4` variant; `className="h-2"`
   does not override the variant class, so the two horizontal seams measure 16 px.
   Horizontal seams are 8 px.
3. **Rotoscope opens below the viewport** at (396, 924) in this build (§6.3). This is an
   observed defect/quirk, not a desired position.
4. **Volume slider requires a selected video/audio clip.** In the empty edit project it
   cannot be opened; its geometry is documented from source plus the live button rect.
   The off-shell `DOM.setFileInputFiles` import did not create a clip because the native
   media store is unavailable outside Tauri; a text clip was used instead to populate
   the inspector.
5. **The static-export capture runs in web mode**, so native-only surfaces (real video
   frames, VCS cluster, browser-agent window, native meters/graphs data) are absent or
   inert. Their *layout* is unchanged; their *content* can differ in the packaged app.
6. **Percent-based layout depends on the viewport at first render.** A CDP session that
   emulated 1600 × 900 only after the page loaded initially produced a 40/40/20 split
   because `useMinSizePx(300)` had been computed against a smaller window. The
   authoritative captures were taken after a reload at the target size; the split is
   25/55/20.
7. **Some menu/context-menu items are disabled stubs** in this build (Effects, Assembly,
   Learning, Reset to Saved Layout; Paste Attributes, Synchronize, Merge Clips, Unmerge).
   They are documented as present but inactive.
8. **Numbers are CSS pixels at DPR 1.** On a HiDPI display the physical pixels will be
   scaled by the OS; all coordinates are logical/CSS pixels, which is what the DOM and
   the React code use.

---

## 13. Quick "draw it from memory" checklist

- 1600 × 900 dark canvas; 48 px top bar; 8 px gap; panels start at y=56.
- Three columns: 396 / 871 / 317 with 8 px gutters at x=396…403 and 1275…1282.
- Left column: Source Monitor 486 tall on top, 16 px seam, Project 338 tall below.
- Centre: top 497 tall (Preview 604 wide + 8 px + Keyframe 259 wide), 16 px seam,
  Timeline 331 tall. Timeline contains a 49 px button bar across the top and a 44 px
  tool rail down the left.
- Right: one 317 × 844 inspector with a 36 px, four-tab header.
- Floating: scopes at (80,80) 600×500 z100; menus z10000; context menu z10001;
  expanded panel z9999 behind a z9998 scrim; modals z10060.
- Accent violet `#A78BFA`; panel bg `#17171C`; muted `#141419`; tab bar `#1B1B21`;
  app bg `#101014`; red playhead `#EF4444`.
- Every slider: 2 px track, 7 px thumb, 52 × 28 number box, 36 px row.
