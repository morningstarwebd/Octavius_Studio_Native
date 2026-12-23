Analyzed rendering.rs:L1-120
Analyzed process.rs:L1-140
Analyzed slots.rs:L1-120
Analyzed passes.rs:L335-420
Analyzed delivery.rs:L1-170
Analyzed webgpu-preview-state.ts:L90-130
Analyzed render.rs:L80-140
Analyzed process.rs:L141-255
Analyzed lib.rs:L220-260
Analyzed lib.rs:L1835-1870
Analyzed core.rs:L200-260
Ran check current host RAM breakdown
Searched "wgpu" 0.19 staging belt queue submit batching overhead DX12 texture interop
Searched WebView2 CreateSharedBuffer PostSharedBufferToScript WebGPU writeTexture zero-copy limitation
Searched ffmpeg rawvideo rgba pipe stdout throughput vs yuv420p d3d11va hwdownload
Analyzed context.rs:L625-690
Analyzed fp16.rs:L1730-1765
Analyzed effects.rs:L320-365

# Octavius Studio — Source-Only Deep Architectural Audit, Bottleneck Isolation & Hardware/Streaming Design

> **Strict Audit Basis:** Source code only (`Cargo.toml`, `Cargo.lock`, `package.json`, `tsconfig.json`, `.rs`, `.ts`, `.tsx`). Zero documentation (`docs/`, `README*`, `specs/`, markdown) was read or relied upon for any behavioral claim. Repository state preserved untouched on branch `production-readiness` (19 pre-existing modified/untracked entries untouched; no commits, staging, resets, or edits).
>
> **Why runtime Experiments 1–5 were NOT executed in this turn:** Verified zero prebuilt benchmark `.exe` binaries exist in `rust/engine/target` or `rust/export/target`, and live host telemetry showed only **1.12–1.57 GiB free physical RAM** (`FreePhysicalMemory: 1,179,228 -> 1,649,060 KB` of `8,221,704 KB` visible) while existing desktop processes consume ~6.3–6.8 GiB. Compiling `--release` (`lto = "thin"`, `codegen-units = 1` in [rust/engine/Cargo.toml](file:///d:/Octavius_Studio_Native/rust/engine/Cargo.toml#L71-L76)) and running multi-stream FFmpeg benchmarks under <1.6 GiB free RAM risks paging/OOM thrashing. Exact commands and the code-level gap list for running Experiments 1–5 safely are provided in §7.

---

## 0. Measured Host & Toolchain Baseline (Live Session Facts)

| Item | Measured Value |
|---|---|
| CPU | `Intel(R) Core(TM) i5-10300H @ 2.50GHz` — **4 physical cores / 8 logical**, L2 = **1,024 KiB** (256 KiB/core), L3 = **8,192 KiB** shared |
| Physical RAM | `8,419,024,896 B` installed / **`8,221,704 KB` (~7.84 GiB)** Windows visible |
| Live Free RAM (idle, no Octavius) | `1,179,228 KB` (~1.12 GiB) -> `1,649,060 KB` (~1.57 GiB) |
| Top RAM consumers (no Octavius) | `Memory Compression` 503 MB WS, `opencode` 478 MB WS (1,078 MB PM), `brave` 449 MB WS (681 MB PM), `Code` 425 MB WS (857 MB PM), `language_server` 292 MB WS, `Antigravity` 262 MB WS, `MsMpEng` 214 MB WS (447 MB PM) |
| GPUs | `NVIDIA GeForce GTX 1650` (4,293,918,720 B ≈ 4 GiB VRAM, driver `32.0.16.1091`) + `Intel(R) UHD Graphics` (1 GiB reported, driver `30.0.100.9805`) |
| Rust / FFmpeg | `rustc 1.97.1`, `cargo 1.97.1`, `ffmpeg 8.1.2` (`cuda`, `vaapi`, `dxva2`, `qsv`, `d3d11va`, `d3d12va`, `amf` compiled in) |
| Key pinned crates ([apps/desktop/src-tauri/Cargo.lock](file:///d:/Octavius_Studio_Native/apps/desktop/src-tauri/Cargo.lock)) | `wgpu 0.19.4`, `wgpu-core 0.19.4`, `wgpu-hal 0.19.5`, `naga 0.19.2`, `tauri 2.11.5`, `wry 0.55.1`, `webview2-com 0.38.2`, `windows 0.61.3`, `gstreamer 0.25.4`, `symphonia 0.5.5`, `rubato 0.14.1`, `cpal 0.16.0` (patched `rust/vendor/cpal`), `rayon 1.12.0`, `tokio 1.53.1`, `parking_lot 0.12.5`, `image 0.25.10`, `png 0.17.16`, `base64 0.21.7`, `sysinfo 0.40.3` |

---

## 1. Executive Verdict Table

Your core intuition is **vindicated** — and the **exact** reason the `render_monitor_with_providers` benchmark was slow is completely distinct from Tauri IPC / WebView2, while the desktop playback and export paths carry their **own** proven structural defects.

| ID | Suspicious Issue / Hypothesis | Verdict | Severity | Primary Subsystems | Confidence | Key `file:line` Anchors |
|---|---|---|---|---|---|---|
| **I-01** | `render_monitor_with_providers` benchmark bypasses Tauri IPC & WebView2 | **CONFIRMED** | Info | Playback / Harness | High | `cinematic_pipeline.rs:269-279,315` |
| **I-02** | Per-frame full project conversion, `FontStore` rebuild, linear clip scan, fresh CPU-only `TimelineRenderer`, blocking sequential decode in `render_monitor_with_providers` | **CONFIRMED** | **Critical** | Playback / Eval / Renderer | High | `rendering.rs:44-67`, `projection.rs:322-601,519-529`, `evaluation/src/lib.rs:114-123`, `timeline/core.rs:310,363`, `timeline/clips.rs:120` |
| **I-03** | Serial synchronous decoder-to-renderer fetch per layer | **CONFIRMED** (still/bench/export) / **PARTIAL** (live peeks are non-blocking, but still evaluated serially) | **High** | Playback / Decoder / Export | High | `timeline/clips.rs:80-81,120`, `timeline/core.rs:363`, `runtime/src/pipeline.rs:782-921` |
| **I-04** | Repeated decoder seeks / process respawns defeat temporal continuity | **CONFIRMED** (`VideoProvider` always respawns; `StreamingVideoProvider` kills & respawns ffmpeg on back-seek or >480f jump; `GStreamer` seeks in-place) | **High** | Decoder | High | `streaming/types.rs:27`, `streaming/windows.rs:877-888`, `ffmpeg.rs:83-101`, `video_provider.rs:516-1014`, `gstreamer_provider.rs:919-941` |
| **I-05** | Excessive CPU/GPU transfers, missing zero-copy, per-pass GPU submit & zero UBO/bind-group pooling | **CONFIRMED** | **Critical** | GPU / Decoder | High | `gpu/src/executor/passes.rs:341-374,652-677,744-771`, `composite.rs:96-177,529-563,746-777`, `executor/effects/mod.rs:60-88`, `gpu/src/executor/core.rs:222` |
| **I-06** | Hardware decoding disabled or defeated by CPU download | **PARTIAL** (FFmpeg = **SW-only by default**; GStreamer = **HW decode + d3d11convert ON by default**, then `d3d11download` back to CPU RAM!) | **High** | Decoder | High | `streaming/process.rs:162-187`, `decoder/src/types.rs:291,514-551`, `gstreamer_provider.rs:1061-1071,1147-1158,1545` |
| **I-07** | Render graph, text, and mattes rebuilt/re-uploaded every frame | **CONFIRMED** | **High** | GPU / Render-Graph | High | `renderer/src/pipeline.rs:1263-1269`, `gpu/src/executor/core.rs:222,227,267`, `gpu/src/executor/fp16.rs:1371,1746-1752`, `gpu/src/executor/text.rs:135-316` |
| **I-08** | Silent whole-frame fallback to CPU on `Rgba8Fast` | **CONFIRMED** | **High** | Renderer / GPU | High | `renderer/src/pipeline.rs:301-392,1240-1245,1544-1560`, `coverage.rs:10-19` |
| **I-09** | Zero SIMD, minimal Rayon, serial `f64` CPU compositor, 42× full-frame `Vec<f32>` effect allocs | **CONFIRMED** | **High** | Renderer | High | `timeline/composite/media.rs:172-350`, `renderer/src/effects/stylize.rs:60-100`, `renderer/src/timeline/effects.rs:328-336` |
| **I-10** | Repeated full-frame CPU copies & zero-fill allocations on decode | **CONFIRMED** | **High** | Decoder | High | `gstreamer_provider.rs:500-519,708,1564-1573`, `streaming/process.rs:399-431`, `video_provider.rs:487,1138` |
| **I-11** | WebView2 `CreateSharedBuffer` active vs IPC raw copy | **REFUTED** (SharedBuffer is **retired**; stale comment remains; default live path is ORPV v2 raw RGBA8 over Tauri `Channel` with ~5–6 copies + 2 sync IPC invokes/frame) | **High** | Tauri / Frontend | High | `state/render.rs:292-293`, `delivery.rs:10-38,124-126`, `frame_stream.rs:511-578`, `native-preview.ts:69-70`, `webgpu-preview-canvas.tsx:404-418,490-496` |
| **I-12** | Unbounded / leaked / un-evicted caches & export RAM blowup | **CONFIRMED** | **Critical** | Audio / Export / Renderer / UI | High | `audio/src/lib.rs:49-52,233-252,1845-1850,2156,2189`, `encoder/src/lib.rs:34,75-80`, `renderer/src/types.rs:425-432`, `video_provider.rs:209`, `file-preview.tsx:47` |
| **I-13** | 12-stream decoder CPU/thread oversubscription | **CONFIRMED (Mechanism)** | **High** | Decoder | High | `streaming/process.rs:185-186,212,245`, `video_provider.rs:21-33` (each `StreamingVideoProvider` spawns up to 2 live FFmpeg child processes × `1..=4` threads + 2 Rust OS threads/child — 12 streams = 12–24+ child processes & 24–96+ threads competing on 4 physical cores!) |
| **I-14** | Competing / overlapping implementations across stack | **CONFIRMED** | **Medium** | All | High | GStreamer vs `StreamingVideoProvider` vs `VideoProvider`; 3 render paths (GPU RGBA8, GPU FP16, CPU); `AudioSession` vs `CpalSink`; ORPV vs `preview_surface` vs PNG; Rust `Store` vs TS `engineStore`; Remotion `@remotion/media-utils` vs `nativePeaksCache` |
| **I-15** | Export ignores GPU hardware encoding & runs lockstep over 64 KiB OS pipe | **CONFIRMED** | **High** | Export / Muxer | High | `muxer/src/profiles.rs:518-608,1238-1244`, `muxer/src/lib.rs:816-819,885-901`, `runtime/src/pipeline.rs:782-921` |
| **I-16** | Per-frame React re-render storm on `NativePreviewSurface` | **CONFIRMED** | **Medium** | Frontend | High | `webgpu-preview-state.ts:107-121`, `webgpu-preview-canvas.tsx:444`, `native-preview-surface.tsx:279-283` |
| **I-17** | Unconditional `info!` logging + `Vec` allocs on hot render path | **CONFIRMED** | **Medium** | GPU / Renderer | High | `renderer/src/pipeline.rs:1313-1334`, `gpu/src/executor/core.rs:211,231-249`, `executor/effects/mod.rs:148` |
| **I-18** | Newly discovered severe defects (busy-spin, lock in audio callback, ghost cache ranges, wrong fallback dims, stderr pipe deadlock, 144 s audio truncation tolerance, `.floor` vs `.round`) | **CONFIRMED** | **High** | Cross-cutting | High | See §4 |

---

## 2. Source-Derived Architecture & Actual Execution Paths

**Crucial distinction:** Octavius does **not** have one media execution path. It has **three completely different runtime paths** sharing subsets of crates:

```mermaid
flowchart TD
    subgraph P1["PATH 1: Benchmark / Still Call (render_monitor_with_providers)"]
        B1["cinematic_pipeline.rs:315"] --> B2["project_to_state(project) EVERY FRAME\n(JSON mask round-trip + all_font_rows)"]
        B2 --> B3["build_font_store() EVERY FRAME"]
        B3 --> B4["EvaluationEngine::new().evaluate()\n(O(N) scan of all clips)"]
        B4 --> B5["TimelineRenderer::new(full_w, full_h)\n(CPU ONLY, fresh instance, NO GPU)"]
        B5 --> B6["Sequential blocking provider.get_frame()\n(StreamingVideoProvider -> FFmpeg CLI pipe)"]
        B6 --> B7["Serial f64 composite_clip + CPU scale_rgba"]
    end

    subgraph P2["PATH 2: Live Desktop Playback (Tauri + WebView2)"]
        L1["Rust PlaybackClock thread (8ms / 120Hz)\nA/V drift vs AudioSession::clock_playhead_ms()"] --> L2["Preview Render Worker\n(PreviewRenderContext::render_preview_cancellable_with_state\nhoists project_to_state + FontStore)"]
        L2 --> L3["GStreamerVideoProvider\n(decodebin HW -> d3d11convert -> d3d11download\nOR sw videoconvert -> CPU Vec zero-fill + row copy)"]
        L3 --> L4["RenderPipeline (wgpu 0.19)\nPer-pass CommandEncoder + queue.submit()\nFresh UBO/bind group/view per pass\nOR silent WHOLE-FRAME fallback to CPU"]
        L4 --> L5{"OCTAVIUS_NATIVE_PREVIEW_SURFACE=1?\n(OFF by default)"}
        L5 -- "No (DEFAULT)" --> L6["GPU->CPU readback -> Cache clone -> Tap copy\n-> ORPV v2 alloc+copy -> FrameStream mutex+Channel\n(4 MiB gate = max 1 frame in flight @ 1080p+)"]
        L6 --> L7["JS LatestFrameMailbox (rAF)\n-> WebGPU writeTexture / WebGL2 texSubImage2D\n+ sync octavius_preview_fetched + octavius_preview_ack\n+ unconditional React re-render"]
        L5 -- "Yes (opt-in)" --> L8["SurfacePresenter Win32 child HWND\n(zero readback, hides DOM overlays)"]
    end

    subgraph P3["PATH 3: Export Pipeline (ner-runtime)"]
        E1["export.rs builds BOTH ProjectState & ExportSnapshot"] --> E2["AudioMixer::render_audio_streaming\n(opens ALL ClipVoices upfront;\nSourceKind::Whole loads non-Symphonia clips into RAM!)"]
        E2 --> E3["Single-threaded lockstep loop:\neval -> render_frame_timed -> export_boundary_rgba8"]
        E3 --> E4{"Container or Sequence?"}
        E4 -- "Container" --> E5["Blocking stdin.write_all(raw RGBA)\n-> FFmpeg CLI (ignores accel; libx264 ultrafast)"]
        E4 -- "Image Seq / legacy job.rs" --> E6["VideoEncoder.frames: Vec<EncodedChunk>\n(UNBOUNDED RAM!)"]
    end
```

### Thread & Ownership Summary (Source-Derived)

| Thread / Process | Creator / File | Owns / Locks | Role |
|---|---|---|---|
| `playback-clock` (8 ms tick) | `apps/desktop/src-tauri/src/playback_clock.rs:332-720` | `AppState::store` (100 ms `SetPlayhead`, 8 ms `upper`/`fps`) | Authoritative clock, A/V drift vs `AudioSession`, emits `octavius://playback-tick` (~30 Hz) |
| Preview render worker | `apps/desktop/src-tauri/src/preview_loop/render.rs:97-116` | Persistent `PreviewRenderContext`, `SharedGpuDevice` | Calls `render_preview_cancellable_with_state` (non-blocking peek + `WarmRequestQueue`) |
| `preview-delivery-worker` | `apps/desktop/src-tauri/src/preview_loop/delivery.rs:128-146` | `publish_gate`, `FrameStream::inner` | `OversizedAdmissionGate` (4 MiB), taps frame, sends ORPV v2 or presents native HWND |
| `gst-reader-{consumer}` (1/window, max 3/provider) | `rust/export/crates/decoder/src/gstreamer_provider.rs:1288` | `WindowQueue` (`buf`, `cvar`, `free`) | Pulls `appsink` buffers (max 2), row-copies RGBA into `Vec<u8>` |
| `ffmpeg-stream-reader` + `stderr` (2/child) + `ffmpeg.exe` child | `rust/export/crates/decoder/src/streaming/process.rs:212,245` | `Shared` (`buf`, `free_buffers`, `cvar`) | Reads raw `rgba`/`rgba64le` from stdout pipe; 1–4 decode threads/child |
| `octavius-audio-lane-b`, `octavius-audio-prep`, `octavius-audio-render`, cpal thread | `rust/engine/crates/octavius-playback/src/audio_session.rs:2335,2373,2392,3263` | `PcmRing` (4,096 frames lock-free SPSC), 12 `Mutex` fields in `SharedIo` | Streaming audio (5 s windows if ≥16 MiB), WASAPI Fixed(512) callback |
| `ffmpeg-stream-muxer-stderr` + `ffmpeg.exe` child | `rust/export/crates/muxer/src/lib.rs:849-859` | Pipe `stdin` (~64 KiB OS buffer) | Export encoding (`libx264 -preset ultrafast`) |
| JS WebView2 renderer thread | `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx` | `LatestFrameMailbox` (size 1), `engineStore` | Receives ORPV `ArrayBuffer`, fires `fetched`/`ack` invokes, uploads to WebGPU/WebGL2 |

---

## 3. End-to-End Pipeline Traces (Copies, Conversions & Sync Points)

### A. Benchmark Measurement Path (`render_monitor_with_providers`)
Explains why the 4-hour cinematic benchmark is orders of magnitude slower **without touching Tauri or WebView2**:
1. `cinematic_pipeline.rs:269-279` opens `N` (default 16) `StreamingVideoProvider` instances (each spawns `ffprobe` + full-file SHA-256 hash at `media_identity.rs:127-147`).
2. Every frame calls `render_monitor_with_providers` (`rendering.rs:44-67`):
   - **Step 1:** `project_to_state(project)` (`rendering.rs:51` -> `projection.rs:322-601`) rebuilds **all** tracks, clips, transitions, JSON-round-trips masks (`:254-262`), canonicalizes keyframes (`:488-504`), walks **all** `octavius_core::fonts::all_font_rows()` (`:519-529`).
   - **Step 2:** `build_font_store(...)` (`rendering.rs:55-56`) rebuilds the entire `Arc<FontStore>` from scratch every frame.
   - **Step 3:** `EvaluationEngine::new().evaluate(&state, &ctx)` (`rendering.rs:59` -> `evaluation/src/lib.rs:114-123`) linearly scans **every** clip in the 4-hour project (no interval index).
   - **Step 4:** `TimelineRenderer::new(full_w, full_h)` (`rendering.rs:60`) — **CPU-only, fresh instance every frame** (destroys `TemporalFrameCache`). Allocates zeroed full-frame RGBA8 (`core.rs:310`) + opaque fill (`:313-320`).
   - **Step 5:** Sequential loop `for clip in &evaluated.clips` (`core.rs:363`) -> blocking `provider.get_frame(media.local_time_ms)` (`clips.rs:120`) -> waits for FFmpeg `swscale` + pipe `read_exact` + zero-filled `Vec<u8>` alloc (`streaming/process.rs:426`) + cache clone (`streaming/provider.rs:103`).
   - **Step 6:** Serial scalar `f64` `composite_clip` (`timeline/composite/media.rs:172-350`) with double sRGB↔linear conversion; CPU effects run up to **42** `load_linear_premult` / `store_linear_premult` full-frame `Vec<f32>` allocs (`renderer/src/effects/stylize.rs:60-100`).
   - **Step 7:** Optional CPU nearest-neighbor `scale_rgba` (`rendering.rs:63-66,262-294`).

### B. Live Desktop Playback Path (Default ORPV v2 — Full Buffer Hop Count)
Per 1080p RGBA8 frame (**8,294,400 B / 7.91 MiB**; 4K = **33,177,600 B / 31.64 MiB**):
1. **GStreamer decode + GPU->CPU download:** `decodebin` -> `d3d11upload` -> `d3d11convert` -> `d3d11download` (`gstreamer_provider.rs:1147-1158`) -> `map_readable()` (`:1545`) -> **Alloc #1 (zero-filled `Vec<u8>`)** (`:500-516`) -> **Copy #1** row-by-row `copy_from_slice` (`:1564-1573`) -> **Copy #2** `frame.clone()` into `self.held` (`:708`) (+ optional memo clone `:1882`).
2. **GPU upload + passes:** `write_texture_aligned` (`passes.rs:94-306`, extra CPU copy if `row_bytes % 256 != 0`) -> **1 `CommandEncoder` + 1 `queue.submit()` per pass** (`passes.rs:341-374,652-677,744-771`), fresh UBO + bind group + view per layer/effect/mask (`composite.rs:96-177,529-563,746-777`).
3. **GPU->CPU readback:** **Copy #3** via `ReadbackRing` (or fresh `MAP_READ` alloc in `canonical.rs:520-525`) into `rendered.rgba` (`preview_loop/render.rs:116`).
4. **Frame cache insert:** **Copy #4** `rgba_copy.extend_from_slice` (`preview_loop/render.rs:1436-1439`).
5. **Analysis tap:** **Copy #5** `preview_tap.tap_with_context` (`delivery.rs:368-373`, `tap.rs:96-126`).
6. **ORPV wire message:** **Alloc + Copy #6** `72 + pixels.len()` inside `FrameStream::inner` mutex (`frame_stream.rs:511-578`).
7. **Tauri IPC `ChannelDataIpcQueue` -> WebView2 JS `ArrayBuffer` -> WebGPU `writeTexture` / WebGL2 `texSubImage2D`:** **Copy #7** (plus driver staging copy into VRAM).
   - **Total at 1080p:** **~6–8 full-frame CPU/bus copies (~50–66 MiB moved per single 1080p frame)**, **1.5–2.0 GB/s at 30 fps for ONE layer**.
   - **Backpressure serialization:** `DELIVERY_INFLIGHT_GATE_BYTES = 4 MiB` (`delivery.rs:10-38`) is **smaller than one 1080p frame (7.91 MiB)**, capping 1080p+ to **at most 1 frame in flight**!
   - **Per-frame IPC round-trips:** 2 synchronous `invoke`s per delivered frame (`octavius_preview_fetched` + `octavius_preview_ack` acquiring `publish_gate.lock()` and returning JSON verdict) + unconditional React re-render of `NativePreviewSurface`.

> **Note:** On `apps/desktop/src-tauri`, `RenderPipeline` still writes `preview_surface` (`preview_surface/mod.rs`) as an opt-in Win32 child HWND swapchain behind `OCTAVIUS_NATIVE_PREVIEW_SURFACE=1|true` — which sets `readback_enabled = false` (`preview_loop/render.rs:116`) and skips steps 3–7 completely when active (though it hides DOM overlays at `scene.tsx:166-203`).

### C. Export Pipeline Path (`ner-runtime/src/pipeline.rs`)
1. `commands/export.rs:1163-1164` builds **both** `ProjectState` and `ExportSnapshot` (audio snapshot drops transitions).
2. `pipeline.rs:380-479` mixes audio upfront to `%TEMP%/native-export/audio-stream-{job_id}.f32le` (~5.53 GB temp disk for 4h stereo f32le, no disk-space check). **CRITICAL:** `ClipVoice::new` (`audio/src/lib.rs:1845-1850`) opens a `SourceReader` for **every clip upfront**, and `SourceKind::Whole` (`audio/src/lib.rs:233-252`) decodes any non-Symphonia clip (including AAC-in-MP4!) **entirely into RAM as `Vec<f32>`** (~5.53 GB per 4h clip!).
3. `pipeline.rs:782-921`: strictly lockstep single-thread loop (`evaluate` -> `render_frame_timed` -> `export_boundary_rgba8` -> `StreamHandle::write_frame`). `stdin.write_all` blocks over ~64 KiB OS pipe against ~8.3 MB frames.
4. `muxer/src/profiles.rs:518-608`: **`EncodeOptions.accel` is never read** — always selects `libx264` with hardcoded `-preset ultrafast` (`:1238-1244`), ingesting raw `rgba` (swscale RGBA→YUV420P on CPU).

---

## 4. Confirmed & Adjacent Root-Cause Dossiers (Ranked by Impact)

1. **`render_monitor_with_providers` CPU-only full-rebuild trap** (*Architecture + Test-harness mismatch*): `rendering.rs:44-67`. Must NOT be used to judge GPU playback performance; conversely, any caller/test using it pays `project_to_state` + `build_font_store` + `O(C)` scan + fresh CPU `TimelineRenderer` + blocking sequential FFmpeg decode per frame. **Fix:** benchmark `PreviewRenderContext::render_preview_cancellable_with_state` for live preview, and hoist/cache `ProjectState`, `FontStore`, and `TimelineRenderer` for monitor/still callers.
2. **Per-pass GPU submission + zero UBO/bind-group pooling + FP16 pool leak** (*Architecture*): `passes.rs:341-374,652-677,744-771`, `composite.rs:96-177,529-563,746-777`, `fp16.rs:1776-1788`, `canonical.rs:520-588`. On `wgpu 0.19` + DX12, every `queue.submit()` incurs fence increments, lock acquisition, and defensive barriers. **Fix:** single `CommandEncoder` + single `queue.submit()` per frame; `StagingBelt`/ring-buffer UBOs; recycle FP16 outputs to `texture_pool`; route `readback_canonical` through `ReadbackRing`.
3. **6–8× full-frame copies across Decode -> GPU -> Readback -> ORPV -> WebView2** (*Architecture / Integration*): `gstreamer_provider.rs:500-519,708,1564-1573`, `preview_loop/render.rs:116,1436`, `delivery.rs:10-38,368`, `frame_stream.rs:511-578`. **Fix:** re-enable `WindowQueue::recycle` (`gstreamer_provider.rs:519` is `#[allow(dead_code)]`!), pass `Arc<[u8]>` / `Bytes` instead of cloning `Vec<u8>` across cache/tap/ORPV, move `FrameStream::inner` lock off the memcpy/send, raise/make dynamic the 4 MiB gate for 1080p+, and evaluate `OCTAVIUS_NATIVE_PREVIEW_SURFACE` vs true zero-copy DXGI handle sharing (outside WebView2 `CreateSharedBuffer`, which is still CPU shared memory — see §9 external fact).
4. **Upfront `SourceKind::Whole` export audio decode + unbounded image-sequence / legacy `job.rs` RAM** (*Resource lifecycle — Critical*): `audio/src/lib.rs:233-252,1845-1850`, `encoder/src/lib.rs:34,75-80`, `runtime/src/job.rs:1155,1321`. **Fix:** open `SourceReader` lazily per active audio window; stream non-Symphonia audio via bounded FFmpeg pipe chunk reader instead of whole-file `Vec<f32>`; stream image-sequence writes per frame to disk.
5. **Per-frame render-graph, text, matte, and log rebuilds + whole-frame CPU fallback** (*Architecture*): `pipeline.rs:301-392,1240-1245,1263-1269,1313-1334`, `executor/core.rs:222,227,231-249,267`, `executor/text.rs:135-316`, `effects/mod.rs:115-148`. **Fix:** cache graph topology keyed by active-clip-set + effect/mask/layer revision; add bounded glyph/text-texture cache; stop clearing `matte_textures` unconditionally every frame; gate `[GRAPH_BUILT]`/`[GRAPH_EXEC]`/`[FX_STACK]` logs behind debug/trace level.
6. **FFmpeg subprocess decode & encode inefficiencies** (*Architecture + Implementation*):
   - Software-only raw `rgba` stdout (`streaming/process.rs:162-206`): **2.67× more pipe bytes** than `yuv420p`/`nv12` (1080p60 = 497.7 MB/s vs 186.6 MB/s — see §9 external fact).
   - Export ignores `EncodeOptions.accel` (`muxer/src/profiles.rs:518-608`) and emits `-preset ultrafast` unconditionally (`:1238-1244`).
   - 12-stream oversubscription: up to 2 live FFmpeg processes per provider × `1..=4` threads + 2 Rust OS threads/child on a 4-core CPU (`video_provider.rs:21-33`).
7. **Newly discovered concrete bugs (high signal, low fix effort):**
   - **100% CPU busy-spin** in `streaming/canonical.rs:65-68` when `buf` is non-empty with a future frame (`pts_ms > target_ms + fd`).
   - **Mutex lock in real-time audio callback** when `record_perf == true` (`audio_session.rs:573-582,4413,4466`); legacy `CpalSink` allocates `vec![0.0; len]` and locks `std::sync::Mutex` in callback (`audio_sink.rs:483,536`).
   - **Unconditional full-frame clone** in CPU `"extract"` effect before checking `is_diag_enabled()` (`renderer/src/timeline/effects.rs:328-336`).
   - **Deep PCM clones** in `DECODED_AUDIO_CACHE` (`audio/src/lib.rs:2156,2189`) with no pressure reclaimer and zero production callers of `clear_decoded_cache()`.
   - **Wrong dims & missing `-vf scale`/`-threads`** in `VideoProvider` hold-last/output-seek fallbacks (`video_provider.rs:798-800,857-872,901-903,940-955,968-970`); `open_blocking_with_timeout` drops `last_pts_ms` (`video_provider.rs:360-366`).
   - **Blocking `window.seek()` under `self.windows` mutex** during cross-consumer handover (`gstreamer_provider.rs:1932,2032-2062`) + **`publish_diagnostics()` lock storm on every peek** (`:2556`) + sleep polling (`10ms`/`2ms`) instead of condvar wait (`:2501,2800`).
   - **Ghost `cached_ranges`** on oversized insert (`frame_cache.rs:582-596`); **`.floor()` vs `.round()`** mismatch (`projection.rs:104` vs `frame_cache.rs:255`).
   - **Stderr pipe deadlock risk** in `mux_sequence_streaming`/`mux_streaming`/`mux_prores_streaming` (`muxer/src/lib.rs:552-571,659-679,1061-1075`) and `audio_provider.rs:165-181`/`image_provider.rs:145-158`.
   - **144 s (2.4 min) audio truncation tolerance** on 4-hour exports (`runtime/src/validate.rs:136,169`).
   - **Per-frame React re-render storm** (`webgpu-preview-state.ts:107-121`) + **`URL.createObjectURL(file)` leak inside render** (`file-preview.tsx:47`) + un-cleared frontend audio/waveform caches on project switch.
   - **Perspective shader cache bug** recompiles identical WGSL per kind (`gpu/src/executor/pipelines/effects.rs:57-66`); **`placed_seed` CPU full-frame fill+upload** instead of `LoadOp::Clear` (`composite.rs:366-398`).
   - **Double `structuredClone` per edit** (`dispatch-facade.ts:267` + `native-content-driver.ts:458,511,601`); **double JSON serialize on save** (`commands/project.rs:180-182`).
   - **Full-file synchronous SHA-256 on open** (`media_identity.rs:127-147`) + unbounded `PROBE_CACHE` (`ffmpeg.rs:520`) + `VideoProvider::cache` (32 frames, no byte cap, up to ~1 GiB at 4K) + `TemporalFrameCache` (64 frames, no byte cap, up to ~2.1 GiB at 4K).

---

## 5. Hardware-Architecture-Inspired Assessment & Frame Memory Math

### Exact Uncompressed Video Frame Sizes (Single Frame)

| Resolution | Pixels | NV12 / YUV420P (1.5 B/px) | RGBA8 (4 B/px) | RGBA16F / RGBA16 (8 B/px) | RGBA32F (16 B/px) |
|---|---:|---:|---:|---:|---:|
| **720p** (1280×720) | 0.92M | 1.32 MiB | 3.52 MiB | 7.03 MiB | 14.06 MiB |
| **1080p** (1920×1080) | 2.07M | 2.97 MiB | **7.91 MiB** | **15.82 MiB** | 31.64 MiB |
| **1440p** (2560×1440) | 3.69M | 5.27 MiB | 14.06 MiB | 28.13 MiB | 56.25 MiB |
| **4K** (3840×2160) | 8.29M | 11.87 MiB | **31.64 MiB** | **63.28 MiB** | 126.56 MiB |
| **8K** (7680×4320) | 33.18M | 47.46 MiB | 126.56 MiB | 253.13 MiB | 506.25 MiB |

### Five-Layer Simultaneous Buffer Footprint (RGBA8, excluding GPU textures/decoder internals)
- **5 active layers + 8-frame prefetch queue/layer (`40` + `5` = `45` frames):**
  - 720p: **158 MiB** | 1080p: **356 MiB** | 1440p: **633 MiB** | 4K: **1.42 GiB** | 8K: **5.70 GiB**
- **Current Octavius worst-case overlapping CPU caches (NO single coordinated budget!):**
  - `FrameCache`: 128 MiB + `AudioClipReuseCache`: 128 MiB + `AudioSession` windows: 96 MiB + `DECODED_AUDIO_CACHE`: 128 MiB (no pressure hook!) + `GStreamer` `memo`+`still_memo`: 128 MiB/provider + `TemporalFrameCache`: **64 frames unbounded bytes (~506 MiB @ 1080p / ~2.03 GiB @ 4K)** + `VideoProvider::cache`: **32 frames unbounded bytes (~253 MiB @ 1080p / ~1.01 GiB @ 4K)** + GPU `last_good_media` (256 MiB) + `texture_pool` (64 MiB) + `mask-intel` `FrameCache` (64 MiB).
  - **Key finding:** On **8 GB RAM** (only **1.1–1.6 GiB free** during dev, ~2.5–3.5 GiB free on a clean boot), Octavius's *uncoordinated* per-subsystem caps already exceed the safe working set — **not** because of one huge leak, but because 10+ independent caches don't share one budget.

### Safe Full-Frame RGBA8 Buffer Budgets by System RAM Class

| System Class | RAM | Realistic App Budget | Safe RGBA8 Frame Pool (@1080p / @4K) | Concurrency Policy |
|---|---|---|---|---|
| **A — Low-resource** (i5-10300H dev host) | 8 GB | **1.0–1.8 GiB** (pressure-adaptive; leave ≥1.5 GiB free OS headroom) | 24–48 @1080p (~190–380 MiB) / 6–12 @4K (~190–380 MiB) | Max 2 active SW decode workers (≤4 threads total), queue depth 2–4, half-res preview default for 4K |
| **B — Mainstream** (6–8C) | 16 GB | **3.0–5.0 GiB** | 64–128 @1080p / 16–32 @4K | 4–6 decode workers, queue depth 4–6 |
| **C — Workstation** (12–24C) | 32–64 GB | **6.0–10.0 GiB** (32 GB) / **10.0–18.0 GiB** (64 GB) | 128–256 @1080p / 32–64 @4K | 8–12 decode workers, queue depth 6–8, persistent VRAM textures |
| **D — Unified memory** (ARM64) | 16–64 GB shared | Same total pool (CPU+GPU share physical DRAM!) | Avoid duplicate CPU+GPU copies; share via unified memory ring | Cap combined CPU+GPU residency as **one** budget |

### Hardware Principles Audit Matrix (Source vs Target)

| Opportunity | Hardware Principle | Current Violation | Impact | Risk |
|---|---|---|---|---|
| **Single `CommandEncoder` + `queue.submit()` + `StagingBelt`/UBO ring** | GPU command batching, fence/barrier amortization | 1 encoder + 1 submit per pass; fresh UBO/bind group per draw | **High** | Low |
| **Buffer recycling (`WindowQueue::recycle`, `Arc<[u8]>`, `ReadbackRing` for canonical, FP16 pool return)** | Arena/pool reuse, zero-fill & TLB/page-fault avoidance | Dead `recycle()`; zero-fill before overwrite; 6–8 copies/frame | **High** | Low |
| **Planar NV12/YUV420P decode -> GPU shader conversion** | Memory bandwidth reduction (**2.67× smaller** pipe/RAM/PCIe payload) | Always converts to RGBA8 on CPU/child before pipe/upload | **High** | Medium |
| **Unified Timeline-Aware Streaming & Byte-Budgeted Pool** | Cache residency, working-set locality, hysteresis backpressure | 10+ independent caches; count-only caps on `TemporalFrameCache`/`VideoProvider` | **High** | Medium |
| **Incremental Render Graph + Text/Matte Caches** | Temporal coherence, eliminate redundant CPU setup | Rebuilds graph, topo-sort, text raster, matte upload every frame | **High** | Low–Med |
| **Eliminate lockstep export & ignore-`accel` bug** | Pipeline overlap (decode ‖ render ‖ encode) + HW fixed-function NVENC | Single-thread loop blocking on 64 KiB pipe; `libx264 ultrafast` | **High** | Low–Med |
| **Interval-indexed timeline + SoA active-clip metadata** | Spatial/temporal locality, avoid O(N) pointer-chase per frame | Linear scan of all clips in `EvaluationEngine::evaluate_inner` | **Medium** | Low |
| **Rayon + portable SIMD (or GPU compute) for CPU compositor/effects** | Data-level parallelism (AVX2/NEON) + ILP | Zero SIMD; serial scalar `f64` `composite_clip`; 42× `Vec<f32>` allocs | **Medium–High** | Medium |
| **GPU compute shaders (wgpu) for separable blur / color / blend** | Shared/workgroup memory, coalescing, fewer RT transitions | Zero compute shaders; fullscreen render passes only | **Medium** | Medium–High |
| **Full rewrite / lock-free mega-cache / vendor-only CUDA interop** | Diminishing returns vs maintenance risk | Not justified before fixing structural wastes above | Low–Med | **High** |

*(Note: Full SoA conversion is high-value for hot timeline interval queries and audio sample buffers, neutral/unnecessary for infrequent project JSON edits. Portable SIMD should target `std::is_x86_feature_detected!("avx2")` / NEON or `wide` crate only for verified CPU fallback kernels — not AVX-512 assumptions.)*

---

## 6. Game-Engine-Inspired Timeline-Aware Streaming & Adaptive Resource Architecture

Octavius **already contains the seeds** of this architecture (`WarmRequestQueue`, `allocate_cursor_slots`, `AudioSession` 5 s windowing, `request_memory_admission`, `texture_pool`, `ReadbackRing`). It does **not** need a rewrite — it needs **unification and explicit ownership**.

```mermaid
flowchart LR
    CAT["Project Asset Catalogue\n(immutable metadata, GOP index, codecs)"] --> PLAN["Timeline-Aware Resource Planner\n(interval index, playhead, velocity, direction)"]
    CAP["Hardware Capability & Pressure Controller\n(sysinfo RAM, cores, VRAM, hysteresis tiers:\nNormal -> Elevated -> Critical)"] --> PLAN
    PLAN --> ACT["ACTIVE\n(current frame + live layers,\npinned, never evictable)"]
    PLAN --> PRE["PREFETCHED\n(next GOP/clip boundary, bounded queue,\ncancelled on seek generation bump)"]
    PLAN --> INA["INACTIVE\n(metadata + optional cheap decoder handle;\nframes & GPU surfaces released)"]
    ACT & PRE --> MGR["Coordinated Budget Ledger\n(Shared byte caps across CPU frames,\ndecoder contexts, GPU textures, audio windows)"]
    MGR --> POL1["Playback Policy\n(deadline-driven, drop obsolete, LOD/proxy)"]
    MGR --> POL2["Export Policy\n(completion-driven, bounded streaming,\nzero frame drop / zero quality loss)"]
```

### Direct Design Decisions
1. **Can Octavius run without loading all project media into RAM?** **Yes** — and the **only** current violation on the main path is `SourceKind::Whole` in export audio (`audio/src/lib.rs:233-252,1845-1850`), image-sequence/legacy `job.rs` frame accumulation, and uncoordinated cache caps.
2. **Decoder residency ≠ decoded-frame residency:** Keep a small bounded LRU of **decoder contexts** (avoiding costly FFmpeg/GStreamer re-init & `media_identity` SHA-256) separately from **decoded frame buffers** (tightly pooled, recycled immediately after render).
3. **Adaptive LOD (never affecting export):**
   - Thumbnails: tiny pre-scaled cached strip (not 1920×1080 `toDataURL("image/png")` as in `project-panel.tsx:881`).
   - Scrubbing: half/quarter-res keyframe-snapped preview (`raster_scale <= 0.5`).
   - Live playback under pressure: dynamic `raster_scale` + proxy media (with hysteresis: step down after N missed deadlines, step up only after sustained headroom).
   - Paused inspection: full-res async refinement. Export: **strictly requested quality, deterministic, completion-driven**.
4. **Priority-aware eviction (replacing pure FIFO/count-only caches):**
   $$\text{evict\_score}(r) = \frac{\text{recreate\_cost}(r) \cdot \text{reuse\_prob}(r)}{\text{bytes}(r) \cdot (1 + \text{timeline\_dist}(r))}$$
   Pinned/in-flight resources (`refcount > 0` or Active) are **never** evictable.
5. **Memory-pressure controller with hysteresis** (extend existing `request_memory_admission` + `current_pressure_tier()` to ALL caches including `TemporalFrameCache`, `VideoProvider::cache`, `DECODED_AUDIO_CACHE`, `GStreamer` `memo`/`still_memo`, and GPU FP16 pool):
   - *Tier 1 (Elevated, e.g. >70% app budget or <1.5 GiB free OS RAM):* shrink prefetch window, stop speculative warming, halve `texture_pool` / `AudioClipReuseCache`.
   - *Tier 2 (Critical, e.g. >85% app budget or <800 MiB free OS RAM):* cancel pending prefetch, evict inactive decoder contexts & distant frames, drop `raster_scale` on preview, cap background decode concurrency to 1–2.
   - *Recovery:* require headroom back below `threshold - 10%` for ≥2 s before ramping back up (zero oscillation).

---

## 7. Exact Isolation Experiment Plan (Experiments 1–5)

Run when ≥3–4 GiB free RAM is available (close heavy browser/IDE apps first) using existing fixtures under `docs/performance-investigation/OCTAVIUS_FULL_STRESS_TEST/` (without modifying production code):

| Exp | Isolates | Existing Tool / Gap | Command / Minimal Harness |
|---|---|---|---|
| **1** | Renderer only (preloaded frames, no decode) | **Gap:** `renderer_probe.rs` has no multi-layer preloaded mode | Add a small `examples/` bench feeding pre-allocated `Arc<StaticFrameProvider>` (1, 2, 5 layers; 720p/1080p; raw vs effects vs masks) into (a) `render_monitor_with_providers`, (b) hoisted `PreviewRenderContext` CPU, (c) `PreviewRenderContext` GPU RGBA8 & FP16; capture p50/p95/p99/max + alloc bytes. |
| **2** | Decoder only (1, 2, 5 streams, sequential & seek) | **Exists:** `decode_stress.rs` | `cargo run --release -p ner-decoder --example decode_stress -- --media <fixture_720p30.mp4> --streams 1 --frames 120 --seeks 0` (repeat `--streams 2`, `--streams 5`, and `fixture_1080p60`). Add `GStreamerVideoProvider` variant to compare directly vs `StreamingVideoProvider`. |
| **3** | Complete Rust media pipeline (no Tauri/WebView2) | **Exists:** `cinematic_pipeline.rs` | `cargo run --release -p octavius-playback --example cinematic_pipeline -- --project <project-4h.json> --media <fixture.mp4> --assets 16 --frames 60 --profile-stages` (separates `project_to_state`, `no_media`, and `full`!). Also compare directly against `PreviewRenderContext::render_preview_cancellable_with_state`. |
| **4** | Full desktop Tauri + WebView2 playback | **Gap:** add timestamp join | Run desktop app with `OCTAVIUS_PERF=1` comparing **default ORPV v2** vs **`OCTAVIUS_NATIVE_PREVIEW_SURFACE=1`**, capturing: clock tick -> render start/end -> readback -> ORPV send -> `fetched` -> `ack` -> `rAF` paint. |
| **5** | Resource lifecycle / leak / plateau | **Partially exists:** `cinematic_pipeline.rs` prints WS/private/handles | Loop warm-up (30f) -> steady-state (120f) -> drop providers + `clear_decoded_cache()` -> wait 2 s -> repeat ×3; track WS, private bytes, handles, child PIDs, VRAM (via DXGI / `nvidia-smi`). |

---

## 8. Prioritized Implementation Roadmap & Final Decisions

### Phase 0 — Immediate Low-Risk, High-Signal Fixes (1–3 days)
1. Fix `streaming/canonical.rs:65-68` busy-spin; fix `renderer/src/timeline/effects.rs:328-336` unconditional `"extract"` clone; gate per-frame `[GRAPH_BUILT]`/`[GRAPH_EXEC]`/`[FX_STACK]` `info!` logs behind `debug!`/`trace!`.
2. Fix `webgpu-preview-state.ts:107-121` equality check (stop per-frame React re-render storm) and `file-preview.tsx:47` `URL.createObjectURL` leak.
3. Fix `DECODED_AUDIO_CACHE` to hold `Arc<DecodedAudioData>` (zero deep clones), wire `clear_decoded_cache()` on project close, and register pressure reclaimers for `TemporalFrameCache` (add byte cap!) and `VideoProvider::cache` (add byte cap!).
4. Fix `audio_session.rs:573-582` callback mutex when `record_perf` is on; fix `frame_cache.rs:582-596` ghost ranges & `.floor()` vs `.round()` mismatch; fix `VideoProvider` fallback dims/`-vf scale`/`last_pts_ms`; drain `stderr` on background thread in `muxer/src/lib.rs:552,659,1061`.
5. Fix `muxer/src/profiles.rs:518-608` to honor `EncodeOptions.accel` (NVENC/QSV/AMF opt-in with safe SW fallback) and tighten `validate.rs:136,169` audio duration tolerance.

### Phase 1 — High-Impact Structural Corrections (1–2 weeks)
1. **Batch GPU frame into 1 `CommandEncoder` + 1 `queue.submit()`** + ring/arena UBOs + return FP16 textures to `texture_pool` + route `readback_canonical` through `ReadbackRing` + `LoadOp::Clear` for `placed_seed` + drop redundant pre-effect copy pass.
2. **Eliminate redundant full-frame copies**: re-enable `WindowQueue::recycle` (`gstreamer_provider.rs:519`), share immutable `Arc<[u8]>`/`Bytes` from decoder through cache -> tap -> ORPV, release `FrameStream::inner` lock before memcpy/send, raise/dynamically size `DELIVERY_INFLIGHT_GATE_BYTES` for 1080p+.
3. **Eliminate export `SourceKind::Whole` RAM blowup**: lazy `SourceReader` opening + bounded streaming FFmpeg pipe chunk reader for non-Symphonia audio; stream image-sequence output per frame.
4. **Add bounded text/glyph texture cache, persistent `matte_textures` keyed by revision/frame, and cached render-graph topology** keyed by active clip set + effect/layer revision.

### Phase 2 — Medium-Term Pipeline & Portability Upgrades (2–4 weeks)
1. **Planar NV12/YUV420P decode -> GPU shader conversion** (2.67× lower memory/pipe/PCIe bandwidth on both FFmpeg and GStreamer).
2. **Unified `ResourceBudget` controller** (using `sysinfo 0.40.3` already in `Cargo.lock`!) coordinating all CPU/GPU/decoder caches with hysteresis tiers (Classes A–D).
3. **Interval-indexed timeline lookup** in `ner-evaluation` + **bounded overlap pipeline** for export (decode thread -> render -> bounded encode queue -> ffmpeg) + evaluate `OCTAVIUS_NATIVE_PREVIEW_SURFACE` as default/toggle for zero-readback playback.

### Direct Answers to Final Decision Questions
- **Is the current architecture fundamentally inefficient?** **Yes, at the integration and resource-lifecycle level** (per-pass GPU submits, 6–8× frame copies, uncoordinated caches, per-frame rebuilds, lockstep FFmpeg raw-RGBA pipes, upfront whole-file audio export decode) — **not** because Tauri or Rust itself is slow.
- **Is a complete architectural redesign justified?** **No.** The core building blocks (`PreviewRenderContext`, `SharedGpuDevice`, `ReadbackRing`, `texture_pool`, `WarmRequestQueue`, `allocate_cursor_slots`, `AudioSession`, `preview_surface`) already exist. Connecting, batching, pooling, and unifying them delivers far higher ROI than a rewrite.
- **What is the smallest high-impact change to implement first?** (1) Stop benchmarking `render_monitor_with_providers` as a proxy for live playback (or hoist its `project_to_state`/`FontStore`/`TimelineRenderer`), (2) batch GPU commands into **one `CommandEncoder` + `queue.submit()` per frame** + return FP16 intermediates to `texture_pool`, and (3) fix export `SourceKind::Whole` upfront RAM decode & re-enable `WindowQueue::recycle`.
- **Unnecessary complexity to avoid right now:** Lock-free global caches, AVX-512 codepaths, vendor-locked CUDA-only pipelines, replacing Tauri/WebView2 before measuring Experiment 4 against `OCTAVIUS_NATIVE_PREVIEW_SURFACE=1`.

---

## 9. External / Lockfile-Verified Facts (Separated from Local Code Facts)

1. **`wgpu 0.19.4` on DX12:** Each `queue.submit()` maps to `ExecuteCommandLists` with fence increments, internal locks, and defensive resource-state barriers; best practice is batching frame uploads (via `StagingBelt`), passes, and copies into **one `CommandEncoder` and one `queue.submit()` per frame**, and atlasing small textures to avoid 256-byte `D3D12_TEXTURE_DATA_PITCH_ALIGNMENT` waste.
2. **WebView2 `CreateSharedBuffer` / `PostSharedBufferToScript`:** Eliminates host↔renderer IPC serialization copies, **but is CPU shared memory (`CreateFileMapping`), NOT GPU interop**. Feeding it into WebGPU `device.queue.writeTexture` still incurs a CPU→GPU upload copy plus 256-byte `bytesPerRow` alignment padding. True zero-copy requires native DXGI/D3D11/D3D12 surface sharing (like the repo's opt-in `preview_surface/mod.rs` child HWND).
3. **FFmpeg `rawvideo rgba` pipe vs `yuv420p` + `d3d11va hwdownload`:** `rgba` (4 B/px = **497.7 MB/s @ 1080p60**, **1.98 GB/s @ 4K60**) moves **2.67× more data** than `yuv420p` (1.5 B/px = **186.6 MB/s @ 1080p60**, **746 MB/s @ 4K60**) and forces CPU `swscale` conversion before writing the pipe.

---

## 10. Coverage & Blind-Spot Audit (Source-Only Ledger)

Total scanned across repo (excluding `target/`, `node_modules/`, `.git/`, `dist/`, `build/`, `docs/`, `specs/`, `.next*`, `out/`):
- **3,253 files / 1,694,741 LOC** (`1,500,793` prod + `193,948` test).
- **`731,758` LOC (43.2%)** is `rust/engine/crates/rnnoise` (weight tables, out of hot media path).
- **Primary audited hot-path partitions (696,122 LOC across 5 parallel sub-audits + direct parent verification):**
  1. Decoder & Media Ingestion (`ner-decoder` 22,861, `octavius-media` 3,235, `craft-media` 35,444 = **61,540 LOC**) — *all core decoder/streaming/gstreamer/ffmpeg paths read; `craft-media` confirmed demuxer-only via `Cargo.toml`/`lib.rs`.*
  2. Renderer, GPU, Render-Graph, Eval, Effects, Color, Mask-Intel, Curves (**141,854 LOC**) — *all pipeline/executor/passes/composite/fp16/canonical/readback/cache paths read; WGSL shader bodies, `transitions.rs`, `lumetri.rs`, SAM2/ORT internals not read line-by-line.*
  3. Playback, Preview Cache, Audio, App, Format, Core (**143,680 LOC**) — *`scene/rendering.rs`, `projection.rs`, `context.rs`, `warming.rs`, `frame_cache.rs`, `audio_session.rs` key sections, `audio_sink.rs`, `ner-audio` cache/`SourceReader`, `preview-cache` store/reader/table/key read; `octavius-core` (except `history.rs`) and most `octavius-app` command wrappers pattern-scanned only.*
  4. Export Pipeline (`ner-runtime`, `ner-encoder`, `ner-muxer`, `ner-snapshot`, `ner-protocol`, `ner-preflight` = **31,429 LOC**) — *`encoder` and `snapshot` 100% read; `pipeline.rs`, `job.rs`, `bake_job.rs`, `package_job.rs`, `muxer/lib.rs`, `profiles.rs`, `rate_control.rs`, `validate.rs`, `preflight/validator.rs` read.*
  5. Tauri Shell & Frontend (`apps/desktop/src-tauri` 116,355, `apps/editor-ui/src` 201,264 = **317,619 LOC**) — *all preview delivery (`frame_stream.rs`, `delivery.rs`, `preview_surface/mod.rs`, `playback_clock.rs`, `commands/{preview,preview_stream,source_stream,playback,dispatch,project,audio}.rs`, `webgpu-preview-canvas.tsx`, `webgpu-preview-state.ts`, `preview-blit-renderers.ts`, `native-preview.ts`, `native-playhead-anchor.ts`, `audio-data-loader.ts`, `audio-waveform.tsx`) audited; `browser/**`, `ai/**`, `engine-core/reducer.ts`, and non-preview UI panels not read line-by-line.*
- **Excluded / out-of-scope:** `rnnoise` (731,758), `craft-audio` (60,183), `octavius-vcs` (49,312), `rust/vendor` (15,272), `soundcraft-dsp` (11,465), `octavius-clipping` (6,268), `octavius-captions` (5,484), `craft-xml` (3,116), `ner-forensic` (3,007), `octavius-audio-lab-core` (1,734), `apps/editor-ui/tests` (67,412), `rust/export/tests` (21,405), `tools/`, `power-word-detection/`, `connector/`, `scripts/`, `verify/`.
- **Why runtime latencies remain `INCONCLUSIVE` numerically:** Experiments 1–5 were not executed in this turn (no prebuilt `.exe` binaries + 1.12–1.57 GiB free RAM). No synthetic or guessed latency numbers are reported.

If you want, I can start with **Phase 0** (targeted, low-risk fixes with before/after verification tests) once you confirm which items to prioritize, or prepare the standalone Experiment 1/4/5 benchmark harness.