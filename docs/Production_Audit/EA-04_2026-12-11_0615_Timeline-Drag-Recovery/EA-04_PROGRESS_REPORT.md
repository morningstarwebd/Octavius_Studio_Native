# EA-04 Progress Report — Timeline Drag Mirror Recovery on Native Decline/Reject

| Field | Value |
|---|---|
| Implementation | EA-04 (from `docs/Production_Audit/Audit_01.md`) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 06:15:39 +05:30 (IST) |
| Predecessors | EA-01 accepted pending test execution; EA-02 accepted at source level; EA-03 accepted (31/31 facade tests, tsc clean) |
| Status | **Source-fixed · Unit-tested (executed, passing) · Typechecked · Not runtime-qualified** |
| Next step | Awaiting human review before EA-05. EA-05 **not** started. |

Note: the brief named `bridge/timeline-drag-session.ts`; the module actually
lives at `src/features/editor/timeline/timeline-drag-session.ts`.

## 1. Exact root cause

`mirrorGestureToNative` (timeline-drag-session.ts, old lines 94–114) mirrored
the committed drag directly through `nativeContentRouter` (bypassing the
facade, by design — it owns the begin/end/cancel envelope):

```ts
await nativeContentRouter.batchBegin();
for (const command of commands) await nativeContentRouter.dispatch(command); // result ignored
await nativeContentRouter.batchEnd();
```

- Dispatch resolves **`false`** (Rust reducer declined, e.g. MOVE_CLIP onto a
  missing lane): ignored → loop continues → `batchEnd()` **commits the
  partial batch natively** while the local mirror applied every command.
  No recovery.
- Dispatch resolves **`null`** (router: UI-only command, project-switch
  barrier, or bridge unavailable — `native-content-driver.ts:311,318,327`):
  ignored identically → partial batch committed, no recovery.
- Dispatch **rejects**: the catch cancelled with restore and hydrated from
  Rust truth. This path already worked.

Recovery existed but was exception-only; two of three failure outcomes
resolution-wise bypassed it.

## 2. Layer ownership determination

The drag mirror owns this batch envelope itself (begin → ordered dispatches
→ end/cancel), so recovery belongs in `mirrorGestureToNative`, reusing its
existing catch (cancel-with-restore + `getProject`/`hydrateFromNativeProject`
from Rust truth — the same authoritative mechanism EA-03's facade reconcile
uses). The facade was **not** modified: routing the drag through
`dispatchEditorCommands` would change batch lifecycle semantics (driver-side
`batchCommands` envelope, UI-only filtering) for no benefit, and the brief
forbids facade changes unless strictly necessary. Duplicate-recovery safety:
the result check throws into the single existing catch; the loop unwinds, so
cancel+hydrate run at most once per failed drag, and `batchEnd` is reachable
only when every dispatch resolved `true`.

## 3. Fix

- Each `dispatch` result is now inspected: `applied !== true` throws
  `native drag commit declined/did not apply <TYPE>` into the existing
  catch → report → `batchCancel(true)` → hydrate once. Remaining commands
  are not dispatched after a failure (the batch is being rolled back).
- `batchBegin` resolving `null` needs no explicit check: it is the success
  value off-shell shape, and a bridge-gone begin surfaces as `null`
  dispatch results, which now fail into recovery. `batchEnd` likewise.
- Recovery extraction: `mirrorGestureToNativeWithDeps(commands, deps)`
  exported with injected seams (`DragMirrorDeps`: router subset, getProject,
  hydrate, reportError) — the same seam pattern as `FacadeDeps`. The
  production wrapper `mirrorGestureToNative` keeps the identical call site,
  fire-and-forget behaviour, shell/empty guards, and console.error report.
- Recovery failures (getProject/hydrate throw) remain best-effort-swallowed
  after the original failure is reported — unchanged semantics.

Success path byte-identical lifecycle: begin → dispatches → end, no
recovery, no refresh (requirement 7).

## 4. Exact changes

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts` | Result-checked dispatch loop; `mirrorGestureToNativeWithDeps` + `DragMirrorDeps` seams; wrapper preserved. (`dispatch-facade.ts` diff in tree is EA-03, untouched here.) |
| `apps/editor-ui/tests/timeline-drag-session-contract.test.ts` | 5 behavioral EA-04 tests via injected deps |

No EA-05 (keyframe store) code touched. No facade change.

## 5. Tests added (behavioral, existing node:test harness)

1. Success: events `begin, dispatch×3, end`; no report, no hydrate.
2. `false` on 2nd of 3: `begin, dispatch, dispatch, cancel:true, getProject,
   hydrate`; 3rd command never dispatched; reported once
   (`declined MOVE_CLIP`); hydrated exactly once; **no `batchEnd`**.
3. `null` on 1st: `begin, dispatch, cancel:true, getProject, hydrate`.
4. Reject on 2nd: same cancel+hydrate-once; original error reported verbatim.
5. `batchCancel` itself rejects: hydrate still runs exactly once; cancel
   attempted exactly once; mirror promise resolves (never throws).

Pre-existing D12 source-contract tests unchanged and passing.

## 6. Attempt log

| # | Attempt | Result |
|---|---|---|
| 1 | Inspect drag session lifecycle + router semantics + existing tests | Root cause at old lines 99–101; recovery exception-only |
| 2 | Implement result-checked loop + deps extraction | Complete |
| 3 | Add 5 behavioral tests (first version used top-level await) | — |
| 4 | Run contract test | **Failed-compile:** top-level await unsupported in CJS tsx output → switched to static imports (existing suite style) |
| 5 | Rerun | 1 failure: `null` case — test-fake bug (`next ?? true` coerced null→true), not production code |
| 6 | Fix fake (`idx < length ? results[idx] : true`), rerun | **7/7 pass, exit 0** |
| 7 | `npx tsc --noEmit` (editor-ui) | **exit 0** |

**Total attempts: 7** (2 test-authoring self-corrections, both in test code).

## 7. Remaining unhandled/restricted paths

1. **`batchBegin`/`batchEnd` resolved-`null` ambiguity**: the router returns
   `Promise<null>` as the *success* value for both, so a bridge vanishing
   exactly between the last dispatch and `batchEnd` is indistinguishable
   from success by value. Dispatch-result checks bound the window to that
   single gap; a lost `batchEnd` leaves the Rust batch open until its own
   guards/session ends — recorded, not changed (lifecycle semantics
   preserved per requirement 4/6). A `batchBegin` bridge-loss surfaces via
   `null` dispatch results and recovers.
2. **Recovery best-effort**: if `getProject`/hydrate fails after a failed
   commit, the mirror stays stale but the original failure is reported
   (unchanged from pre-fix throw path).
3. **`batchCancel(true)` after a failed `batchBegin`** (begin rejected):
   cancel issued without a confirmed open batch — pre-existing catch
   behaviour, Rust-side depth guards make it safe; unchanged.
4. Direct-router callers elsewhere (non-drag) may share the ignored-result
   pattern; out of EA-04 scope, not audited here.

## 8. State summary (eight-state rule)

Implemented (**source-fixed**) · Unit-tested: **executed, 7/7 pass incl. 5 new
behavioral tests** · Contract-tested: D12 source contracts still green +
`tsc --noEmit` clean · Integration-tested: no (no live shell/drag) ·
E2E-tested: no · Independently audited: no · Deferred: §7 paths ·
Not runtime-qualified: **yes — no live drag against the native shell was run.**

**Stopping here. EA-05 not started, pending review.**
