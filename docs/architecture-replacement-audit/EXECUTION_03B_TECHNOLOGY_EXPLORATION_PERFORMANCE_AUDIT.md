# EXECUTION 03B — TECHNOLOGY EXPLORATION & PERFORMANCE AUDIT

**Status:** READ-ONLY INVESTIGATION / REPORT ONLY  
**Branch:** `rename/catalogue-rebrand`  
**HEAD at report start:** `6e531fa136deb312d73296f83cf5c32b2a02ba07`  
**Commit state:** no commits made; all new files remain uncommitted.

## 0. Scope correction and sequencing

The user directive added a new immediate-priority investigation:

> "We should not assume that our current technology stack is already the best possible stack."  
> "We need to answer both [are we using the right technologies? and are we using those technologies in the right way?] before deciding whether to introduce another framework, replace an existing component, or optimise our implementation."  
> "After that, we can proceed with Craft optimisation and the other consolidation tasks using informed technology decisions."

To avoid two conflicting tasks both called EO03, this report uses:

- **EO03-TEPA** — this Technology Exploration & Performance Audit. It is the current gate.
- **EO03-CRAFT** — the previously authorised Craft dependency feature minimisation and attribution repair. It is **paused**, not cancelled. No Craft manifest, source, lockfile, or attribution file has been changed.

The already captured EO03-CRAFT baseline remains valid and is stored under:

`docs/architecture-replacement-audit/execution-03/baseline/`

It records repository state, input hashes, Cargo metadata, full trees, Craft feature trees, and reverse dependency trees for both the engine and the Tauri shell. [CMD]

Evidence labels used below:

- `[SRC]` — direct source read or repository search.
- `[CMD]` — command output captured in this repository.
- `[WEB]` — authoritative upstream source consulted for framework facts.
- `[USR]` — supplied by the user in the new directive; not independently re-measured here.
- `[UNV]` — not verified in this pass.
- `[REC]` — recommendation, not an accomplished change.

## 1. Executive verdict

1. **The existing stack must not be treated as fixed, but no replacement is authorised by evidence yet.** The correct next step is a measured qualification gate, not framework installation. `[REC]`

2. **Preview and export do have different video-decoding paths.** Preview is GStreamer-exclusive. Export uses a persistent FFmpeg-child `StreamingVideoProvider`. This is real and code-verified. `[SRC]`

3. **The "FFmpeg process per export frame" pattern is historical here, not the current production export path.** The per-frame-spawning `VideoProvider` is present, but production export provider creation selects `StreamingVideoProvider`; tests and validation helpers still use `VideoProvider`. `[SRC]`

4. **Export encoding is already streamed for non-sequence containers.** The frame loop writes each RGBA frame to a persistent `StreamHandle`; it does not spawn one encoder per frame. `[SRC]`

5. **The real performance question is now narrower:** measure decode restarts/seeks, raster sub-stages, readback, stream encoding, ffprobe validation, cache reuse, and intermediate I/O on identical media. `[REC]`

6. **Framework candidates should be qualified, not adopted by default.** GStreamer, persistent libav/FFmpeg, wgpu, Skia, OpenColorIO, OpenCV, ONNX Runtime, OpenTimelineIO, and native DSP libraries each have a plausible responsibility boundary, but each must pass capability, licence, integration, Windows/GPU/offline, and benchmark gates. `[REC]`

7. **EO03-CRAFT remains paused until this gate produces a decision.** No Craft optimisation is performed in this report. `[REC]`

## 2. Current technology ownership map — code verified

