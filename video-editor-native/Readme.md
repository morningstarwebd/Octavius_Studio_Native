# video-editor-native — converted product behavior, not translated lines

Golden reference (FROZEN, never modify): `../video-editor/` (1125 TS/TSX files).
Execution engine (FROZEN, reuse only): `../native-export-runtime/crates/*` (ner-*).

## Layout
- `Cargo.toml` — workspace (octavius-* + desktop). ner-* via path deps.
- `crates/octavius-core` — engine-core/commands/selectors/history/time (N3).
- `crates/octavius-app` — layout state, timeline metrics, notices, export mgr (N1/N4).
- `crates/octavius-media` — asset identity/registry, native probe edge (N12).
- `crates/octavius-playback` — transport, frame cache, audio sink (N5/N10).
- `apps/desktop` — native entry (`octavius-desktop`).
- `ui/*.slint` — theme/primitives/menubar/timeline/main (N1/N2/N4/N14).
- `docs/native/` — work graph + parity evidence (never ships).

## Build/test
- `cargo test` — all parity unit tests (N0 harness seed, extended per node).
- `cargo run -p octavius-desktop` — bootstrap (Slint window binds in N1).
