# EA-05 Progress Report — Keyframe Local State Surviving Failed Native Dispatch

| Field | Value |
|---|---|
| Implementation | EA-05 (from `docs/Production_Audit/Audit_01.md`) — final item of Audit_01 |
| Date | 2026-12-11 |
| Report created | 2026-12-11 06:22:27 +05:30 (IST) |
| Predecessors | EA-01 accepted pending test execution; EA-02 accepted at source level; EA-03 accepted; EA-04 accepted (source-fixed, unit-tested) |
| Status | **Source-fixed · Unit-tested (executed, passing) · Typechecked · Not runtime-qualified** |
| Next step | Awaiting human review; then consolidate EA-01→EA-05 status. No new item started. |

Note: the module lives at `src/features/editor/store/use-keyframe-store.ts`
(brief said `timeline/`).

## 1. Exact root cause

Per-key keyframe edits (add/remove/move/update value/update interpolation)
update the module singleton track optimistically, sync it to the engine store
(`syncToEngine(..., localOnly=true)`), then fire the native leg in
`mirrorKeyframeOp` — whose only outcome handling was:

```ts
if (pending) void pending.catch(reportMirrorError(`keyframe-${leg}`));
```

Outcomes per the actual router contract (`Promise<boolean | null>`):

- **`true`** — applied; optimistic edit correct. ✅ (unchanged)
- **`false`** — Rust reducer declined: silently ignored; rejected edit stayed
  on screen. ❌
- **`null`** — off-shell web local-only (correct to ignore) **or** in-shell
  bridge-gone race (stale edit): indistinguishable in old code, both ignored. ❌ (in-shell case)
- **Rejects** — logged via `reportMirrorError`, but no rollback: stale
  optimistic track remained. ❌

Whole-track ops (handles, presets, paste, disable, clip removal) already
route through the dispatch facade, whose decline/reject reconciliation was
fixed in EA-03 — they were not part of this defect.

## 2. Recovery strategy — previous-track rollback (keyframe-specific)

Chosen over whole-project rehydrate (the EA-03 facade mechanism): the store
owns an exact pre-op track object on every op, so restoring it is surgical,
needs no global refresh, and re-syncs the engine projection through the
existing `syncToEngine(clipId, property, true)` path (including audio-param
sync side effects).

- Each of the 5 per-key call sites passes
  `restore = { previous: <pre-op track>, applied: <optimistic track> }`.
- On failure the handler reports (existing console reporter, unchanged
  channel) and calls `rollbackKeyframeTrack`, which restores `previous`
  into the singleton + `emitChange()` + `syncToEngine(localOnly)` — **only
  if the singleton still holds exactly `applied`** (object identity).

**Rapid-edit safety (requirement 7):** object identity is the version stamp.
Op A installs track T1; op B (same track) installs T2. If A's leg fails late,
`current (T2) !== A.applied (T1)` → stand down, B's edit survives. If B also
fails, B's rollback restores T1 (its `previous`), after which A's identity
check passes and restores T0 — failures unwind in order, successes are
never clobbered. Promise settlement handlers are mutually exclusive, so
rollback runs at most once per failed op.

Null disambiguation: `null` + off-shell → ignored (web contract preserved);
`null` + in-shell → failure → rollback. `false` → rollback. Reject →
report original error verbatim + rollback.

## 3. Exact changes

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/store/use-keyframe-store.ts` (+55/−6) | `isNativeShell` import; `rollbackKeyframeTrack` helper; `mirrorKeyframeOp` gains `restore` param + full outcome handling (true/false/null/reject); 5 per-key call sites pass `{previous, applied}` |
| `apps/editor-ui/tests/keyframe-native-failure-ea05.test.ts` (new) | 6 behavioral EA-05 tests on the K1a fake-shell harness |

Facade and drag-session untouched (EA-03/EA-04 code reused as-is).

## 4. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Inspect store + router contract + K1a harness + gesture batch | Root cause at `mirrorKeyframeOp`; whole-track facade path already EA-03-covered; gesture batch is documented bookkeeping-only (left untouched) |
| 2 | Implement rollback + outcome handling + 5 call sites | Complete |
| 3 | Add 6 EA-05 tests, run file | **6/6 pass** |
| 4 | Regression: K1a dispatch invariant + keyframe-editing + undo-rehydration | **19/19 pass** |
| 5 | `npx tsc --noEmit` | **Failed-compile (test code only):** `rejectFirst` narrowed to `never` (closure assignment invisible to TS) → switched to holder object |
| 6 | Rerun tsc + EA-05 file | **tsc exit 0; 6/6 pass** |

**Total attempts: 6.**

Coverage vs brief: success retains ✅ · `false` restores ✅ · in-shell `null`
restores ✅ · reject restores ✅ · rapid late-failure cannot overwrite newer
success ✅ · at-most-once per failed update (mutually exclusive handlers;
exactly-one report asserted) ✅ · declined remove restores the keyframe ✅
(bonus leg coverage).

## 5. Remaining unhandled/restricted paths

1. **Whole-track ops rely on facade reconcile (EA-03)**: handles/presets/
   paste go through `dispatchEditorCommand(SET_KEYFRAME_TRACK…)`; a decline
   or reject there reconciles via whole-project hydrate (existing mechanism,
   heavier than per-key rollback but pre-existing and correct). Not narrowed
   here per scope (facade untouched).
2. **Gesture-batch envelope failures** (`beginKeyframeEdit`/`endKeyframeEdit`
   native begin/end): documented bookkeeping-only swallowing in
   `native-gesture-batch.ts`; individual per-key legs inside the gesture are
   now each checked, so content divergence is still caught per-op.
3. **Bridge-gone `null` race** semantics mirror EA-03's recorded residual:
   in-shell null is treated as failure (rollback), which is conservative and
   safe; a null caused by teardown mid-flight rolls back an edit Rust may
   not have seen — consistent with authoritative truth, at worst loses an
   edit the user can redo.
4. **Rollback re-sync history**: in mirror (non-authority) mode the rollback
   `syncToEngine` dispatch carries normal history flags (same as the
   original optimistic sync), so undo history shows edit→revert as two
   entries there; under native authority both legs are `skipHistory`.
   Pre-existing symmetry, unchanged.
5. **`addKeyframe` same-time replace**: rollback restores the whole pre-op
   track, including a same-time key the add had replaced — correct, since
   Rust also rejected the replacement.

## 6. State summary (eight-state rule)

Implemented (**source-fixed**) · Unit-tested: **executed, 6/6 new + 19/19
regression pass** · Contract-tested: K1a invariant green + `tsc` clean ·
Integration-tested: no (no live shell) · E2E-tested: no ·
Independently audited: no · Deferred: §5 items 1–2 (existing mechanisms) ·
Not runtime-qualified: **yes — no live-shell keyframe edit was run.**

**Stopping here. No new audit or remediation item started. EA-01→EA-05
consolidation awaits reviewer direction.**
