# Checkpoint — cycle-12 N4 closure (remaining functionality)

Foundation: cycle-10 bridge + cycle-11 first slice (unchanged, un-reopened).

## TTR
`tr.cmd --check` via bun on `engine/track-select.ts`,
`timeline/controls/controls.ts`, `timeline/controls/draw.ts`: all fail
structurally (`ExportNamedDeclaration` / cross-module import rule, one file
also hits the `export VariableDeclaration` form). Minimal semantic ports;
no JSX translated.

## Behavior corrections vs first slice (TS won)
- Trim origin is TRIM-space (`origTrim`), never display — the reducer
  treats `newTrim` as trim values (bounds/clamps/derives display).
- `commit_move` is origin-absolute (`dragStartTime + delta`, idempotent
  across move events), not current-relative.
- `dispatch` skips history on reducer no-change (TS `next === state`);
  `endBatch` still pushes on any state diff (even view-only) — both
  asserted by test.
- Native markers live in `timeline_markers`, not the `markers` JSON map.
- Playhead clamp/settle rules decide paste/mark/seek expectations
  ([3000,5000] not [5000,7000]; marks land on clamped playhead).
- Clip TouchArea coordinates are block-local: emitters rebase with the
  block origin (`b.x + mouse`) to stay in the lanes-content frame.

## Implemented
- Store: `begin/end/cancel+restore` batch, `snapshot`, no-change skip.
- Ops: origin move/trim, trackselect forward, quick-add identity,
  drop-resolver identity, desc renumber delete, lock/mute/hide toggles,
  preview-zone rule + preview commit, mark toggles, frame step (mark
  clamped), select-all (no transitions), marker move/pin-hit-test,
  `remove_track` factory (was missing vs TS).
- Projection: shared `lane_layout_ids`, `lane_at_y`, ruler ticks
  (frame-grid, ~70px), marker pins, tool ids.
- Controller: live drag (batch, lane switch + TS drop-error text to the
  notice host, snap guideline state, preview ghost state, stale-guard,
  Esc cancel-restore), trim sessions (shift/ripple), hand pan, ruler
  scrub with pin-grab guard, trackSelect routing, header actions,
  clipboard/marks/zoom/select-all keys ops.
- Slint: header column (labels + L/H/M-audio-only/× + add), ticks, pins,
  trim handles (selected, ≥8px, on top), snap guide, preview ghost,
  pointer down/move/up/cancel everywhere, Esc/Delete/C/V/M/I/O/P/+/- and
  Ctrl+Z/X/C/V/A keys.

## Verification
- `cargo fmt` clean; `cargo check --all-targets` clean (1 pre-existing
  kit warning).
- octavius-app 90 + octavius-core 55 pass, incl. all six cycle-11
  mismatch regressions (kept) + snap-vs-collision ordering + batch
  semantics + renumber + preview + marks/step/pins.
- desktop kit/icons/color pass; `timeline_wiring` 19/19 scenarios through
  the real generated window (incl. live multi-move single-undo, cancel
  restore, trim batch, preview commit+undo, drop-error notice set/clear,
  pin drag, seek-guard, geometry proof).
- `render` suite: only the pre-existing `navbar_rail...` failure, byte
  identical (145 vs 900), untouched.

## Boundaries (not faked)
N7 transition visuals/resize; N14 menus/dialogs/shift-click/arrows;
N12/N10 waveform peaks (decode-bound); N8 text creation; N5 transport;
N10/N11 fades/meters/curves; N12 persistence; N1 motion; vertical
scroll + zoom anchor refinements.

## Tooling lessons (repo-relevant)
- slint-build 1.10 can stack-overflow the build script instead of
  erroring when cross-file Slint references dangle mid-edit: keep `.slint`
  files cross-consistent at every check; `--verbose` reveals the real
  diagnostic when the cache masks it.
- Headless Slint windows are thread-pinned: one `#[test]` for all
  Slint scenarios.
- Slint `internal` test feature (pointer/key synthesis) needs a full
  Slint checkout; unavailable here — geometry proved mathematically,
  events via `invoke_*`.
- Never use PowerShell `Set-Content`/string-surgery on UTF-8 sources;
  prefer the Edit tool (several self-inflicted file corruptions this
  cycle came from regex replaces).

## N4 gate verdict — CLOSED
1-10: every N4-owned interaction implemented on the real path; geometry
consistent; tests + integration green; render failure separately
classified; docs reflect evidence. Residual items are other nodes' scope
(see boundaries). Next: N5 per CONVERSION_GRAPH.
