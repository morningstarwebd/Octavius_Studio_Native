# Octavius Studio — Source-Level Architecture, Ownership & Elimination Dossier

**Investigation date:** 2026-12-18  
**Mode:** read-only investigation; this report is the only file created  
**Repository:** `D:\Octavius_Studio_Native`  
**Branch:** `production-readiness`  
**HEAD:** `06ff08093015f320e8b33d831e892246e3e1568c`  
**Status:** investigation delivered; no source, manifest, lockfile, test, configuration, roadmap, branch, commit, or artifact was modified

> **Evidence rule:** the repository is the source of truth. Documentation is a claim to verify.  
> **Verification limit:** no build, test suite, benchmark, or export was executed in this session.  
> Runtime claims are limited to existing logs cited below. Source presence is not runtime proof.

---

## 0. Executive summary

Octavius is a coherent hybrid NLE:

- a Next.js / React / TypeScript editor UI,
- a Rust engine for project state, commands, history, persistence, VCS, media identity, playback and preview,
- a Tauri 2 desktop shell,
- a Rust export/render stack with GStreamer preview decode, FFmpeg streaming export decode/encode/mux/validate, wgpu/WGSL GPU rendering, CPU fallback, Skia text, ner-audio DSP, and ONNX Runtime mask infrastructure.

The architecture is not a random collection of frameworks. Its dominant problems are:

1. **Representation ceiling:** 8-bit RGBA frames and u8 grading, despite a colour-science crate that can do linear/HDR math.
2. **Two implementations of several responsibilities:** CPU/GPU effects and transitions, Skia/legacy text, Rust/TypeScript reducers, native/browser waveform and preview presentation paths.
3. **Large, partly redundant vendored/native payloads:** `craft-audio` (56,560 lines), `craft-media` (33,408), `craft-xml` (2,914), GStreamer runtime (1.14 GB), two identical FFmpeg trees (2 × 210 MB), browser runtime (465 MB).
4. **A control-document package that is stale relative to the working tree:** EO07, EO10, EO13-Mask, EO14-A, EO16 and EO18 work exists in code/commits, but most phase documents remain undefined.
5. **Unmeasured quality claims:** no controlled GStreamer-vs-FFmpeg A/B, no Skia production parity suite, no proxy capability, no AI mask quality baseline, no real-device audio E2E.

No replacement is authorised by this report. The next action remains the existing EO03-TEPA-A gate and the existing roadmap sequence.

---

## 1. Repository state and investigation boundaries

### 1.1 Exact state at investigation start

| Field | Observed value |
|---|---|
| Branch | `production-readiness` |
| HEAD | `06ff08093 docs(build-perf): add build performance audit scope and report` |
| Tracked modifications | **43** |
| Tracked deletions | **1** — `apps/editor-ui/tests/color-tool-cards-f05.test.ts` |
| Untracked entries | **20** |
| Root `Cargo.toml` | empty (0 lines); three separate Cargo workspaces |
| Engine workspace | `rust/engine`, 15 members |
| Export workspace | `rust/export`, 22 members including `tests`; `crates/bootstrap` excluded |
| Shell workspace | `apps/desktop/src-tauri`, its own workspace |
| Lockfile packages | engine **552**, export **524**, shell **901** |
| Git object store | 2.58 GiB packed; 120,050 in-pack objects |
| Tracked binaries/media | 2,081 PNG, 25 MP4, 4 WAV, 4 EXE, 1 WASM |
| Installer artifact | `packaging/output.msi` = **955,085,452 bytes** (untracked) |

### 1.2 Existing uncommitted work — do not mistake for unfinished

| Workstream | Files / evidence | State |
|---|---|---|
| **EO14-A master true-peak limiter + seek parity** | `rust/export/crates/audio/src/master_limiter.rs` (new), `audio/src/lib.rs`, `analysis/loudness.rs`, `octavius-playback/src/audio_session.rs`, `scene/tests.rs` | Implemented in offline, streamed and live paths; tests present; not committed |
| **EO13-Mask typed ONNX Runtime** | `mask-intel/Cargo.toml`, `src/ort_sys.rs`, `src/sam2_engine.rs`, `tests/annotated_evaluation.rs` | Raw FFI replaced by `ort` 2.0.0-rc.2 (`load-dynamic`, `directml`); not committed |
| **Typography shaping/cache work** | `evaluation/Cargo.toml`, `text_renderer/font_store.rs`, `skia_paint.rs` | Shared rustybuzz shaping; typeface cache key includes weight; tests added; not committed |
| **EO16 / KI-19 VCS fix** | `vcs.rs`, `vcs_command_path_tests.rs`, `native-vcs-client.ts`, `combine-dialog.tsx`, `combine-resolution.ts`, `ki19-combine-stale-head.test.ts` | Implemented and tested; live WebView2 E2E not run (KI-02) |
| **Timeline / source-monitor reliability** | `reducer.ts`, `use-timeline-events.ts`, source-monitor actions/store, timeline header | Uncommitted UI fixes |
| **TEPA-A / EO07 / EO10 evidence** | `docs/architecture-replacement-audit/execution-03/tepa-a/**` | Active/owned evidence; read-only to this investigation |
| **EO18-A/EO18-B transition/FFT fixes** | Transition and FFT files are already committed (`d73024982`, `f7670d5f6`); the provenance report describes an older tree | Completed |

### 1.3 Investigation boundaries

Prohibited and not performed:

- no source edits,
- no new source files other than this report,
- no deletion or rename,
- no manifest or lockfile change,
- no dependency update,
- no formatter or automated fix,
- no build, test, benchmark, or export,
- no commit, staging, push, branch switch, reset, clean, stash, or revert,
- no modification of `docs/architecture-replacement-audit/execution-03/`.

Preserved:

- every uncommitted change,
- every untracked evidence file,
- the intentional deletion of `color-tool-cards-f05.test.ts`,
- Transit attribution files,
- FilmCraft-derived code, RNNoise and other adopted components.

### 1.4 Evidence labels

- `[SRC]` direct source read or repository search.
- `[LOG]` existing log or report in the repository.
- `[META]` file metadata / directory measurement.
- `[UNV]` not verified in this session.
- `[REC]` recommendation, not an accomplished change.

---

## 2. Executive KEEP / REMOVE / REPLACE / CONSOLIDATE register

Status vocabulary is exactly: **KEEP**, **REMOVE**, **REPLACE**, **CONSOLIDATE**, **DEFER**, **UNRESOLVED**.

