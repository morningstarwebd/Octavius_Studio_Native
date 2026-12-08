# 19 — TL-D14 / B7.2 Project-switch barrier (Open / New / hydrate)

Status: **implemented and unit-verified**. Completes the TL-D14 design items except
those listed in §6. No commit was made.

## 1. Defect class (verified in source before the fix)

A project switch replaces BOTH stores, but the switch IPC bypassed the native command
mailbox and the TS store only swapped afterwards:

- `loadProject` / `newProject` / `hydrateProject` invoked Tauri directly (after a
  `fenceProjectSwitch()` epoch advance), so an **in-flight** command could interleave
  with the store replacement at the Rust boundary (arrival order, not intent order).
- Between "native store replaced" and "TS store hydrated" the UI still shows the
  outgoing project. Any command dispatched in that window is built from outgoing
  state but executes against the incoming project.
- Queued entries from the old epoch were cancelled at the switch, but their TS legs
  had already applied; and the drain loop can start the next queued entry
  synchronously before the caller's post-load hydration runs, so epoch cancellation
  alone does not close the window.

## 2. Contract (the design decision)

1. **Before the switch:** every command already accepted by the mailbox runs first.
   The switch IPC is one critical FIFO entry (`enqueuePersistence`), so it can never
   overtake earlier work and an in-flight command always settles before the store is
   replaced. (This deliberately keeps the status quo *fence* at request time for
   queued-but-not-started entries: they are cancelled, because a switch abandons the
   outgoing project. Their TS legs are replaced by the hydration, so no divergence
   survives a successful switch.)
2. **During the switch:** new editor dispatches are REFUSED, not queued, at both the
   facade (before the local leg) and the content router (direct gesture callers).
   Rationale: they carry outgoing-project intent; the UI re-renders from the incoming
   project when the switch lands.
3. **Completion:** the barrier stays up until `hydrateFromNativeProject` has brought
   the TS store to native truth; its epoch fence cancels any straggler that bypassed
   the barrier.
4. **Failure:** the barrier clears in `finally`; a failed load leaves the project
   unchanged (the Rust command errors before `replace_project`).
5. **Open undo batch:** safe. `Store::replace_project` resets Rust `batch_depth` and
   drops the batch snapshot, so a later `batchEnd`/`batchCancel` is a guarded no-op.

## 3. Changes

| File | Change |
|---|---|
| `bridge/project-switch.ts` (new) | Depth-counted barrier: `runProjectSwitch(transition)`, `isProjectSwitchInProgress()`. Contract documented in the header. |
| `bridge/native-persistence-client.ts` | `loadProject` / `newProject` / `hydrateProject` run through the mailbox ordering (fence kept). |
| `bridge/dispatch-facade.ts` | Single- and multi-command dispatchers refuse while a switch is in progress (before the local leg). |
| `bridge/native-content-driver.ts` | `dispatch` refuses direct sends during a switch (`null` = no native leg). |
| `navbar.tsx` | `handleOpen` wraps load + hydration in `runProjectSwitch`. |
| `ai/runtime/agent-tasks.ts` | Snapshot restore wraps native hydrate + TS hydration in `runProjectSwitch`. |
| `tests/project-switch-barrier.test.ts` (new) | 6 tests: refusal/resume, barrier on failure, mailbox ordering behind an in-flight command, router-level refusal, switch between an open batch's commands and its close, straggler cancelled by the completion fence. |

## 4. Executed verification

| Check | Result |
|---|---|
| `node --import tsx --test tests/project-switch-barrier.test.ts` | **6 passed, 0 failed** |
| All test files touching the changed modules (30 files) | **359 passed, 0 failed** |
| `npm run typecheck` (editor-ui) | exit 0 |

## 5. Deliberately unchanged

- Mailbox internals (no redesign; the barrier composes with its FIFO/epoch contract).
- Native cross-launch persistence (B7.1 policy: none).
- The fence at switch request time (queued entries stay cancelled).
- `getProject` stays a direct read (reads do not mutate the store).

## 6. Known limits / not verified

- **Runtime acceptance of Open is blocked by the dialog capability token** (recorded
  since document 15 §4). The barrier is frontend logic, verified by unit tests.
- Full editor-ui suite: **4,173 passed, 0 failed** (2026-12-08 rerun; this change's
  targeted scope was 30 affected files).
- The barrier is process-global: a command from a non-editor subsystem that bypasses
  both the facade and the router is out of its reach (none identified in source).
- Files already over the 400-line limit (`dispatch-facade.ts`, `native-content-driver.ts`)
  grew slightly; no extraction was done (unrelated refactor).
