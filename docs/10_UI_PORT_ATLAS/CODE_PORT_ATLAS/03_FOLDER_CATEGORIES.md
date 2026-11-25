# Folder categories — what lives where

This document tells a newcomer exactly where to look. Every work item is filed by **category**,
not left as loose files at the atlas root.

| Folder | Category | Contents |
|---|---|---|
| `00_MASTER_INDEX.md` | orientation | mission, source-of-truth precedence, standing rules |
| `01_METHODOLOGY.md` | process | five stages, dataset rules, verification and acceptance gates |
| `02_CODE_CENSUS.md` | evidence | every TS/TSX/Rust file count and read status; extracted source facts |
| `03_PANEL_ADOPTION_PLAN.md` | plan | P01–P16 ordered panel list and scope boundaries |
| `03_FOLDER_CATEGORIES.md` | orientation | this file |
| `04_CHECK_CARDS/` | stage 1 | one `Pxx_<panel>_check.json` per panel, written before implementation |
| `05_DATASETS/` | stage 2 | dataset index and capture/measurement cross-references |
| `06_PARITY_LEDGER.md` | stage 5 | per-panel five-stage evidence rows + eight-state report |
| `07_DECISIONS.md` | governance | every autonomous decision: question → answer → reasoning → action |
| `08_PROGRESS_STATE.json` | state | machine-readable per-panel stage status |
| `09_PANEL_WORK/` | stage 3–5 detail | one folder per panel: implementation notes, verification, superimposition, audit |
| `tools/` | tooling | local gate/scan helpers |
| `README_AUDIT.md` | audit | independent audit checklist template and risk register |

## Panel work folder layout

`09_PANEL_WORK/Pxx_<panel>/README.md` is the per-panel index. It categorises the work into:

1. **Read** — source files actually opened, with paths.
2. **Dataset** — captures and measurements created *before* code changes.
3. **Implemented** — Rust modules and the production call path.
4. **Verified** — mutation check and suite tail.
5. **Compared** — superimposition artifact and honest metric label.
6. **Deferred / limitations** — what was deliberately not done and why.

Pixels and measurements remain in `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/` (the shared capture store); panel folders
hold the written record and links, not duplicate binaries.