| Technology / component | Current version | Repository location | Responsibility | Production usage | Dependency ownership | Runtime status | Duplicate implementation | Existing tests | Evidence | Decision | Canonical owner | Removal candidates | Roadmap gate | Risk if removed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Tauri + Next.js/React/TS | Tauri 2.11.5; Next 16.2.9; React 19.2.7 | `apps/desktop`, `apps/editor-ui` | Desktop host + UI | Packaged app | Direct | Loaded | No | Typecheck + contract tests | `tauri.conf.json`, `package.json` | **KEEP** | Current stack | — | — | Product unusable |
| Rust engine/export split | workspace crates | `rust/engine`, `rust/export` | Native processing | Yes | Direct/path | Loaded | No | Multiple | Cargo manifests | **KEEP** | Rust | — | — | Product unusable |
| Three Cargo workspaces | — | three manifests | Build isolation | Dev/build | — | Build-time | Build duplication | Build perf report | `Cargo.lock` counts | **CONSOLIDATE** | One workspace or shared target strategy | — | DEFER build-perf | Long builds, feature drift |
| wgpu + WGSL GPU compositor | 0.19.4 | `rust/export/crates/gpu` | GPU render/composite | Preview + export | Direct | Loaded; `backend=GPU` in logs | CPU fallback | `gpu` tests, parity tests | TEPA logs: 120/120 GPU frames | **KEEP** | `ner-gpu` | — | — | Rendering lost |
| CPU compositor / effects / transitions | — | `rust/export/crates/renderer` | Fallback + CPU-only coverage | Per-frame fallback; 22 effects/85 transitions CPU-only | Direct | Conditional | Yes, by design | Renderer tests | `CPU_EFFECT_KINDS`, `CPU_IMPLEMENTED_TRANSITION_KINDS` | **CONSOLIDATE** | GPU canonical; CPU fallback | Duplicate kernels after GPU parity | EO10 / EO13-FX | Frames with CPU-only features fail |
| GStreamer preview decode | 0.25.4 / app 0.25.2 / video 0.25.4 | `decoder/src/gstreamer_provider.rs`, shell `media_providers` | Program/source monitor video decode | Exclusive preview decoder | Direct via `ner-decoder` | Loaded at startup | No | GStreamer opt-in tests | `slots.rs:125-157`; release logs | **KEEP** | `GStreamerVideoProvider` | — | — | Preview video lost |
| FFmpeg streaming export decode | FFmpeg CLI 9.0.2 | `decoder/src/asset_store.rs`, `streaming/*` | Export video decode | Production export | Direct | Child process on demand | No (preview differs) | Streaming oracle tests | `asset_store.rs:266-291` | **KEEP** | `StreamingVideoProvider` | — | — | Export decode lost |
| Per-frame FFmpeg `VideoProvider` | — | `decoder/src/video_provider.rs` | Random-access/oracle fallback | Stills fallback, tests, validation | Direct | Conditional | Yes, historical path | `streaming_test.rs` oracle | `still_decode.rs`, tests | **KEEP (oracle/fallback)** | `VideoProvider` | Production primary role already removed | — | Parity oracle lost |
| FFmpeg CLI probe/encode/mux/validate/thumb/audio extraction | 9.0.2 | `octavius-media`, `ner-muxer`, `ner-runtime`, shell commands | Media I/O | Yes | Direct | Child processes | No | Multiple | `media_probe.rs`, `media_thumb.rs`, `pipeline.rs` | **KEEP** | FFmpeg CLI | — | Licence gate | Import/export/audio lost |
| Skia text painter | skia-safe 0.159.0 | `evaluation/src/text_renderer/skia_paint.rs` | Text raster | Production default | Direct/default feature | Loaded | Legacy painter | Skia unit tests; no golden production suite | `pipeline.rs:102-127` | **KEEP** | Skia | — | — | Text rendering lost |
| Legacy ab_glyph painter | — | `text_renderer/word_run.rs`, `pipeline.rs` | Legacy fallback; features Skia lacks | Env override + test default | Direct | Conditional | Yes | Text tests default legacy | `pipeline.rs:110-114` | **CONSOLIDATE / REMOVE later** | Skia after feature port | Legacy painter | EO11 | Missing spacing/skew/blur features |
| `ner-color` colour science | 0.1.0 | `rust/export/crates/color` | Colour transforms, LUT, tone mapping | Input LUT, creative look, curves | Direct | Loaded | Grade path duplicates math | Colour tests | `lumetri.rs`, `pipeline.rs` | **KEEP** | `ner-color` | — | — | Colour tools lost |
| u8 grading / RGBA8 frame contract | — | `renderer/src/grading.rs`, `gpu` passes, `renderer/src/types.rs` | Global grade + frame representation | Yes | Internal | Loaded | CPU/GPU grade duplicated | Tests | `apply_global_grading(&mut [u8])`; `Rgba8UnormSrgb` | **REPLACE** | Linear/FP16 frame + one grade | u8 grade path | EO08 / EO12 | Precision ceiling remains |
| `AudioMixer` + `AudioSession` | — | `ner-audio`, `octavius-playback` | Offline mix + live playback | Both active | Direct | Loaded | Two hosts, one core | Extensive | `audio_session.rs:9-25`; `audio/src/lib.rs` | **CONSOLIDATE** | `ner-audio` DSP/decode | Driver-layer duplication after EO14 | EO14 | Audio playback/export lost |
| Legacy `CpalSink` / `legacy-audio-sink` | — | `octavius-playback/src/audio_sink.rs` | Old render-once sink | Dead feature | Feature | Not enabled | Superseded by `AudioSession` | Tests may reference | Feature never enabled | **REMOVE** | `AudioSession` | `audio_sink.rs` cpal impl | — | Low after verification |
| `soundcraft-dsp` | 0.21.0 | `rust/engine/crates/soundcraft-dsp` | Audio Lab DSP | Audio Lab only | Direct via audio-lab-core | Loaded for Audio Lab | Not timeline mixer | 33 files/tests | `audio-lab-core` usage | **KEEP** | `soundcraft-dsp` | — | — | Audio Lab processing lost |
| `craft-audio` | 0.1.0 | `rust/engine/crates/craft-audio` | Codecs + WAV I/O | WAV encode/decode + `AudioBuffer` | Direct/feature-unified | Loaded | Overlaps symphonia/FFmpeg | 167 files/tests | `audio_lab.rs:131-145`; features decode/encode/peaks | **CONSOLIDATE / DEFER** | WAV-only writer/reader or `ner-audio` | Whole crate after parity | EO03-CRAFT | Audio Lab WAV I/O breaks |
| `craft-media` | 0.1.0 | `rust/engine/crates/craft-media` | Demux/mux containers | Only via craft-audio | Transitive | Loaded via features | Overlaps FFmpeg | 90 files/tests | reverse-dep grep | **DEFER** | FFmpeg | Whole crate if craft-audio removed | EO03-CRAFT | craft-audio codec features break |
| `craft-xml` | 0.1.0 | `rust/engine/crates/craft-xml` | Bounded XML | Only craft-audio WAV BWF | Transitive | Loaded via feature | No | 6 files/tests | `read/wav.rs` | **DEFER** | FFmpeg / local BWF parser | Whole crate | EO03-CRAFT | BWF metadata parsing breaks |
| `rnnoise` | 0.1.0 (BSD-3) | `rust/engine/crates/rnnoise` | Noise suppression | Audio Lab | Direct via audio-lab-core | Loaded | No | 2 files/tests | AD-05 | **KEEP** | `rnnoise` | — | — | Adopted feature lost |
| cpal fork | 0.16.0 | `rust/vendor/cpal` | WASAPI output | Audio device | Path patch | Loaded | No | Audio smoke tests | AD-01 / EO01 | **KEEP** | cpal fork | — | — | Audio output lost |
| Symphonia 0.5.5 | 0.5.5 | `ner-audio` | Audio decode | Yes | Direct | Loaded | FFmpeg fallback | Audio tests | `audio/src/lib.rs` | **KEEP** | Symphonia 0.5.5 | — | — | Audio decode lost |
| Symphonia 0.6.1 | 0.6.1 | `craft-audio` | Craft codec decode | Only craft-audio | Optional | Compiled when decode | Duplicate major version | craft tests | Cargo.toml | **DEFER** | Symphonia 0.5.5/FFmpeg | Via craft-audio | EO03-CRAFT | craft decode breaks |
| rubato | 0.14.1 | `ner-audio` | Resampling | Yes | Direct | Loaded | No | Audio tests | `audio/src/lib.rs` | **KEEP** | rubato | — | — | Audio resample lost |
| `ort` typed ONNX Runtime | 2.0.0-rc.2 | `mask-intel` | Neural inference | If model + DLL present | Direct | Dynamic load | Replaces raw FFI | Mask tests | `ort_sys.rs` | **KEEP** | `ort` | — | EO13-Mask | Mask AI architecture lost |
| SAM 2.1 Tiny Video | manifest 2.1.0 | `mask-intel` | Neural segmentation | Implemented; no checkpoint in repo | Direct | Conditional | Mock/analytical fallback | Live tests skip without checkpoints | `inference.rs`; no `checkpoints/` | **UNRESOLVED** | SAM2 via `ort` | — | EO13-Mask | Neural masking unavailable |
| EfficientSAM / MobileSAM / Cutie manifests | 1.0.0 | `mask-intel/src/manifest.rs` | Manifest-only model choices | None | — | Not loaded | No engine | Foundation tests | `manifest.rs:53-128` | **REMOVE or UNRESOLVED** | SAM2 | Manifest entries | EO13-Mask | Misleading model choices |
| whisper-rs | 0.14.4 | `octavius-captions` | Offline ASR | Yes when feature enabled | Direct/optional | Linked | No | Caption tests | Cargo features | **KEEP** | whisper.cpp | — | — | Captions lost |
| `octavius-vcs` | 0.1.0 | `rust/engine/crates/octavius-vcs` | Custom VCS/DAG/merge | Library active; shell disabled | Direct | Loaded but gated | No | 226 files | `VCS_ENABLED=false` | **KEEP library; DEFER product** | `octavius-vcs` | — | EO16 / P-03 | History/merge lost |
| `octavius-format` | 0.1.0 | `rust/engine/crates/octavius-format` | JSON envelope, atomic writes, recovery | Yes | Direct | Loaded | TS localStorage mirror | Multiple | `format` tests | **KEEP** | `octavius-format` | — | — | Persistence lost |
| TypeScript reducer | — | `engine/engine-core/reducer.ts` | Optimistic preview | Every command | Direct | Loaded | Rust reducer | Editor contract tests | `dispatch-facade.ts:32-41` | **CONSOLIDATE / DEFER** | Rust `Store` | TS reducer after optimistic patch | EO15 | UI latency regressions |
| Preview cache | 0.1.0 | `octavius-preview-cache` | Rendered chunk cache | Yes | Direct | Loaded | Not source proxies | Cache tests | `preview_render/*` | **KEEP** | preview cache | — | — | Pre-bake lost |
| Source proxy generation | — | none | 4K editing stand-ins | Missing | — | — | — | — | no proxy implementation | **UNRESOLVED** | New capability | — | EO09 | 4K remains expensive |
| `connector` XMEML | 0.1.0 | `connector/` | Interchange | Wired through adapter | Direct | Loaded on demand | No | Connector tests | `interchange/adapter.ts` | **KEEP** | connector | — | — | XML interchange lost |
| `curves-wasm` | 0.1.0 | `rust/export/crates/curves-wasm` | Rust easing authority in WASM | Generated TS used | Direct build script | Loaded in browser | Generated twin | Easing parity tests | `build-easing-wasm.mjs` | **KEEP** | Rust curves + generated WASM | — | — | Easing parity lost |
| `ner-encoder` | 0.1.0 | `rust/export/crates/encoder` | Buffered export + chunk type | Yes | Direct | Loaded | FFmpeg also encodes | Tests | `VideoEncoder` used by runtime/muxer | **KEEP** | `ner-encoder` | — | — | Buffered export path breaks |
| `ner-capabilities` | 0.1.0 | `rust/export/crates/capabilities` | Capability stub | None | Direct shell dep | Loaded | `ner-gpu`/`ner-muxer` do real probing | 72 lines | zero `ner_capabilities::` refs | **REMOVE** | Real probes | Whole crate | Verify build | Low |
| `trimora-bootstrap` | 0.1.0 | `rust/export/crates/bootstrap` | Launcher | None | Excluded | Not loaded | — | Own tests | no product ref | **REMOVE** | — | Whole crate | Verify packaging | Low |
| Browser audio extractor + `@ffmpeg/*` | 0.12.x | `editor-ui/src/.../utils/audio-extractor.ts`, `public/ffmpeg` | Browser WAV extraction | Dead | Direct | Not loaded | Native FFmpeg/WebAudio exist | No caller | zero callers | **REMOVE** | Native audio path | Module + 32 MB public WASM + deps | Verify | Low |
| GStreamer bundle | runtime 1.0 | `apps/desktop/src-tauri/gstreamer-runtime` | Preview plugins | Loaded | Bundled | Loaded | No | Plugin-discovery tests | 779 files, 1.14 GB | **CONSOLIDATE / prune** | Required subset | Unused plugin DLLs | DEFER packaging | Preview decode risk |
| Duplicate FFmpeg trees | 9.0.2 | desktop + decoder crate | Tool binaries | Desktop one packaged; decoder one dev/harness | Bundled | Loaded | Yes, identical | Build/pin tests | 2 × 210 MB | **CONSOLIDATE** | One canonical tree | Second tree | DEFER packaging | Harness path risk |
| Unused frontend packages | see §12.3 | `apps/editor-ui/package.json` | Declared only | None | Direct | Not loaded | — | — | import scan | **REMOVE** | — | package entries | Peer check | Low–medium |
| `audio_sink.rs` legacy sink | — | `octavius-playback/src/audio_sink.rs` | Old output sink | Dead feature | Feature | Not enabled | `AudioSession` | Tests may reference | `legacy-audio-sink` unused | **REMOVE** | `AudioSession` | cpal impl | Verify | Low |
| Empty stub dirs | — | `rust/engine/crates/{octavius-audio-session,...}` | None | None | Not members | Not loaded | — | — | zero files | **REMOVE** | — | Directories | — | None |
| `verify/` artifacts | — | `verify/` | Evidence | Test/CI only | — | — | — | — | 1,634 files, ~605 MB | **DEFER** | Scripts only | Bulk artifacts | EO17 / R-17 | Evidence loss |
| `power-word-detection/` Python | — | `power-word-detection/` | Research tool | Off-path | — | — | — | — | not in editor pipeline | **DEFER** | — | If research no longer needed | Policy decision | Research asset lost |

---

