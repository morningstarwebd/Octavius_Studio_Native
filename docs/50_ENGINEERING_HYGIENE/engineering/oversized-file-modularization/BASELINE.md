# BASELINE — Oversized File Modularization

Recorded **before** the three-file pilot (2026-11-09). All commands run on Windows, PowerShell.

## Branch and commit

- Branch before work: `audio-effect-cleanup`
- Work branch: `chore/octavius-oversized-file-modularization` (created from `audio-effect-cleanup`)
- Base commit: `955ebbff2878477a7ba8a3ac3b2d741b1aab3d27` ("chore(tools): add oversized-file split helper", 2026-11-09 15:37:28 +0530)
- Parent vs `main`: this branch contains all `audio-effect-cleanup` work (VCS phase reports, split helper tool). `main` is untouched at `3ab38715fa5df5b9828336f0fd4585814cebe516`.
- Working tree at branch creation (preserved, not discarded):
  - `M tools/split_oversized_files.py` (uncommitted splitter work from the current effort)
  - `?? docs/50_ENGINEERING_HYGIENE/engineering/splitFiles.md` (user's working inventory, untouched)
  - `?? tools/ts_split_helper.mjs` (uncommitted split helper from the current effort)

## Eligibility and scope (measured from the live repo)

- Source areas scanned: `apps/`, `rust/engine/`, `rust/export/`
- Files scanned: 2689 · already ≤ 500 lines: 2326 · **to_split (>500, eligible): 276**
- Excluded as production targets: `vendor/`, `examples/`, `scripts/`, `data/fonts/` (generated font data, 8), tests (79), `filmcraft-main/`, `native/`, `verify/`, CSS/docs.
- 400–500 lines: watchlist only, not split (see `FILE_INVENTORY.csv`).

## Target files (three-file pilot)

| File | Lines | Imports | Character |
|---|---:|---:|---|
| `apps/editor-ui/src/features/editor/engine/lumetri-types.ts` | 530 | 0 | Lumetri color data model — type declarations, `LUMETRI_DEFAULTS`, option constants, pure factory/guard/clamp functions |
| `apps/editor-ui/src/features/editor/data/video-transitions.ts` | 738 | 0 | Static transition registry — category types, factory functions, `VideoTransitionDef` catalog, aggregate registry + labels/order |
| `apps/editor-ui/src/features/editor/player/animated/css-keyframes.ts` | 546 | 0 | Caption animation helpers — keyframe-name maps, `KEYFRAMES_CSS` template, easing functions, `computeAnimationStyle`, frame-based style resolvers |

Selection criteria applied (user-authorized pilot): `.ts` only (no TSX), zero imports, no React/hooks, no WebGL/render/audio/playback/export/masks/timeline/Rust runtime paths, no public-contract complexity.

## Baseline verification results

### TypeScript — `pnpm typecheck` (apps/editor-ui, `tsc --noEmit`)

- Exit code: **0**
- Error count: **0**

### Unit tests — `pnpm test` (apps/editor-ui, `node --import tsx --test tests/*.test.ts`)

- Exit code: **1** — **pre-existing failure, recorded separately; NOT caused by the restructuring**
- Summary: `ℹ tests 3863 · pass 3843 · fail 7 · duration_ms ≈ 237191`
- Failing tests (all pre-existing, unrelated to the pilot files):
  1. `tests/audio-presets.test.ts` — "P-B de-hum card: Detected row derives the actual notch list (baseFreq × harmonics)"
  2. `tests/audio-visualization-contract.test.ts` — "V6 table: exactly the approved four-graph mapping"
  3. `tests/audio-visualization-contract.test.ts` — "V6 table: only four graph types are ever produced"
  4. `tests/audio-visualization-contract.test.ts` — "V6: hasEffectVisualization gates the card slot (no empty canvases)"
  5. `tests/audio-visualization-contract.test.ts` — "V6 numeric: param rows format, measured rows need a frame, missing → —"
  6. `tests/frontend-conventions.test.ts` — "conventions: no transition-all (animating every property is the #1 'jumping UI' source)" (string-list/assertion failure involving `src/.../history-*.tsx` and `src/.../analysis-drawer.tsx` source locations)
  7. `tests/perf-probe.test.ts` — "marksOverlapping attributes by time window, heaviest first"

### Biome — `biome check --reporter=json` on the three target files

- Exit code: **1** — diagnostics exist at baseline (read-only; no autofix will be applied)
- `lumetri-types.ts`: 1 × `format`
- `video-transitions.ts`: 4 × `lint/style/noParameterAssign` (`kind` parameter in `getTransitionDef`), 1 × `format`
- `css-keyframes.ts`: 6 × `lint/style/noInferrableTypes`, 7 × `lint/style/useExponentiationOperator`, 1 × `format`
- Total: **20 error-level diagnostics** at baseline. Fingerprints compared against post-split state per the split tool's fail-closed gate.

### Rust

- **NOT RUN** — the pilot is TypeScript-only; no Rust sources, crates, manifests or Cargo features are touched. `cargo check` is therefore not applicable to this pilot. Any later Rust batch will record its own `cargo check --all-targets` baseline.

## Notes on the inventory

`docs/50_ENGINEERING_HYGIENE/engineering/oversized-file-modularization/FILE_INVENTORY.csv` was **generated programmatically** from the live repository (276 eligible `PENDING` rows + 250 watchlist 400–500-line rows). No file was manually enumerated; counts come from the tool's own scanner (`scanned=2689, already_ok=2326, to_split=276, skipped_data=8, skipped_tests=79`).
