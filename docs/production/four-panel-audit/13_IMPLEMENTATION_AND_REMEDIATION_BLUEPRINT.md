# 13 — Implementation and Remediation Blueprint

Each item is implementation-ready: exact location, minimal change, risks, required
tests, acceptance. Status vocabulary: *reasoned from code* (no experiment),
*validated with tests*, *validated experimentally*, *implemented*. Nothing in this
audit was implemented (audit-only boundary), EXCEPT B8 (TL-D1) and B9 (TL-D4), which
were implemented and verified afterwards (documents 16 and 17), and B1 (TL-D14 Save
ordering), implemented and unit-verified in document 18; B1's ordering contract was
verified in code (document 15), and B7's authority policy awaits owner sign-off.

## Ordering principle

Dependency order, not severity order: save-ordering (PR-2) before any persistence
polish, because it can lose the newest edit; visibility (PR-1) next; then capacity
(XP-1); the D3D crash (XP-2) is an independent hardware workstream that must not
gate the others.

## B1 — Order project Save behind in-flight commands (PR-2)

- Files: `apps/editor-ui/src/features/editor/bridge/native-persistence-client.ts`,
  `bridge/command-mailbox.ts` (or `native-content-driver.ts`), callers
  `navbar.tsx` (`handleSave`, `handleSaveAs`), `menu-adoption/useMenuAdoptions.tsx`.
- Change: wrap the `octavius_project_save(_current)` invocations in
  `mailbox.enqueue(..., { priority: "critical" })` (or expose a
  `flushMailbox(): Promise<void>` and await it before invoking save). No Rust change.
- Ordering contract (verified in `command-mailbox.ts:311-346`, not assumed): the
  discrete queue is strictly FIFO — `pickNext` always shifts `discreteQueue[0]`, so a
  critical Save enqueued after ordinary edits does NOT overtake them; priority only
  decides barrier handling. P1 interactive slots CAN overtake normal commands but
  never an earlier critical barrier (`canInteractiveOvertake`, `:292-309`), and a
  critical enqueue raises the barrier epoch, so earlier interactive slots are flushed
  first. Therefore enqueuing Save as critical on the same mailbox guarantees: every
  command dispatched before Save has settled (applied or rejected) before the store is
  serialized.
- Residual requirement: if a command was rejected, the save must not silently persist
  a divergent mirror; the rejection must be reconciled (B9/B7) before or during save.
- State/concurrency: guarantees all previously enqueued dispatches have settled
  before the store is cloned for serialization.
- Risks: a save queued behind a slow batch waits; that is correct. Rejection on
  mailbox saturation must surface as a Save error, never a silent success.
- Tests: mailbox unit test that a critical persistence op runs after queued normal
  ops (FIFO, not priority-preemptive); a deterministic ordering test that queues
  several edits and immediately requests Save, then asserts the saved payload
  contains the final accepted state; a bridge test asserting the save call is
  enqueued, not direct.
- Acceptance: with N dispatches pending, Save observes the store after all N settle.

## B2 — Surface autosave failure to the user (PR-1)

- Files: `layout/editor-storage.ts` (add an optional error listener),
  `editor.tsx` (subscribe, call `showEditorNotice` rate-limited).
- Change: on the first failed autosave of a streak, show one notice
  ("Autosave failed — your latest edits are not saved" ) and one when it recovers.
  Keep the pending-edit retry untouched.
- Risks: notice spam during quota exhaustion; rate-limit by streak state.
- Tests: unit test on `commitPendingSave` unchanged; a small test for
  streak-to-notice mapping.
- Acceptance: a simulated quota failure produces exactly one user-visible notice.

## B3 — Persist the playhead on unload (PR-3)

- Files: `editor.tsx` autosave effect.
- Change: on `pagehide`/`visibilitychange`, write the current `ui.playheadTime`
  into the pending state before the final synchronous save (or allow the last
  `SET_PLAYHEAD` to update `pendingState` without scheduling a save).
- Risks: none material; the write stays idle/debounced for normal edits.
- Tests: reducer-level test that a playhead-only change flushes on pagehide.
- Acceptance: reopening restores the last visible playhead (±1 frame).

