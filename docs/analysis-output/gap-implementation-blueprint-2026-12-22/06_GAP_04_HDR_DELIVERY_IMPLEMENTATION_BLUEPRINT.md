# 06 · GAP-04 HDR DELIVERY IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell), inspected 2026-12-22.
- **Mode:** read-only repo inspection. No builds, no tests, no source modification.
- **Target hardware for budgets:** 8 GB RAM, GTX 1650-class GPU, Windows
  (baseline `i5-10300H/GTX 1650`, `analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json`).
- **Companion inputs:** drafts 05 and 07, `GAP_ANALYSIS_CODE_LEVEL.md` GAP-04.
  Every anchor below was re-opened in source; areas not opened are marked PARTIALLY VERIFIED.

## Evidence legend

| Label | Meaning |
|---|---|
| **VERIFIED** | Read directly in source at the cited `path:line`. |
| **PARTIALLY VERIFIED** | Some anchors read; the rest of the area only sampled. |
| **INFERRED** | Conclusion reasoned from verified facts; not itself in source. |
| **NOT FOUND** | Absent from a stated search boundary; the boundary is recorded. |
| **NOT TESTED** | No runtime/build executed; behaviour unproven. |
| **BLOCKED** | Cannot be settled on this host (no runtime, no HDR display, no benchmark). |

Everything in E2–E8 is **PROPOSED** and **NOT TESTED**. No nits, latency or memory number is measured.

---

## E1 · EXISTING IMPLEMENTATION MAP

### E1.1 Colour types that exist (VERIFIED)

`rust/export/crates/color/src/lib.rs`:

```rust
// lib.rs:88-100 - transfer functions
pub enum Transfer { Bt709, Srgb, Linear, Pq, Hlg }
// lib.rs:131-139 - primaries
pub enum Primaries { Bt709, Bt601_625, Bt601_525, Bt2020, P3D65 }
// lib.rs:170-176 - range
pub enum Range { Limited, Full }
// lib.rs:178-185
pub struct ColorInfo { pub matrix: Matrix, pub transfer: Transfer,
                        pub primaries: Primaries, pub range: Range }
// lib.rs:187-196
pub struct HdrMetadata { pub mastering_max_nits: Option<f32>,
                         pub mastering_min_nits: Option<f32>,
                         pub max_cll: Option<f32>, pub max_fall: Option<f32> }
// lib.rs:212-219
pub const SRGB_FULL:   ColorInfo = { Bt709, Srgb,   Bt709, Full };
pub const REC709:      ColorInfo = { Bt709, Bt709,  Bt709, Limited };
pub const LINEAR_REC709_FULL: ColorInfo = { Bt709, Linear, Bt709, Full };
```

`ColorContext` as a named type does **not exist**: search for `ColorContext` across every
`*.rs` under `rust/` returns 0 matches (NOT FOUND; boundary `rust/`, method ripgrep).
The closest real types are `ColorInfo` + `DecodedColorMetadata`
(`color/src/source.rs:308-320`) + `HdrMetadata`, which are separate and not bundled.

### E1.2 Source metadata probing (VERIFIED)

- ffprobe colour tags are read only in the decoder path:
  `rust/export/crates/decoder/src/ffmpeg.rs:404` requests
  `stream=color_range,color_space,color_transfer,color_primaries`, parsed at
  `:476-505` into `SourceColorMetadata::from_raw_tags`.
- `SourceColorMetadata` keeps `Tagged<Known|Unspecified|Missing|Unsupported>` plus the raw
  strings (`color/src/source.rs:58-67`, `:103-120`, `:180-204`). Unknown tags are never
  silently replaced by Rec.709/sRGB (`source.rs:8-14`).
- The GStreamer provider probes with ffprobe at open and stores
  `info.decoded_color(ConversionBackend::GStreamerConvert)`
  (`gstreamer_provider.rs:1689-1703`), returned by `decoded_color()` (`:2427-2429`).
- The **import** probe (`rust/engine/crates/octavius-media/src/media_probe.rs`) captures
  **no colour metadata at all**: search for `color|Color|pix_fmt|bit_depth|profile` in that
  file returns 0 matches; `StoredMediaProbeV1` (`octavius-core/src/model.rs:1021-1039`) has
  no colour field (only a flatten `extra` map at `:1038`, which nothing writes).
- Mastering-display and content-light metadata are never probed: search for
  `mastering|content_light|side_data|max_cll` in `decoder/src` returns 0; in
  `octavius-media/src` only the display-matrix rotation `side_data_list`
  (`media_probe.rs:216-268`). (VERIFIED absence.)

### E1.3 What the decoder records about the conversion (VERIFIED)

`color/src/source.rs:221-279` defines `ConversionBackend` and `ConversionRecord`
(`yuv_to_rgb`, matrix/range choices, `transfer_applied: false`, `primaries_converted: false`).
`backend_converted` (`:346-412`) documents the measured backend behaviour: matrix+range are
applied by FFmpeg/GStreamer, transfer and primaries are **not**; missing tags default to
BT.601 limited for matrix/range and sRGB/Rec.709 with explicit assumption flags
(`ColorAssumptions`, `:281-303`). The module states that PQ/HLG sources decode to the same RGB
as the equivalent BT.2020 SDR source and that no tone mapping occurs (`source.rs:35-44`).

### E1.4 Two PQ conventions coexist (VERIFIED)

```rust
// color/src/lib.rs:269-288
pub fn to_linear(v: f32, t: Transfer) -> f32 {
    match t {
        Transfer::Srgb => srgb_to_linear(v),
        Transfer::Bt709 => srgb_to_linear(v),        // :273-274 (sRGB curve for BT.709)
        Transfer::Linear => v,
        Transfer::Pq => pq_eotf(v) * 100.0,          // :276  100 nits = 1.0
        Transfer::Hlg => hlg_inverse_oetf(v),        // :277  scene light, no OOTF
    }
}
pub fn from_linear(v: f32, t: Transfer) -> f32 {
    // ...
    Transfer::Pq => pq_inverse_eotf(v / 100.0),      // :285
    // ...
}
```

