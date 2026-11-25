# 06 — The dedicated comparison registry

> This is the single table where React and GPUI are compared surface by surface. Every row carries
> the authoritative React rect, the GPUI counterpart, the exact strings/controls, the measured
> superimposition result, and an honest status. Read [`01_METHODOLOGY.md`](01_METHODOLOGY.md)
> before interpreting a percentage.

---

## 1. Starting truth (baseline, before this atlas)

| Area | Approx. parity | Status |
|---|---|---|
| Window shell, 3-column layout, seam sizes, z-order | ~90% | Closest to correct |
| Navbar, 9 menus, workspace pills | ~75–85% | Present, minor spacing/icon drift |
| Panel frames (rects, tab bars, section headers) | ~70–80% | Skeleton is there |
| Panel content / data binding | ~15–25% | Biggest weakness |
| Effects catalogue + custom effect panels | ~20% | Registries claimed, real controls not surfaced |
| Context menus / submenus (29-row clip menu, Label) | ~5–10% | Mostly missing |
| Text / Subtitle / Recording tabs | ~10% | Static placeholders |
| Expansion animations, scrim, FLIP | 0–5% | Not implemented |
| Native ingest / preview / waveforms | 0% | Shell-only, excluded by the user |

**Verdict at baseline:** a convincing structural shell, not a pixel/UX replica. Target after
refinement: 85–95%; the remainder is the native-only surfaces excluded by the user.

---

## 2. Authoritative React geometry (fresh DOM measurement, 1600×900)

From `measurements/S001_base.json` (live built export, injected realistic project):

| Surface | x | y | w | h |
|---|---:|---:|---:|---:|
| left-sidebar (Source + Media) | 0 | 56 | 396 | 844 |
| sourceMonitor | 0 | 56 | 396 | 486.2 |
| projectPanel (Media) | 0 | 558.2 | 396 | 337.8 |
| center-area | 404 | 56 | 871.2 | 844 |
| center-top (preview) | 404 | 56 | 604.2 | 496.8 |
| keyframePanel (Transitions) | 1016.2 | 56 | 259 | 496.8 |
| timeline | 404 | 568.8 | 871.2 | 331.2 |
| effect-controls | 1283.2 | 56 | 316.8 | 844 |

Tab bar rects (exact):

| Tab | rect | selected |
|---|---|---|
| Transitions | (1022.2, 59, 81×29) | true (default) |
| Keyframes | (1105.2, 59, 81×29) | false |
| Curve | (1188.2, 59, 81×29) | false |
| Effect Controls | (1287.2, 59, 89.1×29) | true (default) |
| Text | (1376.3, 59, 73.2×29) | false |
| Subtitle | (1449.5, 59, 73.2×29) | false |
| Recording | (1522.8, 59, 73.2×29) | false |

Whole-viewport counts at this state: **227 buttons, 53 inputs, 7 role=tabs**. These are the exact
counts to beat; "close enough" is not a pass.

---

## 3. Measured superimposition results (this pass)

Manual landmark alignment, 1600×900, React `S001_base.png` ↔ GPUI `G000_base_1600x900.png`.
Rect pairs and raw JSON are in `measurements/*_compare.json`; images in `captures/superimpose/`
and `captures/diffmaps/`.

| Surface | React rect | GPUI rect | MAE | Indicative parity | Δcolour | Evidence |
|---|---|---|---:|---:|---:|---|
| source_content | (8,82,390×340) | (28,110,470×380) | 1.459 | **99.43%** | 0.49 | `source_content_blend.png`, `_diff.png` |
| program_content | (410,82,570×340) | (506,110,730×380) | 17.513 | **93.13%** | 17.61 | `program_content_blend.png` |
| transitions_list | (1018,100,258×300) | (1244,130,290×300) | 11.048 | **95.67%** | 3.75 | `transitions_list_blend.png` |
| navbar | (0,0,1600×48) | (25,25,1495×45) | 21.937 | **91.40%** | 5.84 | `navbar_blend.png` |
| media_panel | (8,562,390×200) | (28,660,470×184) | 11.469 | **95.50%** | 0.75 | `media_panel_blend.png` |
| timeline_header | (404,570,875×90) | (506,675,730×90) | 11.592 | **95.45%** | 1.32 | `timeline_header_blend.png` |