## B4 — Version the project schema for migrations (PR-5)

- Files: `layout/editor-storage.ts`, `engine/engine-core` project type,
  `octavius-core/src/model.rs` (`version` field already exists).
- Change: bump `Project.version` when writing; run the volume migration only for
  unversioned/legacy payloads.
- Risks: old files have version 1 default; define the legacy boundary explicitly.
- Tests: load a legacy fixture (volume 1.5) → 150; load a new-version fixture
  (volume 1.5) → unchanged.
- Acceptance: no new-scale value is ever reinterpreted.

## B5 — Reduce decoder-window capacity pressure (XP-1)

**Status 2026-12-08 (document 23):** measured. Cause: served windows were never
evictable, so a full pool deferred every later consumer forever. Idle eviction (2 s,
active windows protected) implemented; 112 lib + 12 integration tests green. Sustained
multi-source shell stress remains for Priority 5.

- Files: `rust/export/crates/decoder/src/gstreamer_provider.rs` (window pool),
  `apps/editor-ui/src/features/editor/player/native-preview-*` (priming requests).
- First step (required before any change): instrument how many distinct
  consumers need windows simultaneously for a 2-clip same-source timeline, and why
  a third window is requested while two are live. The deferral message is the
  evidence that the pool is saturated by design.
- Candidate minimal changes, in order of risk:
  1. Prefetch/prime requests yield instead of competing with visible consumers.
  2. Window sharing across consumers of the same source when the cursor can serve
     both (the post-PRA-09 alias model already permits one cursor for many keys).
- Constraint: must not weaken frame freshness or generation checks; no redesign of
  the handover mechanism (PRA-09 accepted).
- Tests: decoder integration test with two consumers of one source asserting no
  deferral for the visible consumer; existing 10-test file must stay green.
- Acceptance: multi-clip playback shows no `capacity-exhausted` deferral for the
  visible clip and no warming-timeout empty layer.

## B6 — Hardware-decoder crash (XP-2) as its own workstream

- This is the documented pre-existing GStreamer/D3D teardown crash. No speculative
  mitigation should ship in production. Recommended next actions: capture a crash
  dump for the `igd12dxva64.dll` fault, test window teardown ordering under
  software fallback, and decide a product policy (e.g. automatic decode fallback
  after a crash) with explicit evidence. Out of scope tonight; tracked separately.

**Status 2026-12-08 (document 22):** teardown-ordering hypothesis tested and refuted
(session 20); crash-marker + rank-demotion fallback implemented in the real startup
path and runtime-verified over five rebuilt-shell sessions. Verdict:
IMPLEMENTED — FALLBACK VERIFIED — DRIVER DEFECT UNRESOLVED. The driver crash itself
cannot be fixed in this repository.

## B7 — Authority contract: decision, then implementation

### B7.1 Decision (must be made before code) — DECIDED 2026-12-08
The current policy is **implicit and total**: boot always reads localStorage and pushes it into the
native store (`editor.tsx:95-132`), so the session autosave wins over the native store on every
launch, and the native project file is only consulted on explicit Open. Two consequences are
verified: a valid autosave restores correctly (runtime round trip), and a cleared/invalid autosave
causes boot to start empty and then overwrite the native store with that empty project.
The decision to record: (a) keep localStorage as the boot winner (status quo, simplest, but the
native store is never the source of truth at boot), or (b) prefer native truth when a native
project exists and only fall back to localStorage. Whichever is chosen must be written down as a
policy before implementing.

**DECIDED (owner, 2026-12-08): (a), recorded explicitly.** Boot/session recovery = localStorage;
in-process mutations = native store; explicit Open replaces both; Save writes native truth.
The native store does not survive a restart (`current_project_path` starts None), so (b) would be
a new persistence subsystem, not a correction. See document 18 §7-§8. No behavior change.

### B7.2 Implementation plan (after the decision)
- Identify every path that mutates the native store without the TS mirror (recovery, open, VCS
  restore already hydrate; direct IPC paths do not). Any solution must preserve "one owner per
  property" and the hydrate-on-gesture contract.