```rust
// color/src/transform.rs:24-25
/// BT.2408 HDR reference white.
pub const REFERENCE_WHITE_NITS: f64 = 203.0;
// transform.rs:32-48
pub fn decode_channel(v: f64, curve: Curve, range: Range) -> f64 {
    match curve {
        // ...
        Curve::Pq => pq_eotf(v as f32) as f64 * 10_000.0 / REFERENCE_WHITE_NITS, // :43
        Curve::Hlg => hlg_inverse_oetf(v.clamp(0.0, 1.0) as f32) as f64,          // :45
    }
}
// transform.rs:50-65
pub fn encode_channel(l: f64, curve: Curve, range: Range) -> f64 {
    // ...
    Curve::Pq => pq_inverse_eotf((l.max(0.0) * REFERENCE_WHITE_NITS / 10_000.0) as f32) as f64, // :61
}
```

Consequences (VERIFIED by arithmetic): the same PQ code value means 100-nit-referred linear in
`to_linear` and 203-nit-referred linear in `decode_channel`; they differ by 2.03×. HLG decode
agrees (scene light) but the OOTF is applied only in `InputTransform::apply`
(`transform.rs:227-231`), and HLG encode applies the inverse OOTF only in
`OutputTransform::encode` (`transform.rs:320-329`) while `from_linear` (`lib.rs:286`) does not.
The PQ inconsistency is a real defect; the HLG split is a semantic split (scene vs display
light) that is undocumented at the helper level.

### E1.5 Working space and colour pipeline (VERIFIED, library-only)

- `WorkingSpace { Rec709, Rec2100Pq, Rec2100Hlg }` (`spaces.rs:298-305`), `ColorPipeline`
  (`spaces.rs:342-349`), `InputTransform`/`OutputTransform` (`transform.rs:179-332`).
- Production use: only `renderer/src/lumetri.rs:304-312` constructs an `InputTransform` with
  `ColorPipeline::REC709`. `WorkingSpace`/`OutputTransform` otherwise appear only in tests
  (search `ColorPipeline|WorkingSpace::|OutputTransform|InputTransform` across `*.rs`, 53 hits,
  all in color tests + lumetri).
- `GradeSpace` (HDR grade signal) exists at `color/src/grade.rs:18-101` and is unwired
  (only tests; `grade.rs:33-35` maps working space to PQ/HLG grade space).

### E1.6 CPU renderer output contract (VERIFIED)

```rust
// rust/export/crates/renderer/src/frame.rs:21-32
pub const RENDERER_OUTPUT_COLOR: ColorInfo = ColorInfo::SRGB_FULL;
pub const RENDERER_OUTPUT_ALPHA: AlphaMode = AlphaMode::Straight;
pub const RENDERER_FP16_COLOR:   ColorInfo = ColorInfo::LINEAR_REC709_FULL;
pub const RENDERER_FP16_ALPHA:   AlphaMode = AlphaMode::Premultiplied;
```

```rust
// renderer/src/frame.rs:53-68
pub fn rendered_frame_into_canonical(frame: RenderedFrame) -> Result<CanonicalFrame, FrameError> {
    let (format, alpha, color) = match frame.profile {
        RenderingProfile::Rgba8Fast => (PixelFormat::Rgba8, RENDERER_OUTPUT_ALPHA, RENDERER_OUTPUT_COLOR),
        RenderingProfile::Rgba16FloatQuality => (PixelFormat::Rgba16Float, RENDERER_FP16_ALPHA, RENDERER_FP16_COLOR),
    };
    let mut descriptor = FrameDescriptor::tight(frame.width, frame.height, format, alpha, color)?;
    descriptor.hdr = HdrMetadata::default();   // :67 - HDR metadata discarded
    CanonicalFrame::new(descriptor, frame.rgba)
}
```

The renderer's output is SDR Rec.709 sRGB-encoded by declaration
(`renderer/src/frame.rs:1-8`); the FP16 working frame is linear Rec.709. **HDR metadata is
discarded at this boundary by design (the comment at `:1-8` states the contract).**

### E1.7 GPU renderer working format (VERIFIED)

`render-graph/src/types.rs:18-48`: `WorkingFormat::{Rgba8Srgb, Rgba16FloatLinear}`, selected
solely from `RenderingProfile` (`:40-47`). `Rgba16FloatLinear` is documented as linear
premultiplied and maps to `ColorSpace::Linear` (`:34-39`). There is no HDR variant and no
working-primaries field. In the sampled FP16/composite shader code no global RGB clamp to
[0,1] was found (only alpha/opacity/matte/blend helpers clamp:
`gpu/src/executor/fp16.rs:66,76,454,550,1209-1215,1311`; `gpu/src/shaders/composite.rs:103,117,335,374,415-416,436-437,450,510`),
and `Rgba16Float` can represent values > 1.0 (PARTIALLY VERIFIED: sampled, not executed).

`RenderingProfile` itself has exactly two SDR-oriented variants
(`protocol/src/rendering_profile.rs:17-26`).

### E1.8 Frame descriptor and canonical conversions (VERIFIED)

`FrameDescriptor` carries `color: ColorInfo`, `hdr: HdrMetadata`, timestamp, frame id and
`source_color: Option<DecodedColorMetadata>` (`color/src/frame.rs:195-219`).
`FrameDescriptor::tight` defaults `hdr` to empty (`:240-251`, `:247`).
`to_working` preserves `hdr` and `source_color` (`:352-370`, `:367`, `:370`), converts gamut to
Rec.709 (`:378-384`) and uses `to_linear` in its generic path (`:503-507`). The 8-bit fast path
treats sRGB and BT.709 identically (`:394-434`). `is_renderer_rgba8` requires sRGB/BT.709
transfer, Rec.709 primaries, full range (`:299-305`).

Decoder bridge:

```rust
// decoder/src/frame.rs:69-92
let mut descriptor = FrameDescriptor::tight(..., color.color)?;  // :73-79
descriptor.hdr = HdrMetadata::default();                          // :80
descriptor.source_color = Some(color.clone());                    // :81
// :101-124 the Rgba16 form does the same at :112
```