## 3. GStreamer versus FFmpeg

### 3.1 Preview video decode is GStreamer-exclusive

**Source evidence:**

- `apps/desktop/src-tauri/src/media_providers/slots.rs:125-157`
  - `open_gstreamer_video()` is the only video opener.
  - The FFmpeg probe closure is `unreachable!("FFmpeg is not a video decoder in the preview path")`.
  - A failure becomes `AssetResolutionError::GStreamerUnavailable`; there is no fallback.
- `rust/export/crates/decoder/src/gstreamer_provider.rs`
  - Pipeline: `filesrc → decodebin → queue → videoconvert/videoscale → capsfilter → appsink`, plus a silent fakesink for audio.
  - `gstreamer_plugins_ready()` requires `filesrc`, `decodebin`, `queue`, `videoconvert`, `videoscale`, `capsfilter`, `appsink`.
  - The appsink is bounded and non-dropping; a dedicated reader parks on backpressure.
  - GStreamer supplies decoded frames only; Octavius's `AudioSession` remains the playback clock.
- `rust/export/crates/decoder/src/decoder_policy.rs`
  - Demotes `d3d11h264dec`, `d3d12h264dec`, `mfh264dec`, `dxvah264dec` to rank `NONE` after an abnormal hardware session.
  - `OCTAVIUS_HW_DECODE=force-sw|force-hw` overrides.
- `apps/desktop/src-tauri/src/app.rs:472-501`
  - Configures the bundled runtime, initialises GStreamer, and applies the crash-marker policy at startup.
- `apps/desktop/src-tauri/src/gstreamer_runtime.rs:151-181`
  - `GST_PLUGIN_PATH` and `GST_PLUGIN_SCANNER_1_0` point at the bundled runtime.
  - Plugin discovery failure is typed and fatal; no FFmpeg fallback.
- `docs/30_PREVIEW_PERFORMANCE/evidence/RELEASE_RES_4K_2026-11-19.log` `[LOG]`
  - `GStreamer initialized as the exclusive preview video decoder`
  - `path=gpu`, `backend=GPU`
  - `[FRAME-STREAM] stream attached — one authoritative preview pipeline is live`

### 3.2 Export video decode is FFmpeg-backed and persistent

**Source evidence:**

- `rust/export/crates/decoder/src/asset_store.rs:266-291`
  - Production provider creation selects `StreamingVideoProvider::open_blocking_with_timeout`.
  - The comment states the old per-frame `VideoProvider` was the slow historical path.
- `rust/export/crates/decoder/src/streaming/process.rs`
  - Spawns one `ffmpeg` child emitting raw RGBA.
  - Software decode is the default; hardware is explicit opt-in.
  - The code records measured NVDEC session cost of 300 ms–1.5 s per spawn versus ~10–15 ms software decode per 720p frame.
- `rust/export/crates/decoder/src/video_provider.rs`
  - Still spawns `ffmpeg -ss … -frames:v 1`.
  - Used by `still_decode.rs`, parity/oracle tests, and validation helpers.
  - Not selected by `AssetStore::open_provider`.

### 3.3 Other FFmpeg-owned responsibilities

| Responsibility | Implementation |
|---|---|
| Import probe | `octavius-media/src/media_probe.rs` → `ffprobe` |
| Thumbnails | `octavius-media/src/media_thumb.rs` → `ffmpeg` single-frame PNG |
| Audio extraction for captions | `apps/desktop/src-tauri/src/commands/captions.rs` → `ffmpeg` |
| Audio extraction for clipping | `commands/clipping_worker.rs` → `ffmpeg` |
| Audio staging on import | `commands/media.rs:1201-1276` → `ffmpeg` |
| Preview cache encode/decode | `octavius-preview-cache/src/{encoder,reader,codec}.rs` → `ffmpeg` |
| Export encode/mux | `ner-muxer` `StreamHandle` or buffered `VideoEncoder` + `Mp4Muxer` |
| Export validation | `ffprobe` in `ner-runtime` |
| Image/still fallback | `image_provider.rs`, `still_decode.rs` |

### 3.4 Decision

- **GStreamer is not dead, optional, or an experiment.** It owns the program-monitor and source-monitor video decode path.
- **FFmpeg is not a fallback in preview.** That is deliberate and enforced by an `unreachable!()` test seam.
- **The two decoders are specialized, not accidental duplicates.** Both implement the same `FrameProvider` seam, so consolidation is technically possible, but no controlled A/B evidence exists for export.
- **REPLACE is not authorised.** `TQ-01` (GStreamer as media authority) and `TQ-02` (persistent libav) remain **NOT ADOPTED**.
- **Removal consequences:** removing GStreamer breaks preview; removing FFmpeg breaks import, thumbnails, captions, clipping, audio, export encode/mux/validation.
- **Unresolved:** no measured GStreamer-preview vs FFmpeg-streaming export A/B on identical media. EO07 measured sequential fetch improvement, not cross-backend parity.

---

## 4. Skia versus legacy text renderer

### 4.1 Production path

`rust/export/crates/evaluation/src/text_renderer/pipeline.rs:102-127`:

- `skia-paint` is the default feature (`evaluation/Cargo.toml:9-10`).
- Backend selection is read once via `OnceLock`:
  - `NER_TEXT_BACKEND=legacy|off|0` → legacy.
  - `NER_TEXT_BACKEND=skia` → Skia.
  - otherwise → `!cfg!(test)`.
- The Skia path calls `render_words_skia(...)` and returns.
- The legacy path continues below.

`skia_paint.rs`:

- Shapes with `rustybuzz` via the shared `shape_text_rustybuzz`.
- Builds a `skia_safe::TextBlob`, rasterizes on a CPU N32 premultiplied surface, reads back, composites.
- The GPU executor uploads the CPU-rasterized text texture (`gpu/src/executor/text.rs`); there is no separate GPU text shaping pipeline.

Uncommitted typography work:

- shared rustybuzz shaping between measurement and paint (`font_store.rs`, `skia_paint.rs`),
- variable-font cache key includes weight: `(ptr, len, weight)`,
- additional Skia tests.

### 4.2 What remains duplicated

The legacy painter still implements features the Skia path does not fully cover, per `OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md`:

- letter/word spacing,
- synthetic bold/italic shear,
- skew X/Y,
- per-word blur,
- container/dynamic transforms and per-word dynamic scale/rotation/opacity.

The uncommitted typography work does not close all of these gaps.

### 4.3 Test ownership

- Production default is Skia outside `cfg(test)`.
- Under `cfg(test)` the default remains **legacy** unless `NER_TEXT_BACKEND=skia` is set.
- Therefore the main text test suite does not exercise the production painter by default (KI-15 remains true).
- Skia unit tests exist in `skia_paint.rs`, but a full golden-image parity suite under the production backend is not present.

### 4.4 Decision

- **KEEP Skia as canonical.**
- **CONSOLIDATE:** port the remaining legacy-only properties and run the main text suite with `NER_TEXT_BACKEND=skia`.
- **REMOVE legacy painter later**, after parity tests; deleting it now would remove features.
- **Do not add Skia Paragraph/GPU text** merely because it exists; no measured need (`EV-10` is DEFER).

---

## 5. CPU versus GPU compositor

### 5.1 There is one pipeline with two backends

`rust/export/crates/renderer/src/pipeline.rs:360-466`:

- `RenderPipeline` holds `gpu: Option<RenderGraphExecutor>` and `cpu: TimelineRenderer`.
- `with_backend`:
  - `None` → GPU preferred, CPU fallback.
  - `Some(Backend::Gpu)` → require GPU.
  - `Some(Backend::Cpu)` → skip GPU unconditionally.
- `last_backend` records which backend actually rendered the last frame, because GPU can fail per frame and fall back to CPU.

Preview and export use the same stack:

- Preview: `octavius-playback::scene::context` constructs `EvaluationEngine` + `RenderPipeline`; `scene/rendering.rs` uses the same evaluator/renderer.
- Export: `ner-runtime/src/pipeline.rs` uses `EvaluationEngine` + `RenderPipeline`.
- Runtime logs show `backend.gpu_frames=120`, `backend.cpu_frames=0` for the export harness and `backend=GPU` for preview frames.

### 5.2 Coverage, not two production compositors

| Metric | Count | Evidence |
|---|---:|---|
| GPU effect kinds | **106** | 52 legacy shader kinds + 54 family shader kinds |
| CPU effect kinds | **128** | `CPU_EFFECT_KINDS` |
| CPU-only effect kinds | **22** | `GPU_UNSUPPORTED_EFFECTS` |
| GPU transitions | **48** | `SUPPORTED_TRANSITION_KINDS` |
| CPU transitions | **121** | `CPU_IMPLEMENTED_TRANSITION_KINDS` |
| CPU-only transitions | **85** | `CPU_ONLY_TRANSITION_KINDS` |
| GPU-only transitions | **12** | `SUPPORTED_TRANSITION_KINDS` minus `CPU_IMPLEMENTED_TRANSITION_KINDS` |

CPU-only effects include temporal effects, text burn-in, and 16 donor alias kernels. They are pinned CPU-only with reasons and routed per frame.

GPU-only transitions:

`ocx-mosaic-impact`, `ocx-typewriter-impact`, `ocx-star-wipe-impact`, `ocx-wave-impact`, `ocx-stretch-impact`, `ocx-mirror-impact`, `ocx-split-impact`, `ocx-3d-roll`, `ocx-3d-spin`, `ocx-page-peel-impact`, `ocx-glitch-2`, `ocx-blur-to-color`.

If GPU is unavailable, these degrade to the loud cross-dissolve fallback.

### 5.3 Decision

- **KEEP the GPU executor as canonical.**
- **CONSOLIDATE** the CPU paths as the fallback and explicit CPU-only coverage; do not delete them until GPU parity covers the 22 effects and 85 transitions, and the 12 GPU-only transitions have a CPU path or an explicit product decision.
- **Effects/transitions are implemented twice** (CPU kernel + WGSL). That is a real maintenance duplication, but it is intentional fallback coverage, not two competing compositors.
- **No third compositor found.** Remotion preview is removed (`preview_default.rs:74-75`); native preview is the only preview. Webview blit remains a presentation path, not a compositor.
- **Unresolved:** no measured CPU-vs-GPU parity/performance matrix on the current tree.

---

## 6. Colour architecture

### 6.1 What exists

- `ner-color` (`rust/export/crates/color`) provides:
  - `ColorInfo`, primaries/transfer/matrix/range,
  - BT.709/2020, PQ, HLG, BT.2390 tone mapping, gamut, LUTs, curves, creative looks.
