# Defect — Mark-in/out loop is a no-op on the desktop clock path (2026-12-01)

**Status:** `FIXED` (2026-12-01) — systemic fix in the engine position model and the desktop clock's
end detection. See §5. Found while measuring sustained native-preview throughput; it is **not** one of
the 14 frozen correctness fixes, changes no Phase 6 constant, and does not reopen this slice's
transport-reliability work. It is adjacent to, but distinct from, the preroll lost-wakeup defect
(`PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`).

**Evidence states:** Reproduced — yes (raw-CDP sustained harness, both clock paths) · Root cause —
code inspection, exact lines cited (§2) · Fix — yes (§5) · Unit-tested — yes (18/18 engine loop tests;
36/36 desktop `transport_tests`) · Integration-tested — yes (`transport_tests` loop suite) · E2E — yes:
sustained 30 s loop-enabled run on **both** clock paths, zero pause-at-end restarts (§6.1) ·
Independent audit — performed 2026-12-01: **ACCEPT WITH ADVISORIES** for the engine loop model
(§7) · Frontend rAF anchor — fixed in the follow-up slice (§5.1) · Not implemented — nothing in this fix.

---

## 1. Symptom

`octavius_playback_set_loop({ enabled: true, inMs: 0, outMs: 1600 })` is accepted and echoed back in
the transport, but playback ignores it:

- on a 2000 ms clip, playback does not wrap at 1600 ms;
- it runs to the content end (2000 ms), then **pause-at-end fires** and `transport.playing` becomes
  `false`;
- a 30 s window therefore records 11–12 `autoRestarts`, every one at `playheadMs=2000`, instead of
  continuous wrapped playback.

The harness field `loopWrapsObserved` was counting these restart jumps to 0, not real mark-in/out
wraps.

---

## 2. Root cause (code inspection)

Two independent reasons, both on the desktop clock path. Either one alone would break looping.

### 2.1 The clock samples a position function with no loop wrap

`apps/desktop/src-tauri/src/playback_clock.rs` derives the playhead from
`PlaybackEngine::current_playhead_ms(upper)`:

```text
engine.rs:262   pub fn current_playhead_ms(&self, upper_ms: f64) -> f64 {
engine.rs:263       self.current_raw_playhead_ms()
engine.rs:264           .max(0.0)
engine.rs:265           .min(upper_ms.max(0.0))
engine.rs:266   }
```

That clamps to `[0, upper]`; it never rewinds to `loop_in_ms`.

The mark-in/out wrap exists only in `PlaybackEngine::advance()` (`engine.rs:114–126`), which is called
only from `PlaybackEngine::tick()` (`engine.rs:218–231`). The desktop clock **never calls `tick`** — it
samples `current_playhead_ms` at `playback_clock.rs:306` and `:349`. So the only loop-aware code is
unreachable from the desktop path. (`transport_tick` exists, but it is the UI-driven alternative to the
clock thread, not a live caller.)

### 2.2 Pause-at-end is not gated on `loop_enabled`

Even if the sampled position were wrapped, `playback_clock.rs:349–363` would still stop:

```text
playback_clock.rs:349   let cp = pb.current_playhead_ms(upper);
playback_clock.rs:350   let hit_end = cp >= upper;
...
playback_clock.rs:362   let next_playing = if hit_end { false } else { playing };
playback_clock.rs:363   let effective_playhead = if hit_end { upper } else { current_playhead };
```

There is no `loop_enabled` term. `loop_enabled` appears at `:311` only to suppress the audio-drift
trim, so an enabled loop does not prevent the pause.

By contrast `PlaybackEngine::tick` does guard its pause:

```text
engine.rs:223   if !(self.transport.loop_enabled && self.transport.loop_out_ms > self.transport.loop_in_ms)
engine.rs:224       && self.transport.playhead_ms >= upper_ms
```

The legacy path gets it right; the live path does not.

---

## 3. Reproduction

Raw-CDP sustained harness, 320×240 @ 25 fps / 2000 ms fixture, 30 s window, six runs (baseline and
native × background / foreground / minimized):

