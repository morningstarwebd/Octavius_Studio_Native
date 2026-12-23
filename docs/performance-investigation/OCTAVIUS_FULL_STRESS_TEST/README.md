# OCTAVIUS FULL STRESS TEST

Measurement and defect-discovery campaign against the actual Octavius Studio
editor: real operational capacity, performance limits, numerical correctness,
failure boundaries and recovery behaviour.

**Status: IN PROGRESS - Phase 1 (baseline and instrumentation). No dimension is
complete.** This file is updated only from executed evidence.

## Execution model (assigned 2026-12-23)

| Role | Assigned to |
|---|---|
| Campaign coordinator | This OpenCode session (SubQ Savant 1.4) with the GRAVITAS runtime, working directly in `D:\Octavius_Studio_Native` |
| Native / headless workstreams | This session, through the real Rust engine, export runtime and existing test harnesses |
| Live-editor workstreams | The packaged Tauri application on this machine, in an interactive desktop session, human-driven, with telemetry exported through the existing Tauri commands |
| Browser automation | **None assigned** - CDP, Playwright, DevTools protocol and external browser automation are excluded by the campaign constraints |
| Parallel subagents | None for measurement runs. Heavy runs are serialized: the machine has 8 GB RAM and one cargo target lock, so concurrent runs would corrupt each other's numbers. Read-only inventory may use the `explore` subagent |

This host **is** the target machine (ASUS TUF F15, i5-10300H, GTX 1650, 8 GB
RAM) - see `HARDWARE_BASELINE.md`. The live-editor dimensions still need an
interactive desktop: this agent session cannot create the WebView2 window
(the Wave One runtime package recorded startup stalling at `HWND=0`).

## Run identity

Every run gets a unique ID and its own directory or file - earlier results are
never overwritten:

```
OFS-<YYYYMMDD>-<dimension>-L<level>-<seq>
example: OFS-20261223-TIMELINE-L0-01
```

Each run records: exact commit, environment, fixture + configuration, start/end
time, measurements, logs, outcome. Template in `TEST_PLAN.md`.

## Evidence layout

The directory tree requested by the campaign charter (27 directories) exists
alongside this file. Raw telemetry goes under `telemetry/`, numerical evidence
under `numerical-results/`, defects under `defects/{confirmed,suspected,reproduced}/`.

## Reused infrastructure

- `docs/performance-investigation/STAGE5_MANUAL_PROTOCOL.md` - the agreed manual
  Stage 5 scenarios and the existing telemetry-export procedure.
- `docs/performance-investigation/18_PERFORMANCE_ACCEPTANCE_TEST_PLAN.md` -
  T01-T18 workload matrix and telemetry requirements.
- `docs/performance-investigation/00`-`17` - prior audits of each subsystem.
- `apps/desktop/src-tauri/src/preview_loop/perf.rs`, `preview_perf.rs`,
  `tests/benchmark_timing_tests.rs`, plus the TS `preview-perf-*` and
  `perf-probe` modules - existing instrumentation.
- Tauri telemetry commands used by Stage 5: `octavius_system_telemetry`,
  `octavius_resource_telemetry_*`, `octavius_preview_diag`,
  `octavius_perf_snapshot`, `octavius_audio_session_stats`,
  `octavius_clock_anchor`.
- `rust/export/tests/tests/e2e_export_test.rs` - the real export harness.
- Existing benchmark media and reports under `docs/architecture-replacement-audit/`
  and `docs/30_PREVIEW_PERFORMANCE/`.

No parallel testing system is created: this campaign orchestrates the tools
above and adds fixtures/collectors only where a measurement is missing.

## Defect policy

Findings are recorded with a unique ID, subsystem, reproduction, expected vs
actual, severity, resource conditions, telemetry and - clearly separated -
likely vs proven root cause. No broad fixes during measurement phases.
