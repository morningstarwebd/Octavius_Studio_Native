# Exhaustive React frontend research — mind-map inputs

Goal: read every frontend file of the Octavius editor UI and record enough exact
detail to recreate it in GPUI without guessing. Each `NN_*.md` is produced by a
focused deep read of a domain. The synthesized mind map is `../19_FRONTEND_MIND_MAP.md`;
the panel-by-panel execution order is `../21_PANEL_BY_PANEL_PLAN.md`; the
machine-readable contracts are `../schema/`.

Rules for every research file:
- Source of truth is the current React/TypeScript code under `apps/editor-ui/src`.
- Record verbatim Tailwind classes with their pixel expansion, exact strings,
  icon component names, default open/closed states, sub-panels/options, handlers,
  canvas/SVG drawing math, colors, and backend command calls.
- Never infer from the stale golden screenshot.

## Reports

| File | Domain | Lines |
|---|---|---:|
| `01_TEXT.md` | Text properties panel, Edit/Format/Spacing/Layout/Styling sections | 527 |
| `02_SUBTITLES.md` | Subtitle + caption panels, word effects, mini-preview | 854 |
| `03_EFFECT_CONTROLS.md` | Effect Controls sections, PropertyRow, applied effects, drawers | 955 |
| `04_AUDIO_GRAPHS.md` | Audio effect graph, EQ curves, scopes, canvas math | 382 |
| `05_SCOPES.md` | Video Scopes + Color workspace scopes | 696 |
| `06_ANIMATIONS.md` | Genie, FLIP, expansion, 68 video presets, durations/easings | 711 |
| `07_CONTROLS.md` | Sliders, rotary knobs, numeric scrub, keyframe control | 856 |
| `08_MENUS_TOOLBARS.md` | Navbar, 9 menu headers, 9 side panels, 3 toolbars | 791 |
| `09_BACKEND.md` | EditorCommand union, IPC channels, revisions, authority, preview | 467 |
| `10_TIMELINE.md` | Timeline header/ruler/playhead/clips/waveforms/scroll | 1071 |

Total: ~7,310 lines / ~575 KB of source-grounded detail. All files were read in full,
plus delegated dependencies where a component was a thin façade.
