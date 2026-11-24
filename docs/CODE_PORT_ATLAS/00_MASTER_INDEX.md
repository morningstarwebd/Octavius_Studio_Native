# CODE PORT ATLAS — master index

Purpose: durable working record for **React/Next.js → Rust/GPUI logic adoption**, panel by panel.
This is the sibling of `docs/UI_PARITY_ATLAS/`. The UI atlas proves *visual* parity; this atlas
records *behavioural* adoption: reading the real source, wiring engine commands, verifying with
mutation-checked guards, and re-checking the UI against a fresh dataset.

Created 2026-11-24. All paths are relative to `D:\Octavius_Studio_Native` unless absolute.

## Sources of truth (precedence, never inverted)

1. Deployed built export `apps/editor-ui/out`, served at `http://127.0.0.1:3000` — visual truth.
2. Actual TypeScript/TSX source under `apps/editor-ui/src/**` — behavioural arbiter.
3. Actual Rust source under `apps/native-gpui/src/**`, `rust/engine/crates/**`,
   `apps/desktop/src-tauri/src/**` — implementation under test.
4. `docs/UI_PARITY_ATLAS/measurements/**` and `captures/**` — recorded geometry/evidence.
5. Documentation — claims to verify against 1–4, never a substitute for them.

## Folder map

| Path | Contents |
|---|---|
| `01_METHODOLOGY.md` | five-stage per-panel protocol, dataset rules, acceptance gates |
| `02_CODE_CENSUS.md` | every code file, grouped by subsystem, with read status and evidence extracts |
| `03_PANEL_ADOPTION_PLAN.md` | panel order, scope boundaries, standing constraints |
| `04_CHECK_CARDS/` | one `Pxx_<panel>_check.json` per panel before implementation |
| `05_DATASETS/` | dataset metadata; pixels/measurements live in `docs/UI_PARITY_ATLAS/` |
| `06_PARITY_LEDGER.md` | per-panel five-stage evidence rows and eight-state classification |
| `07_DECISIONS.md` | every autonomous decision, with question/answer/reasoning |
| `08_PROGRESS_STATE.json` | machine-readable panel state, updated at each gate |
| `README_AUDIT.md` | independent audit template (implementing session ≠ auditing session) |
| `tools/` | local gate/scan helpers; heavy capture tools stay in `UI_PARITY_ATLAS/tools/` |

## Standing rules

- Never implement from memory. Every panel starts with a CHECK card grounded in source + dataset.
- Never assume a file's behaviour from its name; read it. `02_CODE_CENSUS.md` records coverage.
- Rust owns domain logic; GPUI panels dispatch typed `EditorCommand`s through `EngineBridge`.
- Every new guard is mutation-checked: break → RED, restore → GREEN. No vacuous guards.
- Native-only surfaces (VCS, real preview frames, export runner, screen capture, real media
  import/waveforms/silence analysis, power-word detection, connectors) are **Deferred**, not failures.
- Commits are authorized; commit code with its evidence. Push only on explicit request.
- When docs conflict with green tests or built export, the test/export wins; record in `07_DECISIONS.md`.