**Reading the evidence honestly.** The `source_content` blend shows the same icon and the same
string but two slightly offset copies of the text — close, not exact. The `navbar` blend shows two
distinct sets of menu labels at different x positions — the ~91% figure is driven by geometry
drift, not by colour. `program_content` carries the largest delta because React shows the
native-preview empty state while GPUI shows a different preview surface; that is the known
native-only gap, not a theme regression. **None of these percentages proves ≤1 px geometry.** The
nav/menu label offset visible in the blend is exactly why geometry is checked against the JSON
separately.

Rejected metric: `tools/compare.py` (FFT phase correlation) returned phase score `0.0131` and a
false origin `(0,0)` for the same source crop. It is retained to document that automatic alignment
is unreliable on these dark, low-contrast panels; its numbers are not used.

---

## 4. Per-surface registry

Legend: **Class** = `Missing | Placeholder | Wrong model | Wrong geometry | Near | Correct`
(GPUI implementation classification). **Evidence** paths are relative to `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/`.

### 4.1 Shell and navigation

| ID | Surface | React authority | GPUI counterpart | Strings/controls | Class | Status | Evidence |
|---|---|---|---|---|---|---|---|
| R01 | Window shell, 3-column split, 16 px seams | §2 rects; `ALL_ABOUT_FRONTEND.md §4` | `shell.rs` splits (outer 25/55/20, 8 px handles) | Seams reproduced as quirks | Near | Implemented · GPUI-capture | `G000_base_*` |
| R02 | Navbar (48 px, logo, 9 menus, 4 pills, Agent X, Export) | tab/menu rects in §2; `08_MENUS_TOOLBARS.md` | `ui/navbar.rs` | 91.40% indicative; visible label drift | Near (geometry drift) | Implemented · needs ≤1 px pass | `navbar_blend.png`, `S001_base.json` |
| R03 | Window menu dropdown + 9 items | `S002_file_menu.png`; menu spec | `ui/menu_rails.rs`, verify `menu` | Exact item strings + checkmarks | Near | Implemented · GPUI-capture | `S002_file_menu.png`, `G001_file_menu_*` |
| R04 | 9 menu rails, submenus, ~50 stubs | `MISSED_AND_STUBS.md`; `S013_menu_rails` | `ui/menu_rails.rs`, verify `menu-rails` | Stubs stay disabled with `Currently not available` | Placeholder (stubs intended) | Implemented for chrome; stubs preserved | `G002_menu_rails_*` |
| R05 | Export popover | menu spec; verify `export` | `shell.rs` | Popover at (1340,44) | Near | Implemented · GPUI-capture | `G003_export_popover_*` |
| R06 | Keyboard Shortcuts dialog | built export (no Change/Reset) | verify `shortcuts` | Source-only controls must stay absent | Near | Implemented · GPUI-capture | `G004_shortcuts_dialog_*` |

### 4.2 Monitors and media

| ID | Surface | React authority | GPUI counterpart | Strings/controls | Class | Status | Evidence |
|---|---|---|---|---|---|---|---|
| R07 | Source Monitor | (0,56,396×486.2); `source_monitor.json` | `shell.rs` | `Source: No clip selected`, `Select a media asset to open in Source`, `Frame --/--` | Near · 99.43% indicative | Implemented · Superimposed | `source_content_blend.png` |
| R08 | Program Monitor + transport | (404,56,604.2×496.8); `program_monitor.json` | `shell.rs` + native surface | `Preview is available in the desktop app` | Near · 93.13% indicative | **Deferred** (native preview frames excluded) | `program_content_blend.png` |
| R09 | Media/Project panel, tabs, Create New | (0,558.2,396×337.8); `media_project.json`, `media_panel.rs` | `ui/media_panel.rs` | Media/Effects tabs, search, VIDEO/AUDIO groups | Near · 95.50% indicative | Implemented · Superimposed | `media_panel_blend.png`, `S003_media_effects.png` |
| R10 | Media toolbar (10 icon buttons) | `media_toolbar.json` | `timeline_view.rs` | Icon-only 32 px set | Wrong geometry (text labels present) | Needs fix | `07_GAP_...register` WP-6 |
| R11 | Editing rail (8 tools + 2 separators) | `editing_toolbar.json` | `timeline_view.rs` | 44 px rail icons | Near | Implemented | `S001_base.png` |

