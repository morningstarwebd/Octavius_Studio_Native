# Defect — Intermittent preroll lost wakeup: play never promotes (2026-12-01)

**Status:** `FIXED` (2026-12-01) · root cause identified by code inspection · deterministic
regression test proven **failing-before / passing-after** · independent audit **ACCEPT WITH ADVISORIES**
(§5.3) · E2E re-validated on the fixed build (§7).
This is a **new** defect found while running the Phase 3 A/B. It is **not** one of the 14 frozen
correctness fixes and does **not** reopen that closure record.

**Evidence states:** Implemented — yes (§5 ordering fix; §7.3 residual non-transport-bump fix) ·
Unit-tested — yes (2 deterministic wake-up tests + 5 preroll-lifecycle tests; 38/38 worker-clock suite) ·
Contract-tested — yes (waker no-lost-wakeup and preroll-identity tests) · Integration-tested — yes
(desktop `worker_clock_tests`; loop suite in `transport_tests`) · E2E-tested — yes: a 120-attempt
startup matrix on the fixed build started **120/120** (0 stalled, both modes), a 12-attempt final-binary
smoke started **24/24**, and a 30 s loop-enabled sustained run on both clock paths wrapped with zero
pause-at-end restarts (see §7 and `PREVIEW_LOOP_NOOP_DEFECT.md` §6.1) · Independently audited — yes for
§5 and §7.3 (fresh-context read-only audits, both **ACCEPT WITH ADVISORIES**, no code change required;
§5.3 and §7.6) · Deferred — native default-on · Not implemented — none in these fixes.

---

## 1. Symptom

`octavius_playback_play` arms the native preroll and returns `playing:false` (by design). The playback
clock is supposed to promote it within `PREROLL_MAX_WAIT` (500 ms). In a fraction of runs the clock
**never processes the arm at all**, so:

- `transport.playing` stays `false` forever and `transport.sequence` stays at the arm sequence;
- `diag.preroll_ready / preroll_forced / preroll_abandoned` all stay `0` (the preroll loop never ran);
- `diag.clock_ticks` stays `0` (the clock never entered its playing cadence);
- `diag.sched_published` equals the single arm-time publish (the clock never re-published);
- the render worker nevertheless keeps re-presenting the same preroll frame (its gate counts an armed
  preroll as its run condition), producing large, meaningless `frames`/`fps` for the window.

It is **not native-only**: it reproduced in the baseline (canvas) condition as well.

---

## 2. Root cause (code inspection)

Two functions race on the shared `PreviewWaker` generation.

`apps/desktop/src-tauri/src/playback_clock.rs` (paused branch, **pre-fix** line numbers):

```text
201   let armed = state.playback_preroll.lock().clone();   // (A) read run condition #1
202   if let Some(req) = armed { run_playback_preroll(...); continue; }
213   let generation = state.preview_waker.generation();   // (B) snapshot AFTER (A)
216   if !state.playback.lock().transport.playing {        // (C) recheck run condition #2 only
217       state.preview_waker.wait_for_change(generation);
```

`apps/desktop/src-tauri/src/state/transport.rs`:

```text
148   *self.playback_preroll.lock() = Some(PlaybackPreroll { ... });  // arm
157   self.preview_waker.notify();                                   // bump generation
```

The lost-wakeup window is **(A) → (B)**. If `transport_play` arms the preroll **and** notifies between
the armed read (A) and the generation snapshot (B), the clock snapshots the **already-bumped**
generation at (B), re-checks only `playing` at (C) (still `false`), and then blocks on
`wait_for_change(new_generation)`. No further notify arrives, so the armed preroll is never observed and
the clock parks forever. `playing` is re-checked under the generation, but **`playback_preroll` is not**.

The render worker (`preview_loop/render.rs:163-166`) snapshots the generation **before** reading any run
condition and is therefore not affected; the clock had the incorrect ordering.

---

## 3. Reproduction and evidence

All runs are raw-CDP, fresh WebView2 profile, clean 320×240 / 2 s fixture, `OCTAVIUS_PREVIEW_PERF=1`.
Latency is measured from the `octavius_playback_play` call to the first `transport.playing=true`.

