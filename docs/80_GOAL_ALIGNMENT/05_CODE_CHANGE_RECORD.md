# Code-change record — removal of the selectable authority mode

This records the one source change made during the goal-alignment audit, using the
eight reporting states required by the engineering standard.

---

## 1. What changed

`apps/editor-ui/src/features/editor/bridge/native-authority.ts` was reduced from 164
lines of mode machinery to a 24-line module with one function:

```ts
import { isNativeShell } from "./native-event-bridge";

export function isNativeAuthority(): boolean {
  return isNativeShell();
}
```

Deleted: the `mirror` / `native-authority` mode enum, `NATIVE_AUTHORITY_DEFAULT`,
`NATIVE_AUTHORITY_QUERY_FLAG`, the `?nativeAuthority=` URL override, the
`window.__octaviusNativeAuthority` console global, memoized override state,
`hasAuthorityOverride()`, `__setAuthorityModeForTests()` and
`__isAuthorityPinnedForTests()`.

Two test files were updated:
- `apps/editor-ui/tests/native-authority-contract.test.ts` — rewritten to prove that
  page-controlled flags can no longer restore a dual-writer mirror.
- `apps/editor-ui/tests/editor-dispatch-facade-contract.test.ts` — one stale comment fixed.

Net diff: **261 deletions, 44 insertions** (3 files).

---

## 2. Why

The packaged app always loads its UI inside Tauri (`tauri.conf.json:8`), so the selectable
mirror mode could never change what an end user experiences. Its only practical effect
was to let a URL parameter or console global put the app back into a two-writer state —
which the untracked security audit in this working tree already lists as finding M-12.

The safety fallback was deliberately kept: with no Tauri host (unit tests, dev server in
a browser), `isNativeAuthority()` returns false so the local store keeps its own real
undo history. That is a degraded fallback, not a product mode, and deleting it would
break editor startup and tests.

---

## 3. Which files

| File | Change |
|---|---|
| `apps/editor-ui/src/features/editor/bridge/native-authority.ts` | mode machinery removed |
| `apps/editor-ui/tests/native-authority-contract.test.ts` | rewritten for the native-only invariant |
| `apps/editor-ui/tests/editor-dispatch-facade-contract.test.ts` | stale comment corrected |
| `docs/80_GOAL_ALIGNMENT/*` | this audit documentation created |
| `Readme.md` | the eight safe doc spots in `01_SAFE_TO_REMOVE.md` corrected |

---

## 4. Architecture rules affected

- **§4 — one owner per persistent property:** reinforced; Rust is the sole writer in the shell.
- **§5 — fail closed, never silently recover into an invalid state:** reinforced; no
  page-controlled path can create a second writer.
- **§9 — backward compatibility:** no persistent schema changed. The only behaviour
  removed is a diagnostic override never intended for end users.
- **§11 — tests prove the architecture:** the removed mode's tests were replaced by
  tests of the native-only invariant, not silently dropped.
- **§14 — UI previews must not be mistaken for committed state:** unchanged; the local
  leg remains a non-undoable optimistic preview.

---

## 5. Tests executed

```powershell
# from apps/editor-ui
node --import tsx --test tests/native-authority-contract.test.ts `
  tests/editor-dispatch-facade-contract.test.ts `
  tests/native-authority-hydrate-contract.test.ts
pnpm typecheck
pnpm test
```

---

## 6. Exact results

**Targeted:** 33 tests, 33 pass, 0 fail. Includes "no page-controlled flag can restore
a dual-writer mirror" and "with no Tauri host the local store stays a self-contained
fallback".

**Typecheck:** clean (`tsc --noEmit`, no diagnostics).

**Full editor-ui suite:** 3,696 tests, 3,691 pass, **5 fail**. The five failures are in
files the change never touched and none of them import `native-authority.ts`:

| Test file | Failure |
|---|---|
| `compare-view-contract.test.ts` | divider draggable assertion |
| `editor-dispatch-authority.test.ts` | two direct-dispatch allow-list counts |
| `frontend-conventions.test.ts` | four `transition-all` usages |
| `native-audio-transport-contract.test.ts` | `followTransport: undefined` arg shape |
| `text-native-dispatch-contract.test.ts` | color-workspace does not import the facade |

They are pre-existing failures recorded here, not regressions from this change.

**Dangling-symbol scan:** no source or test outside the new test imports
`getAuthorityMode`, `NATIVE_AUTHORITY_DEFAULT`, `NATIVE_AUTHORITY_QUERY_FLAG`,
`hasAuthorityOverride` or the test hooks. The only `?nativeAuthority=0` / console flag
strings left in the tree are inside the test that proves they are ignored.

---

## 7. Known limitations

- **Not E2E tested.** No built native app was run; the proof is contract/unit level.
- **No independent audit** was performed by a separate session.
- The five full-suite failures remain open; this change neither caused nor fixed them.
- The README at the time of this record still contained other stale claims listed in
  `01_SAFE_TO_REMOVE.md`; those were documentation-only fixes.
- The stale Rust comment at `runtime/src/pipeline.rs:11-14` was left untouched on purpose.

**State:** Implemented · Unit-tested · Contract-tested. Not integration-tested, not
E2E-tested, not independently audited.

---

## 8. Remaining work

1. Fix the five pre-existing editor-ui test failures in their own scoped changes.
2. Correct the `pipeline.rs:11-14` comment (comment only, no behavior change).
3. Work bucket 2 of this audit (release blockers and correctness gates).
4. Perform the caller audits in bucket 4 before removing anything there.
5. Run the manual acceptance scenarios and record an independent audit before claiming
   the native product is ready.
6. No commit was made; commits need explicit user approval.