| config | loop config | stops at | `autoRestarts` in 30 s |
|---|---|---:|---:|
| native | `enabled=true, in=0, out=1600` | 2000 ms | 12 |
| baseline | `enabled=true, in=0, out=1600` | 2000 ms | 11 |

Every restart event carried `playheadMs: 2000`. No event carried `playheadMs: 1600`.

---

## 4. Impact

- **Measurement:** the 30 s sustained window is fragmented into ~2 s play segments plus ~0.5 s preroll
  gaps. That is why a per-media-second rate over-selects pure-play segments and reads 37–47/s. It does
  **not** invalidate the integrated wall-clock figure (~24–27 frames/s, native presenting every frame
  published), which is computed over the whole window.
- **Product:** if the editor presents mark-in/out looping as a working control, it silently does the
  wrong thing on the native clock. That is a correctness bug, not a tuning issue.

---

## 5. Fix design — one loop predicate, two position models

The defect was not "the clock forgot to wrap"; it was that the engine had **two
position models** with different rules. The live clock reads
`current_playhead_ms` (anchor model); the manual/legacy path reads
`advance`/`tick` (per-tick model). Only the latter knew about loops.

The fix makes the loop an engine-owned predicate (`rust/engine/crates/octavius-playback/src/engine.rs`):

- `is_looping()` — the single owner of `loop_enabled && out > in`. The clock's
  end detection, the audio-drift guard, and both position models consult it.
- `loop_wrap(raw)` — the single fold: while a usable loop is armed, a raw
  position `>= out` maps to `in + (raw - out) % span`, preserving overshoot
  exactly like the historical `advance`.
- `current_playhead_ms` now folds the raw anchor through `loop_wrap` whenever
  the transport is playing; `advance`, `tick`, and `pause` use the same fold.
  `pause` freezes the **wrapped** position so pausing mid-loop does not jump to
  the content end.
- `playback_clock.rs` end detection is `hit_end = !is_looping() && cp >= upper`,
  and the audio-drift trim is likewise gated on `!is_looping()`.

That keeps the "single source of truth" rule: the engine owns the loop rule and
both position models obey it, so they cannot drift apart again.

### 5.1 Frontend rAF anchor (fixed in a follow-up slice, 2026-12-01)

The engine fix made the clock, frames, and store loop, but the **visible rAF playhead** was still
derived linearly from the anchor (`apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts`,
`deriveAnchorPlayheadMs`), so it could run past the out point. The follow-up makes the anchor a
complete loop contract:

- `PlaybackAnchor` (`apps/desktop/src-tauri/src/models.rs`) and the TS `NativePlaybackAnchor`
  (`native-transport.ts`) carry `loop_enabled`, `loop_in_ms`, `loop_out_ms`; `NATIVE_ANCHOR_FIELDS`
  and the Rust `playback_anchor_payload_matches_the_ui_contract` test pin the 8-field wire shape.
- `deriveAnchorPlayheadMs` applies the engine's exact predicate and fold — `enabled && out > in`, and
  `in + (raw - out) % span` once `raw >= out` — after rate scaling and only while `playing`.
  Degenerate/NaN ranges fall back to linear extrapolation, so the value is never `NaN`.
- `live-playhead.ts::stepNativePlayheadClock` writes the derived value with no content clamp, so the
  fold reaches the visible playhead.

This is display-only; it changes no engine or transport behavior. `tests/native-loop-anchor-contract.test.ts`
pins exact out-point, overshoot, repeated wraps, disabled looping, invalid ranges, NaN, paused,
negative in-point, and rate ≠ 1 (12/12 green; full anchor suite 72/72; `tsc --noEmit` clean).

---

## 6. Verification and acceptance

Engine unit tests (`rust/engine/crates/octavius-playback/src/engine.rs`):

| test | pins |
|---|---|
| `loop_wrap_preserves_overshoot_like_advance` | exact out-point overshoot |
| `anchor_sample_wraps_into_the_armed_loop` | live sampler wraps |
| `anchor_sample_does_not_wrap_without_a_usable_loop` | disabled / degenerate range |
| `pause_freezes_the_wrapped_loop_position` | pause mid-loop freezes wrapped |
| `is_looping_requires_a_non_empty_range` | predicate definition |

