# Volume 7 — Deep UI Audit (real clips) and React ↔ GPUI Gap Analysis

> This volume is the **hands-on refinement audit** requested after the basic GPUI adoption.
> It is not a re-statement of Volumes 1–6: it documents what actually appears when a project
> contains **real video, audio, text and caption clips**, then compares every surface with the
> current `apps/native-gpui` implementation and lists the exact refinements still required.
>
> All measurements are live `getBoundingClientRect()` / `getComputedStyle()` reads at **1600×900,
> DPR 1**, from the current static React export (`apps/editor-ui/out`, served on `localhost:3000`).

---

## 1. Method and honest environment boundary

### 1.1 What was done
1. Generated real media with ffmpeg:
   - `__audit/test-video.mp4` — 1280×720, 30 fps, 6 s, colour-bars video + 440 Hz tone.
   - `__audit/test-audio.wav` — 8 s, 330 Hz PCM.
2. Drove the **same React build** used for Volumes 1–6 through CDP (real pointer and keyboard
   events, not screenshots of a stale build).
3. Created a text clip through the real **Text** toolbar button, then injected a realistic
   project into `acs_project_v1` containing: 2 video clips, 1 audio clip, 2 text clips,
   1 caption clip, 3 applied effects (Lumetri Color + Gaussian Blur + Crop), 3 markers and
   3 media assets. Storage validation required non-`blob:` sources and `mediaAssets` to be an
   **array** — both are now recorded as authoring constraints.
4. Opened and exercised every panel, tab, sub-tab, drawer, dropdown and context menu that a
   clip makes reachable, and captured each state with a full screenshot + a JSON measurement.

### 1.2 Native-only boundary (verified, not assumed)
`handleFileUpload()` in `src/store/upload-store.ts:1100-1147` routes **every** imported byte
through `octavius_ingest_blob_*` (Tauri IPC). The browser build has no such command, so:
- clicking **Import** and setting a real `<input type=file>` produces **no** media row;
- the Program Monitor shows `Preview is available in the desktop app`;
- Auto Cut Silence shows `silence analysis requires the native audio engine...`;
- the Crop dialog and Record screen dialog need Recordly/native data.

These are the same exclusions the user set for this project (VCS, real preview frames, export
runner, screen capture) plus the import/analysis surface that physically cannot run off-shell.
Everything else in this volume was exercised live.

---

## 2. New evidence set (added in this pass)

**Full screenshots** (all 1600×900):

| Capture | What it proves |
|---|---|
| `audit-rich-project.png` | Edited project with real clips: Media list populated, 3 timeline tracks, 5 clips, 3 effects, Effect Controls populated |
| `panel-media-effects-tab.png`, `panel-catalogue-effects.png` | Media ▸ Effects ▸ EFFECTS 122, category accordions, per-row `Apply` buttons |
| `panel-catalogue-audio.png` | AUDIO 32 sub-tab: VOLUME 4, EQ 8, DYNAMICS 5… categories |
| `panel-catalogue-transitions.png` | TRANSITIONS 112 sub-tab: DISSOLVE/WIPE/LIGHTS/GRUNGE/TRANSFORMERS/IMMERSIVE groups |
| `panel-media-create-new.png` | **Create New** menu open: Folder / Adjustment Layer / Color Matte |
| `panel-media-grid-view.png` | Grid view: media cards with **+ Add** buttons (not present in list view) |
| `righttab-text.png` | Text tab with a text clip: Edit, Presets(TITLE/IMPACT/Treatments), Format/Style/Decor/Align/Case, Colors/Fill/Gradient, Effects/Shadow/Glow/Stroke, Background, Transform, Animation (12 cards) |
| `righttab-subtitle.png` | Subtitle ▸ Edit with a caption clip: Caption Preview, Text Box, Font, Transform, Layout/Mode, Format/Style/Decor/Align/Case, Colors/Fill/Gradient/Background/Spacing, Effects |
| `righttab-subtitle-animations.png` | Subtitle ▸ Animations: 12 animation cards |
| `righttab-subtitle-presets.png` | Subtitle ▸ Presets: 24+ caption templates in Neon/Bold/Minimal/Viral/Cinematic/Creator/Retro/Glass groups |
| `righttab-recording.png` | Recording tab with a non-Recordly clip: `Add recording overlays` empty state |
| `righttab-effect-controls.png` | Effect Controls on a plain video clip: all 9 section headers + empty applied-effects hint |
| `center-keyframes-tab.png` | Center ▸ Keyframes: 7 animated-property rows, SELECTED KEYFRAME, TIMELINE |
| `center-curve-tab.png` | Center ▸ Curve: PROPERTY picker, `No animated properties`, Add Keyframes/Reset/Revert/Apply |
| `timeline-clip-context-rich.png` | Full 29-row clip context menu with a real clip selected |
| `timeline-label-submenu.png` | **Label ▶** sub-context menu: Aqua…Yellow + None |
| `timeline-track-context.png` | Track-header context menu: Add Track / Delete Track / Toggle Video Output / Toggle Audio Output |
| `audit-start-state.png`, `audit-upload-attempt.png`, `audit-import-inpage.png` | Evidence of the native-only import boundary |

