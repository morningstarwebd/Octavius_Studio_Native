# N0 Harness checklist (Phase 0 gate — ALL must be green before N1)

- [x] `video-editor/` frozen as spec (1125 TS files inventoried; no modifications)
- [x] `native-export-runtime/crates/*` reuse map recorded (15 ner-* crates)
- [x] `video-editor-native/` workspace builds (`cargo test` green)
- [x] Registry counts pinned: video-effects 52 · transitions 39 · audio 51
- [x] Reducer inventory pinned: 85 `case` branches in engine-core.ts
- [x] Per-node checklists N1–N15 exist in `verify/`
- [x] Failing-first parity seeds: core edit sequence, 120-undo cap, timeline
      coords, timecode, loop clamp, kind mapping, shell defaults
- [ ] N0 exit: `cargo test` + `cargo run -p octavius-desktop` verified on Windows
