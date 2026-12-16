# A. COMPLETE SUBSYSTEM INVENTORY & B. CURRENT ARCHITECTURE / DEPENDENCY MAPS

All counts measured from the working tree at `838c75a0f`. Line counts include in-`src` test modules unless stated. `[SRC]`.

## A.1 Repository mass by area

| Area | Rust files | Rust lines | TS/TSX files | TS/TSX lines |
|---|---:|---:|---:|---:|
| `rust/engine/crates` (19 crates, 16 with source) | — | see table A.2 | — | — |
| `rust/export/crates` (20 members, 19 with source) | — | see table A.2 | — | — |
| `rust/engine/vendor/transit` (36 crates) | — | **379,142** | — | — |
| `apps/desktop/src-tauri/src` (Tauri shell) | 256 | **104,570** | — | — |
| `apps/editor-ui/src` (Next.js UI) | — | — | 1,012 | **209,561** |
| `connector/` (XMEML interchange, TS) | — | — | 57 | 4,698 |
| `verify/` (tracked evidence scripts) | — | — | 66 | 6,037 |
| **Engine + export crate total** | — | **429,894** | — | — |

## A.2 Crate inventory (engine + export, descending size)

| Crate | Lines | Files | Responsibility | Used by shell? |
|---|---:|---:|---|---|
| `octavius-core` | 61,639 | 153 | Project model, commands, reducer, history, selectors, generated registries (transitions 3,467 L, audio registry 84 KB) | yes |
| `craft-audio` | 60,183 | 167 | Custom audio codecs: AAC/ALAC/AC3/EAC3/MP3/Opus/Vorbis/FLAC/… | only float32 WAV at `commands/audio_lab.rs:132-143` + `AudioBuffer` |
| `ner-evaluation` | 41,834 | 86 | Frame evaluation: timeline, keyframes, effects, text (Skia + legacy), captions layout, transitions, masks | yes |
| `ner-renderer` | 39,656 | 77 | CPU compositor, CPU effect kernels (128 kinds), CPU transitions (121 kinds), grading, pipeline routing | yes |
| `craft-media` | 35,444 | 90 | Custom demuxers/muxers: ISO-BMFF, Matroska, MXF, MPEG-TS, Ogg, AVI, Bink, VMD | **no** (only via craft-audio features) |
| `octavius-vcs` | 27,934 | 123 | Custom version control: commits, DAG, merge, transactions, locks, recovery, 106 test files | yes |
| `octavius-playback` | 23,936 | 23 | Playback engine, scene, preview/export chains, `audio_session.rs` (10,802 L) | yes |
| `ner-gpu` | 17,358 | 38 | wgpu executor, WGSL shaders (inline in `.rs`), composite/mask/transition/effect passes | yes |
| `octavius-app` | 14,975 | 33 | Dispatch store, timeline ops, persistence ops, export manager, asset store (`dispatch.rs` 2,191 L) | yes |
| `ner-audio` | 14,891 | 40 | Mixer, DSP rack, symphonia decode + FFmpeg fallback, rubato resample, BS.1770 + true-peak analysis | yes |
| `ner-decoder` | 13,659 | 27 | Frame providers: GStreamer (preview) + FFmpeg CLI (export), probe, FFmpeg pinning | yes |
| `ner-runtime` | 12,089 | 30 | Export pipeline (`pipeline.rs` 2,156 L): preflight, audio, evaluate, render, encode, validate, promote | yes |
| `soundcraft-dsp` | 9,420 | 25 | Second DSP stack: biquad, meter, spectrum, plugins | only via `octavius-audio-lab-core` |
| `ner-mask-intel` | 6,413 | 28 | SAM2 ONNX, custom `ort_sys.rs` FFI, VOS memory, SDF refine, staging | yes |
| `ner-protocol` | 5,775 | 14 | Export snapshot/config protocol (`perf.rs` 2,121 L) | yes |
| `octavius-preview-cache` | 5,410 | 15 | Content-addressed preview cache: chunk table, deps, encoder, profiles | yes |
| `octavius-captions` | 4,694 | 42 | whisper-rs ASR, sentence split, evidence alignment, language detection | yes |
| `octavius-clipping` | 4,524 | 24 | Highlight clipping worker | yes |
| `ner-muxer` | 3,657 | 5 | FFmpeg mux/encode argument builder + codec/container legality (`profiles.rs` 1,821 L) | yes |
| `craft-xml` | 3,116 | 6 | Bounded XML tree/reader/writer | **no** (only craft-audio) |
| `ner-forensic` | 3,007 | 8 | Property trace, validators, report writing | via evaluation/gpu |
| `ner-preflight` | 2,961 | 12 | Capability registries + analyzer + validator | via runtime |
| `ner-color` | 2,814 | 6 | Colour science: matrices, transfers, BT.2390, gamut, LUTs | **not on grade path** |
| `ner-render-graph` | 2,480 | 6 | Render graph builder/nodes | via gpu/renderer |
| `octavius-media` | 1,939 | 7 | SHA-256 asset store, probe metadata, source resolution | yes |
| `ner-effects` | 1,820 | 6 | Shared effect helpers (blur, keying, motion) | via renderer/evaluation |
| `octavius-format` | 1,808 | 5 | Versioned JSON project envelope, atomic write, autosave, recovery | yes |
| `octavius-audio-lab-core` | 1,734 | 9 | Voice-cleanup chain (NR, declick, hum, EQ) over craft-audio + soundcraft-dsp | yes |
| `ner-snapshot` | 1,648 | 4 | Export snapshot validation | via runtime |
| `ner-curves` | 1,297 | 6 | Easing/curve authority + WASM twin | via evaluation/core |
| `ner-encoder` | 947 | 4 | RGBA→YUV conversion primitives (notes itself as future work) | not a direct shell dep |
| `bootstrap` | 373 | 5 | Launcher/health (excluded from workspace) | packaging |
| `rnnoise` | 244 | 1 | RNNoise FFI wrapper | via audio-lab-core |
| `curves-wasm` | 131 | 1 | WASM export of curves | not referenced outside crate |
| `ner-capabilities` | 84 | 1 | Capability probe | yes |

