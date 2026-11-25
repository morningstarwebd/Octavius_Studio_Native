# P14 — Independent audit and remediation

## Verdict

Initial audit: **FAIL**. The command was dispatched but with capitalized pill labels, which the
engine reducer rejects, so engine truth never changed while the local latch silently masked it.
Remediated with a lowercase token mapping and an engine-level contract test.

## Finding (HIGH)

- `navbar.rs` passed `"Color"`/`"Audio"` etc. to `set_workspace`; `helpers.rs:251-255` accepts only
  `"edit"/"color"/"audio"/"agenting"`. `SET_LAYOUT` always reports success, so the stale engine
  value was invisible — a silent no-op behind a green dispatch.
- The shell renders workspace bodies from the navbar's local latch only; no engine→navbar sync
  existed, so the latch was the de facto authority.

**Fix:** `workspace_model::workspace_token` maps each pill to its React lowercase token;
`navbar.rs` dispatches the token; `workspace_model` tests assert `Store.project.ui.workspace ==
"color"` after `dispatch_to_store(set_workspace("color"))`. The source guard now checks that the
navbar dispatches the token variable, not the raw label.

## Verified

- Exact `{workspace: <lowercase token>}` patch.
- All four pill names map to their React tokens; unknown names fall back to `edit`.
- Workspace bodies remain static Deferred chrome; no fake controls.
- Files: navbar.rs 318, workspace_model.rs 80 (both ≤320).

## Residual limitations

Grading wheels/curves/HDR/warper, audio mixer/waveform and Agent X chat bodies remain Deferred by
user scope. The shell still renders from its local latch; engine state is now updated in parallel
but is not read back into the navbar.
