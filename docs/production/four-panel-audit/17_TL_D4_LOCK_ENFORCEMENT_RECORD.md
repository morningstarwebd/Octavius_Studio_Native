# 17 — TL-D4 / B9 Implementation Record (Track-lock enforcement)

Status: **implemented, unit-verified on both reducers**; runtime acceptance and the
full-suite results are recorded in §5–§6. No commit was made.

## 1. Defect (verified before the fix)

A locked track was not reliably locked:

- Rust reducer: **zero** lock checks in any mutating arm. The only check in the whole
  engine was `timeline_ops::overwrite_clip` (`timeline_ops.rs:153-154`).
- TS reducer: guards in a subset of cases (`trackIsLocked`/`clipIsLocked`,
  `reducer.ts:355-366`, 12 uses).
- The dispatch facade applies the command locally and then mirrors it to Rust
  **unconditionally** for routable commands (`dispatch-facade.ts:231` then `:247`), so a
  TS-declined edit was still applied natively and resurrected by the next hydrate.
- Store-local paste (`dispatch.rs`) bypassed the reducer entirely.

## 2. Policy (single invariant, both sides)

A locked track's **content** cannot be mutated. Deliberately still allowed:
`UPDATE_TRACK` (the lock toggle itself must work or a track could never be
unlocked), selection/transport/view/marker/upload/folder/font commands, `CLEAR_ALL`
(explicit whole-project reset, unguarded in TS too), segment-cache bookkeeping, and
`RIPPLE_DELETE` (already honours locks via its explicit scope with dedicated tests).

Link groups are treated as a unit: if any companion of a targeted clip sits on a
locked track, the command is refused (deletes/splits cascade across the group).

## 3. Changes

| File | Change |
|---|---|
| `rust/engine/crates/octavius-core/src/reducer/locks.rs` (new) | `locked_content_target(project, cmd)` resolves direct clip targets, link-group companions, transition endpoints and explicit track targets; `reduce()` rejects the command before any mutation. 4 unit tests. |
| `rust/engine/crates/octavius-core/src/reducer/reduce.rs` | Guard at the top of `reduce()`; `locks` module use. |
| `rust/engine/crates/octavius-core/src/reducer/mod.rs` | Declares `locks`. |
| `rust/engine/crates/octavius-app/src/dispatch.rs` | Store-local paste refuses a locked source lane (it would otherwise report success and select phantom ids). 1 new test. |
| `apps/editor-ui/src/features/editor/engine/engine-core/locked-content.ts` (new) | TS mirror of the resolver over the 91-variant TS union, same policy. |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | Guard at the top of `reducer()`. |
| `apps/editor-ui/src/features/editor/panels/source-monitor-edit.ts` | Ripple split/shift planners accept an optional track-lock predicate and skip locked tracks. |
| `apps/editor-ui/src/features/editor/panels/source-monitor-controller.ts` | Passes the live lock predicate into both planners. |
| `apps/editor-ui/src/features/editor/timeline/timeline-overwrite.ts` | Skips a locked moving lane and any neighbour link group containing a locked member. |
| `apps/editor-ui/tests/locked-track-authority.test.ts` (new) | 6 tests: reducer families, linked companion, allowed operations, unlocked control, Source ripple planners, overwrite link group. |

The TS command union is a subset of the Rust one (91 vs the full Rust enum), so mask
and keyframe-move commands are guarded only on the Rust side; the TS guard covers every
TS variant that can mutate track content.

## 4. Parity table (both tests assert the same scenarios)

Blocked: MOVE, SPLIT, TRIM, DELETE, UPDATE, EFFECT, LINK, LABEL, KEYFRAME TRACK, MASK
(Rust), ADD CLIP, REMOVE TRACK, ROLL (Rust), SLIP/SLIDE (Rust), PASTE (Rust store path).
Allowed: UPDATE_TRACK unlock, SELECTION, PLAYHEAD, ZOOM, FPS, ADD TRACK, RIPPLE_DELETE.

## 5. Executed verification

| Command | Result |
|---|---|
| `cargo test -p octavius-core … locks::` | 4 passed, 0 failed |
| `cargo test -p octavius-core` (full) | **287 passed, 0 failed** |
| `node --import tsx --test tests/locked-track-authority.test.ts` | 6 passed, 0 failed |
| `npm run typecheck` (editor-ui) | exit 0 |
| `npm test` (editor-ui, full) | see §6 |
| `cargo test -p octavius-app` (paste test + full crate) | see §6 |
| Runtime acceptance (rebuilt shell) | see §6 |

## 6. Results from execution

| Check | Result |
|---|---|
| `cargo test -p octavius-app` (full crate) | **276 passed, 0 failed, 1 ignored**; integration binaries 11 + 7 + 1 + 2 + 2 passed; exit 0 |
| `npm run typecheck` (editor-ui) | exit 0, no errors |
| `npm test` (editor-ui, full) | **VERIFIED (rerun 2026-12-08): 4,173 passed, 0 failed, exit 0.** The first full run after TL-D4 found exactly 1 failure: `locked-track-enforcement.test.ts` created a transition on an already-locked track as setup, which the accepted lock policy correctly refuses; classified as an outdated setup expectation and fixed by creating the transition before locking (the test's intent is unchanged). |
| Runtime acceptance (rebuilt shell, IPC) | **PASSED**: lock V1 → `MOVE_CLIP`, `SPLIT_CLIP`, `TRIM_CLIP`, `DELETE_CLIP`, `APPLY_EFFECT`, `REMOVE_TRACK` all returned **false**, clip unchanged (0–1000), track intact; unlock → move and split applied, final clips 400–700 and 700–1400 |

The interrupted full suite caught one real robustness defect before it was stopped:
`lockedContentTarget` assumed `state.clips`/`state.tracks` exist, but the reducer is
also called with intentionally partial states (keyframe batch tests). The guard now
degrades like the rest of the reducer (`clips ?? {}`, `tracks ?? {}`) and the failing
test file passes again (13/13 in the two affected files).

## 7. Remaining limitations

- The facade outcome comparison (TL-D4 part 3) is satisfied structurally: both
  reducers now enforce the same mapping, and the existing facade decline path already
  reports a Rust `false` and reconciles from native truth. A dedicated
  locked-decline facade test was not added (the generic decline path is tested).
- TS command union is a subset of Rust's; the Rust-only variants are guarded natively.
- The paste guard covers the native store-local path; the TS clipboard path relies on
  the reducer guard at ADD_CLIP.
- Full editor-ui suite: **green** (4,173 passed) on the 2026-12-08 rerun that closed
  TL-D14.

## 8. Process-safety incident (must be carried forward)

While stopping the interrupted suite, a process filter matched two unrelated npm wrapper
processes from another project (`D:\Modivation`, vite dev/preview) and stopped them. Their
vite servers survived, but this was still a mistake. **Future agents must verify process
ownership and parent-child relationships before terminating anything** — never filter
only by executable name or a generic command-line pattern.
