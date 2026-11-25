# P02 — Independent audit

## Verdict: PASS (with documented limitations)

Source-inspected; no files modified by the auditor.

- Real write path: quick-bar click → `timeline_view.rs:283-285` → `delete/split/clone_selection`
  (`:136-156`) → `dispatch` (`:106-110`) → `bridge.rs:115-119` → engine reducer
  (`reduce.rs:157,175,179`). Selection comes from the authoritative Store (`timeline_view.rs:132-134`).
- Delete emits `RemoveTransition` + `DeleteClip` from real selection ids (`timeline_transitions.rs:15-26`);
  no `Vec::new()`/`String::new()` placeholders remain except the documented Generate Captions stub.
- Guards discriminating: `verify/P02_timeline_test.txt:5-38` empty-selection mutation RED(EXIT 101)/
  GREEN(4/4, full suite 82/82); empty selection → `None` and first-selected-id guards in
  `timeline_edit_model.rs:24-40`.
- Logic-only change; geometry/glyphs unchanged; `timeline_view.rs` 764 grandfathered.

## Disclosed limitations

Split/Clone use `selection.first()` without filtering transition ids, so a transition-only selection
silently no-ops at the reducer (no user notice) — the recorded no-selection/notices gap. Delete uses
separate dispatches rather than one atomic undo entry. No click-driver E2E.
