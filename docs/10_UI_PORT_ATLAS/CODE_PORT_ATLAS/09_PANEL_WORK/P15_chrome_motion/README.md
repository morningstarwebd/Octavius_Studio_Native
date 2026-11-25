# P15 — Chrome motion (work index)

## 1. Read

`panel-animation-layer.tsx`, `use-panel-fullscreen-animation.ts`, `genie-animation.ts`; Rust
`ui/expansion_model.rs`, `geometry.rs:32-39`, `shell.rs:152-282`.

## 2. Dataset (before implementation)

`R12_motion_compare.json`, `R21_expand_compare.json`, `S012_expand_timeline.json`.

## 3. Implemented

No new chrome: `ui/expansion_model.rs` types the exact React expansion geometry
(800/1440 max width, 56/32 side margins, 700 max height, 120 vertical margin, 12 navbar gap) and
`shell.rs` keeps the double-click state machine, close button and scrim. No FLIP/blur/clip-path
primitive exists in GPUI 0.2.2; those are documented approximations, not silent no-ops.

## 4. Verified

`../verify/P15_chrome_motion_test.txt` — geometry guard mutation-checked; full suite green.

## 5. Compared

Reuses `R21_expand_compare.json` (measured rect `[404,100,871,700]`, indicative only). No geometry
changed.

## 6. Independent audit

`INDEPENDENT_AUDIT.md`.

## 7. Deferred / limitations

FLIP position interpolation, `backdrop-blur`, `clip-path` genie reveal and their easing curves are
not reproducible in GPUI 0.2.2. The expansion is an instant state swap with a scrim; this is a
documented approximation, not an animation-parity claim.
