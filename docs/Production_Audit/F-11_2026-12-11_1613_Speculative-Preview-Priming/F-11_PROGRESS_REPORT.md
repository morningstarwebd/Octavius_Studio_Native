# F-11 Progress Report — Speculative Preview Priming (Implemented but Disabled)

| Field | Value |
|---|---|
| Implementation | F-11 (investigation with conditional remediation authority) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 16:13:02 +05:30 (IST) |
| Status | **Investigation complete · Priming left DISABLED · No source change justified · Not runtime-qualified** |
| Next step | Awaiting review. Activation requires the evidence/fixes in §9; no further finding started. |

## 1. Original finding and whether it remains valid

Original: speculative preview priming is implemented but disabled; the governor
cannot resolve decode-bound scenes.

**Remains valid, with the mechanism split clarified:**

- Speculative prime **rendering** (Stage C) is implemented and disabled by
  compile-time constant `SPECULATIVE_PRIME_ENABLED = false`
  (`preview_loop/render.rs:8-11`, gate at `:1762`). R3 comment, verbatim
  intent: *"disabled until it can be proven not to consume frames live
  playback needs or cache incomplete results… re-enabled behind measurement."*
- Separate background **decode** warming is enabled and active
  (`preview_decode_warmer`, `preview_loop/warmer_and_rebuilder.rs:23`).
  Audit_03 already drew this distinction; it still holds.
- "Governor cannot resolve decode-bound scenes" is **by design, not a
  defect**: the governor's cost model deliberately excludes decode
  (`preview_pipeline/timing.rs:137-146`) because shrinking the raster cannot
  speed source-rate decode. A decode-bound frame correctly produces *Hold*.

## 2. Actual scheduling and priming implementation

Two distinct mechanisms, often conflated under "priming":

### A. Decode warmer (ENABLED, separate thread)

- Render worker publishes warm requests (`WarmRequestQueue::push`,
  `rust/engine/crates/octavius-playback/src/scene/warming.rs:72`): clip-specific
  provider keys, 100 ms bucketing, 250 ms per-key cooldown, dedup scan,
  hard queue limit 64 with oldest-drop (`:43`, `:104-106`).
- Warmer thread (`warmer_and_rebuilder.rs:23-88`) drains requests and calls
  **non-consuming** `prime_for_consumer(provider_key, time_ms)` on the
  clip's own decoder cursor (`:66`). Historical note in-file (:14-19): the
  old consuming `get_frame` warmer starved the path it warmed (provider lock
  held across multi-second waits; stream buffer drop-lated ahead of the
  live tick) — that failure mode was already found and removed.
- Targets: next ~3 frames (`WARM_AHEAD_FRAMES`), clip tails
  (`WARM_TAIL_FRAMES`), transition incoming sides (`WARM_TRANSITION_LEAD_FRAMES=6`).

### B. Speculative prime rendering (DISABLED, render worker inline)

1. **Creation:** after the current frame is already published, the render
   worker builds a `WorkRequest` (elapsed vs frame budget, cache probes for
   ahead/warm keys under one `frame_cache` hold, starved flags from
   underrun/hold streaks) and calls pure `plan_preview_work`
   (`render.rs:1762-1804`, `preview_scheduler.rs:102-143`).
2. **Targets:** at most ONE frame (`MAX_PRIMED_FRAMES=1`): look-ahead
   `target+1`, or warm-transition frame within 4 frames past target
   outranking look-ahead. Never past timeline tail.
3. **Distinguished from required work:** runs only if current render
   finished within half its window (`remaining*2 >= budget`), pipeline not
   starved (`live_underrun_streak==0 && hold_streak==0`), `!lead_collapsed`.
   Prime result is **cache-insert only** — never publishes to the ring,
   never writes the scheduler's desired frame (`preview_scheduler.rs:12-18`).
4. **Execution:** same worker thread, same `PreviewRenderContext`
   (live-nonblocking fetch, `render.rs:105`), same snapshot, exact rational
   prime time (`compute_time_for_frame_rate`, `:1810`), generation-scoped
   cancel token `live_cancel_flag()` (`:540`, `:1828`).
5. **Storage/reuse:** `state.live_cache_insert(...)` under one
   `frame_cache` hold checking generation+revision atomically
   (`state/core.rs:1102-1118`) into the bounded `FrameCache`
   (60 entries / 128 MiB byte budget, FIFO eviction,
   `frame_cache.rs:123,140`). Reuse happens only when a later iteration
   legitimately requests that exact key (cache-hit publish, `render.rs:707`).