| Responsibility | Current owner | Evidence | Classification |
|---|---|---|---|
| Preview video decode | `GStreamerVideoProvider` | `apps/desktop/src-tauri/src/media_providers/slots.rs:128-137` opens GStreamer and explicitly says FFmpeg is not a fallback in this path; `rust/export/crates/decoder/src/gstreamer_provider.rs:1-15,69-101` defines the pipeline and fail-closed plugin check. | RETAIN /qualify |
| Preview clock and scheduling | Octavius native playback clock | `apps/desktop/src-tauri/src/playback_clock.rs`; `rust/export/crates/decoder/src/gstreamer_provider.rs:1-15` states GStreamer owns demux/decode/RGBA conversion/scaling, while Octavius owns the clock. | RETAIN |
| Export video decode | `StreamingVideoProvider` backed by a persistent ffmpeg child | `rust/export/crates/decoder/src/asset_store.rs:268-290` explicitly selects `StreamingVideoProvider`; `rust/export/crates/decoder/src/streaming/process.rs:101-115` documents one decode policy and persistent child reuse. | RETAIN /measure |
| Legacy/test frame decode | `VideoProvider`, spawns ffmpeg per frame | `rust/export/crates/decoder/src/video_provider.rs:483-565` builds a fresh `StdCommand::new(&ffmpeg)` per attempt; call sites found in export tests and validation helpers, not in `AssetStore::open_provider`. | RETAIN for parity tests, not production |
| Export frame evaluation | `EvaluationEngine` | `rust/export/crates/runtime/src/pipeline.rs:766-786` | RETAIN /measure |
| Export rendering | `RenderPipeline` GPU/CPU backends | `rust/export/crates/runtime/src/pipeline.rs:799-827` | RETAIN /measure |
| Export encoding/muxing | FFmpeg through `ner_muxer` `StreamHandle` or buffered `VideoEncoder` + `Mp4Muxer` | `rust/export/crates/runtime/src/pipeline.rs:727-743,828-905`; FFmpeg command sites in `rust/export/crates/muxer/src/lib.rs:518,599,632,709,814,1041,1099` | RETAIN /measure |
| Export validation | `ffprobe` | `rust/export/crates/runtime/src/pipeline.rs:927-949`; `rust/export/crates/runtime/src/validate.rs:165` | RETAIN /measure |
| Media probing on import | `ffprobe` | `rust/engine/crates/octavius-media/src/media_probe.rs:76-92` | RETAIN /measure |
| Stills and thumbnails | FFmpeg image extraction | `rust/export/crates/decoder/src/image_provider.rs:89-103`; `rust/engine/crates/octavius-media/src/media_thumb.rs:28-42` | RETAIN /investigate |
| Audio extraction for captions | FFmpeg CLI | `apps/desktop/src-tauri/src/commands/captions.rs:245-260` | RETAIN /measure |
| Audio extraction for clipping | FFmpeg CLI | `apps/desktop/src-tauri/src/commands/clipping_worker.rs:44-57` | RETAIN /measure |
| Audio staging on native import | FFmpeg CLI | `apps/desktop/src-tauri/src/commands/media.rs:1214-1223` | RETAIN /measure |
| Preview cache | FFmpeg encoder/decoder + ffprobe | `rust/engine/crates/octavius-preview-cache/src/encoder.rs:40-52,155-164`; `reader.rs:182-194`; `codec.rs:226-240` | RETAIN /measure cache reuse |
| Offline bake | Renderer + `VideoEncoder` + `Mp4Muxer`; fallback FFmpeg lavfi placeholder only on real-render failure | `rust/export/crates/runtime/src/bake_job.rs:16-21,103-140,208-232` | Measure real path, not fallback |
| Mask intelligence | Existing ONNX Runtime-related modules | `rust/export/crates/mask-intel/src/{ort_sys.rs,ort_probe.rs,backend.rs,inference.rs,sam2_engine.rs}` | RETAIN /investigate consolidation |
| Captions | Whisper backend in `octavius-captions` | `rust/engine/crates/octavius-captions/src/inference/whisper.rs`; `src/alignment/engine.rs` | RETAIN /investigate |
| Colour | `ner-color`, a direct FilmCraft port | `rust/export/crates/color/ADOPTION.md`; prior EO02 finding | RETAIN /investigate OCIO |
| GPU execution | `wgpu` + WGSL | `apps/desktop/src-tauri/Cargo.toml:73-91`; `rust/export/crates/gpu/src/executor/*` | RETAIN |
| Text/paragraph rendering | current custom/evaluation text path | `rust/export/crates/evaluation/src/text_renderer/mod.rs`; `rust/export/crates/gpu/src/executor/text.rs` | INVESTIGATE Skia Paragraph vs Rustybuzz/ICU4X |

