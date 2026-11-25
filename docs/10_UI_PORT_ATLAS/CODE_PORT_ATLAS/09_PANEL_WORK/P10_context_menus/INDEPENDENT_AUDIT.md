# P10 — Independent audit and remediation

## Verdict

Initial audit: **FAIL** against the 100% gate (9 findings across two rounds). All were remediated;
final confirmation: **PASS** (no genuine remaining defects).

## Finding rounds

1. First audit: Scale/Fit and Rotoscope rows inert; Link never unlinked; Enable toggled unrelated
   selection members; Ripple Delete immediate; no captured context id; tests did not enforce 100%.
2. Second audit: Ripple Delete still immediate; stale docs; 321-line warning band.
3. Final audit: stale verify log/README line counts and unsubstantiated mutation claims.

## Verified after remediation

- Scale/Fit emit `update_transform` with cover=`max(canvas/src)`, contain=`min(...)` and x/y=0;
  Rotoscope emits `SetSelection` + `SetRotoscopePanelOpen{true}` (`PANEL_48_menu_patch.rs:118-141`).
- Link toggles by the context clip's `link_group_id`; Enable targets only that link group
  (`:145-173`). All 14 label swatches use React canonical keys; a test asserts every enabled row
  outside the documented dialog/CustomEvent allowlist returns a command.
- Ripple Delete stages exact ranges + affected count and dispatches only on a second confirming
  click; close/open clear stale state. This is an in-menu notice, **not** React's separate modal — a
  documented approximation with no Cancel control.
- Rows/geometry unchanged: 28 clip rows, 14 swatches, 5 track rows; clip 220×624, label 140×355 with
  `LABEL_SUBMENU_Z=110`, track 160×115; per-row glyphs present.
- Production path: row click -> `on_action` -> `context_menu_actions.rs:160` -> `bridge.dispatch` -> Store.
- Seven mutations M1–M7 RED→GREEN; full suite `181 passed; 0 failed`; verify log regenerated with
  current test names/counts/line counts.

## Residual limitations

No right-click handler: the shell captures the context id from selection at menu open (empty
selection -> `Unsupported`, no wrong-edit command). Dialog/CustomEvent rows remain explicit stubs.
No GPUI click-driver E2E. `PANEL_48_menu_patch.rs` trimmed from 323 to 319 total lines.

## Final state

Implemented · Unit-tested · Contract-tested · Independently audited (PASS, 100% row gate).
