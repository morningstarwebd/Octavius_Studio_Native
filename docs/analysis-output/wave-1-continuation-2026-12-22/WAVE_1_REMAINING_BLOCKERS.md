# Wave 1 - Remaining Blockers

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## 1. Blocking Wave 1 completion

| Blocker | Type | Exact condition to clear it |
|---|---|---|
| Shared-file ownership not released | **Process** | The concurrent owner declares completion; a snapshot with per-file SHA-256 is agreed; ownership is reassigned for `dispatch_fenced.rs`, `history.rs`, `keyframes.rs`, `reducer/*`, `time_convert.rs`, `reducer.ts`, `state/core.rs` |
| No Rust↔TS integration harness | **Engineering** | A test driver that runs the fenced command through the TS facade against a real Store and hydrates the mirror - required for the split-to-hydration workflow |
| Canonical command descriptor absent | **Engineering** | Exhaustive `command_semantics` table with no wildcard default |
| Keyframe golden corpus absent | **Engineering** | Fixtures across the three samplers proving equivalence before unification |
| Cross-dissolve cause unknown | **Engineering** | Captured A/B/output frames, alpha, pixel format, colour context; a documented reference equation |

## 2. Environment blockers

| Blocker | Impact |
|---|---|
| Live WebView2 window creation stalls (`HWND=0`) | Live editing/playback workflows cannot be qualified on this host |
| No Windows VM hypervisor; stale MSI | Install/upgrade/uninstall qualification blocked |
| 8 GB RAM | Full playback suite cannot run single-process |

## 3. Verification still owed

- Full TypeScript suite independent re-run (reported 4,153/4,153).
- Audio-session tests independent re-run (track chain executed 6/6).
- Multi-character text-render check (the `"Hi"` → `"I"` fixture change was not independently assessed).
- GPU timing policy (parallel flakes, serialized pass).
- Media lease/GC runtime exercise.
- Recovery project-switch lifecycle.
- Preview/export time agreement.

## 4. What is not blocked

The remaining shell defect set is down to cross-dissolve. The three-representation invariant passes 4/4. The core and app suites pass 341/341 and 294/294 in independent runs. Content duration is now separate from the viewport with the transport refusing an empty timeline.

## 5. Recommended next action

Resolve the ownership handoff first (one owner, one snapshot). Then run the id-mapping integration harness; that single workflow closes CMD-01/CMD-02 identity, HIST-01 identity and the TS bridge group together. Cross-dissolve can be investigated in parallel by a read-only owner using the existing failing test (residual 17.468) without touching production behaviour.
