# PROGRESS — Octavius autonomous execution

## Current phase
Phase 2 — Retire the Legacy Path + Master Audio Clock Drift Unification (Commit 2 complete).

## Sequence position
- Commit 1 landed (`669f6f67`): Engine surgery, crossfade cursor fix, slew classes, whitelist, capability asserts.
- Commit 2 landed (Phase 0 remainder):
  - Debug HUD telemetry & counters (block p99 375-ring, mailbox depth, tap age, in-flight rerenders, underruns).
  - Underrun auto-pause: >= 3 underruns in 1-second rolling window auto-pauses transport. Mutation check passed.
  - Badge IPC: "Re-rendering…" wired to Lane B state via `octavius_audio_session_is_rerendering` & UI badges.
  - Correctness fixes: bit-crush curve loop fix, export mix failure hard fail, unified `is_enabled()`.
  - Release benchmark JSON written to `docs/bench/streaming_benchmark.json`: hardware detected, Defender active label, per-effect DSP costs (25 kinds), param-update p50/p95 (n=5: 4.2-7.3 µs p50).
  - Verification: 212/212 debug tests green; 5/5 release acceptance tests green; release streaming benchmark green (0 underruns, worker p99 = 50.8 µs).

## Next phase: Phase 2
- Enumerate every path routing through the legacy CpalSink path -> migrate to the pump -> delete legacy path.
- Audio-master clock: audio device position is media time; video syncs to audio; delete 50 ms audio re-seek.
- Buffering: request `BufferSize::Fixed(512)` with fallback to default; default ring to 32 blocks (85.3 ms).
- Closes when: no-effects playback has same latency behavior as effects playback; CpalSink path no longer exists; suite + acceptance green.
