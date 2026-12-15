# TXT-018 Audit E — Native preview + export pipeline (read-only; nothing executed)

Provenance: subagent `ses_d8dacf7c6ffe54aUCTMYxVa1up`. Labels: EXISTS / RUNNABLE-HERE (probed, not run) / RAN (none).

## Headline
- One canonical in-process export pipeline `ner_runtime::run_export_job`, shared by Tauri + tests/examples. Legacy binary = WebSocket daemon, NOT one-shot CLI.
- Default encode/mux = external ffmpeg CLI (libx264/AAC/MP4), raw RGBA piped stdin. Opt-in pure-Rust H.264 (`ner-h264enc` via `native-h264`) still muxes via ffmpeg. No MediaFoundation/VideoToolbox.
- Text rasterized CPU with ab_glyph in both CPU and GPU paths (GPU uploads CPU raster). No tiny-skia.
- Preview: wgpu 0.19 (`ner-gpu`) + CPU fallback (`ner-renderer`). Tauri presentation = WebView PNG/base64 or opt-in Win32 child-HWND surface.

## Entry points
- A Tauri: `octavius_export_start` (`apps/desktop/src-tauri/src/commands/export.rs:620`) → worker `block_on(run_export_job)` (`:1058-1060`); staging `%TEMP%/native-export/{job}.mp4`, promotion separate.
- B Library (canonical, headless): `run_export_job` (`rust/export/crates/runtime/src/pipeline.rs:176`); used by ExportService (`service.rs:98,139,165`), export_profile example, tests.
- C Daemon `native-export-runtime` (`runtime/src/main.rs:53`): WS server `--port` (9876) + HTTP port+1 (`:150-162,190`); no project/output args; jobs via WS messages only.

## run_export_job hops (pipeline.rs unless noted)
1 Preflight fail-closed unsupported transitions (`:249-314`). 2 Asset preload; blob: unresolvable audited (`:327-328,1094-1117`). 3 Audio streaming mix temp file; audio-only failures hard-fail (`:394-434`). 4 Fonts `build_font_store` blocking; task failure → empty store (`:517-531`). 5 Backend `RenderPipeline::with_backend` (`:544,582-585`); GPU-required transitions hard-fail CPU-only (`:587-600`). 6 Providers per-clip decoders; missing in-range sources hard-fail (`:632,669-691`). 7 Evaluate per frame (`:838-841`, rational `frame_time_ms :122-126`); text IR via `build_text_render_ir` in clip_eval (`typography.rs:26`) → render-graph Text node. 8 Render `render_frame_timed` (`:858-866`): GPU wgpu execute or CPU TimelineRenderer; text pixels = CPU `render_text` ab_glyph both paths (`gpu/text.rs:135,251,316`; `renderer/clips.rs:367,419`). 9 Default encode: ffmpeg CLI rawvideo rgba pipe (`muxer/src/lib.rs:941-952,1012`); encoder preference libx264 then nvenc/qsv/amf if present in build (`profiles.rs:520,598-608`). 10 Opt-in native-h264: RGBA→YUV420→`NativeH264Backend` (`pipeline.rs:747,886-892,963-982`); even dims ≤4096×2160 yuv420p only (`h264-backend/adapter.rs:195-223`). 11 Mux finish temp→final rename (`muxer:1032-1057`). 12 Validate ffprobe re-open (`validate.rs:163-184`), size>1000 (`pipeline.rs:1025-1031`), atomic promote (`validate.rs:273`).

## Preview
- Tauri: `octavius-tauri-shell` (`main.rs:5`→`app::run app.rs:383`); worker `preview_loop/render.rs:31,71`; on-demand `octavius_render_frame` PNG base64 (`commands/preview.rs:544,365`). Path1 default WebView PNG; Path2 opt-in Win32 HWND wgpu surface env `OCTAVIUS_NATIVE_PREVIEW_SURFACE=1` (`preview_surface/mod.rs:22,29-31,199`).
- GPUI (`apps/native-gpui`): NO TextRenderIR pipeline; monitor stills via ffmpeg thumbnail extractor (`backend/frames.rs:23,37,51`). Text not rasterized through render_text there.
- Headless: Tauri/GPUI presentation NO (window required; GPUI panics `main.rs:61-63`). Frame content via CPU path YES (GpuDevice Ok(None) fallback `gpu/device.rs:107-112`).

