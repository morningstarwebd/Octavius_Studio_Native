# Forensic Investigation Evidence Index

**Date:** 2026-12-21 · **Repository:** `D:/Octavius_Studio_Native` · **HEAD:** `e0e39ab8d` · branch `production-readiness` · working tree dirty (preserved untouched).

**Method:** read-only source investigation plus real test execution on this host. Documentation was treated as a claim; source and executed output as truth. Nothing was staged, committed, reset or cleaned. All files here are new and untracked.

## The twelve required deliverables

| File | Contents |
|---|---|
| `EXECUTIVE_TRUTH_REPORT.md` | Concise factual statement of the actual product state, measured scale, what works, what is broken, verification truth, release position. |
| `REPOSITORY_COVERAGE.json` | Complete per-file inventory (10,109 files) with language, lines, bytes, tracked/dirty state and an explicit coverage status: `deep-reviewed` (49), `suite-executed` (4,228), `subsystem-reviewed` (410), `inventoried` (798), `asset-or-documentation` (4,624). |
| `PANEL_SUBSYSTEM_MATRIX.md` | Every discovered panel/surface, its UI component, state owner, IPC commands, native subsystem, persistence, reachability and verification status. |
| `EXECUTION_PATH_GRAPH.json` | Twelve traced workflows (launch, dispatch, undo, import, drop, play, seek, audio, save/Ctrl+S, export, VCS/recovery, exit) with stages, file references, breaks and measurements. |
| `DEFECT_REGISTER.json` | D-01…D-43 revalidated (39 confirmed, 3 partially confirmed, 1 superseded) plus 46 new findings and references to 91 additional lower-severity items. Each with severity, evidence class, locations, root cause, action. |
| `EXACT_CODE_EVIDENCE.md` | File/line-level evidence for the defects the lead personally verified, including proposed corrections and regression tests. |
| `ARCHITECTURE_DUPLICATION_MAP.md` | Every competing ownership found (reducers, time mappings, media inventories, persistence, dispatch, render backends, transition tables, keyframe samplers, audio paths, captions, switches) with canonical contract and verdict. |
| `BENCHMARK_BASELINE.json` | Machine and toolchain facts, measured repository scale, every test suite executed this session with results, and historical startup measurements. |
| `PROFESSIONAL_REFERENCE_MATRIX.md` | Capability comparison with Premiere Pro, DaVinci Resolve, Kdenlive, MLT, Shotcut and Olive, with sources actually retrieved and every unmeasured comparison marked. |
| `REMEDIATION_DEPENDENCY_GRAPH.json` | Fourteen work packages with defect sets, owner files, dependencies, acceptance criteria, regression tests and risk. |
| `UNVERIFIED_AND_BLOCKED.md` | Every question that could not be answered, why, and the exact evidence needed to resolve it. |
| `FINAL_ENGINEERING_RECOMMENDATION.md` | What to preserve, unify, replace and remove; root causes; the smallest safe sequence; direct answers to the thirteen required questions. |

## Supporting evidence (same directory)

- `REPOSITORY_FILES.json` / `REPOSITORY_SUMMARY.json|txt` - raw census output per file and per category.
- `census.ps1`, `build_coverage.ps1` - the read-only scripts that produced the census and coverage manifest.
- `cargo_metadata_engine.json`, `cargo_metadata_export.json` - Cargo workspace topology (15 engine packages, 20 export packages).
- `cargo_test_*.log` - raw output of every Rust suite executed (18 logs).
- `ts_test_suite.log`, `ts_typecheck.log`, `timeline_parity_run.log` - TypeScript suite, typecheck and the executing TS↔Rust parity harness.
- `STARTUP_LOG_MEASUREMENTS.json` - independently parsed startup probe logs from `%TEMP%` (setup-exit 4.5–11.5 s; ipc-ready 5.3–149.7 s in recorded runs).
- `RUNTIME_STORAGE_OBSERVATIONS.json` - measured preview cache (689 files / 220.9 MB) and project assets (3.4 GB, duplicated content-addressed media, empty project dirs).
- `DEEP_REVIEWED_PATHS.json` - the files the lead read directly, with the reason for each.
- Area investigations: `SUBAGENT_AUDIO_ENGINE.md`, `SUBAGENT_PREVIEW_PLAYBACK.md`, `SUBAGENT_RENDER_EFFECTS_KEYFRAMES.md`, `SUBAGENT_SHELL_IPC_SECURITY.md`, `SUBAGENT_UI_PANELS_CAPTIONS.md`.

## Headline facts

- Measured: 10,109 files, 2,538,829 text lines; Rust 658,239 lines (1,760 files, 549 over 400 lines, 112 over 1,000); TS/TSX 286,968 lines. The "~1.7M lines" premise is not a source-line figure (JSON alone is ~1.16M lines).
- IPC: 275 Tauri commands defined = 275 registered (0 duplicates); 118 EditorCommand variants; bridge-wiring gate **PASS**.
- Executed this session: ≈8,286 tests across 18 suites; **18 failures** (2 GPU timing flakes pass in isolation; the rest reproduce). Full editor TS suite 4,145/4,150; full shell suite 1,348/1,358; VCS 623/627; evaluation 435/436.
- Two P0 silent render defects confirmed by source: merged/compound clips blank on GPU, hidden tracks still render. Plus a new P1 preview delivery gate that drops any frame over 4 MiB, GPU double-opacity, an FP16 preflight gap, an export missing-source time-domain bug, and a TS/Rust clip-id divergence.
- No live application launch, no Premiere/Resolve execution, no caption-accuracy measurement, and no clean-machine install test were possible here; each is recorded as unverified rather than guessed.

## Limits

No claim in this package rests on a function merely existing. Where runtime evidence was unavailable, the document says so. Percentages from earlier audits are quoted only as their claims; no arbitrary completion score is asserted as measurement.