`video_frame_for_renderer` (`:126-168`) rejects unsupported raw tags (`:140-149`), then converts
tagged non-Rec.709 input to sRGB straight (`:150-166`).

### E1.9 Preview display transform (VERIFIED)

- Shell: `preview_pipeline/render.rs:8-35` converts quality-profile frames to RGBA8 sRGB
  through `to_rgba8_srgb_straight`; the native presenter converts at the swapchain.
- UI WebGPU: uploads RGBA8 into an `rgba8unorm` texture and blits to the canvas with
  `gpu.getPreferredCanvasFormat()` (`preview-blit-renderers.ts:226-333`; texture format `:323`,
  canvas format `:249`). The shader is a pure texture sample (`:109-116`) - no display
  transform, no HDR canvas configuration (`colorSpace` is never set).
- UI WebGL2: `gl.RGBA8` texture, same pass-through blit (`:394-487`, upload `:463-473`).
- No HDR handling exists in the shell: search for `HDR|hdr|Hdr|mastering|MaxCLL|max_cll` in
  `apps/desktop/src-tauri/src` returns only PNG `IHDR` chunk matches
  (`media_providers/tests/fixtures/projects.rs:133-137`, `commands/preview.rs:437`).
  (NOT FOUND; boundary recorded.)

### E1.10 Encoder pixel formats and muxer metadata (VERIFIED)

- Codec pixel formats (`muxer/src/profiles.rs:121-182`): H.264 `yuv420p`; H.265/AV1
  `yuv420p10le`; ProRes `yuv422p10le`/`yuva444p10le`; etc. 10-bit formats already exist for
  H.265/AV1/ProRes.
- Muxer colour args: `EncodeOptions::color_args` emits `-colorspace`, `-color_primaries`,
  `-color_trc` only when set (`rate_control.rs:223-239`); the values come from
  `ExportConfiguration.processing` (`muxer/src/lib.rs:260-262`). `-color_range pc|tv` is always
  emitted for containers (`profiles.rs:1353-1361`).
- Because `ExportConfiguration::validate` refuses explicit colour tags
  (`protocol/src/export_config.rs:244-250`), production always passes `None` for all three;
  only the range tag is written (VERIFIED by the validation rule + assignment path).

### E1.11 Export protocol and configuration (VERIFIED)

- Wire: `ExportSettings` (`protocol/src/messages.rs:112-142`) carries exactly one colour field:
  `color_range: ColorRange` (`:130-132`); `ColorRange::{Full, Limited}` (`:6-16`).
- Domain: `ProcessingConfig { color_space, primaries, transfer, matrix, hdr }`
  (`export_config.rs:106-120`), all untyped strings plus a bool.
- Validation today (`export_config.rs:188-256`):
  ```rust
  if self.processing.hdr { return Err(ConfigError::HdrUnsupported); }      // :234-236
  if bit_depth != 8 || unsupported pixel format { return Err(PrecisionUnsupported); } // :237-243
  if color_space|primaries|transfer|matrix is Some { return Err(ColorMetadataUnsupported); } // :244-250
  ```
- Desktop export hardcodes `color_range: ColorRange::Full`
  (`apps/desktop/src-tauri/src/commands/export.rs:1215`); the runtime pipeline also defaults to
  Full (`pipeline.rs:1151`).

### E1.12 Preflight and final-output validation (VERIFIED)

- Preflight contains **no colour/HDR validation**: search for
  `hdr|bit_depth|color_range|transfer|primaries|color_space` in `rust/export/crates/preflight/src`
  returns 0 matches. Its hits for "color" are effect names only.
- Post-mux validation probes only
  `stream=codec_type,codec_name,width,height,nb_frames,duration`
  (`runtime/src/validate.rs:221-242`, exact field list at `:227`). It never reads colour tags,
  pixel format or bit depth.
- Scopes are 8-bit SDR RGBA only: `compute_scopes(rgba: &[u8], width, height)`
  (`octavius-core/src/scopes.rs:40-45`), Rec.709 luma from u8 values (`:81-120`, luma `:90`).

### E1.13 Capability classification (the honest starting point)

| Capability | State | Evidence |
|---|---|---|
| Transfer/primaries/matrix/range types | Implemented | `color/src/lib.rs:45-185` |
| HDR static metadata type | Implemented, never populated | `lib.rs:187-196`; `.hdr` only tests/preservation |
| PQ/HLG decode helpers | Implemented with two PQ conventions | `lib.rs:269-288`; `transform.rs:24-65` |
| HDR input transform + tone map | Implemented, library-only | `transform.rs:179-269` |
| HDR working spaces | Implemented, library-only | `spaces.rs:298-340` |
| Source colour tags at decode | Implemented (ffprobe) | `decoder/src/ffmpeg.rs:404,476-505` |
| Source colour tags at import | **NOT FOUND** | `media_probe.rs` has no colour fields |
| Mastering display / MaxCLL probing | **NOT FOUND** | Search boundary E1.2 |
| HDR metadata through frame contract | Type exists, discarded at both bridges | `renderer/frame.rs:67`; `decoder/frame.rs:80,112` |
| HDR renderer working space | **NOT FOUND** | `render-graph/src/types.rs:18-48` |
| HDR grading | Library-only | `color/src/grade.rs:18-101` |
| HDR export signalling | Explicitly refused | `export_config.rs:232-250` |
| 10-bit encode | Codec profiles exist, config refuses | `profiles.rs:121-182`; `export_config.rs:237-243` |
| Explicit output colour tags | Refused | `export_config.rs:244-250` |
| HDR preview / HDR monitor | **NOT FOUND** | E1.9 search boundary |
| HDR scopes | **NOT FOUND** | `scopes.rs:40-120` |
| Output metadata verification | **NOT FOUND** | `validate.rs:227` |

---

## E2 · CHANGE INVENTORY

