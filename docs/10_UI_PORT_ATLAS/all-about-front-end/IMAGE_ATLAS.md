# Volume 6 — Image Atlas (every capture, with exact source rectangles)

All images live in `screenshots/` (full 1600 × 900 frames unless named) and `panels/`
(crops cut from those frames at the listed pixel rectangle). Every crop was produced
with `System.Drawing` from the measured rectangle, so the crop **is** the panel at its
real size — no scaling, no padding.

---

## A. Edit workspace — default (docked) state

| Image | Source frame | Source rect (x,y,w,h) | Shows |
|---|---|---|---|
| `screenshots/edit-workspace-1600x900-golden.png` | — | 1600 × 900 | authoritative default Edit view |
| `screenshots/edit-workspace-1600x900.png` | — | 1600 × 900 | independent second capture |
| `screenshots/laptop-screen-1536x864.png` | — | 1536 × 864 | same UI on the laptop's physical screen |
| `panels/01-navbar.png` | golden | (0,0,1600,48) | logo, 9 menus, 4 workspace pills, Agent X, Export |
| `panels/02-left-sidebar.png` | golden | (0,56,396,844) | whole left column |
| `panels/03-source-monitor.png` | golden | (0,56,396,486) | header, drop area, scrubber, transport |
| `panels/04-project-panel.png` | golden | (0,558,396,338) | Media/Effects tabs, search, empty state, Create New |
| `panels/05-center-area.png` | golden | (404,56,871,844) | whole centre column |
| `panels/06-program-monitor-preview.png` | golden | (404,56,604,497) | Program Monitor label + drop state + transport bar |
| `panels/07-keyframe-panel.png` | golden | (1016,56,259,497) | Transitions/Keyframes/Curve + transition list |
| `panels/08-timeline.png` | golden | (404,569,871,331) | whole timeline panel |
| `panels/09-media-toolbar.png` | golden | (404,569,871,49) | 10 tool buttons |
| `panels/10-editing-toolbar.png` | golden | (404,618,44,282) | 8 tools + 2 separators |
| `panels/11-effect-controls.png` | golden | (1283,56,317,844) | 4 tabs + empty state |
| `screenshots/clip-selected-state.png` | — | 1600 × 900 | text clip created; inspector populated |
| `screenshots/effect-controls-detail.png` | — | 1600 × 900 | property rows, 2 px sliders, 7 px thumbs, 52 × 28 numeric fields |

## B. Alternate panel states / expansion

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/expansion-timeline.png` | — | 1600 × 900 | timeline expanded + scrim |
| `panels/17-timeline-expanded.png` | expansion-timeline | (80,100,1440,700) | expanded panel only, z 9999 |
| `screenshots/panel-keyframe-strip-open.png` | — | 1600 × 900 | Keyframe Editor strip under timeline |
| `panels/15-keyframe-editor-strip.png` | panel-keyframe-strip-open | (404,761,871,139) | 5 px handle, 30 px header, empty body |
| `screenshots/panel-video-scopes-settings.png` | — | 1600 × 900 | scopes with settings bar |
| `panels/12-video-scopes-window.png` | panel-video-scopes-settings | (80,80,600,500) | 4 scope cards (Histogram off) |
| `screenshots/scopes-horizontal-histogram.png` | — | 1600 × 900 | histogram ON + horizontal layout |
| `panels/37-scopes-horizontal-histogram.png` | scopes-horizontal-histogram | (80,80,600,500) | four 140 × 140 canvases in a row |
| `screenshots/panel-rotoscope-open.png` | — | 1600 × 900 | rotoscope opened below viewport at (396,924) |
| `screenshots/panel-ai-chat-open.png` | — | 1600 × 900 | Agent X panel replaces right column |
| `panels/21-agent-x-panel.png` | panel-ai-chat-open | (1295,56,305,844) | AI chat panel only |

## C. Menus, dropdowns, context menus

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/menu-File-open2.png` | — | 1600 × 900 | File menu, 32 rows |
| `panels/14-file-menu.png` | menu-File-open2 | (340,39,260,857) | File menu only |
| `screenshots/menu-Edit-open.png`, `menu-Clip-open.png`, `menu-Sequence-open.png`, `menu-Markers-open.png`, `menu-Graphics---Titles-open.png`, `menu-View-open.png`, `menu-Help-open.png` | — | 1600 × 900 | each navbar menu |
| `screenshots/menu-window-open.png` | — | 1600 × 900 | Window menu |
| `panels/13-window-menu.png` | menu-window-open | (761,39,260,353) | Window menu only |
| `screenshots/menu-workspace-submenu.png` | — | 1600 × 900 | Window ▸ Workspace expanded |
| `screenshots/dropdown-videos.png`, `dropdown-images.png`, `dropdown-audio.png`, `dropdown-waveform.png`, `dropdown-volume.png` | — | 1600 × 900 | media-toolbar popovers |
| `panels/19-videos-dropdown.png` | dropdown-videos | (627,613,224,155) | Videos dropdown (224 × 155) |
| `screenshots/popover-export-open.png` | — | 1600 × 900 | Export popover |
| `panels/20-export-popover.png` | popover-export-open | (1340,44,240,152) | Export settings + MP4 selector |
| `screenshots/context-menu-timeline.png` | — | 1600 × 900 | timeline right-click menu |
| `panels/16-timeline-context-menu.png` | context-menu-timeline | (931,276,220,605) | all 38 menu items |

