# GPUI Port Checklist (Octavius Studio Native)

> Automated and tracked contract across all panels, chrome, dialogs, workspaces, and interaction states.
> Target reference: `1600 × 900` CSS px (DPR 1).
> Verification status vocabulary: `Not implemented` · `Unit-tested` · `Contract-tested` · `Integration-tested` · `E2E-tested` · `Independently audited` · `Deferred`. Bare completed claims without evidence are not permitted; every status must cite a mutation-checked test and a superimposition artifact in `docs/10_UI_PORT_ATLAS/all-about-front-end/PARITY_LEDGER.md`.

---

## 1. Shell & Layout Geometry (Phase 1)

| Area | Doc Reference | Image / Measurement | Expected Rect (1600×900) | Z-Index | Status |
|---|---|---|---|---|---|
| Shell Root | `ALL_ABOUT_FRONTEND.md §2.1` | `layout-1600x900.json:shell` | `(0, 0, 1600, 900)` | 1 | Unit-tested · Integration-tested |
| Navbar | `ALL_ABOUT_FRONTEND.md §5.1` | `01-navbar.png`, `layout-1600x900.json:navbar` | `(0, 0, 1600, 48)` | 200 | Unit-tested · Integration-tested |
| Working Area Top Gutter | `ALL_ABOUT_FRONTEND.md §2.1` | `layout-1600x900.json:layoutRoot` | `(0, 48, 1600, 852)` (pad 8px → y=56) | 0 | Unit-tested · Integration-tested |
| Left Column | `ALL_ABOUT_FRONTEND.md §2.1` | `02-left-sidebar.png`, `layout-1600x900.json:left-sidebar` | `(0, 56, 396, 844)` | auto | Unit-tested · Integration-tested |
| Left ↔ Center Seam Handle | `ALL_ABOUT_FRONTEND.md §2.3` | `layout-1600x900.json:resizeHandles[1]` | `(396, 56, 8, 844)` | auto | Unit-tested · Integration-tested |
| Center Column | `ALL_ABOUT_FRONTEND.md §2.1` | `05-center-area.png`, `layout-1600x900.json:center-area` | `(404, 56, 871.2, 844)` | auto | Unit-tested · Integration-tested |
| Center ↔ Right Seam Handle | `ALL_ABOUT_FRONTEND.md §2.3` | `layout-1600x900.json:resizeHandles[4]` | `(1275.2, 56, 8, 844)` | auto | Unit-tested · Integration-tested |
| Right Column | `ALL_ABOUT_FRONTEND.md §2.1` | `11-effect-controls.png`, `layout-1600x900.json:effect-controls` | `(1283.2, 56, 316.8, 844)` | auto | Unit-tested · Integration-tested |
| Source ↔ Project Seam Handle | `ALL_ABOUT_FRONTEND.md §2.3` | `layout-1600x900.json:resizeHandles[0]` | `(0, 542.16, 396, 16)` | auto | Unit-tested · Integration-tested |
| Preview ↔ Keyframe Seam Handle | `ALL_ABOUT_FRONTEND.md §2.3` | `layout-1600x900.json:resizeHandles[2]` | `(1008.23, 56, 8, 496.8)` | auto | Unit-tested · Integration-tested |
| Center-Top ↔ Timeline Seam Handle| `ALL_ABOUT_FRONTEND.md §2.3` | `layout-1600x900.json:resizeHandles[3]` | `(404, 552.8, 871.2, 16)` | auto | Unit-tested · Integration-tested |

---

## 2. Edit Workspace Panels (Phase 2)

