# EO10.5 Addendum - Professional Media Compatibility and Cross-System Architecture Audit

- **Date:** 2026-12-19
- **Branch / HEAD:** `production-readiness` / `55862c6bb` (read-only; no source modified, no Git operations)
- **Companion report:** `docs/EO10_5_PREBAKE_ARCHITECTURE_INVESTIGATION.md` (cache, pre-bake, range rendering, playback reuse)

Evidence labels: **PROVEN** (source or reproducible runtime evidence),
**PARTIALLY PROVEN**, **UNPROVEN**, **CONTRADICTED**, **MISSING**,
**UNNECESSARY**. Every claim names its source.

## 1. Executive answer to the final decision question

**Is the current architecture fundamentally capable of supporting a professional
editor across heterogeneous professional footage?**

**Yes for the format-independent core; no for professional RAW development,
high-bit-depth preservation and proxy workflows without correction.** [PROVEN/PARTIALLY]

The media layer is deliberately format-independent in design: one extension
registry that treats extensions as routing hints, FFmpeg as the decoding
arbiter, symphonia+FFmpeg for audio, GStreamer for live preview windows, and a
single canonical frame contract (`ner-color`) shared by decoder, renderer,
preview cache and export encoder. What it does *not* have is a source-development
stage for RAW, an end-to-end high-bit-depth path (every decoder hands the
renderer RGBA8), image-sequence import, or proxy/optimized-media. Those are
structural gaps to correct before claiming professional acquisition support -
not reasons to discard the core.

## 2. Layering: file -> codec -> asset -> frame -> cache -> presentation -> export

| Layer | Implementation | Evidence |
|---|---|---|
| Physical file/container | extension registry + ffmpeg demuxers | `decoder/src/formats.rs:1-45` (**PROVEN**: "an extension is a routing hint, never a permission gate"; ffmpeg is "the real arbiter") |
| Stream/codec capability | FFmpeg capability probe (decoders/encoders/muxers/filters/hwaccels, cached per build hash) | `decoder/src/ffmpeg/capabilities.rs:1-110` (**PROVEN**) |
| Media asset | project model `MediaAsset` with `asset_ref` (`asset://sha256:`), fingerprints | `preview-cache/src/deps.rs:60-94` (**PROVEN**) |
| Timeline/source representation | `octavius-playback::scene::ProjectState` -> `ExportSnapshot` | `preview-cache/src/deps.rs:1-49` (**PROVEN**) |
| Decoded media | `VideoFrame { width, height, data, pts_ms, synthetic }` - packed RGBA8 full-range opaque | `decoder/src/frame.rs:1-38` (**PROVEN**) |
| Frame contract | `CanonicalFrame` + `FrameDescriptor` in `ner-color` | `color/src/frame.rs:1-29` (**PROVEN**) |
| Processing representation | canonical working `Rgba16Float` linear premultiplied; production compatibility `Rgba8` sRGB straight | `color/src/frame.rs:11-20` (**PROVEN**) |
| Cached representation | 2 s chunk final raster, H.264 all-intra crf18 default / FFV1 lossless option | `octavius-preview-cache/src/lib.rs:1-33`, `codec.rs:1-62` (**PROVEN**) |
| Presentation | `PreviewRing` -> delivery -> native surface / ORPV | `preview_render/reader.rs:1-40` (**PROVEN**) |
| Export | `rust/export` runtime -> renderer -> `encode_canonical_frame` | `encoder/src/lib.rs:112-136` (**PROVEN**) |

**Coupling assessment:** the layers are separated by explicit contracts rather
than by format-specific render paths. One weak seam: the decoder transport is
RGBA8, so every source - regardless of bit depth or chroma - is reduced to 8-bit
gamma-encoded RGBA before the canonical layer. The metadata survives; the
precision does not. [PROVEN, `decoder/src/frame.rs:73-79`]

## 3. Professional media compatibility matrix

Status is end-to-end: import -> metadata -> decode -> timeline -> cache ->
playback -> editing -> export.

