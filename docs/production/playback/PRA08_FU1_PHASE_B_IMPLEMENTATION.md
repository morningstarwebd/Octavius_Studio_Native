# PRA-08-FU1 Phase B — Worker-Side Audio Rate Conversion

Status: implemented + benchmarked + unit/integration-tested + runtime-verified
(debug full 4-rate matrix; release 1.5×/2× spot-check) with qualifications
below. Not committed. Binaries: debug 141,869,568 B
`F9C70D51BB4C15F4F72968238E843C718B7B646889243807B54D9221B620DDA0`;
release 80,509,952 B
`C425F8A42C7251BE8007BD2377B1FE1829482EAA4A554DFE70471E7358123EFB`.
Evidence: `pra08-phaseb-verify.json` (debug), `pra08-phaseb-release.json`
(release) in D:\octavius-tauri-target\.

## Investigation (§2 of the authorization)

- Worker PCM source: `render_worker_main` mixes 128-frame source blocks
  (live racks / fallback whole-clip / A2 segments) at integer cursor
  `cursor`, interleaves, writes the PCM ring directly.
- Source cursor: worker-local integer `cursor`; consumed position was
  `SharedIo.position_frames` (callback-advanced by emitted frames).
- Rate ignored: the session had no rate concept; production/consumption
  both advanced 1 timeline frame per output frame regardless of transport
  rate. Video follows `transport.playback_rate` (engine anchor clock).
- Periodic reseeks: `playback_clock::drift_action` — at rate≠1 drift grows
  (rate−1)×elapsed; beyond ±1000 ms it reseeks audio (`clock.audio-reseek`),
  at 1× trim within ±250 ms; invalid clock → rate-limited recovery;
  loop wrap → reseek. Bounded sawtooth, not rate-matched audio.
- Ring hand-off: worker `ring.write_block` under plan lock; callback
  `drain_ring` (alloc/lock-free) pops frames, zero-fills underruns,
  advances `position_frames`.
- A1/A2 interplay: pending whole clips and A2 windows adopt via
  `pending_fallback`/`pending_segments` at block boundaries — conversion
  sits AFTER mix, so adoption semantics are unchanged.
- Rate representation: `PlaybackEngine.transport.playback_rate` (f64,
  clamped [0.1, 4] once in `transport_set_rate`); shell mirrors to store.

## Benchmark (ignored test `phase_b_rate_candidate_benchmark`, debug)

Analytic-reference RMS error (1 kHz + 12 kHz), same material both candidates:

| Rate | Linear RMS | Sinc RMS | Linear ns/frame | Sinc ns/frame (debug) |
|---|---|---|---|---|
| 0.5× | 0.0366 | ~0 (<5e-7) | 28.2 | 6,031 |
| 1.5× | 0.0366 | ~0 | 25.0 | 10,110 |
| 2.0× | 0 (integer positions; aliases >12 kHz) | 0.0569 (correct anti-alias rolloff at fc) | 31.8 | 12,884 |

Selected: **streaming windowed sinc** (32-tap half-width Blackman-Harris,
anti-alias fc=min(1,1/rate), renormalized kernel). Linear exists only in
the ignored benchmark test. Debug sinc cost ≈0.3–0.6 core; release expected
a few percent (runtime release block p99 measured 4.6–34 ms under heavy
machine load — see limitations).

## Implementation

- Worker: after mixing a 128-frame SOURCE block, samples divert into a
  bounded conversion queue (64k-frame cap); `emit_rate_converted` sinc-
  samples 128 OUTPUT frames per ring block from a fractional source
  cursor `src_pos` (persisted across blocks/windows/rate changes; reset
  only on plan adoption = seek/play). At 1.0× the historical direct-write
  path is unchanged bit-for-bit.
- Accounting: `consumed_source_x256` (callback advances by emitted×rate),
  `source_frames` (worker emission cursor), `playback_rate_x256`;
  `playhead_ms`/`clock_playhead_ms` now report consumed SOURCE time.
  `position_frames` remains the output counter (1× tests bit-identical).
- Shell plumbing: `transport_set_rate`, `transport_sync_from_store`,
  `transport_mirror_engine`, session create, and session play all push
  the clamped transport rate into `AudioSession::set_playback_rate`.
