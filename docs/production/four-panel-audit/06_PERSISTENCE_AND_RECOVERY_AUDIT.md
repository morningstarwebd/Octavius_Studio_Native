# 06 — Persistence and Recovery Audit

Status: completed (persistence/integration workstream). Panel docs 02–05 are produced by
the four panel audits; this document covers project persistence, autosave, crash recovery
and shutdown paths.

## Executive summary

The persistence architecture is layered and, on the whole, carefully engineered:
localStorage session autosave with unreadable-project preservation; native project
files written with a true atomic durable write; VCS recovery snapshots with revision
gating, debounce and max-wait; recovery that runs the publication gate and persists
before mutating live state; and a startup recovery dialog. The confirmed gaps are in
*visibility* and *ordering*, not in the core durability mechanisms: autosave failures
never reach the user, playhead-only movement is not persisted, and a project Save can
race in-flight editing commands. None is a proven data-corruption defect; the
save-ordering race is a real stale-save window.

## Scope and method

Static tracing of every persistence path (TS and Rust), plus reading the existing
tests. No production source was modified. Runtime save/reopen was not executed in
this pass; it is scheduled in the integration phase (document 07) and marked
NOT VERIFIED here where applicable.

## Map of persistence paths (verified)

| Path | Owner | Mechanism | Evidence |
|---|---|---|---|
| Session autosave | TS | `localStorage["acs_project_v1"]`, 800 ms debounce, 5 s max wait, `requestIdleCallback` write, pagehide/visibilitychange flush, failed writes stay pending and retry | `layout/editor-storage.ts:49-76`; `editor.tsx:202-273` |
| Unreadable-project preservation | TS | Copy stored bytes to `acs_project_v1_recovery` before falling back to an empty project; never overwrites an existing recovery copy; if the copy fails, autosave refuses to overwrite the original for the session | `editor-storage.ts:84-99` |
| Load repair | TS | Keeps assets even with dead blob URLs (resolved in place when a native path exists), never deletes clips for dead media, clamps invalid display/trim ranges, normalizes guides/fonts | `editor-storage.ts:101-255` |
| Native project file | Rust | `octavius_project_save` / `_save_current` / `_load` / `_hydrate`; renderer never supplies a path (dialog capability token); bare TS-shaped `Project` JSON | `bridge/native-persistence-client.ts`; `apps/desktop/src-tauri/src/commands/project.rs`; `persistence_ops.rs` |
| Atomic durability | Rust | temp file in target dir → `write_all` → `sync_all` → atomic rename with Windows retry → directory fsync (POSIX) | `rust/engine/crates/octavius-format/src/atomic.rs:45-114` |
| Crash recovery snapshots | Rust+TS | Every 5 s while dirty: revision check, debounce + max-wait, snapshot written under the project session dir; startup scan dialog offers Recover / Discard / dismiss (file preserved) | `navbar.tsx:93-107`; `history/recovery-dialog.tsx`; `apps/desktop/src-tauri/src/commands/vcs.rs:520-619` |
| Recovery integrity | Rust | Candidate path validated against server-derived root (traversal/junction tests exist); decoded snapshot passes `validate_publication_gate`; project persisted before live hydration; session directory only removed after success | `commands/vcs.rs:534-573`; `commands/recovery_paths.rs` (tests) |
| Version saves | Rust+TS | Ctrl+S → VCS `save_version` (committed version snapshot, advances saved-revision) | `navbar.tsx:112-141` |
| Project-switch fence | TS | Context epoch advance + audio-param reset on load/new/hydrate; stale mailbox work cancelled | `native-persistence-client.ts:109-112`; `command-mailbox.ts:239-263` |

Serialized `Project` fields (Rust model `octavius-core/src/model.rs:1067`): sequences,
tracks, clips, effects, transitions, captions, keyframes, markers, ui (incl.
`playheadTime`, scroll, workspace), uploads, folders, mediaAssets, fonts,
keyframesByClip, background, timelineMarkers, globalGrading, masterVolume.

## Findings

