# 15 — Closure Addendum (owner review response)

Date: 2026-12-08. This addendum preserves documents 00–14 and records the focused
closure requested by the owner's review: verify TL-D1 across autosave/restart, establish
the Save ordering contract, record the real save-close-reopen result, and add the missing
P1 remediation plans (now B8/B9 in document 13). Every claim below was checked against
code or executed at runtime before being accepted; the review itself was not trusted
blindly.

## Reviewer claims, verified one by one

| Claim | Check | Outcome |
|---|---|---|
| TL-D1 is a genuine defect (invalid root sequence) | Reducer source + runtime IPC | **UPHELD** (see §1) |
| "Reloading restores the last saved project" may be incompatible with autosave persisting Clear All | Runtime restart test | **CORRECTED** (see §1.3) |
| "Reopening could restore the malformed state" | Runtime restart test | **REFUTED** — the load guard never restores it as the active project |
| TL-D4 lock inconsistency is high priority | Rust reducer + facade source | **UPHELD** |
| TL-D14 persistence authority is consequential | Boot/save source + runtime | **UPHELD** |
| "Critical priority may let Save overtake queued edits" | Mailbox source | **NOT SUPPORTED** by this implementation (FIFO, see §2) |
| Document 13 lacks TL-D1/TL-D4 plans | Document 13 | **UPHELD** — fixed by adding B8/B9 |
| Real save-close-reopen not demonstrated | Runtime test | **PARTIALLY CLOSED** (§4) |

## 1. TL-D1 — root-sequence invariant, verified

### 1.1 Code facts (verified)
- `CLEAR_ALL` (`engine-core/reducer.ts:700-720`) empties `sequences` and keeps
  `rootSequenceId` (spread of `state`).
- `ADD_TRACK` (`:385-388`) returns state unchanged when `sequences[rootSequenceId]` is missing.
- Autosave persists every non-playhead change (`editor.tsx:246` excludes only `SET_PLAYHEAD`).
- Load guard (`editor-storage.ts:107-122`): a stored project whose root sequence is missing
  is treated as unreadable, preserved under the recovery key, and replaced with an empty
  project. It is never restored as the active project.

### 1.2 Runtime evidence (native store, live shell)
```
CLEAR_ALL applied=true -> {tracks:0, sequences:0, rootSequenceId:"6934…"}
ADD_TRACK applied=false -> tracks still 0
SET_FPS  applied=true  -> sequences still 0 (reports success, changes nothing)
```
The native project cannot be configured after Clear All. This confirms the defect at the
authoritative boundary.

### 1.3 Runtime restart evidence (autosave path)
The real 306 832-byte autosaved project was backed up to disk first, the exact
post-Clear-All shape (sequences emptied, rootSequenceId kept) was injected into
`acs_project_v1`, the page was reloaded, and the original bytes were restored afterwards
(verified: 306 832 bytes, 37 clips, recovery key absent again).

```
after restart: active project = fresh empty project (0 clips, 1 sequence, NEW root id)
               malformed state was NOT restored as the active project
```
The reviewer's "could restore the malformed state" is therefore **refuted**. But the
counter-concern is real: the last good autosaved project was overwritten by the
post-Clear-All autosave, so a restart lands on an empty project. With current source the
malformed bytes are additionally preserved under the recovery key; with the served
frontend (see §5 caveat) not even that. In release builds the 5 s VCS recovery snapshot
would also retain the pre-Clear-All state.

Corrected characterisation of TL-D1: **P1** — it bricks the session until reload AND can
lose the last autosaved session state on restart. It does not restore a broken project.

## 2. Save ordering contract (reviewer's mailbox caution)

Checked directly in `command-mailbox.ts:311-346`: `pickNext` always shifts
`discreteQueue[0]`, so the discrete queue is strictly FIFO and a critical Save enqueued
after edits does **not** overtake them. Priority only governs barrier handling;
interactive (P1) slots can overtake normal commands but never an earlier critical barrier
(`canInteractiveOvertake`, `:292-309`), and a critical enqueue raises the barrier epoch so
earlier interactive slots flush first. Consequence: the B1 fix (enqueue Save as critical
on the same mailbox) does provide the required guarantee. The reviewer's caution is a
good question but is not an obstacle for this implementation. Document 13 B1 now records
this with the required deterministic test.

## 3. Boot source-of-truth policy (currently implicit)

Verified from `editor.tsx:95-132`: boot always loads localStorage and calls
`hydrateProject`, so the autosave wins over the native store on every launch; the native
project file is consulted only on explicit Open. Document 13 B7 now separates the policy
decision from its implementation. The measured consequences are in §1.3 and §4.

## 4. Save / close / reopen acceptance

| Path | Result |
|---|---|
| Autosave → restart (valid project) | **VERIFIED**: injected "Restart-Probe" (37 clips) was restored exactly in localStorage AND in the native store after reload (same name, clip count, root sequence id); original bytes restored afterwards |
| Autosave → restart (post-Clear-All state) | **VERIFIED**: not restored; app starts empty (P1 data-loss of the session autosave) |
| Native project file save → close → reopen | **NOT VERIFIED at runtime**: the save path requires a native dialog capability token, which cannot be driven headlessly. Covered by Rust persistence tests instead (`save_project_to_file` atomic write, round trip, legacy envelope, hydrate reject; 317 Rust tests green) |
| Crash recovery dialog | **BLOCKED BY ENVIRONMENT**: VCS disabled in development builds (`VCS_ENABLED=false`) |

## 5. Environment caveat discovered during this closure

The static frontend served at `localhost:3000` (`apps/editor-ui/out`) was built
**2026-12-04**, while `editor-storage.ts` was modified 2026-12-07 and the served bundle
does not contain the recovery-key code. The Rust shell is from today (03:35). IPC/native
results are unaffected (they go through Rust), but UI-layer observations reflect the
older frontend. This is exactly why the recovery key was absent in the §1.3 restart test.
Current source would additionally preserve the malformed bytes; the active-project
outcome is the same. It also means no UI-driven claim in this package should be read as
verifying the current frontend source.

## 6. What changed in the package

- Document 13: B1 now carries the verified FIFO ordering contract; B7 is split into a
  policy decision (B7.1) and implementation (B7.2); **B8** (root-sequence invariant) and
  **B9** (authoritative lock enforcement) were added.
- Documents 00–14 otherwise unchanged.
- This addendum supersedes the TL-D1 wording in documents 04 and 11 wherever they say
  "bricked until reload": the measured behavior is "bricked until reload, and the
  autosaved session can be lost on restart".

## 7. Updated handoff assessment

The package is now a complete implementation handoff for the release blockers: TL-D1
(B8), TL-D4 (B9), TL-D14 (B1/B7), XP-2 (B6), with the secondary P2 backlog mapped to
B2–B5. The remaining NOT VERIFIED items are the native-file save round trip, crash
recovery at runtime, heavy multitrack stress, and UI-driven interaction against the
current frontend source. None of them is claimed as passing anywhere in this package.