## D. Dialogs and modals

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/modal-add-track.png` | — | 1600 × 900 | Add Track modal opened |
| `panels/22-add-track-modal.png` | modal-add-track | (590,245,420,409) | five dashed track sections + OK/Cancel |
| `screenshots/modal-delete-track.png` | — | 1600 × 900 | Delete Track modal |
| `panels/32-delete-track-modal.png` | modal-delete-track | (590,272,420,356) | four sections + protected V1/A1 |
| `screenshots/dialog-speed.png` | — | 1600 × 900 | Speed / Duration dialog |
| `panels/33-speed-dialog.png` | dialog-speed | (659,634,361,200) | slider 0.1–4, Original/New, Cancel/Apply |
| `screenshots/modal-auto-caption.png` | — | 1600 × 900 | Auto Caption modal |
| `panels/28-auto-caption-modal.png` | modal-auto-caption | (410,210,780,480) | language/words/power + footer |
| `screenshots/marker-editor.png` | — | 1600 × 900 | marker editor dialog |
| `panels/23-marker-editor-dialog.png` | marker-editor | (630,239,340,422) | label, 10 colour swatches, notes |
| `screenshots/dialog-find-clips.png` | — | 1600 × 900 | Find Clips dialog |
| `panels/29-find-clips-dialog.png` | dialog-find-clips | (600,80,400,110) | input + Find/Next/Close |
| `screenshots/dialog-keyboard-shortcuts.png` | — | 1600 × 900 | shortcuts modal |
| `panels/18-keyboard-shortcuts-dialog.png` | dialog-keyboard-shortcuts | (590,297,420,305) | shortcut list |
| `screenshots/modal-connector-export.png` | — | 1600 × 900 | Connector Export modal |
| `panels/34-connector-export-modal.png` | modal-connector-export | (440,140,720,620) | Premiere package, manifest/Project.xml, Download ZIP |
| `screenshots/dialog-ai-provider.png` | — | 1600 × 900 | AI Provider dialog |
| `panels/35-ai-provider-dialog.png` | dialog-ai-provider | (576,114,448,672) | provider/key/model/endpoint/probe |
| `screenshots/dialog-media-sources.png` | — | 1600 × 900 | Media Sources (Pexels) dialog |
| `panels/36-media-sources-dialog.png` | dialog-media-sources | (576,262,448,375) | BYOK key field + Test/Save |

## E. Right-sidebar tabs and captions

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/right-tab-text.png` | — | 1600 × 900 | Text tab empty state |
| `panels/27-text-property-panel.png` | right-tab-text | (1283,56,317,844) | text tab only |
| `screenshots/right-tab-subtitle.png` | — | 1600 × 900 | Subtitle tab empty state |
| `panels/26-subtitle-tab.png` | right-tab-subtitle | (1283,56,317,844) | subtitle tab only |
| `screenshots/right-tab-recording.png` | — | 1600 × 900 | Recording tab empty state |
| `panels/25-screen-recording-panel.png` | right-tab-recording | (1283,56,317,844) | Scene/Motion/Cursor/Annotations rail |
| `screenshots/tab-subtitle-populated.png` | — | 1600 × 900 | caption clip selected; Edit tab |
| `screenshots/tab-subtitle-animations.png` | — | 1600 × 900 | 12 animation cards |
| `panels/38-subtitle-animations.png` | tab-subtitle-animations | (1283,56,317,844) | animation gallery only |
| `screenshots/tab-subtitle-presets.png` | — | 1600 × 900 | caption template gallery |
| `panels/39-subtitle-presets.png` | tab-subtitle-presets | (1283,56,317,844) | template cards only |
| `screenshots/effects-tab.png` | — | 1600 × 900 | Effects browser with 122/32/112 |
| `panels/24-effects-browser.png` | effects-tab | (0,558,396,338) | browser only |

