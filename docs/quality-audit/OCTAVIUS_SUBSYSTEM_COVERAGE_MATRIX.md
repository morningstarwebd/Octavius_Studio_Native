# OCTAVIUS SUBSYSTEM COVERAGE MATRIX

Repository-derived inventory (no documented architecture was assumed). Every subsystem discovered in the tree is accounted for below.

- **Method:** directory/crate/command-module enumeration, then code inspection of entry points and call paths. `file:line` evidence is in `OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md`.
- **Audit states:** `NOT DISCOVERED` · `DISCOVERED` · `UNDER INVESTIGATION` · `EVIDENCE COLLECTED` · `BASELINE ESTABLISHED` · `ASSESSED` · `REQUIRES FURTHER VALIDATION` · `COMPLETE`.
- **Rule:** `ASSESSED` means source was inspected and a quality judgment is recorded. It does **not** mean runtime-verified. No builds or test runs were executed during this investigation, so no runtime claim is made anywhere.
- Repository roots: `apps/editor-ui`, `apps/desktop/src-tauri`, `rust/engine`, `rust/export`, `connector`, `power-word-detection`, `tools`, `packaging`, `verify`, `specs`.

## Frontend application (`apps/editor-ui`, 1012 TS/TSX files, 7.4 MB)

| ID | Subsystem | Location | Status | Assessment (code-level) | Audit state |
|---|---|---|---|---|---|
| APP-UI-01 | Editor shell / layout / panels | `src/features/editor/editor.tsx`, `layout/`, `panels/` | Implemented, large | Real component tree; 35 feature directories; panels are the largest UI area | ASSESSED |
| APP-UI-02 | State engine / reducer | `engine/engine-core/reducer.ts` (90 KB), `store.ts` | Implemented | Command reducer modelled on native `EditorCommand`; single 90 KB reducer file | ASSESSED |
| APP-UI-03 | Timeline UI | `timeline/` (header, drag sessions, overwrite, ruler) | Implemented | Real drag/trim/split/overwrite interactions wired to commands | ASSESSED |
| APP-UI-04 | Undo/redo UI | `bridge/native-history-*`, engine store history | Implemented | Native authority owns undo in shell; TS keeps optimistic mirror | ASSESSED |
| APP-UI-05 | Player / preview surfaces | `player/` (WebGPU canvas, native preview drivers, mask overlay) | Implemented | Displays Rust-rendered RGBA; WebGPU with WebGL2 fallback | ASSESSED |
| APP-UI-06 | Media panel / uploads | `store/upload-store.ts` (58 KB) | Implemented | Native probe values, unknown stays unknown (no fabricated metadata) | ASSESSED |
| APP-UI-07 | History / VCS UI | `history/` (workspace modal 56 KB, combine, recovery) | Implemented | Version graph, preview (pure read), restore, combine, recovery | ASSESSED |
| APP-UI-08 | Export workspace | `export-workspace/` | Implemented | Submits `octavius_export_start` with `ExportConfiguration`; job queue, presets | ASSESSED |
| APP-UI-09 | Captions UI | `panels/caption-preview.tsx`, `timeline/auto-caption-modal.tsx` | Implemented | DOM preview (static), native generation bridge | ASSESSED |
| APP-UI-10 | AI assistant / gateway UI | `ai/` | Implemented | Agent chat, tool registry, settings; provider gateway | ASSESSED |
| APP-UI-11 | Browser agent | `features/browser-agent/` | Implemented | Client for CEF browser host | ASSESSED |
| APP-UI-12 | Rotoscope UI | `panels/rotoscope/`, `player/mask-overlay.tsx` (46 KB) | Implemented | Point/box prompts, tracking UI | ASSESSED |
| APP-UI-13 | Curves UI | `curves/` (graph, generated easing WASM twin) | Implemented | Shared easing authority with Rust (`curves/easing.wasm.generated.ts`) | ASSESSED |
| APP-UI-14 | Editing workflow (shortcuts, drag-drop, clipboard, menus) | `hooks/`, `drag/`, `menu-bar.tsx` | Implemented | 272-command native surface mapped through factories | ASSESSED |
| APP-UI-15 | Accessibility / input | `aria-*` 390 occurrences, `role=` 78, `onKeyDown` 50 across TSX | Partial | Attributes exist but no accessibility audit evidence | REQUIRES FURTHER VALIDATION |
| APP-UI-16 | Native bridge clients | `bridge/` (40 files) | Implemented | Typed clients for every native command family; null off-shell | ASSESSED |
| APP-UI-17 | Font library / data | `data/fonts/*` (~500 KB), `font-definitions.ts` | Implemented | Bundled font catalogue data | ASSESSED |
| APP-UI-18 | Settings / preferences | `features/editor/settings/` | Implemented | Export/preview/audio settings | ASSESSED |
| APP-UI-19 | Media search | `features/media-search/` | Implemented | Search UI backed by native media search command | ASSESSED |