All actions **PROPOSED**.

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `color/src/lib.rs` | Single nits convention; `to_linear`/`from_linear` delegate to `decode_channel`/`encode_channel` | MODIFY | Two PQ conventions (`:276` vs `transform.rs:25,43`) | HDR-01 |
| `color/src/context.rs` (new) | `ColorContext`, `OutputColor`, `MasteringDisplay`, `ContentLight`, conversion helpers | CREATE | No bundled colour context exists (`ColorContext` NOT FOUND) | E3.1 |
| `color/src/spaces.rs` | Document/encode working-space reference-white semantics | MODIFY | `WorkingSpace` exists but carries no nits convention (`:298-340`) | HDR-01/02 |
| `color/src/frame.rs` | `HdrMetadata` validation; `to_working` uses single convention; add `to_output(ColorContext)` | EXTEND | Working conversion is Rec.709-only today (`:352-434`) | context.rs |
| `color/src/grade.rs` | Wire `GradeSpace` into grading signal | CONNECT | HDR grade exists unwired (`:18-101`) | Renderer |
| `decoder/src/ffmpeg.rs` | Probe `bits_per_raw_sample`, pix_fmt, mastering display, content light | EXTEND | Only 4 colour tags probed today (`:404,476-505`) | E3.2 |
| `decoder/src/frame.rs` | Populate `descriptor.hdr` instead of `default()` | MODIFY | `:80`, `:112` discard it | ffmpeg.rs |
| `decoder/src/types.rs` | Expose bit depth + HDR metadata on `FrameProvider` | EXTEND | `decoded_color` carries no HDR static metadata (`:944-954`) | frame.rs |
| `octavius-media/src/media_probe.rs` | Probe + persist colour metadata at import | EXTEND | No colour fields today | E3.2 |
| `octavius-core/src/model.rs` | `StoredMediaProbeV1` colour fields (transfer/primaries/matrix/range/bit depth/mastering/cll) | EXTEND | `:1021-1039` | media_probe |
| `renderer/src/frame.rs` | Working/output `ColorInfo` from context, not constants; stop discarding HDR | MODIFY | `:22`, `:29`, `:67` | context.rs |
| `renderer/src/pipeline.rs` | `preview_boundary_rgba8`/`export_boundary_rgba8` consume `ColorContext` | MODIFY | `:744-797` | frame.rs |
| `render-graph/src/types.rs` | Working format carries primaries/transfer or a third HDR variant | EXTEND | `:18-48` | HDR-02 |
| `gpu/src/...` | FP16 executor handles HDR working values + output conversion pass | EXTEND | Working format is the input contract | render-graph |
| `protocol/src/rendering_profile.rs` | HDR-aware profile or separate `OutputColor` (do not overload the two SDR profiles) | MODIFY | `:17-26` | HDR-02 |
| `protocol/src/export_config.rs` | Typed `OutputColorSettings`; replace blanket refusals with capability checks | MODIFY | `:232-250` | E3.3 |
| `protocol/src/messages.rs` | `ExportSettings` carries typed output colour (additive) | EXTEND | `:112-142` | export_config |
| `muxer/src/rate_control.rs` | Emit mastering display / MaxCLL / MaxFALL; set tags from the contract | EXTEND | `:223-239` | E3.4 |
| `muxer/src/profiles.rs` | Enforce codec/bit-depth/format compatibility for HDR | EXTEND | `:121-182`, `:1343-1361` | export_config |
| `runtime/src/pipeline.rs` | Build `OutputTransform`; convert every frame to the output encoding; validate descriptor vs profile | MODIFY | `:871-920` writes sRGB bytes today | E3.4 |
| `runtime/src/validate.rs` | Probe+assert colour tags, bit depth, mastering metadata; optional luminance check | EXTEND | `:227` lacks them | E8 |
| `preflight/src/...` | New colour/HDR preflight stage (source vs output, unsupported rejection) | EXTEND | No colour checks today | export_config |
| `apps/desktop/src-tauri/src/commands/export.rs` | Pass the user's output colour contract instead of hardcoded Full | MODIFY | `:1215` | protocol |
| `apps/desktop/src-tauri/src/preview_pipeline/render.rs` | Monitor transform (tone map HDR → SDR) before RGBA8; report the transform in diagnostics | MODIFY | `:8-35` is a plain convert | color |
| `apps/editor-ui/.../preview-blit-renderers.ts` | HDR canvas path (deferred) or explicit SDR badge | EXTEND | `:226-333`, `:394-487` | HDR-03 |
| `octavius-core/src/scopes.rs` | Descriptor-aware, nits-based HDR scopes | MODIFY | `:40-120` is u8 SDR | E3.5 |
| `commands/scopes.rs` | Pass frame colour metadata | MODIFY | `:28-75` | scopes.rs |
| `apps/editor-ui` export dialog + media inspector | Colour-space selector, HDR badge, mastering fields | CREATE | No UI exists | protocol |

---

## E3 · PROPOSED CONTRACTS

All **PROPOSED**; none exists.

### E3.1 One colour context (Rust)

```rust
// PROPOSED - rust/export/crates/color/src/context.rs
/// The one nits convention: linear working units are BT.2408-referred.
pub const HDR_REFERENCE_WHITE_NITS: f32 = 203.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkingColor {
    pub primaries: Primaries,      // Rec709 for SDR, Bt2020 for HDR
    pub transfer: Transfer,       // Linear (working is always linear)
    /// Nits represented by a linear value of 1.0.
    pub reference_white_nits: f32, // 100 for SDR, 203 for HDR
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat { SdrRec709, SdrRec2020, Hdr10Pq, Hlg }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasteringDisplay {
    pub red: (f32, f32), pub green: (f32, f32), pub blue: (f32, f32),
    pub white: (f32, f32),
    pub max_nits: f32, pub min_nits: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentLight { pub max_cll: f32, pub max_fall: f32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputColor {
    pub format: OutputFormat,
    pub bit_depth: u8,          // 8 or 10 (12 refused for now)
    pub range: Range,
    pub mastering: Option<MasteringDisplay>,
    pub content_light: Option<ContentLight>,
    /// HDR -> SDR requires an explicit tone map; never implicit clipping.
    pub tone_map_to_sdr: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorContext {
    pub source: Option<DecodedColorMetadata>, // what the file signalled + assumptions
    pub working: WorkingColor,
    pub output: OutputColor,
    pub hdr: HdrMetadata,                     // reuse lib.rs:187-196
}

impl ColorContext {
    /// Single authority for source -> working and working -> output.
    pub fn to_working(&self, frame: &CanonicalFrame) -> Result<CanonicalFrame, FrameError>;
    pub fn to_output(&self, frame: &CanonicalFrame) -> Result<CanonicalFrame, FrameError>;
    /// Monitor transform: HDR -> SDR BT.2390 when the display is SDR.
    pub fn to_monitor(&self, frame: &CanonicalFrame, display_peak_nits: f32)
        -> Result<CanonicalFrame, FrameError>;
}
```

