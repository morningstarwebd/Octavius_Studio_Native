# 21 — P2 persistence batch: B2, B3, B4

Status: **B2, B3 and B4 implemented and verified.** B5 (decoder-window capacity) is NOT
started; it requires the instrumentation step the blueprint mandates first (§5). No
commit was made.

## B2 — Surface autosave failure to the user

- **Defect:** a failed autosave was only logged to the console; the user kept editing
  believing they were saved.
- **Change:** `saveProjectToStorage` now publishes every attempt to subscribers
  (`subscribeProjectSaveResult`); a pure `autosaveNoticeFor` maps a result stream to at
  most ONE notice per failure streak and one on recovery. `editor.tsx` subscribes and
  shows "Autosave failed … Retrying" / "Autosave recovered …". The pending-edit retry is
  untouched, and a throwing listener can never break autosave.
- **Files:** `layout/editor-storage.ts`, `editor.tsx`,
  `tests/editor-storage-save-notice.test.ts` (new).
- **Tests:** 2 new (streak mapping `[null,null,failed,null,null,recovered,null]`;
  publication + listener containment). File: 3 passed. Storage group: 11 passed.

## B3 — Persist the playhead on unload

- **Defect:** the playhead is excluded from autosave scheduling (correct: a scrub must
  not write), but it is part of the project JSON, so the final unload flush persisted a
  stale playhead and reopening lost the visible position.
- **Change:** pure `stateToFlushOnUnload(pending, state, lastSavedPlayhead)` decides the
  final flush state; `editor.tsx` tracks the playhead of the last successful save and
  folds the live playhead into `pagehide`/`visibilitychange` flushes. No extra write
  when nothing changed.
- **Files:** `layout/editor-storage.ts`, `editor.tsx`,
  `tests/editor-storage-save-notice.test.ts`.
- **Tests:** 1 new (unchanged playhead → no write; moved playhead → final write; pending
  edit adopts the live playhead; current pending edit unchanged).

## B4 — Version the project schema before migrating

- **Defect:** the 0–2 → 0–200 volume migration ran on every load with a value heuristic,
  so a modern 1.5 % volume was reinterpreted as 150 %.
- **Change:** `PROJECT_SCHEMA_VERSION = 2` (TS factory; Rust `create_empty_project` kept
  in step). The loader runs the volume migration ONLY for version < 2 (missing version =
  legacy) and upgrades the loaded project to version 2, so it can never run twice.
  Version-2 volumes are never reinterpreted.
- **Files:** `engine/engine-core/factories.ts`, `layout/editor-storage.ts`,
  `rust/engine/crates/octavius-core/src/model.rs`, `tests/editor-storage-load.test.ts`.
- **Tests:** 2 new (legacy v1 and unversioned fixtures 1.5 → 150 and schema upgraded;
  v2 fixture 1.5 stays 1.5). File: 10 passed.

## Verification (executed)

| Check | Result |
|---|---|
| Full editor-ui suite (`npm test`) | **4,178 passed, 0 failed, exit 0** |
| `npm run typecheck` | exit 0 (after fixing one cast in the new test) |
| `cargo test -p octavius-core` | **287 passed, 0 failed** |
| `cargo test -p octavius-app` | **276 passed, 0 failed, 1 ignored** + integration binaries |

Honest note: the full suite run happened while the new test still had a type-only cast
error (`tsx` does not typecheck, so runtime results are valid); after the cast fix the
targeted file and the typecheck were rerun green.

## 5. B5 (XP-1) — not started

The blueprint requires instrumentation FIRST: measure how many distinct consumers need
windows simultaneously for a 2-clip same-source timeline and why a third window is
requested while two are live; the deferral message is the evidence. No change should be
made without that measurement. Plan and candidate changes stay as written in document
13 B5.