| Run | Mode | Result | `clock_ticks` | `preroll_forced` | `sched_published` | Note |
|---|---|---|---:|---:|---:|---|
| native run 1 | native | **stalled** | 0 | 0 | 1 | armed `gen=14`; 245 duplicate presents over ~60 s; reported fps/play-latency invalid |
| native run 90 | native | promoted | 241 | 1 | 66 | forced start at 561 ms |
| baseline run 3 (attempt 1) | baseline | **stalled** | — | — | — | `sawPlaying=false`, `playLatencyMs≈13287`, `frames=2`, `streamSent=386` |
| native run 3 (attempt 1) | native | **stalled** | — | — | — | `sawPlaying=false`, `playLatencyMs≈12939`, 54 duplicate presents |
| native run 4 (attempt 1) | native | **stalled** | — | — | — | `sawPlaying=false`, `playLatencyMs≈12940`, 54 duplicate presents |
| native run 5 (attempt 1/2) | native | **stalled** | — | — | — | `sawPlaying=false`, ~12.9 s each, 53 duplicate presents |

Observed rate in the Phase 3 A/B session: **≈6 stalls in 17 attempts (~35%)**. Stalls occurred in both
conditions, so they do not change the A/B direction once retried, but they are a release blocker for
defaulting native presentation on.

Distinguishing evidence (native run 1): `diag.wake_notify = diag.wake_epoch = 14` (the notify was
delivered) while `preroll_ready/forced/abandoned = 0` and `clock_ticks = 0` — i.e. the clock was
notified but never re-evaluated the armed slot. That is the signature of the window above, not of a
missing notify and not of a blocked renderer.

---

## 4. Relationship to the frozen 14 fixes

- It is **not** T1, R2, R3, D1, D2, D5, D6, D7, A1, R8, R12, T6, T7 or U1. Those stay frozen and
  must not be modified to accommodate this defect.
- The Phase 6 forced-start invariant is **not** violated: when the preroll loop runs, it does promote at
  `PREROLL_MAX_WAIT` (run 90: `preroll_forced=1`). The defect is that the loop can fail to be entered at
  all, which the existing invariant test (`playback_preroll_forces_start_after_the_bounded_wait`) does
  not cover.
- No Phase 6 constant is changed by this record.

---

## 5. Fix (implemented 2026-12-01; independent audit pending)

The parked clock now snapshots the waker generation **before** reading any run condition
(`apps/desktop/src-tauri/src/playback_clock.rs`, `run_parked_playback_clock`):

```text
let generation = state.preview_waker.generation();   // (B) snapshot FIRST
fire_park_boundary_probe();                          // test-only seam (no-op in production)
let armed = state.playback_preroll.lock().clone();   // (A) read run condition #1
if let Some(req) = armed { run_playback_preroll(...); return true; }
if !state.playback.lock().transport.playing {        // (C) recheck run condition #2
    state.preview_waker.wait_for_change(generation);
}
```

This mirrors the render worker (`preview_loop/render.rs:163-166`). Both interleavings are safe:

- **arm after the snapshot** — either the armed read sees it, or the notify moves the generation the
  wait compares against, so `wait_for_change` returns immediately;
- **arm before the snapshot** — the armed read sees it and runs the preroll loop.

`playback_clock_main` now delegates the whole paused branch to this function, so the ordering is
testable. The seam is a `#[cfg(test)]` thread-local probe fired between the snapshot and the armed
read; it is compiled out of production (the call inlines to nothing) and lets a test land the real
`transport_play()` exactly at the former boundary without timing sleeps (the preroll loop's own
bounded wait still applies).

### 5.1 Tests — failing-before proven, passing-after

| Test | Interleaving forced | Before fix | After fix |
|---|---|---|---|
| `paused_clock_observes_a_play_armed_at_the_generation_boundary` | arm+notify between the snapshot and the armed read | **FAIL** — `recv_timeout(5 s)` expires: clock stayed parked (lost wakeup) | **PASS** — preroll observed, `playing=true`, 200.0 ms |
| `paused_clock_observes_a_play_armed_before_the_generation_snapshot` | arm+notify before any read | pass (complementary ordering) | **PASS** — preroll observed, `playing=true`, 250.0 ms |

- The first test bounds the wait with `std::sync::mpsc::recv_timeout`, so the old build **fails**
  instead of hanging the suite. The failing-before run was observed at 5.02 s (`Timeout`); after the
  fix the same test binary ran both tests green in 0.52 s.
