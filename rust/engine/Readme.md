# engine — Rust backend library for the Tauri shell (no windows, no UI)

Golden reference: `../../apps/editor-ui/` (the TypeScript engine is the spec).
Execution engine (FROZEN, reuse only): `../../native-export-runtime/crates/*` (ner-*).

> 2026-09-17: the Slint window shell (`apps/desktop` + `ui/*.slint`, the old
> "rebuild the UI" road) was retired — git history preserved. The one native
> window is the Tauri shell in `apps/desktop` (repo root).

## Layout
- `Cargo.toml` — workspace (octavius-* crates only). ner-* via path deps.
- `crates/octavius-core` — engine-core/commands/selectors/history/time (N3).
- `crates/octavius-app` — layout state, timeline metrics, notices, export mgr (N1/N4).
- `crates/octavius-media` — asset identity/registry, native probe edge (N12).
- `crates/octavius-playback` — transport, frame cache, audio sink (N5/N10).
- `docs/native/` — work graph + parity evidence (never ships).

## Build/test
- `cargo test` — engine crate unit tests.
