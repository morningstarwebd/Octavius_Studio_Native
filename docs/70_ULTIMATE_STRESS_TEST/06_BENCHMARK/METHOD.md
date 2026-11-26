# Benchmark method

## Context rules (from repo history)

- Prior benchmark notes: Windows 11, `x86_64-pc-windows-msvc`, MSVC 14.51.36231,
  8 GB RAM, **debug profile**, Defender ACTIVE with exclusion not permitted.
- No release numbers have been recorded in that document. Any number we produce must
  state debug/release and Defender state on the same line.
- Canonical-text budgets in `specs/canonical-text-schema/perf-budgets.json` apply only
  to the text evaluator pipeline; do not reuse them as UI budgets.

## Procedure

1. **Warmup** — after launch, run each operation 3× before measuring. Record that warmup happened.
2. **Repetitions** — timing metrics need n ≥ 5; caption/effect/seek need n ≥ 20 where feasible.
3. **Distribution** — record raw array; report min, p50, p95, p99, max, mean. Mean alone is banned.
4. **Isolation** — run import, effects, keyframes and export phases in separate windows
   where possible; do not attribute a long task to an action it merely preceded.
5. **GC** — before heap comparisons, force GC via CDP `HeapProfiler.collectGarbage` and
   record before/after. A single heap delta is not a leak.
6. **Instrumentation cost** — tracing and perf probes add overhead. Record a short
   uninstrumented control for the headline import and seek numbers.
7. **Build** — debug first. If a release build is produced, measure both and keep rows separate.
8. **Clock** — animation durations from `Animation.getTiming()`/tracing, never wall-clock
   CDP samples (prior 420 ms flight sampled as ~1.8 s).

## Workloads to benchmark

| ID | Workload | n | Metric |
|---|---|---|---|
| W1 | 48-file batch import | 1 (plus repeats) | time-to-ready, heap peak, errors |
| W2 | 56-track / 1,200-clip render | 5 | layout/paint, long tasks |
| W3 | 100 frame steps | 100 | ms/step distribution |
| W4 | 40 ruler scrubs | 40 | ms/scrub, snap on/off |
| W5 | panel expand/collapse | 15 per panel | WAAPI duration + grace-boundary failures |
| W6 | 100+ effects | 5 sweeps | apply/param/remove latency, heap |
| W7 | 600/900 captions | 5 | render ms, DOM nodes |
| W8 | 400 keyframes / 20 curves | 5 | add/move/batch ms |
| W9 | bounded 2 min export | 3 | throughput, peak memory, output correctness |
| W10 | save → crash → reopen | 3 cycles | integrity + recovery time |

## Reporting table columns

`workload | lane | build | Defender | n | p50 | p95 | p99 | max | unit | raw_path | caveats`

## Comparison to Premiere Pro / DaVinci Resolve

- The target is qualitative: "instant/seamless". No number is attributed to either
  product unless a real, licensed, locally installed version is measured with the same
  media and sequence. If not, write `not measured` in the report.
- Do not use online review benchmarks as a substitute.
- Where a real comparison is run, use identical source files and the same export settings,
  and record versions and hardware.
