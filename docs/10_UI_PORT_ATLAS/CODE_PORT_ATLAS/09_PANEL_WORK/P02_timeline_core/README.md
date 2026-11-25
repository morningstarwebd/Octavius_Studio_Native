# P02 — Timeline core (work index)

See `../06_PARITY_LEDGER.md` for the five-stage table and `../03_FOLDER_CATEGORIES.md` for the
folder convention.

## 1. Read (source actually opened)

- `apps/editor-ui/src/features/editor/timeline/header.tsx` — `doActiveDelete`, `doActiveSplit`, `doClone`.
- `apps/editor-ui/src/features/editor/timeline/timeline-clip-interactions.ts` — selection, guarded razor split.
- `apps/editor-ui/src/features/editor/editing-toolbar.tsx` — tool ids and shortcuts.
- `rust/engine/crates/octavius-core/src/reducer/clips.rs` — `split_clip` strict interior guard.
- `apps/native-gpui/src/timeline_view.rs` — old empty-id command call sites.

## 2. Dataset (before implementation)

- React: `UI_PARITY_ATLAS/captures/react/S202_timeline_core_dataset.png` + `.json` (1600×900 DPR 1).
- Check card: `../04_CHECK_CARDS/P02_timeline_core_check.json`.
- Measured: panel `(404, 568.8, 871.2 × 331.2)`, three 36 px lanes, exact toolbar `title` strings.

## 3. Implemented (production call path)

- New `apps/native-gpui/src/ui/timeline_edit_model.rs` builds `DeleteClip` / `SplitClip` /
  `CloneClip` from authoritative `ui.selection` and the current playhead.
- `apps/native-gpui/src/timeline_view.rs` quick-bar buttons now call `bar_button_action`, which
  rebuilds the command at click time from engine state. No placeholder ids remain.
- `ClearAll` and the documented `Generate Captions` stub are unchanged.

## 4. Verified

- `verify/P02_timeline_test.txt` — RED (`1 failed`) when Delete reverts to empty ids, GREEN after restore (`4 passed`).
- Full suite `82 passed; 0 failed`; `cargo build` finished dev profile.

## 5. Compared

- `UI_PARITY_ATLAS/measurements/p02_timeline_quickbar_compare.json` — MAE 12.017,
  95.29% **indicative**, dominant-colour delta 4.84.
- This is a logic-only change; the primary proof is the mutation-checked command payload, not pixels.

## 6. Deferred / limitations

- Clip drag, trim, snap and ripple (later P02 increments).
- Clip/track context menus (P10); real keyboard shortcuts (P09).
- Waveforms, real preview frames (native-only by user scope).
- `Generate Captions` remains a documented stub, matching the React build.