## 3. FFmpeg investigation — what is actually happening

### 3.1 Confirmed persistent-decode path

The production export provider map is built per clip cursor slot (`rust/export/crates/runtime/src/provider_map.rs:1-26,125-161`). It calls `AssetStore::open_provider`, which resolves media and selects providers. The decisive code is `rust/export/crates/decoder/src/asset_store.rs:268-290`:

- it notes that the old path "spawns ffmpeg per requested frame" and that this made hundreds of export frames take minutes;
- it selects `StreamingVideoProvider::open_blocking_with_timeout` for non-image media;
- probing is separate and lazy; the decode child starts on first frame.

Therefore the user's concern is historically correct, but the current production export path has already been changed to persistent streaming. Further replacement must be justified by present-day measurements, not by the old code shape alone. `[SRC]`

### 3.2 Confirmed per-frame-spawn path still exists

`VideoProvider::get_frame` still builds ffmpeg commands inside a retry loop (`rust/export/crates/decoder/src/video_provider.rs:483-565`) with up to three seek rungs, bounded execution, HW→SW fallback, and a tail-zone single-attempt rule. It is useful as a parity oracle and is used by tests/validation helpers. It is not selected by `AssetStore::open_provider`. `[SRC]`

### 3.3 Confirmed streamed export encoding

The export frame loop starts one `StreamHandle` for non-sequence containers (`rust/export/crates/runtime/src/pipeline.rs:727-743`) and writes each frame to it (`828-837`). Only picture sequences use the buffered frame path and later `mux` (`878-905`). This means there is no confirmed one-ffmpeg-per-frame encoding problem in the current non-sequence export path. `[SRC]`

### 3.4 Confirmed distinct preview/export decode ownership

- Preview: `apps/desktop/src-tauri/src/media_providers/slots.rs:128-139` makes GStreamer the exclusive video decoder and includes a test seam proving FFmpeg is not called as a fallback.
- Export: `rust/export/crates/decoder/src/asset_store.rs:268-290` uses FFmpeg-backed `StreamingVideoProvider`.
- Both share the `FrameProvider` seam, so a future consolidation is possible without rewriting the renderer, but it is not yet justified. `[SRC]`

### 3.5 Hardware acceleration

FFmpeg paths perform explicit capability validation for CUDA and D3D11VA on Windows and CUDA on Linux (`rust/export/crates/decoder/src/types.rs:319-397`). The legacy provider applies a per-source decode policy and demotes HW→SW after repeated startup failures (`rust/export/crates/decoder/src/video_provider.rs:513-528,568-576`). GStreamer's official feature page lists Windows Direct3D 11/12, Media Foundation, WASAPI, AMD AMF, and NVIDIA NVCODEC support. `[SRC] [WEB]`

**Recommendation:** benchmark hardware decode with explicit capability logs and pixel parity. Do not equate "hardware API available" with "professional editor performance". `[REC]`

## 4. Offline rendering and pre-bake trace

The real export pipeline is already instrumented; the harness is honest about opt-in measurement.

### 4.1 Stage sequence

From `rust/export/crates/runtime/src/pipeline.rs`:

1. `pipeline_total` timer starts at line 193.
2. Preflight and transition policy: 236-312.
3. Asset preload: 314-326.
4. Audio mix to temporary raw file: 332-477, with `audio_mix` timer at 381.
5. Evaluation/font/backend setup: 482-528 and following.
6. Stream encoder setup: 727-743.
7. Frame loop:
   - `graph_eval`: 783-786;
   - `render_eval`: 799-811;
   - raster sub-stage counters: 812-818;
   - backend/readback counters: 819-827;
   - `frame_encode_write`: 828-837.
8. Finish/mux: 878-905 with `mux_and_encode`.
9. `ffprobe_validate`: 927-944.
10. `atomic_promotion`: 946-949.

`rust/export/crates/runtime/src/profile.rs:1-8,45-54,100-128,174-197` confirms measurement is opt-in via `OCTAVIUS_EXPORT_PROFILE`, aggregated, and disabled on the frame path otherwise. `[SRC]`

### 4.2 Existing benchmark harness

