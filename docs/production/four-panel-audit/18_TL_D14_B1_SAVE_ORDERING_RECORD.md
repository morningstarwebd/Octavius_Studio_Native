# 18 — TL-D14 / B1 Save-ordering + B7.1 authority record

Status: **B1 implemented and unit-verified; B7.1 authority policy APPROVED and recorded;
B7.2 inventory recorded.** Open items are listed in §8. No commit was made.

## 1. Defect (verified in source before the fix)

`nativePersistenceClient.saveProject` / `saveCurrentProject` invoked Tauri directly
(`native-persistence-client.ts`), bypassing the `CommandMailbox` that serializes every
editor command in `native-content-driver.ts`. A Save pressed while edits were still
queued could serialize the native store **before** those edits applied, so the saved
file silently missed the newest edits.

## 2. Ordering contract (re-verified, not assumed)

`command-mailbox.ts`: `pickNext` always shifts `discreteQueue[0]` (strict FIFO), so a
critical entry never overtakes earlier normal entries; a critical enqueue raises the
barrier epoch so earlier interactive slots flush first (`canInteractiveOvertake`).
Enqueuing Save as a critical entry therefore guarantees every command dispatched
before it has settled before the save IPC runs. The queue is NOT redesigned here.

## 3. Changes

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts` | `NativeContentRouter.enqueuePersistence(operation)` — enqueues on the shared mailbox with `priority: "critical"`. |
| `apps/editor-ui/src/features/editor/bridge/native-persistence-client.ts` | `PersistenceOrdering` seam; `createNativePersistenceClient(invoke, ordering?)`; `saveProject`/`saveCurrentProject` run through the ordering; the production singleton passes the router's `enqueuePersistence`. Header authority rule updated. |
| `apps/editor-ui/tests/native-save-ordering.test.ts` (new) | 3 tests: FIFO (save waits for an in-flight dispatch, then runs), save is routed through the ordering hook (not direct), a saturated mailbox rejects the Save (never a silent success). |

All three Save entry points (`navbar.tsx` ×2, `useMenuAdoptions.tsx`) inherit the
ordering through this single choke point; no caller changed. No Rust change.

## 4. Deliberately unchanged

- `loadProject` / `newProject` / `hydrateProject` still invoke directly after
  `fenceProjectSwitch()` (epoch advance cancels stale queued commands). Whether they
  should also be mailbox-ordered is a B7.2 semantic decision (should pending edits run
  before, or be discarded by, a project switch?) and is not decided here.
- Autosave stays localStorage (recorded decision, unchanged).

## 5. Executed verification

| Check | Result |
|---|---|
| `node --import tsx --test tests/native-save-ordering.test.ts tests/native-persistence-contract.test.ts tests/command-mailbox.test.ts` | **22 passed, 0 failed** |
| Every test file importing the persistence client / authority hydrate (8 files incl. the new one) | **100 passed, 0 failed** |
| `npm run typecheck` (editor-ui) | exit 0 |

## 6. Known limits

- Save ordering is verified at the unit level. The end-to-end Save with a native dialog
  token remains unverifiable headlessly (recorded already in document 15 §4).
- A Save requested while an undo batch is OPEN is enqueued between the batch's
  commands (the mailbox has no batch-depth notion), so it could serialize a
  mid-gesture state. Reaching it needs a keyboard Save during a held drag. Fixing it
  would require mailbox changes; recorded, not redesigned without evidence.
- Full editor-ui suite: green (4,173 passed) on the 2026-12-08 rerun that closed
  TL-D14; this change's targeted scope was 100 affected tests.

## 7. B7.1 authority policy — APPROVED by the owner (2026-12-08)

| Layer | Authority |
|---|---|
| Boot / session recovery | `localStorage` autosave |
| In-process mutations | Native store |
| Explicit Open | Replaces both TypeScript and native project state |
| Save to project file | Writes authoritative native state |

Owner-approved boundaries: no native boot persistence; no change to existing boot
recovery behavior; root-sequence and recovery-key autosave guards preserved; the
existing TS-to-native reconciliation on Rust decline preserved; the distinction between
boot authority and in-process mutation authority is documented (not treated as
competing sources of truth).

Why option (b) was rejected: the native store and `current_project_path` do not survive
a restart (`AppState::new()`, `current_project_path: Mutex::new(None)`; placeholder
store). "Prefer native truth at boot" would therefore be a new persistence subsystem,
not a correction of the existing one.

## 8. B7.2 authority inventory (who writes what)

| Writer | TS store | Native store | localStorage | Project file |
|---|---|---|---|---|
| Routable editor command (facade) | yes (optimistic) | yes (mirrored, FIFO mailbox) | via autosave effect | no |
| Rust reducer decline | reconciled from native truth | kept | via autosave | no |
| Boot (`editor.tsx`) | LOAD_PROJECT from storage | **hydrate seeds** from storage | read | not consulted |
| Autosave effect | read | no | **write** (guarded) | no |
| Explicit Open | LOAD_PROJECT from file | replaced by `octavius_project_load` | next autosave | read |
| New Project | hydrated from native result | replaced | next autosave | none open |
| Save / Save As | no | read (serialized) | no | **write** (ordered behind mailbox) |
| Agent snapshot restore | hydrated from native | hydrate replaces | next autosave | no |
| VCS restore / recovery | hydrated | hydrate replaces | next autosave | depends on path |

Residual (documented, not changed in this cycle): Open/New/hydrate still invoke directly
after the epoch fence rather than through the mailbox. Changing that alters project-switch
semantics (which pending commands should survive a switch), so it is deferred until it
is designed as its own change with tests. The in-flight-command race at a project switch
is the item to design against.
