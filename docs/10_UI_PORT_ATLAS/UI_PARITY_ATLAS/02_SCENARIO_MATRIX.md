# 02 — Scenario Matrix: exhaustive real-world interaction catalog for React↔GPUI live capture

> **Document type:** documentation only. No source code was modified, no captures were taken,
> no commits were made. Every scenario below is `documented` until a capture run advances it.
>
> **Purpose:** this is the single driver for live capture of both the deployed React static
> export (`apps/editor-ui/out`, served over HTTP — the visual source of truth) and the GPUI
> port (`apps/native-gpui`). Each row is a reproducible interaction with a CDP-ready click
> path, the exact expected visible strings, a paired screenshot filename, the GPUI verify-state
> hook (if one exists), comparison dimensions, and verbatim source citations.
>
> **Capture convention:**
> - React: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/captures/react/SNNN_<slug>.png`
> - GPUI:  `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/captures/gpui/SNNN_<slug>.png`
> - All captures at **1600×900, DPR 1** (the audit baseline), after a reload at that size.
> - React measurement pattern: `Runtime.evaluate` returning `getBoundingClientRect()`,
>   `getComputedStyle()`, `textContent`, and a control census — never a stale golden image.

---

## 0. Conventions, selector grammar, and hook inventory

### 0.1 Citation convention

Citations use `path:line`. Two kinds appear:

1. **Primary research/audit volumes** (verbatim transcriptions of the React source, read in
   full on 2026-11-23/24): `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/NN_*.md` and
   `docs/10_UI_PORT_ATLAS/all-about-front-end/*.md`. Their line numbers are stable and are the fastest way to
   re-find a string.
2. **Raw source** where a selector or string was directly confirmed:
   `apps/editor-ui/src/...:line`, `apps/native-gpui/src/...:line`.

Where a scenario cites a research volume, the string/geometry was transcribed from the
`apps/editor-ui/src` file named at the top of that volume — no inference from screenshots.

### 0.2 CDP selector grammar (grounded vs inferred)

- **Grounded** selectors are copied from a real attribute or handler in source: e.g.
  `aria-label="Generate Captions"` (`timeline/header.tsx:720-724`),
  `title="Import media"` / `title="Record your screen"` / `title="List view"` /
  `title="Grid view"` (`panels/project-panel.tsx:1004,1012,1018,1021`),
  `role="tab"` + `aria-selected` (`components/ui/tab-strip.tsx:47-57`),
  `data-slot="tabs-trigger"` + `data-state="active"` (`app/globals.css:393-417`),
  `aria-label="Duration"` / `aria-label="Easing"` / `aria-label="Reverse direction"`
  (`panels/transition-panel.tsx:497,511,545`),
  `aria-label="Add to favorites"` / `"Remove from favorites"`
  (`panels/components/text-section.tsx:297`),
  `aria-label="Previous keyframe"` / `"Add keyframe at playhead"` / `"Next keyframe"` /
  `"Delete keyframe"` / `"Open Keyframe Editor"` (`panels/keyframe-panel.tsx:370-408`),
  `aria-label="Close Keyframe Editor"` / `"Zoom in"` / `"Fit clip animation"`
  (`panels/keyframe-editor-strip.tsx:234-259`),
  `aria-label="Interpolation"` / `"Keyframe value"` / `"Reset to default"`
  (`panels/components/selected-keyframe-detail.tsx:237,243,264`),
  `aria-label="Close audio graph panel"` (`panels/audio-graph-panel.tsx:118`),
  `aria-label="Select line N"` (`panels/caption-preview.tsx:518`),
  `aria-label="Close expanded panel"` (`layout/resizable-panel-wrapper.tsx:364` — cited via
  `research/06_ANIMATIONS.md:364`).
- **Inferred** selectors are marked `[inferred]`. These are text/class-based locators derived
  from rendered strings or class hints, not from a dedicated attribute. Examples:
  `button:has-text("File")` for a menu header, `.studio-panel`, `.effects-list`,
  `[data-genie-panel="source"]`, `.studio-tabbar`.
- **There is no `data-panel-id` attribute in this build.** Verified by grepping all of
  `apps/editor-ui/src` for `data-panel-id` (zero matches). Use `[data-panel]` +
  `[data-slot="resizable-panel"]` (`panel-animation-layer.tsx:559`) and panel wrapper classes,
  all marked `[inferred]`, or select by visible tab text.
- Native `<select>` rows are located by option text, not by a `name` attribute (none is set).
- All click paths are expressed as a short CDP `Runtime.evaluate` expression skeleton, e.g.
  `document.querySelector('[aria-label="Generate Captions"]').click()`; where hover is
  required, use `el.dispatchEvent(new MouseEvent('mouseover',{bubbles:true}))` plus React's
  `onMouseEnter` (a real `Input.dispatchMouseEvent` move is more reliable for live capture).

### 0.3 GPUI verify-state hooks (exact, from source)

`OCTAVIUS_GPUI_VERIFY=<state>` is read in `apps/native-gpui/src/main.rs:95-99` and applied via
`Shell::apply_verify_state` (`shell.rs:331-402`). `timeline_view.rs:111-124` handles the three
floating-panel states.

| State string | Effect | Source |
|---|---|---|
| `menu` | `visibility.window_menu_open = true` | `shell.rs:333-338` |
| `no-source` | `visibility.source = false` | `shell.rs:339-344` |
| `no-right` | `visibility.effect_controls = false` | `shell.rs:345-350` |
| `expand-source` | `self.expanded = Some(PanelId::Source)` | `shell.rs:351` |
| `expand-timeline` | `self.expanded = Some(PanelId::Timeline)` | `shell.rs:352` |
| `menu-rails` | `visibility.menu_rails_open = true` | `shell.rs:353-358` |
| `export` | `visibility.export_popover_open = true` | `shell.rs:359-364` |
| `shortcuts` | `visibility.shortcuts_dialog_open = true` | `shell.rs:365-370` |
| `clip_context` | clip context open, origin `(670,262)` | `shell.rs:371-377` |
| `label_submenu` | clip context open + label submenu open, origin `(670,262)` | `shell.rs:378-385` |
| `track_context` | track context open, origin `(460,738)` | `shell.rs:386-392` |
| `scopes` | `visibility.scopes_open = true` (delegated to `TimelineView`) | `shell.rs:393-398`, `timeline_view.rs:114` |
| `keyframes` | `visibility.keyframes_open = true` | `shell.rs:393-398`, `timeline_view.rs:115` |
| `both` | both scopes + keyframes open | `shell.rs:393-398`, `timeline_view.rs:116-119` |

Any state not in this table is recorded as **`manual/none`** — the GPUI side must be driven by
real pointer/keyboard events and has no seeded capture state.

### 0.4 Comparison dimension legend

`G` = geometry (rects, gaps, radii, canvas sizes) · `S` = strings (labels, counts, empty states)
· `C` = controls (inventory, states, value ranges) · `Z` = z-order / stacking ·
`A` = animation (durations, easings, transitions) · `Col` = colors / tokens.
A scenario lists the dimensions that discriminate a correct port; "all six" means all apply.

### 0.5 Status vocabulary

`documented` → `captured-react` → `captured-gpui` → `superimposed`. All scenarios start
`documented`.

---

## A. Media import and the resulting clips / thumbnails / waveforms (S001–S010)

### S001 — Import a video file through the navbar / Media panel
- **Context:** Edit workspace, empty or populated project; `Media` tab of the left-bottom panel.
- **Click path:** `document.querySelector('[title="Import media"]').click()` → hidden
  `<input>` (`accept=MEDIA_ACCEPT`, `multiple`) → `DOM.setFileInputFiles` + dispatch `change`.
  Alternate entry: navbar `File` menu → `Import…` (`Ctrl+I`), `[inferred] button:has-text("File")`
  then `[inferred] div:text-is("Import…")`.
- **Expected state / strings:** In the browser build no media row appears; `handleFileUpload()`
  routes every byte through `octavius_ingest_blob_*` (Tauri IPC), absent off-shell. The
  import control itself renders at **(162.3,602.4,72.4×30.5)** with native `title="Import media"`.
- **Screenshots:** `react/S001_import_video.png` · `gpui/S001_import_video.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `docs/10_UI_PORT_ATLAS/all-about-front-end/DEEP_UI_AUDIT_AND_GPUI_GAP.md:29-38,118-127`;
  `apps/editor-ui/src/features/editor/panels/project-panel.tsx:1004`

### S002 — Import an audio file
- **Context:** same as S001, file picker `accept` includes audio types.
- **Click path:** same file-input path as S001 with a `.wav`/`.mp3` fixture; or menu rail
  `Audio` → upload button `Upload Audio` (`[inferred] button:text-is("Upload Audio")`).
- **Expected state / strings:** no clip off-shell; `handleAddAudio`/`addFileToTimeline` path is
  native-bound. Media toolbar `Audio` dropdown footer label `Upload Audio` is visible when open.
- **Screenshots:** `react/S002_import_audio.png` · `gpui/S002_import_audio.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:536-548,706-722`;
  `DEEP_UI_AUDIT_AND_GPUI_GAP.md:29-38`

### S003 — Import an image file
- **Context:** Media panel or Images menu rail (`Images ▸ Upload Image`).
- **Click path:** `[inferred] button:text-is("Upload Image")` inside the Images dropdown, or
  the shared file input.
- **Expected state / strings:** no off-shell image row; the Images rail grid still shows
  `Search images...` input (`h-8 text-xs`) and `Load more` button when a Pexels key is present.
- **Screenshots:** `react/S003_import_image.png` · `gpui/S003_import_image.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:597-612,706-722`

### S004 — Resulting video clip and thumbnail on the timeline
- **Context:** a project with an imported video (native shell) or an injected `acs_project_v1`
  fixture (browser capture).
- **Click path:** inject fixture with a `video` clip having a non-`blob:` `details.src` and a
  `mediaAssets` **array**; then `[inferred] .timeline-clip` / inspect the clip rect.
- **Expected state / strings:** clip lane height `TRACK_HEIGHT=36`, clip border radius 3px
  (2px if `width<8`), border 1px (1.5px selected); label shown only when `width≥40` at
  `text-[9px] px-1.5 py-0.5`. Thumbnail filmstrip is native-rendered.
- **Screenshots:** `react/S004_video_clip_thumbnail.png` · `gpui/S004_video_clip_thumbnail.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:54-65,91-96`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:23-25`

### S005 — Resulting audio clip and waveform
- **Context:** `audio` clip on an audio track.
- **Click path:** select the audio clip, inspect the waveform canvas under the clip.
- **Expected state / strings:** `SAMPLES_PER_PX=1`, `MIN_SAMPLES=32`, `MAX_SAMPLES=800`,
  `POINTS_PER_CYCLE=4`; LRU `maxEntries=256`, `maxBytes=64 MiB`; `maxH=height*0.42`, `cy=height/2`;
  `waveformWidth = round(max(width,2)/4)*4`. Off-shell no waveform pixels are produced.
- **Screenshots:** `react/S005_audio_waveform.png` · `gpui/S005_audio_waveform.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, Col
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:98-100`; `MISSED_AND_STUBS.md:72-85`

### S006 — Resulting image clip thumbnail
- **Context:** `image` clip (track group `video`).
- **Click path:** inject an image clip with `details.src` non-blob; select it.
- **Expected state / strings:** `FILE_TYPE_TO_TRACK_GROUP.image = "video"`; track created as
  V-group; no native thumbnail off-shell.
- **Screenshots:** `react/S006_image_clip.png` · `gpui/S006_image_clip.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:58-63`; `research/01_TEXT.md:274-284`

### S007 — Media panel list view with grouped counts
- **Context:** left-bottom panel, `Media` tab, list mode.
- **Click path:** `document.querySelector('[title="List view"]').click()`; read group headers.
- **Expected state / strings:** groups `VIDEOS (2)` and `AUDIO (1)` (counts from fixture); each
  row `396×32.5` with `0:06 · 1280×720`; search box placeholder `Search assets...`.
- **Screenshots:** `react/S007_media_list.png` · `gpui/S007_media_list.png`
- **GPUI hook:** `manual/none` (GPUI media panel has no populated asset rows — `Partial`)
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:118-125,169`; `research/08_MENUS_TOOLBARS.md:997`

### S008 — Media panel grid view and `+ Add` buttons
- **Context:** same panel, grid mode.
- **Click path:** `document.querySelector('[title="Grid view"]').click()`.
- **Expected state / strings:** rows replaced by media cards each carrying a violet `+ Add`
  button; not present in list view.
- **Screenshots:** `react/S008_media_grid.png` · `gpui/S008_media_grid.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:52-54,125`

### S009 — `Create New` menu in the Media panel
- **Context:** Media tab footer button `Create New` at **(8,853.5,380×34.5)**.
- **Click path:** `[inferred] button:text-is("Create New").click()`.
- **Expected state / strings:** menu at **(198,730,160×94), z=10001** with `Folder`,
  `Adjustment Layer`, `Color Matte`.
- **Screenshots:** `react/S009_create_new_menu.png` · `gpui/S009_create_new_menu.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:53,126-127`; `apps/editor-ui/src/features/editor/panels/project-panel.tsx:1089`

### S010 — Program Monitor native-only preview message
- **Context:** center Program Monitor, no native renderer.
- **Click path:** load the static export, read the monitor body text.
- **Expected state / strings:** `Preview is available in the desktop app`. Transport,
  Fit/Fill/1:1, Perf/Balanced/Quality, Full, zoom % are present. GPUI currently shows divergent
  copy (`Click to upload / Import media from the Media panel`) — compare strings.
- **Screenshots:** `react/S010_program_preview_boundary.png` · `gpui/S010_program_preview_boundary.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C, Col (G for monitor chrome)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:31-35,133-134,168`; `MISSED_AND_STUBS.md:74`

---

## B. Video-effects catalogue and application (S011–S020)

### S011 — Effects tab `EFFECTS 122` sub-tab
- **Context:** left-bottom panel `Effects` tab at (198,558,198×34.5).
- **Click path:** `[inferred] [role="tab"]:has-text("Effects")` then read sub-tab bar at
  y=593.7: `EFFECTS 122` (x=0), `AUDIO 32` (x=132), `TRANSITIONS 112` (x=264), each 132×31.
- **Expected state / strings:** `EFFECTS 122`, `AUDIO 32`, `TRANSITIONS 112`; search
  `Search effects…`; footer `Double-click to apply · Drag to clip`.
- **Screenshots:** `react/S011_effects_catalogue.png` · `gpui/S011_effects_catalogue.png`
- **GPUI hook:** `manual/none` (GPUI transitions panel uses a wrong model — see S045)
- **Compare:** G, S, C, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:50,128-130`; `EFFECTS_CATALOG.md:13-15`;
  `apps/editor-ui/src/features/editor/panels/effects-tab/part_02.tsx:401-461`

### S012 — Expand/collapse an effects category accordion
- **Context:** Effects catalogue, 21 categories in fixed order (Adjust … Utility).
- **Click path:** `[inferred] button:has-text("Blur & Sharpen").click()`; verify row count changes.
- **Expected state / strings:** Adjust 4, Blur & Sharpen 10, Color Correction 9, Channel 1,
  Distort 9, Film Impact 17, Generate 8, Image Control 8, Keying 5, Lights 9, Noise & Grain 1,
  Perspective 3, Stylize 15, Time 2, Transform 13, Utility 8 (and remaining categories per source).
- **Screenshots:** `react/S012_effect_accordion.png` · `gpui/S012_effect_accordion.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:26-50`

### S013 — Search the effects catalogue
- **Context:** `Search effects…` input in the Effects sub-tab.
- **Click path:** `[inferred] input[placeholder="Search effects…"]` → type `gaussian`.
- **Expected state / strings:** list filters to Gaussian Blur (and any matching `[Rust]` variants);
  default list restored on clear.
- **Screenshots:** `react/S013_effect_search.png` · `gpui/S013_effect_search.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:13-15`; `apps/editor-ui/src/features/editor/panels/effects-tab/part_02.tsx:442`

### S014 — Apply a generic video effect by double-click
- **Context:** a `video` clip selected; Effects sub-tab open.
- **Click path:** `[inferred] div[title*="Double-click to apply"].dispatchEvent(new MouseEvent('dblclick',{bubbles:true}))`
  on e.g. `Sharpen` or `Brightness`.
- **Expected state / strings:** `APPLY_EFFECT` → Applied Effects count increments; header becomes
  `Applied Effects (n)`; selection set to the clip; native mirror logs `fx-apply`.
- **Screenshots:** `react/S014_apply_effect_dblclick.png` · `gpui/S014_apply_effect_dblclick.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:153-157`; `UX_AND_INTERACTIONS.md:270-271`

### S015 — Apply a video effect by dragging onto a clip
- **Context:** same catalogue, timeline visible.
- **Click path:** CDP `Input.dispatchDragEvent` from a tile carrying
  `dataTransfer {type:"video-effect", effectKind, effectName}` onto a timeline clip rect.
- **Expected state / strings:** effect appended to `appliedEffects`; Applied Effects drawer
  expands; no duplicate when dropped on a non-clip area.
- **Screenshots:** `react/S015_apply_effect_drag.png` · `gpui/S015_apply_effect_drag.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:155`

### S016 — Apply via hover `Apply` button
- **Context:** catalogue card hover state.
- **Click path:** `[inferred] button:text-is("Apply")` inside a hovered card row.
- **Expected state / strings:** category accordion rows expose per-row `Apply`; applying
  increments `Applied Effects (n)`.
- **Screenshots:** `react/S016_effect_apply_button.png` · `gpui/S016_effect_apply_button.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:50,130`; `EFFECTS_CATALOG.md:153-155`

### S017 — Disabled Film Impact effect rows
- **Context:** Film Impact category (17 effects).
- **Click path:** expand Film Impact accordion; inspect rows.
- **Expected state / strings:** `FI Alpha FX`, `FI Blur FX`, … `FI Camera Shake FX`; rows
  `opacity-40 cursor-not-allowed`, badge `Disabled`, tooltip `… — disabled (coming soon)`.
- **Screenshots:** `react/S017_film_impact_disabled.png` · `gpui/S017_film_impact_disabled.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:28-30,39`

### S018 — `[Rust]` suffix badges on native-adopted effects
- **Context:** any catalogue category; 105 of 122 video kinds carry the suffix.
- **Click path:** inspect rendered effect names for `[Rust]`.
- **Expected state / strings:** names such as `Gaussian Blur [Rust]`; 17 Film Impact remain
  unsuffixed/disabled.
- **Screenshots:** `react/S018_rust_badges.png` · `gpui/S018_rust_badges.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:26-30`

### S019 — Applied Effects section count and bypass state
- **Context:** Effect Controls panel, clip with 0→8 effects.
- **Click path:** apply 8 effects; read header and BYPASS button; click it.
- **Expected state / strings:** `Applied Effects (0)` → `Applied Effects (8)`; empty hint
  `No effects applied. Drag effects from the Effects tab or use keyboard shortcuts.` plus
  `Ctrl+Shift+C = Copy | Ctrl+Shift+V = Paste`; BYPASS label toggles `BYPASS`→`BYPASSED`,
  title `Bypass all effects`→`Enable all effects`; bypassed = orange `rgba(245,158,11,0.15)`.
- **Screenshots:** `react/S019_applied_effects_bypass.png` · `gpui/S019_applied_effects_bypass.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `research/03_EFFECT_CONTROLS.md:431-489`; `EFFECTS_CATALOG.md:151-152`

### S020 — Audio catalogue sub-tab `AUDIO 32`
- **Context:** Effects tab → `AUDIO 32`.
- **Click path:** `[inferred] [role="tab"]:has-text("AUDIO 32")`.
- **Expected state / strings:** `VOLUME 4`, `EQ 8`, `DYNAMICS 5…` category counts; 32 shown of
  45 definitions; statuses `Analysis`, `Soon`, `Preview`; rack presets Voice Cleanup,
  Podcast Voice, Music Under Voice, Telephone, Small Room Ambience, Broadcast Loudness.
- **Screenshots:** `react/S020_audio_catalogue.png` · `gpui/S020_audio_catalogue.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:51,128-130`; `EFFECTS_CATALOG.md:55-58`

---

## C. Custom effect panels over an applied clip (S021–S036)

> All ten panels are routed by `renderCustomEffectPanel({effect, clipId, onRemove, isMuted})`;
> shared wrapper `border-b border-border/20 last:border-b-0`, muted → `opacity-50`.
> Sources: `research/03_EFFECT_CONTROLS.md:700-724`; `EFFECTS_CATALOG.md:90-129`.
> Populate the inspector by injecting 8 effects (Lumetri + Gaussian Blur + Crop + …) on a
> `video` clip: measured census **73 sliders, 72 numeric inputs, 5211 characters**.

### S021 — Lumetri Color panel shell (58 controls / 6 sections)
- **Context:** Effect Controls, Lumetri applied, panel expanded.
- **Click path:** `[inferred] div:has-text("Lumetri Color")` → header chevron click; enumerate
  section headers.
- **Expected state / strings:** six sections `Basic Correction`, `Creative`, `Curves`,
  `Color Wheels`, `HSL Secondary`, `Vignette`; 58 catalogue controls; each panel embeds
  `EffectMaskEditor` at the bottom.
- **Screenshots:** `react/S021_lumetri_shell.png` · `gpui/S021_lumetri_shell.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:92-109,109-118`; `research/03_EFFECT_CONTROLS.md:700-724`

### S022 — Lumetri Basic Correction
- **Context:** Lumetri §1.
- **Click path:** focus the `Input LUT` native select; drag `Temperature` slider.
- **Expected state / strings:** Input LUT options `None`, `ARRI LogC`, `ARRI LogC2 Rec.709`,
  `Sony S-Log/S-Log2`, `Canon C-Log/C-Log3`, `RED Log/Log3G`, `Panasonic V-Log`, `Fuji F-Log`,
  `DJI D-Log`; Temperature/Tint ±100, Saturation 0–200%, Exposure ±5/0.01,
  Contrast/Highlights/Shadows/Whites/Blacks ±100; row `label w-16 9px`, `slider h-1`,
  `input w-12 h-5 text-[9px]`, unit `w-4 text-[8px]`.
- **Screenshots:** `react/S022_lumetri_basic.png` · `gpui/S022_lumetri_basic.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:112`

### S023 — Lumetri Creative (color wheels / Look select)
- **Context:** Lumetri §2.
- **Click path:** open `Look` select; inspect two 80px color wheels.
- **Expected state / strings:** Look options `None, Cinematic, Vintage, B&W, Vibrant, Muted,
  Film, Warm, Cool, High Contrast, Faded`; Color Space `Rec.709/2020, P3 DCI/D65, sRGB`;
  Intensity 0–100%, Faded Film, Sharpen, Vibrance ±100, Saturation −100..200; two **80px**
  wheels with **100px** outer rings; Tint Balance ±100.
- **Screenshots:** `react/S023_lumetri_creative.png` · `gpui/S023_lumetri_creative.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:113`; `MISSED_AND_STUBS.md:100` (catalogue vs UI saturation default)

### S024 — Lumetri Curves graph interaction
- **Context:** Lumetri §3.
- **Click path:** click a channel tab `Master/R/G/B`; drag a 20×20 control point; double-click / right-click to remove.
- **Expected state / strings:** `CurveGraph` height 200; grid at 0/51/102/153/204/255;
  control points 12×12 white, hit radius 15; Hue-Sat curves green `#22c55e`, yellow `#eab308`,
  violet `#8b5cf6`; eyedropper Chrome/Edge only; `+` inserts 3-point kernel; RAF sync ~33ms.
- **Screenshots:** `react/S024_lumetri_curves.png` · `gpui/S024_lumetri_curves.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:114`

### S025 — Lumetri Color Wheels + amount sliders
- **Context:** Lumetri §4.
- **Click path:** toggle `Comparison View` / `Face Detection`; drag `Shadows amount` slider.
- **Expected state / strings:** three 80px wheels + outer rings, each with a vertical
  20×80px amount slider with `aria-label` `Shadows amount`, `Midtones amount`,
  `Highlights amount`; `Apply Match` button.
- **Screenshots:** `react/S025_lumetri_wheels.png` · `gpui/S025_lumetri_wheels.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:115`

### S026 — Lumetri HSL Secondary
- **Context:** Lumetri §5.
- **Click path:** click `Set`, double-click a dual-thumb Hue range; toggle Show Mask.
- **Expected state / strings:** Set/Add/Remove keys with 12px Pipette + hint text; dual-thumb
  Hue 0–360 / Sat 0–100 / Luma 0–100 (double-click resets); mask badge `Gray/Color/Coloured`
  with 12px swatch + hex; Show Mask / Color|Gray|Coloured / Invert / Reset; Refine
  Denoise/Blur/Feather 0–100 (default 2); 60px correction wheel, Temperature/Tint/Contrast
  ±100, Sharpen, Saturation.
- **Screenshots:** `react/S026_lumetri_hsl.png` · `gpui/S026_lumetri_hsl.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:116`

### S027 — Lumetri Vignette
- **Context:** Lumetri §6.
- **Click path:** set `Amount` +100, toggle `Invert`.
- **Expected state / strings:** Amount ±100 (default 0), Midpoint 0–100 (50), Roundness ±100
  (0), Feather 0–100 (50), 14px Invert checkbox.
- **Screenshots:** `react/S027_lumetri_vignette.png` · `gpui/S027_lumetri_vignette.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:117`

### S028 — ASC CDL custom panel
- **Context:** ASC CDL applied to a video clip.
- **Click path:** expand each of the four sections; adjust `Slope R`.
- **Expected state / strings:** four collapsible sections (12px checkbox, 10px title, 12px
  reset); rows label `text-[9px] w-5`, slider `h-1`, input `w-14 h-5 text-[9px]`;
  Slope R/G/B `1.0;0..4/.01`; Offset R/G/B `0;−0.25..0.25/.01`; Power R/G/B `1.0;0.1..4/.01`;
  Saturation `1.0;0..4/.01`; menu offers only `Remove`.
- **Screenshots:** `react/S028_asc_cdl.png` · `gpui/S028_asc_cdl.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:120`; `research/03_EFFECT_CONTROLS.md:708-719`

### S029 — Color Balance custom panel
- **Context:** Color Balance applied.
- **Click path:** change View Mode to `High Contrast Preview`; adjust `Shadow R`.
- **Expected state / strings:** View Mode options `Color`, `Monochrome Preview`,
  `High Contrast Preview`; when high-contrast, Threshold/Softness 0–100 with `w-8 h-4` inputs;
  three groups × R/G/B rows (`text-[8px] w-4`, slider `h-1` −100..100, input
  `w-8 h-4 text-[9px]`); `Preserve Luminosity` checkbox; `Reset All`.
- **Screenshots:** `react/S029_color_balance.png` · `gpui/S029_color_balance.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:121`

### S030 — Tint custom panel and eyedropper
- **Context:** Tint applied.
- **Click path:** click the `Map Black To` color input; click the 10px Pipette.
- **Expected state / strings:** `Map Black To` / `Map White To` native `<input type=color>`
  20×16; 10px Pipette (EyeDropper API; else `alert("Eyedropper requires Chrome or Edge")`);
  12px reset; `Amount to Tint` 0–100% RAF-coalesced; header `PresetDropdown`.
- **Screenshots:** `react/S030_tint.png` · `gpui/S030_tint.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:122`

### S031 — Extract custom panel
- **Context:** Extract applied.
- **Click path:** set `Black Input` = 20; toggle `Invert`.
- **Expected state / strings:** `Black Input`/`White Input` 0–255 step 1, `Softness` 0–100,
  `Invert` 12px checkbox; WebGL profile.
- **Screenshots:** `react/S031_extract.png` · `gpui/S031_extract.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:123`

### S032 — Camera Blur custom panel
- **Context:** Camera Blur applied.
- **Click path:** drag `Percent Blur`.
- **Expected state / strings:** `Percent Blur` 0–100%, input `w-10 h-4`, `%` suffix, reset→0.
- **Screenshots:** `react/S032_camera_blur.png` · `gpui/S032_camera_blur.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:124`

### S033 — Directional Blur custom panel
- **Context:** Directional Blur applied.
- **Click path:** set `Direction`=90, `Blur Length`=10.
- **Expected state / strings:** `Direction` 0–360° reset→0; `Blur Length` 0–200 px
  reset→10; both `.toFixed(1)`.
- **Screenshots:** `react/S033_directional_blur.png` · `gpui/S033_directional_blur.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:126`

### S034 — Gaussian Blur custom panel
- **Context:** Gaussian Blur applied (one of the 8-effect inspector fixture).
- **Click path:** set `Blurriness`=12; change `Blur Dimensions` to `Horizontal`; uncheck
  `Repeat Edge Pixels`.
- **Expected state / strings:** `Blurriness` 0–100 step 0.5 reset→0; `Blur Dimensions` select
  `Horizontal and Vertical` / `Horizontal` / `Vertical` reset→both; `Repeat Edge Pixels`
  12px checkbox reset→**true**. (Catalogue says `Bluriness 0–100/0.5 px` — string discrepancy
  to compare.)
- **Screenshots:** `react/S034_gaussian_blur.png` · `gpui/S034_gaussian_blur.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:35,127`

### S035 — Reduce Flicker custom panel
- **Context:** Reduce Interlace Flicker applied.
- **Click path:** drag `Softness`.
- **Expected state / strings:** `Softness` 0–1 step 0.01, `w-12 h-4`, `.toFixed(2)`, reset→0.
- **Screenshots:** `react/S035_reduce_flicker.png` · `gpui/S035_reduce_flicker.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:125`

### S036 — Unsharp Mask custom panel
- **Context:** Unsharp Mask applied.
- **Click path:** set Amount=120, Radius=2, Threshold=5.
- **Expected state / strings:** `Amount` 0–500%, `Radius` 0.1–64 px (`.toFixed(3)`),
  `Threshold` 0–255 (`.toFixed(2)`).
- **Screenshots:** `react/S036_unsharp_mask.png` · `gpui/S036_unsharp_mask.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:128`

---

## D. Audio effects, graphs, meters, and the floating Audio Graph (S037–S044)

### S037 — Apply an audio effect to an audio clip
- **Context:** `audio` clip selected; `AUDIO 32` catalogue tab.
- **Click path:** double-click an audio effect card (e.g. `Parametric EQ`) → inspect Applied Effects.
- **Expected state / strings:** audio effect renders `<AudioFxCard>`; Applied Effects count
  increments; native `syncAudioEffectParam` called for numeric changes.
- **Screenshots:** `react/S037_apply_audio_fx.png` · `gpui/S037_apply_audio_fx.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/03_EFFECT_CONTROLS.md:539-569`; `EFFECTS_CATALOG.md:55-58`

### S038 — Generic audio-FX card control types
- **Context:** applied audio effect with range/select/toggle/color controls.
- **Click path:** manipulate each control type in the card body.
- **Expected state / strings:** range → 4px slider / 52px numeric / 16px reset;
  color → `EffectColorControl` 20×20 swatch, popover `w-44`, hex + Cancel/OK;
  select → 9px transparent bg, 40%-alpha border, 4px radius;
  toggle → **32×16px** pill, 12×12 white knob translated 16px;
  text → 20px tall, zinc-900/60 bg.
- **Screenshots:** `react/S038_audio_fx_controls.png` · `gpui/S038_audio_fx_controls.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `research/03_EFFECT_CONTROLS.md:619-658`; `research/07_CONTROLS.md:788-847`

### S039 — Professional rotary knob drag (audio FX)
- **Context:** audio effect with rotary presentation (freq/gain knobs).
- **Click path:** `role="slider"` div → `pointerdown` at knob center, move up 75px, release.
- **Expected state / strings:** `SIZE_PX {compact:52, regular:68, expanded:88}`; START −135°,
  END +135°, SWEEP 270°; 27 ticks every 10°; full range over **150px** vertical travel;
  Shift = 12% fine; wheel Shift=fineStep/Ctrl=10×; quantize snaps to absolute `step` multiples
  from zero; context menu items `Reset to <v>`, `Set to minimum (<v>)`, `Set to maximum (<v>)`,
  `Copy value`, `Paste value`.
- **Screenshots:** `react/S039_rotary_drag.png` · `gpui/S039_rotary_drag.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/07_CONTROLS.md:514-695`

### S040 — Audio effect preset dropdown and clear
- **Context:** applied effect exposing presets (e.g. Gaussian Blur-style `Preset` row).
- **Click path:** select `Cinematic`; click the hover-revealed `×`.
- **Expected state / strings:** row `Preset` (56px label); first option `Select...`; title
  `Applied: <name>` / `Choose a starting point`; clear button title
  `Clear applied preset (keeps current values)`, glyph `×`, 16×16.
- **Screenshots:** `react/S040_fx_preset.png` · `gpui/S040_fx_preset.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/03_EFFECT_CONTROLS.md:660-687`; `EFFECTS_CATALOG.md:75-79`

### S041 — Audio effect graph (native-probe curve)
- **Context:** effect with a visualization (EQ, compressor, delay, reverb, modulation…).
- **Click path:** inspect canvas under the applied-effect card.
- **Expected state / strings:** canvas class `w-full block rounded-[6px] bg-[#0D0E14] ring-1
  ring-white/[0.045]`; `PAD_X=6`, `PAD_Y=3`; axis labels `20 100 1k 10k 20k`;
  `Curve probe unavailable (native engine)` off-shell; METRIC/MODEL labels
  `MIX / post-rack`, `curve from native probe`, `MODEL`, `LIVE`/`HOLD`, teal `MEAS`.
  `EqCurveGraphV2` node defaults 2500 Hz / +4.9 dB / Q 1.20 (mismatch with
  `parametricEqBands()` band3 4000 Hz — compare).
- **Screenshots:** `react/S041_audio_graph.png` · `gpui/S041_audio_graph.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/04_AUDIO_GRAPHS.md:108-130,186-204,315,320-342`

### S042 — Audio health banner bypass / reset
- **Context:** applied audio effect row with the health banner.
- **Click path:** click banner `Bypass` then `Reset`.
- **Expected state / strings:** bypass writes `enabled:false`; reset stamps
  `_resetAt: Date.now()` on the effect params.
- **Screenshots:** `react/S042_audio_health.png` · `gpui/S042_audio_health.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C
- **Status:** documented
- **Sources:** `research/03_EFFECT_CONTROLS.md:516-521`; `EFFECTS_CATALOG.md:159`

### S043 — Floating Audio Graph panel
- **Context:** Audio workspace; audio graph panel mounted.
- **Click path:** drag `.audio-graph-panel-handle`; click
  `document.querySelector('[aria-label="Close audio graph panel"]').click()`; press Escape.
- **Expected state / strings:** window `absolute top-6 right-6 z-50 w-[560px] h-[560px]
  rounded-2xl bg-card/95 backdrop-blur`; title `Audio Graph`; tooltip `Close (Esc)` (250ms);
  clip line `clip.name` or `No clip with live audio effects under playhead`; cards `Waveform`,
  `Spectrum (20 Hz – 20 kHz, log)` (en dash); readouts `Dry Peak` / `Wet Peak`; footnote
  `Dry = signal entering the effect rack; Wet = signal leaving it. The graph is passive —
  adjusting sliders updates it in real time without ever touching playback.`
- **Screenshots:** `react/S043_audio_graph_window.png` · `gpui/S043_audio_graph_window.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/04_AUDIO_GRAPHS.md:388-400`; `apps/editor-ui/src/features/editor/panels/audio-graph-panel.tsx:118`

### S044 — Audio workspace analysis / loudness target
- **Context:** Audio workspace, analysis dock.
- **Click path:** inspect `[aria-label="Analysis"]` and `[aria-label="Loudness target"]` controls.
- **Expected state / strings:** analysis workspace root `aria-label="Analysis"`; loudness
  target `aria-label="Loudness target"`; rack graphs need native taps and show empty layout
  off-shell.
- **Screenshots:** `react/S044_audio_analysis.png` · `gpui/S044_audio_analysis.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `apps/editor-ui/src/features/editor/panels/audio-workspace/analysis-workspace.tsx:56`;
  `analysis-dock.tsx:300`; `MISSED_AND_STUBS.md:79`

---

## E. Transitions (S045–S050)

### S045 — Transitions catalogue sub-tab `TRANSITIONS 112`
- **Context:** Effects tab → Transitions sub-tab (x=264, 132×31).
- **Click path:** `[inferred] [role="tab"]:has-text("TRANSITIONS 112")`; read groups.
- **Expected state / strings:** groups `DISSOLVE`, `WIPE`, `SLIDE`, `LIGHTS`, `TEXT`, `GRUNGE`,
  `ANIMATION`, `TRANSFORMERS`, `SMART`, `IMMERSIVE`; 112 rows; badges `Approx`, `Soon`;
  `Soon` rows never apply. GPUI's panel instead shows `Apply at Auto/Start/End/Between` and
  FILM IMPACT — a **wrong model** to compare against.
- **Screenshots:** `react/S045_transitions_catalogue.png` · `gpui/S045_transitions_catalogue.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:52,128-130,170`; `EFFECTS_CATALOG.md:62-68`

### S046 — DISSOLVE / WIPE group expansion
- **Context:** Transitions sub-tab, list view.
- **Click path:** `[inferred] div:has-text("DISSOLVE")`; read child rows.
- **Expected state / strings:** DISSOLVE: `Cross Dissolve`, `Dip to Black`, `Non-Additive
  Dissolve`, `Burn Alpha`, `Dip to Color`, `Luma Fade`, `Film Dissolve`, `Dip to White`, legacy
  variants; WIPE: `Linear`, `Clock`, `Iris Round`, `Star`, `Radial`, `Iris Box`, `Iris Diamond`,
  `Iris Cross`, `Inset`.
- **Screenshots:** `react/S046_transition_groups.png` · `gpui/S046_transition_groups.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C, G
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:65-68`

### S047 — Apply a transition by dragging onto a clip junction
- **Context:** two adjacent clips on a video track.
- **Click path:** drag a transition tile (70×70 preview, `background-size:cover`) onto the
  junction; read resulting overlay.
- **Expected state / strings:** `visualWidth = max(durationMs * pixelsPerMs, 8)`; top =
  `trackTop + clipHeight*0.2`, height = `clipHeight*0.6`; label `text-[8px]`; resize handles
  `w-1` (4px). Transition group `video`.
- **Screenshots:** `react/S047_apply_transition.png` · `gpui/S047_apply_transition.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:79-81`; `research/08_MENUS_TOOLBARS.md:641-649`

### S048 — Transition controls drawer (Duration / Easing / Reverse)
- **Context:** applied transition selected; Transition panel open.
- **Click path:** set
  `document.querySelector('[aria-label="Duration"]')`, `[aria-label="Easing"]`, and
  `[aria-label="Reverse direction"]`.
- **Expected state / strings:** grounded aria-labels `Duration`, `Easing`, `Reverse direction`;
  visible row label `Reverse direction` (`text-[10px] text-foreground/80`); duration values
  include `0s` / `0.33s` in the catalogue list.
- **Screenshots:** `react/S048_transition_controls.png` · `gpui/S048_transition_controls.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `apps/editor-ui/src/features/editor/panels/transition-panel.tsx:497,511,537,545`;
  `DEEP_UI_AUDIT_AND_GPUI_GAP.md:170`

### S049 — Approx / Soon transition badges
- **Context:** Transitions list.
- **Click path:** inspect badges on rows.
- **Expected state / strings:** `Approx` = closest kernel match; `Soon` = pending kernel,
  never applied (visually styled as disabled/pending).
- **Screenshots:** `react/S049_transition_badges.png` · `gpui/S049_transition_badges.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:62-65`

### S050 — Center Keyframe Panel ▸ Transitions tab
- **Context:** center sub-tabs at y=59: `Transitions` (1022.2), `Keyframes` (1105.2),
  `Curve` (1188.2), each 81×29.
- **Click path:** `[inferred] [role="tab"]:has-text("Transitions")` in center panel.
- **Expected state / strings:** shows the first browser transition list with DISSOLVE/WIPE
  groups (same catalogue as S046).
- **Screenshots:** `react/S050_center_transitions_tab.png` · `gpui/S050_center_transitions_tab.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:135-136`; `EFFECTS_CATALOG.md:65-68`

---

## F. Text effects, animations (12 cards), presets (24+) on a text clip (S051–S058)

### S051 — Text tab empty state
- **Context:** right sidebar Text tab; no text/caption clip selected.
- **Click path:** clear selection; read panel body.
- **Expected state / strings:** 16px `Clock` at opacity 0.4 + `Select a text or caption clip`.
- **Screenshots:** `react/S051_text_empty.png` · `gpui/S051_text_empty.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C, Col
- **Status:** documented
- **Sources:** `research/01_TEXT.md:53-62`; `CAPTIONS_RECORDING_AND_DIALOGS.md:97-101`

### S052 — Text tab with a text clip: header and Edit section
- **Context:** a `text` clip selected (create via menu rail `Add text`).
- **Click path:** click `Add text` (`[inferred] div:text-is("Add text")`); read Text panel.
- **Expected state / strings:** header `{n} clips` or name + `TEXT` badge; section order
  `Text → Presets → Format → Colors → Effects → Background → Transform → Animation`;
  `Edit` section open by default; `Text Box` label, character counter
  `22 characters` for default `Heading and some body`, textarea placeholder `Enter text`,
  min-height 84px → 180px with `[aria-pressed]` toggle titled `Expand editor` /
  `Collapse editor`.
- **Screenshots:** `react/S052_text_edit.png` · `gpui/S052_text_edit.png`
- **GPUI hook:** `manual/none` (GPUI Text tab is a static placeholder)
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `research/01_TEXT.md:85-110,165-199`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:88-97,177`

### S053 — Font picker popover
- **Context:** Text/Subtitle panel, `Font` row.
- **Click path:** click the 28px font trigger (`bg #202027`, default `Inter Variable`);
  type into `[inferred] input[placeholder="Search fonts..."]`; click a font row; click
  `[aria-label="Add to favorites"]`.
- **Expected state / strings:** popover `z-[300] w-64 p-0`; search `Search fonts...`;
  category chips; font rows with 72×32 `AaBbCcDd` swatch; `Star` 14px, filled `#A78BFA` when
  favorite; face rows show `Check` 10px, active `bg-emerald-500/15 text-emerald-300`;
  weight options `100`…`900`.
- **Screenshots:** `react/S053_font_picker.png` · `gpui/S053_font_picker.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/01_TEXT.md:201-226`; `apps/editor-ui/src/features/editor/panels/components/text-section.tsx:297`

### S054 — Text presets: TITLE / IMPACT / Treatments
- **Context:** Text panel Presets section.
- **Click path:** click chips `Title`, `Impact`, `Glow Border`, `Yellow Highlight`.
- **Expected state / strings:** typography chips `Title, Heading, Subtitle, Body, Impact,
  Elegant`; treatments `Bold White, Uppercase, Glow Border` (`#00ffff` stroke),
  `Yellow Highlight` (`#ffde00` box), `Red Border` (`#ff3333` stroke); active chip border
  `rgba(167,139,250,0.55)`, bg `rgba(167,139,250,0.14)`; `aria-pressed` reflects state.
- **Screenshots:** `react/S054_text_presets.png` · `gpui/S054_text_presets.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/01_TEXT.md:118-137,237-243`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:91-94`;
  `EFFECTS_CATALOG.md:81-86`

### S055 — Text Format / Colors / Effects / Background / Transform sections
- **Context:** Text panel body scrolled through all sections.
- **Click path:** expand `Styling` (closed by default) and `Transform` (closed by default);
  toggle Bold/Italic, Case dropdown, Fill color picker.
- **Expected state / strings:** Format rows `Style`, `Decor`, `Align` (default center), `Case`
  options `As Typed / uppercase / lowercase / capitalize`; Styling rows `Fill`, `Gradient`
  (`Off`/`linear`/`radial`), `Stroke`, `Shadow`, `Inner`, `Glow`; ColorRow popover
  `z-[300] w-[280px] p-4`, footer `Cancel` / `OK`; Transform rows Position X/Y ±4000,
  Scale 1–500%, Rotation ±360°, Anchor X/Y 0–100% (`research/01_TEXT.md` §8–9).
- **Screenshots:** `react/S055_text_sections.png` · `gpui/S055_text_sections.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/01_TEXT.md:305-375,440-535`; `CAPTIONS_RECORDING_AND_DIALOGS.md:103-117`

### S056 — Text Animation gallery — all 12 cards
- **Context:** Text panel `Animation` section (and Subtitle ▸ Animations).
- **Click path:** scroll to Animation section; enumerate cards.
- **Expected state / strings:** 12 cards `None`, `Slide Up`, `Slide Down`, `Slide Left`,
  `Slide Right`, `Pop Up`, `Pop Down`, `Zoom In`, `Zoom Out`, `Typewriter`, `Spin`, `Flip`,
  `Rotation` (13 with None); preview words `Your Text Here` (gallery) / `Your text here`
  (inspector); live previews 84px, 15px word text, 8px category, 12px chevron rotating 180°.
- **Screenshots:** `react/S056_text_animations.png` · `gpui/S056_text_animations.png`
- **GPUI hook:** `manual/none` (GPUI has no animation cards)
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `research/06_ANIMATIONS.md:663-682`; `CAPTIONS_RECORDING_AND_DIALOGS.md:79-84`;
  `DEEP_UI_AUDIT_AND_GPUI_GAP.md:56,105-106`

### S057 — Expanded animation card: sliders and word selector
- **Context:** an animation card expanded in the gallery.
- **Click path:** click a card chevron; drag Duration; Shift-click two words in the preview.
- **Expected state / strings:** sliders `Duration` 80–1500 step 10, `Word Delay` 0–200 step 5
  (hidden for loops), `Impact` 0–100%, `Motion` 0–100%; word selector click toggles,
  Shift = range, Ctrl/Meta = additive, selected border `#4ea1ff`; per-animation defaults
  e.g. Slide Up 250/40, Typewriter 400/0, Spin 1000/0 loop.
- **Screenshots:** `react/S057_animation_card_expanded.png` · `gpui/S057_animation_card_expanded.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `CAPTIONS_RECORDING_AND_DIALOGS.md:79-84`; `research/06_ANIMATIONS.md:666-679`

### S058 — Text effects layers (Shadow / Glow / Stroke)
- **Context:** Text panel Effects section (`defaultOpen`).
- **Click path:** expand `Text Shadow`; click `+ Add Layer`.
- **Expected state / strings:** types `Text Shadow` (default `{x:2,y:2,blur:4,color:"#000000",
  opacity:0.5,enabled:true}`), `Glow`, `Stroke`; header chevrons 8px, optional `(N layers)`;
  add button exact `+ Add Layer` (`mt-1 h-6 w-full text-[10px] rounded border border-dashed
  border-white/20`); layer card header `Layer {i+1}` + red `Remove` (only when >1 layer);
  sliders Opacity 0–100%, Pos X/Y −50..50px. Outline effect UI was removed by product decision.
- **Screenshots:** `react/S058_text_effect_layers.png` · `gpui/S058_text_effect_layers.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/02_SUBTITLES.md:803-816`; `EFFECTS_CATALOG.md:85-86`;
  `MISSED_AND_STUBS.md:102`

---

## G. Subtitles: Edit / Animations / Presets and word effects (S059–S066)

### S059 — Subtitle tab empty state
- **Context:** right sidebar Subtitle tab, no caption clip.
- **Click path:** clear selection; read panel body.
- **Expected state / strings:** 16px `Clock`, opacity 0.4, `Select a caption clip to edit subtitles`.
- **Screenshots:** `react/S059_subtitle_empty.png` · `gpui/S059_subtitle_empty.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C, Col
- **Status:** documented
- **Sources:** `research/02_SUBTITLES.md:78-91`; `CAPTIONS_RECORDING_AND_DIALOGS.md:49-53`

### S060 — Subtitle Edit tab with a caption clip
- **Context:** caption clip selected; 3 sub-tabs `Edit` (default) / `Animations` / `Presets`.
- **Click path:** select caption clip; read header and sections.
- **Expected state / strings:** tabs `studio-tabbar px-3 h-9`, 11px; header
  `{n} captions` or clip name + `SUBTITLE` badge (10px `#d2c4b3`); inline style color
  `#d2c4b3`, font-size 10px, line-height 12px; section order
  `Text(+Caption Preview), Transform, Layout, Format, Colors, Background, Spacing, Effects`;
  `Caption Preview` label; `showQuickStyles={false}` (no typography chips here).
- **Screenshots:** `react/S060_subtitle_edit.png` · `gpui/S060_subtitle_edit.png`
- **GPUI hook:** `manual/none` (GPUI Subtitle has only a static Edit body)
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `research/02_SUBTITLES.md:74-129,170-198`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:57,99-104,178`

### S061 — Caption Preview word / line selection
- **Context:** Subtitle Edit → Caption Preview (stage bg `#171a21`, padding 12px).
- **Click path:** click `[aria-label="Select line 1"]`; click a `[data-word-index]` span;
  Shift+click another; press Escape.
- **Expected state / strings:** line gutter 16px strip, transparent 2px left border →
  `hover:border-white/20`; whole-caption outline `2px solid #4ea1ff` + radius 6px; selected
  word border `1px solid #4ea1ff` + radius 4px; states `caption`→`line`→`word`→`multi-word`;
  preview placeholder `Caption preview`; fixed reference width 800; panel height
  `max(120, min(200, contentHeight))`.
- **Screenshots:** `react/S061_caption_preview_selection.png` · `gpui/S061_caption_preview_selection.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `research/02_SUBTITLES.md:257-310,312-367,406-416`;
  `apps/editor-ui/src/features/editor/panels/caption-preview.tsx:518`

### S062 — Subtitle word effects (per-word shadow / glow / stroke)
- **Context:** a word selected in Caption Preview; Effects section open.
- **Click path:** select a word; toggle `Shadow` master switch; add a layer; inspect preview.
- **Expected state / strings:** global keys map to per-word maps `wordColors`, `wordWeights`,
  `wordSizes`, `wordShadows`, `wordGlows`, `wordStrokes`, `wordOutlines`, `wordBackgrounds`,
  `wordGradients`, etc.; `normalizeEffectLayers` skips `enabled===false`; glow emits
  `0 0 Rpx color, 0 0 R*0.4px color`; stroke → `WebkitTextStroke` scaled; outline wraps word
  in outer span with `paintOrder:"stroke fill"`, `color:"transparent"`.
- **Screenshots:** `react/S062_word_effects.png` · `gpui/S062_word_effects.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/02_SUBTITLES.md:227-251,371-405,643-655`

### S063 — Subtitle ▸ Animations tab (12 cards)
- **Context:** caption clip selected, `Animations` sub-tab (1349.2,54).
- **Click path:** `[inferred] [role="tab"]:has-text("Animations")` within Subtitle panel.
- **Expected state / strings:** 12 cards + None; 474 chars of panel text; previews 84px with
  `Your Text Here`; identical catalogue to S056. The GPUI Animations body is **absent**.
- **Screenshots:** `react/S063_subtitle_animations.png` · `gpui/S063_subtitle_animations.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:57,105-106,178`; `CAPTIONS_RECORDING_AND_DIALOGS.md:79-84`

### S064 — Subtitle ▸ Presets tab (24+ templates)
- **Context:** `Presets` sub-tab (1442.1,73.5).
- **Click path:** `[inferred] [role="tab"]:has-text("Presets")` within Subtitle panel; click a
  template card.
- **Expected state / strings:** 24+ named templates in groups `Neon`, `Bold`, `Minimal`, `Viral`,
  `Cinematic`, `Creator`, `Retro`, `Glass`; names include `Kalakar Glow, Neon, Deep Glow,
  Kalakar Word, Kalakar Shadow, Hormozi Style, Double Trouble, Devin Jatho, Black Punch,
  Tabahi, Seedha Saadha, Ziada, Mota, Ali Abdaal, Clean Motion, Clean Glow Style,
  Kalakar Clean, Search Bar, Dull, Bubble Style, Editing Skool, Mr Beast Style 1/2,
  Highlighted Word, Top Up, Zero Gravity, Delhi, Iman Gadzhi, Pixelated Word, Liquid Glass`;
  cards render live 120px canvases; 667 chars of panel text. Applies
  `applyCaptionTemplate`.
- **Screenshots:** `react/S064_subtitle_presets.png` · `gpui/S064_subtitle_presets.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:58,107-111,178`; `CAPTIONS_RECORDING_AND_DIALOGS.md:86-89`

### S065 — Subtitle Layout (Mode Straight / Break, power word)
- **Context:** Subtitle Edit → Layout section with a word selected.
- **Click path:** select a word; change `Mode` select to `Break`; click `Set Power`.
- **Expected state / strings:** `Mode` options `Straight` / `Break` (default straight);
  power button toggles `Set Power` → `Power ?` (source text-section variant) / `Power ★`
  (subtitle variant — compare the two exact strings); Break reveals `Break` select
  `Centre`/`Splash`, switches `Isolate Power Word` (default true), `Balance Lines` (true),
  slider `Power Size` 40–100% default 60 (backing 0.6).
- **Screenshots:** `react/S065_subtitle_layout.png` · `gpui/S065_subtitle_layout.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/01_TEXT.md:406-436`; `research/02_SUBTITLES.md:722-733`

### S066 — Auto Caption modal and generation chain
- **Context:** timeline header button `[aria-label="Generate Captions"]` at (618,628.8,38×28).
- **Click path:** `document.querySelector('[aria-label="Generate Captions"]').click()`;
  choose `Hinglish`; set Words per Sentence to 5; Power Level 2; click `Generate Captions`.
- **Expected state / strings:** overlay `rgba(0,0,0,0.58)`+blur(10px); card (410,210,780×480),
  bg `#101014`, radius 16; title `Auto Caption`, subtitle `Turn your speech into accurate,
  styled captions.`; languages `English`/`Hindi`/`Hinglish`; value chip `3 words`; dots
  `Light / Medium / Aggressive`; footer `Reset to Default`, `Cancel`, `Generate Captions`;
  progress strings `Checking caption engine…`, `Uploading media…`, `Processing audio…`,
  `Retrieving segments…`, `Generating captions…`, `Captions added successfully!`
  (backend requires native media — off-shell this stops at upload).
- **Screenshots:** `react/S066_auto_caption_modal.png` · `gpui/S066_auto_caption_modal.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `CAPTIONS_RECORDING_AND_DIALOGS.md:11-40`; `UX_AND_INTERACTIONS.md:205,223-229`;
  `apps/editor-ui/src/features/editor/timeline/header.tsx:720-724`

---

## H. Track creation, deletion, properties and context menu (S067–S072)

### S067 — Add Track modal (five sections)
- **Context:** opened via any of five entry points.
- **Click path:** `window.dispatchEvent(new CustomEvent("opentrackmodal"))` or
  `Clip ▸ Add Track…`; read card.
- **Expected state / strings:** card (590,245.5,420×409), overlay z=10050; header `Add Track`;
  dashed sections `Add Video Tracks`, `Add Audio Tracks`, `Add Audio Submix Tracks`,
  `Add Text Tracks`, `Add Subtitle Tracks`; 12×12 checkboxes at x=620
  (y 326/387/448/501/562); Amount 1–10; Placement `At End` / `After {track.name}`;
  Type `Stereo` (default) / `5.1` / `Adaptive` / `Mono`; footer `OK` (49.5×24) / `Cancel`
  (72.7×24).
- **Screenshots:** `react/S067_add_track_modal.png` · `gpui/S067_add_track_modal.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `CAPTIONS_RECORDING_AND_DIALOGS.md:192-202`; `UX_AND_INTERACTIONS.md:203,214-221`

### S068 — Delete Track modal with protected tracks
- **Context:** `Sequence ▸ Delete Tracks…` or `opendeletetrackmodal` event.
- **Click path:** `window.dispatchEvent(new CustomEvent("opendeletetrackmodal"))`.
- **Expected state / strings:** same 420px shell, four sections; `V1` and `A1` show
  `(protected)`, `opacity-40`, disabled; red `Delete` disabled until a checkbox is checked.
- **Screenshots:** `react/S068_delete_track_modal.png` · `gpui/S068_delete_track_modal.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `CAPTIONS_RECORDING_AND_DIALOGS.md:204-206`; `research/08_MENUS_TOOLBARS.md:459-462`

### S069 — Track header controls and properties
- **Context:** timeline track header column (width `TRACK_LABEL_WIDTH=140`).
- **Click path:** inspect a track header row; toggle its lock/mute/solo-style icon buttons.
- **Expected state / strings:** track header icon buttons ~16×16 (`p-0.5`), 12px icons, hover
  white; lane height `audioOnly ? 64 : 36`; group separator 4px with bottom border;
  `TRACK_GROUP_HOVER_COLOR` video `rgba(77,82,217,0.25)`, audio `rgba(84,227,168,0.25)`,
  text `rgba(124,92,255,0.25)`, subtitle `rgba(163,163,163,0.25)`.
- **Screenshots:** `react/S069_track_header.png` · `gpui/S069_track_header.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:54-70`; `UX_AND_INTERACTIONS.md:66`

### S070 — Track-header context menu (4 rows)
- **Context:** right-click a track header.
- **Click path:** `Input.dispatchMouseEvent` right-button down/up over track header at
  approximate rect **(460,738,160×115), z=10001**.
- **Expected state / strings:** `Add Track` (Plus 12px), `Delete Track` (Trash2 12px),
  separator, `Toggle Video Output` (Eye), `Toggle Audio Output` (Volume2); `min-w-[160px]`.
  GPUI hook seeds this menu at origin `(460,738)`.
- **Screenshots:** `react/S070_track_context.png` · `gpui/S070_track_context.png`
- **GPUI hook:** `track_context` (`shell.rs:386-392`)
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:65,150`; `UX_AND_INTERACTIONS.md:182-188`

### S071 — Toggle Video / Audio Output from the context menu
- **Context:** track context menu open (S070).
- **Click path:** click `Toggle Video Output`, reopen, click `Toggle Audio Output`.
- **Expected state / strings:** toggles `hidden` on all video/overlay vs all audio tracks;
  menu closes on row click (non-checkbox rows close via microtask); track headers dim.
- **Screenshots:** `react/S071_toggle_track_output.png` · `gpui/S071_toggle_track_output.png`
- **GPUI hook:** `track_context`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:182-188`; `research/08_MENUS_TOOLBARS.md:234-237`

### S072 — Sequence ▸ Add Tracks (direct creation)
- **Context:** Sequence menu.
- **Click path:** `[inferred] button:has-text("Sequence")` → `[inferred] div:text-is("Add Tracks…")`.
- **Expected state / strings:** `createTrack("video", {name:"V{maxNum+1}", order:maxOrder+1})`
  + `addTrack` — no modal; contrast with Clip ▸ Add Track… which opens the modal.
- **Screenshots:** `react/S072_sequence_add_tracks.png` · `gpui/S072_sequence_add_tracks.png`
- **GPUI hook:** `manual/none`
- **Compare:** S, C
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:460`; `UX_AND_INTERACTIONS.md:112`

---

## I. Clip context menu (29 rows), Label submenu, and adjacent dialogs (S073–S078)

### S073 — Full clip context menu (29 rows)
- **Context:** right-click a selected timeline clip.
- **Click path:** `Input.dispatchMouseEvent` right-button at **(670,262)** (matches GPUI verify origin).
- **Expected state / strings:** rect **(670,262,220×623.5), z=10001**, 28px rows, 1px
  separators; ordered rows: `Cut, Copy, Paste, Paste Attributes…(disabled), Remove
  Attributes…(disabled), Clear, Ripple Delete, Render Previews In-to-Out, Auto Cut Silence,
  Rotoscope Subject…, Enable(check), Link(check), Group, Ungroup, Select Track Clips, Add
  Track…, Synchronize(disabled), Merge Clips…, Unmerge, Nest…, Make Subsequence(disabled),
  Label ▶, Speed/Duration…, Scale to Frame Size, Fit to Frame, Fill Frame(disabled),
  Adjustment Layer(disabled), Rename…`.
- **Screenshots:** `react/S073_clip_context.png` · `gpui/S073_clip_context.png`
- **GPUI hook:** `clip_context` (`shell.rs:371-377`)
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:63,142-148`; `UX_AND_INTERACTIONS.md:134-180`

### S074 — Label submenu (14 swatches)
- **Context:** clip context menu open, hover/click `Label ▶`.
- **Click path:** hover the `Label` row; submenu appears at **(893,834,140×355), z=110** —
  flips left near the viewport edge; read swatches.
- **Expected state / strings:** `Aqua, Blue, Cyan, Green, Magenta, Olive, Orange, Purple, Red,
  Rose, Sky Blue, Tan, Yellow, None`; `min-w-[140px] z-[110]`; writes
  `setClipLabel(LABEL_NAME_TO_KEY[label] ?? label.toLowerCase())`.
- **Screenshots:** `react/S074_label_submenu.png` · `gpui/S074_label_submenu.png`
- **GPUI hook:** `label_submenu` (`shell.rs:378-385`)
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:64,148-149`; `UX_AND_INTERACTIONS.md:169`;
  `research/08_MENUS_TOOLBARS.md:326-328`

### S075 — Rename Clip dialog
- **Context:** clip context menu → `Rename…`.
- **Click path:** `[inferred] div:text-is("Rename…").click()`.
- **Expected state / strings:** small centred dialog, input `Clip name`; Enter confirms,
  Escape closes; writes `UPDATE_CLIP {details.name}`.
- **Screenshots:** `react/S075_rename_dialog.png` · `gpui/S075_rename_dialog.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z
- **Status:** documented
- **Sources:** `CAPTIONS_RECORDING_AND_DIALOGS.md:237`; `research/08_MENUS_TOOLBARS.md:430-431`

### S076 — Speed / Duration dialog
- **Context:** clip context menu → `Speed/Duration…` (works here; the Clip-menu version is a stub).
- **Click path:** click row; inspect slider.
- **Expected state / strings:** dialog **(659.6,634.6,360×199.5)**; slider 190×4 at
  (752.6,734.6), min 0.1 max 4 step 0.1; `Cancel` / `Apply`; text
  `Original: 5.00s • New: 5000.00s`.
- **Screenshots:** `react/S076_speed_duration_dialog.png` · `gpui/S076_speed_duration_dialog.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, Col
- **Status:** documented
- **Sources:** `CAPTIONS_RECORDING_AND_DIALOGS.md:236`; `MISSED_AND_STUBS.md:43`

### S077 — Effect context menu (per applied-effect row)
- **Context:** right-click an applied-effect card.
- **Click path:** right-click `[inferred] .effects-list [class*="StudioEffectCard"]`; read menu.
- **Expected state / strings:** backdrop z=10001, menu z=10002 `min-w-[120px] p-1`;
  `Cut` (Scissors), `Copy` (Copy), `Paste` (Clipboard, dimmed when empty), separator,
  `Delete` (Trash2, red); Escape closes; clamped 8px from viewport edges.
- **Screenshots:** `react/S077_effect_context.png` · `gpui/S077_effect_context.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:190-192`; `research/03_EFFECT_CONTROLS.md:491-515`;
  `MISSED_AND_STUBS.md:60`

### S078 — Ripple Delete Preview
- **Context:** clip context menu → `Ripple Delete` (`Shift+Delete`).
- **Click path:** click row; inspect portal.
- **Expected state / strings:** portal z=9999, backdrop blur 4px, panel 760px radius 14,
  header 48, `aria-label="Ripple Delete Preview"`; `Before/After`, affected items; close
  `[aria-label="Close preview"]`. Needs native media for full content.
- **Screenshots:** `react/S078_ripple_delete_preview.png` · `gpui/S078_ripple_delete_preview.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:209`; `CAPTIONS_RECORDING_AND_DIALOGS.md:209,238`;
  `apps/editor-ui/src/features/editor/panels/ripple-delete-preview-panel.tsx:302,318`

---

## J. Drawers: Effect Controls, Keyframe panel, Curve panel, Keyframe strip (S079–S084)

### S079 — Effect Controls panel and its section drawers
- **Context:** Effect Controls tab with a plain video clip selected.
- **Click path:** select clip; enumerate 9 section headers; expand `Adjustments` and `Crop`
  (closed by default).
- **Expected state / strings:** header clip name + uppercase type badge; section order
  `Colormatte(conditional), Motion, Opacity, Adjustments, Audio, Crop, Applied Effects, Clip
  Info`; empty state `Select a clip to see properties`; plain video measured **8 sliders /
  8 numeric inputs / 32 buttons**, with 8 effects applied **73 sliders / 72 inputs**;
  `StudioSection` header 28px, 9px uppercase 0.08em, 12px chevrons.
- **Screenshots:** `react/S079_effect_controls_drawers.png` · `gpui/S079_effect_controls_drawers.png`
- **GPUI hook:** `no-right` (to capture hidden state) / `manual/none` for populated
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `research/03_EFFECT_CONTROLS.md:238-293`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:77-86,176`

### S080 — Center Keyframes tab: 7 animated property rows
- **Context:** center sub-tab `Keyframes` (1105.2,59,81×29).
- **Click path:** click the tab; read rows and `SELECTED KEYFRAME`, `TIMELINE`.
- **Expected state / strings:** 7 rows `Position X, Position Y, Scale, Rotation, Anchor X,
  Anchor Y, Opacity`; `0 animated`; `SELECTED KEYFRAME` with `AUTO` toggle; `TIMELINE`;
  GPUI currently shows 5 hardcoded lanes (`Position, Scale, Rotation, Opacity, Time Remap`) —
  compare the field inventory.
- **Screenshots:** `react/S080_center_keyframes.png` · `gpui/S080_center_keyframes.png`
- **GPUI hook:** `keyframes` (`timeline_view.rs:115`)
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:61,136-138,171`; `research/07_CONTROLS.md:392-402`

### S081 — Keyframe panel changes when a keyframe is applied
- **Context:** a property stopwatch toggled at the playhead.
- **Click path:** click a `ParamStopwatch`
  (`[inferred] button[title="Enable keyframing — click to add first keyframe"]`); then use
  `aria-label="Add keyframe at playhead"`; inspect the drawer.
- **Expected state / strings:** stopwatch 18×18, 9×9 Diamond; single click debounced 220ms →
  add; double-click → remove; titles `Keyframe at playhead — click to remove` /
  `Animated — click to add keyframe at playhead` / `Enable keyframing — click to add first
  keyframe`; after apply the Keyframes drawer gains an animated lane with a 7px diamond,
  playhead 1px white/60, `SELECTED KEYFRAME` becomes editable; auto-keyframe title
  `Auto Keyframe on — edits create keyframes while animated`.
- **Screenshots:** `react/S081_keyframe_applied.png` · `gpui/S081_keyframe_applied.png`
- **GPUI hook:** `keyframes`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/07_CONTROLS.md:282-358,362-489`; `EFFECTS_CATALOG.md:143-144`

### S082 — Curve panel drawer
- **Context:** center sub-tab `Curve` (1188.2,59,81×29).
- **Click path:** click tab; read PROPERTY picker and buttons.
- **Expected state / strings:** `PROPERTY` picker; `No animated properties on this clip`
  (source: `No animated properties<br />on this clip`); buttons `Add Keyframes`, `Reset`,
  `Revert`, `Apply`; after animation the curve shows property tracks and editable bezier points.
- **Screenshots:** `react/S082_curve_drawer.png` · `gpui/S082_curve_drawer.png`
- **GPUI hook:** `keyframes` (drawer state) / `manual/none` for populated curve
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:62,139-140,172`;
  `apps/editor-ui/src/features/editor/curves/graph/curve-tab.tsx:308,319`

### S083 — Keyframe Editor strip (bottom of timeline)
- **Context:** hidden by default; toggled via media toolbar `Keyframes` button.
- **Click path:** `[inferred] button[title*="Keyframes"]` in the 10-button media toolbar;
  use `aria-label="Open Keyframe Editor"` to open from the panel; then
  `aria-label="Zoom in"`, `"Zoom out"`, `"Fit clip animation"`, `"Close Keyframe Editor"`.
- **Expected state / strings:** 30px header + 26px lanes; empty `No animated properties yet`;
  tool buttons grounded by aria-label; `Resize Keyframe Editor` handle
  (`aria-label="Resize Keyframe Editor"`); GPUI shows it always with
  `KEYFRAME EDITOR — No clip selected` — **wrong default** to compare.
- **Screenshots:** `react/S083_keyframe_strip.png` · `gpui/S083_keyframe_strip.png`
- **GPUI hook:** `keyframes`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md:180,206`; `UX_AND_INTERACTIONS.md:180`;
  `apps/editor-ui/src/features/editor/panels/keyframe-editor-strip.tsx:206,234-259,274`

### S084 — Video Scopes floating window
- **Context:** shown via Window ▸ Video Scopes; default hidden.
- **Click path:** toggle via Window menu row; inspect header, settings, layout select, checkboxes,
  drag header, drag resize grip at bottom-right.
- **Expected state / strings:** root `fixed z-[100] rounded-lg bg-[#111214]` at (80,80),
  size 600×500, min 300×250; title `Video Scopes` with 12px `Move` icon; settings 14px
  `Settings`, close 14px `X`; settings bar `Layout` select options `2×2 Grid`, `Horizontal`,
  `Vertical`, `Single`; checkboxes `Waveform (Luma)` ✓, `RGB Parade` ✓, `Vectorscope YUV` ✓,
  `Histogram` ✗; empty `Enable a scope from settings`; default canvas sizes waveform/parade
  287×215, vectorscope 287×287; selection ring `rgba(167,139,250,0.45)`.
- **Screenshots:** `react/S084_video_scopes_window.png` · `gpui/S084_video_scopes_window.png`
- **GPUI hook:** `scopes` (`timeline_view.rs:114`); `both` for scopes+keyframes together
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/05_SCOPES.md:39-63,77-156,189-242`

---

## K. Navbar: 9 menus, dropdowns/submenus, workspace pills, shortcuts dialog (S085–S100)

### S085 — Navbar shell and 4 workspace pills
- **Context:** top bar, 48px, grid `320px 1fr 320px` on large screens.
- **Click path:** inspect `[aria-label="Edit workspace"]`, `[aria-label="Agenting workspace"]`,
  `[aria-label="Color workspace"]`, `[aria-label="Audio workspace"]`; click each.
- **Expected state / strings:** logo 40×32, title `Octavius Studio`, undo/redo 16px,
  `Agent X`, `Export`; active pill `bg-primary/15 text-primary`, 14px lucide icons; pill labels
  `Edit`, `Agenting`, `Color`, `Audio`; switching workspace replaces the whole subtree below.
- **Screenshots:** `react/S085_navbar_pills.png` · `gpui/S085_navbar_pills.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:58-109`; `UX_AND_INTERACTIONS.md:55-69`;
  `apps/editor-ui/src/features/editor/navbar.tsx:410,423,436,449`

### S086 — File menu dropdown
- **Context:** navbar menu header `File`.
- **Click path:** `[inferred] button:has-text("File").click()`; menu at x=340, 260×857, 32 rows.
- **Expected state / strings:** rows `New ▸`, `Open Project… Ctrl+O`, `Open Recent ▸`,
  `Save Ctrl+S`, `Save As…`, `Import… Ctrl+I`, `Export ▸`, `Exit` (disabled); section
  separators; disabled rows show `Currently not available`.
- **Screenshots:** `react/S086_file_menu.png` · `gpui/S086_file_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:257-291`; `UX_AND_INTERACTIONS.md:102-103`

### S087 — File ▸ New submenu and disabled stubs
- **Context:** File menu open, hover `New ▸`.
- **Click path:** hover `[inferred] div:text-is("New")`.
- **Expected state / strings:** `Project…`, `Production…`, `Team Project…`, `Sequence…`
  (all disabled), separator, `Add Track…` → `opentrackmodal`; submenu `min-w-[220px]`,
  placed `absolute left-full top-0`.
- **Screenshots:** `react/S087_file_new_submenu.png` · `gpui/S087_file_new_submenu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:218-253,260`; `UX_AND_INTERACTIONS.md:94-100`

### S088 — File ▸ Export submenu
- **Context:** File menu open, hover `Export ▸`.
- **Click path:** hover the `Export` row.
- **Expected state / strings:** `Media… Ctrl+M` (onExport), `Send to Adobe Media Encoder`,
  `Captions`, `EDL`, `OMF`, `AAF`, `Final Cut Pro XML` (disabled), separator,
  `Octavius → Premiere Pro…`, `Octavius → DaVinci Resolve…` (connector export modal).
- **Screenshots:** `react/S088_file_export_submenu.png` · `gpui/S088_file_export_submenu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:284`; `UX_AND_INTERACTIONS.md:103`

### S089 — Edit menu dropdown
- **Context:** navbar menu header `Edit`.
- **Click path:** `[inferred] button:has-text("Edit")`; menu x=380.3, 260×486, 18 rows.
- **Expected state / strings:** `Undo Ctrl+Z`, `Redo Ctrl+Shift+Z`, `Cut Ctrl+X`, `Copy Ctrl+C`,
  `Paste Ctrl+V`, `Clear Delete`, `Duplicate Ctrl+Shift+/`, `Select All Ctrl+A`,
  `Deselect All Ctrl+Shift+A`, `Mark In Shift+I`, `Mark Out Shift+O`,
  `Clear In and Out Shift+P`, `Find Ctrl+F`, `Preferences ▸`.
- **Screenshots:** `react/S089_edit_menu.png` · `gpui/S089_edit_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:293-313`; `UX_AND_INTERACTIONS.md:105-106`

### S090 — Edit ▸ Preferences submenu (10 disabled)
- **Context:** Edit menu open, hover `Preferences ▸`.
- **Click path:** hover the `Preferences` row.
- **Expected state / strings:** `General`, `Audio`, `Auto Save`, `Captions`, `Labels`,
  `Media`, `Memory`, `Playback`, `Timeline`, `Trim` — all disabled with `Currently not available`.
- **Screenshots:** `react/S090_preferences_submenu.png` · `gpui/S090_preferences_submenu.png`
- **GPUI hook:** `menu`
- **Compare:** S, C, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:311-312`; `MISSED_AND_STUBS.md:36`

### S091 — Clip menu dropdown
- **Context:** navbar menu header `Clip`; menu x=421.9, 260×297, 11 rows.
- **Click path:** `[inferred] button:has-text("Clip")`.
- **Expected state / strings:** `Unlink Ctrl+Shift+L`, `Link Ctrl+L`, `Speed/Duration… Ctrl+R`
  (stub notice `Speed/Duration: open a clip in the timeline to adjust speed.`), `Nest…`
  (stub notice `Nest: nesting is not yet supported in this build.`), `Enable` (checked),
  `Label ▸`, `Rotoscope Subject…`, `Add Track…`.
- **Screenshots:** `react/S091_clip_menu.png` · `gpui/S091_clip_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:314-330`; `UX_AND_INTERACTIONS.md:108-109`

### S092 — Clip ▸ Label submenu (menu-bar copy)
- **Context:** Clip menu open, hover `Label ▸` — distinct surface from S074's context-menu submenu.
- **Click path:** hover the `Label` row in the Clip menu.
- **Expected state / strings:** same 14 entries `Aqua…Yellow, None`; writes `onLabel` per selected
  clip. Compare rendering with the context menu copy (S074).
- **Screenshots:** `react/S092_clip_menu_label.png` · `gpui/S092_clip_menu_label.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:326-328`; `UX_AND_INTERACTIONS.md:109`

### S093 — Sequence menu dropdown
- **Context:** navbar menu header `Sequence`; x=464, 260×269, 10 rows.
- **Click path:** `[inferred] button:has-text("Sequence")`.
- **Expected state / strings:** `Sequence Settings…` (disabled), `Add Tracks…`, `Delete
  Tracks…`, `Render Previews In-to-Out Enter`, `Cancel Preview Render`, `Remove Edit`,
  `Remove All Edits` (last two disabled).
- **Screenshots:** `react/S093_sequence_menu.png` · `gpui/S093_sequence_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:332-343`; `UX_AND_INTERACTIONS.md:111-112`

### S094 — Markers menu dropdown
- **Context:** navbar menu header `Markers`; x=538.3, 260×248, 9 rows.
- **Click path:** `[inferred] button:has-text("Markers")`.
- **Expected state / strings:** `Add Marker M`, `Clear Selected Marker Alt+M`,
  `Clear All Markers`, `Go To Next Marker Shift+M`, `Go To Previous Marker Ctrl+Shift+M`,
  `Edit Marker`, `Delete Selected Marker Delete`. Only `M`, `Delete`, `I`, `O` have global
  handlers — the other displayed shortcuts are display-only.
- **Screenshots:** `react/S094_markers_menu.png` · `gpui/S094_markers_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:345-355`; `UX_AND_INTERACTIONS.md:114-116`;
  `MISSED_AND_STUBS.md:65`

### S095 — Graphics & Titles menu (entirely disabled)
- **Context:** navbar menu header `Graphics & Titles`; x=603.5, 260×164.
- **Click path:** `[inferred] button:has-text("Graphics & Titles")`; hover `New Layer ▸`.
- **Expected state / strings:** `New Layer ▸` → `Text`, `Rectangle`, `Ellipse`, `Legacy
  Titler` (all disabled); `Track Matte Key`, `Essential Graphics`, `Captions` disabled.
  Auto Caption modal is reached from the timeline header, not here.
- **Screenshots:** `react/S095_graphics_menu.png` · `gpui/S095_graphics_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:357-363`; `UX_AND_INTERACTIONS.md:118-119`

### S096 — View menu dropdown
- **Context:** navbar menu header `View`; x=713.6, 260×220, 8 rows.
- **Click path:** `[inferred] button:has-text("View")`; click `Zoom In`, `Show/Hide Rulers`.
- **Expected state / strings:** `Zoom In` / `Zoom Out` with 13px `ZoomIn`/`ZoomOut` icons (the
  only menu items with icons); `Fit in View`, `100%`, `Show/Hide Rulers` (checked true),
  `Full Screen`; zoom = `ui.zoom ?? 0.1`, clamp 0.01–1, zoom-in ×1.5, zoom-out ×0.75.
- **Screenshots:** `react/S096_view_menu.png` · `gpui/S096_view_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:365-374,454-459`; `UX_AND_INTERACTIONS.md:121-122`

### S097 — Window menu dropdown
- **Context:** navbar menu header `Window`; x=761.1, 260×353, 13 rows. Only menu header carrying
  `data-genie-dock="window"`.
- **Click path:** `[inferred] button:has-text("Window")`; click several checkbox rows without
  closing.
- **Expected state / strings:** `Workspace ▸`, `Source Monitor`, `Project Panel`, `Preview`,
  `Effect Controls`, `Keyframe Panel`, `Timeline`, `Video Scopes`, `Rotoscope Panel`,
  `Browser`; each checkbox row stays open when clicked; `togglePanelAnimated(key)`.
- **Screenshots:** `react/S097_window_menu.png` · `gpui/S097_window_menu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:18,376-396`; `UX_AND_INTERACTIONS.md:98,124-125`

### S098 — Window ▸ Workspace submenu
- **Context:** Window menu open, hover `Workspace ▸`.
- **Click path:** hover the `Workspace` row.
- **Expected state / strings:** `Editing` ✓ (`edit`), `Agenting`, `Color`, `Effects` (disabled),
  `Assembly` (disabled), `Audio`, `Learning` (disabled), separator, `Reset to Saved Layout`
  (disabled); checkmarks 12px violet `Check` in a 12px slot.
- **Screenshots:** `react/S098_workspace_submenu.png` · `gpui/S098_workspace_submenu.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:377-383`; `UX_AND_INTERACTIONS.md:125`

### S099 — Help menu and Keyboard Shortcuts dialog
- **Context:** Help header x=825.2, 260×143, 5 rows; dialog card (590,297.5,420×305), z=10060.
- **Click path:** `[inferred] button:has-text("Help")` → `[inferred] div:text-is("Keyboard
  Shortcuts")`; or `Ctrl+Alt+K`.
- **Expected state / strings:** Help rows `Keyboard Shortcuts Ctrl+Alt+K`, `User Guide`,
  `System Requirements`, separator, `About` (disabled; no About dialog). Dialog enumerates the
  shortcut registry (see S124 for the full table).
- **Screenshots:** `react/S099_shortcuts_dialog.png` · `gpui/S099_shortcuts_dialog.png`
- **GPUI hook:** `shortcuts` (`shell.rs:365-370`)
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:398-403,408-423`; `UX_AND_INTERACTIONS.md:128,208`

### S100 — Export popover
- **Context:** navbar `Export` button, solid `#A78BFA`, 13px text, 32px tall.
- **Click path:** `[inferred] button:text-is("Export").click()`; then open the nested type popover.
- **Expected state / strings:** content `bg-sidebar z-[250] w-60 flex flex-col gap-4`; label
  `Export settings`; type options `MP4`, `JSON`; main `Export` button. Off-shell export may
  silently do nothing from File ▸ Export ▸ Media… (missing setup callback).
- **Screenshots:** `react/S100_export_popover.png` · `gpui/S100_export_popover.png`
- **GPUI hook:** `export` (`shell.rs:359-364`)
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:153-174`; `MISSED_AND_STUBS.md:44`

---

## L. Menu rails: 9 side panels, hover submenus, stubs (S101–S109)

> Navbar rail container: `relative flex items-center py-2 px-2 bg-primary/7`; buttons 30×30
> (`h-7.5 w-7.5`), 200ms transition, active `bg-white/10 text-white`; tooltip delay 10ms,
> `side="bottom"`, `sideOffset=8`; 32px edge fades driven by scroll. Sources:
> `research/08_MENUS_TOOLBARS.md:466-530`.

### S101 — Uploads rail panel
- **Context:** menu rail item `uploads` (icon `Icons.upload`, label `Uploads`, ariaLabel
  `Add and manage uploads`).
- **Click path:** `[inferred] div[title="Uploads"]` (tooltip trigger) → click; then
  `[inferred] div:text-is("Add text")` is not present here — inspect upload list/dropzone.
- **Expected state / strings:** rail tooltip `Uploads`; panel from `components/uploads/uploads`
  (not in the read set); active rail button `bg-white/10 text-white`.
- **Screenshots:** `react/S101_uploads_rail.png` · `gpui/S101_uploads_rail.png`
- **GPUI hook:** `menu-rails` (`shell.rs:353-358`)
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:466-499,519-530`

### S102 — Texts rail and `Add text` insertion
- **Context:** rail item `texts`, panel `Texts`.
- **Click path:** `[inferred] div:text-is("Add text").click()`; inspect new clip.
- **Expected state / strings:** drag preview `<Button variant="secondary" className="w-60">Add
  text</Button>` (240px); click target `buttonVariants({variant:"default"})`; inserts
  `{type:"text", name:"Text", display 0–5000, text:"Heading and some body"}` centered on canvas
  via `posX=(canvas.width-600)/2`, `posY=(canvas.height-120)/2`; selects the clip.
- **Screenshots:** `react/S102_texts_rail.png` · `gpui/S102_texts_rail.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:466-477,623-639`; `research/01_TEXT.md:250-284`

### S103 — Videos rail (Pexels search)
- **Context:** rail item `videos` → `<Videos/>`.
- **Click path:** `[inferred] input[placeholder="Search videos..."]` → type + Enter; click a
  result tile.
- **Expected state / strings:** input `h-8 text-xs`, secondary search button with 12px `Search`;
  grid `grid-cols-2 gap-2 p-4 pt-2`; 6 skeleton `aspect-video` tiles while loading; custom drag
  preview 160×96; hover overlay `bg-black/40` + 24px `PlusIcon`; `Load more` button; inserts via
  `addVideoWithAudioExtraction` (native boundary off-shell).
- **Screenshots:** `react/S103_videos_rail.png` · `gpui/S103_videos_rail.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:651-659`

### S104 — Captions rail (legacy transcription panel)
- **Context:** rail item `captions` → `<Captions/>`.
- **Click path:** open media `<Select>`, choose an item, click `Generate`.
- **Expected state / strings:** `<SelectValue placeholder="Select media" />`; empty strings
  `Add video or audio and generate captions automatically.` /
  `Select video or audio and generate captions automatically.` / `Recognize speech in the
  selected video/audio and generate captions automatically.`; button `Generate` →
  `Generating...`; calls `/api/transcribe` with **hard-coded `ES`**.
- **Screenshots:** `react/S104_captions_rail.png` · `gpui/S104_captions_rail.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:550-569`; `CAPTIONS_RECORDING_AND_DIALOGS.md:42-45`

### S105 — Images rail (Pexels grid)
- **Context:** rail item `images` → `<Images/>`.
- **Click path:** `[inferred] input[placeholder="Search images..."]`; click a tile.
- **Expected state / strings:** input `h-8 text-xs`; grid `grid-cols-2 gap-2 p-4 pt-2`;
  hover overlay + 24px plus; `Load more` secondary button; inserts `type:"image"`,
  `contentType:"image/jpeg"`, duration 5, width/height from metadata.
- **Screenshots:** `react/S105_images_rail.png` · `gpui/S105_images_rail.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:597-612`

### S106 — Audio rail (stock music)
- **Context:** rail item `audios` → `<Audios/>`.
- **Click path:** `[inferred] input[placeholder="Search stock audios..."]` → type; click
  `Load More`.
- **Expected state / strings:** search `pl-10`, 24px overlay spinner `Loader2 h-3 w-3
  animate-spin`; loading `Loader2 size={32}`; empty `Music2 size={32} opacity-50` +
  `No music found`; `Clear` button is a **stub** (`onClick` commented out); `Load More`
  `bg-primary/60`.
- **Screenshots:** `react/S106_audio_rail.png` · `gpui/S106_audio_rail.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:536-548`

### S107 — Transitions rail (tile grid)
- **Context:** rail item `transitions` → `<Transitions/>`.
- **Click path:** inspect tiles; drag one to the timeline.
- **Expected state / strings:** 70×70 tiles with `backgroundImage: url(preview)`,
  `backgroundSize:cover`; label row `flex w-full h-6 ... text-[12px] capitalize text-muted-foreground`,
  content `transition.name || transition.type`; container
  `grid gap-2 [grid-template-columns:repeat(auto-fit,minmax(80px,1fr))]` inside
  `ScrollArea flex-1 px-4 max-h-full`.
- **Screenshots:** `react/S107_transitions_rail.png` · `gpui/S107_transitions_rail.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:641-649`

### S108 — AI Voice and SFX rail stubs
- **Context:** rail items `ai-voice` and `sfx`.
- **Click path:** click each rail item; click the primary action button.
- **Expected state / strings:** SFX empty state `No music found` (copy-paste from Audios);
  SFX add only `console.log`s and a module-local no-op `dispatch`; AI Voice header
  `Generate AI voice over`, textarea placeholder `type your script here`, label `Speaker voice`
  followed by an **empty `<div />`**, button `Generate Voice` which always throws
  `"Please select a voice and text."` because `voiceId` is never set.
- **Screenshots:** `react/S108_rail_stubs.png` · `gpui/S108_rail_stubs.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:466-477,614-672`

### S109 — Rail hover tooltips, edge fades and unreachable panels
- **Context:** menu rail idle, narrow viewport to force horizontal scroll.
- **Click path:** hover each rail button; scroll the rail horizontally; inspect fades.
- **Expected state / strings:** tooltips with labels `Uploads`, `Texts`, `Videos`, `Captions`,
  `Images`, `Audio`, `Transitions`, `AI Voice`, `SFX` (delay 10ms); 32px `bg-linear-to-r/l
  from-card to-transparent` fades at `z-10`; `ariaLabel` data exists but is **not applied** to
  the rendered `<div>`; `voiceOver` and `elements` ids are unreachable from any rail item.
- **Screenshots:** `react/S109_rail_hover_fades.png` · `gpui/S109_rail_hover_fades.png`
- **GPUI hook:** `menu-rails`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:466-493,519-530`; `MISSED_AND_STUBS.md:62`

---

## M. Panel expansion, scrim, scrubbing, resizing, visibility and scrolling (S110–S118)

### S110 — Expand the timeline (double-click)
- **Context:** Edit workspace, timeline docked at bottom.
- **Click path:** double-click the timeline wrapper `[inferred] [data-panel]:has-text("Timeline")`;
  verify with `getBoundingClientRect()`.
- **Expected state / strings:** rect **(80,100,1440×700)** at 1600×900 — formula
  `w=min(1440, vw-32)`, `h=min(700, vh-120)`, `left=(vw-w)/2`, `top=max(60,(vh-h)/2)`;
  portalled to `#panel-expansion-layer` at `fixed z-[9999] bg-[#18181D]`; 8px radius;
  three-part shadow; placeholder remains in the original slot.
- **Screenshots:** `react/S110_expand_timeline.png` · `gpui/S110_expand_timeline.png`
- **GPUI hook:** `expand-timeline` (`shell.rs:352`)
- **Compare:** G, Z, A, Col
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:14-45`; `research/06_ANIMATIONS.md:223-261`

### S111 — Expand the Source Monitor (800×700)
- **Context:** Source Monitor docked left at 396×486.
- **Click path:** double-click the source panel wrapper.
- **Expected state / strings:** rect **(400,100,800×700)** via the non-timeline formula
  (`maxW=800`, `sideMargin=56`); same chrome as S110. Use
  `OCTAVIUS_GPUI_VERIFY=expand-source` on the GPUI side, and `no-source` to capture the hidden
  counterpart (GPUI currently shows `Select a media asset to open in Source` vs React
  `Source: No clip selected`).
- **Screenshots:** `react/S111_expand_source.png` · `gpui/S111_expand_source.png`
- **GPUI hook:** `expand-source` / `no-source` (`shell.rs:339-351`)
- **Compare:** G, S, Z, A, Col
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:14-45`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:166-168`

### S112 — Scrim, close chrome, and content reveal during expansion
- **Context:** expansion in flight / expanded.
- **Click path:** start expansion and sample computed styles at t=0, 20ms, 260ms, 480ms;
  click `[aria-label="Close expanded panel"]`.
- **Expected state / strings:** scrim `fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px]`,
  opacity 0→1 at **+20ms**, transition 480ms `cubic-bezier(0.16,1,0.3,1)`; selection ring
  1px `rgba(167,139,250,0.4)`, 300ms; close button 24×24 at top/right 8px, z=10000,
  bg `rgba(0,0,0,0.5)` → violet/40 hover, 14px X; content revealed at **260ms**; flight 420ms.
- **Screenshots:** `react/S112_expansion_scrim.png` · `gpui/S112_expansion_scrim.png`
- **GPUI hook:** `expand-timeline` (timing still needs live sampling)
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/06_ANIMATIONS.md:321-366`; `UX_AND_INTERACTIONS.md:39-45`

### S113 — Close an expanded panel with Escape / scrim click / double-click
- **Context:** a panel expanded.
- **Click path:** press Escape; reopen; click scrim; reopen; double-click panel.
- **Expected state / strings:** Escape registered by `FullscreenProvider` with description
  `Exit fullscreen panel`; scrim click closes only when `phase === "expanded"`; double-click
  stops propagation; `COLLAPSE_GRACE_MS=400` blocks re-toggle within 400ms.
- **Screenshots:** `react/S113_close_expanded.png` · `gpui/S113_close_expanded.png`
- **GPUI hook:** `expand-source` / `expand-timeline`
- **Compare:** C, A, Z
- **Status:** documented
- **Sources:** `research/06_ANIMATIONS.md:281-315,344-346`

### S114 — Window visibility toggles
- **Context:** Window menu (S097).
- **Click path:** toggle `Source Monitor`, `Effect Controls`, `Timeline`, `Video Scopes` in one
  menu visit.
- **Expected state / strings:** `togglePanelAnimated(key)` → genie hide/show + FLIP of siblings;
  checkmarks stay open; GPUI equivalents `no-source`, `no-right` seed hidden states.
- **Screenshots:** `react/S114_visibility_toggles.png` · `gpui/S114_visibility_toggles.png`
- **GPUI hook:** `no-source`, `no-right`
- **Compare:** G, C, Z, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:384-396`; `UX_AND_INTERACTIONS.md:268`;
  `shell.rs:339-350`

### S115 — Genie hide/show animation and dock pulse
- **Context:** panel visibility change in flight.
- **Click path:** trigger a hide; sample frames; inspect `[data-genie-dock="window"]`.
- **Expected state / strings:** hide **420ms** `cubic-bezier(0.32,0.72,0,1)`; show **380ms**
  `cubic-bezier(0.16,1,0.3,1)`; 15 keyframes (i=0..14); bow `clamp(len*0.08,30,100)`;
  skewY ±2.5°, rotateX 3°, perspective 1600px; dock pulse scale 1.02 hide / 1.015 show
  removed after 140/120ms; FLIP cleanup `duration+80`; geometry gate 1px / 2 frames / 900ms.
- **Screenshots:** `react/S115_genie_hide.png` · `gpui/S115_genie_hide.png`
- **GPUI hook:** `manual/none` (GPUI has no expansion/genie animation — documented missing)
- **Compare:** G, Z, A, Col
- **Status:** documented
- **Sources:** `research/06_ANIMATIONS.md:70-142,148-231`; `DEEP_UI_AUDIT_AND_GPUI_GAP.md:181`

### S116 — Scrub the playhead on the timeline ruler
- **Context:** timeline ruler (height 28px), playhead red `#EF4444`.
- **Click path:** drag the playhead head 14px wide, `translateX(-6px)`; diamond 12×10;
  `DRAG_THRESHOLD=3`.
- **Expected state / strings:** `SET_PLAYHEAD {timeMs: max(0,timeMs)}`; ruler constants
  `LABEL_Y=2`, `MAJOR_TOP=14`, `MEDIUM_TOP=18`, `MINOR_TOP=21`; label gutter `bg-[#151619]`;
  default zoom 0.1; slider row scrubbing uses the NumericField 3px dead zone with Shift ×0.1 /
  Alt ×10 (S121).
- **Screenshots:** `react/S116_playhead_scrub.png` · `gpui/S116_playhead_scrub.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:41-49,82-89`; `research/07_CONTROLS.md:224-254`

### S117 — Timeline horizontal scroll
- **Context:** long timeline (>viewport), zoom in first.
- **Click path:** `Input.dispatchMouseEvent` with wheel deltaX over the tracks layer; inspect
  scrollLeft and ruler alignment.
- **Expected state / strings:** ruler canvas width `max(dimensions.width - trackLabelWidth, 100)`,
  `trackLabelWidth=140`; tracks layer scrolls in lockstep with the ruler and playhead; clip
  widths scale with `pixelsPerMs` (`zoom`).
- **Screenshots:** `react/S117_timeline_hscroll.png` · `gpui/S117_timeline_hscroll.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A
- **Status:** documented
- **Sources:** `research/10_TIMELINE.md:82-86`; `research/08_MENUS_TOOLBARS.md:454-459`

### S118 — Vertical scroll in panels, effects list, and keyframe strip
- **Context:** four independent scroll surfaces.
- **Click path:** wheel over (a) right-sidebar panel body `flex-1 overflow-y-auto no-scrollbar`,
  (b) Effects catalogue list, (c) center Keyframes `ScrollArea`, (d) keyframe editor strip.
- **Expected state / strings:** all panel scroll areas use `no-scrollbar` (hidden scrollbar,
  still scrollable); effects list `max-h-[320px] overflow-y-auto` for font list and category
  accordions; timeline context menu scrollbar 4px with `max-h-[70vh]`; keyframe strip has
  zoom in/out + fit controls (S083).
- **Screenshots:** `react/S118_scroll_surfaces.png` · `gpui/S118_scroll_surfaces.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A
- **Status:** documented
- **Sources:** `research/01_TEXT.md:109,205`; `research/02_SUBTITLES.md:161-168`;
  `research/10_TIMELINE.md:108-109`

---

## N. Hover, focus, tab underline, tooltips, disabled states (S119–S124)

### S119 — Navbar menu hover-open and right-click open
- **Context:** navbar menu headers.
- **Click path:** move the pointer over `Edit`; then right-click `File`.
- **Expected state / strings:** `onMouseEnter` opens a closed dropdown;
  `onContextMenu` (preventDefault + stopPropagation) opens via right-click; header open styling
  `bg-white/15 text-white`, closed `text-muted-foreground hover:bg-white/5 hover:text-foreground`;
  100ms fade-in.
- **Screenshots:** `react/S119_menu_hover.png` · `gpui/S119_menu_hover.png`
- **GPUI hook:** `menu`
- **Compare:** G, A, Col
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:218-227`; `UX_AND_INTERACTIONS.md:96-97`

### S120 — Tab underline highlight (active tab)
- **Context:** any `TabStrip` / `studio-tabbar` surface (right sidebar, Subtitle, center, media).
- **Click path:** switch tabs; inspect `role="tab"[aria-selected="true"]` and its underline.
- **Expected state / strings:** active tab underline `absolute left-2 right-2 bottom-0 h-[2px]
  rounded-t-full bg-[#A78BFA]`; active text `#E7E8EF`, inactive `#858A99` → hover `#C9CBD4`;
  focus ring `focus-visible:ring-1 ring-inset ring-[#A78BFA]/60`; Radix `data-slot="tabs-trigger"`
  + `[data-state="active"]` styled in globals.css.
- **Screenshots:** `react/S120_tab_underline.png` · `gpui/S120_tab_underline.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `apps/editor-ui/src/components/ui/tab-strip.tsx:47-73`;
  `apps/editor-ui/src/app/globals.css:393-417`

### S121 — Button hover / active states across families
- **Context:** navbar, media toolbar, editing rail, timeline header.
- **Click path:** hover then click one button per family; sample computed styles.
- **Expected state / strings:** media tool 32×32 `#1B1B22` → hover `#25252D`, active
  `#292932` + ring `rgba(167,139,250,0.4)` (200ms); editing rail 32×32 transparent → hover
  `rgba(255,255,255,0.04)`, active `#292932` + violet ring (150ms); timeline header 28×28
  `#202027` border `#34343E` → hover `#292932`/`#3F3F4B`; Agent X `.agentx-btn` 150ms colour
  transition; Export `#A78BFA` → `#B4A0FB`.
- **Screenshots:** `react/S121_button_hover.png` · `gpui/S121_button_hover.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:53-69`; `research/08_MENUS_TOOLBARS.md:677-682,787-796`

### S122 — Focus rings on numeric fields, sliders, rotary knobs
- **Context:** numeric input / slider thumb / rotary knob focused via keyboard.
- **Click path:** Tab to a `NumericField`; focus a rotary `[role="slider"]`; press ArrowUp.
- **Expected state / strings:** NumericField focus border `rgba(167,139,250,0.55)`, bg
  `rgba(167,139,250,0.08)`, cursor text; Radix thumb `size-[7px]` with
  `hover:ring-2 focus-visible:ring-2`; StudioSlider thumb 9×9 `#1B1430` with violet border;
  rotary `focus-visible:ring-1 ring-[#A78BFA]/60`; keyboard steps Arrow±step, PageUp/Down ×10,
  Home/End min/max, `0` for bipolar.
- **Screenshots:** `react/S122_focus_rings.png` · `gpui/S122_focus_rings.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, C, A, Col
- **Status:** documented
- **Sources:** `research/07_CONTROLS.md:224-278,166-205,648-663`

### S123 — Tooltips (Radix 250ms and native `title`)
- **Context:** toolbar buttons, disabled menu rows, Export close button.
- **Click path:** hover a media-tool button; hover a disabled menu row; hover the Audio Graph
  close button.
- **Expected state / strings:** Radix tooltip delay 250ms, bg `#1E1E24`, 10px text; rail tooltip
  delay 10ms, `side="bottom"`, `sideOffset=8`; Audio Graph close tooltip `Close (Esc)`
  (250ms); native `title` uses the OS delay on most toolbar buttons; tooltips invented from
  class hints must be marked `[inferred]`.
- **Screenshots:** `react/S123_tooltips.png` · `gpui/S123_tooltips.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, Z, A, Col
- **Status:** documented
- **Sources:** `UX_AND_INTERACTIONS.md:86-87`; `research/04_AUDIO_GRAPHS.md:390-393`;
  `research/08_MENUS_TOOLBARS.md:484-486`

### S124 — Disabled hover tooltip `Currently not available`
- **Context:** any disabled menu row (~50 across the nine menus).
- **Click path:** hover `File ▸ Project Settings…` or `Edit ▸ Preferences ▸ General`.
- **Expected state / strings:** row `text-muted-foreground/40 cursor-not-allowed select-none
  group relative`; native `title="Currently not available"` plus custom hover popover
  `absolute left-full top-0 ml-1 z-[10001] bg-popover border rounded px-2 py-1 text-[10px]
  text-muted-foreground whitespace-nowrap shadow-lg` with the same string; checkmark slot
  rendered but empty.
- **Screenshots:** `react/S124_disabled_tooltip.png` · `gpui/S124_disabled_tooltip.png`
- **GPUI hook:** `menu`
- **Compare:** G, S, C, Z, A, Col (all six)
- **Status:** documented
- **Sources:** `research/08_MENUS_TOOLBARS.md:20-25,234-245`; `UX_AND_INTERACTIONS.md:97,130`

---

## O. Exhaustive application sweeps (S125–S126)

> These two scenarios are the **application-matrix** counterparts of the catalogue browser
> scenarios (S012/S017/S020). Generic effects all share one row renderer
> (`AppliedEffectRow` → `StudioEffectCard`), so the sweep verifies count/order/duplicate
> behavior rather than 122 bespoke layouts; the 10 bespoke panels are covered individually in
> S021–S036.

### S125 — Apply every video effect (122-definition sweep)
- **Context:** a `video` clip selected; Effects tab open; Applied Effects drawer expanded.
- **Click path:** for each effect below, dispatch a double-click on its catalogue row
  (`[inferred] div[title*="Double-click to apply"]` in the relevant category accordion), then
  read the `Applied Effects (n)` header after each application. Skip the 17 disabled Film Impact
  rows (S017). Use one `beginBatch`/`endBatch` per effect so the undo stack has one entry each.
- **Expected state / strings (full enumeration, `EFFECTS_CATALOG.md:32-49`):**
  - Adjust (4): `Extract`, `Levels`, `Lighting Effects`, `ProcAmp`
  - Blur & Sharpen (10): `Camera Blur`, `Directional Blur`, `Gaussian Blur`, `Sharpen`,
    `Unsharp Mask`, `Bokeh Blur`, `Channel Blur`, `Compound Blur`, `Focus Blur`, `Median`
  - Color Correction (9): `ASC CDL`, `Brightness`, `Contrast`, `Saturation`,
    `Brightness & Contrast`, `Color Balance`, `Lumetri Color`, `Tint`, `Vignette`
  - Channel (1): `Invert`
  - Distort (9): `Lens Distortion`, `Magnify`, `Mirror`, `Offset`, `Spherize`,
    `Turbulent Displace`, `Twirl`, `Wave Warp`, `Corner Pin`
  - Film Impact (17, **all disabled**): `FI Alpha FX`, `FI Blur FX`, `FI Vignette FX`,
    `FI Mosaic FX`, `FI Rounded Crop FX`, `FI Stroke FX`, `FI Long Shadow FX`,
    `FI RGB Split FX`, `FI Edge Glow FX`, `FI Echo Glow FX`, `FI Bokeh Blur FX`,
    `FI Focus Blur FX`, `FI Glint FX`, `FI Light Leaks FX`, `FI Volumetric Rays FX`,
    `FI Wonder Glow FX`, `FI Camera Shake FX`
  - Generate (8): `Gradient`, `4-Color Gradient`, `Ramp`, `Grid`, `Circle`, `Ellipse`,
    `Checkerboard`, `Cell Pattern`
  - Image Control (8): `Black & White`, `Color Pass`, `Gamma Correction`, `Channel Mix`,
    `Color Replace`, `Leave Color`, `Change to Color`, `Rounded Crop`
  - Keying (5): `Ultra Key`, `Color Key`, `Luma Key`, `Alpha Adjust`, `Logo Cutout`
  - Lights (9): `Echo Glow`, `Edge Glow`, `Glint`, `Light Leaks`, `RGB Split`,
    `Volumetric Rays`, `Wonder Glow`, `Lens Flare`, `Alpha Glow`
  - Noise & Grain (1): `Noise`
  - Perspective (3): `Long Shadow`, `Drop Shadow`, `Basic 3D`
  - Stylize (15): `Posterize`, `Sepia`, `Brush Strokes`, `Color Emboss`, `Roughen Edges`,
    `Mosaic`, `Find Edges`, `Strobe Light`, `Glow`, `Bevel Alpha`, `Block Dissolve`,
    `Lightning`, `Paint Bucket`, `Replicate`, `Linear Wipe`
  - Time (2): `Posterize Time`, `Echo`
  - Transform (13): `Horizontal Flip`, `Vertical Flip`, `Grow`, `Shrink`, `Move`, `Spin`,
    `Wiggle`, `Camera Shake`, `3D Rotate`, `Spacer`, `Crop`, `Edge Feather`, `Transform`
  - Utility (8): `Simple Text`, `Timecode`, `Clip Name`, `Metadata Burn-in`, `Stroke`,
    `Cineon Converter`, `Clone`, `Auto Align`
  - Sum = **122** definitions (105 `[Rust]`, 17 disabled). The source header states
    "21 categories"; the table in `EFFECTS_CATALOG.md §2.1` enumerates the 16 listed above —
    report this discrepancy, do not silently reconcile it.
- **Screenshots:** `react/S125_all_video_effects.png` · `gpui/S125_all_video_effects.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:26-50`; `EFFECTS_CATALOG.md:153-157`

### S126 — Apply every audio effect (45-definition / 32-shown sweep)
- **Context:** an `audio` clip selected; `AUDIO 32` catalogue sub-tab.
- **Click path:** expand each of the 8 category accordions in order
  (`Volume, EQ, Dynamics, Repair, Spatial, Time & Pitch, Creative, Analysis`), double-click
  every enabled card, and read the `Applied Effects (n)` header plus each rendered
  `AudioFxCard`. Apply the rack presets after the sweep.
- **Expected state / strings:** 45 data definitions / **32 shown** in the browser; 25 kinds
  carry `[Rust]`; category counts begin `VOLUME 4`, `EQ 8`, `DYNAMICS 5…`; card statuses
  `Analysis` (italic), `Soon` (stub), `Preview` (amber), disabled rows `opacity-40
  cursor-not-allowed`; rack presets `Voice Cleanup`, `Podcast Voice`, `Music Under Voice`,
  `Telephone`, `Small Room Ambience`, `Broadcast Loudness` (last locked until loudness
  normalization reaches production). All numeric audio params must call
  `syncAudioEffectParam`; each card renders `EffectHeader` height 38px, `FX` badge 28×22,
  param rows 26px, `Bypass` toggle 30×18.
- **Screenshots:** `react/S126_all_audio_effects.png` · `gpui/S126_all_audio_effects.png`
- **GPUI hook:** `manual/none`
- **Compare:** G, S, C, A, Col
- **Status:** documented
- **Sources:** `EFFECTS_CATALOG.md:55-58`; `research/07_CONTROLS.md:769-885`;
  `DEEP_UI_AUDIT_AND_GPUI_GAP.md:51,128-130`

---

## P. Coverage summary

| # | Category | Scenario IDs | Count |
|---|---|---|---:|
| A | Media import and resulting clips / thumbnails / waveforms | S001–S010 | 10 |
| B | Video-effects catalogue and application | S011–S020, S125 | 11 |
| C | Custom effect panels (10 bespoke panels) | S021–S036 | 16 |
| D | Audio effects, graphs, meters, floating window | S037–S044, S126 | 9 |
| E | Transitions and transition controls | S045–S050 | 6 |
| F | Text effects / animations / presets | S051–S058 | 8 |
| G | Subtitles (Edit / Animations / Presets / word effects) | S059–S066 | 8 |
| H | Tracks (create / delete / properties / context) | S067–S072 | 6 |
| I | Clip context menu (29 rows), Label submenu, dialogs | S073–S078 | 6 |
| J | Drawers (Effect Controls, Keyframes, Curve, strip, Scopes) | S079–S084 | 6 |
| K | Navbar (9 menus, submenus, pills, shortcuts, export) | S085–S100 | 16 |
| L | Menu rails (9 panels, hover tooltips, stubs) | S101–S109 | 9 |
| M | Expansion, scrim, scrubbing, resizing, visibility, scrolling | S110–S118 | 9 |
| N | Hover, focus, tab underline, tooltips, disabled states | S119–S124 | 6 |
| O | Exhaustive application sweeps (all video / all audio effects) | S125–S126 | 2 |
| | **TOTAL** | **S001–S126** | **126** |

### Hook coverage cross-check

| GPUI verify-state hook | Scenarios that use it |
|---|---|
| `menu` | S086–S092, S093–S099 (subset), S119, S124 |
| `no-source` | S111, S114 |
| `no-right` | S079, S114 |
| `expand-source` | S111, S113 |
| `expand-timeline` | S110, S112, S113 |
| `menu-rails` | S101–S109 |
| `export` | S100 |
| `shortcuts` | S099 |
| `clip_context` | S073 |
| `label_submenu` | S074 |
| `track_context` | S070, S071 |
| `scopes` | S084 |
| `keyframes` | S080, S081, S082, S083 |
| `both` | S084 (combined scopes + keyframes overlay) |
| `manual/none` | all remaining scenarios |

All 14 hook strings are exercised by at least one scenario.

---

## Q. Scenarios that require native Tauri-only features

The React source of truth is served as a **static export over HTTP**, so `isNativeShell()` is
false. The following scenarios can capture **chrome/strings/geometry** in the browser but
**cannot capture their live content** there; a packaged Tauri shell (or a seeded GPUI state) is
required for the data-bearing half. These are explicitly called out so a "captured-react" status
is never mistaken for a fully validated scenario.

| Scenario(s) | Native-only content that cannot be captured in the static export |
|---|---|
| S001–S006 | **Real media import**: `handleFileUpload()` routes all bytes through `octavius_ingest_blob_*` (Tauri IPC). No media row, clip, thumbnail or waveform is produced off-shell. Authoring constraints: non-`blob:` `details.src` and `mediaAssets` as an **array** (`DEEP_UI_AUDIT_AND_GPUI_GAP.md:23-25`). |
| S004, S010, S084 | **Real preview frames**: native WebView2/D3D surface feeds the Program Monitor, scopes and the HSL eyedropper. Off-shell the monitor shows `Preview is available in the desktop app` and scopes paint an empty gridded surface (`MISSED_AND_STUBS.md:74`). |
| S005, S041, S044 | **Waveforms, audio graphs, meters and loudness**: the tap (`octavius_audio_session_tap`, 20 Hz) and `effectCurve` / `sessionClipPreview` probes are native. Layout is identical; data is absent off-shell (`MISSED_AND_STUBS.md:79`; `research/04_AUDIO_GRAPHS.md:12-18`). |
| S066 | **Silence/transcription analysis**: Auto Cut Silence shows `silence analysis requires the native audio engine...`; the Auto Caption jobs pipeline needs a real media file uploaded to the Python backend. |
| S043, S100 | **Export runner, connector export, preview-render jobs** require the Rust side; off-shell export can silently do nothing from the menu path (`MISSED_AND_STUBS.md:80`; `MISSED_AND_STUBS.md:44`). |
| S001, S067, S068, S114 | **Native file pickers / VCS cluster**: `nativePersistenceClient.pickProjectPath` returns `null` off-shell; the branch badge, version pill, Saved/Unsaved dot, Save Version and History buttons only render when `nativeVcsClient.getCurrentState()` returns state. |
| S066 (Record), S108 | **Screen capture**: Record screen dialog controls only appear when `capabilities.nativeCapture` is true (`MISSED_AND_STUBS.md:81`). |
| S061, S066 | **Browser agent window**: geometry-reporting hole for a native Chromium HWND; no visible chrome off-shell by design (`MISSED_AND_STUBS.md:76`). |

**Rule for capture runs:** mark a scenario `captured-react` when the chrome is captured; keep a
sub-note in the capture JSON naming the native-only field that is empty/placeholder. A scenario
only reaches `superimposed` when both sides' comparable dimensions match **and** any native-only
difference is explicitly acknowledged rather than silently treated as a GPUI defect.

---

*End of volume 02. Companion volumes: `01_RENDERING_AND_CANVAS.md`,
`03_FINDINGS_AND_DELTAS.md` (to be authored by sibling sessions).*