- Add a barrier for Save/Open/hydrate (see B1) and a reconcile-on-divergence check for
  locally-declined commands (see B9).
- Regression tests must include the PRA-09 dual-store revert race and the boot-overwrite
  scenario measured in document 15.

**Status 2026-12-08:** implemented for Open/New/hydrate (document 19): switch IPCs are
mailbox-ordered, dispatches are refused while the switch window is open, stragglers are
cancelled by the completion fence, and the open-batch interaction is safe. Save ordering is
document 18. The writer inventory is document 18 §8.

## B8 — Restore the project root-sequence invariant (TL-D1)

- Files: `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts`
  (`CLEAR_ALL` case), `rust/engine/crates/octavius-core/src/reducer/reduce.rs`
  (ClearAll parity), `menu-adoption/adoption-dialogs.tsx`, `timeline/header.tsx`
  (New Project entry), optionally `layout/editor-storage.ts` (autosave guard).
- Current behavior (runtime-verified): `CLEAR_ALL` keeps `rootSequenceId` but empties
  `sequences`; afterwards `ADD_TRACK` is declined (false) in the native store, and
  `SET_FPS` reports success while changing nothing. The project cannot be configured
  until reload.
- Desired behavior: Clear All/New Project atomically yields a valid empty project
  (one root sequence, default V1/A1 tracks) in both stores.
- Minimal change: in `CLEAR_ALL`, set `sequences: { [rootSequenceId]: createEmptySequence(rootSequenceId) }`
  and recreate the default track pair (or dispatch the existing project-reset command).
  Route the New Project menu through `nativePersistenceClient.newProject()` so TS
  hydrates from native truth. Mirror the same invariant in the Rust reducer.
- Belt-and-braces: `saveProjectToStorage` may refuse to persist a project whose
  `sequences[rootSequenceId]` is missing (same refusal mechanism as the unreadable
  project guard), so a future invalid state can never overwrite the last good autosave.
- State/concurrency: no new owner; the sequence stays owned by the project.
- Required tests:
  1. Unit: `CLEAR_ALL` then `ADD_TRACK`/`SET_FPS`/`SET_CANVAS` apply, in TS **and** Rust.
  2. Restart acceptance (the exact scenario requested): project with clips/tracks →
     Clear All → autosave completes → terminate → reopen → the project must be valid
     and usable; repeat with New Project.
  3. Storage: an invalid project is never written over a valid autosave.
- Acceptance: after Clear All, editing works immediately and a restart never returns
  an unusable project.

## B9 — Enforce track locks at the authoritative mutation boundary (TL-D4)

- Files: `rust/engine/crates/octavius-core/src/reducer/clips.rs` (and track/keyframe/
  transition reducers), `engine-core/reducer.ts` (complete the guard set),
  `bridge/dispatch-facade.ts` (compare local vs native outcome),
  `panels/source-monitor-edit.ts` (ripple planner scope), `timeline/timeline-overwrite.ts`.
- Current behavior (verified): the TS reducer guards only some mutations; the Rust
  reducer has no lock checks; the facade mirrors every routable command to Rust even
  when the local reducer declined, so Rust applies it and the next hydrate resurrects
  the change.
- Required invariant: a locked track's content cannot be modified through ANY entry
  point (timeline, source monitor, ripple, overwrite, split, move, trim, paste,
  keyframes, transitions, track removal).
- Minimal change:
  1. One `track_is_locked(project, track_id)` guard applied to every mutating arm of the
     Rust reducer (authoritative boundary).
  2. The same guard completed in the TS reducer.
  3. The facade compares the local result with the native result for mutating
     commands: if local declined but native applied (or vice versa), it must
     reconcile from authoritative truth and report, never stay silent.
  4. Planners (ripple/overwrite) skip locked tracks and report the skipped scope.
- Required tests: a cross-panel lock contract suite covering Timeline, Source Monitor
  Insert/Overwrite, ripple, split, move, trim, paste and transitions; Rust reducer
  parity tests; a facade test for the declined-local/applied-native case.
- Acceptance: every attempt to mutate a locked track is rejected consistently in both
  stores, with a visible result for the caller.
