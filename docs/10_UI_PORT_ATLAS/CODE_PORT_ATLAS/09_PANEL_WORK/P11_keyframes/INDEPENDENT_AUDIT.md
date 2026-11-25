# P11 — Independent audit and remediation

## Verdict

Initial audit: **FAIL** (12 findings including wrong-clip curve drafts, unwired strip and a vacuous
mutation). All were remediated; re-audit: **PASS** with three minor doc residuals (fixed).

## Verified after remediation (file:line evidence)

- `CurveDraft.clip_id` + `draft_matches` validate clip and property before Apply/Revert; stale drafts
  are dropped on selection change (`keyframes_actions.rs:52,118-120,228-239,259-263`).
- `normalize_time` = `round(localMs).max(0)` in milliseconds (`:26-28`); `kf_epsilon(fps) =
  max(8, 1000/fps/2)` used for nearest-key delete (`:31-34,198`).
- Delete validates the selected id against committed track keys (`:194-200`); Prev/Next scans all
  properties when none is selected and selects the target (`:128-143,264-270`).
- `dedup_properties` now feeds a real `RemoveKeyframeTracks` batch on `ClearClip` (`:220-224`), so
  mutation M4 is discriminating. `has_any_keyframes` requires non-empty arrays (`:97-99`).
- `▤` opens the visible timeline drawer; the missing DOM CustomEvent bridge is documented.
- Chromium-free scope: shell strip callbacks (`shell.rs:980-987`) remain unwired and docs explicitly
  deny strip parity; `dispatch_strip_tool` is typed for a future shell owner.
- Lines: actions 309, panel 173, model 312, strip 94, curve 33; panels.rs 1270 (< HEAD 1314).
- Six mutations M1–M6 each target a real guard; targeted suite `8 passed; 0 failed`.

## Residual (non-gating)

`kf_strip_open` is written but not read (dead state); UI reachability of buildable-but-unwired
commands is documented in README. Eased curve sampling and the strip dock remain Deferred.

## Final state

Implemented · Unit-tested · Contract-tested · Independently audited (PASS).