- `playback_preroll_forces_start_after_the_bounded_wait` is retained unchanged and still passes.
- Targeted `cargo test --lib` results: **33/33** `worker_clock_tests`, plus
  `waker_wait_returns_immediately_after_notify`, `waker_wakes_parked_waiter`,
  `waker_timed_wait_times_out_and_still_honors_notify`,
  `concurrent_notifies_advance_the_generation_by_one_each`,
  `a_parked_worker_wakes_for_every_concurrent_notify`,
  `preroll_frame_ready_requires_matching_identity_and_window`, and
  `transport_play_arms_a_preroll_behind_preview` — all green.
- `cargo check --lib` (non-test production path, probe compiled out): **exit 0**, two pre-existing
  `private_interfaces` warnings. Build recipe: `LIBCLANG_PATH=…\clang\native`,
  `CARGO_INCREMENTAL=0 RUSTC_BOOTSTRAP=1 RUSTFLAGS="-Zthreads=1 -C debuginfo=0"`, `-j 1`, with the
  GStreamer `bin` on `PATH` to run the test binary.

### 5.2 Scope, line limit, and what is not claimed

- This fix's diff touches only `playback_clock.rs` and `worker_clock_tests.rs`; the surrounding
  working tree holds older uncommitted work from other slices, which this fix does not touch (and the
  directive forbids staging/committing). Within this diff: no change to `PREROLL_MAX_WAIT`, any Phase 6
  constant, native-preview defaults, overlay policy, or renderer scheduling. The 14 frozen
  correctness fixes are untouched.
- `playback_clock.rs` was already **>400 lines at `HEAD` (434 non-blank) and is grandfathered**. This
  surgical fix grows it to **487 non-blank** (510 raw). No new file exceeds 400 and no
  `part_01/part_02` split was created. This is the recorded exception for that growth.
- This fix does **not** claim to explain the native throughput regression. Phase 3 remains
  **KEEP OPT-IN**; default-on still requires a controlled A/B re-measurement (the independent audit is
  now complete).
- E2E re-validation of the fixed build through the raw-CDP harness was **not** run in this slice.

### 5.3 Independent audit (2026-12-01)

A fresh-context, read-only audit reviewed the ordering, the `PreviewWaker` contract, the test seam,
scope, and the line-limit/claim accuracy. **Verdict: ACCEPT WITH ADVISORIES** — no CRITICAL or HIGH
findings, and no code change required for correctness. The advisories are recorded here:

- The fix's own diff touches only `playback_clock.rs` and `worker_clock_tests.rs`; the surrounding
  working tree contains older uncommitted work from other slices. Isolation is by diff, not by commit,
  because the directive forbids staging/committing.
- The secondary wake path (an arm landing **after** the armed read) is covered by the waker contract
  test `waker_wait_returns_immediately_after_notify`, not by a third gate-level probe. Adding a
  probe-after-armed-read test was judged optional and is deferred.
- "No sleeps" describes only the forcing of the race; `run_playback_preroll` still polls to its bounded
  500 ms wait, which is why each test can take ~0.5 s.
- A regression leaves the parked clock thread unjoined; it holds no locks, and the test process exits,
  so this is harmless.
- The audit's one structural concern — the production fast-path
  `if !state.playback.lock().transport.playing && run_parked_playback_clock(..)` possibly holding the
  playback guard while the helper re-locks it — was independently re-verified with a standalone
  `rustc 1.97.1` repro: the left operand's `MutexGuard` is dropped before the right operand executes, so
  the helper's `playback` re-lock and promotion cannot self-deadlock.

The audit explicitly confirmed that native default-on **may not** be reconsidered on the strength of
this fix; Phase 3 remains **KEEP OPT-IN** pending a controlled A/B re-measurement.

---

## 6. Limitations

- Reproduced through the Phase 3 harness, not the packaged GUI. The harness calls
  `octavius_playback_seek` then `octavius_playback_play` in quick succession, which is a realistic
  seek-then-play sequence and widens the window; a UI with slower input still has the same race.
- The defect is timing-dependent; absence in any single run is not evidence of a fix.
- The retained on-disk stall artifact is native run 1 (`p3-native-run1.json`: `clock_ticks=0`,
  `preroll_forced/ready/abandoned=0`, `sched_published=1`, 245 duplicate presents). The other stalled
  attempts in the table were overwritten by their own passing retries and are recorded from the run
  console, not from a preserved JSON.