- `ner-color` is used by:
  - `renderer/src/lumetri.rs` for input LUT, creative look, curve LUT,
  - `renderer/src/pipeline.rs` for input-LUT routing,
  - tests for colour/look contracts.
- The **primary global grade** is `renderer/src/grading.rs`: it operates on stored display bytes `0..255` (`apply_global_grading(&mut [u8], ...)`), matching the WGSL `GLOBAL_GRADING_FRAG` in `gpu/src/shaders/grading.rs`.
- The GPU intermediate format is `Rgba8UnormSrgb` (`gpu/src/executor/passes.rs:69,74,317,433`).
- Frames are `RenderedFrame { rgba: Vec<u8>, ... }` (`renderer/src/types.rs:5-18`).
- The export configuration refuses HDR rather than faking it (`protocol/src/export_config.rs:221-223`, `hdr_is_refused_not_faked` test).

### 6.2 Duplication and bypass

- **CPU and GPU grade implementations are duplicated** (u8 math in `grading.rs`, WGSL in `shaders/grading.rs`). They are intended to match pixel-for-pixel.
- **`ner-color` is not the primary grade authority.** It is used for specific transforms, not for the global grade.
- **No `ColorInfo` crosses decode → frame → render → encode.** `octavius-media` probe does not parse colour metadata; `ner_protocol` has no colour-info frame field; the decoder transport is RGBA8.
- **8-bit ceiling is real:** decode RGBA8 → GPU Rgba8UnormSrgb passes → CPU `Vec<u8>` → encoder. A declared 10-bit output cannot restore discarded precision.

### 6.3 Decision

- **KEEP `ner-color`** as a colour-science library and test oracle.
- **REPLACE** the u8 grade path with a single linear/float grade implementation and a frame contract carrying `ColorInfo`.
- **CONSOLIDATE** CPU/GPU grade math into one authoritative implementation after the frame contract changes.
- **DEFER** OpenColorIO. `TQ-05` and R-04 are **PROPOSED/NOT ADOPTED**. OCIO cannot fix an 8-bit, non-linear path by itself.
- **Roadmap gate:** EO08 (frame contract) then EO12 (colour). Do not start EO12 ahead of EO08.

---

## 7. Audio architecture

### 7.1 Actual ownership

| Responsibility | Owner | Evidence |
|---|---|---|
| Audio decode + FFmpeg fallback | `ner-audio` | `audio/src/lib.rs`, `decoder` fallback |
| Resampling | `rubato` inside `ner-audio` | `audio/src/lib.rs` |
| DSP rack (timeline effects) | `ner-audio` rack | `audio/src/rack/*` |
| Offline mix | `AudioMixer` | `audio/src/lib.rs:1300+` |
| Live preview mix | `AudioSession` | `octavius-playback/src/audio_session.rs` |
| Device output | cpal (WASAPI) | shell feature `audio-device` |
| Audio Lab voice cleanup | `octavius-audio-lab-core` + `soundcraft-dsp` + `rnnoise` + `craft-audio` | `audio-lab-core` |
| WAV encode/decode for Audio Lab | `craft-audio` | `commands/audio_lab.rs:131-145` |
| Loudness / true peak | `ner-audio/analysis/loudness.rs` | BS.1770 implementation |
| Master limiter | `ner-audio/master_limiter.rs` (uncommitted integration) | both `AudioMixer` and `AudioSession` |

### 7.2 Are there duplicate mixers?

No — there are **two hosts over one core**:

- `AudioSession::create` decodes each clip through `AudioMixer::prepare_dry_clip`, renders each clip through the `ner_audio` rack, and then performs its own live block mixing and transport.
- `AudioMixer::render_audio` performs the same decode → resample → trim → rate → stereo → rack tail for the offline path.
- The code comments explicitly state the per-clip tail is reused so preview and export match sample-for-sample.
- `AudioSession` deliberately never calls `AudioMixer::render_audio` after creation (`audio_session_no_project_rerender.rs`).

So this is **CONSOLIDATE**, not “two engines”: one DSP/decode core, two execution hosts.

### 7.3 What is duplicated or dead

- `soundcraft-dsp` is **not** the timeline mixer. It is used only by `octavius-audio-lab-core` for Audio Lab (biquad, meter, spectrum, resample, plugins). That is a second DSP stack, but a **different feature responsibility**, not a duplicate timeline mixer.
- `craft-audio` is used only for:
  - `AudioBuffer` type alias in Audio Lab,
  - float32 WAV encode,
  - WAV decode for exported true-peak measurement.
  It pulls in all codecs because `decode = ["decode-native", "symphonia"]` and `audio-lab-core` enables `decode`, `encode`, `peaks`, `serde`.
- Legacy `audio_sink.rs`:
  - The real `CpalSink` is behind `legacy-audio-sink`.
  - The shell enables only `audio-device`; `legacy-audio-sink` is not enabled anywhere.
  - `PreviewAudioSink` therefore resolves to `NullSink` in production, and the old render-once sink is dead feature code.
- `AudioSession` is active: the UI calls `octavius_audio_session_*` through `native-audio-transport.ts`, and the shell registers the commands (`app.rs`).
- Source Monitor uses a second `AudioSession` over a synthetic one-clip snapshot; it is mutually exclusive with the program session by policy.

### 7.4 Master limiter

- `master_limiter.rs` implements a channel-linked lookahead true-peak limiter (BS.1770-4 4× polyphase, default −1.0 dBTP, ~1.33 ms lookahead, 100 ms release).
- Integrated into:
  - `AudioMixer::render_audio` (offline),
  - `AudioMixer::render_audio_streaming` (streamed export),
  - `AudioSession` live worker (preview).
- Tests cover offline/streaming parity, channel linking, short-tail flush, seek into active limiting, transient release, and preview/export parity.
- **Status:** implemented but uncommitted and not independently audited. KI-18 still says “no master limiter”; that documentation row is stale relative to the working tree.

### 7.5 Decision

- **KEEP** `ner-audio` as the single DSP/decode/mix core.
- **KEEP** `AudioSession` and `AudioMixer` as two necessary hosts.
- **REMOVE** the dead `legacy-audio-sink` feature and `CpalSink` implementation after confirming no test enables it.
- **KEEP** `soundcraft-dsp` for Audio Lab, unless Audio Lab is retired; do not merge it into `ner-audio` without a feature decision.
- **KEEP** `rnnoise` (AD-05).
- **CONSOLIDATE / DEFER** `craft-audio` to a WAV-only path or `ner-audio` replacement (EO03-CRAFT).
- **Unresolved:** no real-device WASAPI E2E, no independent null-test/true-peak verification, no measured resampler quality.

---

## 8. State and command architecture

### 8.1 Authoritative writer

- `apps/editor-ui/src/features/editor/bridge/native-authority.ts:20-23`: `isNativeAuthority()` is true whenever `isNativeShell()` is true. There is no selectable mode.
- `dispatch-facade.ts:32-41`: under native authority, the local TypeScript leg runs first as a **non-undoable optimistic preview**; Rust is the sole writer of record; the Rust revision supersedes the local projection at the next hydrate boundary.
- `rust/engine/crates/octavius-app/src/dispatch.rs`: `Store::dispatch` is the authoritative reducer/history writer.
- `apps/desktop/src-tauri/src/state/core.rs:48-56`: the shell manages the existing `octavius_app::Store`, not a second state system.
- Undo/redo is native (`Store` + `octavius-core/history.rs`).

### 8.2 Duplication that remains

- The TypeScript reducer is still a full parallel reducer (`engine-core/reducer.ts`, ~2,144 lines / 91 KB) and runs on every command.
- This is intentional for UI responsiveness, but it is duplicated mutation logic and a parity risk.
- There are direct local dispatch paths (e.g. `engine/atomic-commands.ts` calls `engineStore.dispatch`) that bypass the facade; they are local-only but still mean “one boundary” is not literally universal.
- `commands.ts` exposes 96 `EditorCommand` type literals; Rust has the matching command enum/reducer.

### 8.3 Decision

- **KEEP Rust as the authority.** This part of R-12 is already implemented.
- **CONSOLIDATE / DEFER** the TS reducer into a narrow optimistic patch layer, or remove it once IPC latency is acceptable.
- **Do not remove it now:** the UI cannot await IPC per keystroke, and the web-only fallback still needs a local store.
- **Roadmap gate:** EO15. Any change touches the `EditorCommand`/DTO contract and must be one interface change.

### 8.4 VCS and persistence

- `octavius-vcs` is a mature custom DAG/merge/transaction engine (226 files, 44,586 lines).
- Production shell `VCS_ENABLED=false` (`state/core.rs:43-46`); 34 commands are registered but error/no-op when disabled. This is a product gap, not a dead library (KI-12).
- `octavius-format` owns versioned JSON, atomic writes, autosave, recovery.
- TS `localStorage` autosave mirror still exists; that is a second save path, not a second authority.
- Decision: **KEEP** both libraries; **DEFER** the “custom VCS vs git” and “SQLite vs JSON” investigations (R-09/R-10 are proposals only).

---

## 9. Media import, proxy and cache architecture

### 9.1 Import and identity

- `octavius-media` owns:
  - SHA-256 content identity (`asset_id.rs`, `media_hash.rs`),
  - `ffprobe` metadata (`media_probe.rs`),
  - thumbnails (`media_thumb.rs`),
  - source resolution (`source.rs`),
  - asset registry (`registry.rs`).
- The shell import path probes, copies, hashes, and registers; audio is staged to WAV with FFmpeg (`commands/media.rs:1201-1276`).
- There is one canonical format registry in `ner-decoder/src/formats.rs`, re-exported by `octavius-media`.

### 9.2 Proxy status

- **No source proxy system exists.**
  - Editor search for proxy generation returns only unrelated matches.
  - `octavius-vcs/src/adapter/media.rs` explicitly says proxies are not in the project model.
  - `octavius-preview-cache` has a `ProxyH264` codec, but that is an **encoded rendered preview chunk**, not a low-resolution source stand-in.
- 4K playback therefore decodes the original source. `docs/NEW_FINDINGS.md` and the quality audit identify this as the main practical 4K limitation.
- Decision: **proxy generation is a missing capability**, not a removable subsystem. Gate: EO09.

### 9.3 Preview cache

- `octavius-preview-cache` owns:
  - canonical frame/time math,
  - deterministic keys,
  - chunk-scoped dependency projection,
  - persistent artifact store + atomic commit + byte-budgeted eviction,
  - FFmpeg segment encode/read adapters,
  - render job queue.