Desktop transport tests (`apps/desktop/src-tauri/src/tests/transport_tests.rs`):

| test | pins |
|---|---|
| `transport_loop_wraps_repeatedly_and_never_reaches_the_end` | repeated loops |
| `live_clock_sample_wraps_inside_the_loop_instead_of_reaching_the_end` | clock path |
| `transport_loop_disabled_pauses_at_the_content_end` | disabled loop |
| `transport_seek_during_looping_keeps_the_loop_armed_and_resumes` | seek while playing |
| `transport_seek_while_paused_keeps_the_loop_and_stays_paused` | seek while paused |

Acceptance criteria (from the original report):

- wraps at 1600 on a 2000 ms clip, never reaches 2000 — **yes**;
- overshoot preserved (`in + (t - out)`) — **yes**;
- `loop_enabled=false` pauses at content end — **yes**;
- sustained 30 s run shows continuous wrapped playback with zero pause-at-end
  restarts — **yes** (§6.1);
- unit tests cover the four cases — **yes**.

### 6.1 Sustained E2E (loop enabled, 30 s, 320×240 / 2000 ms fixture)

`OCTAVIUS_P3_LOOP_ENABLED=1`, `in=0`, `out=1600`, raw-CDP harness, final rebuilt binary.

| mode | `autoRestarts` | `loopWrapsObserved` | playing at end | end playhead | frames |
|---|---:|---:|---|---:|---|
| native | **0** | **19** | yes | **348 ms** | 868 published = 868 presented |
| baseline | **0** | **18** | yes | **14 ms** | 875 published = 875 streamed |

19–18 wraps over ~30 s matches the expected ≈30 / 1.6 ≈ 18.75 wraps for a 1600 ms loop with no
pause-at-end restart, and the end playhead is inside `[0, 1600)`. This is the same signature that,
before the fix, produced 11–12 `autoRestarts` at `playheadMs=2000` (§3). Note: the harness's requested
`-Window foreground` did not actually take the OS foreground (all three checkpoints logged
`foreground=False`); window state does not affect the loop assertion, and the figure is not a
foreground-throughput claim.

---

## 7. Independent audit (2026-12-01)

A fresh-context, read-only audit of the engine loop model returned **ACCEPT WITH ADVISORIES**. It
confirmed the unification: `is_looping` drives `advance`, `tick`, `current_playhead_ms`, `pause`,
the clock's `hit_end`, and the audio-drift gate; exact-out maps to `in`; overshoot is preserved by
modulo; rate scaling precedes the fold; pause freezes the wrapped position; and anchor loop fields are
forwarded. Advisories (recorded verbatim; **not** fixed in this slice):

- **MEDIUM — `loop_out > content_upper` freezes instead of looping.**
  `current_playhead_ms` folds *then* clamps to `upper_ms`
  (`rust/engine/crates/octavius-playback/src/engine.rs:287-298`), and `loop_wrap` leaves `raw`
  untouched when `raw < out` (`:135-137`). For `upper <= raw < out` the sample clamps to `upper`;
  if `loop_in >= upper` the playhead pins at `upper` permanently while `playing` stays true. The
  clock's `hit_end = !is_looping() && cp >= upper` (`playback_clock.rs:390`) avoids a pause, so this
  is a silent hang rather than a wrap — the opposite of the comment at `:386-388`. Reachable if
  content shrinks under an armed loop (`set_loop` only clamps negatives; `engine.rs:230-235`). No
  engine test covers `out > upper` / `in > upper`. The editor UI performs **no** `loop_out` clamp
  before `transport_set_loop`, so nothing upstream removes the regime.
- **MEDIUM — `advance` does not clamp to `upper`, so the legacy/store playhead can exceed content
  end.** `advance` writes `self.loop_wrap(next).max(0.0)` with no upper bound (`engine.rs:143-149`).
  In the `out > upper` regime `transport.playhead_ms` (dispatched by `transport_tick`) can sit past
  content end while `current_playhead_ms` reports `upper` — the two position models disagree again.
  For the normal `out <= upper` case they agree.
