# EA-03 Progress Report — Optimistic Frontend State Surviving Failed Native Dispatch

| Field | Value |
|---|---|
| Implementation | EA-03 (from `docs/Production_Audit/Audit_01.md`) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 06:07:42 +05:30 (IST) |
| Predecessors | EA-01 accepted (test execution pending GStreamer runtime); EA-02 accepted at source level (runtime qualification outstanding) |
| Status | **Implemented · Unit-tested (executed, passing) · Typechecked · Not runtime-qualified** |
| Next step | Awaiting human review before EA-04. EA-04 **not** started. |

## 1. Exact root cause

`apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`, single-command
dispatcher: the local leg applies optimistically first (line 258), then the
native leg settles in three ways:

- **Resolves `false`** (Rust reducer declined): reported **and** reconciled via
  `deps.reconcileDecline?.(command.type)` for render-affecting commands
  (lines 281–292). Correct.
- **Resolves `null`**: no native leg by design (UI-only scope, project-switch
  barrier, off-shell — all gated before/at the native call; see §4). No
  reconciliation needed; semantics unchanged.
- **Rejects** (IPC/transport failure): the `.catch` (old lines 297–301) only
  reported the error and returned `null` — it never called
  `reconcileDecline`. The optimistic local edit therefore stayed on screen
  even though Rust applied nothing. **This was the defect.**

The same omission existed in both batch catch paths of
`mirrorOrderedBatch`: the sequential catch cancelled the native batch with
restore but never reconciled the local mirror, and the `batchCommands`
catch likewise only reported.

## 2. Fix

- Single-command `.catch`: after the existing report (handler or default
  reporter, unchanged), render-affecting commands now call
  `deps.reconcileDecline?.(frozenCommand.type)` — the identical reconciliation
  the `false` path uses. Harmless transport/view types
  (`isRenderAffectingCommand` gate) stay quiet, matching decline handling.
  `.then`/`.catch` exclusivity guarantees at-most-once per dispatch.
- Sequential batch catch: tracks `currentType` (the command whose dispatch
  rejected; hoisted out of the try block) and reconciles once after the
  existing cancel-with-restore + report. The decline path returns earlier
  and never reaches the catch, so no double reconciliation.
- `batchCommands` catch: reconciles once (naming the first routable command)
  after the existing report; the driver has already rolled the native batch
  back before rethrowing.

Preserved: success path (no reconcile, no global refresh introduced),
`false` handling byte-identical, error reporting order/channel, return
semantics (`true`/`false`/`null`), local-first synchronous dispatch.

## 3. Exact changes

2 files, +134 lines, no deletions of behaviour:

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts` (+25) | Reconcile-on-reject in single-command catch (render-affecting gate); `currentType` tracking + reconcile in sequential batch catch; reconcile in `batchCommands` catch |
| `apps/editor-ui/tests/editor-dispatch-facade-contract.test.ts` (+109) | 4 EA-03 regression tests (below) |

No timeline-drag (EA-04) or keyframe-store (EA-05) code touched.

## 4. Path trace (false / null / rejected)

| Path | Native state | Local mirror before fix | After fix |
|---|---|---|---|
| Resolves `true` | Applied | Optimistic = truth | Unchanged, no reconcile |
| Resolves `false`, render-affecting | Declined | Reconciled (existing) | Unchanged |
| Resolves `false`, harmless type | Declined no-op | Quiet (existing) | Unchanged |
| Resolves `null` in-shell | Not sent (UI-only / switch race / bridge gone) | Local-only by design | Unchanged — see remaining paths |
| **Rejects, render-affecting** | **Nothing applied** | **Stale optimistic edit remained** | **Reconciled exactly once (fixed)** |
| Rejects, harmless type | Nothing applied | Stayed (harmless) | Unchanged quiet, matching declines |
| Batch rejects | Native rolled back via cancel | Local legs remained | Reconciled exactly once (fixed, both seams) |

## 5. Tests added

1. `EA-03: a rejected render-affecting dispatch reconciles exactly once` —
   local applied first, outcome `null`, per-call handler receives the error,
   reconcile spy = `["UPDATE_TRANSITION"]` exactly once. (Success case is
   covered by the pre-existing `applied commands and harmless declines never
   reconcile` test; decline case by `a render-affecting decline reconciles…`.)
2. `EA-03: a rejected harmless dispatch reconciles nothing` — `SET_PLAYHEAD`
   reject → no reconcile.
3. `EA-03: a rejected dispatch via the default reporter reconciles exactly once`.
4. `EA-03: a rejected batch dispatch rolls back AND reconciles exactly once` —
   events `begin, dispatch:ADD_TRACK, dispatch:ADD_CLIP, cancel:true`,
   reported once, reconciled `["ADD_CLIP"]` once.

## 6. Attempt log

| # | Attempt | Result |
|---|---|---|
| 1 | Inspect facade + tests + router null semantics + hydrate reconcile | Root cause confirmed at catch (old 297–301); batch catches same omission |
| 2 | Implement single + batch reject reconciliation | Complete (incl. hoisting `currentType` for catch visibility — caught by inspection before compile) |
| 3 | Add 4 regression tests | Complete |
| 4 | `node --import tsx --test tests/editor-dispatch-facade-contract.test.ts` | **31/31 pass, exit 0** (27 pre-existing + 4 new) |
| 5 | `npx tsc --noEmit` (editor-ui) | **exit 0, no errors** |

**Total attempts: 5.**

## 7. Remaining failure paths (recorded, not changed)

1. **Resolved-`null` in-shell** (router returns null for UI-only commands —
   pre-filtered by the facade — project-switch race, or bridge internals
   vanishing between the facade's `isShell()` gate and the invoke): the local
   leg stands with no report and no reconcile. By design for the first two;
   the bridge-gone race is near-impossible (same `getInternals()` check)
   but would leave the same stale-mirror symptom. Not changed here:
   null is the established “no native leg” signal callers already handle,
   and reconciling during a project switch could hydrate mid-replacement.
   Recommend a separate decision if this race is ever observed.
2. **`beginNativeTaskBatch`/`endNativeTaskBatch` catches** only report.
   Those functions apply no local legs themselves (commands inside the
   batch window dispatch through the fixed paths), so no optimistic
   divergence arises from them.
3. **Reconcile itself is best-effort**: the default `reconcileDecline`
   swallows hydrate-import/reconcile failures after reporting inside
   `reconcileNativeDecline`; a failed re-hydrate still leaves the mirror
   stale, but loudly (console error), as before for declines.
4. Batch reconcile names the rejected/first command type only (the
   reconcile API takes a single type string used for logging); the hydrate
   itself is whole-project, so coverage is complete regardless of the label.

## 8. State summary (eight-state rule)

Implemented · Unit-tested: **executed, 31/31 pass incl. 4 new EA-03 tests** ·
Contract-tested: facade contract suite green + `tsc --noEmit` clean ·
Integration-tested: no (no live shell run) · E2E-tested: no ·
Independently audited: no · Deferred: §7 paths · Not implemented: nothing
from the EA-03 brief omitted.

**Stopping here. EA-04 not started, pending review.**
