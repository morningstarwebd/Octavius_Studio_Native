# P09 — Independent audit and remediation

## Verdict

Initial audit: **FAIL** — the production key handler was phase-blind (double dispatch) and the split
shortcut was dead. Both were remediated. A second audit found a missing text-input guard that let
typing `c` split a clip; that was remediated too. A runtime crash (reported by the user) then showed
`window.on_key_event` was called in `Render::render` where GPUI requires the paint phase; both key
and drag mouse listeners were moved into a `gpui::canvas` paint callback. All defects are
mutation-checked RED→GREEN (mutations A–G). Final re-audits PASS; runtime smoke test clean.

## Runtime crash fix (this session)

- Symptom: `panicked at window.rs:3448 — this method can only be called during paint` on startup.
- Cause: `window.on_key_event` (and, latently, `window.on_mouse_event`) called from `Render::render`,
  which GPUI runs in `request_layout`, not `DrawPhase::Paint`; `debug_assert_paint()` fired.
- Fix: register both listeners from a zero-size `gpui::canvas` element's paint callback, which GPUI
  invokes during paint. A new source guard
  (`window_listeners_are_registered_during_paint_not_render`) asserts the listeners appear after
  (inside) the canvas; mutation G (direct call back in `render`) RED→GREEN.
- Verified: `182 passed; 0 failed`, build green, and the actual executable stayed alive for 10 s
  with zero stderr (no panic).

## Findings

| # | Severity | Finding | Fix |
|---|---|---|---|
| 1 | CRITICAL | `window.on_key_event` ran in both Capture and Bubble; Space flipped play state twice (net no-op), Undo/Redo skipped two history entries. | Early return unless `phase == DispatchPhase::Capture`; `app.stop_propagation()` after a handled combo. Mutations B/C RED→GREEN. |
| 2 | HIGH | Handler passed `None` as split target, so `c` never emitted `SplitClip`; README falsely claimed it was wired. | Build target from the single selected clip with playhead strictly inside its display range; `resolve` emits `SplitClip{clipId, splitTimeMs: playhead}` and refuses non-positive times. Mutations D/E RED→GREEN. |
| 3 | MEDIUM | No guard against shortcuts firing while a text field is focused; typing `c` in media search split the selected clip. | `window.focused(app).is_some()` suppresses bare combos while anything has focus; `mod+...` still fires. Mutation F RED→GREEN. |
| 4 | LOW | `mod+alt+k` was unreachable (handler ignored `mods.alt`). | Combo composition now includes alt; the dialog itself stays Deferred. |
| 5 | LOW | Verification did not cover the integration wiring. | Added source guards for phase, propagation, target, and five mutation checks. |

## Verified

Eight React combos exact; Undo/Redo/SetPlaying command shapes exact; engine-truth playback and real
split target; dispatch through `EngineBridge`; no false parity claim for static dropdowns;
navbar labels/order/Undo/Redo/Window toggles/Agent X/Export/pills unchanged; shortcut_model 118,
navbar 318, shell.rs 2217 (grandfathered).

## Residual

Portal dropdowns, dialog-only combos, static shortcuts dialog, and no GPUI key-event E2E. Partial
adoption by user scope; no false "integrated" claim.
