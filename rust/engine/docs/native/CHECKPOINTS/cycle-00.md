# Native parity log — evidence only (never ships)

## Cycle 00 — N0 scaffold (2026-09-15)
- Nodes: N0 implemented (scaffold + harness seed).
- Tests: octavius-core (model/reducer/history/selectors/time), octavius-app
  (app_state/timeline), octavius-media (kind mapping), octavius-playback (loop).
- Golden ref frozen: `../video-editor/` (1125 TS files; 85 reducer cases;
  52/39/51 effect/transition/audio kinds).
- Engine reuse: `native-export-runtime/crates/*` (ner-*) via path deps, no fork.
- Gaps carried to nodes: full 85-case reducer coverage (seed covers core ops),
  Slint backend wiring (N1), wgpu surface (N5), registries N6–N8, scopes N9.
