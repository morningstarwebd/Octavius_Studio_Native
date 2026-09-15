# Native parity log — evidence only (never ships)

## Cycle 01 — N1 shell extraction (2026-09-15)
- Audited line-by-line: editor.tsx (1551), panel-visibility-context (232),
  navbar (479), editing/media/timeline toolbars, editor-notice, drag-overlay,
  genie-animation (hide 420/show 380), panel-expand-animation (flight 420,
  reveal 260, timeline 135/245/135), engine-core interfaces (2710).
- CORRECTION: N0 seed used wrong model (track_id/kind/start_ms). True TS
  model is trackId/type/display{from,to}/trim{from,to}/linkGroupId/top-level
  transitions/sequences/clipIds. Rewrote octavius-core TS-exact; JSON keys
  camelCase-verified in tests.
- DIVERGENCE (plan §4 binding, logged): history 120 steps native vs TS
  MAX_HISTORY=10. Selection/playhead non-undoable matches TS exactly.
- Native: ui/{main,navbar,toolbars,notices,menubar,timeline,primitives,theme}.slint
  + app_state (9 panels/ANIMATED/motion budgets/sizes) + toolbars (8 engine
  tools, 9 local timeline tools, volume 0–200) + UiState full transcription.
- Tests: 25/25 green (7 app incl. visibility matrix/motion budgets/volume,
  16 core incl. wire tags/link-group/split-guard/undoable, media, playback).
- Binary boots: 9 panels + project + history(120) + registry + playback.
- Remaining N1: import-tree walkthrough doc, Slint backend-winit wiring,
  screenshot parity.
