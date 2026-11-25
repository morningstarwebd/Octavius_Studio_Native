# React / Next.js frontend map — source truth for behaviour

This folder holds the complete map of the web editor. Every entry conforms to
`../01_SCHEMA/analysis.schema.json` and is backed by a per-file read record in
`../01_READ_LOGS/reader_react_*.jsonl` (coverage machine-checked by `../00_COVERAGE_REPORT.json`).

## Files to be produced from the read logs

| File | Map |
|---|---|
| `component-registry.json` | Every component/drawer/panel: id, file, role, children, state owner, status |
| `element-geometry.json` | Every measured element rect at 1600×900 and 1536×864, with z |
| `interaction-map.json` | Click / dblclick / hover / drag / keyboard / scroll behaviours and their command results |
| `animation-map.json` | Duration, easing, trigger and feasibility for every animation |
| `state-ownership.json` | Which store owns each piece of truth (engine Project, UI stores, module singletons) |
| `backend-bridge-map.json` | Every TS→Rust IPC command and Rust→UI event, with wire shape |
| `REFERENCE.md` | Human-readable "this is how it works" narrative with citations |

## Authority (never inverted)

- **Appearance**: deployed built export `apps/editor-ui/out` at `http://127.0.0.1:3000`.
- **Behaviour**: actual `apps/editor-ui/src/**` TypeScript source.
- **Correctness**: green tests + engine reducer. Stale docs lose to all three.

## What "map everything" means here

Not a component list — a **graph**: each entry links `children`, `interactions`, `animations`,
`stateOwner` and `backendCommands` by id, so the full reaction chain
(input → handler → command → reducer → state → render → animation) is traversable for any element.

## Quirks that must be recorded as data, not "fixed"

16 px vertical seams / 8 px horizontal; off-viewport Rotoscope `(396,924,1180,820)`; ~50 stubbed
menu items with `Currently not available`; `details.src` non-blob; `mediaAssets` as array;
`text://` / `caption://`; VCS_ENABLED=false; two EditorCommand declarations; canvas default
mismatch (factory 1080×1920 vs selector fallback 1920×1080).
