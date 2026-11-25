# P13 — Independent audit and remediation

## Verdict

Initial audit: **FAIL** — implementation correct, but the tests did not protect the behavior the
panel was meant to adopt. Remediated with source-level structural guards that are mutation-checked.

## Finding

The only tests were pure helper tests on `section_label`/`is_selected`. Reverting
`recording_tab.rs::render` to the old hardcoded `.child(SECTIONS[0].0)` and `index == 0`, or deleting
the tool `.on_click`, left both tests green — the exact hardcoded-state defect P13 set out to fix.

**Fix:** `recording_tab_model.rs` now includes the renderer source via `include_str!` and asserts:
`.child(active)`, `is_selected(index, selected)`, `.on_click(cx.listener`, and the absence of the two
hardcoded expressions. Mutations B (header) and C (highlight) both go RED and restore GREEN; see
`verify/P13_recording_ui_test.txt`.

## Verified by the auditor

- All four tools clickable; selection drives both highlight and header (`recording_tab.rs:36,46,62,83`;
  `panels.rs:1203-1206`) — PASS.
- Pre-P13 chrome unchanged (64 px rail, 40×40 tools, glyphs, 56 px header, adoption copy) — PASS.
- No engine command or project-state leak; adoption button remains Deferred — PASS.
- No wrong header on tab switches — PASS; React unmounts and resets, which is a documented divergence
  but not a wrong-edit.

## Residual limitations

Recordly bridge/data, recorder commands and generated overlay bodies remain Deferred.