- The header's original E2E status ("not re-run") was true when the fix was written. §7 supersedes it
  with the fixed-build re-validation, the 120-attempt matrix, and two residual defects that are
  **outside** this fix: a non-transport-bump no-start class and the mark-in/out loop no-op.

---

## 7. Post-fix E2E re-validation and residual defects (2026-12-01)

The fixed binary (`octavius-tauri-shell.exe`, 2026-12-01 16:27:38, 141,041,152 bytes) was re-run
end-to-end with the same raw-CDP harness, fresh WebView2 profile, clean 320×240 / 25 fps / 2000 ms
fixture. No Playwright; CDP only.

### 7.1 The lost wakeup is gone

- **Fixed-build run 1** — 12 seek-then-play attempts per mode: **12/12 started in both modes**, every
  attempt produced a preroll outcome and advancing clock ticks; p50 start latency ≈ 574 ms baseline /
  587 ms native.
- **120-attempt matrix** — 3 runs × 20 attempts per mode:

  | mode | run 1 | run 2 | run 3 | total |
  |---|---:|---:|---:|---:|
  | baseline | 19/20 | 20/20 | 20/20 | **59/60** |
  | native | 19/20 | 18/20 | 20/20 | **57/60** |

  p50 start latency stayed at 581–669 ms (baseline) and 594–615 ms (native).

No attempt reproduced the original signature (`clock_ticks = 0`, all preroll counters `0`, engine
parked on an already-bumped generation). The zero-tick stall class is not observed after the fix.

### 7.2 Four non-starts, two of them measurement artifacts

