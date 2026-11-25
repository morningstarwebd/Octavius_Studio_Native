# P04 — Text tab (work index)

## 1. Read (source actually opened)

- `text-properties-panel.tsx:48-102` — `dispatchEdit`, atomic object form, `effects` merge, multi-selection.
- `components/text-section.tsx:38-54,189-205,428-478,480-536` — 11 preset payloads, text box, font size, chips.
- `components/format-section.tsx:43-192` — style/decor/align/case toggles and their exact detail keys.
- `utils/per-word-effects.ts:60-68` — `mergeEffects` shallow top-level merge.
- `apps/native-gpui/src/ui/text_tab.rs`, `text_tab_sections.rs`, `text_tab_model.rs` — read-only inspector.

## 2. Dataset (before implementation)

- Check card: `../04_CHECK_CARDS/P04_text_tab_check.json`.
- React: `UI_PARITY_ATLAS/captures/react/S004_text_tab.png` + `measurements/S004_text_tab.json`
  (panel `1283.2,56,316.8×844`).
- GPUI baseline: `UI_PARITY_ATLAS/captures/gpui/G015_text_tab_1600x900.png`.

## 3. Implemented (production call path)

- New `ui/text_patch.rs` (294 lines) — typed command builders: `edit_command`, `atomic_command`,
  `font_size_command` (clamp 1..1000, integer), `text_commands` (text/words/lineBreaks),
  `preset_command` (11 exact React payloads with effects merge), `format_command` (B/I/U/S, align,
  case cycle), `effect_toggle_command`; empty ids declined.
- New `ui/text_patch_tests.rs` (144 lines) and `ui/text_tab_editable_tests.rs` (30 lines) — tests
  kept out of their modules to respect ≤320 lines.
- New `ui/text_tab_editable.rs` (320 lines) — clickable counterparts of the presentational helpers,
  pure `style_glyph_edit`, `commands_for_edit` and `apply_text_edits`; commands are rebuilt from the
  engine snapshot at event time and dispatched to every selected clip. Effect toggles preserve
  existing layers and create React's exact default layer when none exist.
- `ui/text_tab.rs` threads one `on_edit` callback; `ui/panels.rs` line count stayed at **1314**
  (one callback wired).

## 4. Verified

- `../verify/P04_text_tab_test.txt` — three mutation checks: Subtitle color (RED `2 failed` →
  GREEN `7 passed`), style-glyph mapping (RED `1 failed` → GREEN), effect layer wipe (RED
  `1 failed` → GREEN). Full suite `102 passed; 0 failed` (was 91). `cargo build` `Finished dev profile`.

## 5. Compared

- `UI_PARITY_ATLAS/measurements/p04_text_tab_compare.json` — MAE 14.614, **94.27% indicative**,
  Δcolour 1.35. GPUI client 1539×844 vs React 1600×900; crop parity is triage, not ≤1 px proof.
  Logic-only change: no render geometry/colour/string altered.

## 6. Independent audit

`INDEPENDENT_AUDIT.md` records a fresh-session audit that initially **failed** the panel: a critical
style-glyph mapping defect and a high-severity effect-layer wipe, plus five lower-severity findings.
All were remediated and re-verified; three guards now have recorded RED→GREEN mutation tails.

## 7. Deferred / limitations

- Text box is still display-only: GPUI 0.2.2 has no textarea primitive. `text_commands` exists and is
  unit-tested but is not yet wired to a focusable editor.
- Font family picker, font library favourites and `loadFonts` remain Deferred (native font loading).
- Fill/Gradient colour pickers are Deferred; only Text Shadow/Glow/Stroke toggle rows are wired.
- The 4th GPUI align glyph is intentionally inert (React has only 3 align options).
- No GPUI click-driver E2E yet.
