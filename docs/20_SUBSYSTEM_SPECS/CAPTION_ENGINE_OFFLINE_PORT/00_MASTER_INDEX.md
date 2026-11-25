# Caption Engine → Offline Rust Port — Master Index

**Document set ID:** `CAPTION_ENGINE_OFFLINE_PORT`
**Status:** `Documentation only — no implementation. Nothing in this set is code.`
**Created:** 2026-11-25
**Source system:** `D:\Octavius_Studio_Native\power-word-detection\`
**Target system:** in-process Rust library crate `octavius-captions` inside `rust/engine/crates/`, consumed by the Octavius Studio editor.

> **Scope clarification (2026-11-25, authoritative):** the crate takes an **audio file produced from the editor timeline** and returns **typed caption segments with per-word timings and `is_power` flags**. The editor places those as caption layers on the timeline. **SRT/VTT generation, subtitle burn-in and caption export are NOT part of this conversion** — the editor's existing export system owns them. Consequently the crate has **no ffmpeg dependency** and no video-input path.

---

## 1. Purpose

This document set is the **complete conversion contract** for moving the Python "power word detection / caption engine" into the offline editor. It exists so that:

1. **No logic is missed** — every function, branch, threshold, constant, fallback and bug of the source system is enumerated in `02_DATASETS/logic-inventory.json` and checked off in `04_LOGIC_PRESERVATION_LEDGER.md`.
2. **Every file has a decision** — port, replace, drop, or defer — recorded in `02_DATASETS/file-inventory.json`.
3. **The target is production-grade**, not a translation: typed boundaries, fail-closed behavior, deterministic outputs, testability, separability, and a maintenance/release story (`08_MAINTENANCE_AND_RELEASE.md`).
4. **Data is machine-readable** — all inventories, decisions, rules, fixtures and target modules are JSON conforming to the schemas in `01_SCHEMA/`.
5. **The plan is pre-visualized** — `03_VISUALIZATION/plan-visualization.md` contains Mermaid diagrams, and `03_VISUALIZATION/plan-graph.json` is the machine-readable graph of the same plan.
6. **Implementation can be handed off cold** — `10_AUTONOMOUS_IMPLEMENTATION_PROMPT.md` is a self-contained prompt that lets a fresh agent execute WP-01 → WP-10 end-to-end without conversation history.

---

## 2. Reading order

| # | File | What it answers |
|---|---|---|
| 1 | `01_CHARTER_AND_DECISIONS.md` | What we are building, constraints, and the decisions already locked |
| 2 | `02_CURRENT_SYSTEM_ANALYSIS.md` | How the Python system actually behaves today, including its bugs |
| 3 | `03A1_CAPTION_ENGINE_SPECS_CORE.md` | File-by-file spec: pipeline, audio, transcription, quality, alignment |
| 4 | `03A2_CAPTION_ENGINE_SPECS_TEXT.md` | File-by-file spec: text logic, scoring, validation, retry, logging |
| 5 | `03A3_CAPTION_ENGINE_SPECS_POWER_AND_CONFIG.md` | File-by-file spec: config, power words, renderer (dropped) |
| 6 | `03B_BACKEND_SPECS.md` | File-by-file spec: FastAPI server (what is dropped vs. preserved) |
| 7 | `03C_SUPPORT_FILE_SPECS.md` | requirements, README, .env, start.bat, tests, frontend, data |
| 8 | `04_LOGIC_PRESERVATION_LEDGER.md` | The "never miss anything" checklist and parity rules |
| 9 | `05_TARGET_ARCHITECTURE.md` | The Rust crate design, API, model manager, integration boundary |
| 10 | `06_CONVERSION_PLAN.md` | Phased work packages, acceptance criteria, production gates |
| 11 | `07_TEST_AND_PARITY_DATA.md` | Test strategy, golden datasets, parity procedure |
| 12 | `08_MAINTENANCE_AND_RELEASE.md` | Updates, versioning, model/language/rule maintenance |
| 13 | `09_RISKS_AND_OPEN_ITEMS.md` | Known quality gaps, unresolved items, traps |
| 14 | `03_VISUALIZATION/plan-visualization.md` | Diagrams: current flow, target map, data flow, state machine |
| 15 | `01_SCHEMA/*.schema.json` | Schemas for every JSON dataset |
| 16 | `02_DATASETS/*.json` | The datasets themselves |
| 17 | `10_AUTONOMOUS_IMPLEMENTATION_PROMPT.md` | Self-contained prompt for a fresh implementation agent |
| 18 | `11_IMPLEMENTATION_REPORT.md` | Actual implementation status, commands, results, decisions and limitations |

---

## 3. Directory layout of this document set

```
docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/
├── 00_MASTER_INDEX.md                          ← this file
├── 01_CHARTER_AND_DECISIONS.md
├── 02_CURRENT_SYSTEM_ANALYSIS.md
├── 03A1_CAPTION_ENGINE_SPECS_CORE.md
├── 03A2_CAPTION_ENGINE_SPECS_TEXT.md
├── 03A3_CAPTION_ENGINE_SPECS_POWER_AND_CONFIG.md
├── 03B_BACKEND_SPECS.md
├── 03C_SUPPORT_FILE_SPECS.md
├── 04_LOGIC_PRESERVATION_LEDGER.md
├── 05_TARGET_ARCHITECTURE.md
├── 06_CONVERSION_PLAN.md
├── 07_TEST_AND_PARITY_DATA.md
├── 08_MAINTENANCE_AND_RELEASE.md
├── 09_RISKS_AND_OPEN_ITEMS.md
├── 10_AUTONOMOUS_IMPLEMENTATION_PROMPT.md
├── 11_IMPLEMENTATION_REPORT.md
├── 01_SCHEMA/
│   ├── file-inventory.schema.json
│   ├── logic-item.schema.json
│   ├── target-module.schema.json
│   ├── test-case.schema.json
│   ├── decision.schema.json
│   ├── pipeline-config.schema.json
│   ├── caption-result.schema.json
│   ├── model-manifest.schema.json
│   ├── progress-event.schema.json
│   ├── plan-graph.schema.json
│   └── power-word-rules.schema.json
├── 02_DATASETS/
│   ├── file-inventory.json
│   ├── logic-inventory.json
│   ├── target-modules.json
│   ├── test-cases.json
│   ├── decisions.json
│   ├── pipeline-config.json
│   ├── power-word-rules.json
│   ├── dependency-map.json
│   ├── parity-golden-fixtures.json
│   └── progress-events.json
└── 03_VISUALIZATION/
    ├── plan-visualization.md
    └── plan-graph.json
```

---

## 4. Source inventory at a glance

| Area | Files | Conversion action |
|---|---|---|
| `caption_engine/` | 24 Python files (incl. `__init__.py`) | ~11 port to Rust logic, 4 replace with C/C++ engines, 5 drop/optional (incl. renderer + video extraction), 4 config/observability |
| `backend/` | 9 Python files | All dropped; 1 logic fragment preserved (intensity validation). No export/burn-in fragment — export belongs to the editor |
| `frontend/` | 26 TS/JS/config files | Dropped — editor UI replaces it |
| `tests/` | 2 files | 20 tests ported to Rust unit/contract tests |
| Root support | 5 files | `requirements.txt`, `README.md`, `.env.template`, `start.bat`, `.gitignore` → documented, replaced by Rust build/install docs |

Exact per-file actions are in `02_DATASETS/file-inventory.json`.

---

## 5. Locked decisions (summary)

| ID | Decision |
|---|---|
| D-01 | Full rewrite of the backend in Rust. No Python at runtime. |
| D-02 | No HTTP server, no WebSocket, no SQLite job DB — in-process library inside the editor. |
| D-03 | Fully offline **inference**; one-time user-triggered model download via a Rust Model Manager, with local-file import for air-gapped installs. |
| D-04 | `whisper.cpp` (C/C++) via `whisper-rs`, model `whisper-large-v3` GGUF — the same model Groq used. |
| D-05 | `llama.cpp` (C/C++) via `llama-cpp-rs`, default Qwen3-8B Q4_K_M (~5 GB); Lite profile Qwen3-1.7B (~1 GB). |
| D-06 | Power-word detection becomes **fully deterministic** (7-tier rules). No LLM call for power words. |
| D-07 | Quality is the default profile; Lite exists for low-RAM/slow-network users. No silent quality downgrade. |
| D-08 | Core crate is UI-agnostic; shell adapters (Tauri first, GPUI second) come after the crate is stable. |
| D-09 | Every source behavior is catalogued; parity is measured on golden samples before ship. |
| D-10 | Documentation first. No implementation code until this set is approved. |
| D-11 | Input is **timeline audio**; output is **caption-layer data**. No SRT/VTT, no subtitle burn-in, no caption export — the editor's export system owns that. |
| D-12 | **No ffmpeg in the core crate.** Timeline audio is supplied as PCM WAV; decoding, chunking and fading happen in Rust. |

Full decision records: `02_DATASETS/decisions.json`.

---

## 6. Status vocabulary (repo rule §16)

Every later implementation report must label each item with one of:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

This documentation set is at `Documentation complete` only; no implementation state is claimed anywhere in it.