- **LOW — `pause()` re-wraps an already-paused position.** `pause` unconditionally sets
  `playhead_ms = loop_wrap(current_raw_playhead_ms())` (`engine.rs:168-177`), so a redundant pause can
  fold a paused position held outside the loop (e.g. 1500 with `out=1000` → 500).
- **LOW — test coverage gaps.** No engine test for multiple wraps in one `advance`, `rate != 1` with
  looping in Rust, `out > upper` / `in > upper`, or exact-out via `current_playhead_ms`.
- **INFO — the pause-at-end anchor is emitted with `playing = true` and self-corrects.** The anchor is
  built before `pause_at_end` (`playback_clock.rs:470-490`, `:506`); the newer `playback-tick` carries
  `playing=false`, and the sequence guard (`native-playhead-anchor.ts:83-91`) makes the UI land on the
  correct state.

The two MEDIUM findings are outside the evidenced E2E path (`out = 1600 <= upper = 2000`); they
require a loop out-point beyond the content end. They were recorded for triage and are **fixed** in
§7.1 below. Per the audit, native default-on **may not** be reconsidered on the strength of this fix.

### 7.1 Advisory resolution (2026-12-01)

All engine-model advisories from §7 are now **fixed**. The effective loop range is
`min(loop_out, content_upper)` while `upper > in`; it is **derived, not written back**, so a temporary
content shrink does not destroy the configured out-point, and when `upper <= in` the loop is unusable
and playback parks at the content end (no freeze). Every position path shares it:

- `is_looping_within(upper)` / `effective_loop_out(upper)` / `loop_wrap(raw, upper)`;
  `is_looping()` remains the raw configured predicate for callers that have no content bound.
- `advance(dt, upper)` folds the effective loop, otherwise clamps to `upper`.
- `tick` uses `advance(dt, upper)` and `is_looping_within(upper)`.
- `current_playhead_ms(upper)` folds with the effective out.
- `pause(upper)` folds only while `playing`, so a redundant pause cannot move an already-frozen
  position (the §7 LOW is closed).
- Desktop: `transport_pause` passes `content_upper_ms`; the clock's `hit_end` and audio-drift gate use
  `is_looping_within(upper)`; the emitted anchor and playback-tick carry
  `loop_out_ms = min(out, upper)` so the browser fold sees the same range.

Regression coverage (all green): four new engine tests —
`loop_out_beyond_content_wraps_at_content_end`, `loop_in_at_or_past_content_end_parks_at_content_end`,
`advance_without_a_loop_clamps_to_content_upper`, `redundant_pause_does_not_move_a_frozen_position`
(`engine::tests` 22/22); two new transport tests —
`transport_loop_out_beyond_content_wraps_at_the_content_end`,
`transport_loop_in_at_content_end_parks_at_the_content_end` (`transport_tests` 38/38).

Line growth (physical): `engine.rs` 579 (HEAD) → 843 (working tree); it was already grandfathered
above 400. No new or modified file crossed from ≤320 into >400.

---

## 8. Residual cost of the wrap (2026-12-01, measured)

With the loop predicate fixed, the remaining loop cost is a **per-wrap decoder re-seek**, not a
position or predicate defect. Three-way measurement (short 0–400 ms / long 0–1600 ms / no loop, 30 s,
50 ms transport sampling) attributes `liveUnderrun` by time-since-wrap:

| Scenario | Wraps / re-plays | `liveUnderrun` | Per wrap | Share in first 200 ms after wrap |
|---|---:|---:|---:|---:|
| no loop (re-play) | 11 | flat at 8 (start-up value) | 0.00 | — |
| short loop | 75 | 144 | 1.92 | 100 % |
| long loop | 18 | 34 | 1.89 | 100 % |

The rest of the span is 0 in both loop runs, and the per-wrap cost is span-independent, so the short
loop only totals more because it wraps 2.5×/s. The no-loop control re-plays through a preroll and
costs **zero** over 11 cycles, which identifies the gap: **the engine fold path does not arm a
preroll at the wrap**. Arming one is a candidate follow-up; it is **not** implemented here and does not
affect the audit disposition (native remains opt-in). Full method, window caveat and coherence check:
`PREVIEW_PLAYBACK_PERFORMANCE_PHASE_STATUS.md` §6.1.