### E3.2 Source metadata contract

- Extend `SourceColorMetadata` (already has range/matrix/transfer/primaries) with
  `bit_depth: Option<u8>` and `hdr: HdrMetadata`, populated from ffprobe side data.
- Preserve `Tagged::Unsupported(raw)` end-to-end; an HDR output request with an unsupported
  source transfer/primaries is a typed refusal (no guessing).
- `DecodedColorMetadata.color` keeps describing the transport RGBA8 (sRGB full by default);
  the *source* HDR metadata travels separately and is what the output transform consumes.

### E3.3 Export settings (Rust + TypeScript)

```rust
// PROPOSED - replaces ProcessingConfig's untyped fields (export_config.rs:106-120)
pub struct ProcessingConfig {
    /// None = legacy SDR Rec.709 behaviour (today's default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_color: Option<OutputColorSettings>,
}
pub struct OutputColorSettings {
    pub format: String,          // "sdr-rec709" | "sdr-rec2020" | "hdr10-pq" | "hlg"
    pub bit_depth: u32,          // 8 | 10
    pub range: String,           // "full" | "limited"
    pub mastering: Option<MasteringDisplaySettings>,
    pub max_cll: Option<f32>,
    pub max_fall: Option<f32>,
    pub tone_map_to_sdr: bool,
}
```

```ts
// PROPOSED - editor-ui mirror
export type OutputColorFormat = "sdr-rec709" | "sdr-rec2020" | "hdr10-pq" | "hlg";
export interface OutputColorSettings {
  format: OutputColorFormat;
  bitDepth: 8 | 10;
  range: "full" | "limited";
  mastering?: { red: [number, number]; green: [number, number]; blue: [number, number];
                white: [number, number]; maxNits: number; minNits: number };
  maxCll?: number;
  maxFall?: number;
  toneMapToSdr: boolean;
}
```

Validation rules (PROPOSED, replacing `export_config.rs:232-250`):
- `hdr10-pq` requires bit depth 10, a codec with a 10-bit pixel format
  (`profiles.rs:121-182`), and `range = limited` for delivery (full accepted for intermediate).
- `hlg` requires bit depth 10 and BT.2020.
- `hdr10-pq`/`hlg` with H.264 (8-bit `yuv420p` in the current profiles) is refused
  (`ConfigError::HdrUnsupported`), not silently downgraded.
- `sdr-rec709` with bit depth 8 is the baseline and must remain byte-compatible with today.
- Explicit tags are now *derived* from the format, not user-arbitrary strings; a conflicting
  combination is refused.
- Dolby Vision, HDR10+ dynamic metadata, ICtCp, 12-bit: refused with a named error.

### E3.4 Encoder/muxer contract

```rust
// PROPOSED - muxer/src/rate_control.rs EncodeOptions additions
pub struct EncodeOptions {
    // existing: color_space, color_primaries, color_transfer
    pub color_range: ColorRange,                    // already emitted as -color_range
    pub mastering_display: Option<String>,          // "G(x,y)B(x,y)R(x,y)WP(x,y)L(max,min)"
    pub max_cll: Option<u32>,
    pub max_fall: Option<u32>,
}
```

Emission (PROPOSED, exact FFmpeg syntax to be pinned against the bundled FFmpeg by a test):
`-colorspace bt2020nc -color_primaries bt2020 -color_trc smpte2084 -color_range tv`
plus x265/libx265 metadata arguments for mastering display and light levels, and the MP4
`colr`/`mdcv`/`clli` boxes written by the muxer from those tags. The FFmpeg build is pinned
(`app.rs:569-579`); whether it accepts every flag is **NOT TESTED** (HDR-07).

Pipeline rule: the RGBA bytes handed to `write_frame` are already in the **output**
encoding (PQ or HLG or SDR), because FFmpeg's RGB→YUV step applies the matrix and range but
does not convert the transfer function. `FrameDescriptor.color`/`hdr` at that boundary must
equal the encoder contract; a mismatch fails the job before the first frame
(no file with lying tags).

### E3.5 Scopes contract

```rust
// PROPOSED - octavius-core/src/scopes.rs
pub struct ScopeInput<'a> {
    pub rgba: &'a [u8],              // existing 8-bit capture path
    pub width: u32, pub height: u32,
    pub color: ColorInfo,           // NEW
    pub hdr: HdrMetadata,           // NEW
}
/// Levels are reported on a nits scale for HDR and 0-100 IRE for SDR.
pub struct ScopeData { /* existing fields + */ pub scale: ScopeScale }
pub enum ScopeScale { Ire, Nits { peak: f32 } }
```

### E3.6 Monitor transform contract

```rust
// PROPOSED - color/src/context.rs
pub enum MonitorTarget {
    Sdr { peak_nits: f32 },       // BT.2390 EETF into Rec.709
    Hdr { peak_nits: f32 },       // deferred until an HDR surface exists (HDR-03)
}
```

The shell calls `to_monitor` before `shell_rgba8_bytes` (`preview_pipeline/render.rs:14-35`),
and the presentation diagnostic records `tone_mapped=true|false`, input peak and target peak so
the user can never mistake a tone-mapped image for the HDR grade.

---

## E4 · EXACT INTEGRATION PATH

### E4.1 Data flow, source to output (PROPOSED, built on verified anchors)

