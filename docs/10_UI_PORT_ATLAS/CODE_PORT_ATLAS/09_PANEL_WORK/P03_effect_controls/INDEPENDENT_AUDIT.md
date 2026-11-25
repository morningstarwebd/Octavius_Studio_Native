# P03 — independent audit (fresh session)

The implementing session did not audit its own work. A separate general agent inspected the source
without modifying files. Its verdict was **FAIL** with one critical and one major defect; both were
remediated and re-verified below. This file is the durable record.

## Findings and disposition

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | **critical** | `transform_with` mapped one anchor tuple to both axes; Anchor X wrote `anchor_y = 0`, silently clobbering a non-default Anchor Y. The reducer applies every `Some` field. | **Fixed** — `transform_with` now takes separate `anchor_x` / `anchor_y` options; each row writes only its own axis. Mutation-checked RED (2 tests failed) → restored GREEN. |
| 2 | major | The anchor guard asserted only `anchor_x`, so a clobbering builder stayed green; no Store-level anchor test. | **Fixed** — both axes asserted `Some`/`None`; Store test edits Anchor X on a clip with `anchor_y = 0.5` and asserts the opposite axis survives. |
| 3 | major | Per-effect enable used `ToggleEffect` (writes `enabled`), but React writes `params.__muted` via `UPDATE_EFFECT`; BYPASS derivation reads only `__muted`, so bypass-twice could not restore state. | **Fixed** — `mute_effect_command` emits `UPDATE_EFFECT { params: { __muted } }`; handler derives current `__muted` from engine state and toggles it. Store test asserts a full bypass/restore round-trip. |
| 4 | minor | BYPASS half of the Store test used `if let Some(...)`, so a `None` would skip the assertion. | **Fixed** — `.expect(...)`; both stack length and first effect id are asserted after dispatch. |
| 5 | minor | Geometry test compared constants to constants; renderer hardcoded the pixel values. | **Fixed** — renderer now uses `PROPERTY_LABEL_W/H`, `PROPERTY_SLIDER_H`, `PROPERTY_NUMERIC_W`, `PROPERTY_UNIT_W`, `PROPERTY_RESET_SIZE`; test compares those to the React-grounded `panels.rs` constants. |
| 6 | minor | Edit handlers used only `.first()` of `ui.selection`; React dispatches to every selected id. | **Fixed** — property edit, BYPASS and remove now iterate all selected ids; per-effect mute keeps single-clip semantics like React's `applied-effect-row.tsx`. |
| 7 | minor | Doc drift: stale line counts, stale panic line reference, "pure" wording, no `Finished` build line. | **Fixed** in the verify artifact, panel README, ledger and progress state. |

## Verified as correct by the audit

- All 16 rendered row labels have matching patch arms with correct details keys and unit conversions
  (except the now-fixed anchor defect); no rendered row is inert; unknown labels are declined.
- Production path `handler → Panels::dispatch → EngineBridge::dispatch → Store::dispatch` exists and
  the correct view is notified.
- Empty ids and no-selection fail closed; the reducer rejects missing clips/effects.
- Effect id is re-read by index from current engine state at click time (no stale capture).
- Line limits: `effect_controls_patch.rs` 305, `effect_controls_rows.rs` 161 (both ≤320);
  `panels.rs` 1313 (original ~1314 — did not grow).

## Audit limitations carried forward

- No automated GPUI click-driver E2E; integration is established by source inspection + Store contract
  tests, not by a live pointer gesture.
- Pointer drag on the slider track remains Deferred (GPUI 0.2.2 exposes no per-element bounds).
- Static `✓` glyph does not reflect `__muted` state visually; per-effect state feedback is still a
  presentation gap (tracked for P10/P11).
