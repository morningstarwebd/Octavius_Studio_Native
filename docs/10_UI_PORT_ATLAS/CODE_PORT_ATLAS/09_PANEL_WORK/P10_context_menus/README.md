# P10 — Context menus (clip / track / Label submenu)

## 1. Read

`clip-context-menu.tsx:13-47,176-239,241-345` (LABEL_NAME_TO_KEY, 28 rows, 14 swatches,
Lucide icon list, z=110 submenu); `timeline-context-menu-manager.tsx:80-362` (every row's real
handler, including `applyScale`, Link toggle, Enable link group, Ripple preview);
`context-menu.tsx:66-109` (4 track rows + separator);
`track-headers/part_02.tsx:185-201` (video/audio output toggles write `hidden`, not `muted`);
`commands.rs`, `model.rs`, `bridge.rs`; `shell.rs` (three render call sites and their open paths).

## 2. Dataset (before implementation)

Check card `../../04_CHECK_CARDS/P10_context_menus_check.json`. Existing measurements
`UI_PARITY_ATLAS/measurements/timeline-clip-context-rich.json`, `timeline-label-submenu.json`,
`timeline-track-context.json` and R24/R25/R26 compare JSONs were read before code; no new
capture was taken (logic + per-row glyph pass, geometry unchanged).

## 3. Implemented

- `ui/context_menu_actions.rs` (164 non-empty lines) — `ContextAction::{Commands, PreviewRipple,
  Unsupported}`; one mapping per non-separator row (28 clip + 14 swatch + 4 track = 46; the
  brief's "39" is an arithmetic slip). `expected_row_coverage()` fixes the counts.
- `ui/panel_48_menu_patch.rs` (296) — captures the single active menu's context clip id
  (`PanelVisibility` is outside this write scope), resolves it against the project snapshot,
  computes Scale/Fit ratios, Link toggle, Enable link-group targets, Rotoscope commands, and the
  typed `RipplePreview` two-step gate.
- `ui/context_menu_actions_tests.rs` (171) — all action tests, moved out of the production file
  to stay under 320 lines.
- `ui/context_menus.rs` (273) — unchanged labels/order/flags/rects; leading Unicode glyph per row;
  a visible ripple-confirm notice is rendered inside the menu while a preview is staged.
- `shell.rs` (grandfathered) opens capture the context id from the current project selection
  (no clip right-click handler exists yet), clears it and any staged ripple on close, and
  dispatches through `bridge.update → bridge.dispatch`.

Real commands: Cut/Copy/Paste, Clear (context clip), Enable (context clip's link group only),
Link toggle / Group / Ungroup / Merge, Select Track Clips, **Scale to Frame Size and Fit to Frame**
(cover/contain from clip details → upload → 1920×1080 fallback vs root-sequence canvas),
**Rotoscope Subject...** (`SetSelection` + `SetRotoscopePanelOpen`), all 14 label swatches,
both track output toggles, and Ripple Delete via a two-click gate.

## 4. Verified

`../../verify/P10_context_menus_test.txt` — mutation checks RED→GREEN (wrong selection ids,
wrong label payload, disabled-row dispatch, reversed cover/contain, missing panel-open command,
forced link, immediate ripple dispatch). Exact commands: `cargo check`, `cargo test`, `cargo build`;
final tails and counts are recorded verbatim in the verify file. The earlier `#[test]` recursion
limit in the render file was fixed by moving tests out; no crate-level attribute was added.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p10_context_menus_compare.json` reuses R24 (MAE 13.298 /
94.79% indicative), R25 (19.442 / 92.38%) and R26 (20.475 / 91.97%). Metrics are **indicative
only**: captures predate the glyphs and use manual landmark alignment at different client scales;
no new pixel comparison is claimed.

## 6. Independent audit

Repeated audits found and closed: Scale/Fit, Rotoscope, Link toggle, Enable group scope,
context-clip capture, and the missing Ripple preview step. This README is not an audit record;
`INDEPENDENT_AUDIT.md` is owned by the separate auditor.

## 7. Deferred / limitations

- GPUI 0.2.2 has no icon font and no z-index. Glyphs are Unicode approximations; submenu
  `z=110` is emulated by paint order (`LABEL_SUBMENU_Z = 110`).
- Enabled rows with no immediate React command (Render Previews In-to-Out → CustomEvent,
  Auto Cut Silence → panel, Add Track... → CustomEvent, Nest... → close only, Label → submenu
  opener, Speed/Duration... → dialog, Rename... → dialog) return `Unsupported` and only close.
  Rotoscope and Scale/Fit are **wired**, not stubs.
- Ripple Delete is a **documented approximation** of React's `RippleDeletePreviewPanel`
  (`timeline-context-menu-manager.tsx:211-234,380-387`): first click stages exact ranges and an
  affected-clip count in typed panel-local state with a visible in-menu notice; second click
  dispatches `RIPPLE_DELETE`. There is no separate modal with Cancel/Confirm buttons.
- No clip right-click handler and no `context_clip_id` field in `PanelVisibility` (outside write
  scope); the shell captures the id from `project.ui.selection` at open time into a typed side
  table and falls back to selection only if the captured id is absent/invalid. With an empty
  selection, clip-scoped rows are `Unsupported` — no wrong-edit command is emitted.
- "Merge Clips..." and "Ungroup" are disabled in the captured base state, so their real command
  mappings exist in the typed surface but are never dispatched from that capture.
- Track output toggles write `hidden` for audio as React does; `muted`/`locked` remain untouched.
- No GPUI click-driver E2E; verification is unit + production-call-path inspection only.