6. **Cancellation/invalidation:** every transport/content transition bumps
   `preview_generation` and replaces+sets the previous live token
   (`state/core.rs:663-677`); in-flight prime returns `Ok(None)` at the next
   stage boundary (counted `prime-cancelled`), and any completed prime
   fails the era check at insert (counted `prime-superseded`). Pause/seek/
   stop/edit therefore abandon pending primes by construction, and a primed
   frame can never be *published* stale — worst case it is never inserted.
7. **Why disabled:** R3 (see §1). This investigation confirms the caution
   was warranted (§5, blockers 1–2) and adds a third (§5, blocker 3).

## 3. Why priming (render) is disabled

`SPECULATIVE_PRIME_ENABLED = false` (`render.rs:11`). The block is retained
so it can be re-enabled behind measurement. No runtime flag/env override
exists; flipping the constant is the only switch.

## 4. Bottleneck evidence and measurement limitations

Instrumentation exists and is real: per-stage `PreviewTiming`
(snapshot/eval/decode with fetch/alloc/upload sub-spans/effects/transition/
composite/grading/readback/scale/queue/frame-total, `timing.rs:9-72`),
`resolution_sensitive_us()` cost model, perf counters
(`render.scene.*`, `render-loop.prime-*`, live-underrun counters).

Historical captures in-repo
(`docs/30_PREVIEW_PERFORMANCE/.../PREVIEW_PLAYBACK_PERFORMANCE_PHASE_STATUS.md`
§3) show **regime-dependent limiters, no single bottleneck**:

| Regime | Measured limiter |
|---|---|
| Decodable 320×240 live GUI | composite/raster (~15–18 ms p50), decode ~3.4 ms |
| Decodable headless release | raster-dominated scene; fetch cheap except cold-spawn spikes |
| 4K / heavy AV1 running app | **decode-bound**: fetch 1.6–4.2 s, repeated held-underrun, restarts=19/pushed=433/consumed=4 |

Delivery/deadline gate was never the limiter in those captures
(Present-only decisions, zero drop/hold counters).

**Limitation, stated plainly:** no runtime capture on the *current* source
was taken for F-11 (none was authorized), and no capture isolates stalls to
a class prime *rendering* would cure. Bottleneck classification for current
builds therefore remains **unverified**; §4 relies on historical captures
plus source-level cost attribution (timing fields), not new measurements.

## 5. Safety and resource-budget analysis

### Established safe (source-proven)

| Contract | Evidence |
|---|---|
| Cannot publish stale/speculative frames directly | Cache-insert only; visibility only via later exact-key request (`preview_scheduler.rs:12-18`, `render.rs:1754-1760`) |
| Cannot insert into a moved era | Atomic generation+revision check under the cache hold (`state/core.rs:1102-1118`); superseded counted |
| Seek/pause/stop/edit abandon in-flight prime | Generation bump replaces+sets token (`state/core.rs:667-670`); `Ok(None)` → `prime-cancelled` |
| Bounded work per iteration | 1 prime; half-window budget rule; starved/lead-collapsed exclusion; tail exclusion (`preview_scheduler.rs:102-143`) |
| Bounded memory | FrameCache byte+count budgets with FIFO eviction (`frame_cache.rs:415-425`) |
| No duplicate raster work | Ahead/warm cache probes before planning (`render.rs:1770-1791`); same-thread execution means no concurrent duplicate with live path |
| Decode warming bounded + non-consuming | Queue 64, dedup, cooldown; `prime_for_consumer` on own thread (`warming.rs:72-107`) |

### Blockers — why activation is NOT demonstrably safe today

1. **Incomplete-result caching (concrete source defect in disabled code).**
   The prime block drains and *discards* the completeness signals —
   `let _ = render_ctx.take_fetch_failures(); let _ = render_ctx.take_live_underruns();`
   (`render.rs:1837-1838`) — then inserts any `Ok(Some(frame))`. The live
   path rejects exactly these cases before publish: hard fetch failure
   (`:1240`), live underrun (`:1272`), empty composite (`:1316`). With the
   live context non-blocking, a prime render against a not-yet-decoded
   source can yield a hole/black composite; cached under the prime key, a
   later cache-hit publishes it with no completeness revalidation (`:707`).
   This is the R3 "cache incomplete results" hazard, still present verbatim.
2. **Foreground delay on the shared render thread.** Prime runs
   synchronously on the render worker after publish. Entry is budget-gated
   (≤half window used), but prime *duration* is not budget-bounded — only
   generation cancellation at stage boundaries stops it, and generation
   does not bump per frame in steady playback. Warm-transition primes are
   by design the most expensive frames (blend + decode both sides;
   multi-hundred-ms frames concentrate there per `timing.rs:25-28`).
   A long prime occupies the worker past the next tick, delaying the next
   *required* frame — speculative work taking resources from the frame the
   user is waiting to see. Unproven safe under sustained load.