### PR-1 (P2, CONFIRMED) — Autosave failures are invisible to the user
`saveProjectToStorage` reports failures only via `console.error`
(`editor-storage.ts:60-63`); the pending edit is correctly retained for retry, but no
UI notice is shown. Native Save failures do surface (`navbar.tsx:186-187`), autosave
does not. A quota-exhausted localStorage (large projects, long sessions) can therefore
fail silently for the rest of the session; the user only discovers it after a crash.
Minimal fix: surface the `ProjectSaveResult` error through `showEditorNotice` once per
failure streak (rate-limited), leaving the retry behavior unchanged.

### PR-2 (P2, STRONGLY SUPPORTED) — Project Save can race in-flight edit commands
`octavius_project_save(_current)` clones and serializes the native store under its
lock (`commands/project.rs:148-161`), but the save IPC is not ordered behind pending
dispatch commands: the command mailbox serializes dispatches among themselves
(`command-mailbox.ts`), while persistence calls invoke directly
(`native-persistence-client.ts`). A Save issued immediately after an edit can persist
the pre-edit state. The next autosave keeps the newer TS state, so the file and the
session can diverge. Not reproduced at runtime; reasoned from the ordering contract.
Minimal fix: route Save through the mailbox as a critical command (or await mailbox
drain before invoking save).

### PR-3 (P3, CONFIRMED) — Playhead-only movement is not persisted
`editor.tsx:246` skips `SET_PLAYHEAD` in the autosave subscription. `ui.playheadTime`
is part of `Project`, so the saved playhead is whatever it was at the last non-playhead
edit. Requirement "workspace and playhead state restored" is therefore only partially
met. This is a deliberate write-storm avoidance, not an accident; a pagehide flush of
the current playhead would close it cheaply.

### PR-4 (P3, CONFIRMED, KNOWN LIMITATION) — localStorage is the autosave substrate
Autosave capacity is bounded by the browser localStorage quota (~5–10 MB). Media is
stored natively/OPFS, so the project JSON is normally small, but embedded font data
and accumulated keyframe/caption data can approach the quota. Failure is handled
(retained pending edit) but not recoverable within the session (see PR-1).
The code documents native autosave-to-file as an explicitly deferred decision
(`native-persistence-client.ts:29-30`).

### PR-5 (P3, CONFIRMED) — Legacy volume migration heuristic is ambiguous
`editor-storage.ts:194-199` converts `details.volume` values in `(0, 2]` by ×100 as a
legacy-scale migration. A project legitimately saved with volume 1.5 (new scale)
would be rewritten to 150 on load. Low impact (volume 1.5% is near-inaudible), but the
migration is not distinguishable from valid new-scale data. Minimal fix: version the
project schema and migrate only when a legacy marker is present.

### PR-6 (Observation, not a defect) — Dual-store migration debt at save time
The native save persists the Rust store; TS-only edits not yet mirrored are
documented migration debt and are never silently merged
(`native-persistence-client.ts:17-30`). Under native authority the facade routes
edits to Rust, so this is expected to be empty in normal operation; the PRA-09
dual-store revert race shows the assumption is not unconditionally true. This is
recorded as a design risk, not a confirmed defect.

## What is verified working

- Atomic, durable project file writes (temp → fsync → rename → dir fsync), with
  Windows sharing-violation retry.
- Bare TS-shaped project JSON interchange; legacy envelope still loads; hydrate
  rejects garbage loudly (`persistence_ops.rs` tests: round-trip, schema mismatch,
  bare shape, hydrate accept/reject, legacy envelope).
- Unreadable stored project is preserved, never overwritten; autosave disables
  itself if preservation fails.
- Recovery snapshot gating (revision, debounce, max wait), path-traversal
  validation, publication gate before hydration, persist-before-publish.
- Project-switch fencing of the command mailbox and audio parameter sync.
- Failed autosave keeps the edit pending and retries on next change/flush/unload.

## Remaining unknowns

- Actual save → close → reopen round trip with a heavy project (integration phase).
- Actual crash (process kill) → recovery dialog → recover flow at runtime.
- Whether any TS-only edit can remain unmirrored at Save time in practice (PR-2).