**Empty stub crates (no source):** `octavius-compat`, `octavius-plugins`, `octavius-audio-session`, `octavius-audio-transit`, `bitstream`, `h264-backend`, `h264enc`. **[SRC]**
**Empty app dirs:** `apps/native-gpui`, `filmcraft-main`, `Trimora_v2`, `native/cef-host`. **[SRC]**

## A.3 Largest files (where the complexity concentrates)

| Lines | File | Note |
|---:|---|---|
| 10,802 | `octavius-playback/src/audio_session.rs` | live audio worker: ring buffers, prep lanes, reuse cache, meters, taps, transport |
| 3,587 | `ner-audio/src/lib.rs` | offline mixer + decode + cache + effects |
| 3,467 | `octavius-core/src/transitions_registry.rs` | **generated** transition metadata (100,619 bytes) |
| 2,859 | `ner-decoder/src/gstreamer_provider.rs` | preview decoder |
| 2,532 | `apps/desktop/src-tauri/src/preview_pipeline/tests.rs` | preview scheduler tests |
| 2,191 | `octavius-app/src/dispatch.rs` | command dispatch |
| 2,156 | `ner-runtime/src/pipeline.rs` | export pipeline |
| 2,121 | `ner-protocol/src/perf.rs` | perf protocol |
| 2,100 | `craft-audio/src/read/native.rs` | native codec reader |
| 2,075 | `octavius-core/src/history.rs` | undo history |
| 1,999 | `craft-audio/src/sbc.rs` | SBC codec |
| 1,970 | `octavius-core/src/commands.rs` | command enum |
| 1,910 | `preview_loop/render.rs` (shell) | preview render loop |
| 1,820 | `ner-gpu/src/executor/transitions.rs` | GPU transition dispatch |
| 1,821 | `ner-muxer/src/profiles.rs` | codec/container legality |
| 1,606 | `ner-renderer/src/timeline/effects.rs` | CPU effect dispatcher (128 kinds) |
| 2,324 | `editor-ui/.../engine-core/reducer.ts` (TS) | TS reducer twin (90,779 bytes) |

## A.4 Subsystem inventory (derived from the tree, not assumed)

