# P15 — Independent audit

## Verdict: PASS

Source-inspected; no files modified by the auditor.

- Exact React expansion constants at `geometry.rs:33-39` (800/1440/56/32/700/120/12), asserted by
  `expansion_model.rs:11-20`; mutation `EXPAND_MAX_W 800 -> 900` RED→GREEN.
- Double-click expansion state machine at `shell.rs:169-176`, scrim at `:279`, close button at
  `:259-269`, overlay rect using the shared constants at `:213-224`.
- No FLIP/`backdrop-blur`/`clip-path` primitive is claimed as implemented — GPUI 0.2.2 has none.
- No new chrome; `expansion_model.rs` is test-only (21 lines).

## Non-blocking observation

`shell.rs:255` says "expanded (double-click to restore)" but the overlay has no double-click
restore handler (only the close button). The check card requires the double-click-to-expand /
close-button-to-restore state machine, which is preserved. Documented as a misleading label, not a
chrome regression.

## Deferred

FLIP interpolation, blur, clip-path genie reveal and their easing curves.
