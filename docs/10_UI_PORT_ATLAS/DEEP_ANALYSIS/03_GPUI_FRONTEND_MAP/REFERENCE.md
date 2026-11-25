# GPUI frontend — "how the native side actually works"

Grounded in the exhaustive per-file log `../01_READ_LOGS/reader_gpui.jsonl` (50/50 files, 49 full +
Cargo.lock header). Machine maps: `component-inventory.json`, `dispatch-sites.json`,
`stub-inventory.json`, `verify-state-map.json`.

## 1. Architecture in one paragraph

`main.rs` sets DPI awareness, opens a 1600×900 window at (80,40), and constructs a single `AppShell`.
`AppShell` owns one `EngineBridge` (an `Arc<Mutex<Store>>` handle) plus independent entities for
navbar, transport, timeline, five panels, menu rails and an optional Win32 video surface. **The
engine Store is the only writer of project state** — `EngineBridge::dispatch` locks it briefly,
calls `store.dispatch`, captures `revision`/`last_changed`, then releases the lock before any
render. Every panel reads snapshots through `project_snapshot()` and holds only local UI state
(tab index, search string, drawer flags, selected ids). Presentation never mutates the project
directly.

## 2. Render tree and overlay order

`AppShell::render` lays out a three-column shell from `geometry::OUTER_SPLIT = [25,55,20]` with five
draggable dividers (`PANEL_GAP = 8`, `PANEL_GAP_VERTICAL = 16` — the 16 px seam quirk is preserved).
Double-click a panel toggles `expanded`, producing a floating overlay with a scrim. Overlays are
painted in tree order (z by traversal, not CSS): menu-rails drawer → scopes (600×500 at 80,80) →
expanded panel → window dropdown → export popover → clip/track context menus → shortcuts dialog.
`update_video_surface_visibility` hides the native child HWND whenever an overlay occludes the
Program Monitor or the panel is expanded/fullscreen (fail-closed).

## 3. Input → command chains that are real

| Input | Handler | Command | Engine effect |
|---|---|---|---|
| Clip click | `timeline_view::Render` | `SetSelection{clipIds:[id]}` | `ui.selection` |
| Ruler click | `seek` | `SetPlayhead{timeMs}` | clamped playhead |
| Tool button | `tool_button` | `SetTool{tool}` | `ui.active_tool` |
| Delete/Split/Clone quick bar | `bar_button_action` → `timeline_edit_model::edit_command` | `DeleteClip`/`SplitClip`/`CloneClip` with real selection | reducer split/delete/clone, keyframe cascade |
| Media row double-click / `+` | `panels::add_asset_to_timeline` | `bridge.drop_media(DropIntent)` → `commit_external_drop` | one batch, lane creation, selection, playhead |
| Create New items | `panels::create_asset` | `AddFolder` / `AddUpload` | upload prepends, folder appends |
| Navbar undo/redo | `history_button` | `Undo` / `Redo` | store history |
| Source transport | `panels::source` | `SetMarkIn/Out`, `SetPlayhead ±1 frame`, `SetPlaying`, volume 0 | transport state |
| Volume/zoom | `transport` | `SetProjectMasterVolume`, `SetZoom` | clamped in reducer |

Declined commands are now surfaced: `drop_media` returns `DropOutcome`, and `panels.rs` stores
`outcome.error` in `media_error`, rendered in the bin with the destructive token.

## 4. What is deliberately not real (stubs — preserve, do not "fix")

- **Context menus**: 28 clip rows + 14 label swatches + 4 track rows render exactly, but every row
  only closes the menu or toggles the label submenu. P10 must add commands *and* the missing per-row
  Lucide icons.
- **Effect Controls / Text / Subtitle / Recording inspectors**: typed DTOs read real clip state, but
  no property row dispatches `UpdateClip`. Values are display-only sliders/fields.
- **Menu rails**: nine rails, nine static demo drawers, no tile clicks, no search editing.
- **Transition catalogue**: 112 rows and a click callback, but `panels.rs` dispatches
  `ApplyTransition` with `outgoingClipId: String::new()` — the reducer rejects it. Silent no-op.
- **Timeline**: trim handles hover only; snap/marker buttons inert; Generate Captions is a stub.
- **Navbar menus**: File/Edit/Clip/Sequence/Markers/Graphics & Titles/View/Help are labels.
- **Export Now**: closes the popover; no export runner (Deferred).
- **Preview**: static message unless the opt-in Win32 child HWND surface is enabled; Fill mode
  explicitly returns `Err("video surface: Fill mode requires the deferred compose pass")` rather
  than faking a stretch.
- **Workspaces/AI chat**: static mockups.

## 5. Verification harness (not product behaviour)

`OCTAVIUS_GPUI_VERIFY=<state>` (read in `main.rs`, dispatched in `shell.rs::apply_verify_state`, with
`timeline_view.rs` and `panels.rs` delegates) drives 24 named states — menus, context menus, expanded
panels, inspector tabs, scopes/keyframes/curve, and `media_assets`. Some states dispatch fixture
`UpdateClip`/`SetSelection` for `clip-video-interview-1`; these are capture fixtures, not user flows.
`OCTAVIUS_GPUI_DEMO|TEST_FRAME|FIXTURE` load a demo project; `OCTAVIUS_GPUI_VIDEO_SURFACE` opts into
the Win32 presenter; `OCTAVIUS_GPUI_TEST_FRAME` presents a 640×360 generated gradient labelled
"NOT the product video path".

## 6. Constraints to remember during implementation

- GPUI 0.2.2: no `backdrop-blur`, `clip-path`, FLIP, or text-input element. Search is a focused div
  with manual key handling — documented approximation, not a true input.
- Window client is 1539×844 for a 1600×900 request; ≤1 px geometry must come from measured rects,
  not pixel crops. Crop percentages are indicative triage only.
- `shell.rs` (2176 lines) is grandfathered and must be decomposed, never expanded. New typed modules
  are preferred (as `media_bin_model.rs` and `timeline_edit_model.rs` already demonstrate).
- Files that contain zero tests (`shell.rs`, `media_panel.rs`, `effect_controls.rs`, context menus,
  keyframes panel, menu rails, recording tab, subtitle/text tabs, transitions panel) need guards
  when their behaviour is adopted.
