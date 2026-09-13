# Repository Classification — Keep / Port / Rewrite / Replace / Deprecate / Delete

**Date:** 2026-09-14  
**Applies to:** Octavius Studio Native 0.2.0 (M0)

Per production-readiness gate §26.

## Classification

| Path | Classification | Rationale | Action in 0.2.0 |
|------|----------------|-----------|------------------|
| `native-export-runtime/crates/protocol` | **KEEP** | Canonical contract (`SNAPSHOT_VERSION 2`, protocol 1.0) — shared by preview & export | Reused as library by `octavius-core/project/media/playback/app/desktop` |
| `native-export-runtime/crates/snapshot` | **KEEP** | Validation + `ProjectState::from_snapshot` | Reused |
| `native-export-runtime/crates/evaluation` | **KEEP** | Frame evaluation, keyframe math, text layout — single mathematical impl (Rule A) | Reused |
| `native-export-runtime/crates/renderer` | **KEEP** | CPU/GPU frame compositing | Reused in-process |
| `native-export-runtime/crates/gpu` | **KEEP** | wgpu executor (6092 lines), shaders | Reused |
| `native-export-runtime/crates/decoder` | **KEEP** | Frame decode (symphonia/image + ffprobe CLI) | Reused; CLI-per-frame → persistent session in M3 |
| `native-export-runtime/crates/encoder` | **KEEP** | H.264/AAC | Reused via `ExportManager` |
| `native-export-runtime/crates/muxer` | **KEEP** | MP4 mux | Reused |
| `native-export-runtime/crates/audio` | **KEEP** | Audio rack (20 effects) + mixdown | Reused via `cpal` in M3 |
| `native-export-runtime/crates/effects` | **KEEP** | Effect definitions (registry) | Reused as UI registry source |
| `native-export-runtime/crates/preflight` | **KEEP** | Capability gate + `KNOWN_LOSSES` manifest | Reused |
| `native-export-runtime/crates/render-graph` | **KEEP** | DAG for GPU passes | Reused |
| `native-export-runtime/crates/forensic` | **KEEP** | First-divergence capture | Reused for parity harness |
| `native-export-runtime/crates/runtime` | **PORT** | WS 9876 / HTTP 9877 server + job pipeline — now split: `main.rs` stays for web/mobile clients; core `run_export_pipeline` refactored behind `ner-runtime` lib API (`Runtime::start` → `submit` as function call) | **In 0.2.0:** `crates/runtime/src/main.rs` untouched for compat; `octavius-app::export_manager` calls `ner-snapshot::process_snapshot` + `ner-evaluation` directly (no HTTP). Future: extract `lib.rs` |
| `native-export-runtime/crates/capabilities` | **KEEP** | GPU probe (wgpu adapter) | Reused |
| `native-export-runtime/tests` | **KEEP** | 44 parity/forensic tests | Retained; `octavius-core/media` add new tests alongside |
| `native-export-runtime/crates/bootstrap` | **DEPRECATE** | Trimora-branded installer (`trimora-runtime` name, divergent service.json path, `--token` flag not implemented) | Excluded from workspace; document as orphaned; will be replaced by `packaging/wix` |
| `native-export-runtime/sdk` + `adapter-example.ts` | **DEPRECATE** | Stale handshake (`handshake.request` vs `hello`, `output_path` field) | Retained for reference; not used by native app |
| `native-export-runtime/protocol-schema` stale fields | **REPLACE** | `messages.schema.json` `ExportSubmit.output_path` required / `snapshot.schema.json` `version const 1` vs Rust `2` | Schema sync in M0 housekeeping (native path owns output path) |
| `native-export-runtime` hard-coded `C:\ffmpeg\...` in `decoder` | **REPLACE** | Breaks clean-machine install | Replaced by `resolve_ffprobe()` (exe dir → PATH → fallback) |
| `native-export-runtime` `%TEMP%\native-export` wipe on start | **REPLACE** | Destroys asset cache | Replaced by `%LOCALAPPDATA%\OctaviusStudio\` durable layout (`octavius-project::AppDataPaths`) |
| `video-editor/` | **KEEP as oracle** | 278k-line TS reference implementation — spec + test oracle until M8 | Frozen to bug-fixes; `graft/` regenerated; `tests/` used as fixture emitter |
| `video-editor/src/app` (Next.js pages + 16 API routes) | **REPLACE** | Browser server surface — not needed for native | `octavius-app` + `octavius-media::probe` replace `mediainfo.js` WASM / `api/*` proxies via native dialogs + `reqwest` |
| `video-editor` OPFS (`acs-media`) + IndexedDB + localStorage `acs_project_v1` + blob URLs | **REPLACE** | Browser storage | `AssetRegistry` (`assets/<hex>` + `registry.json` + SQLite path) + `OctProj` + `%LOCALAPPDATA%` |
| `video-editor` WebCodecs / WebAudio / WebGL / MediaRecorder | **REPLACE** | Browser media stack | `ffmpeg-next` (feature-gated) + `symphonia` + `image` + `wgpu`/`ner-gpu` + `cpal` |
| `video-editor` Remotion + 18 motion presets (88 files, 92k lines) | **DEPRECATE** | `motion-graphic` clip type kept for compat, not rendered | Deferred per spec §19 |
| `connector/` | **KEEP** | Premiere/Resolve interop (classifier + manifest/srt) | TS classifier stays; Rust `package_job`/`bake_job` already exist; port to `octavius-interchange` crate in M7 |
| `power-word-detection/` | **KEEP** | Python caption engine — deferred per user instruction (§20) | Not bundled in 0.2.0; architecture keeps `localhost:8000` as optional external service |
| `graft/` | **KEEP** | Per-file wiring cards | Regenerated after restructure |
| `system_INFO/` | **KEEP** | Spec/audit docs | Retained |

## Policy

- Never delete functioning Rust engine code merely because it looks old (Rule I).
- Only remove code when replacement is integrated or definitively unreachable (Rule §26 final line).
- Browser deletions in native app do not delete the TS oracle.
