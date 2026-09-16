use std::collections::HashMap;

use serde::Serialize;

use crate::canonical::CanonicalWord;

use crate::grading::GlobalGradingParams;

pub struct MergedClipEntry {
    pub id: String,
    pub clip_type: ClipType,
    pub display: ner_protocol::snapshot::TimeRange,
    pub trim: ner_protocol::snapshot::TimeRange,
    pub transform: ner_protocol::snapshot::Transform,
    pub details: HashMap<String, serde_json::Value>,
    pub effects: Vec<ner_protocol::snapshot::Effect>,
    pub keyframe_ids: Vec<String>,
}

pub struct FrameContext {
    pub frame_index: u64,
    pub time_ms: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub cancel_token: CancellationToken,
    /// Optional font-backed text measurer (ab_glyph) used for layout parity
    /// with the browser preview. When `None`, `HeuristicTextMeasurer` is used.
    pub measurer: Option<std::sync::Arc<dyn TextMeasurer + Send + Sync>>,
}

pub struct CancellationToken {
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
    pub fn cancel(&self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

pub struct EvaluatedFrame {
    pub time_ms: f64,
    pub frame_index: u64,
    pub clips: Vec<EvaluatedClip>,
    pub global_grading: crate::grading::GlobalGradingParams,
    pub background_color: Option<[u8; 4]>,
}

impl Default for EvaluatedFrame {
    fn default() -> Self {
        Self {
            time_ms: 0.0,
            frame_index: 0,
            clips: Vec::new(),
            global_grading: GlobalGradingParams::default(),
            background_color: Some([0, 0, 0, 255]),
        }
    }
}

pub struct EvaluatedClip {
    pub clip_id: String,
    pub clip_type: ClipType,
    pub visible: bool,
    pub z_index: i32,
    pub transform: EvaluatedTransform,
    pub compositing: EvaluatedCompositing,
    pub effects: Vec<EvaluatedEffect>,
    pub crop: Option<Crop>,
    pub typography: Option<EvaluatedTypography>,
    pub media: Option<MediaRef>,
    pub transition_opacity: f64,
    pub additive_blend: bool,
    pub is_adjustment: bool,
    pub is_colormatte: bool,
    pub colormatte_color: Option<[u8; 4]>,
    pub shape: Option<ShapeStyle>,
    pub merged_clip_data: Option<Vec<MergedClipEntry>>,
    pub track_type: String,
    pub track_order: u32,
    pub masks: Vec<Mask>,
    /// Non-dissolve transition kind this clip is part of (None = no transition or dissolve).
    pub transition_kind: Option<String>,
    /// Parameters for the non-dissolve transition (e.g., direction for push).
    pub transition_params: HashMap<String, f64>,
    /// The paired clip ID for this transition (outgoing clip has incoming ID, and vice versa).
    pub transition_pair_clip_id: Option<String>,
    /// Transition progress [0,1] — 0 = all A visible, 1 = all B visible.
    pub transition_progress: f64,
    /// Edge-placement role: true when this clip is the INCOMING side (IN
    /// placement, black → clip) of an edge transition; false when it is the
    /// OUTGOING side (OUT placement, clip → black). Ignored for BETWEEN.
    pub transition_is_incoming: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipType {
    Video,
    Image,
    Text,
    Caption,
    Audio,
    Adjustment,
    ColorMatte,
    Merged,
    Shape,
    MotionGraphic,
    Illustration,
    Overlay,
}

/// Canonical shape-clip style parsed from `clip.details` — a faithful port of
/// the preview's `player/items/shape.tsx` (solid rect + background color +
/// border radius via `calculateContainerStyles`).
#[derive(Clone, Debug)]
pub struct ShapeStyle {
    /// Fill color in RGBA. Defaults to the preview's `#808080` fallback.
    pub fill: [u8; 4],
    /// Border radius as a fraction (0..1) of half the smaller rect dimension.
    /// 0 = square corners.
    pub border_radius_norm: f64,
}

/// Parse a `#RRGGBB` or `#RRGGBBAA` hex color string into RGBA.
pub fn parse_hex_color(hex: &str) -> Option<[u8; 4]> {
    let hex = hex.trim_start_matches('#');
    let parse = |s: &str| u8::from_str_radix(s, 16).ok();
    match hex.len() {
        6 => Some([
            parse(&hex[0..2])?,
            parse(&hex[2..4])?,
            parse(&hex[4..6])?,
            255,
        ]),
        8 => Some([
            parse(&hex[0..2])?,
            parse(&hex[2..4])?,
            parse(&hex[4..6])?,
            parse(&hex[6..8])?,
        ]),
        _ => None,
    }
}

pub struct EvaluatedTransform {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotate: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub width: f64,
    pub height: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

pub struct EvaluatedCompositing {
    pub opacity: f64,
    pub blend_mode: BlendMode,
    pub blend_mode_param: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum BlendMode {
    Normal,
    Dissolve,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    // Premiere 27 — subtractive/additive/complex/difference extensions
    LinearBurn,
    DarkerColor,
    LinearDodge,
    LighterColor,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Subtract,
    Divide,
}

/// Technology family — classifies where an effect runs in the pipeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TechnologyFamily {
    /// CPU-native Rust implementation (current renderer)
    Native,
    /// CSS filter equivalent (brightness, contrast, blur, etc.)
    CssFilter,
    /// WebGL/GPU shader effect
    WebGl,
    /// GPU compute shader effect
    GpuCompute,
}

impl TechnologyFamily {
    pub fn classify(kind: &str) -> Self {
        match kind {
            // CSS filter equivalents — implemented natively but conceptually CSS filters
            "brightness" | "contrast" | "saturate" | "saturation" | "hue-rotate" | "sepia"
            | "grayscale" | "invert" | "blur" | "gaussian-blur" => TechnologyFamily::CssFilter,
            // GPU-class effects — currently run on CPU but belong in GPU pipeline
            "sharpen"
            | "unsharp-mask"
            | "camera-blur"
            | "directional-blur"
            | "reduce-interlace-flicker" => TechnologyFamily::GpuCompute,
            // Color grading — native matrix ops
            "tint"
            | "color-balance"
            | "extract"
            | "lumetri-color"
            | "asc-cdl"
            | "brightness-contrast"
            | "levels"
            | "procamp"
            | "posterize"
            | "video-limiter"
            | "lighting-effects"
            | "glow" => TechnologyFamily::Native,
            // Post-process / compositing-level
            "drop-shadow" | "offset" | "basic-3d" | "flip" => TechnologyFamily::Native,
            _ => TechnologyFamily::Native,
        }
    }
}

/// Pipeline stage — where an effect applies in the canonical render order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum PipelineStage {
    /// Applied BEFORE crop (GPU effects, inner CSS filter)
    PreCrop = 0,
    /// Applied AFTER crop (legacy CSS filter on outer element)
    PostCrop = 1,
    /// Transform-level operations (flip, offset)
    TransformSpace = 2,
    /// Compositing-level (drop-shadow, etc.)
    Compositing = 3,
}

impl PipelineStage {
    pub fn for_effect(kind: &str) -> Self {
        match kind {
            // All CSS filter effects run in the filter pipeline (pre-crop for inner div)
            "brightness"
            | "contrast"
            | "saturate"
            | "saturation"
            | "hue-rotate"
            | "sepia"
            | "grayscale"
            | "invert"
            | "blur"
            | "gaussian-blur"
            | "sharpen"
            | "unsharp-mask"
            | "camera-blur"
            | "directional-blur"
            | "reduce-interlace-flicker"
            | "tint"
            | "color-balance"
            | "extract"
            | "lumetri-color"
            | "asc-cdl"
            | "brightness-contrast"
            | "levels"
            | "procamp"
            | "posterize"
            | "video-limiter"
            | "lighting-effects"
            | "glow" => PipelineStage::PreCrop,
            // Transform-space effects
            "flip" | "offset" | "basic-3d" => PipelineStage::TransformSpace,
            // Compositing effects
            "drop-shadow" => PipelineStage::Compositing,
            _ => PipelineStage::PreCrop,
        }
    }
}

/// Canonical effect parameters in factor space (1.0 = identity).
///
/// This is the single contract consumed by BOTH the CPU and GPU renderers.
/// The evaluation layer normalizes browser-space UI values (percentages,
/// pixel radii, etc.) into this struct exactly once, so renderers never
/// parse browser JSON keys themselves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct EffectParams {
    /// Brightness factor — 1.0 = identity (CSS `brightness(N)`).
    pub brightness: f32,
    /// Contrast factor — 1.0 = identity (CSS `contrast(N)`).
    pub contrast: f32,
    /// Saturation factor — 1.0 = identity (CSS `saturate(N)`).
    pub saturation: f32,
    /// Hue rotation in degrees.
    pub hue_rotate_deg: f32,
    /// Sepia amount 0..1.
    pub sepia: f32,
    /// Grayscale amount 0..1.
    pub grayscale: f32,
    /// Invert amount 0..1.
    pub invert: f32,
    /// Blur radius in pixels.
    pub blur_radius: f32,
    /// Gaussian blur axes: 0 = both, 1 = horizontal only, 2 = vertical only.
    pub gaussian_dimensions: f32,
    /// Gaussian blur: clamp UV at edges (browser "Repeat Edge Pixels", default true).
    pub gaussian_repeat_edge: bool,
    /// Sharpen amount.
    pub sharpen: f32,
    /// Tint color 0..255 (RGB). Legacy multiply-tint (kept for old snapshots).
    pub tint: [f32; 3],
    /// Tint amount 0..1.
    pub tint_amount: f32,
    /// Tint duotone: color that luminance 0 maps to (0..255 RGB).
    pub tint_black: [f32; 3],
    /// Tint duotone: color that luminance 1 maps to (0..255 RGB).
    pub tint_white: [f32; 3],
    /// Color balance — shadows/midtones/highlights RGB offsets.
    pub shadows: [f32; 3],
    pub midtones: [f32; 3],
    pub highlights: [f32; 3],
    /// Extract (luma matte) parameters.
    pub extract_black: f32,
    pub extract_white: f32,
    pub extract_softness: f32,
    pub extract_invert: bool,
    /// Lumetri: exposure, contrast, highlights, shadows, whites, blacks, saturation.
    pub lumetri: [f32; 7],
    /// Lumetri white balance temperature (-100..100).
    pub lumetri_temperature: f32,
    /// Lumetri white balance tint (-100..100).
    pub lumetri_tint: f32,
    /// ASC-CDL: slopeRGB, offsetRGB, powerRGB, saturation.
    pub asc_cdl: [f32; 10],
    /// Whether the effect is muted (browser `__muted: true`).
    pub muted: bool,
    /// Levels: input black level (0..255).
    pub levels_input_black: f32,
    /// Levels: input white level (0..255).
    pub levels_input_white: f32,
    /// Levels: gamma (midtone) correction.
    pub levels_gamma: f32,
    /// Levels: output black level (0..255).
    pub levels_output_black: f32,
    /// Levels: output white level (0..255).
    pub levels_output_white: f32,
    /// ProcAmp: brightness factor (0..200, 100 = identity).
    pub procamp_brightness: f32,
    /// ProcAmp: contrast factor (0..200, 100 = identity).
    pub procamp_contrast: f32,
    /// ProcAmp: saturation factor (0..200, 100 = identity).
    pub procamp_saturation: f32,
    /// ProcAmp: hue rotation in degrees (-180..180).
    pub procamp_hue: f32,
    /// Posterize: number of quantization levels (2..32).
    pub posterize_levels: f32,
    /// Video Limiter: maximum luma (50..109 as percent, 100 = identity).
    pub video_limiter_max_luma: f32,
    /// Video Limiter: minimum luma (-7..7.5 as percent).
    pub video_limiter_min_luma: f32,
    /// Lighting Effects: intensity factor (0..300, 100 = identity).
    pub lighting_intensity: f32,
    /// Lighting Effects: ambient light factor (0..100, 30 = default).
    pub lighting_ambient: f32,
    /// Lighting Effects: light type (0=spot, 1=directional, 2=omni).
    pub lighting_light_type: u32,
    /// Lighting Effects: light color RGB 0..255.
    pub lighting_light_color: [f32; 3],
    /// Glow: amount factor (0..100, 20 = default).
    pub glow_amount: f32,
    /// Glow: radius in pixels.
    pub glow_radius: f32,
    /// Camera Blur: blur percent (0..100).
    pub camera_blur_percent: f32,
    /// Directional Blur: angle in degrees (0..360).
    pub directional_blur_angle: f32,
    /// Directional Blur: blur length in pixels (0..200).
    pub directional_blur_length: f32,
    /// Unsharp Mask: amount factor (0..500, 0 = default).
    pub unsharp_amount: f32,
    /// Unsharp Mask: radius in pixels (0.1..64).
    pub unsharp_radius: f32,
    /// Unsharp Mask: threshold (0..255).
    pub unsharp_threshold: f32,
    /// Reduce Interlace Flicker: softness (0..1).
    pub reduce_flicker_softness: f32,
    // ── CSS-FX family (distort + FilmImpact looks) ──
    // The browser preview renders these via simple CSS approximations
    // (buildFilter in video-effects.ts); these canonical fields reproduce
    // exactly that math so native export matches the preview.
    /// Output opacity multiplier (fi-alpha-fx, fi-edge-glow-fx). 1 = identity.
    pub fx_opacity: f32,
    /// Uniform scale about center (magnify, twirl, spherize, lens-distortion).
    pub fx_scale: f32,
    /// Horizontal mirror (fi-mirror scaleX(-1)).
    pub fx_flip_x: bool,
    /// Translation in px (offset, fi-camera-shake-fx).
    pub fx_translate: [f32; 2],
    /// Rotation in degrees about center (twirl).
    pub fx_rotate_deg: f32,
    /// Mosaic block size in px (fi-mosaic-fx). 0 = off.
    pub fx_mosaic_block: f32,
    /// Corner radius as % of box dims (fi-rounded-crop-fx, spherize,
    /// lens-distortion bulge). 0 = square.
    pub fx_corner_radius_pct: f32,
    /// Vignette strength 0..1 and midpoint 0..1 (fi-vignette-fx).
    pub fx_vignette_amount: f32,
    pub fx_vignette_mid: f32,
    /// Inner rectangular frame band (fi-stroke-fx outline): size px, alpha,
    /// RGB 0..255.
    pub fx_ring_size_px: f32,
    pub fx_ring_alpha: f32,
    pub fx_ring_color: [f32; 3],
    // ── Lumetri Phase B: wheels / curves / HSL secondary / creative / vignette ──
    // Ported 1:1 from the per-clip preview pipeline (gpu-video-wrapper.tsx),
    // including the preview's exact section ORDER: basic → RGB curves →
    // hue/sat curves → creative sharpen → color wheels → tonal → creative →
    // HSL secondary → vignette.
    /// Color wheels: shadows/midtones/highlights RGB offsets (-100..100).
    pub lumetri_wheel_shadows: [f32; 3],
    pub lumetri_wheel_midtones: [f32; 3],
    pub lumetri_wheel_highlights: [f32; 3],
    /// Creative: saturation percent (0..200, 100 = identity).
    pub lumetri_creative_saturation: f32,
    /// Creative: vibrance (-100..100).
    pub lumetri_vibrance: f32,
    /// Creative: faded film (-100..100).
    pub lumetri_faded_film: f32,
    /// Creative: sharpen amount (0..500; preview applies `* 0.1` Laplacian).
    pub lumetri_sharpen: f32,
    /// Creative: shadow/highlight tint RGB (-100..100) and balance (-100..100).
    pub lumetri_shadow_tint: [f32; 3],
    pub lumetri_highlight_tint: [f32; 3],
    pub lumetri_tint_balance: f32,
    /// Vignette: enabled/invert + amount (-100..100), midpoint (0..100),
    /// roundness (-100..100), feather (0..100).
    pub lumetri_vignette_enabled: bool,
    pub lumetri_vignette_invert: bool,
    pub lumetri_vignette_amount: f32,
    pub lumetri_vignette_midpoint: f32,
    pub lumetri_vignette_roundness: f32,
    pub lumetri_vignette_feather: f32,
    /// HSL secondary: enabled/invert + selector ranges (hueMin/hueMax 0..360,
    /// satMin/satMax 0..100, lumMin/lumMax 0..100) + correction color RGB
    /// (-100..100) + correction (saturation, contrast, temperature, tint,
    /// sharpen) + refine (denoise, blur).
    pub lumetri_hsl_enabled: bool,
    pub lumetri_hsl_invert: bool,
    pub lumetri_hsl_ranges: [f32; 6],
    pub lumetri_hsl_color: [f32; 3],
    pub lumetri_hsl_saturation: f32,
    pub lumetri_hsl_contrast: f32,
    pub lumetri_hsl_temperature: f32,
    pub lumetri_hsl_tint: f32,
    pub lumetri_hsl_sharpen: f32,
    pub lumetri_hsl_denoise: f32,
    pub lumetri_hsl_blur: f32,
    /// RGB curves (TRUE per-channel piecewise-linear — locked decision):
    /// per-channel control points normalized to 0..1 (input AND output),
    /// sorted ascending by x, up to 8 per channel; count 0 = identity.
    /// Order: master, red, green, blue.
    pub lumetri_rgb_curve_counts: [f32; 4],
    #[serde(serialize_with = "serialize_f32_64")]
    pub lumetri_rgb_curves: [f32; 64],
    /// Hue/sat curves: 5 curve types × up to 10 points in 0..255 UI space
    /// (sorted by x); count 0 = inactive. Order: hueVsSat, hueVsHue,
    /// hueVsLuma, lumaVsSat, satVsSat.
    pub lumetri_hue_sat_counts: [f32; 5],
    #[serde(serialize_with = "serialize_f32_100")]
    pub lumetri_hue_sat_curves: [f32; 100],
}

/// serde: large f32 arrays have no built-in Serialize impl — serialize as a
/// plain JSON sequence.
fn serialize_f32_64<S: serde::Serializer>(v: &[f32; 64], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(v.iter())
}

fn serialize_f32_100<S: serde::Serializer>(v: &[f32; 100], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(v.iter())
}

impl Default for EffectParams {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            hue_rotate_deg: 0.0,
            sepia: 0.0,
            grayscale: 0.0,
            invert: 0.0,
            blur_radius: 0.0,
            gaussian_dimensions: 0.0,
            gaussian_repeat_edge: true,
            sharpen: 0.0,
            tint: [255.0, 255.0, 255.0],
            tint_amount: 0.0,
            tint_black: [0.0, 0.0, 0.0],
            tint_white: [255.0, 255.0, 255.0],
            shadows: [0.0; 3],
            midtones: [0.0; 3],
            highlights: [0.0; 3],
            extract_black: 0.0,
            extract_white: 255.0,
            extract_softness: 0.0,
            extract_invert: false,
            lumetri: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            lumetri_temperature: 0.0,
            lumetri_tint: 0.0,
            asc_cdl: [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            muted: false,
            levels_input_black: 0.0,
            levels_input_white: 255.0,
            levels_gamma: 1.0,
            levels_output_black: 0.0,
            levels_output_white: 255.0,
            procamp_brightness: 1.0,
            procamp_contrast: 1.0,
            procamp_saturation: 1.0,
            procamp_hue: 0.0,
            posterize_levels: 6.0,
            video_limiter_max_luma: 100.0,
            video_limiter_min_luma: 0.0,
            lighting_intensity: 1.0,
            lighting_ambient: 0.3,
            lighting_light_type: 0,
            lighting_light_color: [255.0, 255.0, 255.0],
            glow_amount: 0.2,
            glow_radius: 10.0,
            camera_blur_percent: 0.0,
            directional_blur_angle: 0.0,
            directional_blur_length: 10.0,
            unsharp_amount: 0.0,
            unsharp_radius: 1.0,
            unsharp_threshold: 0.0,
            reduce_flicker_softness: 0.0,
            fx_opacity: 1.0,
            fx_scale: 1.0,
            fx_flip_x: false,
            fx_translate: [0.0, 0.0],
            fx_rotate_deg: 0.0,
            fx_mosaic_block: 0.0,
            fx_corner_radius_pct: 0.0,
            fx_vignette_amount: 0.0,
            fx_vignette_mid: 0.5,
            fx_ring_size_px: 0.0,
            fx_ring_alpha: 0.0,
            fx_ring_color: [255.0, 255.0, 255.0],
            lumetri_wheel_shadows: [0.0; 3],
            lumetri_wheel_midtones: [0.0; 3],
            lumetri_wheel_highlights: [0.0; 3],
            lumetri_creative_saturation: 100.0,
            lumetri_vibrance: 0.0,
            lumetri_faded_film: 0.0,
            lumetri_sharpen: 0.0,
            lumetri_shadow_tint: [0.0; 3],
            lumetri_highlight_tint: [0.0; 3],
            lumetri_tint_balance: 0.0,
            lumetri_vignette_enabled: false,
            lumetri_vignette_invert: false,
            lumetri_vignette_amount: 0.0,
            lumetri_vignette_midpoint: 50.0,
            lumetri_vignette_roundness: 0.0,
            lumetri_vignette_feather: 50.0,
            lumetri_hsl_enabled: false,
            lumetri_hsl_invert: false,
            lumetri_hsl_ranges: [0.0, 360.0, 0.0, 100.0, 0.0, 100.0],
            lumetri_hsl_color: [0.0; 3],
            lumetri_hsl_saturation: 0.0,
            lumetri_hsl_contrast: 0.0,
            lumetri_hsl_temperature: 0.0,
            lumetri_hsl_tint: 0.0,
            lumetri_hsl_sharpen: 0.0,
            lumetri_hsl_denoise: 0.0,
            lumetri_hsl_blur: 0.0,
            lumetri_rgb_curve_counts: [0.0; 4],
            lumetri_rgb_curves: [0.0; 64],
            lumetri_hue_sat_counts: [0.0; 5],
            lumetri_hue_sat_curves: [0.0; 100],
        }
    }
}

impl EffectParams {
    /// Normalize browser-space effect params (already keyframe-resolved,
    /// still in browser UI units) into canonical factor space.
    ///
    /// Browser semantics (from video-effects.ts controls):
    /// - brightness/contrast/saturation: percent, 0..200, 100 = identity
    /// - sepia `amount`: percent 0..100 → 0..1
    /// - invert `invertAmount`: percent 0..100 → 0..1
    /// - tint `tintAmount`: percent 0..100 → 0..1
    /// - gaussian-blur `bluriness`: px
    /// - hue-rotate `hueRotate`: degrees
    /// - color-balance `shadow*/midtone*/highlight*`: offset -100..100
    /// - extract `blackInput`/`whiteInput`: 0..255
    pub fn from_browser(kind: &str, browser: &HashMap<String, f64>) -> Self {
        let mut p = Self::default();
        let get = |k: &str, def: f64| browser.get(k).copied().unwrap_or(def);
        match kind {
            "brightness" => p.brightness = (get("brightness", 100.0) / 100.0) as f32,
            "contrast" => p.contrast = (get("contrast", 100.0) / 100.0) as f32,
            "saturate" | "saturation" => {
                p.saturation = (get("saturation", 100.0) / 100.0) as f32;
            }
            "hue-rotate" => p.hue_rotate_deg = get("hueRotate", 0.0) as f32,
            "sepia" => p.sepia = (get("amount", 100.0) / 100.0) as f32,
            "grayscale" => p.grayscale = (get("grayscale", 0.0) / 100.0).clamp(0.0, 1.0) as f32,
            "invert" => p.invert = (get("invertAmount", 100.0) / 100.0) as f32,
            "blur" | "gaussian-blur" => {
                p.blur_radius = get("bluriness", 0.0).max(get("radius", 0.0)) as f32;
                let dims = get("__gb_dimensions", 0.0);
                p.gaussian_dimensions = (dims.clamp(0.0, 2.0)) as f32;
                p.gaussian_repeat_edge = get("__gb_repeat_edge", 1.0) > 0.5;
            }
            "sharpen" => p.sharpen = (get("sharpenAmount", 0.0) / 100.0) as f32,
            "tint" => {
                // Duotone (matches the browser preview): luminance 0 maps to
                // tintBlack, luminance 1 maps to tintWhite, blended by amount.
                // mapBlack/mapWhite arrive as hex strings and are decoded into
                // tintBlackR/G/B + tintWhiteR/G/B by evaluate_effect.
                p.tint_black = [
                    get("tintBlackR", 0.0).clamp(0.0, 255.0) as f32,
                    get("tintBlackG", 0.0).clamp(0.0, 255.0) as f32,
                    get("tintBlackB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.tint_white = [
                    get("tintWhiteR", 255.0).clamp(0.0, 255.0) as f32,
                    get("tintWhiteG", 255.0).clamp(0.0, 255.0) as f32,
                    get("tintWhiteB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.tint_amount = (get("tintAmount", 100.0) / 100.0).clamp(0.0, 1.0) as f32;
                // Legacy multiply-tint fields stay identity so nothing else
                // accidentally applies them.
                p.tint = [255.0, 255.0, 255.0];
            }
            "color-balance" => {
                // Browser sliders are -100..100 percent; canonical offsets are
                // -1..1 so the same additive math works in 0..1 shader space.
                p.shadows = [
                    (get("shadowRed", 0.0) / 100.0) as f32,
                    (get("shadowGreen", 0.0) / 100.0) as f32,
                    (get("shadowBlue", 0.0) / 100.0) as f32,
                ];
                p.midtones = [
                    (get("midtoneRed", 0.0) / 100.0) as f32,
                    (get("midtoneGreen", 0.0) / 100.0) as f32,
                    (get("midtoneBlue", 0.0) / 100.0) as f32,
                ];
                p.highlights = [
                    (get("highlightRed", 0.0) / 100.0) as f32,
                    (get("highlightGreen", 0.0) / 100.0) as f32,
                    (get("highlightBlue", 0.0) / 100.0) as f32,
                ];
            }
            "extract" => {
                p.extract_black = get("blackInput", 0.0) as f32;
                p.extract_white = get("whiteInput", 255.0) as f32;
                p.extract_softness = get("softness", 0.0) as f32;
                p.extract_invert = get("invert", 0.0) > 0.5;
            }
            "lumetri-color" => {
                // Flat keys are filled by evaluate_effect's nested extraction
                // (LumetriColorPanel deep-merges nested objects). Saturation
                // arrives already normalized to factor space (1.0 = identity).
                p.lumetri = [
                    get("exposure", 0.0) as f32,
                    get("contrast", 0.0) as f32,
                    get("highlights", 0.0) as f32,
                    get("shadows", 0.0) as f32,
                    get("whites", 0.0) as f32,
                    get("blacks", 0.0) as f32,
                    get("saturation", 1.0) as f32,
                ];
                p.lumetri_temperature = get("temperature", 0.0) as f32;
                p.lumetri_tint = get("tint", 0.0) as f32;

                // ── Phase B ──
                p.lumetri_wheel_shadows = [
                    get("wheelShadowR", 0.0) as f32,
                    get("wheelShadowG", 0.0) as f32,
                    get("wheelShadowB", 0.0) as f32,
                ];
                p.lumetri_wheel_midtones = [
                    get("wheelMidtoneR", 0.0) as f32,
                    get("wheelMidtoneG", 0.0) as f32,
                    get("wheelMidtoneB", 0.0) as f32,
                ];
                p.lumetri_wheel_highlights = [
                    get("wheelHighlightR", 0.0) as f32,
                    get("wheelHighlightG", 0.0) as f32,
                    get("wheelHighlightB", 0.0) as f32,
                ];
                p.lumetri_creative_saturation = get("creativeSaturation", 100.0) as f32;
                p.lumetri_vibrance = get("creativeVibrance", 0.0) as f32;
                p.lumetri_faded_film = get("creativeFadedFilm", 0.0) as f32;
                p.lumetri_sharpen = get("creativeSharpen", 0.0) as f32;
                p.lumetri_shadow_tint = [
                    get("shadowTintR", 0.0) as f32,
                    get("shadowTintG", 0.0) as f32,
                    get("shadowTintB", 0.0) as f32,
                ];
                p.lumetri_highlight_tint = [
                    get("highlightTintR", 0.0) as f32,
                    get("highlightTintG", 0.0) as f32,
                    get("highlightTintB", 0.0) as f32,
                ];
                p.lumetri_tint_balance = get("tintBalance", 0.0) as f32;
                p.lumetri_vignette_enabled = get("vignetteEnabled", 0.0) > 0.5;
                p.lumetri_vignette_invert = get("vignette_invert", 0.0) > 0.5;
                p.lumetri_vignette_amount = get("vignette_amount", 0.0) as f32;
                p.lumetri_vignette_midpoint = get("vignette_midpoint", 50.0) as f32;
                p.lumetri_vignette_roundness = get("vignette_roundness", 0.0) as f32;
                p.lumetri_vignette_feather = get("vignette_feather", 50.0) as f32;
                p.lumetri_hsl_enabled = get("hslEnabled", 0.0) > 0.5;
                p.lumetri_hsl_invert = get("hslInvert", 0.0) > 0.5;
                p.lumetri_hsl_ranges = [
                    get("hslHueMin", 0.0) as f32,
                    get("hslHueMax", 360.0) as f32,
                    get("hslSatMin", 0.0) as f32,
                    get("hslSatMax", 100.0) as f32,
                    get("hslLumMin", 0.0) as f32,
                    get("hslLumMax", 100.0) as f32,
                ];
                p.lumetri_hsl_color = [
                    get("hslColorR", 0.0) as f32,
                    get("hslColorG", 0.0) as f32,
                    get("hslColorB", 0.0) as f32,
                ];
                p.lumetri_hsl_saturation = get("hslSaturation", 0.0) as f32;
                p.lumetri_hsl_contrast = get("hslContrast", 0.0) as f32;
                p.lumetri_hsl_temperature = get("hslTemperature", 0.0) as f32;
                p.lumetri_hsl_tint = get("hslTint", 0.0) as f32;
                p.lumetri_hsl_sharpen = get("hslSharpen", 0.0) as f32;
                p.lumetri_hsl_denoise = get("hslDenoise", 0.0) as f32;
                p.lumetri_hsl_blur = get("hslBlur", 0.0) as f32;

                // RGB curve points (normalized 0..1, sorted, capped at 8 per
                // channel by the flattener).
                for ch in 0..4usize {
                    let n_key = format!("__lc_rgb_{ch}_n");
                    let count = get(&n_key, 0.0).min(8.0).max(0.0);
                    p.lumetri_rgb_curve_counts[ch] = count as f32;
                    for i in 0..8usize {
                        let x = get(&format!("__lc_rgb_{ch}_{i}_x"), 0.0).clamp(0.0, 1.0) as f32;
                        let y = get(&format!("__lc_rgb_{ch}_{i}_y"), 0.0).clamp(0.0, 1.0) as f32;
                        p.lumetri_rgb_curves[ch * 16 + i * 2] = x;
                        p.lumetri_rgb_curves[ch * 16 + i * 2 + 1] = y;
                    }
                }
                // Hue/sat curve points (raw 0..255 UI space, sorted, capped
                // at 10 per curve by the flattener).
                for ci in 0..5usize {
                    let n_key = format!("__lc_hs_{ci}_n");
                    let count = get(&n_key, 0.0).min(10.0).max(0.0);
                    p.lumetri_hue_sat_counts[ci] = count as f32;
                    for i in 0..10usize {
                        let x = get(&format!("__lc_hs_{ci}_{i}_x"), 0.0) as f32;
                        let y = get(&format!("__lc_hs_{ci}_{i}_y"), 128.0) as f32;
                        p.lumetri_hue_sat_curves[ci * 20 + i * 2] = x;
                        p.lumetri_hue_sat_curves[ci * 20 + i * 2 + 1] = y;
                    }
                }
            }
            "asc-cdl" => {
                p.asc_cdl = [
                    get("slopeR", 1.0) as f32,
                    get("slopeG", 1.0) as f32,
                    get("slopeB", 1.0) as f32,
                    get("offsetR", 0.0) as f32,
                    get("offsetG", 0.0) as f32,
                    get("offsetB", 0.0) as f32,
                    get("powerR", 1.0) as f32,
                    get("powerG", 1.0) as f32,
                    get("powerB", 1.0) as f32,
                    get("saturation", 1.0) as f32,
                ];
            }
            // ── Adjust family (browser offset-percent → canonical factor) ──
            "brightness-contrast" => {
                p.brightness = (1.0 + get("brightness", 0.0) / 100.0) as f32;
                p.contrast = (1.0 + get("contrast", 0.0) / 100.0) as f32;
            }
            "levels" => {
                p.levels_input_black = get("inputBlack", 0.0) as f32;
                p.levels_input_white = get("inputWhite", 255.0) as f32;
                p.levels_gamma = get("gamma", 1.0) as f32;
                p.levels_output_black = get("outputBlack", 0.0) as f32;
                p.levels_output_white = get("outputWhite", 255.0) as f32;
            }
            "procamp" => {
                p.procamp_brightness = (1.0 + get("brightness", 0.0) / 100.0) as f32;
                p.procamp_contrast = (1.0 + get("contrast", 0.0) / 100.0) as f32;
                p.procamp_saturation = (1.0 + get("saturation", 0.0) / 100.0) as f32;
                p.procamp_hue = get("hue", 0.0) as f32;
            }
            "posterize" => {
                p.posterize_levels = get("levels", 6.0) as f32;
            }
            "video-limiter" => {
                p.video_limiter_max_luma = get("maxLuma", 100.0) as f32;
                p.video_limiter_min_luma = get("minLuma", 0.0) as f32;
            }
            "lighting-effects" => {
                p.lighting_intensity = (get("intensity", 100.0) / 100.0) as f32;
                p.lighting_ambient = (get("ambientLight", 30.0) / 100.0) as f32;
                p.lighting_light_type = get("lightType", 0.0) as u32;
                p.lighting_light_color = [
                    get("lightColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("lightColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("lightColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "glow" => {
                p.glow_amount = (get("amount", 20.0) / 100.0) as f32;
                p.glow_radius = get("radius", 10.0) as f32;
            }
            // ── Blur & sharpen family ──
            "camera-blur" => {
                p.camera_blur_percent = get("blurPercent", 0.0) as f32;
            }
            "directional-blur" => {
                p.directional_blur_angle = get("angle", 0.0) as f32;
                p.directional_blur_length = get("blurLength", 10.0) as f32;
            }
            "unsharp-mask" => {
                p.unsharp_amount = (get("amount", 0.0) / 100.0) as f32;
                p.unsharp_radius = get("radius", 1.0) as f32;
                p.unsharp_threshold = get("threshold", 0.0) as f32;
            }
            "reduce-interlace-flicker" => {
                p.reduce_flicker_softness = get("softness", 0.0) as f32;
            }
            // ── CSS-FX family: distort + FilmImpact looks ──
            // Each arm reproduces the exact buildFilter math from
            // video-effects.ts (the preview's rendering contract).
            "lens-distortion" => {
                let curv = get("curvature", 0.0);
                p.fx_scale = (1.0 + curv * 0.005) as f32;
                if curv > 0.0 {
                    p.fx_corner_radius_pct = (curv * 0.5) as f32;
                }
            }
            "magnify" => {
                p.fx_scale = (get("magnification", 100.0) / 100.0) as f32;
            }
            "mirror" => {
                let angle = get("reflectionAngle", 0.0);
                p.fx_flip_x = angle >= 90.0 && angle <= 270.0;
            }
            "offset" => {
                p.fx_translate = [get("shiftX", 0.0) as f32, get("shiftY", 0.0) as f32];
            }
            "spherize" => {
                let r = get("radius", 100.0);
                p.fx_scale = (1.0 + r * 0.003) as f32;
                p.fx_corner_radius_pct = (r.abs() * 0.5) as f32;
            }
            "turbulent-displace" => {
                p.blur_radius = (get("displacement", 50.0) * 0.02) as f32;
            }
            "twirl" => {
                let angle = get("angle", 0.0);
                p.fx_rotate_deg = (angle * 0.1) as f32;
                p.fx_scale = (1.0 + angle.abs() * 0.0002) as f32;
            }
            "wave-warp" => {
                p.blur_radius = (get("waveHeight", 50.0) * 0.01) as f32;
            }
            "fi-alpha-fx" => {
                p.fx_opacity = (get("alpha", 100.0) / 100.0).clamp(0.0, 1.0) as f32;
            }
            "fi-blur-fx" => {
                p.blur_radius = (get("amount", 0.0) * 0.3) as f32;
            }
            "fi-vignette-fx" => {
                p.fx_vignette_amount = (get("amount", 50.0) / 100.0).clamp(0.0, 1.0) as f32;
                p.fx_vignette_mid = (get("midpoint", 50.0) / 100.0).clamp(0.0, 1.0) as f32;
            }
            "fi-mosaic-fx" => {
                p.fx_mosaic_block = get("blockWidth", 20.0).max(1.0) as f32;
            }
            "fi-rounded-crop-fx" => {
                p.fx_corner_radius_pct = get("radius", 0.0) as f32;
            }
            "fi-stroke-fx" => {
                p.fx_ring_size_px = get("size", 4.0).max(0.0) as f32;
                // CSS element opacity multiplies content AND outline together.
                p.fx_opacity = (get("opacity", 100.0) / 100.0).clamp(0.0, 1.0) as f32;
                p.fx_ring_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            // fi-long-shadow-fx / fi-echo-glow-fx / fi-edge-glow-fx: the CSS
            // drop-shadow/boxShadow parts render BEHIND the opaque full-frame
            // media, so they are invisible in the preview too; only the alpha
            // component is visible and exported.
            "fi-long-shadow-fx" => {}
            "fi-echo-glow-fx" => {}
            "fi-edge-glow-fx" => {
                p.fx_opacity =
                    (0.5 + get("glowIntensity", 50.0) / 100.0 * 0.5).clamp(0.0, 1.0) as f32;
            }
            "fi-rgb-split-fx" => {
                let amt = get("amount", 0.0);
                p.blur_radius = (amt * 0.05) as f32;
                p.saturation = (1.0 + amt * 0.02) as f32;
            }
            "fi-bokeh-blur-fx" => {
                p.blur_radius = (get("amount", 0.0) * 0.2) as f32;
                p.brightness = (1.0 + get("highlightBoost", 0.0) / 100.0 * 0.3) as f32;
            }
            "fi-focus-blur-fx" => {
                p.blur_radius = (get("amount", 0.0) * 0.1) as f32;
            }
            "fi-glint-fx" => {
                p.brightness = 1.1;
            }
            "fi-light-leaks-fx" => {
                let intensity = get("intensity", 50.0) / 100.0;
                let warmth = get("warmth", 0.0);
                let hue = if warmth > 0.0 { -20.0 } else { 180.0 };
                p.brightness = (1.0 + intensity * 0.3) as f32;
                p.hue_rotate_deg = (hue * (warmth.abs() / 100.0)) as f32;
                p.saturation = (1.0 + intensity * 0.5) as f32;
            }
            "fi-volumetric-rays-fx" => {
                let intensity = get("intensity", 50.0) / 100.0;
                p.brightness = (1.0 + intensity * 0.4) as f32;
                p.blur_radius = intensity as f32;
            }
            "fi-wonder-glow-fx" => {
                let amt = get("glowAmount", 50.0) / 100.0;
                let r = get("glowRadius", 15.0);
                p.blur_radius = (r * 0.2) as f32;
                p.brightness = (1.0 + amt * 0.3) as f32;
            }
            "fi-camera-shake-fx" => {
                let intensity = get("intensity", 10.0);
                p.fx_translate = [(intensity * 0.05) as f32, (intensity * 0.03) as f32];
            }
            _ => {}
        }
        p
    }
}

pub struct EvaluatedEffect {
    pub effect_id: String,
    pub kind: String,
    pub params: EffectParams,
    pub order: u32,
    pub technology_family: TechnologyFamily,
    pub pipeline_stage: PipelineStage,
    /// Canonical effect masks (`params.effectMasks`, same schema as clip
    /// opacity masks). Empty = no masking (pipeline unchanged).
    /// Semantic contract: mask = spatial selector for the effect —
    /// `output = input * (1 - coverage) + effect(input) * coverage`.
    pub masks: Vec<Mask>,
}

pub struct Crop {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

pub struct MediaRef {
    pub src: String,
    pub local_time_ms: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvaluatedTypography {
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: f64,
    pub color: String,
    pub text_align: String,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub box_shadow: Option<BoxShadow>,
    pub stroke: Option<Stroke>,
    pub text_gradient: Option<TextGradient>,
    pub glow: Option<Glow>,
    pub letter_spacing: f64,
    pub line_height: f64,
    pub font_style: String,
    pub text_transform: String,
    pub text_decoration: String,
    pub word_spacing: f64,
    pub word_break: String,
    pub writing_mode: String,
    pub max_width: f64,
    pub stroke_layers: Vec<Stroke>,
    pub glow_layers: Vec<Glow>,
    pub shadow_layers: Vec<BoxShadow>,
    /// Glyph text-shadow layers from `effects.shadow` (the editor's Text
    /// Shadow control) — ALL enabled layers, in order. Preview paints every
    /// layer as a CSS `text-shadow` on the glyphs; the renderer draws them
    /// all behind the glyph run. Distinct from `shadow_layers`, which holds
    /// BOX shadows (`boxShadow` legacy source).
    pub glyph_shadow_layers: Vec<BoxShadow>,
    /// Effect outline layers (`effects.outline.layers[]`). Preview renders
    /// these as an OUTER transparent-fill stroke wrapper, distinct from
    /// `stroke_layers` (centered). The renderer draws them outside the glyph
    /// edge (full-width outward dilation, no fill).
    pub outline_layers: Vec<Stroke>,
    pub background_gradient: Option<TextGradient>,
    pub words: Vec<WordLayout>,
    /// Immutable LayoutResult (§3 of TRANSFORM_CONTRACT.md) — box, pivot,
    /// baseline, content bounds, line metrics, and the deterministic layout
    /// hash. Produced once by `build_layout`; never mutated downstream.
    pub layout: LayoutResult,
    /// Clip-level container background for boxed text. For the "boxed" caption
    /// modes (`splitBlocks` / `stackedLines` / `doubleLine`) AND plain text the
    /// browser paints ONE container-level background from the clip-level `box*`
    /// fields, spanning the whole run (Preview's "text run background"). The
    /// rasterizer draws this behind the words instead of per-word backgrounds,
    /// which are suppressed whenever `caption_group_box` is `Some` and no word
    /// carries its own background override. `None` when no clip-level box is
    /// configured — those clips use the per-word `WordLayout.word_box` path.
    pub caption_group_box: Option<WordBox>,
    /// Canonical projection of the resolved words — the full 55-field per-word
    /// emission mirroring the TS `EvaluatedClip.canonicalWords` contract.
    /// `None` for clips that do not carry canonical words (non-caption text).
    pub canonical_words: Option<Vec<CanonicalWord>>,
    /// Animation/reveal dynamic state for this frame, produced by
    /// `typography::animation::evaluate_dynamic` from the gallery
    /// `animations.*` family and the reveal technology. `None` = static clip
    /// (no animation configured) — the renderer then behaves exactly as
    /// before this field existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<TypographyDynamicState>,
}

/// Renderer-independent animation state for ONE word at one frame. Both
/// animation producers (caption karaoke timeline, gallery engine) fold into
/// this shape; the renderer never knows which producer ran.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WordRenderState {
    pub visible: bool,
    pub opacity: f64,
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
    pub rotation_deg: f64,
    /// `Some(p)` — horizontal wipe at fraction `p` of the word's width
    /// (typewriter / clip-path reveals). `None` — no reveal.
    pub reveal_x: Option<f64>,
}

impl Default for WordRenderState {
    fn default() -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            scale: 1.0,
            translate_x: 0.0,
            translate_y: 0.0,
            rotation_deg: 0.0,
            reveal_x: None,
        }
    }
}

/// Container-level + per-word dynamic state for a typography clip at one
/// frame. The container transform is a similarity transform about the block
/// pivot (uniform scale + rotation + translation), matching the CSS wrapper
/// transform in Preview (`AnimationOverlay.getAnimationOverlayStyle`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TypographyDynamicState {
    pub container_opacity: f64,
    pub container_scale: f64,
    pub container_translate_x: f64,
    pub container_translate_y: f64,
    pub container_rotation_deg: f64,
    /// Whole-block horizontal wipe progress [0..1] (container typewriter).
    pub container_reveal_x: Option<f64>,
    /// Capability warnings for forensic reporting (e.g. degraded 3D modes).
    #[serde(skip_serializing)]
    pub warnings: Vec<String>,
    /// Parallel to `EvaluatedTypography.words`.
    pub words: Vec<WordRenderState>,
}

impl Default for TypographyDynamicState {
    fn default() -> Self {
        Self {
            container_opacity: 1.0,
            container_scale: 1.0,
            container_translate_x: 0.0,
            container_translate_y: 0.0,
            container_rotation_deg: 0.0,
            container_reveal_x: None,
            warnings: Vec::new(),
            words: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BoxShadow {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub color: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stroke {
    pub width: f64,
    pub color: [u8; 4],
}

/// Text gradient: kind ("linear" | "radial"), angle for linear, N stops.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextGradient {
    pub kind: String,
    pub angle: f64,
    pub stops: Vec<(f64, [u8; 4])>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Glow {
    pub amount: f64,
    pub radius: f64,
    pub color: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Border {
    pub width: f64,
    pub color: [u8; 4],
}

/// Box background gradient (linear/radial with 2 stops + angle).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoxGradient {
    pub kind: String,
    pub angle: f64,
    pub color_a: String,
    pub color_b: String,
}

/// Per-word box model (background, padding, radius, border, shadow, gradient).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WordBox {
    pub enabled: bool,
    pub color: [u8; 4],
    pub opacity: f64,
    pub padding_x: f64,
    pub padding_y: f64,
    pub radius_tl: f64,
    pub radius_tr: f64,
    pub radius_bl: f64,
    pub radius_br: f64,
    pub blur: f64,
    pub border: Option<Border>,
    pub shadow: Option<BoxShadow>,
    pub gradient: Option<BoxGradient>,
}

#[derive(Clone, Debug)]
pub struct Mask {
    pub mask_type: MaskShape,
    /// Center x as a fraction of the element width (0..1).
    pub x: f64,
    /// Center y as a fraction of the element height (0..1).
    pub y: f64,
    /// Width as a fraction of the element width (0..1).
    pub width: f64,
    /// Height as a fraction of the element height (0..1).
    pub height: f64,
    pub rotation: f64,
    pub inverted: bool,
    /// Feather distance as a fraction of the element width (0..1). 0 = hard
    /// edge. The visible transition width ≈ this distance, i.e. σ = ½·feather
    /// (see `coverage_at`).
    pub feather_norm: f64,
    /// Rounded-rect corner radius as a fraction of half the smaller rect
    /// dimension (0..1, clamped). 0 = square corners. Ignored for oval/custom.
    pub corner_radius: f64,
    /// Mask strength 0..1 — multiplies the mask coverage. 1 = fully opaque mask.
    pub opacity: f64,
    /// Pen/polygon expansion as a fraction of the element width (0..1).
    /// Shifts the custom-shape SDF by `d - expansion_norm * elem_w` px
    /// (positive dilates, negative erodes), matching the preview's stroke
    /// dilation / miter erosion. Oval/rect pre-apply expansion into their
    /// geometry at canonicalization time, so this field is consumed for
    /// custom shapes only. Defaults to 0 (no shift).
    pub expansion_norm: f64,
    /// Custom polygon vertices in normalized element coordinates (0..1).
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskShape {
    Oval,
    Rectangle,
    Custom,
}

impl Default for Mask {
    fn default() -> Self {
        Self {
            mask_type: MaskShape::Oval,
            x: 0.5,
            y: 0.5,
            width: 0.0,
            height: 0.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm: 0.0,
            points: Vec::new(),
        }
    }
}

impl Mask {
    /// Hard-edge pixel test in normalized element coordinates (0..1). Honors
    /// rectangle corner radius, oval, and real point-in-polygon for custom
    /// paths. Rotation is applied about the mask center. Inversion flips the
    /// result. Feather and opacity are NOT considered here — see `coverage_at`.
    pub fn is_pixel_inside(&self, px: f64, py: f64) -> bool {
        let cx = self.x;
        let cy = self.y;
        let hw = self.width / 2.0;
        let hh = self.height / 2.0;

        // Rotate the sample about the mask center so geometry tests run in the
        // mask's local frame.
        let (rx, ry) = if self.rotation.abs() > 0.001 {
            let rad = self.rotation * std::f64::consts::PI / 180.0;
            let c = rad.cos();
            let s = rad.sin();
            let dx = px - cx;
            let dy = py - cy;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        } else {
            (px, py)
        };

        let inside = match self.mask_type {
            MaskShape::Rectangle => {
                if hw <= 0.0 || hh <= 0.0 {
                    false
                } else {
                    let r = self.corner_radius.clamp(0.0, 1.0);
                    if r <= 0.0 {
                        rx >= cx - hw && rx <= cx + hw && ry >= cy - hh && ry <= cy + hh
                    } else {
                        let ax = (rx - cx).abs() / hw;
                        let ay = (ry - cy).abs() / hh;
                        if ax <= 1.0 - r && ay <= 1.0 - r {
                            true
                        } else if ax > 1.0 || ay > 1.0 {
                            false
                        } else {
                            let dx = ax - (1.0 - r);
                            let dy = ay - (1.0 - r);
                            dx * dx + dy * dy <= r * r
                        }
                    }
                }
            }
            MaskShape::Oval => {
                if hw <= 0.0 || hh <= 0.0 {
                    return false;
                }
                let nx = (rx - cx) / hw;
                let ny = (ry - cy) / hh;
                nx * nx + ny * ny <= 1.0
            }
            MaskShape::Custom => {
                if self.points.len() < 3 {
                    return false;
                }
                point_in_polygon(self.points.iter().copied(), rx, ry)
            }
        };

        if self.inverted {
            !inside
        } else {
            inside
        }
    }

    /// Per-pixel VISIBILITY in 0..1 (the share of the pixel the mask leaves
    /// shown), combining the hard/soft geometry test, Gaussian feather and mask
    /// opacity. This mirrors the preview's SVG mask luminance exactly:
    ///
    /// ```text
    ///   s        = soft shape coverage  (1 inside, 0 outside, feathered by erf)
    ///   normal:   vis = 1 - (1 - s) * opacity   (outside → (1 - opacity), inside → 1)
    ///   inverted: vis = 1 - s * opacity          (inside  → (1 - opacity), outside → 1)
    /// ```
    ///
    /// `elem_w`/`elem_h` are the element (source) pixel dimensions — used to make
    /// the feather band isotropic (σ = feather_norm * elem_w in px) and to evaluate
    /// geometry in pixel space.
    pub fn coverage_at(&self, px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        let s = if self.feather_norm <= 0.0 {
            // Custom polygons with expansion use the SDF even at a hard edge:
            // dilated/eroded membership is a distance predicate
            // (d - expansion_px <= 0) that point-in-polygon cannot express.
            // `is_pixel_inside` already folds in `inverted`; recover the raw
            // geometry-inside so we don't invert twice.
            if self.mask_type == MaskShape::Custom && self.expansion_norm != 0.0 {
                if self.sdf(px, py, elem_w, elem_h) <= 0.0 {
                    1.0
                } else {
                    0.0
                }
            } else if self.is_pixel_inside(px, py) != self.inverted {
                1.0
            } else {
                0.0
            }
        } else {
            let d = self.sdf(px, py, elem_w, elem_h);
            // Feather contract (preview + CPU + GPU identical): the slider
            // value IS the visible transition width, so σ = feather / 2 —
            // the ~±2σ ramp then spans ≈ the feather distance. This matches
            // the preview's feGaussianBlur stdDeviation and the guide ring.
            let sigma = self.feather_norm * elem_w * 0.5;
            if sigma <= 1e-6 {
                if d <= 0.0 {
                    1.0
                } else {
                    0.0
                }
            } else {
                // Exact profile of an ideal step edge convolved with a Gaussian
                // blur of std-dev σ — matches the preview's feGaussianBlur.
                // `d` is negative inside / positive outside, so coverage rises to
                // 1 as we go inside (erf(−∞) = −1).
                0.5 * (1.0 - erf(d / (sigma * std::f64::consts::SQRT_2)))
            }
        };
        if self.inverted {
            1.0 - s * self.opacity
        } else {
            1.0 - (1.0 - s) * self.opacity
        }
    }

    /// Signed distance (px) from `(px, py)` to the mask boundary. Negative =
    /// inside, positive = outside. Geometry is evaluated in pixel space so the
    /// feather band stays isotropic; rotation is applied about the mask center.
    fn sdf(&self, px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        let cx = self.x * elem_w;
        let cy = self.y * elem_h;
        // `px`/`py` arrive in normalized (0..1) element space; convert to the
        // same pixel space used for `cx`/`cy` so the SDF is isotropic.
        let px_px = px * elem_w;
        let py_px = py * elem_h;
        let (rx, ry) = if self.rotation.abs() > 1e-3 {
            let rad = self.rotation * std::f64::consts::PI / 180.0;
            let c = rad.cos();
            let s = rad.sin();
            let dx = px_px - cx;
            let dy = py_px - cy;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        } else {
            (px_px, py_px)
        };

        match self.mask_type {
            MaskShape::Oval => {
                let hx = (self.width / 2.0).max(1e-6) * elem_w;
                let hy = (self.height / 2.0).max(1e-6) * elem_h;
                let nx = (rx - cx) / hx;
                let ny = (ry - cy) / hy;
                // Linearized signed distance of the implicit ellipse
                // g = nx² + ny² − 1 (accurate within the feather band).
                let g = nx * nx + ny * ny - 1.0;
                let grad = (2.0 * (nx / hx)).hypot(2.0 * (ny / hy)).max(1e-9);
                g / grad
            }
            MaskShape::Rectangle => {
                let hx = (self.width / 2.0).max(1e-6) * elem_w;
                let hy = (self.height / 2.0).max(1e-6) * elem_h;
                let cr = (self.corner_radius.clamp(0.0, 1.0) * hx).min(hx).min(hy);
                let qx = (rx - cx).abs() - hx + cr;
                let qy = (ry - cy).abs() - hy + cr;
                let ox = qx.max(0.0);
                let oy = qy.max(0.0);
                let outside = (ox * ox + oy * oy).sqrt();
                let inside = qx.max(qy).min(0.0);
                outside + inside - cr
            }
            MaskShape::Custom => {
                if self.points.len() < 3 {
                    return f64::MAX;
                }
                let pts_px: Vec<(f64, f64)> = self
                    .points
                    .iter()
                    .map(|(x, y)| (x * elem_w, y * elem_h))
                    .collect();
                let d = sd_polygon(&pts_px, rx, ry);
                // Expansion shifts the boundary: positive dilates (a point
                // `e` px outside the original boundary is ON the new one),
                // negative erodes. Mirrors the preview's stroke dilation /
                // miter erosion and the WGSL mask shader.
                d - self.expansion_norm * elem_w
            }
        }
    }

    /// Combined coverage across all masks (union = max). Returns 1.0 when no
    /// masks are present.
    pub fn combined_coverage(masks: &[Mask], px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        let mut coverage = 0.0f64;
        for mask in masks {
            let c = mask.coverage_at(px, py, elem_w, elem_h);
            if c > coverage {
                coverage = c;
            }
        }
        coverage
    }
}

/// Ray-casting point-in-polygon test (winding-independent). Handles convex and
/// concave polygons; `points` must contain at least 3 vertices.
pub fn point_in_polygon(points: impl Iterator<Item = (f64, f64)>, px: f64, py: f64) -> bool {
    let pts: Vec<(f64, f64)> = points.collect();
    if pts.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Abramowitz & Stegun 7.1.26 approximation of the error function (max abs
/// error ~1.5e-7) — used for the Gaussian feather ramp.
pub fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let poly = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let y = 1.0 - poly * (-ax * ax).exp();
    sign * y
}

/// Signed distance (px) from `(px, py)` to a polygon. Negative inside, positive
/// outside. Combines ray-casting inside/outside with nearest-segment distance.
fn sd_polygon(points: &[(f64, f64)], px: f64, py: f64) -> f64 {
    let inside = point_in_polygon(points.iter().copied(), px, py);
    let n = points.len();
    if n < 3 {
        return f64::MAX;
    }
    let mut min_d2 = f64::MAX;
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = a.0 + t * dx;
        let cy = a.1 + t * dy;
        let d2 = (px - cx) * (px - cx) + (py - cy) * (py - cy);
        if d2 < min_d2 {
            min_d2 = d2;
        }
    }
    let d = min_d2.sqrt();
    if inside {
        -d
    } else {
        d
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct WordLayout {
    pub text: String,
    /// Global word index (0-based, across all lines).
    pub index: u32,
    /// Line ordinal this word sits on (0-based).
    pub line_index: u32,
    /// Position within its line (0-based).
    pub position_in_line: u32,
    /// Total word count on its line.
    pub line_word_count: u32,
    /// Absolute per-word timeline window (resolved; start_ms default 0,
    /// end_ms default f64::MAX when the word carries no explicit window).
    pub start_ms: f64,
    pub end_ms: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Whether the current time falls in the per-word active window
    /// (time-based, mirroring the caption layout semantics).
    pub is_active: bool,
    /// Whether the current time is at/past the word's start.
    pub is_appeared: bool,
    /// Whether the word is flagged keyword/power (drives word-behavior modes).
    pub is_keyword: bool,
    pub is_power: bool,
    pub color: String,
    pub opacity: f64,
    pub font_size: f64,
    pub font_weight: f64,
    pub font_family: String,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub color_override: Option<[u8; 4]>,
    pub opacity_override: Option<f64>,
    pub font_size_override: Option<f64>,
    pub font_weight_override: Option<f64>,
    pub font_family_override: Option<String>,
    pub background_color_override: Option<String>,
    pub background_opacity_override: Option<f64>,
    /// Resolved line alignment for this word's line.
    pub text_align: String,
    pub animation: Option<WordAnimation>,
    /// Per-frame animation result: extra opacity multiplier (0..1).
    pub anim_opacity: f64,
    /// Per-frame animation result: horizontal offset in canvas px.
    pub anim_offset_x: f64,
    /// Per-frame animation result: vertical offset in canvas px.
    pub anim_offset_y: f64,
    /// Per-frame animation result: uniform scale factor.
    pub anim_scale: f64,
    /// Per-frame animation result: gaussian blur radius in px.
    pub anim_blur: f64,
    /// Per-frame animation result: clockwise rotation in degrees (2D, around
    /// the word center). Evaluated by the animation evaluator only.
    pub anim_rotation: f64,
    /// Per-word font style ("normal" | "italic" | "oblique") from wordFontStyles map.
    pub font_style: String,
    /// Static per-word rotation in degrees (from wordRotations map).
    pub rotation: f64,
    /// Static per-word scale (from wordScales map).
    pub scale: f64,
    /// Static per-word x offset (from wordXs map).
    pub offset_x: f64,
    /// Static per-word y offset (from wordYs map).
    pub offset_y: f64,
    /// Skew X in degrees.
    pub skew_x_deg: f64,
    /// Skew Y in degrees.
    pub skew_y_deg: f64,
    /// Anchor X (0..1).
    pub anchor_x: f64,
    /// Anchor Y (0..1).
    pub anchor_y: f64,
    /// Static per-word blur radius (from wordBlurAmount map).
    pub blur: f64,
    /// Resolved per-word box model (from box* keys / wordBoxes map).
    pub word_box: Option<WordBox>,
    /// Per-word underline (from wordDecorations map).
    pub underline: bool,
    /// Per-word strikethrough (from wordDecorations map).
    pub strikethrough: bool,
    /// Per-word shadow (from wordShadows map), overrides style layers.
    pub word_shadow: Option<BoxShadow>,
    /// Per-word glow (from wordGlows map), overrides style layers.
    pub word_glow: Option<Glow>,
    /// Per-word stroke (from wordStrokes map), overrides style layers.
    pub word_stroke: Option<Stroke>,
    /// Per-word outline (from wordOutlines map). Distinct from `word_stroke`:
    /// Preview draws stroke centered AND outline as an outer transparent-fill
    /// wrapper when both are set.
    pub outline: Option<Stroke>,
    /// Per-word fill gradient (from wordGradients map), overrides style gradient.
    pub word_gradient: Option<TextGradient>,
    /// Explicit per-word decoration from the `wordDecorations` map (CSS
    /// tokens). Style-level `textDecoration` is deliberately NOT folded into
    /// this: the evaluator keeps style-inherited state only in the
    /// `underline`/`strikethrough` diagnostic flags, so the renderer can
    /// distinguish "the user decorated this word" from "the style decorates
    /// every word" (the latter must consolidate into one continuous line).
    pub decoration_override: Option<String>,
}

/// Canonical per-word data consumed from `details.words[]` plus the parallel
/// per-word override maps (`wordColors`, `wordOpacities`, `wordSizes`, ...).
pub struct WordData {
    pub text: String,
    pub start_ms: Option<f64>,
    pub end_ms: Option<f64>,
    pub is_keyword: bool,
    pub is_power: bool,
    pub color: Option<String>,
    pub opacity: Option<f64>,
    pub font_size: Option<f64>,
    pub font_weight: Option<f64>,
    pub font_family: Option<String>,
    pub background_color: Option<String>,
    pub background_opacity: Option<f64>,
    /// wordFontStyles map → "normal" | "italic" | "oblique".
    pub font_style: Option<String>,
    /// wordDecorations map → CSS decoration tokens ("underline", "line-through").
    pub decoration: Option<String>,
    /// wordLetterSpacings map → extra advance delta in px.
    pub letter_spacing: Option<f64>,
    /// wordWordSpacings map → per-gap spacing in line layout.
    pub word_spacing: Option<f64>,
    /// wordTextTransforms map → CSS transform applied to `text`.
    pub text_transform: Option<String>,
    /// wordTextAligns map → per-line/per-word alignment override.
    pub text_align: Option<String>,
    /// wordXs map → static per-word x offset.
    pub offset_x: Option<f64>,
    /// wordYs map → static per-word y offset.
    pub offset_y: Option<f64>,
    /// wordRotations map → static per-word rotation in deg.
    pub rotation: Option<f64>,
    /// wordScales map → static per-word scale.
    pub scale: Option<f64>,
    /// wordBlurAmount map → static per-word blur radius.
    pub blur: Option<f64>,
    /// wordShadows map → per-word shadow object.
    pub shadow: Option<BoxShadow>,
    /// wordGlows map → per-word glow object.
    pub glow: Option<Glow>,
    /// wordStrokes map → per-word stroke object.
    pub stroke: Option<Stroke>,
    /// wordOutlines map → per-word outline object.
    pub outline: Option<Stroke>,
    /// wordGradients map → per-word fill gradient object.
    pub gradient: Option<TextGradient>,
    /// wordBoxes map → raw per-word box object (box* keys).
    pub word_box: Option<serde_json::Value>,
}

// ─── LayoutResult (immutable after creation; RenderGraph transports only) ───
// TRANSFORM_CONTRACT.md §3. Geometry only — styling never participates in the
// layout hash. Both the TS and Rust layout engines must produce byte-identical
// `layout_hash` for the same inputs (SHA-256 over the parts below).

pub const LAYOUT_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize)]
pub struct Bounds4 {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LineMetric {
    pub line_index: u32,
    pub height: f64,
    pub width: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub word_count: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct LayoutResult {
    pub version: u32,
    pub box_width: f64,
    pub box_height: f64,
    pub baseline: f64,
    pub content_bounds: Bounds4,
    pub pivot: Point2D,
    pub line_metrics: Vec<LineMetric>,
    pub line_count: u32,
    pub word_count: u32,
    /// Resolved `wordBehavior.mode` ("plain" | "currentWord" | ...). Mirrors
    /// the TS `caption-layout.ts` layout result field. Styling never
    /// participates in the layout hash.
    pub word_behavior: String,
    pub layout_hash: String,
}

impl LayoutResult {
    /// Deterministic SHA-256 over version, box, pivot, baseline, line metrics
    /// and word geometry — key-for-key identical to the TS `computeLayoutHash`.
    pub fn compute_hash(&self, words: &[WordLayout]) -> String {
        use sha2::{Digest, Sha256};
        let mut parts: Vec<String> = Vec::new();
        parts.push(format!("v={}", self.version));
        parts.push(format!("box={:.6},{:.6}", self.box_width, self.box_height));
        parts.push(format!("baseline={:.6}", self.baseline));
        parts.push(format!("pivot={:.6},{:.6}", self.pivot.x, self.pivot.y));
        parts.push(format!(
            "bounds={:.6},{:.6},{:.6},{:.6}",
            self.content_bounds.x0,
            self.content_bounds.y0,
            self.content_bounds.x1,
            self.content_bounds.y1
        ));
        for lm in &self.line_metrics {
            parts.push(format!(
                "line={},{:.6},{:.6},{:.6},{:.6},{}",
                lm.line_index, lm.height, lm.width, lm.start_x, lm.start_y, lm.word_count
            ));
        }
        for w in words {
            parts.push(format!(
                "w={},{:.6},{:.6},{:.6},{:.6}",
                w.line_index, w.x, w.y, w.width, w.height
            ));
        }
        let joined = parts.join("|");
        let digest = Sha256::digest(joined.as_bytes());
        hex::encode(digest)
    }
}

/// Text measurement abstraction so layout can use real font metrics (ab_glyph
/// in the renderer) while falling back to the classic 0.6× heuristic when no
/// font is available. Single canonical layout path lives in `typography_eval`.
pub trait TextMeasurer {
    /// Measure the advance width of `text` at the given font size / weight /
    /// family. Falls back to the heuristic when the family cannot be resolved.
    fn measure(&self, text: &str, font_size: f64, weight: u16, family: &str) -> f64;
    /// Style-aware variant: resolves the exact face (family + weight + style)
    /// so italic/oblique faces are measured with their own advances. Layout
    /// parity with the browser requires this — measuring an italic run with
    /// the upright face mis-positions glyphs and mis-triggers wrapping.
    /// Defaults to [`Self::measure`] for measurers that cannot resolve style.
    fn measure_styled(
        &self,
        text: &str,
        font_size: f64,
        weight: u16,
        style: &str,
        family: &str,
    ) -> f64 {
        let _ = style;
        self.measure(text, font_size, weight, family)
    }
    /// Compute line height for a font size. `css` is the optional CSS line-height
    /// value (a multiplier or px) or f64::NAN when unset.
    fn line_height(&self, font_size: f64, css: f64) -> f64;
}

/// Default heuristic measurer (0.6 × fontSize per char, 1.2 line height).
pub struct HeuristicTextMeasurer;

impl TextMeasurer for HeuristicTextMeasurer {
    fn measure(&self, text: &str, font_size: f64, _weight: u16, _family: &str) -> f64 {
        text.chars().count() as f64 * font_size * 0.6
    }
    fn line_height(&self, font_size: f64, css: f64) -> f64 {
        if css.is_finite() && css > 0.0 {
            if css > font_size * 3.0 {
                // Implausibly large as px — treat as a typo, use default.
                font_size * 1.2
            } else if css <= 10.0 {
                // Unitless multiplier (1.0, 1.2, 1.5, etc.) — multiply by font_size.
                font_size * css
            } else {
                // Absolute px value (e.g. 24px, 48px).
                css
            }
        } else {
            font_size * 1.2
        }
    }
}

/// Canonical typography style — all Phase 6 style properties parsed from
/// `clip.details` in the evaluation layer before layout runs.
#[derive(Clone, Debug, Serialize)]
pub struct TypographyStyle {
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: f64,
    pub color: String,
    pub text_align: String,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub box_shadow: Option<BoxShadow>,
    pub stroke: Option<Stroke>,
    pub text_gradient: Option<TextGradient>,
    pub glow: Option<Glow>,
    pub letter_spacing: f64,
    pub line_height: f64,
    pub font_style: String,
    pub text_transform: String,
    pub text_decoration: String,
    pub word_spacing: f64,
    pub word_break: String,
    pub writing_mode: String,
    pub max_width: f64,
    /// All effect stroke layers (effects.stroke.layers[]).
    pub stroke_layers: Vec<Stroke>,
    /// All effect glow layers (effects.glow.layers[]).
    pub glow_layers: Vec<Glow>,
    /// All effect shadow layers (effects.shadow.layers[]).
    pub shadow_layers: Vec<BoxShadow>,
    /// All effect outline layers (effects.outline.layers[]). Preview renders
    /// them as an OUTER transparent-fill stroke wrapper, distinct from
    /// `stroke_layers` (centered).
    pub outline_layers: Vec<Stroke>,
    /// Box background gradient (from word.box.gradient).
    pub background_gradient: Option<TextGradient>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WordAnimation {
    pub kind: AnimationKind,
    pub delay_ms: f64,
    pub duration_ms: f64,
    pub order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum AnimationKind {
    None,
    FadeIn,
    SlideUp,
    ScalePop,
    Bounce,
    PulseGlow,
    WordReveal,
    Karaoke,
    TypeIn,
    SlideUpImpact,
    StaggeredLineReveal,
    SlideDown,
    SlideLeft,
    SlideRight,
    PopUp,
    PopDown,
    ZoomIn,
    ZoomOut,
    Typewriter,
    Rotation,
    Flip,
    Spin,
}

/// Canonical set of transition kinds the GPU executor can actually render
/// (WGSL shaders exist for each). This is the single source of truth shared by:
///   - `ner-preflight` (`CapabilityRegistry::with_currently_supported` / `gpu_supported`)
///   - `ner-render-graph` builder (substitutes unknown kinds before the graph is built)
///   - `ner-gpu` executor (final defensive fallback to `FALLBACK_TRANSITION_KIND`)
///
/// If a transition kind is NOT in this list, it will be degraded to
/// `FALLBACK_TRANSITION_KIND` (= `cross-dissolve`) rather than crashing the export.
/// Keep this in sync with the `match kind` arms in `ner-gpu/src/executor.rs`
/// (`render_transition`).
pub const SUPPORTED_TRANSITION_KINDS: &[&str] = &[
    "additive-dissolve",
    "push",
    "cross-dissolve",
    "slide",
    "wipe",
    "circle",
    "iris-round",
    "iris-box",
    "rectangle",
    "clockWipe",
    "dip-to-black",
    "dip-to-white",
    "star",
    "page-peel",
    "page-turn",
    "iris-diamond",
    "iris-cross",
    "fade",
    // ── Blend family (Phase 5B port) ──
    "non-additive-dissolve",
    "film-dissolve",
    "fi-mosaic-impact",
    // ── Wipe family (Mask-Wipe Core) ──
    "checkerboard",
    "inset",
    "pinwheel",
    "radial-wipe",
    "random-blocks",
    "random-wipe",
    "spiral-boxes",
    "wedge-wipe",
    "center-split",
    "fi-typewriter-impact",
    "fi-burn-chroma",
    "fi-chaos",
    "fi-star-wipe-impact",
    "fi-shape-flow",
    "fi-panel-wipe",
    "fi-plateau-wipe",
    "fi-stretch-wipe",
    "fi-wave-impact",
    "vr-gradient-wipe",
    "vr-iris-wipe",
    "vr-random-blocks",
    // ── Transform family (Transform Core) ──
    "whip",
    "band-slide",
    "cross-zoom",
    "fi-block-motion",
    "fi-pop-motion",
    "fi-pull-motion",
    "fi-spring-motion",
    "fi-stretch-impact",
    "fi-motion-camera",
    "fi-motion-tween",
    "fi-film-roll",
    "fi-mirror-impact",
    "fi-slice",
    "fi-split-impact",
    // ── Perspective family: faithful bespoke ports (Phase 5C) ──
    "fi-flip-motion",
    "fi-fold-motion",
    "fi-spin-motion",
    "fi-3d-roll",
    "fi-3d-spin",
    "fi-louver",
    "fi-page-peel-impact",
    // ── Distortion family: faithful bespoke ports (verified) ──
    "fi-glitch-2",
    "fi-blur-to-color",
    "vr-spherical-blur",
    // ── Distortion family wave 2: faithful bespoke ports ──
    "fi-earthquake",
    "fi-flicker",
    "fi-liquid-distortion",
    "fi-vhs-damage",
    // ── Overlay family: faithful bespoke ports (Overlay task) ──
    "vr-chroma-leaks",
];

/// Fidelity tiers for the capability report.
///
/// `SUPPORTED` answers "does the native runtime render this without degrading
/// to cross-dissolve?". But that is NOT the same as "does it match the Preview
/// (browser) shader?". Two tiers of supported kinds:
///
/// * **Verified** — the native shader implements the *same algorithm* as the
///   Preview JS shader (a faithful port). These are expected to be
///   pixel-accurate to Preview once the browser golden-harness lands.
/// * **Approximated** — the native shader renders the transition (so it is not
///   degraded), but it is a parameterized-core mapping that does NOT implement
///   the Preview algorithm (e.g. an `fi-*` effect mapped to a generic slide).
///   These are explicitly tracked so we never mistake "supported" for
///   "preview-accurate".
///
/// `VERIFIED_TRANSITION_KINDS` is the explicit allow-list of faithful ports.
/// `approximated = supported - verified`.
///
/// SOURCE OF TRUTH: this list must mirror verify/parity-verified.json /
/// video-editor/src/features/editor/transitions/parity-verified.ts (written by
/// `node verify/promote.mjs` from harness evidence). It is the EXPORT gate: a
/// kind not listed here fails preflight with UNSUPPORTED_TRANSITION rather
/// than exporting with an approximation or silent cross-dissolve fallback.
pub const VERIFIED_TRANSITION_KINDS: &[&str] = &[
    "additive-dissolve",
    "band-slide",
    "center-split",
    "checkerboard",
    "circle",
    "clockWipe",
    "cross-dissolve",
    "cross-zoom",
    "dip-to-black",
    "dip-to-white",
    "fade",
    "fi-3d-roll",
    "fi-3d-spin",
    "fi-block-motion",
    "fi-blur-to-color",
    "fi-burn-chroma",
    "fi-earthquake",
    "fi-film-roll",
    "fi-flicker",
    "fi-flip-motion",
    "fi-fold-motion",
    "fi-glitch-2",
    "fi-liquid-distortion",
    "fi-louver",
    "fi-mirror-impact",
    "fi-mosaic-impact",
    "fi-motion-camera",
    "fi-motion-tween",
    "fi-page-peel-impact",
    "fi-panel-wipe",
    "fi-plateau-wipe",
    "fi-pop-motion",
    "fi-pull-motion",
    "fi-shape-flow",
    "fi-slice",
    "fi-spin-motion",
    "fi-split-impact",
    "fi-spring-motion",
    "fi-star-wipe-impact",
    "fi-stretch-impact",
    "fi-stretch-wipe",
    "fi-vhs-damage",
    "fi-wave-impact",
    "film-dissolve",
    "inset",
    "iris-box",
    "iris-cross",
    "iris-diamond",
    "iris-round",
    "non-additive-dissolve",
    "page-peel",
    "page-turn",
    "pinwheel",
    "push",
    "radial-wipe",
    "random-blocks",
    "random-wipe",
    "slide",
    "spiral-boxes",
    "vr-chroma-leaks",
    "vr-gradient-wipe",
    "vr-iris-wipe",
    "vr-random-blocks",
    "vr-spherical-blur",
    "wedge-wipe",
    "whip",
    "wipe",
    // ── Transform family: deterministic-hash ports (cross-backend ihash) ──
    "fi-typewriter-impact",
    "fi-chaos",
];

/// The transition used when an unsupported (or corrupted/empty) kind is
/// encountered. Cross-dissolve preserves duration, timing, overlap and
/// animation semantics, unlike a hard cut.
pub const FALLBACK_TRANSITION_KIND: &str = "cross-dissolve";

/// Returns true if the GPU executor has a shader to render this transition kind.
pub fn is_rendered_transition_kind(kind: &str) -> bool {
    SUPPORTED_TRANSITION_KINDS.contains(&kind)
}

/// Maps any transition kind (including unknown / corrupted / empty) to a kind
/// the GPU executor can render. Unknown kinds degrade to `cross-dissolve`.
///
/// NOTE: `normalize_transition_kind` is retained only for internal shader
/// dispatch on *already-validated* kinds. The export job pipeline now fails
/// loudly at submission (see `runtime::job`) for any kind that is not in
/// `SUPPORTED_TRANSITION_KINDS`, so this fallback is unreachable for invalid
/// input during a real export.
pub fn normalize_transition_kind(kind: &str) -> &'static str {
    for &k in SUPPORTED_TRANSITION_KINDS {
        if k == kind {
            return k;
        }
    }
    FALLBACK_TRANSITION_KIND
}

/// Returns true if this transition kind is PARITY-VERIFIED (faithful native
/// port with Preview-vs-Native MSE <= threshold evidence) and therefore
/// exportable. This is the EXPORT gate: implemented-but-unverified kinds are
/// deliberately excluded so an old project can never silently export a
/// best-effort approximation or a cross-dissolve substitution.
pub fn is_exportable_transition_kind(kind: &str) -> bool {
    VERIFIED_TRANSITION_KINDS.contains(&kind)
}

/// Validates that the native runtime can render `kind` with PARITY evidence.
/// Returns an error message carrying the kind and its family when the kind is
/// not parity-verified, so the export job fails loudly with
/// UNSUPPORTED_TRANSITION (instead of silently degrading).
pub fn validate_transition_supported(kind: &str) -> Result<(), String> {
    if is_exportable_transition_kind(kind) {
        Ok(())
    } else {
        let family = family_of(kind).unwrap_or("unknown");
        Err(format!(
            "UNSUPPORTED_TRANSITION kind='{}' family='{}' — not parity-verified for native export (Preview-vs-Native MSE gate); export must not silently degrade. stage=capability/parity",
            kind, family
        ))
    }
}

/// Transition kinds implemented by the CPU renderer's
/// `ner_renderer::apply_transition_pixel` (the per-pixel CPU fallback used
/// when the GPU path is unavailable). This is the single source of truth for
/// CPU transition coverage — the preflight/backend-selection registries and
/// the CI parity gate both derive from it, so a kind added to the editor
/// panel without a CPU implementation fails coverage checks instead of
/// silently degrading to cross-dissolve at export time.
///
/// IMPORTANT: a kind absent here still exports — `apply_transition_pixel`
/// logs a diagnostic and renders `FALLBACK_TRANSITION_KIND` (cross-dissolve).
/// Exports must never abort because of an unsupported transition.
pub const CPU_IMPLEMENTED_TRANSITION_KINDS: &[&str] = &[
    // Legacy 18 (pre-existing arms of apply_transition_pixel)
    "additive-dissolve",
    "circle",
    "clockWipe",
    "cross-dissolve",
    "dip-to-black",
    "dip-to-white",
    "fade",
    "iris-box",
    "iris-cross",
    "iris-diamond",
    "iris-round",
    "page-peel",
    "page-turn",
    "push",
    "rectangle",
    "slide",
    "star",
    "wipe",
    // Core panel ports (1:1 WGSL ports, Phase 1)
    "band-slide",
    "center-split",
    "checkerboard",
    "cross-zoom",
    "film-dissolve",
    "inset",
    "non-additive-dissolve",
    "pinwheel",
    "radial-wipe",
    "random-blocks",
    "random-wipe",
    "spiral-boxes",
    "wedge-wipe",
    "whip",
];

/// Returns true if the CPU renderer has a dedicated per-pixel implementation
/// for this transition kind (i.e. it does NOT degrade to cross-dissolve).
pub fn is_cpu_implemented_transition_kind(kind: &str) -> bool {
    CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&kind)
}

pub use crate::transition_catalog::{capability_report, family_of, TransitionCapabilityReport};

#[cfg(test)]
mod transition_support_tests {
    use super::*;

    #[test]
    fn rendered_kinds_are_recognized() {
        for &k in SUPPORTED_TRANSITION_KINDS {
            assert!(is_rendered_transition_kind(k), "{} should be rendered", k);
        }
    }

    #[test]
    fn unknown_kind_falls_back_to_cross_dissolve() {
        assert_eq!(
            normalize_transition_kind("fi-unknown-kind-xyz"),
            "cross-dissolve"
        );
        assert_eq!(normalize_transition_kind(""), "cross-dissolve");
        assert_eq!(normalize_transition_kind("garbage"), "cross-dissolve");
    }

    /// The formerly "hash/noise blocked" kinds now use the cross-backend
    /// deterministic integer hash (ihash/iinoise, identical in Preview GLSL
    /// and WGSL) and pass parity — they must be exportable.
    #[test]
    fn former_hash_noise_kinds_are_now_exportable() {
        for k in ["fi-chaos", "fi-typewriter-impact"] {
            assert!(
                validate_transition_supported(k).is_ok(),
                "{} passed parity and must be exportable",
                k
            );
        }
        // Truly unknown kinds still fail the gate.
        assert!(validate_transition_supported("garbage").is_err());
    }

    /// Verified kinds pass the export gate.
    #[test]
    fn verified_kinds_are_exportable() {
        for &k in VERIFIED_TRANSITION_KINDS {
            assert!(
                validate_transition_supported(k).is_ok(),
                "{} is VERIFIED and must be exportable",
                k
            );
        }
    }

    #[test]
    fn known_kind_passthrough() {
        assert_eq!(normalize_transition_kind("wipe"), "wipe");
        assert_eq!(
            normalize_transition_kind("cross-dissolve"),
            "cross-dissolve"
        );
    }
}
