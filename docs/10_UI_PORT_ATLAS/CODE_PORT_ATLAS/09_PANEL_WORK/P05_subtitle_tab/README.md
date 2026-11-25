# P05 — Subtitle tab (work index)

## 1. Read

`subtitle-edit-panel.tsx:54-72,151-228`, `components/layout-section.tsx:36-52`,
`animation-gallery-panel/part_01.tsx:17-30` + `part_02.tsx:70-113`, `preset-gallery-panel.tsx:339-370`,
`data/caption-template-apply.ts:28-117,218-237`, and the GPUI subtitle tab/catalog/model files.

## 2. Dataset (before implementation)

Check card `../04_CHECK_CARDS/P05_subtitle_tab_check.json`; React `S005_subtitle_edit.png` +
`S005_subtitle_edit.json`; GPUI baseline `G016_subtitle_tab_1600x900.png`.

## 3. Implemented

- New `ui/subtitle_patch.rs` (260 lines): exact 13-card animation metadata, animation apply/clear,
  `wordBehavior` mode patch, font-size patch, preset identity + `colors.text`, format/effect reuse.
- New `ui/subtitle_editable.rs` (226 lines): typed edit dispatch, multi-selection, case cycle,
  gallery apply helpers, editable toggle rows.
- `ui/subtitle_tab.rs` (309 lines) wires font size, mode, 4+2+3 format glyphs, case and effect rows.
- `ui/panels.rs` 1309 lines: animation/preset selection now dispatches; `on_edit` added.
- `ui/mod.rs` registers both new modules; superimpose `measurements/p05_subtitle_edit_compare.json`
  (MAE 11.281, 95.58% indicative — logic-only change).

## 4. Verified

`../verify/P05_subtitle_tab_test.txt` — animation reverse mutation RED→GREEN; preset colour mutation
RED→GREEN. Full suite `109 passed; 0 failed`; `cargo build` `Finished dev profile`.

## 5. Independent audit

`INDEPENDENT_AUDIT.md` — initial FAIL, four high-severity defects (None card, mode key, case cycle,
preset colour) plus four lower findings; all remediated and re-verified.

## 6. Deferred / limitations

Full caption-template expansion (per-word override maps, gradient/background), per-word selection UI,
textarea editing, font loading, Fill/Gradient pickers. No GPUI click-driver E2E.