- It deliberately owns no pixel logic. It stores already-rendered chunks.
- It is active in `preview_render/{worker,service,still}.rs`.
- Decision: **KEEP**. Historical D-24 (“remove preview cache”) has no evidence; GStreamer does not replace a rendered-result cache.

### 9.4 Waveforms

There are multiple waveform paths:

1. Native waveform envelope: `commands/audio.rs` `octavius_audio_waveform_peaks`, using `ner_audio::analysis::decode_range_to_waveform` + `waveform::slice_and_merge`, with an LRU byte-budget cache.
2. Native waveform bytes: `octavius_audio_waveform_bytes` returns base64 WAV bytes for the timeline.
3. Browser fallback: `timeline/audio-data-loader.ts` decodes bytes with `@remotion/media-utils` `getAudioData`, or fetches the web `src` and decodes with WebAudio (`media-extraction.ts` `decodeAudioData`).
4. `octavius_audio_analyze` also exposes loudness/true peak/waveform/spectrum.

This is **CONSOLIDATE**: the timeline should use one native peak path, not “native bytes decoded by the browser” plus a native peak command plus a browser fallback.

### 9.5 Audio extraction

- Captions, clipping, and import audio staging all spawn FFmpeg. This is real, active, and serialized by the shell.
- Decision: **KEEP** FFmpeg for extraction; **DEFER** a background conform pipeline (EO09/EO14).

---

## 10. AI and ONNX architecture

### 10.1 Runtime integration

- Uncommitted code replaces raw `libloading` FFI with typed `ort`:
  - `mask-intel/Cargo.toml`: `ort = "=2.0.0-rc.2"`, `ort-sys = "=2.0.0-rc.2"`, `load-dynamic`, `directml`.
  - `src/ort_sys.rs`: `ort::init_from(probed dll)`, `Session::builder()`, `DirectMLExecutionProvider`, CPU fallback.
  - `src/sam2_engine.rs`: typed `SessionOutputs`/`Tensor`, five-graph SAM 2.1 Tiny Video bundle.
- `ort_probe.rs` searches:
  - `checkpoints/onnxruntime.dll`,
  - `C:\Windows\System32\onnxruntime.dll`.
  On this host, `C:\Windows\System32\onnxruntime.dll` exists (10,675,424 bytes), so the runtime can load. It is **not bundled** by `tauri.conf.json`.

### 10.2 Models

- `manifest.rs` defines:
  - `efficient_sam_ti()` — manifest only,
  - `mobile_sam()` — manifest only,
  - `cutie_vos()` — manifest only,
  - `sam2_tiny_video()` — live engine path if checkpoint present.
- `inference.rs` searches `checkpoints/sam2.1-tiny-video-onnx` in several paths and falls back to analytical/mock behavior if absent.
- **No `checkpoints/` directory exists in the repository.** No `.onnx` files are tracked or present.
- Tests skip live neural tests when checkpoints are missing.
- Therefore:
  - SAM 2.1 Tiny is **implemented but not operational in this checkout**.
  - EfficientSAM/MobileSAM/Cutie are **manifest-only**.
  - No IoU/flicker/quality measurement can be claimed.

### 10.3 Decision

- **KEEP** the typed `ort` integration and SAM 2.1 architecture.
- **REMOVE or mark UNRESOLVED** the manifest-only model entries if they have no engine behind them; do not leave them looking like available choices.
- **UNRESOLVED:** model packaging, ORT runtime bundling, checkpoint licence verification, DirectML/CPU parity, labelled quality evaluation.
- **Roadmap gate:** EO13-Mask. Do not claim neural segmentation quality.

---

## 11. Vendored and unused code

### 11.1 Current counts (recalculated)

| Component | Files | Lines | Workspace member? | Reverse dependency |
|---|---:|---:|---|---|
| `craft-audio` | 167 | **56,560** | yes | shell (encode), `octavius-audio-lab-core` (decode/encode/peaks/serde) |
| `craft-media` | 90 | **33,408** | yes | only `craft-audio` |
| `craft-xml` | 6 | **2,914** | yes | only `craft-audio` (WAV BWF) |
| `soundcraft-dsp` | 33 | **10,472** | yes | only `octavius-audio-lab-core` |
| `rnnoise` | 2 | **260** | yes | only `octavius-audio-lab-core` |
| cpal fork | — | — | path patch | engine + shell |
| `octavius-vcs` | 226 | **44,586** | yes | shell/engine |
| Transit DAW | **0 source files** | 0 | no | removed by EO01 |
| Transit attribution | 4 files | 34,003 bytes | retained | editor attribution test |

Other current source sizes:

| Area | Files | Lines |
|---|---:|---:|
| `rust/engine/crates` | 867 | 270,862 |
| `rust/export/crates` | 481 | 188,220 |
| `apps/desktop/src-tauri/src` | 256 | 98,028 |
| `apps/editor-ui/src` | 1,013 | 196,092 |

### 11.2 What is actually used

- `craft-audio`:
  - `commands/audio_lab.rs:131-145`: `craft_audio::encode(... Wav, Float32)` and `craft_audio::decode(bytes, Some("wav"))`.
  - `octavius-audio-lab-core`: `craft_audio::AudioBuffer` type alias and processing buffers.
- `craft-media` / `craft-xml`:
  - No direct references outside `craft-audio`.
  - `craft-media` is pulled by `craft-audio` features (`isobmff`, `matroska`, `ogg`, `bitstream`).
  - `craft-xml` is used by `craft-audio/src/read/wav.rs` for BWF metadata parsing.
- `soundcraft-dsp`: Audio Lab only.
- `rnnoise`: Audio Lab only.
- `curves-wasm`: **used** — `apps/editor-ui/scripts/build-easing-wasm.mjs` builds it into `easing.wasm.generated.ts`, which the editor imports.
- `connector`: **used** — `interchange/adapter.ts` dynamically imports `@octavius/connector`.
- `bootstrap`: **unused** — excluded from the export workspace, no product reference; its own launcher passes `--token` that the CLI does not accept.
- `ner-capabilities`: **unused** — 72-line stub, direct shell dependency, zero `ner_capabilities::` references; its probe functions return empty vectors.
- `audio_sink.rs` legacy sink: **dead feature** — `legacy-audio-sink` is never enabled.
- `audio-extractor.ts`: **dead** — no caller; only user of `@ffmpeg/ffmpeg` and `@ffmpeg/util`.
- Empty stub directories: `octavius-audio-session`, `octavius-audio-transit`, `octavius-compat`, `octavius-plugins` contain zero files and are not workspace members.
- Empty app dir: `apps/native-gpui` contains no files.

### 11.3 Decision

- **REMOVE candidates (after approval):**
  - `trimora-bootstrap`,
  - `ner-capabilities`,
  - dead legacy audio sink,
  - dead browser audio extractor,
  - empty stub directories.
- **DEFER / CONSOLIDATE:**
  - `craft-audio` → WAV-only writer/reader or `ner-audio`; then `craft-media`/`craft-xml` can go.
  - `soundcraft-dsp` only if Audio Lab is retired.
- **KEEP:** `rnnoise`, cpal fork, `curves-wasm`, `connector`, Transit attribution.
- **Do not use line count as proof of removability.** `craft-audio` is 56k lines but the product uses only WAV encode/decode; the rest is compiled dead weight, not necessarily an easy deletion because of feature coupling.

---

## 12. Complete dependency inventory

### 12.1 Rust workspaces — direct dependency families

| Area | Direct dependencies (locked versions) | Notes |
|---|---|---|
| Engine workspace | `serde 1.0.229`, `serde_json`, `uuid`, `thiserror`, `anyhow`, `parking_lot` | Shared workspace deps |
| Core/format/VCS | `flate2 1.0`, `windows-sys 0.52` (Win32 file/thread), `sha2 0.10`, `hex`, `bitflags 2.4`, `tempfile 3` (dev) | Persistence/VCS |
| Media/probe | `sha2 0.10`, `ner-decoder` path dep | ffprobe via canonical resolver |
| Captions | `regex 1`, `rustfft 6`, `num-complex 0.4`, `hound 3`, `sha2 0.10`, `tracing 0.1`, optional `reqwest 0.12` (`blocking`,`rustls-tls`), optional `whisper-rs 0.14.4` | Offline ASR; optional network only for one-time model download |
| Audio Lab | `rustfft 6`, `rnnoise`, `serde_json`, `soundcraft-dsp`, `craft-audio` (`decode`,`encode`,`peaks`,`serde`) | Voice cleanup |
| Craft audio | `craft-media`, optional `craft-xml`, `thiserror 2`, optional `serde`, optional `log 0.4`, optional `rayon 1`, optional `symphonia 0.6.1` | All codecs enabled by feature unification |
| Craft media | optional `thiserror 2`, `serde`, optional `chrono 0.4.45` (mxf only) | Demux/mux; mxf feature not enabled |
| Craft XML | `quick-xml 0.41`, `thiserror 2`, `serde` | Bounded XML |
| RNNoise | `cc 1` build | Official Xiph C sources |
| SoundCraft DSP | `serde`, `log 0.4`, `rustfft 6`; dev `proptest 1` | Audio Lab DSP |
| Playback | `serde`, `serde_json`, `anyhow`, `octavius-core`, `octavius-media`, `thiserror`, `parking_lot`, `ner-protocol`, `ner-snapshot`, `ner-evaluation`, `ner-renderer`, `ner-mask-intel`, `ner-decoder`, `ner-encoder`, `ner-muxer`, `ner-audio`, optional `cpal 0.16.0` | `audio-device` feature enabled by shell |
| Preview cache | `serde`, `serde_json`, `thiserror`, `parking_lot`, `octavius-core`, `octavius-media`, `ner-snapshot`, `ner-protocol`, `ner-evaluation`, `ner-decoder` | Dev: `octavius-playback` |
| Export workspace | `tokio 1.53.1`, `tokio-tungstenite 0.24`, `serde`, `uuid`, `tracing`, `clap 4`, `anyhow`, `thiserror`, `image 0.25.10` | Shared |
| Decode | `gstreamer 0.25.4`, `gstreamer-app 0.25.2`, `gstreamer-video 0.25.4`, `symphonia 0.5.5`, `image`, `tokio`, `async-trait`, `bytes`, `sha2` | Preview GStreamer + audio |
| Render/eval | `wgpu 0.19.4`, `ab_glyph 0.2.32`, `rustybuzz 0.20.1`, `ttf-parser 0.25.1`, `skia-safe 0.159` (optional/default), `rayon 1.12`, `reqwest 0.12` | GPU, text, font download |
| Encode/mux | `mp4 0.14`, `image`, `tempfile`, `bytes`, `tokio-util` | FFmpeg command builder + MP4 mux |
| Audio | `symphonia 0.5.5`, `rubato 0.14.1`, `ner-curves` | Mixer/analysis |
| Mask | `ort 2.0.0-rc.2`, `ort-sys 2.0.0-rc.2`, `libloading 0.8`, `sha2`, `hex` | `ort-sys` direct dep appears unused |
| Runtime | `axum 0.7`, `multer 3.1`, `zip 0.6`, `once_cell 1`, `tokio-tungstenite`, `toml 0.8`, `url 2`, `reqwest` | Export pipeline + legacy shim |
| Shell | `tauri 2.11.5`, `tauri-plugin-dialog 2`, `tauri-plugin-fs 2`, `reqwest 0.12`, `futures-util`, `tokio` (`time`,`fs`,`io-util`), `keyring 3` (`windows-native`), `zeroize`, `rfd 0.14`, `bytemuck 1`, `sysinfo 0.40`, `png 0.17`, `base64 0.21`, `sha2 0.11`, `tungstenite 0.24`, `webview2-com 0.38.2`, `windows 0.61.3` | Desktop host |
| Tools | `typography-bench`, `txt030-native-probe`, `txt031-export-probe` | Dev-only; not product |