## F. The other three workspaces

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/workspace-color.png` | — | 1600 × 900 | full Color workspace |
| `panels/40-color-gallery.png` | workspace-color | (34,55,282,459) | Gallery/LUTs/Looks/Presets/Stills |
| `panels/41-color-viewer.png` | workspace-color | (324,55,651,459) | viewer + HUD + transport |
| `panels/30-color-scopes-column.png` | workspace-color | (980,55,336,459) | Waveform/Parade/Vectorscope/Histogram/CIE |
| `panels/42-color-grading-cards.png` | workspace-color | (34,610,1250,170) | Basic Correction, Wheels, Curves, HSL, Mask, Tracker… |
| `panels/43-color-keyframe-dock.png` | workspace-color | (34,780,1290,120) | Lumetri keyframe dock |
| `screenshots/workspace-audio.png` | — | 1600 × 900 | full Audio workspace |
| `panels/44-audio-library.png` | workspace-audio | (57,56,188,540) | Media/Effects/Presets browser |
| `panels/45-audio-transport.png` | workspace-audio | (252,56,1038,82) | transport, timecode, sample rate, zoom |
| `panels/31-audio-console-racks.png` | workspace-audio | (252,265,1038,277) | EQ / Compressor / Limiter / Stereo |
| `panels/46-audio-effect-chain.png` | workspace-audio | (1300,56,296,540) | Effect Chain inspector |
| `panels/47-audio-mixer.png` | workspace-audio | (57,558,240,342) | A1 / A1 / ST / Master mixer |
| `screenshots/workspace-agenting.png` | — | 1600 × 900 | full Agenting workspace |
| `panels/48-agenting-agentx.png` | workspace-agenting | (8,56,412,844) | Agent X left column |
| `panels/49-agenting-preview.png` | workspace-agenting | (440,58,800,472) | Preview panel |

---

## G. Menu submenus (all five remaining chains)

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/submenu-file-new.png` | — | 1600 × 900 | File ▸ New expanded inline |
| `panels/50-submenu-file-new.png` | submenu-file-new | (340,39,260,857) | Project…/Production…/Team Project…/Sequence…/Add Track… |
| `screenshots/submenu-file-export.png` | — | 1600 × 900 | File ▸ Export expanded inline |
| `panels/51-submenu-file-export.png` | submenu-file-export | (340,39,260,857) | Media… Ctrl+M, AME/Captions/EDL/OMF/AAF/FCP XML, Octavius → Premiere/Resolve |
| `screenshots/submenu-clip-label.png` | — | 1600 × 900 | Clip ▸ Label expanded inline |
| `panels/52-submenu-clip-label.png` | submenu-clip-label | (421,39,260,297) | 14 colour swatches + None |
| `screenshots/submenu-edit-preferences.png` | — | 1600 × 900 | Edit ▸ Preferences expanded inline |
| `panels/53-submenu-edit-preferences.png` | submenu-edit-preferences | (380,39,260,486) | General/Audio/Auto Save/Captions/Labels/Media/Memory/Playback/Timeline/Trim (all disabled) |
| `screenshots/submenu-graphics-newlayer.png` | — | 1600 × 900 | Graphics & Titles ▸ New Layer expanded inline |
| `panels/54-submenu-graphics-newlayer.png` | submenu-graphics-newlayer | (603,39,260,164) | Text/Rectangle/Ellipse/Legacy Titler (all disabled) |