| Panel | Doc Reference | Image / Measurement | Expected Rect (1600×900) | Z-Index | Status |
|---|---|---|---|---|---|
| Source Monitor | `ALL_ABOUT_FRONTEND.md §5.3` | `03-source-monitor.png` | `(0, 56, 396, 486.16)` | auto | Unit-tested · Integration-tested |
| Project / Media Panel | `ALL_ABOUT_FRONTEND.md §5.4` | `04-project-panel.png` | `(0, 558.16, 396, 337.84)` | auto | Unit-tested · Integration-tested |
| Program Monitor / Preview | `ALL_ABOUT_FRONTEND.md §5.6` | `06-program-monitor-preview.png` | `(404, 56, 604.23, 496.8)` | auto (label 20) | Unit-tested · Integration-tested |
| Keyframe Panel | `ALL_ABOUT_FRONTEND.md §5.7` | `07-keyframe-panel.png` | `(1016.23, 56, 258.97, 496.8)` | auto | Unit-tested · Integration-tested |
| Timeline (Container) | `ALL_ABOUT_FRONTEND.md §5.8` | `08-timeline.png` | `(404, 568.8, 871.2, 331.2)` | auto | Unit-tested · Integration-tested |
| - Media Toolbar | `ALL_ABOUT_FRONTEND.md §5.8.1` | `09-media-toolbar.png` | `(404, 568.8, 871.2, 49)` | auto | Unit-tested · Integration-tested |
| - Editing Tool Rail | `ALL_ABOUT_FRONTEND.md §5.8.2` | `10-editing-toolbar.png` | `(404, 617.8, 44, 282.2)` | auto | Unit-tested · Integration-tested |
| - Timeline Scroller & Tracks | `ALL_ABOUT_FRONTEND.md §5.8.3` | `layout-1600x900.json:timelineRoot` | `(588, 723.8, 686.2, 176.2)` | auto (playhead 30/50)| Unit-tested · Integration-tested |
| Effect Controls (Right Sidebar) | `ALL_ABOUT_FRONTEND.md §5.9` | `11-effect-controls.png` | `(1283.2, 56, 316.8, 844)` | auto | Unit-tested · Integration-tested |

---

## 3. Chrome, Floating Windows & Overlays (Phase 3)

| Component | Doc Reference | Image / Measurement | Expected Rect | Z-Index | Status |
|---|---|---|---|---|---|
| Navbar 9 Menus Dropdowns | `UX_AND_INTERACTIONS.md §3` | `menu-*.json`, `13-window-menu.png` | `min-w-[260px]`, rows 28px | 10000 | Unit-tested · Integration-tested |
| Navbar Workspace Pills | `UX_AND_INTERACTIONS.md §2.1` | `layout-1600x900.json:navbar` | 4 pills (Edit, Agenting, Color, Audio) | 200 | Unit-tested · Integration-tested |
| Export Popover | `ALL_ABOUT_FRONTEND.md §7.4` | `20-export-popover.png` | `(1340, 44, 240, 152)` | 250 / 251 | Integration-tested |
| Menu Rails / Side Drawer | `16_PANEL_DRAWER_RESEARCH.md` | `panels/04-project-panel.png` | `w=288px` drawer | 40 | Unit-tested · Integration-tested |
| Video Scopes Floating Window | `ALL_ABOUT_FRONTEND.md §6.2` | `12-video-scopes-window.png` | `(80, 80, 600, 500)` | 100 | Unit-tested · Integration-tested |
| Keyframe Editor Strip | `ALL_ABOUT_FRONTEND.md §6.1` | `15-keyframe-editor-strip.png` | `(404, 760.9, 871.2, 139.1)` | auto | Unit-tested · Integration-tested |
| Timeline Clip Context Menu | `ALL_ABOUT_FRONTEND.md §7.6` | `16-timeline-context-menu.png` | `min-w-[220px]`, rows 28px | 10001 | Integration-tested |
| Double-Click Expansion Scrim | `UX_AND_INTERACTIONS.md §1` | `17-timeline-expanded.png` | `inset-0 bg-black/40` | 9998 | Unit-tested · Integration-tested |
| Expanded Timeline Panel | `UX_AND_INTERACTIONS.md §1` | `17-timeline-expanded.png` | `(80, 100, 1440, 700)` | 9999 | Unit-tested · Integration-tested |
| Keyboard Shortcuts Modal | `ALL_ABOUT_FRONTEND.md §7.2` | `18-keyboard-shortcuts-dialog.png` | `(590, 297.5, 420, 305)` | 10060 | Integration-tested |
| Auto Caption Modal | `CAPTIONS_RECORDING_AND_DIALOGS.md §1` | `28-modal-auto-caption.png` | `(410, 210, 780, 480)` | 10060 | Integration-tested |
| Add Track Modal | `CAPTIONS_RECORDING_AND_DIALOGS.md §5` | `22-modal-add-track.png` | `(560, 260, 480, 380)` | 10060 | Integration-tested |
| Marker Editor Dialog | `CAPTIONS_RECORDING_AND_DIALOGS.md §6` | `23-marker-editor.png` | `(600, 300, 400, 300)` | 10060 | Integration-tested |
| Find Clips Dialog | `CAPTIONS_RECORDING_AND_DIALOGS.md §7` | `29-dialog-find-clips.png` | `(575, 275, 450, 350)` | 10060 | Integration-tested |
| Volume Slider Portal | `ALL_ABOUT_FRONTEND.md §7.5` | `dropdown-volume.png` | `w=28px, track 3×96px` | 10010 | Integration-tested |

