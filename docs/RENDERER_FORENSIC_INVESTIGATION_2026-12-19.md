# Independent Forensic Rendering Engine Investigation

- **Date:** 2026-12-19
- **Branch / HEAD:** `production-readiness` / `55862c6bb97c53a12a995bbd117d3742565d9480`
- **Mode:** read-only. No source modified, no dependency added, no Git operation performed.
- **Evidence rules:** PROVEN / PARTIALLY PROVEN / UNPROVEN / CONTRADICTED / MISSING / NOT APPLICABLE.
  Prior EO10.5 reports were not used as evidence; every claim below cites source or this session's runtime logs.

## 0. Direct answer

**Is a complete rendering-engine rewrite necessary: NO.**

The engine is a real, coherent, GPU-first NLE renderer: a pure renderer-agnostic DAG per
frame, a single warm wgpu device, a GPU executor with pipeline caching, pooled textures and
bounded readback, a canonical frame contract shared by preview, cache and export, and a
presentation path that avoids readback/IPC/upload. Its measured GPU work is milliseconds.
The serious limits are **precision at the 8-bit working format and the 8-bit decoder
transport**, plus media-acquisition latency outside the renderer - all addressable
incrementally. The rewrite decision criteria (§13) are not met.

## 1. Baseline

| Item | Value |
|---|---|
| Branch / HEAD | `production-readiness` / `55862c6bb` |
| Working tree | clean except untracked build artifacts and audit media |
| Renderer crates | `renderer`, `gpu`, `render-graph`, `evaluation`, `color`, plus `octavius-preview-cache` and `preview_render` in the shell |
| Active GPU backend | wgpu on Vulkan/DX12 (log: Vulkan adapter warnings, `wgpu_hal::vulkan`) |
| Empty crates | `h264-backend/` and `h264enc/` contain **no files at all** - dead scaffolding |

## 2. Actual architecture and call graph

```
timeline state (octavius-playback::scene::ProjectState)
  -> EvaluationEngine::evaluate(ProjectState, FrameContext) -> EvaluatedFrame      [evaluation]
  -> RenderGraphBuilder::build(&EvaluatedFrame, w, h, bg, color_space)             [render-graph]
        pure DAG: Media/Copy/SolidColor/Shape/Transform/Crop/Masks/Effects/
        Transition/Composite/Grading/Text ... renderer-agnostic, serializable
  -> RenderPipeline (renderer/pipeline.rs)                                         [renderer]
        SharedGpuDevice (one warm wgpu device, single-flight init)
        -> GPU backend: RenderGraphExecutor::execute(graph)                        [gpu]
             node dispatch -> pipelines (lazy, cached) -> textures (pooled)
             -> final texture -> readback ring -> RenderedFrame{rgba, texture}
        -> CPU backend: timeline/composite + effects + text raster (fallback)
  -> Output: RenderedFrame (packed RGBA8, sRGB, straight alpha)
        -> PreviewRing -> delivery -> native surface (GPU blit) | ORPV/WebView
        -> preview cache bake worker -> H.264/FFV1 segment -> store
        -> export encoder (encode_canonical_frame)
```