`rust/export/crates/runtime/examples/export_profile.rs:1-14` runs the real `run_export_job` pipeline over a fixed synthetic timeline and records:

- wall time;
- stage aggregates;
- CPU/GPU/OS/rustc/ffmpeg version and build configuration;
- pinned ffmpeg hash;
- git commit;
- sampled working set.

It accepts `OCTAVIUS_PROFILE_W/H/FPS/FRAMES/RUNS`, `OCTAVIUS_PROFILE_OUT`, and `OCTAVIUS_EXPORT_PROFILE=1`. `[SRC]`

### 4.3 Intermediate files and repeated work identified

- Temporary raw audio file before mux: `pipeline.rs:383,447`.
- Font cache under `native-export/font-cache`: `pipeline.rs:518-521`.
- Temporary output sibling promoted only after validation: `pipeline.rs:716-725,909-949`.
- Encoder temporary stream for non-sequence containers: `pipeline.rs:727-743,866`.
- Matte staging is validated before rendering: earlier EO/QA evidence and `pipeline.rs:1872-1915`.
- Preview cache has its own FFmpeg encode/decode/probe chain: `octavius-preview-cache/src/*`.

These must be separated in measurement: decoding, raster media fetch, effects, composite, grading, transitions, readback, encode, validation, and cache generation/reuse are different cost centres. `[SRC]`

### 4.4 Historical user-supplied measurements

The user supplied these historical numbers from a 4K test video: `[USR]`

- audio extraction to WAV: **621 ms**;
- cold FFmpeg process + single-frame seek: **736 ms**;
- continuous streaming frame delivery: **10–14 ms**;
- CUDA decoding in the tested configuration: **102 FPS**.

These are not treated as current release-build guarantees. They justify investigation, not replacement.

## 5. Benchmark and decision plan

### 5.1 Mandatory benchmark matrix

Run the existing harness and provider diagnostics on identical media and identical timeline settings:

| Case | Purpose |
|---|---|
| Cold open + first frame | process/probe/plugin startup cost |
| Sequential 100/300/1000 frames | steady-state decode, render, encode |
| Random seeks | cursor restart and GOP cost |
| Tail seeks | dead-zone handling and fallback cost |
| HW decode enabled and disabled | real acceleration benefit and demotion behaviour |
| GStreamer preview provider vs FFmpeg streaming provider | preview/export path divergence |
| Preview cache cold vs warm | cache reuse and intermediate-file benefit |
| Sequence vs non-sequence export | buffered vs streamed encode cost |

### 5.2 Measurements to capture

- `pipeline_total`, `audio_mix`, `graph_eval`, `render_eval`, `frame_encode_write`, `mux_and_encode`, `ffprobe_validate`, `atomic_promotion`.
- `raster.media_fetch`, `raster.effects`, `raster.composite`, `raster.grading`, `raster.transition`, `raster.readback`, `raster.other_and_graph`.
- `backend.gpu_frames`, `backend.cpu_frames`, `frame.readback_bytes`.
- Streaming provider restart/stall/timeout/fallback counters where available (`StreamingVideoProvider::stream_restarts`, `DecodeStallSummary`, `StreamOpRecord`).
- Process count and child lifetime for ffmpeg/ffprobe.
- Memory high-water/sampled working set.
- FFmpeg build configuration and pinned hash.
- Output parity: pixel tolerance, frame count, timestamps, audio length, codec/pix_fmt, container metadata.

### 5.3 Decision rule

For each subsystem, choose one of:

- **RETAIN** — current implementation meets measured requirements.
- **OPTIMISE** — same technology, changed invocation/scheduling/caching.
- **CONSOLIDATE** — one proven implementation serves multiple paths.
- **REPLACE** — candidate wins on identical workload and preserves correctness.
- **INVESTIGATE** — evidence insufficient; keep current path and define missing test.

No replacement is authorised until capability, parity, licence, build, Windows/GPU/offline, and measured advantage gates all pass. `[REC]`

## 6. Framework candidate comparison

Licence facts below were checked against authoritative upstream licence files or official FAQ pages. `[WEB]`