---

## 4. Effects, Captions & Recording (Phase 4)

| Feature | Doc Reference | Description / Scope | Status |
|---|---|---|---|
| Video Effects Registry | `EFFECTS_CATALOG.md §2.1` | 122 video effects in 21 categories (105 [Rust], 17 disabled) | Integration-tested |
| Audio Effects Registry | `EFFECTS_CATALOG.md §2.2` | 45 audio definitions in 8 categories (32 in browser, 25 [Rust]) | Integration-tested |
| Transitions Registry | `EFFECTS_CATALOG.md §2.3` | 112 transitions in 10 groups (Dissolve, Wipe, Slide, etc.) | Integration-tested |
| Text Animations | `EFFECTS_CATALOG.md §2.4` | 12 text animation presets (Slide, Pop, Zoom, Typewriter, Spin...) | Integration-tested |
| Custom Effect Panels | `EFFECTS_CATALOG.md §3` | 10 custom panels (Lumetri 58 controls, ASC CDL, Color Balance, Tint, Extract, 5 Blurs) | Integration-tested |
| Applied Effects Stack | `EFFECTS_CATALOG.md §1` | Bypass, reorder, reset, remove, per-row FX, masks, keyframes | Integration-tested |
| Subtitle Tab (Edit / Anim / Presets) | `CAPTIONS_RECORDING_AND_DIALOGS.md §2` | Transform, layout, format, colors, background, spacing, effects | Integration-tested |
| Text Properties Tab | `CAPTIONS_RECORDING_AND_DIALOGS.md §3` | Text styling, alignment, font options, fills, strokes, shadows | Integration-tested |
| Screen Recording Rail | `CAPTIONS_RECORDING_AND_DIALOGS.md §4` | Scene, motion, cursor, annotations switches/sliders | Integration-tested |

---

## 5. Workspaces (Phase 5)

| Workspace | Doc Reference | Image Reference | Key Elements | Status |
|---|---|---|---|---|
| Edit (Default) | `ALL_ABOUT_FRONTEND.md §5` | `edit-workspace-1600x900-golden.png` | Source, Project, Program, Keyframe, Timeline, Effect Controls | Unit-tested · Integration-tested |
| Color | `ALL_ABOUT_FRONTEND.md §10.1` | `workspace-color.png` | LUTs/Gallery, Central Viewer, Scopes column, Color Wheels/Curves dock | Integration-tested |
| Audio | `ALL_ABOUT_FRONTEND.md §10.2` | `workspace-audio.png` | Channel Console, EQ rack, Compressor rack, Mixer strip, Audio scopes | Integration-tested |
| Agenting | `ALL_ABOUT_FRONTEND.md §10.3` | `workspace-agenting.png` | Agent X column (left), 9:16 Preview (center), Effect Controls, Timeline | Integration-tested |

---

## 6. Interaction Semantics, State & Polish (Phase 6)

| State / Feature | Doc Reference | Description | Status |
|---|---|---|---|
| Panel Visibility (9 flags) | `ALL_ABOUT_FRONTEND.md §3` | 6 true by default, 3 false. Synchronized with Window menu & shell | Unit-tested · Integration-tested |
| Monotonic Undo/Redo Batching | `UX_AND_INTERACTIONS.md §2.2` | One drag gesture = one batch entry (`beginBatch`/`endBatch`) | Unit-tested · Integration-tested |
| Numeric Drag Dead-Zone | `UX_AND_INTERACTIONS.md §2.2` | 3px dead zone, Shift ×0.1, Alt ×10, step snapping | Integration-tested |
| Fail-Closed Hardware Occlusion | `DECISIONS_GPUI_PORT.md §8` | Win32 `WS_POPUP` hidden when overlays/scrim/menus active | Unit-tested · Integration-tested |
| Timeline Transport & Scrubber | `ALL_ABOUT_FRONTEND.md §5.8.3` | Play/Pause, frame stepping, In/Out range, timecode `HH:MM:SS:FF` | Unit-tested · Integration-tested |
