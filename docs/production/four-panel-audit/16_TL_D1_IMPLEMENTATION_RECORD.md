# 16 — TL-D1 Implementation Record (Clear All root-sequence invariant)

Status: **implemented and test-verified**; runtime acceptance against a rebuilt shell
recorded in §6. No commit was made (repository preservation rule).

## 1. Defect (verified before the fix)

`CLEAR_ALL` emptied `sequences` while keeping `rootSequenceId`. Every command that
resolves through `sequences[rootSequenceId]` then failed:
`ADD_TRACK` bailed, `SET_CANVAS` bailed, `SET_FPS` reported success while changing
nothing. The New Project dialog (`adoption-dialogs.tsx:57-59`) dispatches exactly
`clearAll()` → `setCanvas()` → `setFps()`, so a New Project could not be configured.
The invalid project was also eligible for autosave, destroying the last good session
state on restart (document 15 §1).

Runtime before the fix (old binary):
`CLEAR_ALL → {tracks:0, sequences:0, rootKept:false}`, `ADD_TRACK → false`,
`SET_CANVAS → false`, `SET_FPS → true` (no effect).

## 2. Fix

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/engine/engine-core/factories.ts` | Added `createEmptySequence(id, overrides?)` with the same cold-open defaults as `createEmptyProject`. |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | `CLEAR_ALL` keeps the root sequence (settings preserved, `trackIds` emptied); creates one if missing. |
| `rust/engine/crates/octavius-core/src/model.rs` | Added `Sequence::empty(id)` mirroring the TS defaults. |
| `rust/engine/crates/octavius-core/src/reducer/reduce.rs` | `ClearAll` keeps/recreates the root sequence with no tracks. |
| `apps/editor-ui/src/features/editor/layout/editor-storage.ts` | `saveProjectToStorage` refuses to persist a project without its root sequence, so an invalid state can never overwrite the last good autosave. |

Invariant established: **a project always has a valid root sequence**; Clear All clears
content (clips, tracks, transitions, markers, keyframes) but not project structure.

## 3. Tests added

- TS `apps/editor-ui/tests/clear-all-root-sequence.test.ts` (4 tests): configure after
  Clear All; sequence settings preserved; autosave refuses a rootless project; autosave
  still writes a valid one.
- Rust `reduce.rs::clear_all_invariant_tests` (2 tests): configure after ClearAll;
  missing root is recreated.

## 4. Existing test corrected (invalid expectation, not weakened)

`reducer/tests/state_tests.rs` asserted `p.sequences.is_empty()` after ClearAll, which
pinned the defect. Replaced with the stronger contract: exactly one sequence (the root)
survives and its `track_ids` is empty.

## 5. Executed verification

| Command | Result |
|---|---|
| `node --import tsx --test tests/clear-all-root-sequence.test.ts` | 4 passed, 0 failed, exit 0 |
| `cargo test -p octavius-core … clear_all_invariant_tests` | 2 passed, 0 failed, exit 0 |
| `cargo test -p octavius-core --manifest-path rust/engine/Cargo.toml` | **283 passed, 0 failed**, exit 0 |
| `npm test` (apps/editor-ui, full) | **4158 passed, 0 failed**, 128 suites, exit 0 |

## 6. Runtime acceptance (rebuilt shell)

Executed against `octavius-tauri-target\debug\octavius-tauri-shell.exe` rebuilt from the
current source (2026-12-08 16:11), software decode, via WebView2 CDP IPC. The previous
stale-binary run showed the old behavior and is discarded, not counted.

| Step | Result |
|---|---|
| `CLEAR_ALL` | applied=true; tracks 0, **sequences 1, root kept** (before fix: 0 / missing) |
| `ADD_TRACK` afterwards | **true**; one track present (before fix: false) |
| `SET_CANVAS` afterwards | **true**; sequence canvas 640×480 (before fix: false) |
| `SET_FPS` afterwards | **true**; sequence fps 24, effective (before fix: true but no effect) |
| Restart with the cleared project in autosave | project **restored** (1 sequence, root kept, 0 clips) instead of starting empty |
| Real autosave bytes | backed up to disk and restored and verified (306 832 bytes, 37 clips) |

ACCEPTED: the session stays configurable after Clear All and the cleared project survives
a restart. The UI-level menu click was not driven (same commands), and the served
frontend is the 2026-12-04 build (see §7).

## 7. Remaining limitations

- UI-level behavior (the actual menu click) was not driven; the acceptance drives the
  same IPC commands the menu dispatches.
- The served static frontend (`apps/editor-ui/out`) is a 2026-12-04 build; TS-level
  runtime observations reflect it, not the current source. The unit suite runs the
  current source.
- Native project-file save/reopen still requires the dialog and remains NOT VERIFIED
  headlessly.