| Category | Container/demux | Decode | Bit depth / colour | Acceleration | End-to-end status |
|---|---|---|---|---|---|
| H.264/HEVC/AV1 (consumer + camera) | ffmpeg (**PROVEN**) | ffmpeg/GStreamer (**PROVEN**) | source pix_fmt probed; carried as metadata; transport RGBA8 (**PARTIALLY PROVEN**) | D3D11/D3D12 H.264 with crash-marker demotion (`decoder_policy.rs:1-44`); AV1/DComp hardware via decodebin (**PARTIALLY**) | Qualified for preview/export by existing sessions; not for full bit depth |
| ProRes / DNxHR / CineForm / XAVC / AVC-Intra | ffmpeg/gstreamer (**PROVEN** registry) | ffmpeg-backed (**PROVEN** by design; runtime unverified here) | high-bit-depth sources reduced to RGBA8 transport (**CONTRADICTED** for full precision) | software (**PROVEN**) | Architecturally supported; unqualified |
| MXF broadcast | listed + `craft-media` MXF reader/writer (**PROVEN** code) | via ffmpeg | same 8-bit transport limit | software | Partially proven |
| Camera RAW: R3D | listed as container (`formats.rs:126`) | ffmpeg demux only; REDCODE decode depends on build (**UNPROVEN**) | no RAW development stage (**MISSING**) | unknown | MISSING for a professional RAW workflow |
| Camera RAW: BRAW | explicitly absent - needs Blackmagic SDK (`formats.rs:30-45`) | none | none | none | **MISSING** |
| Camera RAW: ARRIRAW | not in registry; ffmpeg has no ARRIRAW decoder | none | none | none | **MISSING** |
| CinemaDNG (DNG stills) | image provider via ffmpeg (`image_provider.rs:20-22`) | still decode only | per ffmpeg | software | Single images only; no sequence development |
| Image sequences (EXR/DPX/TIFF/PNG) | stills supported via ffmpeg (`formats.rs:177-190`, `image_provider.rs`) | still decode (**PROVEN**) | ffmpeg-dependent | software | **Import-side sequence discovery MISSING**: `%06d` patterns exist only in the export muxer (`muxer/src/lib.rs:444-456`) |
| Audio (PCM/compressed/multichannel) | symphonia fast path + ffmpeg general path (`audio_provider.rs:14-46`) | **PROVEN** | channel count from symphonia; no explicit layout map found | software | Supported for decode; export is EO14 |

## 4. RAW and high-bit-depth architecture

- **No RAW development stage exists** [MISSING]. Searches for debayer/RAW
  development/white-balance in the Rust media path return only (a) MXF writing
  of CinemaDNG essence in `craft-media` (muxing, not development) and (b) the
  creative white-balance *grading* effect. There is no sensor -> develop ->
  editing-graph stage, and no RAW development settings in the cache key.
- **High-bit-depth is not preserved end-to-end** [CONTRADICTED]. The canonical
  contract can represent `Rgba16Float`, but the decoder bridge constructs
  `PixelFormat::Rgba8` from every backend (`decoder/src/frame.rs:73-79`). 10-bit
  HDR camera files are probed correctly (`bit_depth_from_pixel_format`,
  `types.rs:433`) and their colour tags are carried (`source.rs`), but the
  pixels reaching the renderer are 8-bit gamma-encoded.
- **Correct architecture (recommended, not implemented):** a source-development
  stage that outputs a high-precision canonical frame, caches development results
  separately from creative effects, and keeps development settings in the cache
  key. This is the minimum correction for RAW/high-bit-depth workflows.

## 5. Decoder selection and capability registry

- FFmpeg capabilities are probed dynamically per validated build identity
  (**PROVEN**, `ffmpeg/capabilities.rs`).
- GStreamer decoder elements are enumerated at runtime and logged
  (`gstreamer_provider.rs` "GStreamer decoder elements").
- The dedicated `capabilities` crate is only a **stub** for hardware decoders
  and encoders (`vec![] // Probe via ffmpeg-next at runtime`,
  `capabilities/src/lib.rs:78-84`) and its GPU format list is a hardcoded
  three-entry vector (`lib.rs:54-58`). [PARTIALLY PROVEN]
- Decoder responsibilities are split, not duplicated: GStreamer owns live
  preview windows; FFmpeg owns probes, stills, audio fallback and export.
- Hardware H.264 selection is crash-marker driven with an operator override
  (`decoder_policy.rs:1-44`) - a pragmatic, evidence-based policy, not a
  capability query.

## 6. Unified frame and image contract

The contract is real and central (`ner-color::frame`) [PROVEN]:

