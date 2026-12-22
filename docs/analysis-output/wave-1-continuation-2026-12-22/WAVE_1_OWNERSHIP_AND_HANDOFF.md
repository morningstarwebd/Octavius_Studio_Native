# Wave 1 - Ownership and Handoff Decision Record

**Date:** 2026-12-22 · **Branch:** `production-readiness` · **HEAD:** `0402ce46d`
**Decision:** ownership of the shared Wave 1 files has **NOT** been released. This programme stops at that boundary.

## 1. Ownership evidence (captured this session)

Working tree: **68 tracked files modified, 36 untracked, 0 staged, 0 committed.**

| File | Git status | Diff (added/deleted) | SHA-256 (12) | Classification |
|---|---|---|---|---|
| `octavius-app/src/dispatch_fenced.rs` | ` M` | **+160 / -21** (was +26/-21 earlier in the session) | `b5d3aa45e4ad` | **ACTIVELY MODIFIED** - the diff grew while this programme was running |
| `octavius-core/src/history.rs` | ` M` | +58 / -8 | `b2240e6b6995` | Actively modified |
| `octavius-core/src/keyframes.rs` | ` M` | +9 / -10 | `475b5d351b91` | Modified |
| `octavius-core/src/time_convert.rs` | `??` (new) | - | `93ecca83a1ed` | Untracked new file owned by the other programme |
| `engine-core/reducer.ts` | ` M` | +8 / -3 | `6ec74732f3ba` | Modified |
| `state/core.rs` | ` M` | +5 / -3 | `1d63dc12cfce` | Modified |
| `octavius-core/src/reducer/*` | ` M` (6+ files) | - | - | Modified |

## 2. Classification of the changes

| Category | Files |
|---|---|
| Actively being modified | `dispatch_fenced.rs` (diff grew during this session), `reducer/*` |
| Complete and ready for integration - **unverified** | `time_convert.rs` (new, with golden TS test), `history.rs`, `keyframes.rs`, `reducer.ts`, `state/core.rs` |
| Incomplete or blocked | Not determinable from outside; the owner has not published a completion record |
| Superseded | None established |

## 3. Coordination attempt and result

There is no direct channel to the concurrent owner in this session. Per the assignment, ownership is not assumed to have been released. The evidence says the opposite: file contents changed during the session.

## 4. Handoff conditions required before this programme may edit those files

1. The owner declares its Wave 1 changes complete.
2. The working tree is snapshotted: HEAD + per-file SHA-256.
3. Exclusive ownership is reassigned for the specific files.
4. Any unexpected hash change afterwards invalidates the baseline and stops work.

## 5. What this programme did instead

Worked only in files with no external owner (verified `CLEAN` before each edit), and produced this decision record plus the read-only revalidation in `WAVE_1_COMMAND_COMPLETION.md` and `WAVE_1_TIME_HISTORY_KEYFRAME_COMPLETION.md`.

## 6. Files this programme owns and changed

`commands/playback.rs` · `tests/project_io_capability_tests.rs` · `tests/decoder_instrumentation_tests.rs` · `preview_pipeline/tests.rs` · `tests/worker_clock_tests.rs` · earlier: `wire_time.rs`, `octavius-core/src/lib.rs`, `native-content-driver.ts`, `tests/null-envelope-contract.test.ts`.

No other owner's change was reverted, overwritten or attributed to this programme.
