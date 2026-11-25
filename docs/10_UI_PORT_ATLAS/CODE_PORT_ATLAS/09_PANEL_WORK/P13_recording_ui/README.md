# P13 — Screen recording UI (work index)

## 1. Read

`recordly-inspector.tsx:24-43,51-110` — the four `SectionId`s, `useState<SectionId>("scene")`,
per-tool `onClick` and the `activeLabel` fallback. Rust: `ui/recording_tab.rs`,
`ui/recording_tab_model.rs`, `ui/panels.rs` tab 3.

## 2. Dataset (before implementation)

Check card `../04_CHECK_CARDS/P13_recording_ui_check.json`; existing measurement
`UI_PARITY_ATLAS/measurements/S008_recording_tab.json` and `R17_recording_compare.json`.

## 3. Implemented

- New typed helpers `section_label(index)` and `is_selected(index, selected)` in
  `ui/recording_tab_model.rs` (48) reproduce React's `activeLabel` and `aria-pressed`.
- `ui/recording_tab.rs` (118) is now generic over the host entity: all four tools are clickable,
  the header follows the selected section, and hover feedback was added.
- `ui/panels.rs` owns `recording_section: usize` (local UI truth, as in React) and binds the callback.

## 4. Verified

`../verify/P13_recording_ui_test.txt` — one mutation RED/GREEN; final suite `141 passed; 0 failed`.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p13_recording_ui_compare.json` — logic-only; rail geometry, glyphs and
adoption copy unchanged. Indicative only, not a ≤1 px proof.

## 6. Independent audit

`INDEPENDENT_AUDIT.md`.

## 7. Deferred / limitations

Recordly clip bridge, recorder commands, generated keyframes, camera/cursor/annotation bodies,
`Add recording overlays` action — all Deferred (no native recorder command surface exists).
