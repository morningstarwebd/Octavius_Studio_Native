# CODE PORT ATLAS — master index

Purpose: durable working record for **React/Next.js → Rust/GPUI logic adoption**, panel by panel.
This is the sibling of `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/`. The UI atlas proves *visual* parity; this atlas
records *behavioural* adoption: reading the real source, wiring engine commands, verifying with
mutation-checked guards, and re-checking the UI against a fresh dataset.

Created 2026-11-24. All paths are relative to `D:\Octavius_Studio_Native` unless absolute.

## Sources of truth (precedence, never inverted)

1. Deployed built export `apps/editor-ui/out`, served at `http://127.0.0.1:3000` — visual truth.
2. Actual TypeScript/TSX source under `apps/editor-ui/src/**` — behavioural arbiter.
3. Actual Rust source under `apps/native-gpui/src/**`, `rust/engine/crates/**`,
   `apps/desktop/src-tauri/src/**` — implementation under test.
4. `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/**` and `captures/**` — recorded geometry/evidence.
5. Documentation — claims to verify against 1–4, never a substitute for them.

## Folder map

| Path | Contents |
|---|---|
| `01_METHODOLOGY.md` | five-stage per-panel protocol, dataset rules, acceptance gates |
| `02_CODE_CENSUS.md` | every code file, grouped by subsystem, with read status and evidence extracts |
| `03_PANEL_ADOPTION_PLAN.md` | panel order, scope boundaries, standing constraints |
| `04_CHECK_CARDS/` | one `Pxx_<panel>_check.json` per panel before implementation |
| `05_DATASETS/` | dataset metadata; pixels/measurements live in `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/` |
| `06_PARITY_LEDGER.md` | per-panel five-stage evidence rows and eight-state classification |
| `07_DECISIONS.md` | every autonomous decision, with question/answer/reasoning |
| `08_PROGRESS_STATE.json` | machine-readable panel state, updated at each gate |
| `03_FOLDER_CATEGORIES.md` | explicit category guide — what each folder contains |
| `09_PANEL_WORK/` | one folder per panel, categorised as Read / Dataset / Implemented / Verified / Compared / Deferred |
| `09_AUTONOMOUS_IMPLEMENTATION_PROMPT.md` | cold-start, self-contained instruction set to convert and wire everything into GPUI |
| `README_AUDIT.md` | independent audit template (implementing session ≠ auditing session) |
| `tools/` | local gate/scan helpers; heavy capture tools stay in `UI_PARITY_ATLAS/tools/` |

## Current state (uncommitted work)

- All TS/TSX/Rust source files were read by parallel agents; coverage is recorded in `02_CODE_CENSUS.md`.
- P01 Media bin: five stages complete; see `09_PANEL_WORK/P01_media_bin/README.md`.
- P02 Timeline core (selection-driven Delete/Split/Clone): five stages complete; see
  `09_PANEL_WORK/P02_timeline_core/README.md`.
- P03 Effect Controls (typed property dispatch): five stages complete; see
  `09_PANEL_WORK/P03_effect_controls/README.md`.
- P04 Text tab (typed atomic details patches): five stages complete; see
  `09_PANEL_WORK/P04_text_tab/README.md`.
- P05 Subtitle tab (typed dispatch + galleries): five stages complete; see
  `09_PANEL_WORK/P05_subtitle_tab/README.md`.
- P06 Transitions + chips (caller-owned id, real guards, donor→hostKind, applied chips): five stages
  complete; see `09_PANEL_WORK/P06_transitions/README.md`.
- P07 Source monitor (typed source DTO, frame-derived timecodes, insert-to-timeline): five stages
  complete; see `09_PANEL_WORK/P07_source_monitor/README.md`.
- P07b FilmCraft Source Monitor behaviour adoption (React only): donor transport/editing + view
  tools adopted, 13 implementation modules, two high-severity audit findings remediated;
  see `13_SOURCE_MONITOR_FILMCRAFT_ADOPTION.md`. GPUI parity and browser E2E remain Deferred.
- P08 Program transport (click-to-seek, frame-snapped stepping, clip volume targets): five stages
  complete; see `09_PANEL_WORK/P08_program_transport/README.md`.
- P13 Screen recording UI (four-tool local selection): five stages complete; see
  `09_PANEL_WORK/P13_recording_ui/README.md`.
- P11 Keyframes (typed keyframe commands, split keyframes panel): five stages complete.
- P12 Video scopes (chrome exact, analysis Deferred): five stages complete.
- P14 Workspaces (lowercase SET_LAYOUT state; bodies Deferred): five stages complete.
- P15 Chrome motion (exact geometry, documented approximations): five stages complete.
- P09 Navbar/menus/shortcuts (typed combos + phase-safe window handler + text-focus guard; portal
  dropdowns Deferred) — five stages recorded, partial adoption, audit PASS.
- P10 Context menus (all enabled rows command-backed, 100% gate audit PASS) — five stages complete.
- P11 Keyframes (typed commands; shell strip callbacks remain Deferred) — five stages complete,
  re-audit pending.
- P16 final end-to-end wiring audit is in progress.
- No commits are being made per the latest user instruction; the two commits `c4f64fce9` and
  `b4de35c38` predate that instruction and were not pushed after it.

## Standing rules

- Never implement from memory. Every panel starts with a CHECK card grounded in source + dataset.
- Never assume a file's behaviour from its name; read it. `02_CODE_CENSUS.md` records coverage.
- Rust owns domain logic; GPUI panels dispatch typed `EditorCommand`s through `EngineBridge`.
- Every new guard is mutation-checked: break → RED, restore → GREEN. No vacuous guards.
- Native-only surfaces (VCS, real preview frames, export runner, screen capture, real media
  import/waveforms/silence analysis, power-word detection, connectors) are **Deferred**, not failures.
- No commits are authorized for this conversion; keep all work uncommitted. Push only on explicit
  request. (Supersedes the earlier "commits are authorized" line; see the note above.)
- When docs conflict with green tests or built export, the test/export wins; record in `07_DECISIONS.md`.
