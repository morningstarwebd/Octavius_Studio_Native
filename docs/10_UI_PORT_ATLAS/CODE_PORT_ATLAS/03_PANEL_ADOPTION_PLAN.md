# Panel adoption plan — logic, not chrome

Scope: core editor only. VCS, power-word detection, connectors, real preview frames, export
runner, screen capture, real media import/waveforms/silence analysis are **Deferred** by user
scope; their UI entry points are preserved as stubs.

One panel at a time. A panel closes only when its `06_PARITY_LEDGER.md` row has all five stage
artifacts and the independent audit has run.

| ID | Panel | Primary React source | GPUI target | Command surface | Status |
|---|---|---|---|---|---|
| P01 | Media / Project bin (list, grid, search, folders, Create New, add-to-timeline) | `apps/editor-ui/src/features/editor/panels/project-panel.tsx`, `src/store/upload-store.ts` | `ui/media_panel.rs`, `ui/panels.rs` | `AddClip`, `AddUpload`, `AddFolder`, `RenameFolder`, `RemoveFolder`, `MoveFileToFolder`, `RemoveUpload`, `SetUploadModal` | IN PROGRESS — CHECK + DATASET done |
| P02 | Timeline core (selection, seek, play/pause, marks, tools, split/delete/clone with real IDs) | `features/editor/timeline/**`, `editing-toolbar.tsx` | `timeline_view.rs`, `transport.rs` | `SetSelection`, `SetPlayhead`, `SetPlaying`, `SetMarkIn/Out`, `SetTool`, `SplitClip`, `DeleteClip`, `CloneClip`, `MoveClip`, `TrimClipEdge` | TODO |
| P03 | Effect Controls (real property dispatch) | `panels/effect-controls-panel.tsx`, `panels/effect-controls/**`, `panels/components/**` | `ui/panels.rs`, `ui/effect_controls.rs`, `ui/effect_controls_model.rs`, `ui/effect_controls_patch.rs`, `ui/effect_controls_rows.rs` | `UpdateClip` (transform/details), `RemoveEffect`, `ToggleEffect` (ApplyEffect/UpdateEffect/Keyframe* Deferred) | DONE — five stages complete |
| P04 | Text tab | `panels/text-properties-panel.tsx`, `panels/components/text-*.tsx` | `ui/text_tab.rs`, `ui/text_tab_model.rs`, `ui/text_patch.rs`, `ui/text_tab_editable.rs` | `UpdateClip` (details) — font size, 11 presets, format, 3 effect toggles | DONE — five stages complete |
| P05 | Subtitle tab | `panels/subtitle-panel.tsx`, `subtitle-edit-panel.tsx`, preset/animation galleries | `ui/subtitle_tab.rs`, `ui/subtitle_catalog.rs`, `ui/subtitle_patch.rs`, `ui/subtitle_editable.rs` | `UpdateClip` (details) — mode, animations, presets, format, effect toggles | DONE — five stages complete |
| P06 | Transitions panel + timeline chips | `panels/transition-panel.tsx`, `panels/adopted-transition-panel.tsx`, `timeline/**` | `ui/transitions_panel.rs`, `ui/transition_patch.rs`, `ui/transition_catalog.rs`, `ui/transition_apply.rs`, `ui/timeline_transitions.rs` | `ApplyTransition` (caller-owned id), `UpdateTransition`, `RemoveTransition`, `SetSelection` | DONE — five stages complete |
| P07 | Source monitor + insert-to-timeline | `panels/source-control-panel.tsx`, `drag/**` | `ui/source_monitor_model.rs`, `ui/source_monitor.rs`, `ui/panels.rs` | `SetMarkIn/Out`, `SetPlayhead`, `SetPlaying`, `SetProjectMasterVolume`, `drop_media` → `commit_external_drop` | DONE — five stages complete |
| P08 | Program monitor transport | `scene/preview-transport.tsx`, `scene/use-zoom.ts` | `ui/program_transport_model.rs`, `transport.rs` | `SetPlayhead`, `SetPlaying`, `set_volume` (clip 0–200), `SetZoom` | DONE — five stages complete |
| P09 | Navbar + menu actions + shortcuts | `navbar.tsx`, `menu-bar.tsx`, `layout/keyboard-shortcuts-dialog.tsx`, `hooks/use-shortcuts.ts` | `ui/shortcut_model.rs`, `shell.rs`, `ui/navbar.rs` | Undo/Redo/SetPlaying/SplitClip from 8 typed combos; menu portal dropdowns Deferred | PARTIAL — shortcuts adopted; dropdown bodies Deferred |
| P10 | Context menus (clip/track/label) — close the known R24/R26 icon gap | `timeline/clip-context-menu.tsx`, `timeline/context-menu.tsx` | `ui/context_menus.rs`, `shell.rs` | menu commands | TODO |
| P11 | Keyframes + curves + strip | `panels/keyframe-*.tsx`, `curves/**` | `ui/keyframes_actions.rs`, `ui/keyframes_panel.rs`, `panels.rs` | `KeyframeAdd/Remove`, `SetKeyframeTrack(s)`, `SetPlayhead` | DONE — five stages complete |
| P12 | Video scopes | `panels/video-scopes-panel/**`, `panels/video-scopes/**` | `ui/scopes_model.rs`, `shell.rs` overlay | chrome typed; read-only frame analysis Deferred | DONE — five stages complete |
| P13 | Screen recording UI | `recordly/ui/**` | `ui/recording_tab.rs`, `ui/recording_tab_model.rs` | local tool selection; recorder commands Deferred | DONE — five stages complete |
| P14 | Color / Audio / Agenting workspaces | `panels/color-workspace/**`, `panels/audio-workspace/**`, agenting | `ui/workspace_model.rs`, `navbar.rs`, `shell.rs` bodies | `SET_LAYOUT {workspace}`; grading bodies Deferred | DONE — five stages complete |
| P15 | Chrome motion pass (FLIP / expansion / genie) | `panels/panel-animation-layer.tsx`, `layout/use-panel-fullscreen-animation.ts`, `panels/genie-animation.ts` | `ui/expansion_model.rs`, `shell.rs` | view state only; documented approximations | DONE — five stages complete |
| P16 | End-to-end wiring audit + sign-off | all of the above | all | verify production call paths | AUDIT COMPLETE — not sign-off ready; 7 gates open |

## Ordering rationale

P01 is first because its dataset is captured and its command surface is self-contained; it proves
the full five-stage loop before larger panels are attempted. P02 follows because timeline is the
editor's centre and most other panels consume its selection/playhead state.

## Standing constraints

- GPUI 0.2.2 has no `backdrop-blur`, `clip-path`, or FLIP primitive — document approximations,
  do not claim exactness.
- Preserve documented quirks: 16 px seams, off-viewport Rotoscope `(396,924,1180,820)`, ~50
  disabled menu stubs, `details.src` non-blob, `mediaAssets` as array, `text://`/`caption://`.
- Files stay ≤320 lines; extract typed modules rather than growing render files.
- The implementing session is not the auditing session; write an independent audit per panel.