### 12.2 Key lock facts

- `symphonia` exists in **two major versions**: `0.5.5` (`ner-audio`) and `0.6.1` (only via `craft-audio`).
- `wgpu 0.19.4` is used by `ner-gpu`, `ner-capabilities`, and the shell.
- `skia-safe 0.159.0` is compiled because `ner-evaluation` defaults to `skia-paint` and every consumer uses default features.
- `ort 2.0.0-rc.2` and `ort-sys 2.0.0-rc.2` are newly added by uncommitted mask work.
- `gstreamer 0.25.4` is a direct dependency of `ner-decoder` and therefore of every path that uses the decoder, including export.
- `cpal` is patched to the vendored `rust/vendor/cpal` in both engine and shell.

### 12.3 Frontend dependencies

**Used directly (import scan over `src`, `tests`, `connector`):**

- Next `16.2.9`, React `19.2.7`, React DOM `19.2.7`.
- `@ai-sdk/react`, `@ai-sdk/provider` (dev), `ai`.
- Radix packages: accordion, avatar, checkbox, dialog, dropdown-menu, label, popover, scroll-area, select, separator, slider, slot, switch, tabs, toggle, toggle-group, tooltip.
- Fontsource families (31 packages).
- `@interactify/toolkit`, `@mediapipe/tasks-vision 0.10.18`, `@tanstack/react-query`, `@vercel/analytics`.
- `class-variance-authority`, `clsx`, `framer-motion`, `gsap`, `jszip`, `lodash`, `lucide-react`, `nanoid`, `next-themes`, `react-draggable`, `react-dropzone`, `react-markdown`, `react-resizable-panels`, `remark-gfm`, `shiki`, `sonner`, `tailwind-merge`, `tinycolor2`, `vaul`, `zod`, `zustand`.
- `@remotion/media-utils` and `remotion` (only `Easing`), `@octavius/connector`.
- `@ffmpeg/ffmpeg`/`@ffmpeg/util` — only by the dead `audio-extractor.ts`.

**Declared but not imported anywhere in product source/tests/scripts/connector:**

`@ai-sdk/openai-compatible`, `@google/genai`, `@hookform/resolvers`, `@radix-ui/react-collapsible`, `@radix-ui/react-progress`, `@radix-ui/react-toast`, `@remotion/cli`, `@remotion/lottie`, `@remotion/paths`, `@remotion/renderer`, `@remotion/shapes`, `@remotion/three`, `@remotion/transitions`, `@stripe/stripe-js`, `@tanstack/react-query-devtools`, `axios`, `cheerio`, `comlink`, `culori`, `dotenv`, `form-data`, `html-to-image` (comment only), `idb-keyval`, `kysely`, `lottie-web`, `mediainfo.js`, `motion`, `pg`, `react-syntax-highlighter`, `remeda`, `socket.io-client`, `swr` (comments only), `twgl.js`.

**Caveat:** package removal must account for peer dependencies and Next.js optional resolution; a clean install/build is required before deletion.

### 12.4 Lockfile package counts

| Workspace | Packages in `Cargo.lock` |
|---|---:|
| `rust/engine` | 552 |
| `rust/export` | 524 |
| `apps/desktop/src-tauri` | 901 |

The shell lock is the true production dependency graph, because it depends on both engine and export crates.

---

## 13. Runtime and packaging evidence

### 13.1 What starts / loads

| Component | Runtime status | Evidence |
|---|---|---|
| GStreamer | Loaded at startup; plugins configured from bundled runtime; required elements verified | `app.rs:472-501`, `gstreamer_runtime.rs:151-181`, release logs |
| FFmpeg/ffprobe | Child processes on demand; pinned hash validated | `decoder/src/ffmpeg.rs:46`, resolver, TEPA logs |
| wgpu | Vulkan adapter initialized (`NVIDIA GeForce GTX 1650`); GPU frames counted | release logs; TEPA `backend.gpu_frames=120` |
| Skia | Statically linked; production text path | `evaluation/Cargo.toml`, `pipeline.rs` |
| cpal/WASAPI | Compiled via `audio-device`; device opened lazily by `AudioSession` | `octavius-playback` features, `audio_session.rs` |
| ONNX Runtime | Dynamic load if a DLL is found; no model in repo | `ort_probe.rs`; no `checkpoints/`; System32 DLL present on this host |
| whisper.cpp | Linked via `whisper-rs`; model download separate | `octavius-captions` features |
| Chromium browser host | Bundled 465 MB `browser-runtime` | `tauri.conf.json:44-46` |

### 13.2 Packaged resources

| Resource | Size | Files |
|---|---:|---:|
| `gstreamer-runtime` | **1,142,170,761 bytes** (~1.14 GB) | **779** |
| `browser-runtime` | **464,734,367 bytes** (~465 MB) | **307** |
| `ffmpeg-9.0.2-essentials_build` (desktop) | **210,652,322 bytes** | 3 |
| `ffmpeg-9.0.2-essentials_build` (decoder crate) | **210,652,322 bytes** | 3 |
| Installer `packaging/output.msi` | **955,085,452 bytes** | 1 |

The FFmpeg trees are byte-size-identical duplicates. GStreamer is shipped wholesale even though the code explicitly requires only seven elements and lets `decodebin` autoplug codecs dynamically. That is a **packaging bloat** finding, not proof that individual plugins are unused.

### 13.3 Licence facts

- The shipped FFmpeg build is **GPLv3**:
  - `LICENSE.txt`: “FFmpeg 9.0.2 essentials_build — GPLv3 License Notice”.
  - TEPA log build configuration: `--enable-gpl --enable-version3 --enable-static`.
- GStreamer core is LGPL-2.1+, but the bundled plugin set includes GPL-capable plugins (`gstx264.dll`, `gstx265.dll`, etc.). The plugin set has **not** been licence-audited.
- This is an unresolved distribution/compliance gate, independent of performance.

### 13.4 Performance evidence (existing, not re-run)

| Evidence | Workload | Result | Caveats |
|---|---|---|---|
| TEPA-A Part C, 2026-12-17 | 1280×720, 120 frames, 1 run | `pipeline_total=5,685.5 ms`; `render_eval=3,280.2`; `media_fetch_only=1,041.2`; `readback=515.4`; GPU frames 120/120; peak WS 248.4 MB | Free RAM 1.28 GB; single run |
| EO07 sequential fetch | 1280×720, 120 frames, 3 runs | `media_fetch_only` mean 548.1 ms (−47.4%); `pipeline_total` mean 5,686.3 ms (flat) | Host free RAM differed; not a controlled A/B |
| EO10 audio node skip | 1280×720, 120 frames, 3 paired runs | `pipeline_total` mean −24.7%; `raster.other_nodes` −82.1%; outputs byte-identical | Host RAM confound; report itself qualifies the result |
| AB 4K preview, 2026-11-19 | 960 edge, 20 frames × 5 runs | 100/100 delivered, 0 coalesced; p50 render 7.395 ms but mean 326.9 ms; decode p50 0.737 ms, p95 1.917 s | Older build; small sample; WebView2 paint not measured |

No current controlled benchmark exists for:

- GStreamer preview vs FFmpeg export on identical media,
- 4K original vs proxy (proxy does not exist),
- CPU vs GPU compositor parity/performance,
- text production-backend parity,
- colour ΔE/PSNR,
- AI mask IoU/flicker.

### 13.5 Test and CI ownership

`.github/workflows/` contains only:

- `bridge-wiring-gate.yml` — bridge allow-list + historical instruction guard.
- `canonical-parity.yml` — canonical text/transition parity + 500 ms perf budget.
- `engine-workspace-gate.yml` — static vendored-deps gate + lock resolution + editor typecheck.

Not gated:

- full editor suite (historical 29 pre-existing failures),
- full engine/playback suite (cannot run single-process on 8 GB; must be partitioned),
- shell suite,
- GStreamer integration tests (`OCTAVIUS_GSTREAMER_TEST=1` opt-in),
- live SAM2 tests (skip without checkpoints),
- Skia production-backend text suite (`NER_TEXT_BACKEND=skia`),
- WebView2 E2E (KI-02).

### 13.6 Skia feature-unification fact

`rust/export/crates/evaluation/Cargo.toml`:

```toml
[features]
default = ["skia-paint"]
skia-paint = ["dep:skia-safe"]
```

Every consumer uses default features, so `skia-safe` is compiled into the engine, export, shell, and dev probes. Cargo features are additive; a single consumer cannot disable Skia for the graph. This is a build-weight and feature-unification issue, not a correctness defect.

---

## 14. Exact file-level removal manifest

Nothing was deleted. All items require human approval and the listed verification.

### A. Safe unused dependencies (frontend)

| Candidate | Why removable | Current references | Risk |
|---|---|---|---|
| `@ai-sdk/openai-compatible` | No import in src/tests/scripts/connector | 0 | Low; AI SDK uses `ai` + `@ai-sdk/react` |
| `@google/genai` | No import | 0 | Low |
| `@hookform/resolvers` | No import | 0 | Low |
| `@radix-ui/react-collapsible`, `react-progress`, `react-toast` | No import | 0 | Low |
| `@remotion/cli`, `@remotion/lottie`, `@remotion/paths`, `@remotion/renderer`, `@remotion/shapes`, `@remotion/three`, `@remotion/transitions` | No import | 0 | Low–medium; `remotion` may peer-resolve some |
| `@stripe/stripe-js` | No import | 0 | Low |
| `@tanstack/react-query-devtools` | No import | 0 | Low |
| `axios`, `cheerio`, `comlink`, `culori`, `dotenv`, `form-data`, `idb-keyval`, `kysely`, `lottie-web`, `mediainfo.js`, `pg`, `remeda`, `socket.io-client`, `twgl.js`, `motion` | No import | 0 | Low–medium; verify build/peers |
| `react-syntax-highlighter`, `@types/react-syntax-highlighter` | No import (shiki used) | 0 | Low |
| `swr` | Comments only; no import | 0 | Low |
| `html-to-image` | Comment only; no import | 0 | Low |
| `@types/pg` | No `pg` usage | 0 | Low |

