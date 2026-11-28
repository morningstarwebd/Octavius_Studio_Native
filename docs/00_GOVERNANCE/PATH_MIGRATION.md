# Path migration map (2026-11-25)

Full physical regroup of all 21 top-level docs folders into 7 categories.
Backup: `C:\Users\jishu\AppData\Local\Temp\opencode\docs-backup-20261125`
(1,436 files, 591 MB, verified count match). Pre-move hashes:
`00_GOVERNANCE/MANIFEST_BEFORE.csv`.

| Old path | New path |
|---|---|
| `docs/UI_PARITY_ATLAS` | `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS` |
| `docs/all-about-front-end` | `docs/10_UI_PORT_ATLAS/all-about-front-end` |
| `docs/CODE_PORT_ATLAS` | `docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS` |
| `docs/DEEP_ANALYSIS` | `docs/10_UI_PORT_ATLAS/DEEP_ANALYSIS` |
| `docs/gpuui_conversion` | `docs/10_UI_PORT_ATLAS/gpuui_conversion` |
| `docs/audio` | `docs/20_SUBSYSTEM_SPECS/audio` |
| `docs/browser-agent` | `docs/20_SUBSYSTEM_SPECS/browser-agent` |
| `docs/integration` | `docs/20_SUBSYSTEM_SPECS/integration` |
| `docs/native-core` | `docs/20_SUBSYSTEM_SPECS/native-core` |
| `docs/CAPTION_ENGINE_OFFLINE_PORT` | `docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT` |
| `docs/features` | `docs/20_SUBSYSTEM_SPECS/features` |
| `docs/icons` | `docs/20_SUBSYSTEM_SPECS/icons` |
| `docs/Version_control_subsystem` | `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem` |
| `docs/preview-performance` | `docs/30_PREVIEW_PERFORMANCE/preview-performance` |
| `docs/bench` | `docs/30_PREVIEW_PERFORMANCE/bench` |
| `docs/evidence` | `docs/30_PREVIEW_PERFORMANCE/evidence` |
| `docs/architecture` | `docs/40_ARCHITECTURE_SURVEYS/architecture` |
| `docs/system_INFO` | `docs/40_ARCHITECTURE_SURVEYS/system_INFO` |
| `docs/story` | `docs/40_ARCHITECTURE_SURVEYS/story` |
| `docs/engineering` | `docs/50_ENGINEERING_HYGIENE/engineering` |
| `docs/release` | `docs/60_RELEASE/release` |

## What was rewritten

All active text references (Markdown, JSON config, `.mjs/.js/.ts/.tsx/.py/.ps1/.rs/.toml/.yaml/.xml/.html`, `.gitignore`,
`Readme.md`) were updated: **217 files, 788 replacements**. This includes
`apps/editor-ui/tests/agent-x-parity-matrix.test.ts`,
`scripts/generate-audio-matrix.ts`, `tools/inventory.py`, `tools/gen-donor-matrix.py`,
`tools/source_path_deps.py`, `apps/desktop/src-tauri/build.rs`,
`apps/native-gpui/Cargo.toml` and `src/main.rs`, and
`docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/*`.

Two Markdown links that climbed above their old family were corrected by adding
one `../` level in
`docs/40_ARCHITECTURE_SURVEYS/system_INFO/native-engine/NATIVE_MIGRATION_PLAN_V2.md`.

`.gitignore` now ignores `/docs/30_PREVIEW_PERFORMANCE/evidence/`; the 14 raw
logs in that folder remain untracked and excluded from commits.

## What was deliberately NOT rewritten

Historical snapshots keep their original path strings, because changing them
would falsify the evidence:

- `DEEP_ANALYSIS/01_READ_LOGS/*.jsonl` (reader logs)
- `DEEP_ANALYSIS/06_EVIDENCE_INDEX/*.csv` and its README
- `UI_PARITY_ATLAS/measurements/*.json`
- `UI_PARITY_ATLAS/captures/**`
- `UI_PARITY_ATLAS/behavioral/runs/**` (CDP logs from this session)
- `30_PREVIEW_PERFORMANCE/evidence/**`

A remaining hit on an old path inside those trees is expected. Use the table
above to resolve it.

## 2026-11-28 — editor-UI / desktop document extraction

Documentation was removed from application source trees and placed in `docs/`.
Historical manifests and ledgers intentionally retain the old paths; resolve
them with this table rather than editing the evidence.

| Old path | New path |
|---|---|
| `apps/editor-ui/INTERACTION.md` | `docs/20_SUBSYSTEM_SPECS/frontend/INTERACTION.md` |
| `apps/editor-ui/video_rendering_effects_animations_pipeline.md` | `docs/20_SUBSYSTEM_SPECS/frontend/video_rendering_effects_animations_pipeline.md` |
| `apps/editor-ui/src/features/editor/player/docs/HANDOFF-cut-telemetry.md` | `docs/20_SUBSYSTEM_SPECS/frontend/HANDOFF-cut-telemetry.md` |
| `apps/desktop/MANUAL_TEST_CHECKLIST.md` | `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_CHECKLIST.md` |

Deleted (not moved): `apps/editor-ui/src/features/editor/ENGINE_MIGRATION_PLAN.md`
— self-declared ARCHIVE of a completed migration, pointed to a nonexistent
replacement, and had no inbound references.

Kept in place by design: `README.md` files, `apps/editor-ui/tests/fixtures/donor-transition-ids.txt`
(read by `adopted-transitions.test.ts`), and license/runtime assets under
`apps/desktop/src-tauri/`.
