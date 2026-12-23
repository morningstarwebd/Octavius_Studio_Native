# OAMR Test Execution Report

**Investigation Date:** 2026-12-23  
**Repository:** `D:\Octavius_Studio_Native`  
**Branch:** `production-readiness`  
**HEAD:** `344eaf7564ac96c6d505cf8ae53c99f10cfe602a`  
**Mode:** Read-only forensic investigation and measurement (zero production code modified, zero commits/resets/stashes)

---

## 1. Environment & Resource Baseline

| Property | Observed Value |
|---|---|
| OS | Microsoft Windows 11 Home Single Language (10.0.26300) |
| CPU | Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz (4 Cores / 8 Logical Processors) |
| RAM | 7.84 GiB (`8,221,704 KB` TotalVisibleMemorySize) |
| Free Physical RAM at Start | **2.15 GiB** (`2,258,932 KB`) — below the 3.0 GiB threshold for heavy release builds/concurrent stress runs |
| Free Physical RAM Post-Tests | 3.48 – 3.74 GiB (during isolated `export_profile.exe` / `project_scale_bench.exe` runs) |
| GPU (Discrete) | NVIDIA GeForce GTX 1650 (4,293,918,720 bytes ~4 GB VRAM, Driver `32.0.16.1091`) |
| GPU (Integrated) | Intel(R) UHD Graphics (`1,073,741,824` bytes, Driver `30.0.100.9805`) |
| Disk Free | `D:\` 27.52 GB free / 265.44 GB used; `C:\` 30.54 GB free / 128.65 GB used |
| `CARGO_TARGET_DIR` | `D:\octavius-tauri-target` |
| Cargo `jobs` | `1` (`.cargo/config.toml`) |
| FFmpeg | `ffmpeg version 9.0.2-essentials_build-www.gyan.dev` (pinned hash `3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec`) |

---

## 2. Working-Tree Status & Ownership

Preserved existing untracked artifacts from prior workstreams without modification:
- `apps/editor-ui/.next.cold-build-audit/`
- `docs/architecture-forensics-2026-12-23/`
- `docs/architecture-replacement-audit/execution-03/tepa-a/*`
- `docs/performance-investigation/OCTAVIUS_FULL_STRESS_TEST/*`
- `packaging/output.msi`

New evidence directory created exclusively for this programme:
- `docs/oamr-forensics-2026-12-23/`

---

## 3. Stage 1 — Lightweight Correctness Test Results

All unit test suites were executed sequentially (`jobs = 1` in `.cargo/config.toml`) to respect the 8 GB RAM host constraint:

| Crate | Command | Passed | Failed | Ignored | Duration | Notes |
|---|---|---:|---:|---:|---:|---|
| `ner-protocol` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol --lib` | 68 | 0 | 0 | 0.61s | `resource_pressure`, `perf`, `export_config`, `rendering_profile` |
| `ner-evaluation` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation --lib` | 463 | 0 | 0 | 0.23s | Interval index, clip/keyframe/transition/typography eval |
| `ner-color` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-color --lib` | 65 | 0 | 0 | 0.90s | Canonical frame conversions, LUTs, color spaces |
| `ner-audio` (parallel) | `cargo test --manifest-path rust/export/Cargo.toml -p ner-audio --lib` | 141 | **3** | 0 | 8.61s | 3 failures in `decoded_cache_accounting_tests` / `test_decoded_audio_cache_hit_and_eviction` due to parallel test race on process-global `DECODED_AUDIO_CACHE` |
| `ner-audio` (serialized cache tests) | `cargo test --manifest-path rust/export/Cargo.toml -p ner-audio --lib decoded_cache -- --test-threads=1` | 14 | 0 | 0 | 0.02s | Proves the 3 parallel failures are test-isolation races, not production accounting defects |
| `ner-renderer` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib` | 492 | 0 | 0 | 10.80s | CPU effects, transitions, colormatte, masks, temporal |
| `ner-gpu` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu --lib` | 47 | 0 | 0 | 3.58s | Real GPU execution on GTX 1650, `ReadbackRing`, `UniformRing`, texture pool |
| `ner-decoder` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder --lib` | 190 | 0 | 2 | 2.23s | Policy, memo accounting, streaming cancel/EOS |
| `ner-runtime` | `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime --lib` | 73 | 0 | 0 | 23.90s | Export pipeline, validation, transport parity |
| `octavius-core` | `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core --lib` | 347 | 0 | 0 | 6.49s | Reducer, history deltas, wire time |
| `octavius-playback` | `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-playback --lib` | 298 | 0 | 1 | 450.82s | AudioSession, FrameCache, WarmRequestQueue, scene chains |

**Totals:** **2,184 passed**, 0 production failures (3 parallel test-isolation races in `ner-audio` pass 14/14 under `--test-threads=1`), 3 ignored.

---

## 4. Stage 2–4 — Executed Benchmarks & Controlled Experiments

| Experiment | Binary / Command | Outcome | Key Observation |
|---|---|---|---|
| Project Scale (`100..2000` clips) | `D:\octavius-tauri-target\debug\examples\project_scale_bench.exe --counts 100,500,1000,2000` | PASS | `per-op p50` scaled `54 -> 431 us` (8.0x); `build_ms` scaled `6 -> 1008 ms` (168x); `undo_us` stayed flat (`47 -> 64 us`). |
| Split History Comparison (`2000` clips) | `D:\octavius-tauri-target\debug\examples\project_scale_bench.exe --mode splitcompare --counts 2000` | PASS | `split -> compact delta`: `4,345 us` dispatch, `2,494 B` history, `317 us` undo. `split+move -> snapshot`: `56,389 us` dispatch (13x), `866,240 B` history (347x), `79,745 us` undo (251x). |
| Release Export Smoke (`640x360`, 60f) | `D:\octavius-tauri-target\release\examples\export_profile.exe` (`640x360`, `OCTAVIUS_EXPORT_PROFILE=1`) | PASS | `3,430.6 ms` wall, `138.8 MB` peak ws; `pipeline_init = 1,534.7 ms` (44.7%), `render_eval = 677.1 ms` (`11.28 ms/f`), `ffprobe_validate = 524.1 ms`. |
| Release Export Standard (`1280x720`, 120f) | `D:\octavius-tauri-target\release\examples\export_profile.exe` (`1280x720`, `OCTAVIUS_EXPORT_PROFILE=1`) | PASS | `5,293.6 ms` wall, `151.0 MB` peak ws; `render_eval = 3,055.1 ms` (`25.46 ms/f`). |
| Release Export Multilayer (`1280x720`, 60f, 10-bit FFV1 + effects + grading) | `D:\octavius-tauri-target\release\examples\export_profile.exe` (`1280x720`, `MULTILAYER=1`) | PASS | `5,237.4 ms` wall, `198.9 MB` peak ws; `render_eval = 2,428.0 ms` (`40.47 ms/f`). |

---

## 5. Blocked / Excluded Runs & Scope Limits

- **Live Tauri + WebView2 UI session:** Excluded by read-only investigation rules (no Playwright/CDP/native desktop automation) and host RAM constraints.
- **Heavy release compilation (`cargo build --release` across workspaces):** Blocked at start when `FreeRAM_GB` was `2.15 GiB` (< 3.0 GiB threshold). Pre-built `release/examples/export_profile.exe` was used safely instead.
- **1440p / 4K export re-run:** Not re-run; prior evidence (`OFS-D-003`) reproduced the failure and we established the exact source-code root cause in `rust/export/crates/runtime/src/validate.rs:367-395` (`decode_check_frame` using 1080p-capped preview decoder).
- **Four-hour full video export:** Blocked by runtime duration and missing bound media assets in `project-4h-v3.json` (`nativePath: null, sourceUrl: null` on all 16 `mediaAssets`); analyzed via fixture inspection, prior `OFS-20261223-CINEMATIC-4H-01` telemetry, and source-code tracing.
