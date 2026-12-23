# Test plan

Campaign: measure the real Octavius Studio editor on the target machine
(`HARDWARE_BASELINE.md`). This is a measurement and defect-discovery programme,
not a feature-development programme. No optimization work happens in Phase 1 or
Phase 2.

## Phases

| Phase | Content | Status |
|---|---|---|
| 1. Baseline and instrumentation | Machine baseline, telemetry inventory, existing Stage 5 scenarios, L0 baseline workload | IN PROGRESS - hardware baseline captured; live scenarios pending |
| 2. Full stress | Progressive levels L1-L6 per dimension, isolated and combined | NOT STARTED |
| 3. Defect analysis | Consolidate findings, bottleneck ranking, prioritized correction list | NOT STARTED |

## Workload levels

These are complexity multipliers of a generated workload - not performance
targets and not fixed clip counts.

| Level | Workload | Purpose |
|---|---|---|
| L0 | Baseline project | Normal performance |
| L1 | 2x baseline | Moderate load |
| L2 | 4x baseline | Heavy professional workload |
| L3 | 8x baseline | Extreme workload |
| L4 | 16x baseline | Capacity exploration |
| L5 | Maximum sustainable | Actual limit |
| L6 | Controlled overload | Failure boundary |
| L7 | Recovery | Stability after overload |

Subsystems scale independently as well as together: 100 simple clips is not
necessarily harder than 20 clips with high-resolution media, effect chains and
several decoders. Each dimension runs isolated-bottleneck tests first, then
combined whole-editor workloads.

## Dimensions

| ID | Dimension | Evidence dir | Primary metrics |
|---|---|---|---|
| A | Timeline and editing stress | `01_TIMELINE_STRESS/` | Operation latency (p50/p95/p99/max), responsiveness, revision correctness, memory growth, corruption |
| B | Rendering and compositing stress | `02_RENDERING_STRESS/` | Render time, frame delivery, GPU utilization, dropped frames, memory, visual correctness |
| C | Decoder and media stress | `03_DECODER_STRESS/` | Decode latency, queue depth, dropped frames, stalls, sync, recovery |
| D | Audio stress | `04_AUDIO_STRESS/` | Underruns, discontinuities, clipping, sync, RMS/peak, sample-count accuracy |
| E | Caption, text and animation stress | `05_CAPTION_STRESS/` | Text-render time, layout consistency, frame-time spikes, caption timing accuracy |
| F | Memory and resource exhaustion | `06_MEMORY_GPU_STRESS/` | RAM, VRAM, peak allocation, allocation failures, leaks, cache eviction, survival, recovery |
| G | Mathematical correctness | `07_MATHEMATICAL_VALIDATION/` | Absolute/relative error, drift, numerical stability, CPU/GPU parity |
| H | Export and endurance | `08_EXPORT_STRESS/`, `09_ENDURANCE/` | Export time, output correctness, memory growth, A/V sync, frame integrity, repeatability |
| I | Controlled overload and recovery | `10_OVERLOAD_AND_RECOVERY/` | Failure boundary, project integrity, process survival, recovery time |

## Run record (mandatory for every run)

```
Run ID:        OFS-<YYYYMMDD>-<dimension>-L<level>-<seq>
Commit:        <git rev-parse HEAD> (+ dirty state description)
Environment:   <HARDWARE_BASELINE.md values; repeat OS build, GPU driver, runtime>
Fixture:       <path/hash, generator seed, exact configuration>
Workload:      <dimension, level, isolated/combined, duration>
Start / end:   <timestamp with timezone>
Measurements:  <raw files under telemetry/ or numerical-results/>
Statistics:    p50 / p95 / p99 / max / n / throughput
Outcome:       PASS | FAIL | BLOCKED | CRASHED  + short reason
Logs:          <paths>
```

Rules: unique IDs, never overwrite an earlier run, `unavailable` instead of an
estimate for any uncollected metric, deterministic seeds for every randomized
input.

## Measurement fields

System: CPU total and per-core, process RAM, GPU utilization and VRAM, disk
throughput, handles, threads.
Editor: timeline operation latency, preview frame delivery, decode/render
timings, queue depth, cache hit/miss, audio underruns, export timing,
allocation/reclamation, errors/panics/recovery events.
Correlation: the shared clock anchor (`octavius_clock_anchor` + TS
`performance.now()`) so subsystem events can be aligned instead of compared as
unrelated logs.

## Mathematical correctness oracles

Independent deterministic reference implementations plus randomized
reproducible inputs. Every numerical test records: input values, expected,
actual, absolute error, relative error, tolerance + justification, whether the
error accumulates, and CPU/GPU disagreement.

| Subsystem | Oracle |
|---|---|
| Timeline | No unintended timestamp drift |
| Speed ramp | Analytical source-time mapping |
| Keyframes | Exact interpolation and boundary behaviour |
| Bezier | Independent reference evaluation |
| Transforms | Forward/inverse round-trip consistency |
| Masks | Coordinate and boundary correctness |
| Compositing | CPU vs GPU pixel comparison |
| Colour | Reference colour conversion |
| Audio | Sample-accurate timing and synchronization |
| Export | Decoded output vs expected frame sequence |

Tolerances are never silently widened: a tolerance change is a recorded owner
decision with justification.

## Status board

Updated only with executed evidence.

| Item | Status |
|---|---|
| Hardware baseline | CAPTURED 2026-12-23 |
| Environment record | CAPTURED 2026-12-23 |
| Subsystem map | MAPPED 2026-12-23 (`SUBSYSTEM_MAP.md`) |
| Telemetry inventory | MAPPED 2026-12-23 (Stage 5 collectors, preview perf, export profile, audio meters, decoder diagnostics) |
| Native stress driver | BUILT - `examples/stress_campaign.rs` (real reducer + history, exact undo/redo probes, streamed evidence) |
| Stage 5 manual scenarios | PENDING - requires interactive desktop session |
| L0 native baseline | EXECUTED (debug profile) - 2 confirmed defects (`OFS-D-001`, `OFS-D-002`), see `CAMPAIGN_LOG.md` |
| Dimension A (timeline) | IN PROGRESS - L0-L4 executed (up to 48 tracks / 7,680 clips), no capacity limit reached yet |
| Dimension C (decoder) | IN PROGRESS - 5 runs at 1/4/8 streams (720p30 long-GOP and intra, 1080p60), correctness PASS in all; debug profile |
| Dimension G (mathematics) | IN PROGRESS - time-conversion exact oracle executed (`MATH_RESULTS.md`); other oracles pending |
| Dimensions B, D-F, H, I | NOT STARTED |
| Determinism | CORRECTED 2026-12-23 - deterministic split ids; same-seed trajectories verified identical |
| Dimension I (overload/recovery) | NOT STARTED |
| Live-editor measurements | BLOCKED from this agent session (no interactive desktop; HWND=0 finding) |
| Release-profile performance run | RELEASE BUILD STOPPED before completion - no release number exists; focused target to be built when scheduled |
| Final report | NOT PRODUCED |
