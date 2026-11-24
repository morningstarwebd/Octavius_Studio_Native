# 7. Phased migration roadmap

Each phase closes against its own gate. **[P]** = proposed, not started.

## Phase 1 — GPUI foundation

- Pin `gpui = "=0.2.2"` in a new standalone workspace `apps/native-gpui`.
- Implement `Application::new().run(...)` + one 1600×900 window with verified
  `open_window` / `WindowOptions` API.
- Create `design_tokens.rs` from the live `globals.css` values (single owner).
- Implement `AppShell` skeleton: navbar 48px, four workspace placeholder
  containers, panel visibility defaults, actions/keybindings for workspace
  switch and undo/redo.
- Verify: `cargo check` green; a captured 1600×900 window shows the dark
  background and shell geometry matching `verify/n1-react-golden.png`.
- **Gate**: compile + token/geometry unit tests + first screenshot captured with
  the OS harness. No engine integration yet.

## Phase 2 — Program Monitor

- Port `scene.tsx`, `preview-transport.tsx`, `monitor-grid.tsx`.
- **[U] R1 gate**: resolve GPUI window HWND access; implement `video_surface`
  child HWND + `SurfacePresenter` integration with sticky fail-closed fallback.
- Transport commands, timecode, fit/fill/native, zoom/pan, safe margins.
- **Gate**: video presents without CPU readback; play/step/scrub functional
  parity; screenshot parity for the monitor panel at defined states.

## Phase 3 — Timeline

- Port ruler (28px), track headers (140px), clips, waveform, overlays.
- Port canonical time math into Rust (from `engine/time-scale.ts`,
  `lib/timeline-math.ts`) — extend shared code, never fork.
- Port playhead (3px threshold, throttled seek, release commit), drag session
  (local candidate + one native batch + Escape restore), trim/slip/slide,
  snapping, zoom/scroll.
- **Gate**: 200-clip project remains responsive; no full rebuild per playhead
  tick; functional tests for drag/trim/snapping; screenshot parity.

## Phase 4 — Media pool and inspector

- Port project panel (grid/list, search, context menu, pointer media drag).
- Port effect controls preserving `PropertyRow` semantics (`kfEpsilon`,
  `beginEffectDrag/tick/endEffectDrag`, auto-keyframe).
- Port transform/keyframe inspectors (`LEFT_COL_PX=176`).
- **Gate**: effect/keyframe behaviour tests pass; native drag-and-drop works;
  screenshot parity for right sidebar states.

## Phase 5 — Color and audio workspaces

- Port color workspace: gallery, viewer, 6-up scopes, basic correction, spline
  dock. Do not invent behaviour for the six stub tool cards.
- Port audio workspace: mixer strips, faders, pan, EQ, dynamics, meters,
  spectrum — all parameter updates through the existing audio session.
- **Gate**: DSP unchanged (diff of engine crates is empty); scope/meter data
  parity; workspace screenshot parity.

## Phase 6 — Native application cutover

- Native menus, dialogs, file pickers, project lifecycle/persistence, IME.
- Flip workspaces to GPUI by default only after each parity gate passes.
- Remove Tauri/Next.js/webview runtime dependencies **last**, with proof of
  zero importers and a fresh-process E2E run.
- **Gate**: full suite green, golden parity green, no web technology in the
  runtime path, independent audit completed.

## Additional directive (2026-11-23) — working UI, not just chrome

The user added an extra instruction to the plan: **do not stop at static panels.**
Every panel, drawer and sub-panel must come with its real behaviour so the
editor visibly works as it is ported. Concretely, on top of the phase gates above:

- **Drawers / folding sub-panels**: collapsible sections with chevron indicators
  (React `StudioSection` / `SectionShell` semantics) — DISSOLVE, the four FILM
  IMPACT groups, Effect Controls properties, Keyframes `TIMELINE`, Curve
  `Presets`, track-group collapse. Bodies conditionally render; state survives
  expansion.
- **Panel expansion (sprawl)**: double-click a panel to fill the workspace with
  a scrim + close X; Escape / X / scrim click restores (React `onDoubleClick`
  fullscreen flow).
- **Panel show/hide**: Window-menu checkboxes backed by one shared
  `PanelVisibility` entity; toggle Source / Media / Preview / Transitions /
  Timeline / Effect Controls; remaining panels reflow (React
  `panel-visibility-context`).
- **Button workability**: every visible control dispatches a real typed
  `EditorCommand` through the bridge or flips local UI state that is reflected
  next frame — transport, timeline toolbar, tool rail, tabs, Apply-at,
  transition rows, source mark in/out, volume, zoom, undo/redo.
- **Resizable handles**: drag-to-resize splitters for the outer / left / centre
  / top groups (React `react-resizable-panels`, 8px strips).
- **Floating tools**: Video Scopes draggable/resizable window and the Keyframe
  Editor slide-out strip, each with a close affordance.
- **Pixel-perfect parity**: converge the captured GPUI window toward
  `verify/n1-react-golden.png` — exact panel geometry, font sizes, colours,
  iconography and chrome states. Re-capture after each behavioural batch and
  diff against the golden; do not claim parity without a capture.

This directive is **additive**: it does not remove any earlier gate. Each item
is recorded with the eight-state label and is only "done" when it has a wired
behaviour + a verification capture, not merely markup.

## Phase ordering rule

No phase begins until the previous phase's gate has **recorded output**, not a
claim. Deferred items are recorded in `09_...` with the eight-state label.

## Current status

| Phase | Status |
|---|---|
| Analysis / deliverables | Implemented (documents only) |
| Phase 1 | Implemented + unit-tested (6/6) + native window captured; full visual parity deferred — see `11_PHASE1_REPORT.md` |
| Phase 2 | In progress: bridge, transport, native child surface, Fit/Native placement math (22/22 tests); **no frames presented, Fill deferred** — see `12_` and `13_` |
| Phase 3 | Groundwork: engine-backed timeline ruler/tracks/playhead + static visual parity of all panels captured; drag/trim/snap/waveform not implemented — see `13_` and `14_` |
| Phases 4–6 | Not implemented |
| React/Tauri runtime | Implemented, integration-tested, untouched |
| Rune removal | Not applicable — no Rune dependency exists **[V]** |