```text
import:  ffprobe -> MediaProbe(bit depth, color_*, mastering, cll)
                    -> StoredMediaProbeV1 (model.rs:1021-1039, extended)
                    -> MediaAsset.probe (model.rs:1080)

decode:  FrameProvider::decoded_color()  (types.rs:944-954)
                    + new hdr() metadata
         -> decoder/frame.rs video_frame_into_canonical_with_color (:69-92)
         -> FrameDescriptor { color: transport, hdr: probed, source_color }  (color/frame.rs:195-219)

render:  CanonicalFrame::to_working()  (color/frame.rs:359-...)
         -> RenderGraph WorkingFormat (render-graph/src/types.rs:18-48)
         -> CPU TimelineRenderer / GPU executor (SDR Rec.709 linear or HDR BT.2020 linear)
         -> RenderedFrame (renderer/src/frame.rs:53-69)
         -> rendered_frame_into_canonical_at (renderer/frame.rs:72-86)

preview: ColorContext::to_monitor  (PROPOSED)
         -> shell_rgba8_bytes (preview_pipeline/render.rs:8-35)
         -> ORPV RGBA8 -> WebGPU rgba8unorm blit (preview-blit-renderers.ts:226-333)

export:  run_export_job (runtime/pipeline.rs:173)
         -> OutputTransform::new(pipe, target)  (color/transform.rs:291-331)
         -> per-frame canonical.to_output(context)  (PROPOSED)
         -> rendered_frame_into_canonical_at (renderer/frame.rs:72-86)
         -> write_frame / encode (runtime/pipeline.rs:877-920)
         -> FFmpeg with explicit tags (muxer/rate_control.rs:223-239, profiles.rs:1343-1361)
         -> post-mux validate: probe tags + signal (validate.rs:221-242, extended)

preflight: ExportConfiguration::validate (export_config.rs:188-256)
         -> colour/HDR capability checks (PROPOSED)
```

### E4.2 Export path, step by step

1. UI submits `OutputColorSettings` with the export request.
2. `queue_native_export` parses it into `ExportConfiguration`
   (`commands/export.rs:860-1122`); invalid combinations are refused before queueing
   (pattern at `:1045-1052`).
3. `run_export_job` builds the `ColorContext` from the snapshot's sequence colour settings + the
   request (PROPOSED).
4. Preflight (`pipeline.rs:247-277` extended) checks source tags against output format and
   refuses unsupported combinations.
5. The muxer is constructed with the contract; pixel format comes from the codec profile;
   HDR requires a 10-bit profile (`profiles.rs:121-182`).
6. Per frame: render in working space → `ColorContext::to_output` → canonical descriptor with
   output `ColorInfo` + `HdrMetadata` → `write_frame`.
7. Finish/mux with tags; validate metadata and (opt-in) signal; promote atomically
   (`validate.rs:54-62`, `:361-395`).

### E4.3 Preview path

1. Same render to working space.
2. `to_monitor` tone maps HDR → the SDR display (BT.2390 EETF, `transform.rs:100-119`,
   `OutputTransform` at `:285-331`) or, in a future phase, presents PQ to an HDR canvas.
3. RGBA8 blit unchanged.
4. The monitor badge reports `SDR tone-mapped (peak X nits)` or `HDR passthrough`.
5. Scopes receive `ColorInfo` + `HdrMetadata` and report nits for HDR.

### E4.4 Import path

`octavius_probe_media` (`commands/media.rs:134-202`) gains colour/bit-depth/mastering fields
from ffprobe; they are stored in `StoredMediaProbeV1` and shown in the media inspector. A file
whose tags are unsupported is imported normally but flagged; it is refused at HDR export, not
at import.

---

## E4.5 · MERMAID DIAGRAM

```mermaid
flowchart LR
  subgraph Source
    F[ffprobe tags<br/>range matrix transfer primaries<br/>+ bit depth + mastering + CLL]
    T[Tagged Known/Unspecified/<br/>Missing/Unsupported<br/>color/src/source.rs:58-67]
    F --> T
  end
  subgraph ner-color
    C1[ColorInfo<br/>lib.rs:178-185]
    H[HdrMetadata<br/>lib.rs:187-196]
    CTX[ColorContext PROPOSED]
    WK[WorkingColor PROPOSED<br/>1.0 = 203 nits HDR / SDR white]
    OUT[OutputColor PROPOSED<br/>SDR709 SDR2020 HDR10-PQ HLG]
    MON[Monitor target PROPOSED]
    T --> C1
    T --> H
    C1 --> CTX
    H --> CTX
    CTX --> WK
    CTX --> OUT
    CTX --> MON
  end
  subgraph Frame contract
    FD[FrameDescriptor<br/>color + hdr + source_color<br/>color/frame.rs:195-219]
    C1 --> FD
    H --> FD
  end
  subgraph Renderer
    RG[RenderGraph WorkingFormat<br/>types.rs:18-48]
    CPU[CPU TimelineRenderer]
    GPU[GPU FP16 executor]
    RF[RenderedFrame<br/>renderer/frame.rs:53-69]
    FD --> RG --> CPU
    RG --> GPU
    CPU --> RF
    GPU --> RF
  end
  subgraph Preview
    MT[to_monitor PROPOSED]
    ORPV[RGBA8 ORPV]
    CANVAS[WebGPU rgba8unorm blit<br/>preview-blit-renderers.ts:226-333]
    RF --> MT --> ORPV --> CANVAS
  end
  subgraph Export
    PRE[preflight colour checks PROPOSED]
    OT[OutputTransform<br/>transform.rs:291-331]
    ENC[encode 8/10-bit<br/>muxer/profiles.rs:121-182]
    TAG[tags + mastering + CLL<br/>rate_control.rs:223-239]
    VAL[post-mux probe + signal PROPOSED<br/>validate.rs:221-242]
    RF --> PRE --> OT --> ENC --> TAG --> VAL
  end
  OUT -. contract .-> PRE
  OUT -. contract .-> TAG
  MON -. display only .-> CANVAS
```

---

