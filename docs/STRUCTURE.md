# Documentation structure

This is the canonical placement map for `docs/`. It was rewritten on 2026-11-25
after the full physical regroup; the migration record is in
`00_GOVERNANCE/PATH_MIGRATION.md`.

## Top level

`docs/` keeps its 12 root files at the root because code, tools and other docs
refer to them **by bare name** (`DECISIONS.md`, `PROGRESS.md`,
`GPUI_PORT_CHECKLIST.md`, `DECISIONS_GPUI_PORT.md`, `AGENTS.md`). They are a
governance layer, not a folder. Everything else lives in one of eight categories.

| Category | Contains | Start here |
|---|---|---|
| `00_GOVERNANCE/` | Migration manifest, path map, category READMEs | `00_GOVERNANCE/README.md` |
| `10_UI_PORT_ATLAS/` | `UI_PARITY_ATLAS`, `CODE_PORT_ATLAS`, `DEEP_ANALYSIS`, `gpuui_conversion`, `all-about-front-end` | `10_UI_PORT_ATLAS/README.md` |
| `20_SUBSYSTEM_SPECS/` | `audio`, `browser-agent`, `CAPTION_ENGINE_OFFLINE_PORT`, `features`, `icons`, `integration`, `native-core`, `Version_control_subsystem` | `20_SUBSYSTEM_SPECS/README.md` |
| `30_PREVIEW_PERFORMANCE/` | `preview-performance`, `bench`, `evidence` | `30_PREVIEW_PERFORMANCE/README.md` |
| `40_ARCHITECTURE_SURVEYS/` | `architecture`, `story`, `system_INFO` | `40_ARCHITECTURE_SURVEYS/README.md` |
| `50_ENGINEERING_HYGIENE/` | `engineering` | `50_ENGINEERING_HYGIENE/README.md` |
| `60_RELEASE/` | `release` | `60_RELEASE/README.md` |
| `70_ULTIMATE_STRESS_TEST/` | Planned full front-to-back editor stress test: charter, plan, fixture, runbooks, coverage, capture, benchmarks, raw evidence, analysis, remediation, reports | `70_ULTIMATE_STRESS_TEST/README.md` |

## Root files (do not move without rewriting bare-name references)

| File | Role | Status |
|---|---|---|
| `00_INDEX.md` | Navigation index | Regenerated 2026-11-25 |
| `STRUCTURE.md` | This file | Canonical |
| `DECISIONS.md` | Closed audio-mission decision log | Historical; do not re-execute |
| `PROGRESS.md` | Closed audio-mission progress | Historical |
| `AGENTS.md` | Pasted audio-engine prompt | **Record only** — not session instructions |
| `DECISIONS_GPUI_PORT.md` | GPUI-port decisions | Active |
| `GPUI_PORT_CHECKLIST.md` | Intent register, **not** evidence | Active but not proof |
| `GPUI_NATIVE_UI_CONVERSION_PLAN.md` | "PLAN ONLY", superseded GPUI definition | Historical |
| `OCTAVIUS_REACT_TO_RUST_BRIDGE_ENDPOINTS_SPECIFICATIONS.md` | Bridge endpoint spec | Reference |
| `REACT_CODEBASE_ANALYSIS.md` | Analysis of 483 React files | Source |
| `REACT_GLOBALIZATION_PLAN.md` | Working checklist | Companion |
| `REACT_ANIMATION_GLOBALIZATION_PLAN.md` | Revised animation plan | Supersedes earlier version |

## Important rule about `AGENTS.md`

`docs/AGENTS.md` is a pasted autonomous prompt for a **different** subsystem
(the audio engine). `CODE_PORT_ATLAS/07_DECISIONS.md` D-CP-1 and
`UI_PARITY_ATLAS/DECISIONS_R13.md` establish that it is record-only and must not
be treated as instructions for UI/GPUI work. Keep it as history.

## Naming conventions

- `00_MASTER_INDEX.md` / `00_INDEX.md` — family entry point.
- `01_`, `02_`, … — numbered lifecycle documents within a family (not global).
- `*_IMPLEMENTATION_REPORT.md`, `*_INDEPENDENT_AUDIT.md`,
  `*_ACCEPTANCE_RECORD.md` — VCS maintenance pattern.
- `YYYY-MM-DD` suffix — dated session/decision records.
- Status markers in headers: "source of truth", "authoritative", "frozen",
  "intent register", "PLAN ONLY", "Documentation only".

## Historical paths

Read logs, evidence manifests, measurement JSONs and captured logs are
**historical snapshots** and intentionally keep their pre-migration `docs/...`
strings. Do not "fix" them: that would falsify evidence. Use
`00_GOVERNANCE/PATH_MIGRATION.md` to resolve an old path to its new location.