Of the four non-starts in the matrix (baseline run 1 #1; native run 1 #9; native run 2 #10, #12) only
two are real:

- **Poll-block artifacts (2).** baseline run 1 #1 and native run 2 #10 show large `clockTicksDelta`
  (0→238 and 1376→1544) and a playhead that reaches 2000: the CDP `Runtime.evaluate` stalled 11.9 s /
  14.0 s and the attempt started, played and ended before the poll returned. Not a failure to start.
- **Genuine no-starts (2, both native).** native run 1 #9 and native run 2 #12 show
  `prerollAbandoned +1`, `clockTicksDelta = 0`, `schedPublished` flat and an empty `playCallError`.
  Residual rate: **2/60 native attempts (3.3%), 0/60 baseline.**

### 7.3 Residual mechanism: a non-transport bump clears the arm inside the preroll window

This is **not** the §2 race, which is fixed. The authoritative timeline is native run 2 attempt #12:

```text
11:18:54.281  [DISPATCH] ADD_MEDIA_ASSET ... rev=4->5
11:18:54.308  [DISPATCH] ADD_UPLOAD ... rev=5->6
11:18:54.338  [TRANSPORT] play armed preroll start=300.00ms seq=64 gen=85 rev=7
11:18:54.339  [TICK] worker RUNNING ... preroll_render=true desired=Some(9)
11:18:54.410  [RENDER] req=13 reason=revision ... gen=86 rev=7
11:18:54.440  [TICK] worker parked (run gate closed) ... preroll_render=false
```

The arm is published at `gen=85`. 82 ms later a render-relevant dispatch bump
(`supersede_preview_for_edit` → `bump_preview_generation_locked`, `state/core.rs:671–682`) raises the
generation to `gen=86` — the next render request is already tagged `gen=86`. That function
unconditionally clears the armed slot (`state/core.rs:626  *self.playback_preroll.lock() = None;`)
because every bump is treated as a transport-level supersede. The preroll loop then observes "no arm",
records it as abandoned, and parks — correctly, by its own contract. Nothing re-arms, so the play is
silently dropped before the 500 ms preroll deadline can promote it.

native run 1 #9 is the same shape with `prerollReady` already at 2: readiness was reached, then the arm
was cleared before promotion.

Why it happens at all: the harness dispatches UI/hydrate mirror commands while the preroll is armed
(`ADD_MEDIA_ASSET` / `ADD_UPLOAD` above), and a render-relevant dispatch bump clears the arm. The defect
is the **absence of a compensating re-arm** for a supersede that the transport did not request — not
the abandon itself.

**Fixed (2026-12-01), systemically.** A content edit supersedes the prerolled
*PIXELS*, not the play *INTENT*. Two changes, rather than a compensating re-arm:

1. **Split the generation bump** (`state/core.rs`):
   `advance_preview_generation_locked` only advances the live generation and
   cancels in-flight live work; `bump_preview_generation_locked` calls it and
   additionally clears the armed slot. Only the transport-owned callers
   (pause / stop / seek / newer arm / promotion / project swap / still bump) use
   the clearing variant. `supersede_preview_for_edit` uses the non-clearing one.
2. **Retarget on edit**: `supersede_preview_for_edit` now re-fences an armed
   request at the new generation/revision in place, preserving its `started`
   deadline. `run_playback_preroll` also re-reads the slot every iteration and
   self-heals any identity move it observes; it abandons only when the slot is
   actually gone (i.e. a transport boundary superseded the intent).
   `retarget_playback_preroll` is identity-checked, so a transport clear that
   lands concurrently is never resurrected.

Stale-frame protection is unchanged: `preroll_frame_ready` still requires the
ring frame to match the *current* generation, revision, and frame window
exactly. The bounded `PREROLL_MAX_WAIT` is unchanged.

Regression tests (all green, 38/38 `worker_clock_tests`):

| test | pins |
|---|---|
| `content_edit_supersede_keeps_and_retargets_the_armed_preroll` | edit keeps + re-fences the play |
| `retarget_playback_preroll_re_fences_the_matching_request` | retarget moves identity, keeps deadline |
| `retarget_playback_preroll_ignores_a_stale_identity` | identity check (no resurrection) |
| `playback_preroll_self_heals_an_identity_move_instead_of_abandoning` | loop self-heals |
| `playback_preroll_abandons_only_when_the_slot_is_cleared` | transport boundary still abandons |
| `playback_preroll_abandons_when_the_generation_moves` (pre-existing) | pause still discards |
| `still_generation_bump_invalidates_armed_preroll` (pre-existing) | still bump unchanged |

`bump_still_generation` deliberately still clears the arm; that path is out of
the evidenced scope and unchanged.

### 7.4 Sustained throughput: the "1.33 FPS" collapse was an instrumentation artifact

A controlled 30 s sustained matrix (baseline/native × requested window state) gives:

| mode | requested | verified | published/s | presented/s | presented ÷ published |
|---|---|---|---:|---:|---:|
| baseline | background | foreground at go | 24.5 | — (canvas stream) | — |
| baseline | foreground | background | 26.0 | — | — |
| baseline | minimized | **iconic** | 25.7 | — | — |
| native | background | background | 26.7 | 26.6 | 0.999 |
| native | foreground | foreground at end | 23.8 | 23.8 | 0.999 |
| native | minimized | **iconic** | 26.7 | 26.7 | 1.000 |

Window state was requested with `ShowWindow` and verified with `IsIconic`/`GetForegroundWindow`
(per-run `*-window.txt`). Minimized took reliably in every run; the foreground/background requests did
not always stick, so the load-bearing comparison is minimized versus the rest.

Native is at parity with baseline across every recorded state, and **presents every frame it publishes**
(825/826, 751/752, 804/804). Minimized — the only state reliably applied, and the most occluded — is
the *fastest* native case, so swapchain occlusion/throttling is **not** the cause. The earlier "native
1.33 FPS vs baseline 9.45 FPS" came from a **stopped transport plus the read-and-reset
`preview.achieved_fps_milli` gauge**, not from real throughput.

Instrument caveat: `preview.achieved_fps_milli` is read-and-reset and is also read by other consumers,
so it must not be used as a rate. Counter deltas over wall time are the correct instrument. A
per-media-second rate derived from this fragmented window over-selects pure-play segments and reads
37–47; that number is not a frame rate and is not reported as one.

### 7.5 What this does and does not license

- The fix removes the zero-tick lost-wakeup class and is re-validated end-to-end.
- The §7.3 non-transport-bump no-start class is now fixed (above), and the
  mark-in/out loop no-op is fixed (`PREVIEW_LOOP_NOOP_DEFECT.md`). Both fixes
  are unit- and integration-tested, and re-validated E2E: a fresh 120-attempt
  startup matrix on the fixed build started **120/120** (0 stalled, both modes),
  a 12-attempt final-binary smoke started **24/24**, and a 30 s loop-enabled run
  on **both** clock paths wrapped with **zero** pause-at-end restarts.
- It does **not** demonstrate a throughput improvement; parity with baseline is the finding, and §7.4
  retires an apparent regression rather than claiming a gain. Phase 3's 1.33 / 9.45 FPS figures are
  **superseded** by the sustained measurement in §7.4.
- Native remains **KEEP OPT-IN**. Default-on still requires the controlled A/B
  measurement after these two fixes; neither the fixes nor the parity result
  justify flipping the default.

### 7.6 Independent audit of the retarget / self-heal fix (2026-12-01)

A second fresh-context, read-only audit reviewed the §7.3 generation split, the preroll retarget and
self-heal, lock ordering, resurrection safety, and stale-frame protection. **Verdict: ACCEPT WITH
ADVISORIES** — no CRITICAL/HIGH, and no correctness change required. Confirmed correct: every
transport boundary still clears the arm through the clearing bump; `retarget_playback_preroll` and
`promote_playback_preroll` are identity-checked and cannot resurrect a cleared arm; lock order is
consistently `transport_gate → publish_gate → playback_preroll` with no cycle; the §5 lost-wakeup fix
is ordering-correct; and `preroll_frame_ready` still requires an exact
`(generation, revision, time, window)` match. Advisories (recorded for triage; **not** fixed here):

- **MEDIUM — undo/redo/batch edits still take the clearing path.**
  `octavius_undo` / `octavius_redo` / `octavius_batch_end` / `octavius_batch_cancel` call
  `invalidate_render_caches()`, which calls the clearing `bump_preview_generation_locked()`
  (`state/core.rs:549`) and discards the armed slot (`:637`). The advance/retarget split is applied
  only by `octavius_dispatch` and `dispatch_content` (`commands/dispatch.rs:255`, `:483`), so a Play
  armed within the ≤ `PREROLL_MAX_WAIT` window immediately before an undo/redo/batch close is
  abandoned rather than retargeted. `undo`/`redo` call it unconditionally, even for non-render
  gestures.
- **LOW — `octavius_dispatch` relies on the loop's self-heal, not a direct retarget.**
  `note_preview_content_edit()` (`dispatch.rs:255`) does not advance the generation or retarget the
  arm (`state/core.rs:760-774`); the armed request is re-fenced only when `run_playback_preroll`
  observes the mismatch. Functionally correct, one beat slower than `supersede_preview_for_edit`.
- **LOW — the self-heal test would pass even without `retarget_playback_preroll`.** The mismatch
  branch promotes the clone it read (`playback_clock.rs:114-119`), so
  `playback_preroll_self_heals_an_identity_move_instead_of_abandoning`
  (`tests/worker_clock_tests.rs:719-745`) proves "not abandoned" but not "identity re-fenced"; the
  method itself is covered at `:678-715`, but no test asserts the *loop* invokes retarget.
- **LOW — benign torn identity.** `run_playback_preroll` reads `live_generation` and `live_revision`
  non-atomically (`playback_clock.rs:100-101`); an edit landing between the two reads writes a
  transient `(new_gen, old_rev)` pair that self-heals on the next iteration.
- **LOW — `transport_play` can create a stale-identity arm** when racing an edit
  (`state/transport.rs:113-114` capture vs `:148` write, outside `publish_gate`); likewise resolved
  by self-heal.

### 7.7 Advisory resolution (2026-12-01)

The **MEDIUM** advisory in §7.6 is fixed. `octavius_undo` / `octavius_redo` / `octavius_batch_end` /
`octavius_batch_cancel` now route through the new non-clearing
`AppState::supersede_preview_for_history_restore()` (delegates to `supersede_preview_for_edit`)
instead of `invalidate_render_caches()`. A history restore is a **content** boundary, not a transport
one, so an armed preroll is retargeted at the restored `(generation, revision)` and keeps its original
`started` deadline; a genuinely cleared or superseded request is still never resurrected
(`retarget_playback_preroll` / `promote_playback_preroll` remain identity-checked), and the 500 ms
`PREROLL_MAX_WAIT` deadline is unchanged. Project replacement / import keep the hard clearing path.

Regression coverage: `history_restore_keeps_and_retargets_the_armed_preroll`
(`worker_clock_tests` 39/39). The remaining §7.6 LOW/INFO items are unchanged and benign (loop-level
self-heal, one-beat latency, torn identity); no source change was needed for them.