### 4.3 Right sidebar (the largest baseline gap)

| ID | Surface | React authority | GPUI counterpart | Exact strings / counts | Class | Status | Evidence |
|---|---|---|---|---|---|---|---|
| R12 | Effect Controls tab | (1283.2,56,316.8×844); `effect_controls.json` | `ui/effect_controls.rs`, `ui/panels.rs` | `No clip selected` / `Select a clip in the timeline to edit its properties and effects.` | Near (after modularisation) | Implemented · Unit-tested | `S001_base.png`, `effect_controls.rs` |
| R13 | Text tab | Tab (1376.3,59,73.2×29); `text.json` | `ui/text_tab.rs` | 791 chars / 44 buttons / 5 checkboxes / 2 inputs / 1 slider | Wrong model / Placeholder | Needs data-binding | `02_...`, `03_...`, `04_...`, `PARITY_LEDGER.md` |
| R14 | Subtitle ▸ Edit | `subtitle.json` | `ui/subtitle_tab.rs` | 317 chars / 37 buttons | Wrong model / Placeholder | Needs data-binding | `S005_subtitle_edit.png` |
| R15 | Subtitle ▸ Animations | sub-tab y=103 h=36 | `ui/subtitle_catalog.rs` | Exactly 12 typed cards | Missing → partial | Needs typed catalogue | `S006_subtitle_animations.png` |
| R16 | Subtitle ▸ Presets | sub-tab y=103 h=36 | `ui/subtitle_catalog.rs` | 24+ typed templates | Missing → partial | Needs typed catalogue | `S007_subtitle_presets.png` |
| R17 | Recording tab | Tab (1522.8,59,73.2×29) | `ui/text_tab.rs`/panels | No Recordly data → `Scene` description + `Add recording overlays` (9 buttons) | Placeholder | Needs data-binding | `S008_recording_tab.png` |

### 4.4 Centre panel

| ID | Surface | React authority | GPUI counterpart | Strings/controls | Class | Status | Evidence |
|---|---|---|---|---|---|---|---|
| R18 | Transitions panel | (1016.2,56,259×496.8); `S001_base.png` | `ui/transitions_panel.rs` | 112 grouped entries; instructional banner; plain grouped list (NO `Apply at`, NO durations) | Wrong model | Needs model correction | `transitions_list_blend.png`, `S001_base.png` |
| R19 | Keyframes panel | Tab (1105.2,59,81×29) | `ui/keyframes_panel.rs` | 7 lanes: Position X/Y, Scale, Rotation, Anchor X/Y, Opacity; `0 animated`, `SELECTED KEYFRAME (AUTO)`, `TIMELINE` | Wrong model (5 lanes) | Needs field correction | `S009_keyframes.png`, `keyframe_panel.json` |
| R20 | Curve panel | Tab (1188.2,59,81×29) | `ui/keyframes_panel.rs`/curves | Presets collapsed by default; graph interaction | Missing/partial | Needs implementation | `S010_curve.png`, `05_...` motion atlas |
| R21 | Expansion animation, scrim, FLIP | expansion formula; motion atlas | `shell.rs` | w/h/left/top formula; scrim 480 ms, flight 420 ms | Missing → Approximation | GPUI 0.2.2 approximation only | `05_...`, `S012_expand_timeline.png`, `G008_expand_timeline_*` |

### 4.5 Timeline, menus, drawers