3. **Does not address decode-bound scenes (the finding's premise fails).**
   `plan_preview_work` returns `Current` when starved or when the current
   render consumed >half the window — precisely the decode-bound
   iterations. Enabling prime rendering cannot cure decode-bound stalls;
   the enabled decode warmer already primes decoder cursors off-thread.
   The governor likewise correctly refuses to treat decode as
   resolution-sensitive. There is no measured regime in which prime
   rendering is the missing remedy.

## 6. Whether any source changes were justified

**No.** The remediation boundary requires the mechanism to be *demonstrably
safe* before activation; blockers 1–2 fail that test and blocker 3 removes
the presumed benefit for the named (decode-bound) case. Per instructions:
priming remains disabled, governor unchanged, no speculative edits to
disabled code (a completeness-guard patch inside an unreachable block would
change no runtime behavior and still leave blockers 2–3). No files changed
for F-11.

## 7. Exact files changed

**None (production or test).** This report + master addendum only.
(`preview_loop/warmer_and_rebuilder.rs` shows as modified in the worktree
from the previously accepted F-03 work — untouched by F-11.)

## 8. Focused tests and execution results

| # | Attempt | Result |
|---|---|---|
| 1 | Trace scheduler/prime block/render ctx/cache insert/cancel token/governor/timing/decode warmer | Complete; blockers 1–3 established from source (§5) |
| 2 | `cargo test -p octavius-tauri-shell --lib preview_scheduler` (filter) | **Compiled only** — test binary built (419 pre-existing warnings), execution blocked: `STATUS_DLL_NOT_FOUND (0xc0000135)` missing GStreamer DLLs (known machine blocker; not retried, environment not repaired). Covers the 5 pure `preview_scheduler` plan tests + governor tests in the same binary at compile level |
| 3 | `cargo test -p octavius-playback --lib frame_cache` | **Executed: 19/19 pass** (byte-budget/count eviction bounds) |
| 4 | `cargo test -p octavius-playback --lib warm` | **Executed: 4 pass / 1 fail.** Relevant: `warm_request_queue_dedupes_drains_and_stays_bounded` ✓, warm-policy coverage ✓×2. Failure is `shared_policy_reuses_a_warm_device_without_cold_init` — unrelated GPU warm-device policy test, consistent with previously verified pre-existing playback GPU-policy failures (stash A/B on record); not a warm-queue result |

Coverage vs §5 ask: foreground priority — source-proven (plan rules +
same-thread-after-publish), test compiled-only (#2); cancellation after
seek/generation — source-proven (token replacement + atomic era insert),
test compiled-only (#2, state cache tests in same binary); bounded work/
memory — executed (#3, #4 bought); reuse of valid primed frame —
source-proven path, no executed prime-specific test claims made;
no-duplicate decode — source-proven (cache probes, dedup queue executed #4);
pause/stop/teardown — source-proven via generation bump (transport
callers), no executed test claimed.

## 9. Remaining risks and evidence required before activation

Before `SPECULATIVE_PRIME_ENABLED` may be flipped, all of:

1. **Completeness gate in prime path:** insert only when no hard fetch
   failure, zero live underruns, and non-empty composite — mirroring live
   guards (`render.rs:1240/1272/1316`) — with a regression test proving an
   incomplete prime is never cached. (Fix is small; still requires the
   runtime evidence below before enablement.)
2. **Foreground-latency bound:** measurement (current source, live shell)
   showing prime duration cannot delay the next required frame beyond
   budget — or a design keeping prime off the render thread (out of F-11
   scope; redesign requires separate authorization).
3. **Bottleneck capture on current source** attributing stalls to a class
   prime rendering cures, in a regime where the plan actually fires
   (healthy, ≤half-window iterations with first-underrun jitter). Decode-
   bound captures do not qualify (blocker 3).
4. Executed (not compiled-only) shell tests for scheduler/cache-insert
   paths — requires restoring the missing GStreamer runtime DLLs, a
   separate environment task.

Residual risks while disabled: none from prime rendering (unreachable).
Decode-bound preview stalls (heavy/4K/AV1) remain a decoder-throughput
ceiling, already documented; neither governor nor prime rendering is a
remedy for them.

## 10. Qualification status

| Label | Status |
|---|---|
| Source-fixed | **No** — no source change made or justified; disabling retained deliberately |
| Unit-tested | **Executed** (octavius-playback cache/warm: 22 pass, 1 unrelated pre-existing fail) and **compiled-only** (shell scheduler/governor/cache tests: `STATUS_DLL_NOT_FOUND`) |
| Runtime-qualified | **No** — no runtime capture taken or claimed |
| Release-qualified | **No** |

**Stopping here. No further finding started, pending review.**
