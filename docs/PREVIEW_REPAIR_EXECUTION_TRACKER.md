# Octavius Studio — Preview Repair Execution Tracker

**Authoritative specification:** `docs/PREVIEW_REPAIR_IMPLEMENTATION_PLAN.md` (v13, frozen).
**Programme directive:** autonomous preview repair execution (Phase 0 → 5 → final acceptance).
**Tracker created:** 2026-11-19.

## 1. Initial repository and baseline status (verified)

| Item | Verified value |
|---|---|
| Branch | `fix/preview-and-performance-issues` |
| HEAD at programme start | `f2ad82252672dddb592867194a57064d213466f5` (docs: v13 freeze) |
| Working tree | Clean (`git status --short` empty) |
| v13 plan | Present, 135,988 bytes, last write 2026-11-19 00:11:59 |
| Companion evidence | `PERFORMANCE_BASELINE_MEASURED_REPORT.md`, `RUNTIME_720P_PANEL_RESIZE_OBSERVATION.md`, `PACKAGING_BUILD_HANDOFF.md` all present |
| Release shell | `D:\octavius-tauri-target\release\octavius-tauri-shell.exe` — 95,193,600 bytes, 2026-11-18 20:20:18 |
| MSI / NSIS bundles | Present (548,835,608 / 464,623,343 bytes), 2026-11-18 |
| Rust | cargo 1.97.1, rustc 1.97.1 |
| Node / pnpm | v24.12.0 / 10.30.2 |
| GPU | NVIDIA GeForce GTX 1650, driver 610.91, 4096 MiB; Intel UHD Graphics secondary |
| WebView2 Runtime | 157.0.4341.60 |
| Display | 1536×864 (single monitor) |
| Active dev shell | No Tauri dev shell running; one orphan `node` process (PID 27752, started 2026-11-17) — not used for measurements |
| Source: 4K | `...\project-3aa464adfcda479c8b899\assets\d8f05b2076e5b29c.mp4` — 3840×2160, 25/1 fps, 43.8 s, 214.4 MB |
| Source: 720p | `...\project-3aa464adfcda479c8b899\assets\5c61224f6bbf4e83.mp4` — 720×1280, 30/1 fps, 30.5 s, 5.3 MB |
| Second 720p variant | `b98578cf3f00a2b2.mp4` — 720×1280, 30000/1001 fps, 9.1 s |
| Perf env gate | `OCTAVIUS_PREVIEW_PERF=1` (`protocol/src/perf.rs:626`, `preview_perf.rs:34`) |
| Static frontend dist | `apps/editor-ui/out` (configured `frontendDist` in `tauri.conf.json`) |

The recorded v13 baseline commit was `dc3a7de7c`; this was rechecked and is an ancestor of the actual HEAD. No source (application) commits exist after the release build — all subsequent commits are documentation only — so the packaged release binary still represents the current application source.

## 2. Phase status

| Phase | Status | Gate | Notes |
|---|---|---|---|
| Phase 0 — Release baseline | **IN PROGRESS / GUI BLOCKED** | Must complete before Phase 1 | Environment verified; telemetry implemented, build + smoke pass; 4K and 720p dev-server sessions captured as debug-only evidence; packaged GUI matrix awaiting authorized human execution |
| Phase 1 — Restart attribution | NOT STARTED | Phase 0 gate | Instrumentation only |
| Phase 2 — Still raster correction | NOT STARTED | Phase 0 gate + Phase 1 | Highest-confidence fix |
| Phase 3 — Buffered prefetch | NOT STARTED | Evidence-gated | May close as `NOT JUSTIFIED` |
| Phase 4 — Async still acquisition | NOT STARTED | Concurrency design gate | May close as `NOT JUSTIFIED` |
| Phase 5 — Presentation reliability | NOT STARTED | Phases 0–4 completed | Composition identity + deadline policy |
| Final acceptance | NOT STARTED | All phases closed | Packaged 720p/4K matrix + independent audit |

## 3. Commit ledger

- `592b89ccb5c76a13288b7a0b4abfb45f98ccf757` — Phase 0 resource telemetry (instrumentation only). Files: `apps/desktop/src-tauri/src/resource_telemetry.rs`, `resource_telemetry_platform.rs`, `resource_telemetry_pdh.rs`, `lib.rs`, `app.rs`, `commands/system.rs`; docs: Phase 0 baseline, test ledger, decision log, benchmark history, this tracker. Verification: 6 targeted tests, 1107 shell lib tests (0 failed, 1 ignored), release build, release smoke. No preview behaviour change.

## 4. Known constraints carried into execution

- Manual GUI interaction is **not authorized** for automation (no Playwright, no prohibited GUI automation). If the packaged GUI matrix cannot be executed autonomously, the exact manual procedure will be prepared and the unperformed operations recorded as awaiting human execution — never reported as passed.
- All Git commits remain local. No push, PR or merge.
- Phase 0 telemetry is instrumentation-only; no preview behaviour changes before the baseline is complete.