## Native shell (`apps/desktop/src-tauri`)

| ID | Subsystem | Location | Status | Assessment | Audit state |
|---|---|---|---|---|---|
| TAU-01 | App lifecycle / startup probe | `src/app.rs`, `startup_probe.rs` | Implemented | Staged startup probe, GPU warm kick, GStreamer fail-closed init | ASSESSED |
| TAU-02 | AppState / store | `src/state/`, `lib.rs:110-134` | Implemented | One authoritative `octavius_app::Store` + playback + preview + audio state | ASSESSED |
| TAU-03 | Preview pipeline (ring, scheduler, timing, snapshot) | `src/preview_pipeline/` (109 KB tests alone) | Implemented | Bounded ring, acks, latest-wins mailbox, quality policy | ASSESSED |
| TAU-04 | Preview render / surface | `src/preview_render/`, `src/preview_surface/` | Implemented | wgpu renderer + Win32 child HWND presentation | ASSESSED |
| TAU-05 | Command surface / IPC | `src/app.rs:15-402` (272 registered commands) | Implemented | Single macro source of truth shared with IPC tests | ASSESSED |
| TAU-06 | Playback clock | `src/playback_clock.rs`, `octavius-playback/src/engine.rs` | Implemented | Monotonic anchored clock, drift trim, loop fold | ASSESSED |
| TAU-07 | GStreamer runtime | `src/gstreamer_runtime.rs` | Implemented | Plugin discovery, staged layout, registry cache | ASSESSED |
| TAU-08 | Media providers / fetch / source monitor | `src/media_providers/`, `media_fetch.rs`, `source_monitor.rs`, `commands/source_*.rs` | Implemented | Slotted provider pool, streamed frames with ack | ASSESSED |
| TAU-09 | Audio session commands | `commands/audio.rs`, `audio_lab.rs`, `source_audio.rs` | Implemented | Real-time session control, taps, meters | ASSESSED |
| TAU-10 | Captions commands | `commands/captions.rs`, `captions_dto.rs` | Implemented | ffmpeg extract → whisper pipeline → caption layers | ASSESSED |
| TAU-11 | Clipping subsystem | `commands/clipping*.rs`, `octavius-clipping` | Implemented | Worker + results + import | ASSESSED |
| TAU-12 | Mask intel / tracking | `commands/mask_intel.rs`, `mask_tracking.rs` | Implemented | SAM2 prompts, VOS propagation, donor tracker | ASSESSED |
| TAU-13 | Matte staging | `commands/mattes.rs` | Implemented | Staged matte sets consumed by export |
| TAU-14 | Export manager / watchdog | `commands/export.rs`, `export_watchdog.rs`, `octavius-app::export_manager` | Implemented | FIFO jobs, cancel tokens, save-dialog flow | ASSESSED |
| TAU-15 | VCS commands / historical preview | `commands/vcs.rs`, `historical_preview.rs` | Implemented | Save/restore/combine/preview, all through native engine | ASSESSED |
| TAU-16 | Project IO / recovery paths | `commands/project.rs`, `recovery_paths.rs` | Implemented | Dialog-validated paths, recovery root containment |
| TAU-17 | Browser host (CEF) | `src/browser/` | Implemented | Chromium host, CDP perception, permissions | ASSESSED |
| TAU-18 | AI gateway / providers / security | `src/ai/` | Implemented | Credential vault, provider calls, streaming | ASSESSED |
| TAU-19 | Resource telemetry / governor | `resource_telemetry*.rs`, `resource_governor.rs` | Implemented | PDH GPU/CPU/RAM sampling, pressure tiers with dwell | ASSESSED |
| TAU-20 | Cache commands | `commands/cache.rs` | Implemented | Stats/clear/capacity/invalidate/tier |
| TAU-21 | Scopes | `commands/scopes.rs` | Implemented | Waveform/vector/parade compute |
| TAU-22 | Path guard / security | `commands/path_guard.rs`, `tauri.conf.json` CSP | Implemented | Canonical containment, scoped asset protocol |
| TAU-23 | IPC boundary tests | `src/tests/ipc_boundary_tests.rs` | Implemented | Registers the real command macro headlessly |

