# P11 — Keyframes + curves + strip (work index)

## 1. Read

React truth: `panels/keyframe-panel.tsx:58-73,239-305,342-413,459-546`;
`curves/graph/curve-tab.tsx:59-104,297-322,446-453`;
`curves/use-curve-staging.ts:103-141,233-274`; `lib/numeric.ts` (`kfEpsilon`).
Rust truth: `octavius-core/src/commands.rs:437-457,537-575`,
`reducer/reduce.rs:738-773,909-994`, `bridge.rs:113-147`, and the strip tool ids in
`shell.rs:959-1068` (read-only — the P10 agent owns that file this cycle).

## 2. Dataset (before implementation)

Check card `../../04_CHECK_CARDS/P11_keyframes_check.json` (12 fields). Reused captures:
`UI_PARITY_ATLAS/measurements/R19_keyframes_compare.json`, `R20_curve_compare.json`,
`R20_empty_compare.json`, `captures/react/S009_keyframes.png`, `S010_curve.png`.
No new screenshot pair was taken — this is a logic-only adoption.

## 3. Implemented

- **New `ui/keyframes_actions.rs` (309 lines)**, reached through
  `#[path = "keyframes_actions.rs"] pub mod keyframes_actions;` declared inside
  `ui/keyframes_panel.rs` (off-limits `ui/mod.rs` untouched). It owns
  `KeyframeContext::from_project`, `KeyframeControl`, `CONTROL_MAP`, `build_command`,
  `on_control`, `strip_tool_control`, `dispatch_strip_tool` and `stage_curve`.
- **Panel wiring** (`ui/panels.rs`, 1270 lines): tab 1 header `‹ › + ⧉ ⌫ ▤`, the
  seven motion rows and the TIMELINE drawer route through `on_control`; tab 2
  `Add Keyframes` / `↺ Reset` / `Revert` / `✓ Apply` use the same typed path.
- **Commands dispatched**: `KeyframeAdd`, `KeyframeRemove`, `SetPlayhead`,
  `KeyframeUpdate`, `KeyframeMove`, `RemoveKeyframeTrack`, `RemoveKeyframeTracks`
  (deduped property batch), `ClearKeyframesForClip`, `SetKeyframeTrack`,
  `SetKeyframeTracks` (one atomic Apply). No UI-owned keyframe truth.
- **Audit remediation**:
  1. `CurveDraft` now carries `clip_id`; Apply/Reset/Revert validate
     `clip_id + property` and a stale draft is dropped on any control after a
     selection change. No cross-clip writes.
  2. `crate::ui::keyframes_panel::keyframes_actions::dispatch_strip_tool(panel,
     "kf-prev"|"kf-add"|"kf-next"|"kf-delete", cx)` is public for the shell to
     call; zoom/close notify only. **The shell.rs callbacks are still owned by
     the P10 agent and are NOT wired — strip command parity is NOT claimed.**
  3. `▤` now expands the visible TIMELINE drawer and toggles `kf_strip_open`.
     React dispatches a DOM `CustomEvent("timeline-keyframe-editor-toggle")`;
     there is no native DOM event bus, so the real dock remains Deferred.
  4. `dedup_properties` is now used by the real `RemoveKeyframeTracks` command
     emitted by `ClearClip`; the de-dup guard is no longer vacuous.
  5. `normalize_time` is `max(0, round(localMs))` — milliseconds, no frame
     quantisation and no upper clamp, matching React verbatim.
  6. `kf_epsilon(fps) = max(8, 1000/fps/2)` is used for delete-nearest hits.
  7. `DeleteKeyframe` validates a selected id against committed track keys and
     dispatches nothing for a stale id.
  8. With no property selected, Prev/Next scans **all** clip tracks and reports
     the target property so the panel selects it; with a selection it stays scoped.
  9. `has_any_keyframes` now requires an actual non-empty `keyframes` array.
  10. `value_at` uses linear numeric sampling; React eased handle/preset sampling
      is documented as Deferred (no false parity claim).
- **Render** (`ui/keyframes_panel.rs`, 173 lines): split into compact helpers.
  Every string, glyph, colour and px value is unchanged.

## 4. Verified

`../../verify/P11_keyframes_test.txt` — exact `cargo check`, `cargo test`,
`cargo build` tails plus mutation checks RED→GREEN, including draft clip
identity, `kfEpsilon`, millisecond rounding, de-dup, wrong id and readiness gate.
See that file for the final test count and verbatim tails.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p11_keyframes_compare.json` — reuses R19/R20
metrics, labelled indicative only. No chrome geometry changed.

## 6. Independent audit

The independent audit **ran and FAILED** P11 with one HIGH strip-wiring finding,
one HIGH clip-identity finding and eight medium/low findings. All 11 findings
were remediated in this file scope; see `../../verify/P11_keyframes_test.txt`.
`INDEPENDENT_AUDIT.md` is owned by the auditor — this session did not write it.
**Re-audit is pending; P11 is not independently audited as passing.**

## 7. Deferred / limitations

- **Strip command wiring is blocked by another agent's ownership of `shell.rs`.**
  The typed mapping and public dispatch entry point exist and are tested, but
  the shell tool callbacks still only `cx.notify()`. Strip behaviour parity is
  not claimed.
- The native keyframe editor dock itself (`keyframe-editor-strip.tsx` ruler/lanes)
  is not rendered from this panel; `▤` changes local visible drawer state only.
- Curve graph/handle/preset staging UI (`CurveGraph`, `PresetRail`,
  `CurveShapeControls`, `ParamStrip`) is absent, so `curve_draft` is normally
  empty and Reset/Revert/Apply correctly no-op as in React's disabled state.
  `stage_curve()` is the typed preview entry point for a future graph host.
- Eased sampling (bezier handles, easing presets) is Deferred; `value_at` is linear.
- Native transport/audio seek mirroring and real preview frames are Deferred.
- ⧉ (duplicate) is a preserved React stub and dispatches no command.
