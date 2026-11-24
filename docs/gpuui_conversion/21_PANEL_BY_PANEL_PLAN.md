# 21 — Panel-by-panel implementation plan

Execution strategy: **one panel at a time, driven by its JSON spec**. For each panel:
read its research file + spec → implement in GPUI → add/extend unit tests → capture →
check every `acceptance` entry → update the spec's `status` → only then move on.
Nothing is placed by eye; every pixel comes from `17_REACT_LAYOUT_GROUND_TRUTH.md`
or `research/*.md` and is encoded in `schema/panels/<id>.json`.

**Do not commit any of this work** (standing directive).

---

## A. Work-card template (copy for each panel)

```
Panel: <id>                 Spec: schema/panels/<id>.json
Research: research/<NN>_*.md   React source: <paths>
Current GPUI files: <paths>
Status before: <...>         Status after: <...>

[ ] Re-read spec tree; list every element id and its geometry/state/action
[ ] Implement element tree in GPUI with exact px values (no guessed spacing)
[ ] Wire every `actions` entry to a real EditorCommand or visibility change
[ ] Apply `state` defaults (tabs, default_open, checked, selected_index)
[ ] Apply `animations` that are ui_chrome=true (duration/easing from research/06)
[ ] Add unit tests: strings, order, geometry constants, default states
[ ] Capture with verify/capture-native.ps1 (kill process, isolate env vars)
[ ] Verify every `acceptance` entry against the capture / state
[ ] Update spec status; append evidence to 22 or a per-panel progress note
```

## B. Master execution order

| # | Panel / unit | Phase | Spec | GPUI file(s) | Status |
|---|---|---|---|---|---|
| 1 | Navbar + Window menu | 1 | `navbar.json`, `window_menu.json` | `ui/navbar.rs`, `ui/panel_visibility.rs` | partial |
| 2 | Program Monitor surface | 1 | `program_monitor.json` | `shell.rs`, `video_surface.rs` | partial |
| 3 | Source Monitor | 2 | `source_monitor.json` | `ui/panels.rs` | partial |
| 4 | Project / Media panel | 2 | `media_project.json` | `ui/panels.rs` | partial |
| 5 | Media toolbar | 3 | `media_toolbar.json` | `shell.rs` | partial |
| 6 | Editing toolbar (tool rail) | 3 | `editing_toolbar.json` | `timeline_view.rs` | partial |
| 7 | Timeline header + quick bar | 3 | `timeline.json` | `timeline_view.rs` | partial |
| 8 | Timeline ruler + playhead | 3 | `timeline.json` | `timeline_view.rs` | partial |
| 9 | Timeline clips + waveforms | 3 | `timeline.json` | `timeline_view.rs` (new `clip_lane.rs` if needed) | not implemented |
| 10 | Timeline scroll sync + drag/trim/snap | 3 | `timeline.json` | `timeline_view.rs`, `bridge.rs` | not implemented |
| 11 | Effect Controls | 4 | `effect_controls.json` | `ui/panels.rs` | partial |
| 12 | Text tab | 4 | `text.json` | `ui/panels.rs` (new `ui/text_panel.rs`) | not implemented |
| 13 | Subtitle tab | 4 | `subtitle.json` | `ui/panels.rs` (new `ui/subtitle_panel.rs`) | not implemented |
| 14 | Keyframe Panel | 4 | `keyframe_panel.json` | `ui/panels.rs` | partial |
| 15 | Keyframe Editor strip | 5 | `keyframe_strip.json` | `shell.rs` | partial |
| 16 | Video Scopes | 5 | `video_scopes.json` | `shell.rs` | partial |
| 17 | Agent X dock | 5 | `agent_x.json` | `shell.rs`, `ui/navbar.rs` | partial |
| 18 | Menu rails + 9 side panels | 6 | `menu_rails.json` | `ui/menu_rails.rs` (new) | not implemented |
| 19 | Color workspace | 7 | `color_workspace.json` | `ui/color_workspace.rs` (new) | not implemented |
| 20 | Audio workspace | 7 | `audio_workspace.json` | `ui/audio_workspace.rs` (new) | not implemented |
| 21 | Agenting workspace | 7 | `agenting_workspace.json` | `ui/agenting_workspace.rs` (new) | not implemented |
| 22 | Chrome animation pass (genie/FLIP/expansion) | 8 | `19_FRONTEND_MIND_MAP.md` §3 | `shell.rs`, `ui/*` | partial |
| 23 | Real backend command wiring | 8 | `research/09_BACKEND.md` | `bridge.rs` | partial |

## C. Phase detail

### Phase 1 — Shell frame
- **Navbar + Window menu**: exact 48px grid `320|1fr|320`, four workspace pills, Export
  (never Download), Agent X toggle, 260px menu with right-aligned purple checkmark and
  exact item order. Verify with `OCTAVIUS_GPUI_VERIFY=menu` capture. Spec acceptance
  covers strings/order; `ui/panel_visibility.rs` must own all 9 flags.
