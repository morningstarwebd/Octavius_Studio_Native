# P06 — Transitions panel + timeline chips (work index)

## 1. Read

`adopted-transition-panel.tsx:111-172,185-318,328-368`; `engine/commands/part_03.ts:68-98`;
`timeline/timeline.tsx:661-693`; `transition-overlap.ts:84-125`;
`engine/engine-core/types/part_01.ts:285-335`; `panels/transition-panel.tsx:354-410`;
Rust `commands.rs:234-275`, `reducer/transitions.rs:27-129`, `model.rs:350-442`,
`transitions.rs:75-148`; GPUI `ui/transitions_panel.rs`, `ui/panels.rs:733-812`,
`timeline_view.rs:498-612`.

## 2. Dataset (before implementation)

Check card `../04_CHECK_CARDS/P06_transitions_check.json`.
Pre-existing captures `verify/superimpose/{react,gpui}_transitions_panel.png` and
`UI_PARITY_ATLAS/measurements/{R18_transitions,transitions_list}_compare.json`
(React rect `1018,95,255,460`; GPUI rect `1252,173,287,460`).

## 3. Implemented

- New `ui/transition_patch.rs` (315) — exact React apply guards/toasts, caller-owned id, typed
  `APPLY_TRANSITION`/`UPDATE_TRANSITION`/`REMOVE_TRANSITION`/`SET_SELECTION`, chip geometry,
  multi-transition delete.
- New `ui/transition_types.rs` (47), `ui/transition_catalog.rs` (141) — shared value types and the
  111 donor→`hostKind` pairs ported from the TS catalogs.
- New `ui/transition_apply.rs` (133) — browser click handler: pending-kernel gating, dispatch,
  `DispatchOutcome.applied` check, verify-then-toast, stored-id selection, two-line notice.
- New `ui/timeline_transitions.rs` (151) — applied chips with React geometry, click-select and
  100 ms resize stepping; delete merges transition removals with clip deletion.
- `ui/panels.rs` 1295 lines (was 1309): empty-id no-op removed; notice rendered.
- `timeline_view.rs` 764 lines (unchanged): chips wired; Delete dispatches all commands.

## 4. Verified

`../verify/P06_transitions_test.txt` — seven mutation checks (empty outgoing id, absent caller id,
chip geometry, donor id as hostKind, single-transition delete, disabled visual guard, dropped params)
all RED; the params check required rebuilding after a vacuous GREEN. Final suite
`124 passed; 0 failed`; `cargo build` `Finished dev profile`.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p06_transitions_compare.json`: MAE 8.084, 96.83% indicative,
Δcolour 3.03. Same cropped logical surface; appearance unchanged apart from the notice row that
only appears after an apply attempt. Not ≤1 px geometry proof.

## 6. Independent audit

`INDEPENDENT_AUDIT.md` — initial FAIL (2 high, 2 medium, 1 process gap, 3 low), all remediated.

## 7. Deferred / limitations

No GPUI click-driver E2E. Chip resize uses click stepping instead of pointer drag; React's batch
begin/end is not exposed on this path. Pending-kernel gating uses the lone `Soon` badge rather than
the React-only `status`/`hostKind` fields on a different 10-group catalogue (documented approximation).