## E5 · STATE / DATA LIFECYCLE

One colour value travels through these states; each arrow is a place HDR metadata can be lost.

| Stage | Representation | Metadata carried | Loss risk |
|---|---|---|---|
| Probe | raw ffprobe strings | tags, bit depth, mastering, CLL | import probe has none today (E1.2) |
| Decode | RGBA8/16 transport | `DecodedColorMetadata` + `HdrMetadata` | `decoder/frame.rs:80,112` resets HDR |
| Working | linear FP16 | working `ColorInfo`, `HdrMetadata` | `to_working` converts gamut to Rec.709 (`color/frame.rs:378-384`) |
| Render | FP16 textures | working `ColorInfo` | no HDR working format exists |
| Output canonical | RGBA8 or FP16 | output `ColorInfo` + `HdrMetadata` | `renderer/frame.rs:67` resets HDR |
| Encode | YUV 8/10-bit | encoder tags | tags are refused today |
| Mux | container | `colr`/`mdcv`/`clli` | only range is emitted today |
| Validate | ffprobe | tags + measured signal | validate probes no colour fields |

Lifecycle rules (PROPOSED):
1. Metadata is **never reset to default** by a stage that still knows it; a stage that cannot
   know it must preserve the upstream value and mark assumptions.
2. A source tag is never upgraded from `Unsupported`/`Missing` to a supported value without an
   explicit user override recorded in the project.
3. The output descriptor at the encoder must equal the requested contract exactly, or the job
   fails before writing a frame.
4. The exported file's tags are verified after muxing against the requested contract, and the
   decoded signal is verified in the acceptance tests (E8).
5. Preview is display-referred and never writes back into the project or export state.

Project state (PROPOSED): `Sequence` gains `color: SequenceColorSettings`
(working space + output format + mastering metadata). It persists with the project and is
VCS-merged as a sequence field. Export may override it per job, but the override is recorded in
the job and never mutates the project.

---

## E6 · CONCURRENCY / PERFORMANCE (8 GB RAM, GTX 1650 baseline)

- **Memory:** an FP16 frame is `w*h*8` bytes. 1080p = 16.6 MB; 4K = 66.4 MB. The preview frame
  cache is bounded at 60 frames **and** 128 MiB (`octavius-playback/src/frame_cache.rs:259-277`
  per draft 04), so HDR halves the number of cached 4K frames. The GPU texture pool is
  pressure-aware (64/32/0 MB normal/elevated/critical, draft 05 `gpu/src/executor/core.rs:349-362`);
  4K FP16 HDR will hit "elevated" on a 4 GB GTX 1650. Recommendation: keep the 1920 decode
  edge cap for preview (`preview_loop/render.rs:506-548`) and treat 4K HDR as export-only.
- **CPU:** the BT.2390 EETF is per-pixel `powf` math in the tone map; fusing it into the
  existing RGBA8 conversion pass avoids an extra full-frame copy. It is O(pixels) and is
  measured by the existing preview timing categories (`preview_pipeline/timing.rs`).
- **GPU:** FP16 HDR needs no new precision (Rgba16Float already 16F); it needs correct
  primaries/gamut matrices and no clamp. GPU work grows by the output conversion pass only.
- **Encode:** 10-bit H.265/AV1 software encode is slower than 8-bit H.264 on the i5-10300H.
  The GTX 1650 has NVENC, but the current hardware-encoder fallback is source-documented as
  expected to fail (`muxer/src/profiles.rs:588-608` per draft 07 D5), so the plan must not
  assume hardware encode. No throughput number is claimed (BLOCKED, no runtime).
- **Concurrency:** export already runs one frame at a time in one worker
  (`runtime/pipeline.rs:782-921`); colour conversion is per-frame and stateless, so no new
  locks. Preflight is once per job. Preview tone mapping runs on the render worker, not the UI
  thread.
- **Disk:** HDR masters at 10-bit are larger; the muxer streams to FFmpeg, so memory stays
  constant (`runtime/pipeline.rs:887-920`), and only sequence exports buffer (existing risk,
  draft 07 §4.5).

---

## E7 · FAILURE HANDLING (NO PARTIALLY MUTATED STATE)

| Failure | Detection | Result |
|---|---|---|
| Unsupported source transfer/primaries for HDR output | `Tagged::Unsupported` (`source.rs:58-67`) at preflight | Typed refusal naming the tag; no render |
| Untagged source requested as HDR | `Tagged::Missing` + assumptions (`source.rs:281-303`) | Refusal unless the user explicitly assigns an input space; the assignment is recorded |
| HDR requested with 8-bit-only codec | Profile table (`profiles.rs:121-182`) | `ConfigError::HdrUnsupported` before queueing |
| HDR → SDR without tone map | `OutputColor.tone_map_to_sdr == false` | Refusal; never implicit clipping |
| Encoder rejects metadata flags | FFmpeg non-zero exit / stderr | Job `Mux` error; temp discarded (`StreamHandle::Drop`, draft 07 §4.2) |
| Descriptor ≠ encoder contract | Runtime check before `write_frame` | Job fails on frame 0; no output |
| Output tags wrong after mux | Extended `validate.rs` probe | Validation failure; temp never promoted (atomic promote `:361-395`) |
| Decode of delivered file fails | Existing validation decode | Job fails; no partial file |
| HDR preview on an SDR display | Monitor target = Sdr | Explicit tone-mapped preview with a badge; never a clipped pseudo-HDR image |
| HDR preview requested on a display that cannot do it | Capability probe | Falls back to SDR with a message; no silent wrong output |
| Crash mid-export | Temp naming + promotion protocol (`validate.rs:54-62`) | Previous output intact; temp cleaned |
| Unsupported feature (Dolby Vision/HDR10+/12-bit) | Config validation | Named refusal, never a downgraded file with wrong tags |

Invariant: the output file is either the complete, verified artifact or the previous artifact;
colour metadata is never written speculatively.

---

## E8 · MEASURABLE TESTS AND ACCEPTANCE CRITERIA

### How HDR correctness is *proven* (not just "a setting")