- **Program Monitor**: label at (12,8) 11px; owned `WS_POPUP` surface placed from
  `ClientToScreen(parent_hwnd)`; Fill stays fail-closed. Verify with the
  `OCTAVIUS_GPUI_VIDEO_SURFACE=1` + `OCTAVIUS_GPUI_TEST_FRAME=1` chain.

### Phase 2 — Left sidebar
- **Source Monitor**: header 24px, media min-h 120, `--:--:--:--` timecodes, 24px
  scrubber, `Frame -- / --`, 28px transport buttons. No fake "00:00:00:00".
- **Project panel**: Media/Effects tabs, `Search assets…`, Import/Record, exact empty
  strings, Create New menu with Folder / Adjustment Layer / Color Matte.

### Phase 3 — Timeline (largest panel)
Order within the panel: toolbars → header + quick bar → ruler + playhead → lanes/clips
→ scroll sync → interaction. Work from `research/10_TIMELINE.md` and `timeline.json`:
- 50px header (Clear, Delete, Split, Duplicate, Generate Captions; transport with
  min-w 82px timecode `HH:MM:SS:FF`; zoom slider w-14 + Fit).
- 24px quick bar: Magnet then Bookmark only.
- 28px ruler: interval ladder, labels ≥72px, minor ≥7px, exact colors.
- Playhead: 14px root, 1px line, 12×10 head, translateX(-6px).
- Clips: 36px lanes, 4px separators, per-group colors, fades, trim handles.
- Waveform/spectrogram drawing, then single scroller + scrollLeft sync + zoom anchor.
- Defer drag/trim/snap until lanes are pixel-correct; then wire `bridge.rs`.

### Phase 4 — Right sidebar
- **Effect Controls**: 36px tab bar with 4 tabs, exact section order and default
  open/closed, PropertyRow 72/2/52/24/8 geometry, applied-effect card controls.
- **Text**: 8 sections, exact empty state, Edit/Format/Layout open, Spacing/Styling
  closed; textarea 84→180px; all min/max/step from `text.json`; wire UPDATE_CLIP.
- **Subtitle**: 3 tabs, 8 edit sections, word-level selection, 84/180px textarea,
  mini-preview; do not confuse DOM preview with native render (boxOpacity trap).
- **Keyframe Panel**: tabs Transitions/Keyframes/Curve, 48px edit header, placement
  Start/Center/End, Duration 76px, Easing options, Reverse, Advanced collapsed.

### Phase 5 — Floating / docked tools
- **Keyframe strip**: 210px default (150..320), 176px gutter, 30/22/26px rows,
  Diamond toggle in media toolbar, X close.
- **Video Scopes**: shell-root overlay at (80,80) 600×500, 2×2 grid, 6px gaps,
  Histogram off; then add real scope rendering from `research/05_SCOPES.md`.
- **Agent X**: 280px dock, header 36px, default empty prompt.

### Phase 6 — Menu rails
Nine side panels from the vertical rail; keep SFX/VoiceOver/ControlAllItems as
documented stubs. Search placeholders come from `research/08_MENUS_TOOLBARS.md`.

### Phase 7 — Other workspaces
Full-screen replacement (not overlay) for Color, Audio, Agenting. Each is a large
panel cluster; use its spec tree as the checklist and reuse primitives from §4 of
the mind map. Audio graphs come from `research/04_AUDIO_GRAPHS.md`, color scopes
from `research/05_SCOPES.md`.

### Phase 8 — Motion and backend
- Chrome motion: expansion flight 420ms, genie 420/380ms, scrim 480ms, FLIP.
  Only `ui_chrome=true` animations belong in GPUI; video-content keyframes are data.
- Backend: walk the `EditorCommand` table in `research/09_BACKEND.md`, wire each
  UI action through `bridge.rs`, verify revision/decline/persistence behaviour.
- Native video: resolve the in-process render worker / desktop sink needed to feed
  `SurfacePresenter::present` from a real frame (currently only the debug frame works).

## D. Verification protocol (every panel)

1. `cargo test --manifest-path apps/native-gpui/Cargo.toml` — all tests green.
2. `cargo build --manifest-path apps/native-gpui/Cargo.toml` — exit 0.
3. Capture: kill `octavius-gpui`, set `OCTAVIUS_GPUI_VERIFY` **per run**, run
   `verify/capture-native.ps1 -Exe ... -Width 1600 -Height 900 -Out verify/<panel>.png`,
   kill process, unset env var. Never capture two states in one loop (env leakage).
4. Compare the capture against the spec's `acceptance` entries one by one.
5. Record evidence and set the spec `status`. Never claim pixel parity from
   compilation alone.

## E. Definition of done for the whole port

Every one of the 23 rows above is `implemented`, its spec validates, its acceptance
entries pass on a fresh capture, the unit suite is green, and the four workspaces
switch without leaving Edit chrome behind. Until then the status is honestly
`partial` / `not implemented` as recorded in the specs and mind map.