**Also:** `package.json` scripts `migrate:up`/`migrate:down`/`cleanup-db` point to `scripts/migrate.ts` and `scripts/cleanup-db.ts`, which **do not exist**. This is a broken script/dependency pairing.

### B. Dead source modules

| Path | Why | References | Replacement | Risk |
|---|---|---|---|---|
| `apps/editor-ui/src/features/editor/utils/audio-extractor.ts` | No caller; only user of `@ffmpeg/ffmpeg`/`@ffmpeg/util` | 0 callers | Native FFmpeg audio path + WebAudio fallback already exist | Low |
| `apps/editor-ui/public/ffmpeg/` (32,232,419 bytes) | Only consumed by dead audio-extractor | 0 other consumers | None needed | Low |
| `rust/engine/crates/octavius-playback/src/audio_sink.rs` `cpal_impl` / `CpalSink` | `legacy-audio-sink` feature never enabled; `PreviewAudioSink` is `NullSink` in production | Feature definition only | `AudioSession` | Low–medium; check tests |
| `rust/export/crates/bootstrap/` (`trimora-bootstrap`) | Excluded from export workspace; no product reference; launcher/CLI contract mismatch | Docs/tests only | None | Low |
| `rust/export/crates/capabilities/` (`ner-capabilities`) | 72-line stub; zero production references; `detect()` returns empty decoders/encoders | Shell direct dep, no use | `ner-gpu` device + `ner-muxer` capability probing | Low–medium; verify `cargo check` |
| Empty dirs `rust/engine/crates/{octavius-audio-session,octavius-audio-transit,octavius-compat,octavius-plugins}`, `apps/native-gpui` | Zero files | Not workspace members | None | None |

### C. Superseded implementations

| Path | Status | Action |
|---|---|---|
| `mask-intel/src/ort_sys.rs` raw FFI | Already replaced by typed `ort` in working tree | **Do not revert**; keep typed version |
| `decoder/src/video_provider.rs` per-frame primary role | Superseded by `StreamingVideoProvider` for export; retained as oracle/fallback | **Do not delete**; narrow its documented role |
| `audio_sink.rs` render-once sink | Superseded by `AudioSession` | Remove dead feature |
| `text_renderer/word_run.rs` legacy painter | Superseded in production, but still implements missing features | **Defer** until parity |

### D. Duplicate implementations

| Duplication | A | B | Canonical | Action |
|---|---|---|---|---|
| Global grade | `renderer/src/grading.rs` u8 | `gpu/src/shaders/grading.rs` WGSL | One linear grade | DEFER EO12 |
| Effects | CPU `renderer/src/timeline/effects.rs` (128) | GPU `gpu/src/executor/effects` (106) | GPU + CPU-only routing | DEFER EO10/EO13-FX |
| Transitions | CPU (121) | GPU (48) | GPU + CPU fallback | DEFER EO10/EO13-FX |
| Text paint | Skia | legacy ab_glyph | Skia | DEFER EO11 |
| State reduction | Rust `octavius-core` | TS `engine-core/reducer.ts` | Rust | DEFER EO15 |
| Transition metadata | `octavius-core/transitions_registry.rs` | `evaluation/types/{animation,transitions}.rs`, preflight, TS catalogs | One manifest + codegen | DEFER EO13-FX |
| Waveforms | native peaks | native bytes + browser decode | native peaks | DEFER EO09/EO14 |

### E. Unused native DLLs/plugins

| Candidate | Evidence | Action |
|---|---|---|
| Second FFmpeg tree at `rust/export/crates/decoder/ffmpeg-9.0.2-essentials_build/` | Identical to desktop tree; only dev/harness use | CONSOLIDATE packaging |
| GStreamer plugin subsets | 779 files bundled; explicit required elements are 7; codec plugins resolved by `decodebin` | Prune after plugin-dependency audit |
| ONNX Runtime | Not bundled; host System32 copy is not a product guarantee | Bundle or document external requirement |
| `browser-runtime` | 465 MB; required only if browser host is a shipped feature | Product decision, not media architecture |

### F. Unused build features

| Feature | Where | Status |
|---|---|---|
| `legacy-audio-sink` | `octavius-playback/Cargo.toml` | Never enabled; dead |
| `audio-device` | shell enables | Active |
| `vcs-test` | shell test-only | Active in tests |
| `skia-paint` | `ner-evaluation` default | Always on; cannot be disabled per consumer |
| `craft-audio` `decode`/`encode`/`peaks`/`serde` | Audio Lab | Enables all codecs |
| `craft-media` `mxf`/`avi`/`bink`/`mpegts`/`vmd` | Not pulled by current features | Compiled-out or unused |

### G. Legacy tests and fixtures

| Item | Note |
|---|---|
| GStreamer tests | Opt-in `OCTAVIUS_GSTREAMER_TEST=1`; not in CI |
| SAM2 live tests | Skip when checkpoints absent |
| Skia parity tests | Not run by default under `cfg(test)` |
| 29 editor failures / 8 playback failures | Historical; not re-run here |
| Deleted `color-tool-cards-f05.test.ts` | Preserve the deletion; part of uncommitted work |
| TEPA evidence under `docs/.../execution-03/` | Owned by active work; do not touch |
| Historical logs in `rust/export/test_out.txt`, `tests2.txt` | Tracked test logs; repo hygiene candidate, not source |

### H. Vendored code

| Component | Current use | Decision |
|---|---|---|
| `craft-audio` | WAV encode/decode + `AudioBuffer` | CONSOLIDATE/DEFER |
| `craft-media` | only via craft-audio | DEFER |
| `craft-xml` | only via craft-audio WAV BWF | DEFER |
| `soundcraft-dsp` | Audio Lab only | KEEP unless Audio Lab retired |
| `rnnoise` | Audio Lab NR | KEEP |
| cpal fork | device output | KEEP |
| Transit attribution files | attribution test | KEEP (AD-01) |

---

## 15. Roadmap reconciliation

The engineering-control package is **stale relative to the working tree**. It says EO04–EO18 are “NOT DEFINED”, but the repository contains committed/uncommitted work labelled EO07, EO10, EO13-Mask, EO14-A, EO16, and EO18.

| Phase | Control-doc state | Repository evidence | Architectural decision impact |
|---|---|---|---|
| EO01 | ACCEPTED/CLOSED | Transit removed; cpal retained; 15 engine members | Binding; do not reopen |
| EO02 | COMPLETE (AUDIT) | Craft audit; attribution still missing | D-01/D-04/D-05/D-07/D-08/D-10 proposed only |
| EO03-TEPA-A | ACTIVE | Baseline report, EO07/EO10 evidence | Must not interrupt; close by owner |
| EO03-CRAFT | PAUSED | Baseline captured; manifest narrowing blocked by source `cfg` | Resume only after TEPA gate |
| EO07 | NOT DEFINED in control docs | Commit `5cb254ca1` sequential fetch; qualification report | Performance optimization implemented; no phase acceptance |
| EO08 | NOT DEFINED | Still 8-bit RGBA; no ColorInfo | Frame contract change not started |
| EO09 | NOT DEFINED | No proxy generation; preview cache exists | Proxy capability missing |
| EO10 | NOT DEFINED in control docs | Commit `015fdf8b0` audio-node skip; report | Performance optimization implemented; no phase acceptance |
| EO11 | NOT DEFINED | Skia default; legacy remains; uncommitted shaping/cache fixes | Consolidation not closed |
| EO12 | NOT DEFINED | `ner-color` exists; u8 primary grade | Colour replacement not started |
| EO13-Mask | Referenced in `NEW_FINDINGS`; no phase doc | Typed `ort` uncommitted; no checkpoints | Implemented runtime integration; quality unqualified |
| EO13-FX | No phase doc | Effect/transition registries and parity tests exist | Registry consolidation not started |
| EO14 | NOT DEFINED | Master limiter uncommitted in both paths | KI-18 implementation exists; docs stale |
| EO15 | NOT DEFINED | Rust authority + TS optimistic reducer | Authority consolidated; reducer consolidation not started |
| EO16 | KI-19 complete | KI-19 fix uncommitted; phase doc updated | Data-integrity fix complete; live E2E blocked (KI-02) |
| EO17 | NOT DEFINED | TEPA/EO07/EO10 measurements exist; no acceptance criteria | Performance criteria still undefined |
| EO18 | NOT DEFINED | EO18-A/B fixes committed; provenance report | Reliability acceptance criteria still undefined |

**Rules preserved:** no new phase IDs, no reordering, no claim that a phase is complete because code or evidence exists.

---

## 16. Contradiction and stale-evidence register