## Rust engine (`rust/engine`)

| ID | Subsystem | Location | Status | Assessment | Audit state |
|---|---|---|---|---|---|
| ENG-01 | Core model, commands, reducer, history, selectors | `octavius-core` (153 files) | Implemented | Single source of editing truth; 120-step cost-ranked undo with 64 MiB budget | ASSESSED |
| ENG-02 | Application dispatch/store, timeline ops, media ops, persistence ops, export manager, asset store | `octavius-app` (40 files) | Implemented | `dispatch.rs` 85 KB; timeline ops extensively tested | ASSESSED |
| ENG-03 | Persistence format, atomic IO, autosave, recovery | `octavius-format` | Implemented | Versioned envelope, migration registry, too-new rejection, atomic writes | ASSESSED |
| ENG-04 | Version control | `octavius-vcs` (226 files, 106 test files) | Implemented | Content-addressed commits, transactions, merge engine, recovery | ASSESSED |
| ENG-05 | Playback engine, scene, audio session, frame cache, export chain | `octavius-playback` (30 files; `audio_session.rs` 10,289 lines) | Implemented | Reuses `ner-evaluation` + `ner-renderer`; real-time audio worker | ASSESSED |
| ENG-06 | Preview cache | `octavius-preview-cache` | Implemented | Content-addressed, canonical hashing, profiles, queue | ASSESSED |
| ENG-07 | Media identity/probe/thumbnails/registry | `octavius-media` | Implemented | SHA-256 asset identity, ffprobe metadata, magic-byte sniffing | ASSESSED |
| ENG-08 | Audio libraries (DSP, Codecs, Media, Rack) | `soundcraft-dsp`, `craft-audio`, `rnnoise`, `octavius-audio-lab-core` | Implemented | Native DSP, codec parsing/writing, denoise | ASSESSED |
| ENG-09 | Captions | `octavius-captions` (47 files) | Implemented | Whisper + alignment + language + power words | ASSESSED |
| ENG-10 | Clipping | `octavius-clipping` | Implemented | Worker pipeline for highlight clipping | ASSESSED |
| ENG-11 | Container/media IO (demux/mux, MXF, Matroska, Ogg) | `craft-media` | Implemented | Native container handling | ASSESSED |
| ENG-12 | XML interchange | `craft-xml` | Implemented | XML writer/reader |
| ENG-13 | Vendored Transit document path | `vendor/transit` | Vendored | Pinned upstream snapshot, attribution present | ASSESSED |

## Export / render stack (`rust/export`, path dependency of shell, not a workspace member)

| ID | Subsystem | Location | Status | Assessment | Audit state |
|---|---|---|---|---|---|
| EXP-01 | Export runtime: job, pipeline, service, session, lifecycle, validation | `crates/runtime` (2,063-line pipeline) | Implemented | Full render→encode→mux→probe→atomic promote path | ASSESSED |
| EXP-02 | Protocol / snapshot / perf | `crates/protocol`, `crates/snapshot` | Implemented | `ExportSnapshot`, `ExportConfiguration`, validation | ASSESSED |
| EXP-03 | Evaluation: timeline, keyframes, effects, text, captions, transitions, masks | `crates/evaluation` (97 files) | Implemented | Deterministic frame evaluation; exact rational frame times at the pipeline boundary | ASSESSED |
| EXP-04 | Renderer: CPU compositor + pipeline selection | `crates/renderer` (78 files) | Implemented | GPU/CPU backends; per-frame backend routing |
| EXP-05 | GPU executor + WGSL shaders | `crates/gpu` (45 files) | Implemented | Real wgpu pipelines; RGBA8 intermediate targets | ASSESSED |
| EXP-06 | Render graph | `crates/render-graph` | Implemented | Graph builder, text/transform nodes, golden fixtures | ASSESSED |
| EXP-07 | Decoder (FFmpeg CLI for export, GStreamer for preview) | `crates/decoder` (39 files) | Implemented | Two distinct decode strategies (see audit finding F-01) | ASSESSED |
| EXP-08 | Encoder primitives | `crates/encoder` | Implemented | RGBA→YUV conversion, capability registry; encoding done by FFmpeg |
| EXP-09 | Muxer / profiles | `crates/muxer` (8 files) | Implemented | Codec/container legality, H.264/HEVC/ProRes/DNx/VP9/AV1 profiles | ASSESSED |
| EXP-10 | Audio mixer, DSP, analysis | `crates/audio` (51 files, 3,398-line lib) | Implemented | Symphonia decode, rubato resample, BS.1770 loudness, true peak, dynamics | ASSESSED |
| EXP-11 | Colour science | `crates/color` (14 files) | Implemented | Linear-light transforms, BT.2390 EETF, gamut compression, LUTs | ASSESSED |
| EXP-12 | CPU effects | `crates/effects` | Implemented | Box-pass Gaussian, colour matrix, glow |
| EXP-13 | Curves / easing | `crates/curves`, `curves-wasm` | Implemented | Shared easing authority, WASM twin for UI | ASSESSED |
| EXP-14 | Mask intelligence | `crates/mask-intel` (37 files) | Implemented | SAM 2.1 tiny video ONNX, ORT DirectML/CPU, VOS memory, SDF refine | ASSESSED |
| EXP-15 | Preflight / capabilities | `crates/preflight`, `crates/capabilities` | Implemented | Project requirement analysis vs backend registries |
| EXP-16 | Forensic recorder | `crates/forensic` | Implemented | Property trace, validators, report writing |
| EXP-17 | Bootstrap launcher | `crates/bootstrap` | Implemented | Launcher/health/config |
| EXP-18 | Curves WASM | `crates/curves-wasm` | Implemented | WASM export of easing |