| Candidate | Capability fit | Licence | Rust/Windows/GPU/offline fit | Integration cost and risk | Decision |
|---|---|---|---|---|---|
| GStreamer | Already owns preview demux/decode/RGBA/scale; official docs list Windows D3D11/12, Media Foundation, AMF, NVCODEC and many codecs/containers. | LGPL 2.1 for GStreamer and own plugins; some external plugins may be GPL. | Rust bindings present; Windows SDK binaries exist; GPU memory can stay on hardware; offline local pipelines. | Deployment/plugin discipline required; plugin licence audit; two consumer cursor limit in current provider. | RETAIN preview. INVESTIGATE export only after A/B benchmark. |
| Persistent libav/FFmpeg integration | Could reduce CLI process overhead and expose precise decode/encode control. | FFmpeg LGPL 2.1+; GPL applies if GPL components enabled. Current packaged build configuration `[UNV]`. | Strong codec coverage; HW accel via CUDA/D3D11VA; offline. Rust bindings are FFI-heavy and build/licence-sensitive. | Highest integration risk: unsafe FFI, build matrix, licence obligations, existing StreamHandle already persistent for encode. | INVESTIGATE narrowly for decode; no replacement yet. |
| FFmpeg CLI (current) | Proven across probe, extraction, decode, encode, mux, validation. | Same FFmpeg licence caveat; CLI build may include GPL codecs such as libx264. | Windows proven; HW capability probing exists; offline. | Process spawn and stream lifecycle complexity; historical per-frame issue; current streaming provider mitigates decode. | RETAIN; OPTIMISE invocations based on measurements. |
| wgpu + WGSL | Current GPU execution substrate. | `MIT OR Apache-2.0` in upstream workspace metadata. | Native Rust; D3D12/Vulkan/Metal backends; offline. | Already integrated; replacement would duplicate existing work. | RETAIN. |
| Skia / SkParagraph | Strong 2D graphics and text paragraph shaping candidate. | BSD-3-Clause upstream licence text. | C++ library with Rust bindings; Windows support; GPU integration non-trivial; offline. | Could solve text fidelity/shaping, but introduces large native dependency and must be compared against Rustybuzz/ICU4X and current WGSL text path. | INVESTIGATE only; explicit text-architecture decision required. |
| OpenColorIO | Professional colour transforms and display/view/role management. | BSD-3-Clause upstream licence text. | C++ with bindings; Windows builds; offline; GPU interplay needs design. | Must preserve Octavius colour contract: chroma siting, interlacing, HDR mastering/content-light metadata, timestamps, pixel aspect ratio. | INVESTIGATE; do not replace `ner-color` before contract and parity tests. |
| OpenCV | Mature image processing; possible masking/matte acceleration. | Apache-2.0 upstream licence file. | Rust bindings exist but maturity/build friction is a known risk; Windows offline feasible. | Could duplicate existing GPU/mask-intel paths; native build burden. | INVESTIGATE only where measured image-processing bottleneck exists. |
| ONNX Runtime | Already plausible for SAM2/mask intelligence; DirectML available on Windows. | MIT upstream licence. | DirectML needs DX12 device; sustained-engineering note says new Windows feature development has moved to WinML; offline inference possible. | Model format/runtime version/build size; multiple execution providers. | RETAIN existing use; INVESTIGATE consolidation with captions only after model parity. |
| OpenTimelineIO | Interchange and editorial metadata, not a rendering engine. | Apache-2.0 upstream licence file. | Would be an interchange boundary, not internal timeline model; offline. | Current connector already owns XMEML/SRT/snapshot contracts. | INVESTIGATE as import/export interchange only. |
| Native DSP libraries | Candidate for specific filters/analysis where current DSP underperforms. | Varies by library; not yet shortlisted. | Must preserve real-time constraints and offline behaviour. | Replacing adopted DSP violates current user decision unless benchmark proves advantage. | RETAIN current soundcraft-dsp/RNNoise; INVESTIGATE case by case. |