| Older claim | Current repository evidence | Reliable conclusion |
|---|---|---|
| “Export uses FFmpeg per requested frame” (`OCTAVIUS_TECHNOLOGY_EVALUATION.md`, older audit) | `AssetStore::open_provider` selects `StreamingVideoProvider`; per-frame `VideoProvider` is oracle/fallback | Older claim is **stale**; current export is persistent streaming |
| “`curves-wasm` is unused” (`04_DELETION_LIST.md` D-08) | `build-easing-wasm.mjs` builds it into `easing.wasm.generated.ts`, imported widely | Claim is **wrong**; keep |
| “Connector is unwired” (`04_DELETION_LIST.md` D-10) | `interchange/adapter.ts` dynamically imports `@octavius/connector` | Claim is **stale**; connector is wired |
| “Custom `ort_sys.rs` FFI” (D-17, quality audit) | Uncommitted code uses typed `ort` 2.0.0-rc.2 | Claim is **stale** for the working tree |
| “Two Rust workspaces: engine 19 crates, export 20” (quality audit) | Engine has 15 members after EO01; export has 22 incl. tests | Counts are **stale** |
| “craft-audio 60,183 lines; craft-media 35,444; craft-xml 3,116” | Current: 56,560 / 33,408 / 2,914 | Historical counts; not current |
| “octavius-vcs 27,934 lines” | Current: 44,586 lines / 226 files | Historical |
| “No tracked modifications” (`CURRENT_PROJECT_STATE.md`) | 43 modified, 1 deleted, 20 untracked | Snapshot is **stale** |
| Branch `rename/catalogue-rebrand`, HEAD `6e531fa13` | Actual `production-readiness`, `06ff08093` | Snapshot is **stale** |
| “No master limiter” (KI-18) | `master_limiter.rs` integrated in offline, streaming, live paths (uncommitted) | KI-18 is **stale** relative to working tree |
| “EO04–EO18 no repository-defined scope” | EO07/EO10/EO13/EO14/EO16/EO18 work exists in code/commits, but most phase docs are absent | Control docs are **incomplete**, not proof that work does not exist |
| “Two audio engines / two DSP stacks are duplicates” | `AudioSession` and `AudioMixer` share `ner-audio` prepare/rack; `soundcraft-dsp` is Audio Lab only | “Duplicate” is **overstated**; they are two hosts plus a separate feature DSP |
| “GStreamer might be unnecessary” | Preview is GStreamer-exclusive and fail-closed | **False**; GStreamer is required for preview |
| “Skia is probably redundant” | Skia is production default | **False**; Skia is canonical |
| “The GPU path is better” | GPU is preferred; CPU is fallback and covers 22 effects/85 transitions | **Unproven as a blanket claim**; no controlled parity/perf matrix |
| “FFmpeg is faster” | No cross-backend controlled trial | **Unsupported**; EO07 measured sequential fetch, not GStreamer vs FFmpeg |

---

## 17. Unresolved decisions and exact missing evidence

1. **GStreamer vs FFmpeg export A/B** — need identical media, identical frame requests, pixel parity tolerance, restart counts, P50/P95/max, process count, memory. No such run exists.
2. **4K preview/proxy policy** — no proxy subsystem; no measured original-vs-proxy result. Need implementation + benchmark at 1080p/720p proxies on the 8 GB target.
3. **Skia production parity** — need golden-image tests under `NER_TEXT_BACKEND=skia` for spacing, faux bold/italic, skew, per-word blur, container animation. Not present.
4. **Colour contract** — need `ColorInfo` propagation, FP16 GPU targets, linear CPU frame, 10-bit/HDR source tests. Not present.
5. **Audio device E2E** — no real WASAPI E2E; no independent null test or true-peak verification of the uncommitted limiter.
6. **State E2E** — live WebView2 UI tests blocked by KI-02; no full Rust/TS parity suite in CI.
7. **AI quality** — no checkpoints, no ORT DLL bundled, no labelled IoU/flicker/DirectML-vs-CPU results.
8. **VCS product decision** — library mature, shell disabled; no decision to enable, replace with git, or remove.
9. **FFmpeg licence compliance** — GPLv3 build; no legal/distribution decision recorded.
10. **GStreamer plugin licence audit** — plugin set includes GPL-capable elements; no audit.
11. **Actual runtime DLL/plugin load trace** — not instrumented; source imports are not proof.
12. **Feature unification proof** — no `cargo tree -e features` capture for the actual release build; Skia/craft-audio feature set is inferred from manifests.
13. **Full test baseline on current HEAD** — 29 editor / 8 playback failures are historical, not re-run here.
14. **Which presentation path is used in production** — native surface is default; webview blit remains; no per-session log proving the fallback rate.

---

## 18. The next action already prescribed by the roadmap

1. **Do not start a new architecture phase.** EO03-TEPA-A is the active gate; its owner must close it with the existing evidence package.
2. **Then EO03-CRAFT** may resume only after the TEPA/EO03B decision gate; the manifest-narrowing limitation (source `cfg` gates the whole read module) is already documented.
3. **No removal is authorised** by this dossier. Every REMOVE/CONSOLIDATE item needs human approval, a targeted test/parity plan, and the relevant EO gate.
4. **Coordinator action required:** reconcile `CURRENT_PROJECT_STATE.md`, `MASTER_EXECUTION_ROADMAP.md`, and `KNOWN_ISSUES_AND_BLOCKERS.md` with the actual tree (branch/HEAD, uncommitted EO13/EO14/EO16 work, KI-18 limiter status). This investigation did not edit them.
5. **The evidence already supports these safe next investigations** (read-only, no new framework):
   - GStreamer vs FFmpeg export A/B on identical media;
   - Skia production-backend golden parity;
   - proxy capability design and measurement;
   - FFmpeg/GStreamer licence and packaging audit;
   - unused dependency removal proof (`cargo check`/build after removal).

---

## Appendix A — Evidence commands and file references

Read-only commands used (all executed from `D:\Octavius_Studio_Native`):

```powershell
git branch --show-current
git rev-parse HEAD
git status --porcelain=v1
git log --oneline -40
git count-objects -vH
git ls-files
```

Representative source searches:

```powershell
rg-like searches performed through the repository grep tool for:
  gstreamer|GStreamer|GST_
  StreamingVideoProvider|open_provider|GStreamerProvider
  skia|Skia|NER_TEXT_BACKEND
  craft_media|craft_xml|craft_audio|soundcraft_dsp|rnnoise
  MasterTruePeakLimiter|master_limiter
  AudioSession|AudioMixer|AudioEffectRack
  ner_color|ColorInfo|Rgba8UnormSrgb|Rgba16Float
  proxy|Proxy|transcode
  ort|onnxruntime|DirectML|sam2|cutie
  curves_wasm|ner_capabilities|trimora-bootstrap
```

File/line references cited in this report:

- `apps/desktop/src-tauri/src/media_providers/slots.rs:125-157`
- `apps/desktop/src-tauri/src/app.rs:472-501`
- `apps/desktop/src-tauri/src/gstreamer_runtime.rs:151-181`
- `apps/desktop/src-tauri/src/state/core.rs:43-46`
- `apps/desktop/src-tauri/tauri.conf.json:43-47`
- `rust/export/crates/decoder/src/asset_store.rs:266-291`
- `rust/export/crates/decoder/src/streaming/process.rs`
- `rust/export/crates/decoder/src/gstreamer_provider.rs:83-102`
- `rust/export/crates/decoder/src/decoder_policy.rs`
- `rust/export/crates/decoder/src/video_provider.rs`
- `rust/export/crates/renderer/src/pipeline.rs:360-466`
- `rust/export/crates/renderer/src/types.rs:5-18`
- `rust/export/crates/renderer/src/grading.rs:28-35`
- `rust/export/crates/gpu/src/executor/passes.rs:69,74,317,433`
- `rust/export/crates/gpu/src/executor/effects/coverage.rs`
- `rust/export/crates/protocol/src/effect_backends.rs:9-105`
- `rust/export/crates/evaluation/src/types/animation.rs:48-97`
- `rust/export/crates/evaluation/src/types/transitions.rs:496-618,636+`
- `rust/export/crates/evaluation/src/text_renderer/pipeline.rs:102-127`
- `rust/export/crates/evaluation/Cargo.toml:9-10`
- `rust/export/crates/audio/src/lib.rs:1739-1744`
- `rust/export/crates/audio/src/master_limiter.rs`
- `rust/engine/crates/octavius-playback/src/audio_session.rs:1-70`
- `rust/engine/crates/octavius-playback/src/audio_sink.rs:28-95`
- `rust/engine/crates/octavius-app/src/preview_default.rs:71-106`
- `rust/engine/crates/octavius-app/src/dispatch.rs`
- `rust/engine/crates/octavius-media/src/media_probe.rs`
- `rust/engine/crates/octavius-media/src/media_thumb.rs`
- `rust/export/crates/mask-intel/src/ort_sys.rs`
- `rust/export/crates/mask-intel/src/manifest.rs:53-128`
- `rust/export/crates/mask-intel/src/inference.rs:60-69`
- `rust/engine/crates/octavius-preview-cache/src/codec.rs:44-56`
- `rust/engine/crates/craft-audio/Cargo.toml`
- `rust/engine/crates/octavius-audio-lab-core/Cargo.toml:13`
- `apps/desktop/src-tauri/src/commands/audio_lab.rs:131-145`
- `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:32-41`
- `apps/editor-ui/src/features/editor/bridge/native-authority.ts:20-23`
- `apps/editor-ui/src/features/editor/timeline/audio-data-loader.ts`
- `apps/editor-ui/src/features/editor/utils/audio-extractor.ts`
- `apps/editor-ui/scripts/build-easing-wasm.mjs`
- `apps/editor-ui/src/features/editor/interchange/adapter.ts`

Existing reports/logs cited:

- `docs/architecture-replacement-audit/EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md`
- `docs/architecture-replacement-audit/execution-03/tepa-a/EO03_TEPA_A_BASELINE_REPORT.md`
- `docs/architecture-replacement-audit/execution-03/tepa-a/eo07-sequential-720p/EO07_SEQUENTIAL_QUALIFICATION_REPORT.md`
- `docs/architecture-replacement-audit/execution-03/tepa-a/eo10-audio-node-skip-720p/EO10_AUDIO_NODE_SKIP_QUALIFICATION_REPORT.md`
- `docs/architecture-replacement-audit/EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md`
- `docs/quality-audit/OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md`
- `docs/quality-audit/OCTAVIUS_TECHNOLOGY_EVALUATION.md`
- `docs/quality-audit/OCTAVIUS_MEDIA_QUALITY_BASELINE.md`
- `docs/NEW_FINDINGS.md`
- `docs/30_PREVIEW_PERFORMANCE/evidence/RELEASE_RES_4K_2026-11-19.log`
- `docs/30_PREVIEW_PERFORMANCE/evidence/RELEASE_CDP_4K_2026-11-19.log`
- `docs/30_PREVIEW_PERFORMANCE/evidence/AB4K_COLD_2026-11-19.out`

---

## Appendix B — Status vocabulary and limitations

Engineering evidence states used in this dossier:

- **Implemented** — source exists and is wired.
- **Unit-tested** — crate/module tests exist.
- **Contract-tested** — cross-boundary tests exist.
- **Integration-tested** — multiple subsystems exercised together.
- **E2E-tested** — real desktop interaction verified.
- **Independently audited** — separate reviewer/audit evidence.
- **Deferred** — decision known, blocked by a gate.
- **Not implemented** — no source.

Nothing in this dossier is marked E2E-tested or independently audited unless the cited report says so. Compilation is not completion; passing unit tests is not production integration.

**Final verdict:** the repository contains substantial, active native editing and rendering infrastructure, but it also contains genuine duplication, dead code, stale documentation, missing measurement, and a large native/packaging payload. The correct next step is not a new framework; it is to close the existing EO03-TEPA-A gate, reconcile the control documents, and then remove or consolidate only what evidence proves.