**Machine-readable measurements** (`measurements/*.json`): `righttab-*` (6),
`panel-catalogue-*` (3), `panel-media-*` (4), `center-*` (2), `timeline-*` (5),
`audit-*` (2) — each with exact rects, z-index, control counts and full panel text.

---

## 3. Complete UI-element inventory of the edited state (React)

### 3.1 Right sidebar — 4 top-level tabs
Exact geometry (`measurements/righttab-*.json`):

| Tab | Rect (x,y,w,h) | Panel state with the right clip |
|---|---|---|
| Effect Controls | (1287.2, 59, 89.1, 29) | 9 section drawers; 8 sliders / 8 numeric inputs / 32 buttons on a plain video clip; 73 sliders / 72 inputs / 5211 chars with 8 effects applied (Vol. 6 §I) |
| Text | (1376.3, 59, 73.2, 29) | 791 chars, **44 buttons, 5 checkboxes, 2 inputs, 1 slider** |
| Subtitle | (1449.5, 59, 73.2, 29) | 3 sub-tabs; 37 buttons in Edit |
| Recording | (1522.8, 59, 73.2, 29) | 9 buttons; empty state unless clip carries Recordly data |

Panel body rect for all: **(1283.2, 56, 316.8, 844)**.

#### Text tab internals
- Header: clip name + `TEXT` badge.
- **Edit** section: `Text Box` with live character count (`14 characters` for “Title Text”),
  `Font` (Inter), `Weight` (400), `Face` (Regular), `Size` (px).
- **Presets** section with two named groups: `TITLE` (Heading, Subtitle, Body) and
  `IMPACT` (Elegant, Treats…), plus `Treatments` (Bold White, UPPERCASE, Glow Border,
  Yellow Highlight, Red Border).
- Styling sections: `Format`, `Style`, `Decor`, `Align`, `Case` (As Typed), `Colors` (Fill,
  Gradient), `Effects` (Text Shadow, Glow, Stroke), `Background`, `Transform`, `Animation`.
- Animation section renders the same 12 cards as Subtitle ▸ Animations.

#### Subtitle tab internals
- Sub-tab bar at y=103, h=36: **Edit (1295.2,54)**, **Animations (1349.2,92.9)**,
  **Presets (1442.1,73.5)**.
- Edit: `Caption Preview`, `Text Box` (43 characters), Font/Weight/Face/Size, `Transform`,
  `Layout` + `Mode: Straight / Break`, Format/Style/Decor/Align/Case, Colors/Fill/Gradient/
  Background/Spacing, Effects/Text Shadow/Glow/Stroke. 317 chars, 37 buttons.
- Animations: 12 cards — None, Slide Up/Down/Left/Right, Pop Up/Down, Zoom In/Out,
  Typewriter, Spin, Flip, Rotation. 474 chars.
- Presets: 24+ named templates — Kalakar Glow, Neon, Deep Glow, Kalakar Word, Kalakar Shadow,
  Hormozi Style, Double Trouble, Devin Jatho, Black Punch, Tabahi, Seedha Saadha, Ziada,
  Mota, Ali Abdaal, Clean Motion, Clean Glow Style, Kalakar Clean, Search Bar, Dull,
  Bubble Style, Editing Skool, Mr Beast Style 1/2, Highlighted Word, Top Up, Zero Gravity,
  Delhi, Iman Gadzhi, Pixelated Word, Liquid Glass. 667 chars.

#### Recording tab
With a non-Recordly clip the entire body is:
`Scene` → description → **`Add recording overlays`** button (9 buttons total). With a
Recordly clip it expands to the Scene/Motion/Cursor/Annotations rail documented in Vol. 4 §4.

### 3.2 Media panel (left-bottom, rect 0,558.2,396,337.8)
- Two top tabs of 198×34.5 each: **Media** (x=0), **Effects** (x=198).
- Media tab toolbar: search `Search assets…`, **Import** (title `Import media`, 162.3,602.4,72.4×30.5),
  **Record** (title `Record your screen`, 240.7,602.4,75.3×30.5), **List view** (323,603.7,32×28),
  **Grid view** (355,603.7,32×28).
