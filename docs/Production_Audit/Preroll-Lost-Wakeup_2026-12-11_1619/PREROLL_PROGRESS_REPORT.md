# Preroll Lost-Wakeup — Revalidation Report

| Field | Value |
|---|---|
| Defect | Intermittent preroll lost wakeup: armed playback never promotes (historical ~6/17 in Phase 3 A/B baseline session, 2026-12-01 — **not** a current measurement) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 16:19:14 +05:30 (IST) |
| Status | **Already fixed in HEAD · No further source change justified · Tests compiled-only this session (execution blocked) · Not runtime-qualified by this session** |
| Next step | Awaiting review. No other task started. |

## Headline correction to the task premise

The task states no regression test or accepted fix has been recorded. Current
source contradicts that: the fix, its deterministic regression tests, a
second residual-defect fix (§7.3 retarget split), two independent audits,
and E2E re-validation (120/120 startup matrix) are all recorded in
`docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`
and present in HEAD (verified: `run_parked_playback_clock` ordering and both
boundary tests exist in `HEAD:playback_clock.rs` / `HEAD:worker_clock_tests.rs`).
This session revalidated the current implementation end-to-end (below),
found no remaining lost-wakeup window, and therefore made **no source
change** — per the smallest-correction rule, there was no defect left to
correct. The historical ~6/17 rate is a 2026-12-01 baseline-session figure,
not a current measurement, and is not claimed as one.

## 1. Current lifecycle and synchronization trace

```text
transport_play (state/transport.rs:142,178,187)
  bump_preview_generation()          → notify (waker gen+1, live token replaced+set)
  capture (generation, revision)     :143-144
  slot = Some(PlaybackPreroll{...})  :178   ← write BEFORE final notify
  preview_waker.notify()             :187

playback clock main loop (playback_clock.rs:396-407)
  if !playing && run_parked_playback_clock()
    generation = waker.generation()        :285  ← snapshot FIRST
    [test probe]                           :288
    armed = playback_preroll.clone()       :293
    if Some → run_playback_preroll()       :295
    if !playing → wait_for_change(gen)     :300-301  (same snapshot)
  → continue; next iteration re-snapshots

run_playback_preroll (:169-228), 8 ms poll, bounded PREROLL_MAX_WAIT
  slot gone           → abandoned (transport boundary owns intent)
  identity mismatch   → retarget_playback_preroll (identity-checked, :204)
  ring frame ready    → promote_playback_preroll (identity-checked, :218)
  deadline elapsed    → forced promote (identity-checked, :224)

promote (state/core.rs:751-761): transport_gate → slot==expected? consume → transport_play_prepared
```

Render worker park uses the identical rule: snapshot `:209` before
`cfg/transport/preroll_render` reads `:210-212`, wait `:275`. Rebuilder
snapshot `:129` before `rebuild_due` `:130`. Warmer intentionally polls
(25 ms `wait_for_change_timeout` after drain, snapshot taken at the wait
call) — a notify during its drain costs ≤25 ms, never a permanent park.

## 2. Every PreviewWaker generation read/write/compare (audited)

| Site | Operation | Ordering vs condition |
|---|---|---|
| `waker.rs:36-56` | `notify`: single-lock `wrapping_add(1)` then `notify_all` | Atomic RMW (earlier two-lock form could advance by 1 for 2 notifies — fixed in waker itself) |
| `waker.rs:60-62` | `generation()` snapshot | — |
| `waker.rs:67-72` | `wait_for_change`: lock, `while gen==last` condvar wait | Notify-after-check returns immediately |
| `playback_clock.rs:285/293/300` | snapshot → armed read → playing recheck → wait | **Correct (the fix)** |
| `preview_loop/render.rs:209-212/275` | snapshot → cfg/transport/preroll reads → wait | Correct |
| `warmer_and_rebuilder.rs:78-81` | drain → snapshot-at-wait, 25 ms timeout | Poll by design; bounded delay only |
| `warmer_and_rebuilder.rs:129-140` | snapshot → `rebuild_due` → timed wait | Correct |
| Notify writers: `transport.rs:187`; `core.rs:704` (bump), `:799` (edit supersede), `:854` (content edit), `:908` (still bump); `historical_preview.rs:194` | All slot mutations precede their notify (see §3) | Correct |

`preview_generation` (separate counter) writers are exclusively the bump
family in `state/core.rs` (`advance_preview_generation_locked:663`,
`bump_preview_generation_locked:696`, still bump `:884`); readers compare
for equality against armed/promotion identities — identity-checked at
`retarget_playback_preroll` (`core.rs:734`) and `promote_playback_preroll`
(`:755`), so a stale clone can neither re-fence nor promote.

## 3. Exact original interleaving, and why each current interleaving is safe

**Original (pre-fix) lost wakeup:** clock read `armed=None` (A), then
`transport_play` armed + notified, then clock snapshotted the
already-bumped generation (B), rechecked only `playing` (still false), and
waited for a change that had already happened. Parked forever; notify
delivered (`wake_notify=14`) but never observed.

**Current safety, per interleaving:**