| ID | Surface | React authority | GPUI counterpart | Strings/controls | Class | Status | Evidence |
|---|---|---|---|---|---|---|---|
| R22 | Timeline header/ruler/playhead/tracks | (404,568.8,871.2×331.2); `timeline.json` | `timeline_view.rs` | 95.45% indicative | Near | Implemented · Superimposed | `timeline_header_blend.png`, `S001_base.png` |
| R23 | Keyframe Editor strip | hidden by default; `keyframe_strip.json` | `timeline_view.rs` (always visible) | Toggled by media-toolbar Diamond | Wrong default | Needs default fix | `G013_keyframe_strip_*` |
| R24 | Clip context menu | (670,262,220×623.5), z=10001, 29 rows | `ui/context_menus.rs`, verify `clip_context` | Exact 29 strings, 1 px separators, checked/disabled | Missing → partial | Implemented · GPUI-capture | `S011_clip_context.png`, `G009_clip_context_*` |
| R25 | Label submenu | (893,834,140×355), z=**110 (re-measure)** | `ui/context_menus.rs`, verify `label_submenu` | 14 swatches Aqua…None | Missing → partial | Implemented · z pending re-measure | `G010_label_submenu_*` |
| R26 | Track-header menu | (460,738,160×115), z=10001 | `ui/context_menus.rs`, verify `track_context` | Add Track, Delete Track, Toggle Video Output, Toggle Audio Output | Missing → partial | Implemented · GPUI-capture | `G011_track_context_*` |
| R27 | Video Scopes floating window | (80,80,600×500), z=100 | verify `scopes` | 2×2 grid, draggable, gear, X, hatch resize (min 300×250) | Partial | Implemented · GPUI-capture | `G012_video_scopes_*`, `05_SCOPES.md` |
| R28 | Effects catalogue + custom panels | `EFFECTS_CATALOG.md`; `03_EFFECT_CONTROLS.md` | `ui/effect_controls.rs` | 122 video / 45 audio / 112 transitions / 10 custom panels | Placeholder (~20%) | Needs full control surface | `S003_media_effects.png`, research 03 |

### 4.6 Native-only (Deferred — excluded by the user)

| ID | Surface | Reason | Status |
|---|---|---|---|
| R29 | Real media import, thumbnails, waveforms | Native `octavius_ingest_blob_*` cannot run off-shell | Deferred |
| R30 | Real preview frames / pixel-perfect preview | Native renderer; `WS_POPUP` surface | Deferred |
| R31 | Auto Cut Silence analysis result | Native audio engine; dialog shows exact `silence analysis requires the native audio engine...` | Deferred |
| R32 | VCS, export runner, screen capture | Explicitly excluded native-only surfaces | Deferred (out of scope) |

---

## 5. Current overall assessment (honest, evidence-backed)

The fresh captures and superimpositions in this atlas confirm the baseline is **not** fixed by the
shell work alone. Measured content-region parity across six surfaces averages roughly
**95% indicative**, but that figure is dominated by large, dark, mostly-empty panels and is
**not** the UX/functional parity number. The functional parity remains governed by the content
dimensions in §4: the Text/Subtitle/Recording group, Transitions/Keyframes models, custom effect
panels and context-menu row sets are still the controlling weaknesses.

| Dimension | Indicative now | Evidence basis |
|---|---|---|
| Shell / frames / geometry | ~90% | §3 navbar + panel rects, `G000`/`S001` |
| Navbar / menus | ~91% indicative, geometry drift remains | `navbar_blend.png` |
| Panel content / data binding | ~15–25% (unchanged baseline) | §4 R13–R17, R28 |
| Effects/custom panels | ~20% | §4 R28 |
| Context menus / submenus | ~5–10% baseline; chrome now captured, rows need audit | §4 R24–R26 |
| Expansion animation | 0–5%; approximation only | §4 R21 |
| Native ingest / preview | 0%, Deferred | §4 R29–R31 |

**Overall honest parity remains in the 25–35% band for full UX fidelity.** The atlas has made the
gap *measurable and reproducible*, which is the precondition for closing it; it does not by itself
claim the gap is closed. Work orders are in
[`07_GAP_AND_REMEDIATION_REGISTER.md`](07_GAP_AND_REMEDIATION_REGISTER.md).

---

## 6. Acceptance criteria for a row to become green

A surface is upgraded from its current status only when all of the following are recorded:
1. rect within **1 px** at both viewports (`measurements/*.json`);
2. exact strings, button/input/slider/card counts (no approximations);
3. correct default state and interaction result per the scenario matrix;
4. z-order matching the re-measured ladder;
5. fresh React + GPUI captures and a blend/diff with an explained MAE;
6. `cargo check` + targeted tests + affected-crate tests with verbatim tails;
7. independent audit sign-off.

Anything short of this stays at its honest current status.