- Media list groups by type with counts: `VIDEOS (2)`, `AUDIO (1)`; each row 396×32.5 with
  duration and resolution (`0:06 · 1280×720`).
- Grid view replaces rows with cards carrying a violet **+ Add** button.
- **Create New** button (8,853.5,380×34.5) opens a menu at **(198,730,160×94), z=10001** with
  `Folder`, `Adjustment Layer`, `Color Matte`.
- Effects tab has three sub-tabs of 132×31 at y=593.7: **EFFECTS 122** (x=0), **AUDIO 32**
  (x=132), **TRANSITIONS 112** (x=264). Effects/audio use category accordions with per-row
  `Apply` buttons; transitions use a plain grouped list and an instructional banner.

### 3.3 Center panel (rect 404,56,871.2,844)
- Program Monitor: when no native renderer, `Preview is available in the desktop app`;
  transport, Fit/Fill/1:1, Perf/Balanced/Quality, Full and zoom % are present.
- Three sub-tabs of 81×29 at y=59: **Transitions** (x=1022.2), **Keyframes** (x=1105.2),
  **Curve** (x=1188.2).
- Keyframes: 7 animated rows (**Position X/Y, Scale, Rotation, Anchor X/Y, Opacity**),
  `0 animated`, SELECTED KEYFRAME (AUTO), TIMELINE.
- Curve: PROPERTY picker, `No animated properties on this clip`, Add Keyframes / Reset /
  Revert / Apply.

### 3.4 Timeline, menus and context chains
- Timeline clip context menu: rect **(670,262,220×623.5), z=10001**, 29 rows including
  Cut/Copy/Paste/Paste Attributes…/Remove Attributes…/Clear/Ripple Delete/Render Previews
  In-to-Out/Auto Cut Silence/Rotoscope Subject…/Enable/Link/Group/Ungroup/Select Track Clips/
  Add Track…/Synchronize/Merge Clips…/Unmerge/Nest…/Make Subsequence/Label ▶/Speed/Duration…/
  Scale to Frame Size/Fit to Frame/Fill Frame/Adjustment Layer/Rename…, with 1 px separators.
- **Label ▶** submenu: rect **(893,834,140×355), z=110**, 14 swatches: Aqua, Blue, Cyan,
  Green, Magenta, Olive, Orange, Purple, Red, Rose, Sky Blue, Tan, Yellow, None.
- Track-header context menu: rect **(460,738,160×115), z=10001**, 4 items.
- Editing rail: 8 tools (Select V, Track Select Forward A, Ripple Edit B, Razor C, Hand H,
  Pen P, Rectangle R, Text T) + 2 one-pixel separators.
- Media toolbar above timeline: 10 × 32 px buttons (upload, text, camera, sequence, image,
  music, screenshot, waveform, headphone, diamond).

---

## 4. React ↔ GPUI comparison (panel by panel)

Source inspected: `apps/native-gpui/src/ui/panels.rs`, `navbar.rs`, `menu_rails.rs`,
`timeline_view.rs`, `shell.rs`; screenshots `verify/gpui-final-both.png`,
`verify/fullscreen-demo-clips.png`.

