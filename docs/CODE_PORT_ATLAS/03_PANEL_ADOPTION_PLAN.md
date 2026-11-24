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
| P03 | Effect Controls (real property dispatch) | `panels/effect-controls-panel.tsx`, `panels/effect-controls/**`, `panels/components/**` | `ui/panels.rs`, `ui/effect_controls.rs`, `ui/effect_controls_model.rs` | `UpdateClip` (transform/details), `ApplyEffect`, `RemoveEffect`, `UpdateEffect`, `ToggleEffect`, `Keyframe*` | TODO |
| P04 | Text tab | `panels/text-properties-panel.tsx`, `panels/components/text-*.tsx` | `ui/text_tab.rs`, `ui/text_tab_model.rs` | `UpdateClip` (details) | TODO |
| P05 | Subtitle tab | `panels/subtitle-panel.tsx`, `subtitle-edit-panel.tsx`, preset/animation galleries | `ui/subtitle_tab.rs`, `ui/subtitle_catalog.rs` | `UpdateClip` (details) | TODO |
| P06 | Transitions panel + timeline chips | `panels/transition-panel.tsx`, `panels/adopted-transition-panel.tsx`, `timeline/**` | `ui/transitions_panel.rs` | `ApplyTransition` (caller-owned id), `UpdateTransition`, `RemoveTransition` | TODO |
| P07 | Source monitor + insert-to-timeline | `panels/source-control-panel.tsx`, `drag/**` | `ui/panels.rs` Source | `SetMarkIn/Out`, `SetPlayhead`, `AddClip` | TODO |
| P08 | Program monitor transport | `scene/preview-transport.tsx`, `scene/use-zoom.ts` | `transport.rs`, `ui/panels.rs` Preview | `SetZoom`, `SetProjectMasterVolume`, transport | TODO |
| P09 | Navbar + menu actions + shortcuts | `navbar.tsx`, `menu-bar.tsx`, `layout/keyboard-shortcuts-dialog.tsx`, `hooks/use-shortcuts.ts` | `ui/navbar.rs`, `shell.rs` | all menu commands; GPUI key bindings | TODO |
| P10 | Context menus (clip/track/label) — close the known R24/R26 icon gap | `timeline/clip-context-menu.tsx`, `timeline/context-menu.tsx` | `ui/context_menus.rs`, `shell.rs` | menu commands | TODO |
| P11 | Keyframes + curves + strip | `panels/keyframe-*.tsx`, `curves/**` | `ui/keyframes_panel.rs`, `shell.rs` | `Keyframe*`, `SetKeyframeTrack(s)` | TODO |
| P12 | Video scopes | `panels/video-scopes-panel/**`, `panels/video-scopes/**` | `shell.rs`, `ui/scopes_model.rs` | read-only frame analysis (native-only data Deferred) | TODO |
| P13 | Screen recording UI | `recordly/ui/**` | `ui/recording_tab.rs` | recorder commands (runner Deferred) | TODO |
| P14 | Color / Audio / Agenting workspaces | `panels/color-workspace/**`, `panels/audio-workspace/**`, agenting | `shell.rs` workspace bodies | workspace state + grading commands | TODO |
| P15 | Chrome motion pass (FLIP / expansion / genie) | `panels/panel-animation-layer.tsx`, `layout/use-panel-fullscreen-animation.ts`, `panels/genie-animation.ts` | `shell.rs`, `ui/expansion_model.rs` | view state only; documented approximations | TODO |
| P16 | End-to-end wiring audit + sign-off | all of the above | all | verify production call paths | TODO |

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
