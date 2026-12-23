# HIST-01 - No-op policy for four reducer arms

Date: 2026-12-22
Branch: `production-readiness` (HEAD `0402ce46d`)
Scope: `octavius-core` reducer + `octavius-app` dispatch tests.

## Problem

`Store::dispatch` pushes an undo entry whenever the reducer reports `true`
(`rust/engine/crates/octavius-app/src/dispatch.rs`, undoable path). Four arms
returned `true` even when their target was missing or the value was identical,
so a no-op cost one revision bump and one history entry. A prior audit recorded
this as a limitation.

## Intended semantics per command

| Command | Intent | No-op conditions |
| --- | --- | --- |
| `UPDATE_MARKER { id, updates }` | Shallow-merge `updates` into the timeline marker `id`. | No marker with `id`; patch already present; merged marker equals the stored one; patch cannot be applied. |
| `REMOVE_EFFECT { clipId, effectId }` | Remove the applied-effect instance `effectId` from clip `clipId`. | No clip `clipId`; clip has no effect `effectId`. |
| `RENAME_FOLDER { id, name }` | Rename folder `id` to `name`. | No folder with `id`; folder already named `name`. |
| `UPDATE_UPLOAD { id, patch }` | Shallow-merge `patch` into upload row `id`. | No upload with `id`; patch changes no field; merged value does not deserialize. |

## TypeScript mirror behaviour

Authority: `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts`
and the history rule in `engine-core/store.ts` (`runDispatch`:
`const next = reducer(...); if (next === this.state) return;` - history is
pushed only when the reducer returns a NEW state object; `isUiOnlyChange`
then excludes changes confined to `ui`).

| Command | TS reducer | TS history for a no-op |
| --- | --- | --- |
| `REMOVE_EFFECT` (reducer.ts:1384-1401) | Returns the SAME `state` when the clip or the effect instance is missing. | No entry. **Matches the new Rust behaviour.** |
| `UPDATE_MARKER` (reducer.ts:2225-2233) | Always returns a new object (`{...state, timelineMarkers: map(...)}`), even for a missing id or an identical patch. | **One phantom entry** (markers are top-level, not `ui`, so `isUiOnlyChange` does not exclude it). |
| `RENAME_FOLDER` (reducer.ts:2077-2083) | Always returns a new object (`folders: map(...)`). | **One phantom entry.** |
| `UPDATE_UPLOAD` (reducer.ts:2051-2057) | Always returns a new object (`uploads: map(...)`). | **One phantom entry.** |

### Parity consequence

For `UPDATE_MARKER`, `RENAME_FOLDER` and `UPDATE_UPLOAD` the Rust reducer is
now stricter than the TS mirror: Rust declines the no-op (`false`, no undo
entry), TS still records an undo entry whose before/after content is identical
(when local history recording is enabled). The resulting project content is
the same on both sides - the divergence is limited to history depth and the
dispatch return value. TypeScript was NOT edited (outside this assignment's
ownership); the TS side should adopt the same guards in a future TS-scoped
change.

## The change (Rust)

`rust/engine/crates/octavius-core/src/reducer/reduce.rs`, only the four named
arms:

- `RemoveEffect`: count applied effects before/after `retain`; return
  `before != after`. Missing clip still `false`.
- `UpdateMarker`: missing id returns `false`; a non-object patch or a
  patch that fails to deserialize into `TimelineMarker` returns `false`;
  the merged marker is compared with the stored one and `false` is returned
  when equal. Only a real difference is written and reported `true`.
- `RenameFolder`: missing folder returns `false`; identical name returns
  `false`; otherwise the name is written and `true` returned.
- `UpdateUpload`: missing upload returns `false`; a patch that fails to
  deserialize into `UploadedFile` returns `false`; the merged row is compared
  with the stored one and `false` is returned when equal. Only a real
  difference is written and reported `true`.

No other arm was modified.

## Test evidence

`rust/engine/crates/octavius-app/src/dispatch.rs` test module:

- Updated `hist01_rejections_and_noops_are_recorded`: the two former
  "recorded limitation" assertions now require `false`, no revision bump and
  no history entry for a missing `REMOVE_EFFECT` instance and a missing
  `UPDATE_MARKER` id.
- Added shared helpers `assert_noop` (dispatch `false`, project unchanged,
  revision unchanged, history depth unchanged) and `assert_one_entry`
  (exactly one revision, one history entry, exact undo and redo).
- Added four tests: `hist01_remove_effect_noop_and_change`,
  `hist01_update_marker_noop_and_change`,
  `hist01_rename_folder_noop_and_change`,
  `hist01_update_upload_noop_and_change`. Each covers a missing target, an
  identical-value no-op, and a real change with exact undo/redo.

Commands run from `D:\Octavius_Studio_Native`:

```powershell
$env:CARGO_TARGET_DIR='D:\octavius-tauri-target'; cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-app --lib hist01 -- --test-threads=1
# test result: ok. 9 passed; 0 failed; 0 ignored; 302 filtered out

$env:CARGO_TARGET_DIR='D:\octavius-tauri-target'; cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-core --lib marker -- --test-threads=1
# test result: ok. 2 passed; 0 failed; 0 ignored; 345 filtered out
```

Warnings shown were pre-existing unused-import/dead-code warnings in other
files; nothing failed.

## Files changed

- `rust/engine/crates/octavius-core/src/reducer/reduce.rs` (four arms only)
- `rust/engine/crates/octavius-app/src/dispatch.rs` (test module only)
- `docs/analysis-output/continuous-programme-2026-12-22/HIST_01_NOOP_POLICY_REPORT.md` (this file)

No commits, no staging, no git mutations; the rest of the working tree was
left untouched.

## Remaining limitations

- The TS mirror still records phantom undo entries for `UPDATE_MARKER`,
  `RENAME_FOLDER` and `UPDATE_UPLOAD` no-ops (see parity consequence above).
- Other arms with the same unconditional-`true` pattern remain outside this
  assignment's scope, e.g. `MoveMarker`, `MoveFileToFolder`, `RemoveFolder`,
  `ClearMarkers`, `ClearUploads`, `SetSelection` (view state), and
  `UpdateSourceMarker`. They were deliberately not changed - HIST-01 named
  exactly four commands.
- `UpdateMarker` with a patch that cannot deserialize (e.g. an invalid
  `color`) is a fail-closed no-op (`false`) in Rust, while TS would spread the
  invalid value into state. This Rust behaviour predates HIST-01; only the
  reported result changed from a misleading `true` to `false`.
- The `octavius-core` run was filtered to `marker` as specified; a full
  workspace test run was not part of this assignment.

## Parity decision (2026-12-22, owner sprint)

**Decision: the TS mirror is not changed; the divergence is a recorded
exception.** Rationale, without a broader investigation:

- The Rust store is authoritative; the TS store is a gated optimistic mirror.
  A phantom frontend undo entry on a no-op is discarded at the next native
  reconcile and cannot corrupt project content (the project is unchanged).
- Editing the shared TS reducer for three no-op arms risks changing editing
  behaviour across the whole frontend for no acceptance gain.
- The four Rust commands now return `false` for no-ops with revision/history
  assertions; TS parity for those arms is tracked as a known limitation, not
  an acceptance failure.

Reopening condition: if the frontend is ever the source of truth for history,
or a user-visible defect is traced to a phantom entry, fix the TS arms with
their own tests.