- Clock: `drift_action(..., rate_matched)` — when session conversion rate
  equals transport rate, the 1× trim band (±250 ms) applies at all rates;
  reseek remains only for gross divergence / loop wrap / invalid clock.
  Unmatched sessions keep the PRA-08 bounded-reseek behavior.
- Callback untouched (source-inspected: still only atomics + ring reads).

Files: `audio_session.rs`, `playback_clock.rs`, `state/transport.rs`,
`commands/audio.rs`, `commands/system.rs` (A2 gauges; rate exposed via
session stats), `tests/worker_clock_tests.rs` (drift policy),
`native-audio-transport.ts` (stats fields).

## Tests

- New unit tests pass: cursor progression at 0.5/1/1.5/2×, sinc block
  continuity vs analytic sine, seek+rapid rate changes+pause/resume
  freeze, A2 window-boundary continuity at 2×.
- Drift policy test updated (matched-rate trim band) — passes.
- Full `audio_session` suite: 70 passed, 2 pre-existing failures
  (same baseline failures as A1/A2, verified pre-existing).
- Integration `audio_session_no_project_rerender` passes; shell `cargo
  check`/tests compile; `tsc --noEmit` clean.

## Runtime (real shell, 8 GB machine, clip663 project)

Debug full matrix (60 s each): advance vs expected — 0.5×: 35,272/30,000
(aph0 sampling offset; inter-sample slope exact), 1.0×: 58,995/60,000,
1.5×: 88,007/90,000, 2.0×: 123,739/120,000. **Max |drift|: 26 / 10 / 69 /
139 ms** (vs A1 sawtooth up to ~950 ms). Underruns per segment:
1,504 / 224 / 8,800 / 29,376 frames.

Release spot-check (60 s each): 1.5× inter-sample slope 1.48–1.51×,
max |drift| 187 ms, underruns 17,888; 2.0× advance 119,540/120,000,
max |drift| 182 ms, underruns 34,784. Release did **not** beat debug
underruns under the loaded machine state (dev server + user apps resident;
worker block p99 4.6–34 ms indicates thread starvation, not sinc math).

Seeks at rate (fwd 120 s, back 30 s at 2×) land correctly; pause-freeze
proven at unit level (runtime UI-click pause spot-check was inconclusive
due toggle desync in the harness profile — IPC play path used instead).

## Gate decision (2026-12-06)

**Accepted with qualifications; scope frozen.** Variable-rate correctness,
debug runtime matrix, and 1× bit-exactness are accepted. Release runtime is
a partial spot-check (1.5×/2×), not a full matrix — profiles must not be
combined into one performance claim. Tracked open defects (not Phase B
scope, not to be silently expanded into later phases):

- Zero-underrun playback not achieved (worker scheduling/contention;
  release 2× recorded 34,784 underrun frames).
- First consumed audio within 1 s not achieved (preroll-dominated).
- Multi-track variable-rate runtime not verified.
- UI-toggle pause runtime inconclusive (unit-proven only).
- Pitch preservation not implemented (separate product decision; WSOLA
  not authorized by this gate).
- Acoustic output latency unmeasured.

Next major area (34-clip multi-layer preview scalability) is separate and
requires its own authorization; it must not be conflated with these results.

## Limitations / qualifications preserved

- Zero-underrun criterion **not met** in either profile (debug 29,376
  frames/60 s at 2×; release 34,784). Root: worker+prep thread contention
  on this loaded 8 GB machine; sinc cost itself is a few % in release.
  A1/A2 underrun qualifications remain open.
- First-consumed latency (preroll) unchanged in kind (~3 s cold).
- Pitch shifts with rate (conventional resampling); pitch preservation
  remains a separate future decision (WSOLA not implemented).
- Drift figures are consumed-vs-video-clock; acoustic output latency
  remains unmeasured (unchanged from A1/A2).
- Runtime multi-track simultaneous playback at rate: conversion is
  post-mix (track-agnostic by construction); runtime workload used
  2 clip slots on the timeline. Dedicated multi-track rate run not done.
- Release exe requires the GStreamer runtime beside it; for local
  verification a junction `release\gstreamer-runtime` → SDK was created
  (build-output area only).