## Runnable artifacts (rust/export has ONE [[bin]])
1. `export_profile` example — BEST headless: `cargo run --release --manifest-path rust/export/Cargo.toml -p ner-runtime --example export_profile`; env OCTAVIUS_PROFILE_W/H/FPS/FRAMES/RUNS/OUT; writes `out-{run}.mp4` (`examples/export_profile.rs:216,235`); needs ffmpeg+ffprobe (expects `:183-184`).
2. `native-export-runtime` daemon — WS only, no one-shot.
3. `trimora-bootstrap` (excluded crate) — launcher passes `--token` (`launcher.rs:34-36`) but Cli has no such field (`main.rs:31-51`) → clap error; dead pairing.
4. `octavius-tauri-shell` — display+WebView2 required; build gates hash-verified ffmpeg (`build.rs:242-298`).
5. `chrome_launch_probe`, WebView2 gate examples ×8 — diagnostics, display needed.
6. `octavius-gpui` — display required, no export/text path.
7. `dump_easing_golden` example — JSON only.

## Existing E2E tests (REAL files)
- `runtime/src/baseline_recovery_tests.rs:284` phase0: full run_export_job with/without caption MP4s; ffprobe h264+aac 320×180; **decoded-pixel diff >200px changed >24** (`:316-327`).
- `:336` phase5 canonical config (MP4/WebM) ffprobe per config.
- `export_lifecycle_tests.rs:22` native-h264 reaches file; `:60,119,141` cancel/repeat/audible (volumedetect >−50dB).
- `pipeline.rs` inline `:1418,1616,1912` real MP4s; `require_ffmpeg()` hard-panics absent (`:1289-1297`) no false-green.
- `transport_parity.rs:765-986` old WS vs new lib pixel/stream exactness; media variant skips if no ffmpeg (`:987-988`).
- `muxer/tests/export_formats.rs:166` every format real file; skips whole test if ffmpeg missing (`:167-168`) — conditional.
- `muxer/tests/muxer_test.rs` existence+size only — weak.
- `certification_export_test.rs` golden-artifact byte verification (default mode not fresh render).
- `typography_e2e_test.rs:373-403` L6 real MP4 conditional on ffmpeg found.
- `e2e_export_test.rs:525-562` mux skipped w/ message if ffmpeg absent — process-exit only then.
- IR-only (not files): render-graph golden_fixtures, text_render_ir tests, JSON golden equality suites, 32×32 in-memory pixel goldens.

## Blockers (grounded)
1. No one-shot export CLI (`main.rs:31-51`); bootstrap --token mismatch dead.
2. ffmpeg+ffprobe hard requirements; resolver env→pinned 9.0.2→exe-dir→PATH→well-known (`decoder/ffmpeg/resolver.rs:205-302`). Probed here: PATH ffmpeg 8.1.2 present; pinned 9.0.2 trees exist (decoder + src-tauri). Library resolver does NOT hash-check (Tauri build.rs does).
3. GPU NOT required (CPU fallback); except GPU-only transitions hard-fail.
4. Tauri/GPUI preview cannot launch headless (window/WebView; `app.rs:629`, `tauri.conf.json:7-8` devUrl localhost:3000; `apps/editor-ui/out` exists here).
5. GStreamer env unset here; discovery unverified; ffmpeg provider path available.
6. Non-bundled fonts may need network download on cache miss (`renderer/fonts.rs:466-508`); failures warn-only → fallback glyphs, export doesn't error.
7. Native H.264 narrow (even dims, ≤4096×2160, yuv420p, MP4/H.264 only).
8. No OS media-framework encoders; hw encode only via ffmpeg candidates if build includes them.

**Bottom line:** headless export achievable via export_profile example or §5 runtime tests; shipped binaries offer no headless one-shot export; native preview presentation cannot run without display.