| # | Subsystem | Owner today | Location | Status |
|---|---|---|---|---|
| 1 | Video decode / demux | GStreamer (preview) + FFmpeg CLI (export) | `ner-decoder` | **duplicated** |
| 2 | Audio decode | Symphonia → FFmpeg fallback | `ner-audio/src/lib.rs:2159,2276` | single path, 2 backends |
| 3 | Media probe / identity | ffprobe + SHA-256 store | `octavius-media`, `ner-decoder/src/ffmpeg.rs` | single |
| 4 | Audio mixing / DSP / automation | `AudioSession` (live) + `AudioMixer` (offline) + `soundcraft-dsp` + `ner-audio` rack | `octavius-playback`, `ner-audio`, `soundcraft-dsp` | **duplicated (2 engines, 2 DSP stacks)** |
| 5 | Loudness / true-peak | custom BS.1770 (`ner-audio/analysis/loudness.rs`), not wired to export | `ner-audio` | **not on delivery path** |
| 6 | Playback clock / transport | custom monotonic anchor | `octavius-playback/src/engine.rs`, shell `playback_clock.rs` | single custom |
| 7 | Preview scheduling / ring / presentation | custom ring, scheduler, Win32 surface, webview blit | shell `preview_pipeline/`, `preview_render/`, `preview_surface/`, `preview_loop/`, TS `player/` | **two presentation paths** |
| 8 | Preview cache | content-addressed chunk cache | `octavius-preview-cache` | single |
| 9 | Timeline model / edits / undo | Rust core + TS reducer twin | `octavius-core`, `octavius-app`, TS `engine-core/` | **duplicated state** |
| 10 | Keyframes / easing | `ner-curves` + WASM/TS twin | `ner-curves`, `curves-wasm`, TS `curves/` | single authority + generated twin |
| 11 | Frame evaluation | `ner-evaluation` | `rust/export/crates/evaluation` | single |
| 12 | GPU compositing / effects | wgpu executor + WGSL | `ner-gpu` | single (primary) |
| 13 | CPU compositing / effects | custom CPU kernels | `ner-renderer` (39,656 L) | **duplicate of GPU** |
| 14 | Transitions | GPU shaders + CPU kernels + 9 metadata lists | `ner-gpu`, `ner-renderer`, `evaluation/types`, `transition_catalog`, `octavius-core/transitions_registry`, preflight, TS catalogs | **duplicated** |
| 15 | Grading / colour management | u8 sRGB math in renderer + GPU shader; `ner-color` crate off-path; no `ColorInfo` | `ner-renderer/src/grading.rs`, `ner-gpu/shaders/grading.rs`, `ner-color` | **duplicated & bypassed** |
| 16 | Text layout / shaping / painting | Skia painter + legacy painter + ab_glyph measure | `ner-evaluation/text_renderer/` | **duplicated** |
| 17 | Fonts | Inter + JetBrains Mono bundled; no fallback/itemisation | `text_renderer/bundled_fonts.rs` | incomplete |
| 18 | Captions / ASR | whisper-rs + custom sentence split + evidence alignment + custom language ID | `octavius-captions` | custom heuristics |
| 19 | Masking / rotoscoping | SAM2 ONNX via custom `ort_sys.rs` FFI, SDF refine, optical-flow tracker | `ner-mask-intel`, shell `mask_tracking.rs` | single, custom FFI |
| 20 | Export pipeline | preflight → audio → evaluate → render → encode → validate → promote | `ner-runtime/src/pipeline.rs` | single |
| 21 | Encoding / muxing | FFmpeg CLI + legality profiles; unused `ner-encoder` convert; unused craft-media muxers | `ner-muxer`, `ner-encoder`, `craft-media` | **triplicated** |
| 22 | Project persistence / recovery | JSON envelope, atomic writes, autosave, recovery | `octavius-format` + TS localStorage autosave | single + TS mirror |
| 23 | Version control | custom object store/DAG/merge/transactions | `octavius-vcs` (27,934 L) | single custom |
| 24 | Interchange | TS XMEML connector (not wired to runtime), unused craft-xml | `connector/`, `craft-xml` | **not wired** |
| 25 | Media assets / proxies | asset store; **no proxy generation** | `octavius-media` | missing capability |
| 26 | UI ↔ native IPC | 272+ Tauri commands, typed bridge | shell `app.rs`, `commands/`, TS `bridge/` | single |
| 27 | AI gateway / browser host | CEF browser, provider gateway, vault | shell `browser/`, `ai/` | out of media scope |
| 28 | Resource management / telemetry | PDH governor, stage profiles | shell `resource_governor.rs`, `ner-runtime/profile.rs` | single |
| 29 | Plugin architecture | none (empty `octavius-plugins`) | — | missing |
| 30 | Build / CI / packaging | Tauri bundling, 2 workflows, no test/build CI | `.github/workflows/`, `packaging/` | thin CI |
| 31 | Dead vendored code | Transit DAW engine (379,142 L) | `rust/engine/vendor/transit` | **unused** |
| 32 | Dev tooling | typography-bench, subtitle QC, Python power-word detector | `tools/`, `power-word-detection/` | off-path |

## B.1 Dependency map — Tauri shell (direct path deps, `apps/desktop/src-tauri/Cargo.toml`)