1. **Metadata inspection of the decoded output.** ffprobe the delivered file and assert :
   `color_transfer=smpte2084`, `color_primaries=bt2020`, `color_space=bt2020nc`,
   `color_range=tv`, `pix_fmt=yuv420p10le` (or the profile's 10-bit format), and the
   `mdcv`/`clli` values equal the requested mastering display / MaxCLL / MaxFALL. Today
   `validate.rs:227` does not even request these fields (PROPOSED extension).
2. **Signal measurement.** Decode the output to 16-bit RGB, invert the transfer with the
   single fixed `ner-color` convention, convert to nits, and compare against expected patch
   nits. A test chart contains PQ code values for 0, 100, 203, 1000 and 4000 nits.
3. **Round trip.** PQ input → identity grade → PQ output → decode → per-patch nits within
   tolerance (±2 % or ±1 code value, PROPOSED). HLG: BT.2100 OOTF system-gamma round trip.
4. **SDR regression.** A known sRGB patch exported as Rec.709 and decoded back must be within
   1 LSB / ΔE ≤ 1 of the input.
5. **Negative tests.** Requesting HDR with H.264 8-bit, 12-bit, Dolby Vision or HDR10+ must
   produce a typed refusal, never a file whose tags disagree with its signal.

### Unit tests (PROPOSED)
1. `to_linear(PQ, x) == decode_channel(x, Curve::Pq, Full)` for a sweep of x (the two-convention
   regression). Same for HLG; `from_linear` vs `encode_channel` for both.
2. `HdrMetadata::peak_nits` behaviour (`lib.rs:198-210`) with only mastering, only MaxCLL, both, none.
3. `SourceColorMetadata::from_raw_tags` for PQ/HLG/unsupported/unknown (extends the existing
   `source_tests.rs`).
4. `ExportConfiguration::validate`: every legal/illegal output-colour × codec × bit-depth pair.
5. `OutputTransform` identity for Rec.709 SDR and expected PQ code values for known nits.
6. `ColorContext::to_monitor`: 203-nit white maps to the expected SDR code; 4000-nit highlight
   is inside the display peak after tone mapping (no overflow, monotonic).
7. Scopes: a PQ frame reports the expected nits scale; an SDR frame keeps the existing IRE output.

### Integration tests (PROPOSED)
8. Pipeline with a synthetic PQ source and a PQ export: assert every frame's canonical
   descriptor is `Rec2100Pq/bt2020nc/limited/10-bit` and the encoder receives those tags.
9. Pipeline with an SDR source and PQ export: assert an explicit input-space assignment or a
   refusal (never silent PQ tagging of SDR).
10. Pipeline with HDR source and SDR export + tone map: assert the output is Rec.709 and the
    measured peak is below 100 nits (monotonic, no clipping beyond the EETF).
11. Post-mux validation rejects a deliberately mis-tagged file (inject wrong tags).
12. Export never mutates the project's sequence colour settings.

### End-to-end acceptance (opt-in, real FFmpeg; NOT TESTED here)
13. PQ 10-bit source → grade → H.265 PQ export → metadata inspection + nits measurement pass.
14. HLG source → HLG export → OOTF round trip pass.
15. HDR source → SDR export with tone map → decoded nits ≤ display peak and ΔE to a reference SDR render bounded.
16. SDR regression: existing `e2e_export_test` (`e2e_cpu_renders_to_mp4`) still passes with
    MSE < 10 (draft 07 §4.7).

### Acceptance criteria
- A delivered HDR file's declared tags match both the requested contract and the measured
  signal; tags are never written without the corresponding encoding.
- An HDR request that the codec/container cannot carry fails before rendering.
- SDR exports remain byte-equivalent in behaviour (same tags as today plus explicit Rec.709
  tags, same range policy unless the user changes it).
- The two PQ conventions are collapsed to one, proven by a cross-module test.
- No HDR metadata is ever silently dropped: every bridge either carries it or records why not.
- Preview on an SDR display is an explicit, labelled tone-mapped image.

---

## UNRESOLVED DECISIONS

| ID | Question | Options | Proposed default |
|---|---|---|---|
| HDR-01 | Which PQ convention is authoritative? | 100 nits (`lib.rs:276`) · 203 nits BT.2408 (`transform.rs:25,43`) | 203 nits; refactor `to_linear` to match |
| HDR-02 | HDR working space | Linear BT.2020 FP16 · keep Rec.709 primaries | BT.2020 primaries for HDR |
| HDR-03 | HDR monitor output | Defer (SDR tone-mapped only) · WebGPU HDR canvas · native DXGI HDR swapchain | Defer; SDR monitoring with badge |
| HDR-04 | HDR source → SDR export default | Refuse · auto BT.2390 tone map | Refuse unless tone map is enabled |
| HDR-05 | Default HDR delivery format | HDR10 (PQ) · HLG | HDR10 PQ for studios; HLG as an option |
| HDR-06 | Mastering metadata source | User-entered · measured from frames · embedded source | User-entered with measured suggestion |
| HDR-07 | Does the pinned FFmpeg accept mastering/CLL flags and write mdcv/clli? | Yes · No · needs filter | **BLOCKED** (no runtime here); must be pinned by a test |
| HDR-08 | SDR Rec.2020 output | Support · refuse | Support (cheap gamut matrix) |
| HDR-09 | Scopes HDR mode | Nits scale · PQ scale · both | Nits waveform, PQ toggle |
| HDR-10 | Extend `RenderingProfile` or add a separate output contract? | Extend enum · separate `OutputColor` | Separate `OutputColor`; keep the two SDR render profiles unchanged |
| HDR-11 | 12-bit / Dolby Vision / HDR10+ | Refuse · future | Refuse with named errors |
| HDR-12 | Is HDR part of the project (VCS) or an export setting only? | Sequence setting · export-only | Sequence setting with per-job override |
| HDR-13 | HLG vs PQ preview tone mapping | One BT.2390 path · format-specific | Format-specific display transform |

---

*End of blueprint 06. Repository source was not modified; this document and blueprint 05 are the only writes.*