## H. Additional dialogs and interaction states

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/dialog-rename.png` | — | 1600 × 900 | Rename Clip dialog opened from clip context menu |
| `panels/55-rename-dialog.png` | dialog-rename | (659,663,361,142) | input + Cancel / Rename |
| `screenshots/panel-ripple-preview.png` | — | 1600 × 900 | Ripple Delete Preview opened |
| `panels/56-ripple-delete-preview.png` | panel-ripple-preview | (420,218,760,464) | Before/After mini-timelines, 5.0s removed, affected items |
| `screenshots/dialog-record-screen.png` | — | 1600 × 900 | Record screen dialog (from Project panel Record button) |
| `panels/57-record-screen-dialog.png` | dialog-record-screen | (544,290,512,320) | source/mic/quality/format/countdown/motion controls |
| `screenshots/misc-slash.png` | — | 1600 × 900 | Agent X slash palette while typing `/` |
| `panels/58-slash-palette.png` | misc-slash | (1317,578,261,240) | slash command list (undo, redo, captions, effects…) |
| `screenshots/state-disabled-hover.png` | — | 1600 × 900 | hover on a disabled File-menu row |
| `panels/59-disabled-tooltip.png` | state-disabled-hover | (595,118,145,28) | tooltip `Currently not available` |
| `screenshots/state-toolbar-hover.png` | — | 1600 × 900 | hover state on a media-toolbar button |
| `screenshots/animation-expand-120ms.png` | — | 1600 × 900 | expansion at 120 ms — panel in place, content hidden, scrim darkening |
| `screenshots/animation-expand-350ms.png` | — | 1600 × 900 | expansion at 350 ms — content reappearing, scrim at full blur |

---

## I. Custom effect panels, effect menu, silence analysis

| Image | Source frame | Source rect | Shows |
|---|---|---|---|
| `screenshots/panel-effects-all-custom-top.png` | — | 1600 × 900 | populated inspector: Motion/Opacity sections + Applied Effects (8) with Lumetri Color expanded |
| `panels/60-effect-controls-populated-top.png` | panel-effects-all-custom-top | (1283,56,317,844) | right panel only, top |
| `screenshots/panel-effects-all-custom.png` | — | 1600 × 900 | same inspector scrolled to the bottom — Gaussian Blur panels + mask editors |
| `panels/61-effect-controls-custom-bottom.png` | panel-effects-all-custom | (1283,56,317,844) | right panel only, bottom |
| `screenshots/panel-effect-ASC-CDL.png`, `panel-effect-Color-Balance.png`, `panel-effect-Tint.png`, `panel-effect-Gaussian-Blur.png`, `panel-effect-Extract.png` | — | 1600 × 900 | five progressive application states (each double-click added one effect; all panels remain in the DOM simultaneously — 73 sliders, 72 numeric inputs, 5211 chars of inspector text) |
| `measurements/panel-effects-all-custom.json` | — | — | full inspector text + control counts for the eight stacked effects |
| `screenshots/effect-context-menu.png` | — | 1600 × 900 | right-click on an applied-effect row |
| `panels/63-effect-context-menu.png` | effect-context-menu | (1400,745,120,147) | Cut / Copy / Paste / ── / Delete, `z-[10002]` |
| `screenshots/panel-auto-cut-silence.png` | — | 1600 × 900 | Auto Cut Silence opened from the clip context menu |
| `panels/64-auto-cut-silence.png` | panel-auto-cut-silence | (544,313,512,274) | dialog with native-analysis-unavailable message, Cancel / Apply 0 Cuts |

**How the custom-panel state was produced:** `effect-controls-inner.tsx:126-136` only renders
Applied Effects for `video | image | adjustment | colormatte | audio` clips, while the browser
session can only create text/caption clips. A `video`-type clip with a non-`blob:` `details.src`
was injected into `acs_project_v1`, then eight effects were applied through the real Effects
tab (double-click on cards). `loadProjectFromStorage` deletes clips whose source is a blob URL
or whose type is adjustment/colormatte, which is why the first injection attempts failed.

---

## J. Deep audit with real clips (Volume 7)

All captures below are 1600 × 900, made with real video/audio/text/caption clips present in the
project (see `DEEP_UI_AUDIT_AND_GPUI_GAP.md` §1–2).

| Image | Shows |
|---|---|
| `screenshots/audit-rich-project.png` | Edited project: Media list with 3 assets, 3 timeline tracks, 5 clips, 3 applied effects, populated Effect Controls |
| `screenshots/panel-media-effects-tab.png`, `panel-catalogue-effects.png` | Media ▸ Effects ▸ EFFECTS 122 with category accordions and per-row Apply |
| `screenshots/panel-catalogue-audio.png` | AUDIO 32 sub-tab (VOLUME 4, EQ 8, DYNAMICS 5…) |
| `screenshots/panel-catalogue-transitions.png` | TRANSITIONS 112 sub-tab (DISSOLVE/WIPE/LIGHTS/GRUNGE/TRANSFORMERS/IMMERSIVE) |
| `screenshots/panel-media-create-new.png` | Create New menu `(198,730,160,94)` z10001 — Folder / Adjustment Layer / Color Matte |
| `screenshots/panel-media-grid-view.png` | Grid view with + Add buttons on media cards |
| `screenshots/righttab-text.png` | Text tab: live text/char count, Font/Weight/Face/Size, TITLE/IMPACT presets, styling sections, 12 animation cards |
| `screenshots/righttab-subtitle.png` | Subtitle ▸ Edit: Caption Preview, Text Box, Transform, Layout, Format, Colors, Effects |
| `screenshots/righttab-subtitle-animations.png` | Subtitle ▸ Animations: 12 cards |
| `screenshots/righttab-subtitle-presets.png` | Subtitle ▸ Presets: 24+ caption templates |
| `screenshots/righttab-recording.png` | Recording tab empty state: `Add recording overlays` |
| `screenshots/righttab-effect-controls.png` | Effect Controls with all 9 section headers |
| `screenshots/center-keyframes-tab.png` | Keyframes tab: 7 animated properties + SELECTED KEYFRAME + TIMELINE |
| `screenshots/center-curve-tab.png` | Curve tab: PROPERTY picker + Add Keyframes/Reset/Revert/Apply |
| `screenshots/timeline-clip-context-rich.png` | 29-row clip context menu `(670,262,220,623.5)` z10001 |
| `screenshots/timeline-label-submenu.png` | Label ▶ submenu `(893,834,140,355)` z110 — 14 swatches |
| `screenshots/timeline-track-context.png` | Track-header context menu `(460,738,160,115)` z10001 |
| `screenshots/audit-start-state.png`, `audit-upload-attempt.png`, `audit-import-inpage.png` | Native-only import boundary evidence |

---

## What could not be imaged (and why)

Almost everything capturable now has an image. The remaining gaps fall into three groups:

### 1. Blocked by environment (text-documented in Volume 3–4)
- **Crop dialog** (Recordly Scene → Edit crop…): requires a clip carrying Recordly data, which
  can only be produced by the native screen recorder.
- **Media result card states** (Preview / Open / Import, error states): require a configured
  Pexels key and live search results.
- **Auto Cut Silence analysis result**: the panel itself is captured (section I), but the
  waveform/threshold/cut-plan state requires the native audio engine — the dialog shows
  `silence analysis requires the native audio engine; no native analysis is available in this build`.

### 2. Present in source but absent from the deployed static build
- **Keyboard Shortcuts `Change` / `Reset` buttons and `Press keys…` capture input**: the
  captured dialog shows only the shortcut list and `Close` (see `dialog-keyboard-shortcuts.png`).
- **AI Provider model combobox / picker popup**: in the built export the Model control is a
  plain 398 × 36 `<input>` showing `big-pickle`, not the searchable model list described in source.

### 3. Native-only (intentionally excluded per request)
Real preview frames, VCS cluster / history / save-version / recovery, browser-agent HWND,
export runner, screen capture. Native meters/graphs are visible (with seeded data) in the
Audio workspace captures. See `MISSED_AND_STUBS.md` §3.
