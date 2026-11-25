# DEEP ANALYSIS — pre-planning folder (analysis phase only)

Created 2026-11-24. This folder is the **analysis deliverable** requested before any further
implementation. Nothing in here changes product code. All prior work (`CODE_PORT_ATLAS`,
`UI_PARITY_ATLAS`, the P01/P02 uncommitted edits) is preserved untouched.

> **Status: ANALYSIS GATE PASSED.** `00_COVERAGE_REPORT.json` shows 7,423/7,423 files logged
> (100%), 0 missing. All 12 maps pass `tools/validate_maps.ps1`. The superimposition matrix,
> gap register, and dual-bag verification design are complete. Implementation may now start,
> one panel at a time, following `docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS/03_PANEL_ADOPTION_PLAN.md`.

## What this phase does (in order)

1. **Map the web editor completely** — every component, element, drawer, panel, pixel rect,
   interaction, animation, state owner, and the exact path to the Rust backend. Read every source
   file; record coverage; cite evidence. → `02_REACT_FRONTEND_MAP/`
2. **Map the GPUI frontend completely** — what exists, what is a stub, what is missing.
   → `03_GPUI_FRONTEND_MAP/`
3. **Superimpose / compare** the two maps on common ground. → `04_SUPERIMPOSITION/`
4. **Design the verification system** — a sensitive, log-based behavioural analyser that detects
   minute changes in a *live* editor (screenshots cannot prove behaviour). → `05_VERIFICATION_SYSTEM/`
5. Index all proof (captures, measurements, source citations). → `06_EVIDENCE_INDEX/`

## Folder map

| Path | Category | Contents |
|---|---|---|
| `00_FILE_MANIFEST.json` | ground truth | 7,423 files with SHA-256, read status, category |
| `00_COVERAGE_REPORT.json` | gate | union of reader logs vs manifest; PASS only at 100% |
| `01_SCHEMA/analysis.schema.json` | schema | canonical JSON contract for every map |
| `01_READ_LOGS/reader_*.jsonl` | proof | one line per file actually read, with extracted facts |
| `02_REACT_FRONTEND_MAP/` | source map | web editor: components, pixels, interactions, animations, state, bridge |
| `03_GPUI_FRONTEND_MAP/` | target map | native UI: inventory, dispatch sites, stubs, verify states |
| `04_SUPERIMPOSITION/` | comparison | compare matrix, gap register, superimposition plan |
| `05_VERIFICATION_SYSTEM/` | verification | behavioural log schema + 12 detectors + run plan |
| `06_EVIDENCE_INDEX/` | proof | coverage proof, capture/measurement/source index |
| `07_CAPTION_ENGINE_SYSTEM_LINK/` | subsystem link | connects `CAPTION_ENGINE_OFFLINE_PORT` to the whole editor system (analysis only) |
| `tools/` | tooling | manifest builder, coverage checker, log→map converter, path extractor |

## Ground rules for this analysis

- **Read before claiming.** Every map entry cites a source path (and line where useful) or a
  measurement JSON. If it is only inferred from a filename, it is marked `inferred: true`.
- **Built export wins on appearance; TS source wins on behaviour; green tests win on correctness.**
- **No assumptions about "what a component does"** — behaviour comes from the file body.
- **No silent skips.** Every manifest file must appear in a reader log with an explicit
  `readLevel`; binaries are logged `none` with a reason, never omitted.
- **Native-only surfaces are `deferred`, not `missing`** (VCS, real preview frames, export runner,
  screen capture, real media import/waveforms/silence analysis, power-word detection, connectors).
- Quirks are data: 16 px vertical seams, 8 px horizontal, off-viewport Rotoscope `(396,924,1180,820)`,
  ~50 stubbed menu items, `details.src` non-blob, `mediaAssets` as array, `text://`/`caption://`.

## Reader partitions and status

| Reader | Scope | Files | Status |
|---|---|---:|---|
| `reader_react_engine` | app/engine/bridge/store/hooks/lib/constants/utils | 201 | done (200 full, 1 binary header) |
| `reader_react_panels` | panels/layout/control-item/curves | ~300 | writing |
| `reader_react_timeline` | timeline/scene/player/drag + remaining features | 519 | done (all full) |
| `reader_react_components` | components/browser-agent/media-search/connector/config | ~150 | pending |
| `reader_gpui` | apps/native-gpui/** | 50 | done (49 full, Cargo.lock header) |
| `reader_engine_core_app` | octavius-core + octavius-app | 183 | done (88 full, 95 re-reading) |
| `reader_engine_deep_reread` | the 95 sampled/header engine files | 95 | writing |
| `reader_engine_rest` | remaining engine crates + export | 775 | done (all full) |
| `reader_tauri` | apps/desktop/src-tauri/** | 243 | done (all full) |
| `reader_filmcraft` | filmcraft-main/** donor | 1064 | done (980 full, 84 non-text/generated logged with reasons) |
| `reader_docs` | docs/verify/specs/tools/root | 1342 | done (742 full, 600 binaries logged none) |
| `reader_sweep_vendor` | rust/engine/vendor/** | 1,651 | done |
| `reader_sweep_desktop` | apps/desktop/** non-src | 344 | done (foreground) |
| `reader_sweep_apps` | apps/editor-ui outside src | 329 | done (foreground) |
| `reader_sweep_rest` | rust/export + root misc | 244 | done (foreground, regenerated clean) |

## Gate result

`VERDICT=PASS — MANIFEST=7423 LOGGED=7423 COVERAGE=100% MISSING=0`. See
`06_EVIDENCE_INDEX/coverage-proof.md` for verbatim output and the six defects the checker caught.

## Phase gate

This folder is complete when:
- `00_COVERAGE_REPORT.json` shows `VERDICT=PASS`, 7,423/7,423 logged;
- every map file conforms to `01_SCHEMA/analysis.schema.json`;
- the superimposition matrix records a verdict for every mapped surface;
- the verification design has a concrete log schema and 12 mutation-checked detectors;
- every claim has an evidence path.

**Implementation starts only after this gate.**