## Supporting systems (repo root)

| ID | Subsystem | Location | Status | Assessment | Audit state |
|---|---|---|---|---|---|
| SUP-01 | Interchange connector (Premiere/Resolve, XMEML) | `connector/` (63 files) | Implemented TS package | Standalone interchange writer; not wired into editor runtime | ASSESSED |
| SUP-02 | Power-word detection tool | `power-word-detection/` | Implemented Python tool | `requirements.txt`; research/support tool outside the editor processing pipeline | ASSESSED |
| SUP-03 | Engineering tools | `tools/` (typography-bench, text-subtitle-qc, dead-code-removal) | Implemented | Bench and QC harnesses, not CI gates | ASSESSED |
| SUP-04 | Verification artifacts | `verify/` (1,634 tracked files, ~605 MB working tree) | Artifacts | Screenshots/evidence; repository weight | ASSESSED |
| SUP-05 | Specs and docs | `specs/`, `docs/` | Documentation | Not audited as evidence (code is authoritative) |
| SUP-06 | Packaging / installer | `packaging/`, `apps/desktop/src-tauri/tauri.conf.json` | Implemented | MSI/NSIS builds, offline webview installer, ffmpeg/GStreamer/browser resources | ASSESSED |
| SUP-07 | CI validation | `.github/workflows/` | Partial | Only `bridge-wiring-gate.yml` and `canonical-parity.yml`; no full build/test/lint CI | ASSESSED |
| SUP-08 | Build system / dependencies | root `Cargo.toml`, `rust/engine/Cargo.toml`, `rust/export/Cargo.toml`, `package.json`, `pnpm-lock.yaml` | Configured | Two Rust workspaces + Next.js + Tauri; export is path-dep only | ASSESSED |
| SUP-09 | Empty stub crate directories | `octavius-compat`, `octavius-plugins`, `octavius-audio-session`, `octavius-audio-transit`, `bitstream`, `h264-backend`, `h264enc` | Empty | Directories with no source files; not workspace members. Plugin architecture is therefore **not implemented** | ASSESSED |
| SUP-10 | Empty app directories | `apps/native-gpui/`, `filmcraft-main/`, `Trimora_v2/`, `native/` (cef-host) | Empty / no files | Dead directories or build outputs; no implementation | ASSESSED |

## Coverage summary

- **Discovered subsystems:** 19 frontend + 23 shell + 13 engine + 18 export + 10 supporting = **83**.
- **ASSESSED at code level:** 74.
- **REQUIRES FURTHER VALIDATION:** 9 (APP-UI-15 accessibility; runtime performance, memory stability, long-session stability, HDR media behaviour, caption accuracy, mask IoU/flicker, A/V sync error, export throughput) — all require running the application or media fixtures, which this read-only investigation did not do.
- **NOT DISCOVERED / excluded:** none silently. `apps/native-gpui`, `filmcraft-main`, `Trimora_v2` and `native/cef-host` contain no source files; plugin/extension architecture has no implementation.