```
octavius-tauri-shell
├─ octavius-core ── octavius-format? (format depends on core)
├─ octavius-format
├─ octavius-vcs ── octavius-core, octavius-format
├─ octavius-app ── octavius-core, octavius-format, octavius-media
├─ octavius-media
├─ octavius-preview-cache ── octavius-core, octavius-media, octavius-playback
├─ octavius-playback ── octavius-core, octavius-media, octavius-format, ner-audio, cpal(fork)
├─ ner-protocol / ner-capabilities / ner-muxer / ner-evaluation / ner-renderer
├─ ner-decoder ── ner-protocol, gstreamer 0.25, symphonia, image
├─ ner-gpu ── ner-render-graph ── ner-protocol, ner-evaluation, ner-snapshot, ner-forensic
├─ ner-runtime ── (pipeline) ner-audio, ner-muxer, ner-evaluation, ner-renderer, ner-gpu, ner-decoder, ner-preflight, ner-protocol
├─ ner-audio ── symphonia, rubato, ffmpeg CLI fallback
├─ ner-mask-intel ── custom libloading ORT FFI (ort_sys.rs)
├─ octavius-captions ── whisper-rs 0.14
├─ octavius-clipping ── octavius-core
├─ octavius-audio-lab-core ── rnnoise, soundcraft-dsp, craft-audio
├─ craft-audio (features=encode) ── craft-media, craft-xml
├─ transit-audio-backend  ← declared, 0 code references
└─ transit-audio-wasapi  ← declared, 0 code references (pulls transit-rt)
```

## B.2 Dependency map — engine workspace (`rust/engine/Cargo.toml`)

- `octavius-core` is the root of the model; `octavius-format`, `octavius-vcs`, `octavius-app`, `octavius-clipping` depend on it.
- `octavius-playback` depends on `octavius-core`, `octavius-media`, `octavius-format` and on `ner-audio` (cross-workspace path dep).
- `octavius-preview-cache` depends on `octavius-core`, `octavius-media`, `octavius-playback`.
- `octavius-audio-lab-core` → `rnnoise`, `soundcraft-dsp`, `craft-audio` → `craft-media`, `craft-xml`.
- Workspace members include `vendor/transit/crates/transit-*` (glob) and `vendor/transit/crates/craft-docpath`.

## B.3 Dependency map — export workspace (`rust/export/Cargo.toml`)

```
ner-protocol ── serde/snapshot types
ner-snapshot ── protocol, curves, evaluation(validate)
ner-evaluation ── protocol, snapshot, ner-effects, ner-forensic, skia-safe(optional), rustybuzz(optional), ttf-parser
ner-render-graph ── protocol, evaluation, snapshot, forensic
ner-renderer ── render-graph (CPU compositor, CPU kernels, grading)
ner-gpu ── render-graph, decoder, evaluation, forensic (wgpu executor)
ner-decoder ── protocol, gstreamer, symphonia, image
ner-audio ── protocol, symphonia, rubato
ner-muxer ── decoder (ffmpeg locate), profiles
ner-preflight ── gpu (capability registries/analyzer)
ner-runtime ── audio, muxer, evaluation, renderer, gpu, decoder, preflight, protocol
ner-color ── standalone (only used by renderer input-LUT plumbing + builtin LUT map)
ner-mask-intel ── standalone (libloading ORT FFI)
```

## B.4 Cross-cutting duplication map

| Responsibility | Implementation A | Implementation B | Implementation C |
|---|---|---|---|
| Video decode | GStreamer (`gstreamer_provider.rs`) | FFmpeg CLI per frame (`video_provider.rs`) | craft-media demuxers (unused) |
| Audio decode | Symphonia (`ner-audio`) | FFmpeg CLI fallback | craft-audio codecs (single WAV use) |
| Audio DSP | `ner-audio` rack | `soundcraft-dsp` | `transit-dsp` (unused, 27,329 L) |
| Audio graph driver | `AudioSession` (live) | `AudioMixer` (offline) | — |
| Loudness | custom BS.1770 | (libebur128 not present) | — |
| Text shaping/paint | Skia painter | legacy `word_run.rs` | DOM caption preview (TS) |
| Text measurement | ab_glyph per-char | rustybuzz shaped advance | — |
| Colour transforms | `ner-color` | `renderer/grading.rs` u8 | GPU grading WGSL |
| Compositing | wgpu executor | CPU compositor (`renderer`) | — |
| Effects | GPU shaders (105 kinds) | CPU kernels (128 kinds) | — |
| Transitions | GPU arms (48 kinds) | CPU kernels (121 kinds) | 9 metadata lists |
| Encoding/mux | FFmpeg CLI | `ner-encoder` convert (unused) | craft-media muxers (unused) |
| State reduction | Rust `octavius-core` | TS `engine-core/reducer.ts` | — |
| Preview presentation | Win32 HWND (native) | WebGPU/WebGL2 blit (webview) | — |
| Persistence | `octavius-format` (native) | TS `localStorage` autosave | VCS recovery snapshots |
| Interchange | TS XMEML connector | craft-xml (unused) | — |
| Easing | `ner-curves` (Rust) | generated WASM/TS twin | — |