- working: `Rgba16Float`, linear, Rec.709/D65, premultiplied, full range;
- production compatibility encoding: `Rgba8`, sRGB transfer, Rec.709, straight alpha;
- descriptor carries dimensions, stride, pixel format, alpha mode, `ColorInfo`,
  `HdrMetadata`, optional rational `FrameTimestamp`, optional frame identity;
- source colour record carried on the descriptor with explicit assumptions
  (`source.rs:1-44`).

Known incompatibilities:

1. Decoder transport cannot express >8-bit (above).
2. HDR static metadata is not probed; `HdrMetadata::default()` (`decoder/src/frame.rs:80`).
3. The preview cache profile hardcodes `pixel_format: "rgba8"`, `color_space: "srgb"`
   (`profile.rs:188-189`), and the manifest stores no colour/pixel-format fields
   (no matches in `manifest.rs`). Interpretation is therefore implicit in the
   profile hash and `RENDERER_BUILD_ID`, not recorded per artifact.
4. Alpha: decoder transport is `Opaque`; the H.264 preview proxy carries no
   alpha; FFV1 lossless is available for pixel-exact work.

Repeated conversions: decoder YUV->RGB (backend), RGBA8 -> canonical working
(float) at the GPU boundary, canonical -> RGBA8 sRGB straight for the renderer
compatibility path and export encoder. Each is declared; none is silent.

## 7. Timebase and frame-identity audit

- **Authoritative display timing:** `frame_index_at(time_ms, fps) = floor`
  and `time_at_frame(frame, fps)` (`octavius-playback/src/scene/projection.rs:103-107`).
  This is f64 milliseconds against the sequence fps. [PROVEN]
- **Rational time base exists** only at canonical boundaries: `TimeBase` /
  `FrameTimestamp` in `ner-color`, used by decoder (`MICROSECONDS`), renderer
  (fps num/den), GPU canonical (`MICROSECONDS`), and mask-intel's own
  `RationalTimeBase`/`MediaTime` (`mask-intel/src/time.rs:76-112`). [PROVEN]
- VFR: source PTS is carried as `pts_ms: f64`; there is no explicit VFR
  conformance handling or test (no `vfr`/`variable frame` matches in export
  crates). [UNPROVEN]
- Drop-frame timecode: no evidence of a representation; timing is ms-based.
  [UNPROVEN/MISSING]
- Frame identity through the cache is the sequence frame index embedded in the
  half-open `FrameRange` (`preview-cache/src/time.rs:30-77`), not source frame
  numbers. [PROVEN]

## 8. Proxy and optimized media

**MISSING.** The project model has no proxy linkage field - stated explicitly in
`octavius-vcs/src/schema/media_schema.rs:22` and `adapter/media.rs:12`. The only
"proxy" in the codebase is the preview-segment codec nickname
(`preview-cache/src/codec.rs:51`) and the preview quality tiers. There is no
proxy generation, relinking, or original/proxy switching.

## 9. Cross-system compatibility

| Subsystem | Expects | Produces | Compatible? | Required change |
|---|---|---|---|---|
| EO11 typography | text clips + fonts in evaluation | raster text in frames | Yes - font identity is in the cache key (`deps.rs:96-129`) | none |
| EO12 colour | `ColorInfo`/`HdrMetadata` in descriptor | graded pixels | Yes at contract level; HDR tone mapping absent; a grading change must bump `RENDERER_BUILD_ID` | define HDR policy; keep profile hash complete |
| EO13 effects/masks | effect params in projection | effected frames | Yes - effect id/kind/enabled/params hashed (`keydiff.rs:96-105`); temporal footprint is conservatively frame-local (`isolate.rs:38-47`) | registry-declared temporal footprints before motion blur/blending |
| EO14 audio | audio session separate from video ring | mixed audio | Yes - preview cache is video-raster only by design | audio export integration is EO14's |
| EO15 timeline/state | `ProjectState`, marks | snapshot | Yes - mark_in/out shared with export | none |
| EO17 performance | measurable frame metrics | - | No qualification harness yet | implement the plan in the companion report §9 |
| EO18 reliability | recovery from corruption | reconciled store | Partially - index-authoritative reconcile at boot (`service.rs:257-277`) | runtime fault-injection tests |

## 10. Professional workload scenarios