| Surface | React (target) | GPUI (current) | Verdict |
|---|---|---|---|
| Outer shell / navbar | 1600×900, 48 px navbar, 4 pills, 9 menus | Same topology; extra native title bar; pill/menu spacing differs by a few px | **Near** |
| Source Monitor | “Source: No clip selected”, transport with 7 controls | Static “Select a media asset to open in Source”, transport has extra music/square/volume icons | **Divergent** |
| Program Monitor | “Preview is available in the desktop app” (shell-only) | “Click to upload / Import media from the Media panel” | **Divergent copy** |
| Media panel | Media/Effects tabs; search, Import, Record, List/Grid; grouped rows; Create New menu | Media/Effects tabs, search, Import, Record, List/Grid, Create New menu present; **no populated asset rows** (no native ingest) | **Partial (shell-bound)** |
| Effects catalogue | EFFECTS 122 / AUDIO 32 / TRANSITIONS 112 sub-tabs; category accordions; Apply buttons | Transitions panel shows `Apply at Auto/Start/End/Between` + per-row durations (`0s`, `0.33s`) and FILM IMPACT group — **not in React** | **Wrong model** |
| Center Keyframes | 7 properties: Position X/Y, Scale, Rotation, Anchor X/Y, Opacity | Hardcoded 5 lanes: Position, Scale, Rotation, Opacity, Time Remap | **Wrong fields** |
| Center Curve | PROPERTY picker + Add Keyframes/Reset/Revert/Apply | “No animated properties” + same buttons (closer) | **Near** |
| Timeline toolbar | Icon-only 32 px buttons | Text-labelled buttons: Clear / Delete / Split / Duplicate / Generate Captions | **Divergent** |
| Timeline clip context menu | 29 rows + Label submenu + 1 px separators | Not implemented in `panels.rs` | **Missing** |
| Track-header context menu | 4 items, z=10001 | Not implemented | **Missing** |
| Effect Controls | 9 section drawers; sliders/numeric/stopwatch/mask/FX rows bound to clip | 8 section drawers + property rows present; mostly static values, not clip-bound | **Shell only** |
| Text tab | Live text + char count; Font/Weight/Face/Size; TITLE/IMPACT presets; 12 animation cards | Static `Enter text...` / `0 characters`; section headers present; **no presets or cards** | **Placeholder** |
| Subtitle tab | 3 sub-tabs; Caption Preview; Transform/Layout/Format/Colors/Spacing/Effects; 12 animations; 24+ templates | 3 sub-tab bar present; only Edit body with static `Caption text content...`, Box Opacity, Text Color swatch; **Animations/Presets bodies absent** | **Placeholder** |
| Recording tab | Scene/Motion/Cursor/Annotations rail (with Recordly data) | Single placeholder: “Screen Recording / Record your screen to add it to the timeline.” | **Placeholder** |
| Keyframe Editor strip | Hidden by default; shown via View/Window; 30 px header + 26 px lanes | Always visible at bottom centre with “KEYFRAME EDITOR — No clip selected” | **Wrong default** |
| Expanded panel animation | 420/480 ms easing, scrim, clip-path content hide | Not implemented | **Missing** |
| z-index ladder | menu 10000, context 10001, Label submenu 110, modal 10060 | Partial hoist order | **Partial** |

### 4.1 Checklist overclaim — important
`GPUI_PORT_CHECKLIST.md §4` marks the following as **Implemented**:
`Subtitle Tab (Edit / Anim / Presets)`, `Text Properties Tab`, `Screen Recording Rail`,
`Custom Effect Panels`. The source inspection above contradicts those claims: the three
panels are static placeholders and the Animations/Presets bodies and recording rail do not
exist in `panels.rs`. Treat that checklist as an **intent register**, not evidence of parity.
No checklist file was modified in this pass (it lives outside the documentation folder).

---

## 5. Refinement backlog for the GPUI port (ordered)

1. **Data-bind the three right-sidebar tabs.** Replace static `Enter text...`, `0 characters`,
   `Caption text content...` and the Recording placeholder with typed DTOs from the bridge.
   This is the largest visible gap when a real clip is selected.
2. **Build Subtitle ▸ Animations (12 cards) and ▸ Presets (24+ templates)** as typed catalogues;
   the tab bar already exists but has no bodies.
3. **Correct the Transitions panel model** — remove `Apply at Auto/Start/End/Between` and
   durations; match the React grouped list and instructional banner.
4. **Correct Keyframes fields** — replace the 5 hardcoded lanes with the 7 React properties.
5. **Implement the timeline and track-header context menus** with exact rects, rows,
   separators and the Label submenu (z=110).
6. **Hide the Keyframe Editor strip by default** and wire it to panel visibility.
7. **Align toolbar iconography and button count** — icon-only timeline buttons, exact
   Source/Program transport icons.
8. **Port the expansion/scrim animation** (or document the approved approximation).
9. **Native ingest bridge** — must be wired before media rows, real thumbnails, waveforms
   and previews can appear; this is the shell dependency behind several “Partial” verdicts.

Each item should close against the crop and rect named in §2, then be recorded in
`GPUI_PORT_CHECKLIST.md` with an honest status.

---

## 6. Coverage and limitations of this volume

**Covered live:** edited project with real clips; all four right-sidebar tabs and all three
Subtitle sub-tabs; both Media-panel tabs and all three catalogue sub-tabs; Create New menu;
List/Grid views; center Transitions/Keyframes/Curve; full clip context menu + Label submenu;
track-header context menu; native-boundary messages.

**Not covered (unchanged exclusions):** VCS, real preview frames, export runner, screen
capture; plus native ingest results (media rows from a real file dialog), real thumbnails /
waveforms, Auto Cut Silence analysis result, Crop dialog, media-search result cards, and the
Recordly-populated inspector — all require the packaged Tauri shell and are documented in
Volumes 4–6.

**Verification status of this document:** `Independently observed` — every rect, count and
string came from a live DOM read or a captured image in this folder; no claim here relies on
the existing GPUI checklist.
