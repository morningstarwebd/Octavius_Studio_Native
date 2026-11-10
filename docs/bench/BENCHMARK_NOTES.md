# Benchmark notes — audio engine (2026-11-09/10, debug build, Defender active)

**Hard rule: entries below say what was measured, on what, how, and what was
NOT measured. No performance claim is made without hardware + tool + build
context. Defender exclusion could not be added in this environment
(permission denied); all numbers are Defender-active unless marked otherwise.**

Environment (all rows unless noted): Windows 11, Rust stable, `x86_64-pc-windows-msvc`,
MSVC 14.51.36231, 8 GB RAM (memory pressure during runs), debug profile
(unoptimized DSP), `--test-threads=1|2`. No release profile has been recorded.
Defender: ACTIVE (exclusion not permitted).

## Measured

| Item | Value | Conditions / caveats |
|---|---|---|
| 18.22 s fixture mix CPU | ≈ 2.6 s | debug DSP, ref fixture |
| "play issued" after intent (legacy sink) | 8328 ms first, 710 ms later | N27 OPEN; native path replaced by AudioSession |
| VCS bench: load p50 @ 50/500/5000 clips | 22.5 / 38.1 / 285.4 ms | see `PHASE_5_BENCHMARK_RECORD.md`; not re-verified here |
| VCS bench: save @ 50/500/5000 clips | 60.3 / 114.0 / 918.7 ms | see same |
| acceptance_1 Create→Audible (debug) | cold P50 = 49.28 ms; warm P50 = 0.013 ms | prints in accept_suite.log; not re-run on post-cursor-fix binary yet |
| acceptance_2 continuous drag (debug) | 4 commands → ~0.1 ms audible latency, 0 re-renders | printed 2026-11-09 pre-fix binary |
| acceptance_3 / 4 | pass (no clicks; 0 underruns under 8 video threads) | printed same binary |
| acceptance_5 decoded cache | hits 0.328 ms, 2 entries | printed same binary |
| batch_2b 60 s streaming (60 kHz stereo, PEQ+Comp+Reverb) | live(peq+comp) drain 2.40–4.36 s; fallback(reverb) drain 21.9–24.1 s | Defender-active; debug DSP; per-kind release re-render times UNMEASURED |
| batch_2b worker block p50 | live ≈ 16 µs; fallback(reverb) ≈ 24 µs | mean 885–896 µs fallback (p95 ~6.8 ms — Defender-poisoned? unresolved) |
| live vs fallback max abs diff (10 s) | 0.000e0 | bit-exact parity smoke |
| `benchmark_parameter_update_durations` (mailbox path) | 28.7 / 52.9 / 65.2 µs @ 5 / 30 / 60 s clips | single sample per duration, no warmup; see below |

### Linear-looking trend in `benchmark_parameter_update_durations` — dissected, do not extrapolate

Measured: 28.7 → 52.9 → 65.2 µs across 5/30/60 s clips (ratio ≈ 1 : 1.84 : 2.27;
local slopes ≈ 0.97 and 0.41 µs/s — NOT a linear law). Code trace of the measured
path (`set_effect_param` → `param_is_animated` + `write_effect_param` +
`mailbox.set`): every operation is O(1) in clip length (HashMap lookups,
`format!` on constant-size strings, slot insert with capacity guard). **No
term in the measured path scales with seconds of media.** The apparent
growth is n=1-per-duration noise/allocator/cache effects. Action: none in
code; only more samples + release-mode + hardware-ID could settle it. Do not
assume O(n). Do not optimize this function pre-emptively.

## Derived / design constants (not measurements)

| Item | Value | Note |
|---|---|---|
| Ring default capacity | 16 blocks = 2048 frames (env `OCTAVIUS_RING_BLOCKS`, clamped 4–64) | design limit, not test limit |
| fallback adopt seam width | 64 frames (`crossfade_stereo`) | design constant; enforced by ratio at every adopt |
| Stage E swap crossfade | 512 frames (`SWAP_CROSSFADE_FRAMES`) | design constant |
| Borrowed: VCS bench environment | Defender active (exclusion denied) | same machine class |

## NOT measured

- Release profile, opt-level≥1 DSP timings, SIMD/GPU racks.
- A/V drift between worker cursor and wall clock (never measured).
- cpal output path on a real device (PortAudio-style loopback); underruns
  under real device callback load.
- p99 block duration and underrun rate under production mix (batch fixtures
  are synthetic).
- Numbers apply to THIS debug environment only; do not cite without it.