| Scenario | Current support |
|---|---|
| Multiple ProRes/DNxHR sources | Architecturally supported (ffmpeg); unqualified |
| Mixed resolutions | Supported by the pipeline (canvas-scaled preview); unqualified |
| Mixed frame rates | Sequence fps is authoritative; per-clip fps handled in evaluation; VFR unproven |
| Variable frame rate | Unproven |
| High-bit-depth media | Precision lost at decoder transport |
| Long-GOP compressed footage | Supported via streaming decoder (`decoder/src/streaming/*`) |
| Image sequences | Import missing; export supported |
| Multiple video layers | Supported by compositor; unqualified for sustained playback |
| Nested compositions | Evaluation-level; cache projection intersects clips; unqualified |
| Heavy effects / masks / typography / transitions | Supported; temporal footprint conservative |
| Mixed audio | Supported for decode |
| Proxy/original switching | Missing |
| Long timelines | Chunked cache scales; unqualified |
| Repeated editing + invalidation | Dependency-aware invalidation present |

## 11. Failure and recovery

Present: missing-media resolution, project-scoped path refusal
(`media_providers/resolution.rs`), decoder crash-marker demotion
(`decoder_policy.rs`), cache index reconciliation, per-job cancellation,
bounded joins. Partially proven: behaviour on unexpected timestamps,
discontinuous streams, incomplete sequences, proxy relink (no proxies),
GPU device loss. The preview cache can reject a stale artifact by key, so a
failed media source cannot silently poison other chunks. [PARTIALLY PROVEN]

## 12. Technology and dependency implications

| Proposed technology | Needed? | Evidence |
|---|---|---|
| Vendor RAW SDKs (RED/ARRI/BMD) | Only if RAW is in scope | No development stage exists; licensing per vendor is the blocker |
| FFmpeg build features | Already probed dynamically | `ffmpeg/capabilities.rs` |
| GStreamer plugins | Already enumerated at runtime | `gstreamer_provider.rs` |
| Image-sequence reader | Implement on top of existing ffmpeg image decode + pattern scan | Only export patterns exist today |
| High-bit-depth processing | **Yes - architectural** | RGBA8 transport is the structural limit |
| Media capability registry | Formalise the existing ad-hoc probes | `capabilities` crate is a stub |
| Proxy generation | Separate phase | No proxy field in the project model |

No new dependency is recommended in this investigation; every gap can be
addressed inside the existing Rust/FFmpeg/GStreamer/wgpu stack.

## 13. Long-term architectural risk register

1. **RGBA8 decoder transport** - blocks RAW, 10-bit HDR and precision-critical grading until corrected. Highest risk.
2. **No source-development stage** - RAW workflows would force a redesign later.
3. **Cache manifest does not record colour interpretation** - relies on profile hash + renderer build id; a missed bump could misinterpret cached pixels.
4. **Temporal footprint is frame-local** - temporal effects may reuse invalid chunks until the registry exists (documented in `isolate.rs:38-47`).
5. **VFR/timebase unproven** - integer sequence frame identity may misalign VFR sources.
6. **Proxy linkage absent from the project model** - adding it later touches persistence and VCS schema.
7. **`capabilities` crate stub** - hardware selection relies on crash markers and runtime enumeration rather than a capability registry.

## 14. Unresolved questions and required evidence

- Real decoder coverage per format on this machine: run the existing `decoder/tests/format_support.rs` suite and a per-format import test.
- VFR behaviour: import a VFR clip and compare frame timestamps against source PTS.
- Image-sequence import: confirm whether any pattern-based import exists in `octavius-media` (none found in Rust; UI may assemble stills).
- High-bit-depth loss: compare a 10-bit HDR source frame through decode -> canonical; quantify banding.
- Cache colour interpretation: change sequence colour settings and verify invalidation.
- Warm-cache playback qualification (companion report).

## 15. Final decision

- **KEEP:** the format registry, FFmpeg/GStreamer/Symphonia layering, the `ner-color` canonical frame contract, the content-addressed preview cache, the shared renderer.
- **IMPROVE:** the decoder transport precision (RGBA8 limit), cache manifest colour recording, capability registry, temporal footprint declaration.
- **IMPLEMENT:** source-development stage for RAW/high-bit-depth, image-sequence import, proxy/optimized-media, playback qualification.
- **REPLACE:** nothing - no subsystem is proven to prevent the required behaviour.
- **DEFER:** vendor RAW SDKs until RAW scope is authorised; stage-level cache until warm-cache playback is qualified.

VERDICT: PASS - investigation complete; the core is format-independent and extensible, with high-bit-depth/RAW/proxy gaps identified as structural corrections rather than a rewrite.