| Interleaving | Outcome |
|---|---|
| Arm (slot+notify) before snapshot | Armed read sees `Some` → preroll loop |
| Arm between snapshot and armed read | Armed read sees `Some` (probe test pins this) |
| Arm after armed read, before wait | Notify moved gen past snapshot → `wait_for_change` returns immediately; next iteration processes arm |
| Arm during bump-notify→slot-write gap (`transport.rs:142→178`) | Early bump notify may be consumed with `None` observed, but final notify at `:187` follows the slot write and wakes the next wait — no loss |
| Concurrent edit/seek modifying gen/revision while armed | Slot retargeted in place (bump `:699-702`, edit `:792-795`, still `:903-906`), each followed by notify; preroll loop also self-heals identity drift (`playback_clock.rs:186-205`) |
| Pause/stop/seek/step/mirror racing promotion | `clear_armed_preroll()` under transport intent, then bump+notify (all 6 callers, `transport.rs:301/351/441/529/646/683`); loop observes empty slot → abandoned; promote no-ops on identity mismatch. No resurrection: retarget/promote are identity-checked |
| Arm capturing stale identity (edit between capture `:143` and write `:178`) | Slot written with old gen/rev; preroll loop's first iteration retargets to live identity before any readiness/promotion decision |
| Repeated/duplicate notifies, duplicate play | Generation is monotonic compare-only; redundant play early-returns (`transport.rs:109-120`); promotion consumes slot exactly once under `transport_gate` |
| Teardown/unmount | No dedicated preroll teardown: writer threads are app-lifetime; slot/generation are plain state with no parked-with-lock invariant (parked clock holds no locks while waiting) |

No remaining window was found: every park site snapshots before reading its
run condition, and every slot mutation is followed by a notify from the
same thread before it can be slept through.

## 4. Files changed and why

**None.** Production source already contains the narrow fix (snapshot-first
ordering in `run_parked_playback_clock`, extracted for testability, plus
cfg(test) boundary probe) and the §7.3 retarget split. `git diff` on
`playback_clock.rs`, `waker.rs`, `state/transport.rs` is empty this session.
(Worktree-only diffs in `worker_clock_tests.rs` (+5/−4) pre-date this task
and were not touched.)

## 5. Regression tests and execution status

Existing deterministic coverage in current source (all verified present):

| Test | Covers |
|---|---|
| `paused_clock_observes_a_play_armed_at_the_generation_boundary` (`worker_clock_tests.rs:1021`) | **Exact lost-wakeup interleaving** via cfg(test) probe armed between snapshot and armed read; bounded by `recv_timeout(5s)` so regression fails instead of hanging |
| `paused_clock_observes_a_play_armed_before_the_generation_snapshot` (`:1065`) | Complementary ordering (arm before snapshot) |
| `playback_preroll_forces_start_after_the_bounded_wait` (`:975`) | Bounded promotion invariant |
| `playback_preroll_self_heals_an_identity_move_instead_of_abandoning` (`:924`), `..._abandons_only_when_the_slot_is_cleared` (`:954`) | Generation race / cancellation racing promotion |
| `retarget_playback_preroll_re_fences_the_matching_request` (`:883`), `..._ignores_a_stale_identity` (`:901`) | Wakeup vs newer generation; no resurrection |
| `content_edit_supersede_keeps_and_retargets_the_armed_preroll` (`:789`), `history_restore_...` (`:836`) | Concurrent invalidation/history restore keep intent |
| `waker_wait_returns_immediately_after_notify` (`preview_pipeline/tests.rs:1891`), `waker_wakes_parked_waiter` (`:2025`), `concurrent_notifies_advance_the_generation_by_one_each` (`:2049`), `a_parked_worker_wakes_for_every_concurrent_notify` (`:2073`), `waker_timed_wait_...` (`:2107`) | Repeated/concurrent notifications; secondary wake path (arm after armed-read) at contract level |

**This session:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib paused_clock`
— test binary **compiled** (exit-compiled, same 419 pre-existing warnings),
execution **blocked**: `STATUS_DLL_NOT_FOUND (0xc0000135)` (missing
GStreamer DLLs, known machine blocker). Per instructions: recorded, not
retried, environment not repaired. The doc's recorded failing-before /
passing-after evidence (2026-12-01, §5.1) stands as the execution record for
these tests; this session claims compiled-only.

## 6. Residual risks and unverified lifecycle cases

Recorded LOW advisories from the defect doc's independent audits (§5.3,
§7.6), re-checked benign in current source:

- **Secondary wake path** (arm after armed-read) is covered by the waker
  contract test, not a gate-level probe-after-armed-read test. The
  snapshot-first invariant makes the interleaving safe by construction
  (§3 table); a dedicated probe test remains optional future coverage, not
  a live defect. Not added: execution is blocked here, so a new test could
  only be compiled-not-executed this session.
- **Torn identity read** in preroll loop (`generation` then `revision`,
  `:184-185`): a concurrent edit can yield a transient mismatched pair;
  self-heals next iteration (≤8 ms poll); promotion remains identity-checked.
- **Stale-identity arm** from concurrent edit during `transport_play`
  capture→write: self-heals on first preroll iteration (§3).
- Historical-preview freeze polls every tick (8 ms sleep loop) instead of
  parking — bounded, no lost wakeup.
- Waker generation `wrapping_add` exhaustion (2⁶⁴ notifies) is theoretical
  and shared by design with `preview_generation`; not a practical window.
- No live-shell play/pause/seek race run performed this session; runtime
  qualification rests on the doc's 2026-12-01 E2E matrix, not new evidence.

## 7. Qualification status

| Label | Status |
|---|---|
| Source-fixed | **Yes — pre-existing in HEAD** (snapshot-first ordering + retarget split; verified this session, no change made) |
| Unit-tested | **Compiled-only this session** (execution blocked, `STATUS_DLL_NOT_FOUND`); executed record stands from 2026-12-01 (38–39/39 worker-clock + waker suites, failing-before/passing-after) |
| Runtime-qualified | **No (this session)** — no new runtime run; historical E2E in defect doc §5/§7 not re-executed |
| Release-qualified | **No** |

**Stopping here. No other task started.**
