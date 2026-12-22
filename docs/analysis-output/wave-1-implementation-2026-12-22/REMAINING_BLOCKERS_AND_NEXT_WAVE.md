# Remaining Blockers and Next Wave

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## 1. Blockers for this wave's completion

| Blocker | Why it blocks | What resolves it |
|---|---|---|
| Concurrent file ownership | `dispatch_fenced.rs`, `dispatch.rs`, `history.rs`, `keyframes.rs`, `reducer/*`, `time_convert.rs`, `engine-core/reducer.ts`, `audio_session.rs`, render crates and `state/core.rs` carry another programme's uncommitted changes. Editing them would overwrite active work. | The other owner declaring their changes complete, then an agreed snapshot with exclusive ownership |
| Cross-dissolve cause | The residual (17.468) could be the blend law, alpha/premultiplication, colour space, timing or the test's equation. Frames were not captured. | A frame-level capture: A, B, output, alpha, pixel format, colour context; then derive the intended equation |
| Id-mapping integration test | Needs the fenced dispatch internals (owned) and a long-running TS/Rust integration harness | Ownership handover + the acceptance workflow in `03_DETAILED_IMPLEMENTATION_PLAN.md` |
| Keyframe golden corpus | `keyframes.rs` is owned; the three samplers must be compared before unification | Ownership handover + corpus fixtures |
| Full TS suite | Not re-run in this pass (time); reported 4,153/4,153 | `pnpm --dir apps/editor-ui test` |
| GPU timing policy | Serialized passes, parallel flakes | A documented policy (serialize the GPU tests or justify a threshold with measurements) |
| Live WebView2 / MSI | Environment - window creation stalls (`HWND=0`), no VM hypervisor, stale MSI | A qualified Windows host and a packaging authorization |

## 2. Defects confirmed and not yet fixed

| Defect | State | Evidence |
|---|---|---|
| Cross-dissolve blend residual | OPEN, defect candidate | `slot_tests.rs:321`, residual 17.468 |
| Canonical command descriptor (per-command policy) | NOT IMPLEMENTED | no `CommandSemantics` symbol |
| Per-command history strategy | NOT IMPLEMENTED | five entry forms remain |
| Keyframe sampler unification | NOT IMPLEMENTED | three samplers |
| `SourceTimeMap` as the single mapping for editing/preview/export | NOT PROVEN | `source_at_ms` remains separate |
| FP16 tolerance telemetry | DEFERRED | implementation report |
| Media leases / GC runtime proof | UNVERIFIED | `blob_registry.rs` exists, not exercised by me |
| Recovery project-switch lifecycle | UNVERIFIED | session open/save/close reported; switch not tested |
| Live editing and installation | BLOCKED | environment |

## 3. Proposed next wave

**Wave 1D - cross-dissolve and parity evidence (small, safe):**
1. Capture the A/B/output frames from the failing test with a temporary instrumentation harness (test-only, no production change).
2. Establish the intended equation for a two-layer cross-dissolve at progress 0.5 including alpha and colour space.
3. Fix whichever side violates it, with the frame fixture as regression.

**Wave 1E - id-mapping integration (after ownership handover):**
the split → reconcile → delete → undo → hydrate workflow, which closes CMD-01/02, HIST-01 identity and the TS bridge group together.

**Wave 2 - media and persistence lifecycle** once Wave 1E is proven: one registry, leases/GC, project lifecycle, recovery switching.

## 4. What must not happen next

- No broad refactor to "finish the unification".
- No enabling VCS to satisfy a test.
- No tolerance loosening for cross-dissolve without the intended equation.
- No deleting or weakening tests.
- No staging or committing without explicit authorization.