Evidence: `render-graph/src/types.rs:5-36` (one graph per evaluated frame, DAG, "no GPU
handles"), `render-graph/src/builder.rs:24-44` (zero-information-loss mapping, typed errors),
`renderer/src/pipeline.rs:41-85` (single shared warm device), `gpu/src/executor/core.rs:5-96`
(executor state: shader cache, readback ring, per-effect pipeline maps, texture pool),
`renderer/src/frame.rs:1-8` (output encoding).

## 3. Subsystem findings

### 3.1 Render graph - PROVEN, KEEP
- Pure data DAG; no GPU handles; serializable for forensics (`types.rs:5-10`).
- Transition correctness is explicit: BETWEEN requires two real clip inputs, never a
  placeholder; edge transitions use opaque black (`builder.rs:86-100`).
- Validation module (`validate.rs`, 15.8 KB) and a graph cache exist (`cache.rs`,
  `transition_cache.rs`).

### 3.2 GPU executor - PROVEN, KEEP / IMPROVE
- Single `GpuDevice`; per-node execution with lazy pipeline creation and per-effect pipeline
  maps (`core.rs:17-95`).
- Texture pool (`core.rs:84`), last-good-media LRU with a 256 MiB budget and 8 entries
  (`resource_budget.rs:19-32`), bounded 4-slot readback ring (`readback_ring.rs:30-36`).
- Resource admission/accounting is integrated with `ner_protocol::resource_pressure`.

### 3.3 Precision - CONTRADICTED for high-bit-depth claims
- Production GPU working format is **`Rgba8UnormSrgb`** (`canonical.rs:156`); `Rgba16Float`
  exists as an alternate path (`canonical.rs:174`).
- Every render target in the main passes is `Rgba8UnormSrgb` (`executor/passes.rs:69,317,433`;
  `executor/transitions.rs:1760`).
- Compositing does blend math in linear space only because wgpu auto-converts
  sRGB->linear on sample and linear->sRGB on store (`shaders/composite.rs:1-8`) - the
  intermediate is still quantized to 8 bits per pass.
- Grading operates on display values (byte space) by design (`shaders/grading.rs:7-9`).
- Decoder transport is RGBA8 (`decoder/src/frame.rs:73-91`).
- Text is rasterized on an 8-bit CPU canvas (`evaluation/src/text_renderer/pipeline.rs:25-35`).
- Net: the canonical contract can express `Rgba16Float` linear working pixels, but the
  production pipeline is 8-bit sRGB from decoder to presentation.

### 3.4 Typography - PROVEN, KEEP / IMPROVE
- Skia CPU paint backend: rustybuzz shapes glyphs, ttf-parser resolves variation axes,
  Skia rasterizes into a reusable CPU surface (`skia_paint.rs:1-4`).
- The quality gain over the legacy `ab_glyph` pipeline comes from Skia's rasterizer
  (anti-aliasing, hinting-free vector coverage, variable-font instances), with the legacy
  path still selectable via `NER_TEXT_BACKEND=legacy`.
- Supersampling is available but **defaults to 1.0** (`core.rs:86-94`, `NER_RASTER_SCALE`);
  text edges are therefore 8-bit and not supersampled by default.

### 3.5 Compositing - PROVEN, KEEP / IMPROVE
- Multilayer source-over plus 15+ blend modes in WGSL (`shaders/composite.rs:1-8`).
- Mask accumulation uses UNION (max) coverage to avoid intersecting chained masks
  (`executor/composite.rs:41-44`), with straight vs premultiplied output chosen per consumer
  (`composite.rs:11-14`).

### 3.6 Masks - PROVEN, KEEP / IMPROVE
- Mask coverage in a dedicated shader; matte textures `R8Unorm`/`R16Float`
  (`executor/matte_texture.rs:92-93`); fail-policy for missing matte frames.
- Temporal consistency of feathered masks is unverified.

### 3.7 Colour - PROVEN, KEEP / IMPROVE
- Global grading is a faithful WGSL port of the browser reference with the same uniform
  order (`shaders/grading.rs:1-9`).
- HDR tone mapping is absent; HDR metadata is not probed (`decoder/src/frame.rs:80`).

### 3.8 Effects and extensibility - PROVEN, KEEP
- Per-effect WGSL modules (`gpu/src/shaders/effects.rs`, `executor/effects/shader.rs`),
  pipeline cache per effect kind, CPU fallbacks in `renderer/src/effects/*`.
- `feature_registry.rs` validates caption `details` against a canonical registry.
- Third-party plugin ABI: **MISSING** (in-tree effects only).

### 3.9 Presentation - PROVEN, KEEP
- Native surface: no GPU->CPU readback, no IPC, no WebView upload - a GPU->GPU blit
  (`surface.rs:1-12`). Replace blend and linear sampler (`surface/blit.rs:60-105`).
- ORPV/WebView fallback remains for non-presented frames.

### 3.10 Parallelism - PROVEN
- Rayon row-level parallelism in the CPU composite path (`renderer/src/parallel.rs:1-10`).
- GPU path: one command encoder per frame; parallelism is GPU-internal.

## 4. GPU technology assessment

| Choice | Assessment |
|---|---|
| wgpu + WGSL | **KEEP.** Cross-platform, Vulkan/DX12 backends, mature in this codebase, shaders already extensive. No demonstrated limitation that another API fixes. |
| `Rgba8UnormSrgb` working textures | **IMPROVE.** Promote the existing `Rgba16Float` path for precision profiles. |
| Texture pooling / readback ring | **KEEP.** Bounded and pressure-aware. |
| Shader/pipeline caching | **KEEP.** First-use compile measured p50 ~4 ms, max ~1.06 s. |
| Single warm device | **KEEP.** Avoids duplicate 1.6-3 s device init. |

## 5. Precision-loss chain (irreversible reductions)

1. **Decoder**: >8-bit YUV -> RGBA8 (`decoder/src/frame.rs:73-91`). Loss for 10/12/16-bit sources.
2. **Each GPU pass**: f32 math -> 8-bit sRGB store (`passes.rs:69`). Repeated quantization per effect/transition/composite.
3. **Text raster**: 8-bit CPU canvas -> 8-bit texture.
4. **Output**: RGBA8 sRGB straight alpha (`renderer/src/frame.rs:1-8`).
5. **Cache**: H.264 crf18 8-bit 4:2:0 (`codec.rs:51-62`) unless FFV1.
6. **Export**: `to_rgba8_srgb_straight` -> encoder (`encoder/src/lib.rs:112-136`).

The quality ceiling therefore comes from the **central 8-bit working representation**, which
affects typography, masks, effects, transitions and grading uniformly (possibility 3 from the
brief) - but it is correctable incrementally because the canonical contract and an f16
texture path already exist.

## 6. Performance - measured

From the instrumented session 2026-12-19 16:29 (log `app-20261219-162935.log`):

| Measure | Result |
|---|---|
| `NODE_TIMING` Media | n=3, p50 **5003 ms**, max 6075 ms |
| `NODE_TIMING` Composite | n=14, p50 1 ms, max 49 ms |
| `NODE_TIMING` Transform / Output / SolidColor | p50 0-2 ms |
| `gpu_execute_ms` | n=14, p50 **14 ms**, max 6094 ms (stalled media) |
| Pipeline first-use compile | n=6, p50 4 ms, max 1065 ms |
| `render_frame.done` | n=45, p50 18.3 ms, p95 88.6 ms, max 6.10 s |
| `fast_path.presented` | n=1716, p50 **4.26 ms**, p95 8.30 ms, max 14.68 ms |
| Still decode | 5.0 / 6.07 s |
| Waveform generation | 11.21 s first window |

**Bottleneck analysis:** GPU graph execution is not the bottleneck (p50 14 ms). The dominant
costs are media acquisition (5 s still deadline), waveform generation (11 s), and text/audio
preparation. The renderer can meet frame deadlines; the surrounding media work cannot.

## 7. Preview / pre-bake / export consistency

- All three use `ner_renderer::RenderPipeline` (the `[GRAPH_BUILT]`/`[PIPELINE]` lines come
  from that module in both preview and export runs).
- Preview consumes `RenderedFrame` (RGBA8 sRGB straight); export converts at the encoder
  boundary with exact-rational timestamps (`renderer/src/frame.rs:52-67`).
- Pixel equivalence between preview and export for the same timeline frame: **UNPROVEN**
  (no comparison test found).
- Determinism of repeated GPU renders: **UNPROVEN** (no frame-hash test found).
- Cache reuse during export: **MISSING** (see the companion reports).

## 8. Architectural debt inventory

| Item | Classification | Evidence |
|---|---|---|
| `h264-backend/`, `h264enc/` empty crates | **REMOVE** | directories contain no files |
| `capabilities` crate stub | **CONSOLIDATE** | `capabilities/src/lib.rs:78-84` returns empty hardware lists |
| Renderer vendor transitions + GPU transitions + CPU fallbacks | **KEEP (by design)** | CPU fallback is required; duplication is a renderer/executor split, not a dead path |
| GStreamer + FFmpeg decode split | **KEEP** | distinct responsibilities (preview windows vs stills/export/audio) |
| Preview cache + still memo + last-good-media + readback ring | **KEEP** | distinct caches with distinct scopes |
| `Rgba8UnormSrgb` as sole production working format | **IMPROVE** | f16 path exists |
| 8-bit text raster | **IMPROVE** | `pipeline.rs:25-35` |

## 9. Alternatives

| Criterion | A. Retain + correct | B. Refactor core | C. Replace subsystems | D. Rewrite |
|---|---|---|---|---|
| Visual quality potential | High after f16 promotion | High | High | High |
| Performance potential | High (GPU already fast) | High | High | Unknown |
| Reliability | Proven structure | Medium risk | Medium risk | High risk |
| Extensibility | Good (effect modules) | Good | Good | Unproven |
| Determinism | Needs testing | Needs testing | Needs testing | Needs testing |
| Media compatibility | Decoder-limited, not renderer | same | same | same |
| Development complexity | Low | Medium | Medium | Very high |
| Migration risk | None | Medium | Medium | Severe |
| Hardware fit (8 GB / GTX 1650) | Good | Good | Good | Unknown |
| Maintenance | Good | Good | Good | New burden |
| Preserve existing effects | Yes | Yes | Mostly | No guarantee |

**Recommendation: A, with targeted C for media acquisition and source development.**
Promote the existing f16 working path for precision profiles; do not replace wgpu, the graph,
or the executor.

## 10. Rewrite decision criteria - evaluation

1. Fundamental limitations, not incomplete features - **PARTIALLY**: 8-bit working format is
   a real limitation but a precision setting, not a structural dead end.
2. Affects essential professional requirements - **YES** for quality-critical work.
3. Incremental correction cannot resolve them - **NO**: the f16 texture path, canonical
   contract and profile system already exist.
4. Replacement has demonstrable advantage - **NO** evidence.
5. Migration feasible without unacceptable loss - not attempted; a rewrite would risk the
   entire effect/transition library.
6. Maintainable within hardware/engineering constraints - a rewrite is the worse option.

**Conclusion: rewrite criteria are NOT met. Decision: KEEP + REFACTOR (precision/profile
plumbing), PARTIALLY REPLACE only the still-acquisition subsystem.**

## 11. Target architecture (changes only)

```
decoder (16-bit-capable transport) -> CanonicalFrame
   -> RenderGraph (unchanged pure DAG)
   -> RenderGraphExecutor
        precision profile: Rgba8UnormSrgb (fast) | Rgba16Float (quality)
        text raster at profile precision
        pooled textures per format
   -> RenderedFrame (declared precision) -> ring -> presentation
   -> cache profile: proxy (H.264) | lossless (FFV1)
   -> export: re-render by default; reuse only lossless, key-matched, full-res artifacts
```

## 12. Implementation sequence and acceptance

| WP | Work | Acceptance |
|---|---|---|
| 1 | Precision profile plumbing (f16 working format selectable per render profile) | A 10-bit gradient through 5 chained effects shows no 8-bit banding at the f16 profile; 8-bit fast profile byte-identical to today |
| 2 | Text raster at profile precision | Text edge PSNR vs reference improves; no regression in the fast profile |
| 3 | Decoder transport to >8-bit | 10-bit source round-trip preserves >8-bit samples (histogram/band count test) |
| 4 | Pass fusion / intermediate reduction | Same pixels, fewer render targets, measured GPU time not worse |
| 5 | Preview/export pixel-equivalence harness | Frame hash equality for a fixed project across preview and export at the same profile |
| 6 | Determinism harness | Repeated identical renders produce identical hashes |
| 7 | Still-acquisition observability | Timeout cause visible (already instrumented) |
| 8 | Source-development stage (RAW) | Deferred until RAW scope is authorised |

## 13. Unresolved questions

1. Exact visual impact of per-pass 8-bit quantization (needs the precision harness).
2. GPU determinism across runs on the GTX 1650.
3. Cost of f16 textures on the target GPU (bandwidth/memory).
4. Whether text quality would improve from supersampling by default (2.0) or from f16 upload.
5. Pixel equality of preview vs export.
6. Temporal mask consistency.
7. Whether effect-pass fusion is feasible given the graph structure.

VERDICT: PASS - independent reconstruction complete; NO complete rewrite; KEEP the renderer architecture, IMPROVE precision profiles, PARTIALLY REPLACE media acquisition.
