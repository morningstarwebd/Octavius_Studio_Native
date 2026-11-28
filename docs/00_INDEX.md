# Octavius Studio Native — Documentation Index

Regenerated **2026-11-25** after the full physical regroup. The previous version
was stale (2026-11-19, 276 documents, broken `\$k\` placeholders) and is replaced.
Placement rules: [`STRUCTURE.md`](STRUCTURE.md). Migration record:
[`00_GOVERNANCE/PATH_MIGRATION.md`](00_GOVERNANCE/PATH_MIGRATION.md).

All paths below are relative to this file (`docs/`). "Historical" means keep for
context, do not use as current truth.

## 00 — Governance (root files)

| Document | Role |
|---|---|
| [`STRUCTURE.md`](STRUCTURE.md) | Canonical placement map |
| [`00_GOVERNANCE/README.md`](00_GOVERNANCE/README.md) | Migration artifacts |
| [`DECISIONS_GPUI_PORT.md`](DECISIONS_GPUI_PORT.md) | GPUI-port decisions |
| [`GPUI_PORT_CHECKLIST.md`](GPUI_PORT_CHECKLIST.md) | Intent register, not evidence |
| [`DECISIONS.md`](DECISIONS.md) | Closed audio-mission decisions (historical) |
| [`PROGRESS.md`](PROGRESS.md) | Closed audio-mission progress (historical) |
| [`AGENTS.md`](AGENTS.md) | Pasted audio prompt — **record only**, not instructions |
| [`GPUI_NATIVE_UI_CONVERSION_PLAN.md`](GPUI_NATIVE_UI_CONVERSION_PLAN.md) | PLAN ONLY; superseded GPUI definition (historical) |
| [`OCTAVIUS_REACT_TO_RUST_BRIDGE_ENDPOINTS_SPECIFICATIONS.md`](OCTAVIUS_REACT_TO_RUST_BRIDGE_ENDPOINTS_SPECIFICATIONS.md) | Bridge endpoint spec |
| [`REACT_CODEBASE_ANALYSIS.md`](REACT_CODEBASE_ANALYSIS.md) | React source analysis |
| [`REACT_GLOBALIZATION_PLAN.md`](REACT_GLOBALIZATION_PLAN.md) | Globalization checklist |
| [`REACT_ANIMATION_GLOBALIZATION_PLAN.md`](REACT_ANIMATION_GLOBALIZATION_PLAN.md) | Revised animation plan |

## 10 — UI port atlas

Start: [`10_UI_PORT_ATLAS/README.md`](10_UI_PORT_ATLAS/README.md)

| Family | Entry point | Scope |
|---|---|---|
| `UI_PARITY_ATLAS` | [`00_MASTER_INDEX.md`](10_UI_PORT_ATLAS/UI_PARITY_ATLAS/00_MASTER_INDEX.md) | Visual truth: captures, superimposition, animation atlas. Includes new [`behavioral/`](10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/README.md) session evidence. |
| `CODE_PORT_ATLAS` | [`00_MASTER_INDEX.md`](10_UI_PORT_ATLAS/CODE_PORT_ATLAS/00_MASTER_INDEX.md) | Behavioural port: check cards, parity ledger, [`10_FINAL_STATUS.md`](10_UI_PORT_ATLAS/CODE_PORT_ATLAS/10_FINAL_STATUS.md). |
| `DEEP_ANALYSIS` | [`00_INDEX.md`](10_UI_PORT_ATLAS/DEEP_ANALYSIS/00_INDEX.md) | Analysis gate: read logs, React/GPUI maps, verification design. Read-only evidence (~568 MB). |
| `all-about-front-end` | [`INDEX.md`](10_UI_PORT_ATLAS/all-about-front-end/INDEX.md) | Original pixel-accurate React captures and geometry volumes. |
| `gpuui_conversion` | [`PROGRESS_LOG.md`](10_UI_PORT_ATLAS/gpuui_conversion/PROGRESS_LOG.md) | Earlier research, panel schemas, phase reports (prior art). |

## 20 — Subsystem specs

Start: [`20_SUBSYSTEM_SPECS/README.md`](20_SUBSYSTEM_SPECS/README.md)

| Family | Note |
|---|---|
| [`audio/`](20_SUBSYSTEM_SPECS/audio/) | Audio/Transit integration; generated implementation matrix. |
| [`browser-agent/`](20_SUBSYSTEM_SPECS/browser-agent/) | Frozen browser architecture contract. |
| [`CAPTION_ENGINE_OFFLINE_PORT/`](20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/) | Caption-engine port; `11_IMPLEMENTATION_REPORT.md` is newer than its master index. |
| [`features/`](20_SUBSYSTEM_SPECS/features/) | Keyframe/mask/FilmCraft sessions. |
| [`frontend/`](20_SUBSYSTEM_SPECS/frontend/) | Editor-UI interaction standards, rendering pipeline, cut-telemetry handoff. |
| [`icons/`](20_SUBSYSTEM_SPECS/icons/) | Icon inventory. |
| [`integration/`](20_SUBSYSTEM_SPECS/integration/) | Donor/adoption matrices, Recordly migration. |
| [`native-core/`](20_SUBSYSTEM_SPECS/native-core/) | Native implementation/parity memory. |
| [`Version_control_subsystem/`](20_SUBSYSTEM_SPECS/Version_control_subsystem/) | VCS architecture and 66 maintenance docs; handover index is internally inconsistent. |

## 30 — Preview & performance

Start: [`30_PREVIEW_PERFORMANCE/README.md`](30_PREVIEW_PERFORMANCE/README.md)

| Family | Note |
|---|---|
| [`preview-performance/`](30_PREVIEW_PERFORMANCE/preview-performance/) | Repair plan v13 is frozen/authoritative. |
| [`bench/`](30_PREVIEW_PERFORMANCE/bench/) | Benchmark notes and JSON. |
| [`evidence/`](30_PREVIEW_PERFORMANCE/evidence/) | Raw logs — **git-ignored**, do not stage. |

## 40 — Architecture & surveys

Start: [`40_ARCHITECTURE_SURVEYS/README.md`](40_ARCHITECTURE_SURVEYS/README.md)

| Family | Note |
|---|---|
| [`architecture/`](40_ARCHITECTURE_SURVEYS/architecture/) | Engine consolidation + expedition reports. |
| [`system_INFO/`](40_ARCHITECTURE_SURVEYS/system_INFO/) | Legacy surveys; two files are read at runtime by tests/build. |
| [`story/`](40_ARCHITECTURE_SURVEYS/story/) | Product narrative. |

## 50 — Engineering hygiene

Start: [`50_ENGINEERING_HYGIENE/README.md`](50_ENGINEERING_HYGIENE/README.md)
— `engineering/` cleanup/dead-code/oversized-file reports.

## 60 — Release

Start: [`60_RELEASE/README.md`](60_RELEASE/README.md) — Chromium cutover,
packaging, installer plans.

## 70 — Ultimate editor stress test (planned, not executed)

Start: [`70_ULTIMATE_STRESS_TEST/README.md`](70_ULTIMATE_STRESS_TEST/README.md)

Full front-to-back test of the real editor: Tauri shell + Rust engine + native export
runtime, 48 real media files, ~56 tracks / 4h30m timeline, every effect/transition/
keyframe/curve/mask/text/subtitle option, crash/export benchmarks. Contains the charter,
plan, media/timeline specs, 13 runbooks, coverage censuses, capture contract, benchmark
method and budgets, and the `07_RAW/` evidence vault. **Nothing has been run yet.**

## Verification and caveats

- Pre-move inventory: [`00_GOVERNANCE/MANIFEST_BEFORE.csv`](00_GOVERNANCE/MANIFEST_BEFORE.csv) (1,436 files, SHA-256 each).
- Post-move checks: [`00_GOVERNANCE/VERIFICATION.md`](00_GOVERNANCE/VERIFICATION.md).
- Historical read logs, evidence manifests, measurement JSONs and CDP run logs
  intentionally retain pre-migration `docs/...` strings; resolve them with
  `PATH_MIGRATION.md` rather than editing the evidence.