Authoritative sources consulted: FFmpeg legal page; GStreamer FAQ and features; Google Skia `LICENSE`; OpenColorIO `LICENSE`; OpenCV `LICENSE`; Microsoft ONNX Runtime `LICENSE` and DirectML docs; Pixar OpenTimelineIO `LICENSE.txt`; gfx-rs wgpu workspace licence metadata. `[WEB]`

## 7. Risk analysis

| Risk | Evidence / status | Mitigation |
|---|---|---|
| Mistaking legacy `VideoProvider` for production export | per-frame spawn code exists `[SRC]`, but `AssetStore` selects streaming provider `[SRC]` | benchmark production provider map, not only legacy helper |
| Mistaking FFmpeg fallback bake for real bake | fallback lavfi path exists `[SRC]` | measure `render_bake_to_prores` success path separately |
| Replacing the stack before measuring | user explicitly warns against this `[USR]` | apply decision rule in §5.3 |
| Licence non-compliance from FFmpeg build | current packaged build configuration `[UNV]` | capture `ffmpeg -buildconf`, `-version`, pinned hash; audit GPL components before in-process linking |
| GStreamer plugin licence variability | official FAQ says some external plugins may be GPL `[WEB]` | `gst-inspect` licence field audit for shipped plugin set |
| Preview and export pixel divergence | paths differ `[SRC]` | identical-media A/B with declared pixel tolerance |
| Cache hit-rate assumptions | preview cache has separate FFmpeg chain `[SRC]` | cold/warm benchmark and intermediate-file accounting |
| Text architecture still undecided | prior audit correction; current report only frames the question | decide Skia Paragraph vs Rustybuzz/ICU4X after explicit typography contract |
| Colour contract incompleteness | prior audit correction | include chroma siting, interlacing, HDR metadata, timestamps, PAR in OCIO decision gate |

## 8. Deliverables mapping

| User deliverable | Status |
|---|---|
| Framework exploration | §6, with code inventory in §2 and benchmark plan in §5 |
| FFmpeg investigation | §3 and §4, including confirmed current path and historical measurement note |
| Offline rendering investigation | §4, with stages, profiler, harness, intermediate files |
| Benchmark and decision | §5 decision rule; no candidate adopted yet because no comparative benchmark was run in this read-only pass |

## 9. Files created in this report pass

All are untracked/uncommitted:

- `docs/architecture-replacement-audit/EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md`
- `docs/architecture-replacement-audit/execution-03/baseline/git-state.txt`
- `docs/architecture-replacement-audit/execution-03/baseline/input-hashes-sha256.txt`
- `docs/architecture-replacement-audit/execution-03/baseline/engine-metadata.json` and `.err`
- `docs/architecture-replacement-audit/execution-03/baseline/shell-metadata.json` and `.err`
- `docs/architecture-replacement-audit/execution-03/baseline/engine-tree.txt` and `.err`
- `docs/architecture-replacement-audit/execution-03/baseline/shell-tree.txt` and `.err`
- `docs/architecture-replacement-audit/execution-03/baseline/engine-craft-audio-features.txt` and `.err`
- `docs/architecture-replacement-audit/execution-03/baseline/shell-craft-audio-features.txt` and `.err`
- reverse-tree files for `craft-audio`, `craft-media`, `craft-xml`, and `symphonia@0.6.1`.

No source, manifest, lockfile, attribution, user-project, or media file has been modified by this report pass.

## 10. Recommended next action

1. Approve this resequencing: EO03-TEPA first; EO03-CRAFT paused.
2. Run the existing export profile harness with `OCTAVIUS_EXPORT_PROFILE=1` on the same test media used for the historical numbers, capturing both stage aggregates and ffmpeg/GStreamer process evidence.
3. Add a provider-level A/B run for GStreamer preview vs FFmpeg streaming export on identical frame requests; use existing diagnostics where possible, and propose instrumentation only if a required number is absent.
4. Produce a written decision register per subsystem using RETAIN / OPTIMISE / CONSOLIDATE / REPLACE / INVESTIGATE.
5. Only after that gate, resume EO03-CRAFT feature minimisation and attribution repair from the captured baseline.

**VERDICT: PASS** — the new scope has been incorporated into an evidence-based audit, the old Craft implementation batch is paused safely, and no unauthorised implementation or commit has been made.
