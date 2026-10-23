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
    pub cancellation: CancellationToken,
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
    // ── Batch B donor ports: blur (bokeh/channel/compound/focus) ──
    /// Bokeh Blur: amount px, iris shape choice 0..5, rotation deg,
    /// highlight boost %, threshold %.
    pub bokeh_amount: f32,
    pub bokeh_shape: f32,
    pub bokeh_rotation_deg: f32,
    pub bokeh_highlight: f32,
    pub bokeh_threshold: f32,
    /// Channel Blur: per-channel blurriness px + repeat edge + dimensions.
    pub channel_blur: [f32; 4],
    pub channel_repeat_edge: bool,
    pub channel_dimensions: f32,
    /// Compound Blur (own-luminance): max blur px + invert. Cross-track
    /// layer input is explicitly Unsupported (donor env tracks have no
    /// Octavius equivalent in the pixel kernel).
    pub compound_max: f32,
    pub compound_invert: bool,
    /// Focus Blur: amount px, center %, shape 0 radial / 1 linear,
    /// angle deg, size px, feather px, show-focus-area overlay.
    pub focus_amount: f32,
    pub focus_cx_pct: f32,
    pub focus_cy_pct: f32,
    pub focus_shape: f32,
    pub focus_angle_deg: f32,
    pub focus_size_px: f32,
    pub focus_feather_px: f32,
    pub focus_show: bool,
    // ── Batch C donor ports: keying (ultra/color/luma) ──
    /// Ultra Key: key color RGB 0..255 + matte/output params (donor 1:1;
    /// `thin` accepted-ignored like the donor impl).
    pub ultra_key_color: [f32; 3],
    pub ultra_output: f32,
    pub ultra_setting: f32,
    pub ultra_transparency: f32,
    pub ultra_highlight: f32,
    pub ultra_shadow: f32,
    pub ultra_tolerance: f32,
    pub ultra_pedestal: f32,
    pub ultra_choke: f32,
    pub ultra_soften: f32,
    pub ultra_spill: f32,
    pub ultra_contrast: f32,
    pub ultra_mid_point: f32,
    pub ultra_desaturate: f32,
    pub ultra_spill_range: f32,
    pub ultra_spill_luma: f32,
    pub ultra_cc_saturation: f32,
    pub ultra_cc_hue: f32,
    pub ultra_cc_luminance: f32,
    /// Color Key: key color RGB 0..255 + tolerance 0..255 + feather 0..50.
    pub color_key_color: [f32; 3],
    pub color_tolerance: f32,
    pub color_feather: f32,
    /// Luma Key: threshold/cutoff %.
    pub luma_threshold: f32,
    pub luma_cutoff: f32,
    // ── Wave 1 donor ports: image-control / alpha / flips / logo ──
    /// Color Pass: key color RGB 0..255 + similarity % + reverse.
    pub pass_key_color: [f32; 3],
    pub pass_similarity: f32,
    pub pass_reverse: bool,
    /// Gamma Correction: gamma 1..28 (kernel exponent = gamma/10).
    pub gamma_value: f32,
    /// Channel Mix: 12 matrix entries as factors + monochrome flag.
    pub mix_matrix: [f32; 12],
    pub mix_mono: bool,
    /// Color Replace: similarity % + solid flag + target/replace RGB.
    pub replace_similarity: f32,
    pub replace_solid: bool,
    pub replace_target: [f32; 3],
    pub replace_color: [f32; 3],
    /// Alpha Adjust: opacity % + ignore/invert/mask-only flags.
    pub alpha_opacity: f32,
    pub alpha_ignore: bool,
    pub alpha_invert: bool,
    pub alpha_mask_only: bool,
    /// Logo Cutout: background 0 white / 1 black / 2 custom + color +
    /// threshold/softness % + unmultiply/invert flags.
    pub logo_bg: f32,
    pub logo_color: [f32; 3],
    pub logo_threshold: f32,
    pub logo_softness: f32,
    pub logo_unmult: bool,
    pub logo_invert: bool,
    // ── Wave 3 donor ports: stylize + stroke ──
    /// Brush Strokes: angle deg, size/length px, density, randomness,
    /// surface 0 original / 1 transparent / 2 white / 3 black, blend %.
    pub brush_angle_deg: f32,
    pub brush_size: f32,
    pub brush_length: f32,
    pub brush_density: f32,
    pub brush_randomness: f32,
    pub brush_surface: f32,
    pub brush_blend: f32,
    /// Color Emboss: direction deg, relief px, contrast %, blend %.
    pub emboss_dir_deg: f32,
    pub emboss_relief: f32,
    pub emboss_contrast: f32,
    pub emboss_blend: f32,
    /// Roughen Edges: edge_type 0..7, edge color RGB 0..255, border px,
    /// sharpness, influence %, scale %, stretch, offset px, complexity,
    /// evolution deg, seed.
    pub rough_edge_type: f32,
    pub rough_edge_color: [f32; 3],
    pub rough_border_px: f32,
    pub rough_sharp: f32,
    pub rough_influence: f32,
    pub rough_scale_pct: f32,
    pub rough_stretch: f32,
    pub rough_off_x: f32,
    pub rough_off_y: f32,
    pub rough_complexity: f32,
    pub rough_evolution_deg: f32,
    pub rough_seed: f32,
    /// Mosaic: horizontal/vertical block counts + softness %.
    pub mosaic_bx: f32,
    pub mosaic_by: f32,
    pub mosaic_soft: f32,
    /// Find Edges: invert flag + blend %.
    pub edge_invert: bool,
    pub edge_blend: f32,
    /// Strobe Light: color RGB 0..255 + blend %; the gate is precomputed
    /// in evaluation from clip-local time (donor `seconds % period`).
    pub strobe_color: [f32; 3],
    pub strobe_blend: f32,
    pub strobe_on: bool,
    /// Stroke: color RGB 0..255 + width px + position 0 outside / 1 center
    /// / 2 inside + opacity % + stroke-only flag.
    pub stroke_color: [f32; 3],
    pub stroke_width_px: f32,
    pub stroke_position: f32,
    pub stroke_opacity: f32,
    pub stroke_only: bool,
    // ── Wave 3 Batch 2 donor ports: lights ──
    /// Echo Glow: threshold % + echo count + radius px + spread +
    /// intensity % + decay % + color RGB 0..255.
    pub echo_threshold: f32,
    pub echo_count: f32,
    pub echo_radius_px: f32,
    pub echo_spread: f32,
    pub echo_intensity: f32,
    pub echo_decay: f32,
    pub echo_color: [f32; 3],
    /// Edge Glow: threshold % + width px + radius px + intensity % +
    /// color RGB 0..255 + glow-only flag.
    pub edge_threshold: f32,
    pub edge_width_px: f32,
    pub edge_radius_px: f32,
    pub edge_intensity: f32,
    pub edge_color: [f32; 3],
    pub edge_only: bool,
    /// Glint: threshold % + rays choice 0..3 (2/4/6/8) + length px +
    /// rotation deg + intensity % + color + colorize %.
    pub glint_threshold: f32,
    pub glint_rays: f32,
    pub glint_length_px: f32,
    pub glint_rotation_deg: f32,
    pub glint_intensity: f32,
    pub glint_color: [f32; 3],
    pub glint_colorize: f32,
    /// Light Leaks: two colors + intensity % + scale % + direction deg +
    /// precomputed `seconds * speed` + seed + mode 0 screen / 1 add / 2 overlay.
    pub leaks_c1: [f32; 3],
    pub leaks_c2: [f32; 3],
    pub leaks_intensity: f32,
    pub leaks_scale_pct: f32,
    pub leaks_direction_deg: f32,
    pub leaks_t: f32,
    pub leaks_seed: f32,
    pub leaks_mode: f32,
    /// RGB Split: radial flag + amount px + angle deg + center % + blend %.
    pub rgb_radial: bool,
    pub rgb_amount_px: f32,
    pub rgb_angle_deg: f32,
    pub rgb_cx_pct: f32,
    pub rgb_cy_pct: f32,
    pub rgb_blend: f32,
    /// Volumetric Rays: center % + threshold % + length % + intensity % +
    /// color + rays-only flag.
    pub vol_cx_pct: f32,
    pub vol_cy_pct: f32,
    pub vol_threshold: f32,
    pub vol_length_pct: f32,
    pub vol_intensity: f32,
    pub vol_color: [f32; 3],
    pub vol_only: bool,
    /// Wonder Glow: threshold % + radius px + intensity % + saturation % +
    /// use-color flag + color + screen flag (mode Add/Screen).
    pub wonder_threshold: f32,
    pub wonder_radius_px: f32,
    pub wonder_intensity: f32,
    pub wonder_saturation: f32,
    pub wonder_use_color: bool,
    pub wonder_color: [f32; 3],
    pub wonder_screen: bool,
    /// Lens Flare: center % + brightness % + blend % + lens type 0..3 +
    /// color + size % + ghost count.
    pub flare_cx_pct: f32,
    pub flare_cy_pct: f32,
    pub flare_brightness: f32,
    pub flare_blend: f32,
    pub flare_lens_type: f32,
    pub flare_color: [f32; 3],
    pub flare_size_pct: f32,
    pub flare_ghosts: f32,
    // ── Wave 3 Batch 3 donor ports: generate + perspective ──
    /// Gradient: start/end % + colors RGB 0..255 + shape 0 linear /
    /// 1 radial / 2 reflected / 3 diamond + scatter % + midpoint % +
    /// blend %.
    pub grad_start_x_pct: f32,
    pub grad_start_y_pct: f32,
    pub grad_start_color: [f32; 3],
    pub grad_end_x_pct: f32,
    pub grad_end_y_pct: f32,
    pub grad_end_color: [f32; 3],
    pub grad_shape: f32,
    pub grad_scatter: f32,
    pub grad_midpoint: f32,
    pub grad_blend: f32,
    /// Four-Color Gradient: four colors RGB 0..255 + blend + opacity %.
    pub four_c1: [f32; 3],
    pub four_c2: [f32; 3],
    pub four_c3: [f32; 3],
    pub four_c4: [f32; 3],
    pub four_blend: f32,
    pub four_opacity: f32,
    /// Long Shadow: angle deg + length px + color + opacity % + fade +
    /// shadow-only flags.
    pub long_angle_deg: f32,
    pub long_length_px: f32,
    pub long_color: [f32; 3],
    pub long_opacity: f32,
    pub long_fade: bool,
    pub long_only: bool,
    /// Drop Shadow: color + opacity % + direction deg + distance px +
    /// softness + shadow-only flag.
    pub drop_color: [f32; 3],
    pub drop_opacity: f32,
    pub drop_direction_deg: f32,
    pub drop_distance_px: f32,
    pub drop_softness: f32,
    pub drop_only: bool,
    /// Basic 3D: swivel/tilt deg + distance.
    pub basic_swivel_deg: f32,
    pub basic_tilt_deg: f32,
    pub basic_distance: f32,
    // ── Transform presets (vendor/transform.rs) ──
    /// Grow / Shrink: eased scale % + center %.
    pub grow_scale_pct: f32,
    pub grow_cx_pct: f32,
    pub grow_cy_pct: f32,
    pub shrink_scale_pct: f32,
    pub shrink_cx_pct: f32,
    pub shrink_cy_pct: f32,
    /// Move: from/to px + easing + clip progress % + blur % + per-frame
    /// span (precomputed at evaluation).
    pub move_from_x: f32,
    pub move_from_y: f32,
    pub move_to_x: f32,
    pub move_to_y: f32,
    pub move_easing: f32,
    pub move_progress: f32,
    pub move_blur: f32,
    pub move_span: f32,
    /// Spin: eased rotation deg + center % + scale %.
    pub spin_angle_deg: f32,
    pub spin_cx_pct: f32,
    pub spin_cy_pct: f32,
    pub spin_scale_pct: f32,
    /// Wiggle: time clock + seed + amount px + rotation deg + scale % +
    /// dims 0 both / 1 horizontal / 2 vertical.
    pub wiggle_t: f64,
    pub wiggle_seed: f32,
    pub wiggle_amount_px: f32,
    pub wiggle_rotation_deg: f32,
    pub wiggle_scale_pct: f32,
    pub wiggle_dims: f32,
    /// Camera Shake: start seconds + frequency Hz + seed + amount px +
    /// rotation deg + zoom % + octaves + blur % + fps (precomputed).
    pub shake_t0: f64,
    pub shake_freq: f32,
    pub shake_seed: f32,
    pub shake_amount_px: f32,
    pub shake_rotation_deg: f32,
    pub shake_zoom_pct: f32,
    pub shake_octaves: f32,
    pub shake_blur: f32,
    pub shake_fps: f32,
    /// Rotate 3D: axes deg + z + perspective 0..100 + hide-back flag.
    pub rot3d_ax_deg: f32,
    pub rot3d_ay_deg: f32,
    pub rot3d_az_deg: f32,
    pub rot3d_z: f32,
    pub rot3d_persp: f32,
    pub rot3d_hide_back: bool,
    /// Spacer: margins px + uniform flag + radius px + fill flag + color.
    pub spacer_left: f32,
    pub spacer_top: f32,
    pub spacer_right: f32,
    pub spacer_bottom: f32,
    pub spacer_uniform: bool,
    pub spacer_radius: f32,
    pub spacer_fill: bool,
    pub spacer_color: [f32; 3],
    // ── Wave 3 Batch 4 donor ports: vendor/color.rs (vignette/cineon/noise) ──
    /// Vignette: amount % (−100..100, negative darkens / positive lightens) +
    /// midpoint % + roundness (−100..100) + feather % + color RGB 0..255.
    pub vignette_amount: f32,
    pub vignette_midpoint: f32,
    pub vignette_roundness: f32,
    pub vignette_feather: f32,
    pub vignette_color: [f32; 3],
    /// Cineon Converter: conversion choice 0 log→linear / 1 linear→log /
    /// 2 log→log + 10-bit black/white code points + internal black/white
    /// (0..255) + gamma + highlight rolloff (0..255).
    pub cineon_mode: f64,
    pub cineon_black10: f64,
    pub cineon_white10: f64,
    pub cineon_black_internal: f64,
    pub cineon_white_internal: f64,
    pub cineon_gamma: f64,
    pub cineon_rolloff: f64,
    /// Noise: amount % + colored flag + clip flag + grain size px + resolved
    /// time seconds (donor `cx.seconds`).
    pub noise_amount: f32,
    pub noise_colored: bool,
    pub noise_clip: bool,
    pub noise_grain_size: f32,
    pub noise_t: f64,
    // ── Wave 3 Batch 4 donor ports: vendor/rounded_crop.rs / clone.rs / auto_align.rs ──
    /// Rounded Crop: left/top/right/bottom % + radius px + feather px +
    /// border px + border color RGB 0..255.
    pub rp_left: f32,
    pub rp_top: f32,
    pub rp_right: f32,
    pub rp_bottom: f32,
    pub rp_radius: f32,
    pub rp_feather: f32,
    pub rp_border: f32,
    pub rp_border_color: [f32; 3],
    /// Clone: columns/rows 1..16 + gap px + mirror flag.
    pub clone_columns: f64,
    pub clone_rows: f64,
    pub clone_gap: f32,
    pub clone_mirror: bool,
    /// Auto Align: horizontal/vertical choice index 0 none / 1 left-top /
    /// 2 centre / 3 right-bottom + margins px.
    pub aa_horizontal: f64,
    pub aa_vertical: f64,
    pub aa_margin_x: f32,
    pub aa_margin_y: f32,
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
    /// Rotation in degrees about center (twirl — legacy CSS approximation;
    /// kept so the GPU generic path is unchanged until the real GPU port).
    pub fx_rotate_deg: f32,
    /// True Twirl warp params (donor `twirl`,
    /// `filmcraft-main/crates/project/src/effect.rs:638-646`,
    /// kernel `filmcraft-main/crates/render/src/effects.rs:209-224`):
    /// angle degrees, radius px, center percent 0..100.
    pub twirl_angle_deg: f32,
    pub twirl_radius_px: f32,
    pub twirl_cx_pct: f32,
    pub twirl_cy_pct: f32,
    // ── True distort warp params (Batch A donor ports) ──
    // Defaults mirror the Octavius registry controls; identity cases are
    // documented per kernel in `renderer/src/vendor/`.
    /// Wave Warp: height/width px, direction deg, speed, static phase deg,
    /// shape (0 sine, 1 square, 2 triangle, 3 noise), resolved phase rad.
    pub wave_height_px: f32,
    pub wave_width_px: f32,
    pub wave_dir_deg: f32,
    pub wave_speed: f32,
    pub wave_phase_deg: f32,
    pub wave_shape: f32,
    pub wave_phase_rad: f32,
    // ── Temporal effects (Phase 6 donor ports: vendor/temporal.rs) ──
    /// Posterize Time: frame rate fps (donor `rate`, 0.1..99, default 12).
    pub posterize_rate: f64,
    /// Posterize Time: precomputed source seek delta in ms (donor
    /// `dt = q − t` clip-local seconds mapped through the static speed
    /// assumption; resolved in `evaluate_effect` from clip-local time).
    pub posterize_seek_delta_ms: f64,
    /// Echo (temporal, donor `temporal.rs::echo`): time offset seconds
    /// (donor `time`, −2..2, default −0.033), echo count (0..30, default 1),
    /// starting intensity (0..1, default 1), decay (0..2, default 1),
    /// operator index (donor ECHO_OPERATORS 0..6). Prefixed to stay distinct
    /// from the Echo Glow lights params above.
    pub echo_op_time: f64,
    pub echo_op_count: f64,
    pub echo_op_start: f32,
    pub echo_op_decay: f32,
    pub echo_op_operator: f64,
    /// Lens Distortion: curvature + H/V decentering (donor 1:1).
    pub lens_curvature: f32,
    pub lens_h_dec: f32,
    pub lens_v_dec: f32,
    /// Magnify: magnification %, center %, size px, shape (0 circle,
    /// 1 square), feather px, opacity %, SIMPLE_BLEND mode 0..4.
    pub mag_pct: f32,
    pub mag_cx_pct: f32,
    pub mag_cy_pct: f32,
    pub mag_size_px: f32,
    pub mag_square: bool,
    pub mag_feather_px: f32,
    pub mag_opacity_pct: f32,
    pub mag_mode: f32,
    /// Mirror: reflection angle deg + center % (donor point).
    pub mirror_angle_deg: f32,
    pub mirror_cx_pct: f32,
    pub mirror_cy_pct: f32,
    /// Offset: shift px (wrap-around) + blend with original %.
    pub offset_shift_x: f32,
    pub offset_shift_y: f32,
    pub offset_blend_pct: f32,
    /// Spherize: radius % + axis (0 both, 1 horizontal, 2 vertical) +
    /// center % (donor point).
    pub spherize_radius_pct: f32,
    pub spherize_axis: f32,
    pub spherize_cx_pct: f32,
    pub spherize_cy_pct: f32,
    /// Turbulent Displace: kind 0..8, amount, size, offset (point % when
    /// offsetX/offsetY present else the legacy scalar), complexity,
    /// evolution deg, cycle + revs, seed, pinning 0..3.
    pub turb_kind: f32,
    pub turb_amount: f32,
    pub turb_size: f32,
    pub turb_offset: f32,
    pub turb_offset_point: bool,
    pub turb_offset_x_pct: f32,
    pub turb_offset_y_pct: f32,
    pub turb_complexity: f32,
    pub turb_evolution_deg: f32,
    pub turb_cycle: bool,
    pub turb_cycle_revs: f32,
    pub turb_seed: f32,
    pub turb_pinning: f32,
    /// Batch-5 generate adoptions (vendor/adopted.rs, donor effects.rs).
    /// Grid: cell size px, border px, 0..255 sRGB color, opacity %.
    pub grid_size_px: f32,
    pub grid_border_px: f32,
    pub grid_color: [f32; 3],
    pub grid_opacity_pct: f32,
    /// Circle: center %, radius px, 0..255 sRGB color, opacity %.
    pub circle_cx_pct: f32,
    pub circle_cy_pct: f32,
    pub circle_radius_px: f32,
    pub circle_color: [f32; 3],
    pub circle_opacity_pct: f32,
    /// Replicate tile count 1..16.
    pub replicate_count: f32,
    /// Median box radius 0..4 (0 = identity).
    pub median_radius: f32,
    /// Ramp: endpoints %, 0..255 sRGB colors, radial flag, blend %.
    pub ramp_start_x_pct: f32,
    pub ramp_start_y_pct: f32,
    pub ramp_start_color: [f32; 3],
    pub ramp_end_x_pct: f32,
    pub ramp_end_y_pct: f32,
    pub ramp_end_color: [f32; 3],
    pub ramp_radial: bool,
    pub ramp_blend_pct: f32,
    /// Batch-6 gpufx adoptions (vendor/adopted.rs).
    /// Crop: edge %s, zoom flag, feather px.
    pub crop_left_pct: f32,
    pub crop_top_pct: f32,
    pub crop_right_pct: f32,
    pub crop_bottom_pct: f32,
    pub crop_zoom: bool,
    pub crop_feather_px: f32,
    /// Edge Feather: full-frame fade amount %.
    pub edge_feather_amount: f32,
    /// Leave Color: 0..255 sRGB key, decolor amount %, tolerance %, softness.
    pub leave_color: [f32; 3],
    pub leave_amount_pct: f32,
    pub leave_tolerance_pct: f32,
    pub leave_softness: f32,
    /// Change to Color: from/to 0..255 sRGB, hue tolerance %, softness %.
    pub change_from_color: [f32; 3],
    pub change_to_color: [f32; 3],
    pub change_hue_tol_pct: f32,
    pub change_softness_pct: f32,
    /// Transform: anchor/position %, uniform flag, scales %, skew/axis/rot
    /// deg, opacity %.
    pub transform_anchor_x_pct: f32,
    pub transform_anchor_y_pct: f32,
    pub transform_pos_x_pct: f32,
    pub transform_pos_y_pct: f32,
    pub transform_uniform: bool,
    pub transform_scale_w_pct: f32,
    pub transform_scale_h_pct: f32,
    pub transform_skew_deg: f32,
    pub transform_skew_axis_deg: f32,
    pub transform_rotation_deg: f32,
    pub transform_opacity_pct: f32,
    /// Batch-7 stylize adoptions (vendor/adopted.rs).
    /// Ellipse: center %, diameters px, thickness px, softness %, colors,
    /// composite flag.
    pub ellipse_cx_pct: f32,
    pub ellipse_cy_pct: f32,
    pub ellipse_width_px: f32,
    pub ellipse_height_px: f32,
    pub ellipse_thickness_px: f32,
    pub ellipse_softness_pct: f32,
    pub ellipse_inside: [f32; 3],
    pub ellipse_outside: [f32; 3],
    pub ellipse_composite: bool,
    /// Checkerboard: anchor %, cell px, square flag, feather px, color,
    /// opacity %, mode 0..5.
    pub checker_anchor_x_pct: f32,
    pub checker_anchor_y_pct: f32,
    pub checker_width_px: f32,
    pub checker_height_px: f32,
    pub checker_square: bool,
    pub checker_feather_px: f32,
    pub checker_color: [f32; 3],
    pub checker_opacity_pct: f32,
    pub checker_mode: f32,
    /// Cell Pattern: pattern 0..7, invert, contrast %, overflow 0..2,
    /// disperse, size px, offset px, evolution deg, seed.
    pub cell_pattern: f32,
    pub cell_invert: bool,
    pub cell_contrast_pct: f32,
    pub cell_overflow: f32,
    pub cell_disperse: f32,
    pub cell_size_px: f32,
    pub cell_offset_x_px: f32,
    pub cell_offset_y_px: f32,
    pub cell_evolution_deg: f32,
    pub cell_seed: f32,
    /// Paint Bucket: fill point %, selector 0..3, tolerance 0..255,
    /// invert, color, opacity %, mode 0..4.
    pub paint_point_x_pct: f32,
    pub paint_point_y_pct: f32,
    pub paint_selector: f32,
    pub paint_tolerance: f32,
    pub paint_invert: bool,
    pub paint_color: [f32; 3],
    pub paint_opacity_pct: f32,
    pub paint_mode: f32,
    /// Bevel Alpha: thickness px, angle deg, intensity %.
    pub bevel_thickness_px: f32,
    pub bevel_angle_deg: f32,
    pub bevel_intensity_pct: f32,
    /// Alpha Glow: glow px, brightness 0..255, start/end colors, flags.
    pub aglow_radius: f32,
    pub aglow_brightness: f32,
    pub aglow_start: [f32; 3],
    pub aglow_end: [f32; 3],
    pub aglow_use_end: bool,
    pub aglow_fade_out: bool,
    /// Block Dissolve: completion %, block px, feather %, soft flag.
    pub block_completion_pct: f32,
    pub block_w_px: f32,
    pub block_h_px: f32,
    pub block_feather_pct: f32,
    pub block_soft: bool,
    /// Batch-8 text burn-in (vendor/adopted.rs `burn_text`).
    /// Simple Text: position %, size px, align 0/1/2, 0..255 sRGB color,
    /// background-box opacity %.
    pub simple_pos_x_pct: f32,
    pub simple_pos_y_pct: f32,
    pub simple_size_px: f32,
    pub simple_align: f32,
    pub simple_color: [f32; 3],
    pub simple_bg_opacity_pct: f32,
    /// Timecode: position %, size % (donor px = size%/100·h·0.5, min 6),
    /// box opacity %.
    pub timecode_pos_x_pct: f32,
    pub timecode_pos_y_pct: f32,
    pub timecode_size_pct: f32,
    pub timecode_opacity_pct: f32,
    /// Clip Name: position %, size % (same donor px formula, box fixed 80%).
    pub clipname_pos_x_pct: f32,
    pub clipname_pos_y_pct: f32,
    pub clipname_size_pct: f32,
    /// Lightning: endpoints %, segments, amplitude %, detail levels +
    /// amplitude, branching, speed, width px, core, colors, seed, mode,
    /// strike index (resolved at evaluation from clip time).
    pub lightning_start_x_pct: f32,
    pub lightning_start_y_pct: f32,
    pub lightning_end_x_pct: f32,
    pub lightning_end_y_pct: f32,
    pub lightning_segments: f32,
    pub lightning_amplitude_pct: f32,
    pub lightning_detail: f32,
    pub lightning_detail_amp: f32,
    pub lightning_branching: f32,
    pub lightning_speed: f32,
    pub lightning_width_px: f32,
    pub lightning_core: f32,
    pub lightning_outside: [f32; 3],
    pub lightning_inside: [f32; 3],
    pub lightning_seed: f32,
    pub lightning_mode: f32,
    pub lightning_strike: f32,
    /// Linear Wipe: completion %, angle deg, feather px.
    pub linear_wipe_completion_pct: f32,
    pub linear_wipe_angle_deg: f32,
    pub linear_wipe_feather_px: f32,
    /// Metadata Burn-in: source code (0 sequence TC, 1 clip name,
    /// 2 frame number), alignment code 0..6 presets + 7 custom, custom
    /// position %, size %, color, opacity %.
    pub burnin_source: f32,
    pub burnin_align: f32,
    pub burnin_pos_x_pct: f32,
    pub burnin_pos_y_pct: f32,
    pub burnin_size_pct: f32,
    pub burnin_color: [f32; 3],
    pub burnin_opacity_pct: f32,
    /// Corner Pin: 8 corner percents [ULx,ULy,URx,URy,LRx,LRy,LLx,LLy].
    pub corner_pin: [f32; 8],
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
    /// The HSL key-mask feather, as a PERCENTAGE of the range width
    /// (0..100). The canonical field is hslSecondary.refine.feather;
    /// the default of 2 reproduces the retired hard-coded 2 % exactly.
    pub lumetri_hsl_feather: f32,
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
            bokeh_amount: 60.0,
            bokeh_shape: 4.0,
            bokeh_rotation_deg: 0.0,
            bokeh_highlight: 50.0,
            bokeh_threshold: 80.0,
            channel_blur: [100.0, 100.0, 100.0, 100.0],
            channel_repeat_edge: false,
            channel_dimensions: 0.0,
            compound_max: 100.0,
            compound_invert: false,
            focus_amount: 100.0,
            focus_cx_pct: 50.0,
            focus_cy_pct: 50.0,
            focus_shape: 0.0,
            focus_angle_deg: 0.0,
            focus_size_px: 1000.0,
            focus_feather_px: 1000.0,
            focus_show: false,
            ultra_key_color: [0.0, 204.0, 51.0],
            ultra_output: 0.0,
            ultra_setting: 0.0,
            ultra_transparency: 45.0,
            ultra_highlight: 10.0,
            ultra_shadow: 50.0,
            ultra_tolerance: 50.0,
            ultra_pedestal: 10.0,
            ultra_choke: 0.0,
            ultra_soften: 0.0,
            ultra_spill: 50.0,
            ultra_contrast: 0.0,
            ultra_mid_point: 50.0,
            ultra_desaturate: 25.0,
            ultra_spill_range: 50.0,
            ultra_spill_luma: 50.0,
            ultra_cc_saturation: 100.0,
            ultra_cc_hue: 0.0,
            ultra_cc_luminance: 100.0,
            color_key_color: [0.0, 0.0, 255.0],
            color_tolerance: 0.0,
            color_feather: 0.0,
            luma_threshold: 0.0,
            luma_cutoff: 0.0,
            pass_key_color: [255.0, 0.0, 0.0],
            pass_similarity: 10.0,
            pass_reverse: false,
            gamma_value: 10.0,
            mix_matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            mix_mono: false,
            replace_similarity: 10.0,
            replace_solid: false,
            replace_target: [255.0, 0.0, 0.0],
            replace_color: [0.0, 0.0, 255.0],
            alpha_opacity: 100.0,
            alpha_ignore: false,
            alpha_invert: false,
            alpha_mask_only: false,
            logo_bg: 0.0,
            logo_color: [255.0, 255.0, 255.0],
            logo_threshold: 5.0,
            logo_softness: 10.0,
            logo_unmult: true,
            logo_invert: false,
            brush_angle_deg: 135.0,
            brush_size: 2.0,
            brush_length: 10.0,
            brush_density: 1.0,
            brush_randomness: 1.0,
            brush_surface: 0.0,
            brush_blend: 0.0,
            emboss_dir_deg: 45.0,
            emboss_relief: 1.0,
            emboss_contrast: 100.0,
            emboss_blend: 0.0,
            rough_edge_type: 0.0,
            rough_edge_color: [204.0, 128.0, 51.0],
            rough_border_px: 8.0,
            rough_sharp: 1.0,
            rough_influence: 100.0,
            rough_scale_pct: 100.0,
            rough_stretch: 0.0,
            rough_off_x: 0.0,
            rough_off_y: 0.0,
            rough_complexity: 2.0,
            rough_evolution_deg: 0.0,
            rough_seed: 0.0,
            mosaic_bx: 10.0,
            mosaic_by: 10.0,
            mosaic_soft: 0.0,
            edge_invert: false,
            edge_blend: 0.0,
            strobe_color: [255.0, 255.0, 255.0],
            strobe_blend: 0.0,
            strobe_on: false,
            stroke_color: [255.0, 255.0, 255.0],
            stroke_width_px: 4.0,
            stroke_position: 0.0,
            stroke_opacity: 100.0,
            stroke_only: false,
            echo_threshold: 60.0,
            echo_count: 4.0,
            echo_radius_px: 12.0,
            echo_spread: 1.8,
            echo_intensity: 100.0,
            echo_decay: 50.0,
            echo_color: [255.0, 217.0, 153.0],
            edge_threshold: 20.0,
            edge_width_px: 2.0,
            edge_radius_px: 10.0,
            edge_intensity: 150.0,
            edge_color: [77.0, 204.0, 255.0],
            edge_only: false,
            glint_threshold: 75.0,
            glint_rays: 1.0,
            glint_length_px: 60.0,
            glint_rotation_deg: 45.0,
            glint_intensity: 100.0,
            glint_color: [255.0, 255.0, 255.0],
            glint_colorize: 0.0,
            leaks_c1: [255.0, 115.0, 26.0],
            leaks_c2: [255.0, 38.0, 89.0],
            leaks_intensity: 70.0,
            leaks_scale_pct: 100.0,
            leaks_direction_deg: 30.0,
            leaks_t: 0.0,
            leaks_seed: 0.0,
            leaks_mode: 0.0,
            rgb_radial: false,
            rgb_amount_px: 10.0,
            rgb_angle_deg: 0.0,
            rgb_cx_pct: 50.0,
            rgb_cy_pct: 50.0,
            rgb_blend: 0.0,
            vol_cx_pct: 50.0,
            vol_cy_pct: 25.0,
            vol_threshold: 60.0,
            vol_length_pct: 50.0,
            vol_intensity: 100.0,
            vol_color: [255.0, 242.0, 204.0],
            vol_only: false,
            wonder_threshold: 60.0,
            wonder_radius_px: 25.0,
            wonder_intensity: 100.0,
            wonder_saturation: 100.0,
            wonder_use_color: false,
            wonder_color: [255.0, 204.0, 128.0],
            wonder_screen: false,
            flare_cx_pct: 50.0,
            flare_cy_pct: 50.0,
            flare_brightness: 100.0,
            flare_blend: 0.0,
            flare_lens_type: 0.0,
            flare_color: [255.0, 230.0, 191.0],
            flare_size_pct: 100.0,
            flare_ghosts: 3.0,
            grad_start_x_pct: 50.0,
            grad_start_y_pct: 0.0,
            grad_start_color: [0.0, 0.0, 0.0],
            grad_end_x_pct: 50.0,
            grad_end_y_pct: 100.0,
            grad_end_color: [255.0, 255.0, 255.0],
            grad_shape: 0.0,
            grad_scatter: 0.0,
            grad_midpoint: 50.0,
            grad_blend: 0.0,
            four_c1: [255.0, 255.0, 0.0],
            four_c2: [0.0, 255.0, 0.0],
            four_c3: [255.0, 0.0, 255.0],
            four_c4: [0.0, 0.0, 255.0],
            four_blend: 100.0,
            four_opacity: 100.0,
            long_angle_deg: 135.0,
            long_length_px: 100.0,
            long_color: [0.0, 0.0, 0.0],
            long_opacity: 50.0,
            long_fade: true,
            long_only: false,
            drop_color: [0.0, 0.0, 0.0],
            drop_opacity: 50.0,
            drop_direction_deg: 135.0,
            drop_distance_px: 5.0,
            drop_softness: 0.0,
            drop_only: false,
            basic_swivel_deg: 0.0,
            basic_tilt_deg: 0.0,
            basic_distance: 0.0,
            grow_scale_pct: 100.0,
            grow_cx_pct: 50.0,
            grow_cy_pct: 50.0,
            shrink_scale_pct: 100.0,
            shrink_cx_pct: 50.0,
            shrink_cy_pct: 50.0,
            move_from_x: -100.0,
            move_from_y: 0.0,
            move_to_x: 0.0,
            move_to_y: 0.0,
            move_easing: 3.0,
            move_progress: 0.0,
            move_blur: 0.0,
            move_span: 0.0,
            spin_angle_deg: 0.0,
            spin_cx_pct: 50.0,
            spin_cy_pct: 50.0,
            spin_scale_pct: 100.0,
            wiggle_t: 0.0,
            wiggle_seed: 0.0,
            wiggle_amount_px: 20.0,
            wiggle_rotation_deg: 0.0,
            wiggle_scale_pct: 0.0,
            wiggle_dims: 0.0,
            shake_t0: 0.0,
            shake_freq: 4.0,
            shake_seed: 0.0,
            shake_amount_px: 20.0,
            shake_rotation_deg: 1.0,
            shake_zoom_pct: 5.0,
            shake_octaves: 3.0,
            shake_blur: 0.0,
            shake_fps: 30.0,
            rot3d_ax_deg: 0.0,
            rot3d_ay_deg: 0.0,
            rot3d_az_deg: 0.0,
            rot3d_z: 0.0,
            rot3d_persp: 50.0,
            rot3d_hide_back: false,
            spacer_left: 40.0,
            spacer_top: 40.0,
            spacer_right: 40.0,
            spacer_bottom: 40.0,
            spacer_uniform: true,
            spacer_radius: 0.0,
            spacer_fill: false,
            spacer_color: [0.0, 0.0, 0.0],
            vignette_amount: -50.0,
            vignette_midpoint: 50.0,
            vignette_roundness: 0.0,
            vignette_feather: 50.0,
            vignette_color: [0.0, 0.0, 0.0],
            cineon_mode: 0.0,
            cineon_black10: 95.0,
            cineon_white10: 685.0,
            cineon_black_internal: 0.0,
            cineon_white_internal: 255.0,
            cineon_gamma: 1.7,
            cineon_rolloff: 20.0,
            noise_amount: 10.0,
            noise_colored: false,
            noise_clip: false,
            noise_grain_size: 1.0,
            noise_t: 0.0,
            rp_left: 0.0,
            rp_top: 0.0,
            rp_right: 0.0,
            rp_bottom: 0.0,
            rp_radius: 40.0,
            rp_feather: 0.0,
            rp_border: 0.0,
            rp_border_color: [255.0, 255.0, 255.0],
            clone_columns: 2.0,
            clone_rows: 1.0,
            clone_gap: 0.0,
            clone_mirror: false,
            aa_horizontal: 2.0,
            aa_vertical: 2.0,
            aa_margin_x: 0.0,
            aa_margin_y: 0.0,
            fx_opacity: 1.0,
            fx_scale: 1.0,
            fx_flip_x: false,
            fx_translate: [0.0, 0.0],
            fx_rotate_deg: 0.0,
            twirl_angle_deg: 0.0,
            twirl_radius_px: 0.0,
            twirl_cx_pct: 50.0,
            twirl_cy_pct: 50.0,
            wave_height_px: 50.0,
            wave_width_px: 120.0,
            wave_dir_deg: 90.0,
            wave_speed: 1.0,
            wave_phase_deg: 0.0,
            wave_shape: 0.0,
            wave_phase_rad: 0.0,
            // Temporal defaults = donor param defaults (identity behaviors).
            posterize_rate: 12.0,
            posterize_seek_delta_ms: 0.0,
            echo_op_time: -0.033,
            echo_op_count: 1.0,
            echo_op_start: 1.0,
            echo_op_decay: 1.0,
            echo_op_operator: 0.0,
            lens_curvature: 0.0,
            lens_h_dec: 0.0,
            lens_v_dec: 0.0,
            mag_pct: 100.0,
            mag_cx_pct: 50.0,
            mag_cy_pct: 50.0,
            mag_size_px: 100.0,
            mag_square: false,
            mag_feather_px: 0.0,
            mag_opacity_pct: 100.0,
            mag_mode: 0.0,
            mirror_angle_deg: 0.0,
            mirror_cx_pct: 50.0,
            mirror_cy_pct: 50.0,
            offset_shift_x: 0.0,
            offset_shift_y: 0.0,
            offset_blend_pct: 0.0,
            spherize_radius_pct: 100.0,
            spherize_axis: 0.0,
            spherize_cx_pct: 50.0,
            spherize_cy_pct: 50.0,
            turb_kind: 0.0,
            turb_amount: 50.0,
            turb_size: 50.0,
            turb_offset: 0.0,
            turb_offset_point: false,
            turb_offset_x_pct: 50.0,
            turb_offset_y_pct: 50.0,
            turb_complexity: 1.0,
            turb_evolution_deg: 0.0,
            turb_cycle: false,
            turb_cycle_revs: 1.0,
            turb_seed: 1.0,
            turb_pinning: 1.0,
            grid_size_px: 60.0,
            grid_border_px: 2.0,
            grid_color: [255.0, 255.0, 255.0],
            grid_opacity_pct: 100.0,
            circle_cx_pct: 50.0,
            circle_cy_pct: 50.0,
            circle_radius_px: 75.0,
            circle_color: [255.0, 255.0, 255.0],
            circle_opacity_pct: 100.0,
            replicate_count: 2.0,
            median_radius: 0.0,
            ramp_start_x_pct: 50.0,
            ramp_start_y_pct: 0.0,
            ramp_start_color: [0.0, 0.0, 0.0],
            ramp_end_x_pct: 50.0,
            ramp_end_y_pct: 50.0,
            ramp_end_color: [255.0, 255.0, 255.0],
            ramp_radial: false,
            ramp_blend_pct: 0.0,
            crop_left_pct: 0.0,
            crop_top_pct: 0.0,
            crop_right_pct: 0.0,
            crop_bottom_pct: 0.0,
            crop_zoom: false,
            crop_feather_px: 0.0,
            edge_feather_amount: 0.0,
            leave_color: [255.0, 0.0, 0.0],
            leave_amount_pct: 0.0,
            leave_tolerance_pct: 15.0,
            leave_softness: 0.0,
            change_from_color: [255.0, 0.0, 0.0],
            change_to_color: [0.0, 0.0, 255.0],
            change_hue_tol_pct: 5.0,
            change_softness_pct: 50.0,
            transform_anchor_x_pct: 50.0,
            transform_anchor_y_pct: 50.0,
            transform_pos_x_pct: 50.0,
            transform_pos_y_pct: 50.0,
            transform_uniform: true,
            transform_scale_w_pct: 100.0,
            transform_scale_h_pct: 100.0,
            transform_skew_deg: 0.0,
            transform_skew_axis_deg: 0.0,
            transform_rotation_deg: 0.0,
            transform_opacity_pct: 100.0,
            ellipse_cx_pct: 50.0,
            ellipse_cy_pct: 50.0,
            ellipse_width_px: 200.0,
            ellipse_height_px: 200.0,
            ellipse_thickness_px: 8.0,
            ellipse_softness_pct: 15.0,
            ellipse_inside: [255.0, 255.0, 255.0],
            ellipse_outside: [0.0, 128.0, 255.0],
            ellipse_composite: false,
            checker_anchor_x_pct: 0.0,
            checker_anchor_y_pct: 0.0,
            checker_width_px: 64.0,
            checker_height_px: 64.0,
            checker_square: true,
            checker_feather_px: 0.0,
            checker_color: [255.0, 255.0, 255.0],
            checker_opacity_pct: 100.0,
            checker_mode: 0.0,
            cell_pattern: 0.0,
            cell_invert: false,
            cell_contrast_pct: 100.0,
            cell_overflow: 0.0,
            cell_disperse: 1.0,
            cell_size_px: 60.0,
            cell_offset_x_px: 0.0,
            cell_offset_y_px: 0.0,
            cell_evolution_deg: 0.0,
            cell_seed: 0.0,
            paint_point_x_pct: 50.0,
            paint_point_y_pct: 50.0,
            paint_selector: 0.0,
            paint_tolerance: 10.0,
            paint_invert: false,
            paint_color: [255.0, 0.0, 0.0],
            paint_opacity_pct: 100.0,
            paint_mode: 0.0,
            bevel_thickness_px: 2.0,
            bevel_angle_deg: -60.0,
            bevel_intensity_pct: 40.0,
            aglow_radius: 30.0,
            aglow_brightness: 252.0,
            aglow_start: [255.0, 255.0, 255.0],
            aglow_end: [255.0, 255.0, 255.0],
            aglow_use_end: false,
            aglow_fade_out: true,
            block_completion_pct: 0.0,
            block_w_px: 1.0,
            block_h_px: 1.0,
            block_feather_pct: 0.0,
            block_soft: true,
            simple_pos_x_pct: 50.0,
            simple_pos_y_pct: 50.0,
            simple_size_px: 64.0,
            simple_align: 1.0,
            simple_color: [255.0, 255.0, 255.0],
            simple_bg_opacity_pct: 0.0,
            timecode_pos_x_pct: 50.0,
            timecode_pos_y_pct: 50.0,
            timecode_size_pct: 15.0,
            timecode_opacity_pct: 100.0,
            clipname_pos_x_pct: 50.0,
            clipname_pos_y_pct: 50.0,
            clipname_size_pct: 15.0,
            lightning_start_x_pct: 10.0,
            lightning_start_y_pct: 10.0,
            lightning_end_x_pct: 90.0,
            lightning_end_y_pct: 90.0,
            lightning_segments: 7.0,
            lightning_amplitude_pct: 10.0,
            lightning_detail: 2.0,
            lightning_detail_amp: 0.3,
            lightning_branching: 0.3,
            lightning_speed: 10.0,
            lightning_width_px: 10.0,
            lightning_core: 0.4,
            lightning_outside: [89.0, 77.0, 255.0],
            lightning_inside: [255.0, 255.0, 255.0],
            lightning_seed: 0.0,
            lightning_mode: 1.0,
            lightning_strike: 0.0,
            linear_wipe_completion_pct: 0.0,
            linear_wipe_angle_deg: 90.0,
            linear_wipe_feather_px: 0.0,
            burnin_source: 0.0,
            burnin_align: 0.0,
            burnin_pos_x_pct: 50.0,
            burnin_pos_y_pct: 50.0,
            burnin_size_pct: 6.0,
            burnin_color: [255.0, 255.0, 255.0],
            burnin_opacity_pct: 60.0,
            corner_pin: [0.0, 0.0, 100.0, 0.0, 100.0, 100.0, 0.0, 100.0],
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
            lumetri_hsl_feather: 2.0,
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
                // The key-mask feather, a percentage of the range width. The
                // default of 2 reproduces the retired hard-coded 2 %.
                p.lumetri_hsl_feather = (get("hslFeather", 2.0) as f32).clamp(0.0, 100.0);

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
            "bokeh-blur" => {
                p.bokeh_amount = get("amount", 60.0).max(0.0) as f32;
                p.bokeh_shape = get("__bokeh_shape", 4.0).clamp(0.0, 5.0) as f32;
                p.bokeh_rotation_deg = get("rotation", 0.0) as f32;
                p.bokeh_highlight = get("highlight", 50.0).clamp(0.0, 100.0) as f32;
                p.bokeh_threshold = get("threshold", 80.0).clamp(0.0, 100.0) as f32;
            }
            "channel-blur" => {
                p.channel_blur = [
                    get("red", 100.0).max(0.0) as f32,
                    get("green", 100.0).max(0.0) as f32,
                    get("blue", 100.0).max(0.0) as f32,
                    get("alpha", 100.0).max(0.0) as f32,
                ];
                p.channel_repeat_edge = get("__channel_repeat", 0.0) > 0.5;
                p.channel_dimensions = get("__channel_dimensions", 0.0).clamp(0.0, 2.0) as f32;
            }
            "compound-blur" => {
                p.compound_max = get("max", 100.0).max(0.0) as f32;
                p.compound_invert = get("__compound_invert", 0.0) > 0.5;
            }
            "focus-blur" => {
                p.focus_amount = get("amount", 100.0).max(0.0) as f32;
                p.focus_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.focus_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.focus_shape = get("__focus_shape", 0.0).clamp(0.0, 1.0) as f32;
                p.focus_angle_deg = get("angle", 0.0) as f32;
                p.focus_size_px = get("size", 1000.0).max(0.0) as f32;
                p.focus_feather_px = get("feather", 1000.0).max(1.0) as f32;
                p.focus_show = get("__focus_show", 0.0) > 0.5;
            }
            "ultra-key" => {
                p.ultra_key_color = [
                    get("keyColorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("keyColorG", 204.0).clamp(0.0, 255.0) as f32,
                    get("keyColorB", 51.0).clamp(0.0, 255.0) as f32,
                ];
                p.ultra_output = get("__ultra_output", 0.0).clamp(0.0, 2.0) as f32;
                p.ultra_setting = get("__ultra_setting", 0.0).clamp(0.0, 3.0) as f32;
                p.ultra_transparency = get("transparency", 45.0) as f32;
                p.ultra_highlight = get("highlight", 10.0) as f32;
                p.ultra_shadow = get("shadow", 50.0) as f32;
                p.ultra_tolerance = get("tolerance", 50.0) as f32;
                p.ultra_pedestal = get("pedestal", 10.0) as f32;
                p.ultra_choke = get("choke", 0.0) as f32;
                p.ultra_soften = get("soften", 0.0) as f32;
                p.ultra_spill = get("spill", 50.0) as f32;
                p.ultra_contrast = get("contrast", 0.0).clamp(0.0, 100.0) as f32;
                p.ultra_mid_point = get("mid_point", 50.0).clamp(0.0, 100.0) as f32;
                p.ultra_desaturate = get("desaturate", 25.0).clamp(0.0, 100.0) as f32;
                p.ultra_spill_range = get("range", 50.0).clamp(0.0, 100.0) as f32;
                p.ultra_spill_luma = get("spill_luma", 50.0).clamp(0.0, 100.0) as f32;
                p.ultra_cc_saturation = get("cc_saturation", 100.0).clamp(0.0, 200.0) as f32;
                p.ultra_cc_hue = get("cc_hue", 0.0).clamp(-180.0, 180.0) as f32;
                p.ultra_cc_luminance = get("cc_luminance", 100.0).clamp(0.0, 200.0) as f32;
            }
            "color-key" => {
                p.color_key_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.color_tolerance = get("tolerance", 0.0).clamp(0.0, 255.0) as f32;
                p.color_feather = get("feather", 0.0).clamp(0.0, 50.0) as f32;
            }
            "luma-key" => {
                p.luma_threshold = get("threshold", 0.0).clamp(0.0, 100.0) as f32;
                p.luma_cutoff = get("cutoff", 0.0).clamp(0.0, 100.0) as f32;
            }
            // ── Wave 1: image-control / alpha / flips / logo ──
            "black-white" => {}
            "horizontal-flip" => {}
            "vertical-flip" => {}
            "color-pass" => {
                p.pass_key_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.pass_similarity = get("similarity", 10.0).clamp(0.0, 100.0) as f32;
                p.pass_reverse = get("__pass_reverse", 0.0) > 0.5;
            }
            "gamma-correction" => {
                p.gamma_value = get("gamma", 10.0).clamp(1.0, 28.0) as f32;
            }
            "channel-mix" => {
                p.mix_matrix = [
                    get("rr", 100.0) as f32,
                    get("rg", 0.0) as f32,
                    get("rb", 0.0) as f32,
                    get("rc", 0.0) as f32,
                    get("gr", 0.0) as f32,
                    get("gg", 100.0) as f32,
                    get("gb", 0.0) as f32,
                    get("gc", 0.0) as f32,
                    get("br", 0.0) as f32,
                    get("bg", 0.0) as f32,
                    get("bb", 100.0) as f32,
                    get("bc", 0.0) as f32,
                ];
                p.mix_mono = get("__mix_mono", 0.0) > 0.5;
            }
            "color-replace" => {
                p.replace_similarity = get("similarity", 10.0).clamp(0.0, 100.0) as f32;
                p.replace_solid = get("__replace_solid", 0.0) > 0.5;
                p.replace_target = [
                    get("targetR", 255.0).clamp(0.0, 255.0) as f32,
                    get("targetG", 0.0).clamp(0.0, 255.0) as f32,
                    get("targetB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.replace_color = [
                    get("replaceR", 0.0).clamp(0.0, 255.0) as f32,
                    get("replaceG", 0.0).clamp(0.0, 255.0) as f32,
                    get("replaceB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "alpha-adjust" => {
                p.alpha_opacity = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.alpha_ignore = get("__alpha_ignore", 0.0) > 0.5;
                p.alpha_invert = get("__alpha_invert", 0.0) > 0.5;
                p.alpha_mask_only = get("__alpha_mask_only", 0.0) > 0.5;
            }
            "logo-cutout" => {
                p.logo_bg = get("__logo_bg", 0.0).clamp(0.0, 2.0) as f32;
                p.logo_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.logo_threshold = get("threshold", 5.0).clamp(0.0, 100.0) as f32;
                p.logo_softness = get("softness", 10.0).clamp(0.0, 100.0) as f32;
                p.logo_unmult = get("__logo_unmult", 1.0) > 0.5;
                p.logo_invert = get("__logo_invert", 0.0) > 0.5;
            }
            // ── Wave 3: stylize + stroke (donor 1:1 param ids) ──
            "brush-strokes" => {
                p.brush_angle_deg = get("angle", 135.0) as f32;
                p.brush_size = get("size", 2.0).max(0.0) as f32;
                p.brush_length = get("length", 10.0).max(0.0) as f32;
                p.brush_density = get("density", 1.0).max(0.0) as f32;
                p.brush_randomness = get("randomness", 1.0).max(0.0) as f32;
                p.brush_surface = get("__brush_surface", 0.0).clamp(0.0, 3.0) as f32;
                p.brush_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "color-emboss" => {
                p.emboss_dir_deg = get("direction", 45.0) as f32;
                p.emboss_relief = get("relief", 1.0).max(0.0) as f32;
                p.emboss_contrast = get("contrast", 100.0).max(0.0) as f32;
                p.emboss_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "roughen-edges" => {
                p.rough_edge_type = get("__rough_edge_type", 0.0).clamp(0.0, 7.0) as f32;
                p.rough_edge_color = [
                    get("edgeColorR", 204.0).clamp(0.0, 255.0) as f32,
                    get("edgeColorG", 128.0).clamp(0.0, 255.0) as f32,
                    get("edgeColorB", 51.0).clamp(0.0, 255.0) as f32,
                ];
                p.rough_border_px = get("border", 8.0).max(0.0) as f32;
                p.rough_sharp = get("sharpness", 1.0).max(0.0) as f32;
                p.rough_influence = get("influence", 1.0).clamp(0.0, 1.0) as f32 * 100.0;
                p.rough_scale_pct = get("scale", 100.0).clamp(10.0, 1000.0) as f32;
                p.rough_stretch = get("stretch", 0.0).clamp(-10.0, 10.0) as f32;
                p.rough_off_x = get("offsetX", 0.0) as f32;
                p.rough_off_y = get("offsetY", 0.0) as f32;
                p.rough_complexity = get("complexity", 2.0).clamp(1.0, 10.0) as f32;
                p.rough_evolution_deg = get("evolution", 0.0) as f32;
                p.rough_seed = get("seed", 0.0).max(0.0) as f32;
            }
            "mosaic" => {
                p.mosaic_bx = get("horizontal", 10.0).max(1.0) as f32;
                p.mosaic_by = get("vertical", 10.0).max(1.0) as f32;
                p.mosaic_soft = get("softness", 0.0).clamp(0.0, 100.0) as f32;
            }
            "find-edges" => {
                p.edge_invert = get("__edge_invert", 0.0) > 0.5;
                p.edge_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "strobe" => {
                p.strobe_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.strobe_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
                // strobe_on is eval-time only (clip-local gate in
                // evaluate_effect); from_browser keeps the default off.
            }
            "stroke" => {
                p.stroke_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.stroke_width_px = get("width", 4.0).max(0.0) as f32;
                p.stroke_position = get("__stroke_position", 0.0).clamp(0.0, 2.0) as f32;
                p.stroke_opacity = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.stroke_only = get("__stroke_only", 0.0) > 0.5;
            }
            // ── Wave 3 Batch 2: lights (donor 1:1 param ids) ──
            "echo-glow" => {
                p.echo_threshold = get("threshold", 60.0).clamp(0.0, 100.0) as f32;
                p.echo_count = get("echoes", 4.0).clamp(1.0, 12.0) as f32;
                p.echo_radius_px = get("radius", 12.0).max(0.0) as f32;
                p.echo_spread = get("spread", 1.8).max(1.0) as f32;
                p.echo_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.echo_decay = get("decay", 50.0).clamp(0.0, 100.0) as f32;
                p.echo_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 217.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 153.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "edge-glow" => {
                p.edge_threshold = get("threshold", 20.0).clamp(0.0, 100.0) as f32;
                p.edge_width_px = get("width", 2.0).max(0.0) as f32;
                p.edge_radius_px = get("radius", 10.0).max(0.0) as f32;
                p.edge_intensity = get("intensity", 150.0).max(0.0) as f32;
                p.edge_color = [
                    get("colorR", 77.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 204.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.edge_only = get("__edge_only", 0.0) > 0.5;
            }
            "glint" => {
                p.glint_threshold = get("threshold", 75.0).clamp(0.0, 100.0) as f32;
                p.glint_rays = get("__glint_rays", 1.0).clamp(0.0, 3.0) as f32;
                p.glint_length_px = get("length", 60.0).max(0.0) as f32;
                p.glint_rotation_deg = get("rotation", 45.0) as f32;
                p.glint_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.glint_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.glint_colorize = get("colorize", 0.0).clamp(0.0, 100.0) as f32;
            }
            "light-leaks" => {
                p.leaks_c1 = [
                    get("c1R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c1G", 115.0).clamp(0.0, 255.0) as f32,
                    get("c1B", 26.0).clamp(0.0, 255.0) as f32,
                ];
                p.leaks_c2 = [
                    get("c2R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c2G", 38.0).clamp(0.0, 255.0) as f32,
                    get("c2B", 89.0).clamp(0.0, 255.0) as f32,
                ];
                p.leaks_intensity = get("intensity", 70.0).clamp(0.0, 100.0) as f32;
                p.leaks_scale_pct = get("scale", 100.0).clamp(10.0, 1000.0) as f32;
                p.leaks_direction_deg = get("direction", 30.0) as f32;
                p.leaks_seed = get("seed", 0.0).max(0.0) as f32;
                p.leaks_mode = get("__leaks_mode", 0.0).clamp(0.0, 2.0) as f32;
            }
            "rgb-split" => {
                p.rgb_radial = get("__rgb_radial", 0.0) > 0.5;
                p.rgb_amount_px = get("amount", 10.0).max(0.0) as f32;
                p.rgb_angle_deg = get("angle", 0.0) as f32;
                p.rgb_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.rgb_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.rgb_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "volumetric-rays" => {
                p.vol_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.vol_cy_pct = get("centerY", 25.0).clamp(0.0, 100.0) as f32;
                p.vol_threshold = get("threshold", 60.0).clamp(0.0, 100.0) as f32;
                p.vol_length_pct = get("length", 50.0).clamp(0.0, 100.0) as f32;
                p.vol_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.vol_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 242.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 204.0).clamp(0.0, 255.0) as f32,
                ];
                p.vol_only = get("__vol_only", 0.0) > 0.5;
            }
            "wonder-glow" => {
                p.wonder_threshold = get("threshold", 60.0).clamp(0.0, 100.0) as f32;
                p.wonder_radius_px = get("radius", 25.0).max(0.0) as f32;
                p.wonder_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.wonder_saturation = get("saturation", 100.0).max(0.0) as f32;
                p.wonder_use_color = get("__wonder_use_color", 0.0) > 0.5;
                p.wonder_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 204.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 128.0).clamp(0.0, 255.0) as f32,
                ];
                p.wonder_screen = get("__wonder_screen", 0.0) > 0.5;
            }
            "lens-flare" => {
                p.flare_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.flare_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.flare_brightness = get("brightness", 100.0).clamp(0.0, 300.0) as f32;
                p.flare_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
                p.flare_lens_type = get("__flare_lens_type", 0.0).clamp(0.0, 3.0) as f32;
                p.flare_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 230.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 191.0).clamp(0.0, 255.0) as f32,
                ];
                p.flare_size_pct = get("size", 100.0).clamp(10.0, 400.0) as f32;
                p.flare_ghosts = get("ghosts", 3.0).clamp(0.0, 8.0) as f32;
            }
            // ── Wave 3 Batch 3: generate + perspective (donor 1:1 ids) ──
            "gradient" => {
                p.grad_start_x_pct = get("startX", 50.0).clamp(0.0, 100.0) as f32;
                p.grad_start_y_pct = get("startY", 0.0).clamp(0.0, 100.0) as f32;
                p.grad_start_color = [
                    get("startColorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.grad_end_x_pct = get("endX", 50.0).clamp(0.0, 100.0) as f32;
                p.grad_end_y_pct = get("endY", 100.0).clamp(0.0, 100.0) as f32;
                p.grad_end_color = [
                    get("endColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.grad_shape = get("__grad_shape", 0.0).clamp(0.0, 3.0) as f32;
                p.grad_scatter = get("scatter", 0.0).clamp(0.0, 100.0) as f32;
                p.grad_midpoint = get("midpoint", 50.0).clamp(1.0, 99.0) as f32;
                p.grad_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "four-color-gradient" => {
                p.four_c1 = [
                    get("c1R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c1G", 255.0).clamp(0.0, 255.0) as f32,
                    get("c1B", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_c2 = [
                    get("c2R", 0.0).clamp(0.0, 255.0) as f32,
                    get("c2G", 255.0).clamp(0.0, 255.0) as f32,
                    get("c2B", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_c3 = [
                    get("c3R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c3G", 0.0).clamp(0.0, 255.0) as f32,
                    get("c3B", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_c4 = [
                    get("c4R", 0.0).clamp(0.0, 255.0) as f32,
                    get("c4G", 0.0).clamp(0.0, 255.0) as f32,
                    get("c4B", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_blend = get("blend", 100.0).clamp(1.0, 1000.0) as f32;
                p.four_opacity = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "long-shadow" => {
                p.long_angle_deg = get("angle", 135.0) as f32;
                p.long_length_px = get("length", 100.0).max(0.0) as f32;
                p.long_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.long_opacity = get("opacity", 50.0).clamp(0.0, 100.0) as f32;
                p.long_fade = get("__long_fade", 1.0) > 0.5;
                p.long_only = get("__long_only", 0.0) > 0.5;
            }
            "drop-shadow" => {
                p.drop_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.drop_opacity = get("opacity", 50.0).clamp(0.0, 100.0) as f32;
                p.drop_direction_deg = get("direction", 135.0) as f32;
                p.drop_distance_px = get("distance", 5.0).max(0.0) as f32;
                p.drop_softness = get("softness", 0.0).max(0.0) as f32;
                p.drop_only = get("__drop_only", 0.0) > 0.5;
            }
            "basic-3d" => {
                p.basic_swivel_deg = get("swivel", 0.0) as f32;
                p.basic_tilt_deg = get("tilt", 0.0) as f32;
                p.basic_distance = get("distance", 0.0) as f32;
            }
            // ── Transform presets (donor 1:1 ids) ──
            "grow" => {
                p.grow_scale_pct = get("__grow_scale", 100.0) as f32;
                p.grow_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.grow_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
            }
            "shrink" => {
                p.shrink_scale_pct = get("__shrink_scale", 100.0) as f32;
                p.shrink_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.shrink_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
            }
            "move" => {
                p.move_from_x = get("fromX", -100.0) as f32;
                p.move_from_y = get("fromY", 0.0) as f32;
                p.move_to_x = get("toX", 0.0) as f32;
                p.move_to_y = get("toY", 0.0) as f32;
                p.move_easing = get("__move_easing", 3.0).clamp(0.0, 3.0) as f32;
                p.move_progress = get("__move_progress", 0.0).clamp(0.0, 1.0) as f32;
                p.move_blur = get("motionBlur", 0.0).clamp(0.0, 100.0) as f32;
                p.move_span = get("__move_span", 0.0).max(0.0) as f32;
            }
            "spin" => {
                p.spin_angle_deg = get("__spin_angle", 0.0) as f32;
                p.spin_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.spin_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.spin_scale_pct = get("scale", 100.0).clamp(1.0, 1000.0) as f32;
            }
            "wiggle" => {
                p.wiggle_t = get("__wiggle_t", 0.0);
                p.wiggle_seed = get("seed", 0.0).max(0.0) as f32;
                p.wiggle_amount_px = get("amount", 20.0).max(0.0) as f32;
                p.wiggle_rotation_deg = get("rotation", 0.0).max(0.0) as f32;
                p.wiggle_scale_pct = get("scale", 0.0).clamp(0.0, 100.0) as f32;
                p.wiggle_dims = get("__wiggle_dims", 0.0).clamp(0.0, 2.0) as f32;
            }
            "camera-shake" => {
                p.shake_t0 = get("__shake_t0", 0.0);
                p.shake_freq = get("frequency", 4.0).clamp(0.1, 60.0) as f32;
                p.shake_seed = get("seed", 0.0).max(0.0) as f32;
                p.shake_amount_px = get("amount", 20.0).max(0.0) as f32;
                p.shake_rotation_deg = get("rotation", 1.0).max(0.0) as f32;
                p.shake_zoom_pct = get("zoom", 5.0).clamp(0.0, 100.0) as f32;
                p.shake_octaves = get("complexity", 3.0).clamp(1.0, 6.0) as f32;
                p.shake_blur = get("motionBlur", 0.0).clamp(0.0, 100.0) as f32;
                p.shake_fps = get("__shake_fps", 30.0).clamp(1.0, 240.0) as f32;
            }
            "rotate-3d" => {
                p.rot3d_ax_deg = get("rotX", 0.0) as f32;
                p.rot3d_ay_deg = get("rotY", 0.0) as f32;
                p.rot3d_az_deg = get("rotZ", 0.0) as f32;
                p.rot3d_z = get("z", 0.0) as f32;
                p.rot3d_persp = get("perspective", 50.0).clamp(0.0, 100.0) as f32;
                p.rot3d_hide_back = get("__rot3d_hide_back", 0.0) > 0.5;
            }
            // ── Wave 3 Batch 4 donors (vendor/color.rs) ──
            "vignette" => {
                p.vignette_amount = get("amount", -50.0).clamp(-100.0, 100.0) as f32;
                p.vignette_midpoint = get("midpoint", 50.0).clamp(0.0, 100.0) as f32;
                p.vignette_roundness = get("roundness", 0.0).clamp(-100.0, 100.0) as f32;
                p.vignette_feather = get("feather", 50.0).clamp(0.0, 100.0) as f32;
                p.vignette_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "cineon-converter" => {
                p.cineon_mode = get("__cineon_mode", 0.0);
                p.cineon_black10 = get("black10", 95.0).clamp(0.0, 1023.0);
                let white = get("white10", 685.0).clamp(0.0, 1023.0);
                p.cineon_white10 = white.max(p.cineon_black10 + 1.0);
                p.cineon_black_internal = get("blackInternal", 0.0).clamp(0.0, 255.0);
                p.cineon_white_internal = get("whiteInternal", 255.0).clamp(0.0, 255.0);
                p.cineon_gamma = get("gamma", 1.7).max(0.1);
                p.cineon_rolloff = get("rolloff", 20.0).clamp(0.0, 255.0);
            }
            "noise" => {
                p.noise_amount = get("amount", 10.0).clamp(0.0, 100.0) as f32;
                p.noise_colored = get("__noise_color", 0.0) > 0.5;
                p.noise_clip = get("__noise_clip", 0.0) > 0.5;
                p.noise_grain_size = get("grainSize", 1.0).max(1.0) as f32;
                // Donor `cx.seconds` — resolved time, not wall clock.
                p.noise_t = get("__noise_t", 0.0);
            }
            // ── Wave 3 Batch 4 donors (vendor/rounded_crop.rs, clone.rs,
            // vendor/auto_align.rs) ──
            "rounded-crop" => {
                p.rp_left = get("left", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_top = get("top", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_right = get("right", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_bottom = get("bottom", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_radius = get("radius", 40.0).max(0.0) as f32;
                p.rp_feather = get("feather", 0.0).max(0.0) as f32;
                p.rp_border = get("border", 0.0).max(0.0) as f32;
                p.rp_border_color = [
                    get("borderColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("borderColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("borderColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "clone" => {
                p.clone_columns = get("columns", 2.0).clamp(1.0, 16.0);
                p.clone_rows = get("rows", 1.0).clamp(1.0, 16.0);
                p.clone_gap = get("gap", 0.0).max(0.0) as f32;
                p.clone_mirror = get("__clone_mirror", 0.0) > 0.5;
            }
            "auto-align" => {
                p.aa_horizontal = get("__aa_horizontal", 2.0).clamp(0.0, 3.0);
                p.aa_vertical = get("__aa_vertical", 2.0).clamp(0.0, 3.0);
                p.aa_margin_x = get("marginX", 0.0).max(0.0) as f32;
                p.aa_margin_y = get("marginY", 0.0).max(0.0) as f32;
            }
            "spacer" => {
                p.spacer_left = get("left", 40.0).max(0.0) as f32;
                p.spacer_top = get("top", 40.0).max(0.0) as f32;
                p.spacer_right = get("right", 40.0).max(0.0) as f32;
                p.spacer_bottom = get("bottom", 40.0).max(0.0) as f32;
                p.spacer_uniform = get("__spacer_uniform", 1.0) > 0.5;
                p.spacer_radius = get("radius", 0.0).max(0.0) as f32;
                p.spacer_fill = get("__spacer_fill", 0.0) > 0.5;
                p.spacer_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "linear-wipe" => {
                p.linear_wipe_completion_pct = get("completion", 0.0).clamp(0.0, 100.0) as f32;
                p.linear_wipe_angle_deg = get("angle", 90.0) as f32;
                p.linear_wipe_feather_px = get("feather", 0.0).max(0.0) as f32;
            }
            // ── CSS-FX family: distort + FilmImpact looks ──
            // Each arm reproduces the exact buildFilter math from
            // video-effects.ts (the preview's rendering contract).
            "lens-distortion" => {
                // True warp params (donor 1:1). Legacy fx_* writes kept so
                // the GPU generic path renders exactly as before.
                let curv = get("curvature", 0.0);
                p.lens_curvature = curv as f32;
                p.lens_h_dec = get("horizontalDecentering", 0.0) as f32;
                p.lens_v_dec = get("verticalDecentering", 0.0) as f32;
                p.fx_scale = (1.0 + curv * 0.005) as f32;
                if curv > 0.0 {
                    p.fx_corner_radius_pct = (curv * 0.5) as f32;
                }
            }
            "magnify" => {
                p.mag_pct = get("magnification", 100.0) as f32;
                p.mag_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.mag_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.mag_size_px = get("size", 100.0).max(0.0) as f32;
                p.mag_square = get("__mag_shape", 0.0) > 0.5;
                p.mag_feather_px = get("feather", 0.0).max(0.0) as f32;
                p.mag_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.mag_mode = get("__mag_mode", 0.0).clamp(0.0, 4.0) as f32;
                p.fx_scale = (get("magnification", 100.0) / 100.0) as f32;
            }
            "mirror" => {
                let angle = get("reflectionAngle", 0.0);
                p.mirror_angle_deg = angle as f32;
                p.mirror_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.mirror_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.fx_flip_x = angle >= 90.0 && angle <= 270.0;
            }
            "offset" => {
                p.offset_shift_x = get("shiftX", 0.0) as f32;
                p.offset_shift_y = get("shiftY", 0.0) as f32;
                p.offset_blend_pct = get("blend", 0.0).clamp(0.0, 100.0) as f32;
                p.fx_translate = [get("shiftX", 0.0) as f32, get("shiftY", 0.0) as f32];
            }
            "spherize" => {
                let r = get("radius", 100.0);
                p.spherize_radius_pct = r as f32;
                p.spherize_axis = get("__spherize_axis", 0.0).clamp(0.0, 2.0) as f32;
                p.spherize_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.spherize_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.fx_scale = (1.0 + r * 0.003) as f32;
                p.fx_corner_radius_pct = (r.abs() * 0.5) as f32;
            }
            "turbulent-displace" => {
                p.turb_kind = get("__turb_kind", 0.0).clamp(0.0, 8.0) as f32;
                p.turb_amount = get("displacement", 50.0) as f32;
                p.turb_size = get("size", 50.0).max(0.5) as f32;
                // New point controls win when present; otherwise the legacy
                // scalar keeps its exact historical behavior.
                p.turb_offset_point =
                    browser.contains_key("offsetX") || browser.contains_key("offsetY");
                p.turb_offset_x_pct = get("offsetX", 50.0).clamp(0.0, 100.0) as f32;
                p.turb_offset_y_pct = get("offsetY", 50.0).clamp(0.0, 100.0) as f32;
                p.turb_offset = get("offset", 0.0) as f32;
                p.turb_complexity = get("complexity", 1.0).clamp(1.0, 10.0) as f32;
                p.turb_evolution_deg = get("evolution", 0.0) as f32;
                p.turb_cycle = get("__turb_cycle", 0.0) > 0.5;
                p.turb_cycle_revs = get("cycleRevs", 1.0).max(1.0) as f32;
                p.turb_seed = get("seed", 1.0).max(0.0) as f32;
                p.turb_pinning = get("__turb_pinning", 1.0).clamp(0.0, 3.0) as f32;
                p.blur_radius = (get("displacement", 50.0) * 0.02) as f32;
            }
            "twirl" => {
                // True warp params for the CPU kernel (angle 0 / radius 0 =
                // identity). The legacy fx_* writes are kept so the GPU
                // generic path renders exactly as before this change.
                let angle = get("angle", 0.0);
                p.twirl_angle_deg = angle as f32;
                p.twirl_radius_px = get("radius", 100.0).max(0.0) as f32;
                p.twirl_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.twirl_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.fx_rotate_deg = (angle * 0.1) as f32;
                p.fx_scale = (1.0 + angle.abs() * 0.0002) as f32;
            }
            "wave-warp" => {
                // True warp params; phase resolved per-frame in
                // `evaluate_effect` (needs clip time). Legacy blur write kept
                // for the GPU generic path.
                p.wave_height_px = get("waveHeight", 50.0) as f32;
                p.wave_width_px = get("waveWidth", 120.0).max(1.0) as f32;
                p.wave_dir_deg = get("direction", 90.0) as f32;
                p.wave_speed = get("waveSpeed", 1.0) as f32;
                p.wave_phase_deg = get("phase", 0.0) as f32;
                p.wave_shape = get("__wave_shape", 0.0).clamp(0.0, 3.0) as f32;
                p.blur_radius = (get("waveHeight", 50.0) * 0.01) as f32;
            }
            // ── Temporal (Phase 6 donor ports: vendor/temporal.rs) ──
            "posterize-time" => {
                // Donor `rate`: fps 0.1..99, default 12 (vfx.rs:628).
                p.posterize_rate = get("rate", 12.0).clamp(0.1, 99.0);
            }
            "echo" => {
                // Donor temporal Echo (NOT Echo Glow): time seconds −2..2
                // (default −0.033), count 0..30 (default 1), start intensity
                // 0..1 (default 1), decay 0..2 (default 1), operator index
                // (vfx.rs:806-815; the string select is encoded upstream).
                p.echo_op_time = get("time", -0.033).clamp(-2.0, 2.0);
                p.echo_op_count = get("count", 1.0).clamp(0.0, 30.0);
                p.echo_op_start = get("startIntensity", 1.0).clamp(0.0, 1.0) as f32;
                p.echo_op_decay = get("decay", 1.0).clamp(0.0, 2.0) as f32;
                p.echo_op_operator = get("__echo_operator", 0.0).clamp(0.0, 6.0);
            }
            // ── Batch-8 text burn-in (vendor/adopted.rs) ──
            "simple-text" => {
                p.simple_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.simple_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.simple_size_px = get("size", 64.0).max(2.0) as f32;
                p.simple_align = get("__simple_align", 1.0).clamp(0.0, 2.0) as f32;
                p.simple_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.simple_bg_opacity_pct = get("backgroundOpacity", 0.0).clamp(0.0, 100.0) as f32;
            }
            "timecode" => {
                p.timecode_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.timecode_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.timecode_size_pct = get("size", 15.0).clamp(0.0, 100.0) as f32;
                p.timecode_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "clip-name" => {
                p.clipname_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.clipname_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.clipname_size_pct = get("size", 15.0).clamp(0.0, 100.0) as f32;
            }
            "lightning" => {
                p.lightning_start_x_pct = get("startX", 10.0).clamp(0.0, 100.0) as f32;
                p.lightning_start_y_pct = get("startY", 10.0).clamp(0.0, 100.0) as f32;
                p.lightning_end_x_pct = get("endX", 90.0).clamp(0.0, 100.0) as f32;
                p.lightning_end_y_pct = get("endY", 90.0).clamp(0.0, 100.0) as f32;
                p.lightning_segments = get("segments", 7.0).clamp(1.0, 100.0) as f32;
                p.lightning_amplitude_pct = get("amplitude", 10.0).clamp(0.0, 100.0) as f32;
                p.lightning_detail = get("detail", 2.0).clamp(0.0, 6.0) as f32;
                p.lightning_detail_amp = get("detailAmplitude", 0.3).clamp(0.0, 1.0) as f32;
                p.lightning_branching = get("branching", 0.3).clamp(0.0, 1.0) as f32;
                p.lightning_speed = get("speed", 10.0).max(0.0) as f32;
                p.lightning_width_px = get("width", 10.0).max(0.5) as f32;
                p.lightning_core = get("core", 0.4).clamp(0.0, 1.0) as f32;
                p.lightning_outside = [
                    get("outsideR", 89.0).clamp(0.0, 255.0) as f32,
                    get("outsideG", 77.0).clamp(0.0, 255.0) as f32,
                    get("outsideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.lightning_inside = [
                    get("insideR", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideG", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.lightning_seed = get("seed", 0.0).max(0.0) as f32;
                p.lightning_mode = get("__lightning_mode", 1.0).clamp(0.0, 4.0) as f32;
            }
            "metadata-burnin" => {
                p.burnin_source = get("__burnin_source", 0.0).clamp(0.0, 2.0) as f32;
                p.burnin_align = get("__burnin_align", 0.0).clamp(0.0, 7.0) as f32;
                p.burnin_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.burnin_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.burnin_size_pct = get("size", 6.0).clamp(0.0, 100.0) as f32;
                p.burnin_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.burnin_opacity_pct = get("opacity", 60.0).clamp(0.0, 100.0) as f32;
            }
            // ── Batch-7 stylize adoptions (vendor/adopted.rs) ──
            "ellipse" => {
                p.ellipse_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.ellipse_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.ellipse_width_px = get("width", 200.0).max(1.0) as f32;
                p.ellipse_height_px = get("height", 200.0).max(1.0) as f32;
                p.ellipse_thickness_px = get("thickness", 8.0).max(0.5) as f32;
                p.ellipse_softness_pct = get("softness", 15.0).clamp(0.0, 100.0) as f32;
                p.ellipse_inside = [
                    get("insideR", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideG", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.ellipse_outside = [
                    get("outsideR", 0.0).clamp(0.0, 255.0) as f32,
                    get("outsideG", 128.0).clamp(0.0, 255.0) as f32,
                    get("outsideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.ellipse_composite = get("__ellipse_composite", 0.0) > 0.5;
            }
            "checkerboard" => {
                p.checker_anchor_x_pct = get("anchorX", 0.0).clamp(0.0, 100.0) as f32;
                p.checker_anchor_y_pct = get("anchorY", 0.0).clamp(0.0, 100.0) as f32;
                p.checker_width_px = get("width", 64.0).max(1.0) as f32;
                p.checker_height_px = get("height", 64.0).max(1.0) as f32;
                p.checker_square = get("__checker_square", 1.0) > 0.5;
                p.checker_feather_px = get("feather", 0.0).max(0.0) as f32;
                p.checker_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.checker_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.checker_mode = get("__checker_mode", 0.0).clamp(0.0, 5.0) as f32;
            }
            "cell-pattern" => {
                p.cell_pattern = get("__cell_pattern", 0.0).clamp(0.0, 7.0) as f32;
                p.cell_invert = get("__cell_invert", 0.0) > 0.5;
                p.cell_contrast_pct = get("contrast", 100.0).max(0.0) as f32;
                p.cell_overflow = get("__cell_overflow", 0.0).clamp(0.0, 2.0) as f32;
                p.cell_disperse = get("disperse", 1.0).clamp(0.0, 1.5) as f32;
                p.cell_size_px = get("size", 60.0).max(1.0) as f32;
                p.cell_offset_x_px = get("offsetX", 0.0) as f32;
                p.cell_offset_y_px = get("offsetY", 0.0) as f32;
                p.cell_evolution_deg = get("evolution", 0.0) as f32;
                p.cell_seed = get("seed", 0.0).max(0.0) as f32;
            }
            "paint-bucket" => {
                p.paint_point_x_pct = get("pointX", 50.0).clamp(0.0, 100.0) as f32;
                p.paint_point_y_pct = get("pointY", 50.0).clamp(0.0, 100.0) as f32;
                p.paint_selector = get("__paint_selector", 0.0).clamp(0.0, 3.0) as f32;
                p.paint_tolerance = get("tolerance", 10.0).clamp(0.0, 255.0) as f32;
                p.paint_invert = get("__paint_invert", 0.0) > 0.5;
                p.paint_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.paint_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.paint_mode = get("__paint_mode", 0.0).clamp(0.0, 4.0) as f32;
            }
            "bevel-alpha" => {
                p.bevel_thickness_px = get("thickness", 2.0).max(0.0) as f32;
                p.bevel_angle_deg = get("angle", -60.0) as f32;
                p.bevel_intensity_pct = get("intensity", 40.0).clamp(0.0, 100.0) as f32;
            }
            "alpha-glow" => {
                p.aglow_radius = get("glow", 30.0).max(0.0) as f32;
                p.aglow_brightness = get("brightness", 252.0).clamp(0.0, 255.0) as f32;
                p.aglow_start = [
                    get("startColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("startColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("startColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.aglow_end = [
                    get("endColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.aglow_use_end = get("__aglow_use_end", 0.0) > 0.5;
                p.aglow_fade_out = get("__aglow_fade_out", 1.0) > 0.5;
            }
            "block-dissolve" => {
                p.block_completion_pct = get("completion", 0.0).clamp(0.0, 100.0) as f32;
                p.block_w_px = get("blockW", 1.0).max(1.0) as f32;
                p.block_h_px = get("blockH", 1.0).max(1.0) as f32;
                p.block_feather_pct = get("feather", 0.0).clamp(0.0, 100.0) as f32;
                p.block_soft = get("__block_soft", 1.0) > 0.5;
            }
            // ── Batch-6 gpufx adoptions (vendor/adopted.rs) ──
            "crop" => {
                p.crop_left_pct = get("left", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_top_pct = get("top", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_right_pct = get("right", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_bottom_pct = get("bottom", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_zoom = get("__crop_zoom", 0.0) > 0.5;
                p.crop_feather_px = get("feather", 0.0).max(0.0) as f32;
            }
            "edge-feather" => {
                p.edge_feather_amount = get("amount", 0.0).clamp(0.0, 100.0) as f32;
            }
            "leave-color" => {
                p.leave_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.leave_amount_pct = get("amount", 0.0).clamp(0.0, 100.0) as f32;
                p.leave_tolerance_pct = get("tolerance", 15.0).clamp(0.0, 100.0) as f32;
                p.leave_softness = get("softness", 0.0).clamp(0.0, 100.0) as f32;
            }
            "change-to-color" => {
                p.change_from_color = [
                    get("fromR", 255.0).clamp(0.0, 255.0) as f32,
                    get("fromG", 0.0).clamp(0.0, 255.0) as f32,
                    get("fromB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.change_to_color = [
                    get("toR", 0.0).clamp(0.0, 255.0) as f32,
                    get("toG", 0.0).clamp(0.0, 255.0) as f32,
                    get("toB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.change_hue_tol_pct = get("hueTolerance", 5.0).clamp(0.0, 100.0) as f32;
                p.change_softness_pct = get("softness", 50.0).clamp(0.0, 100.0) as f32;
            }
            "transform" => {
                p.transform_anchor_x_pct = get("anchorX", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_anchor_y_pct = get("anchorY", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_uniform = get("__transform_uniform", 1.0) > 0.5;
                p.transform_scale_w_pct = get("scaleWidth", 100.0).max(0.0) as f32;
                p.transform_scale_h_pct = get("scaleHeight", 100.0).max(0.0) as f32;
                p.transform_skew_deg = get("skew", 0.0).clamp(-70.0, 70.0) as f32;
                p.transform_skew_axis_deg = get("skewAxis", 0.0) as f32;
                p.transform_rotation_deg = get("rotation", 0.0) as f32;
                p.transform_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            // ── Batch-5 generate adoptions (vendor/adopted.rs) ──
            "grid" => {
                p.grid_size_px = get("size", 60.0).max(1.0) as f32;
                p.grid_border_px = get("border", 2.0).max(0.0) as f32;
                p.grid_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.grid_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "circle" => {
                p.circle_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.circle_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.circle_radius_px = get("radius", 75.0).max(0.0) as f32;
                p.circle_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.circle_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "replicate" => {
                p.replicate_count = get("count", 2.0).clamp(1.0, 16.0) as f32;
            }
            "median" => {
                p.median_radius = get("radius", 0.0).clamp(0.0, 4.0) as f32;
            }
            "ramp" => {
                p.ramp_start_x_pct = get("startX", 50.0).clamp(0.0, 100.0) as f32;
                p.ramp_start_y_pct = get("startY", 0.0).clamp(0.0, 100.0) as f32;
                p.ramp_start_color = [
                    get("startColorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.ramp_end_x_pct = get("endX", 50.0).clamp(0.0, 100.0) as f32;
                p.ramp_end_y_pct = get("endY", 50.0).clamp(0.0, 100.0) as f32;
                p.ramp_end_color = [
                    get("endColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.ramp_radial = get("__ramp_radial", 0.0) > 0.5;
                p.ramp_blend_pct = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "corner-pin" => {
                // Percent corners, identity defaults.
                let g = |k: &str, d: f64| get(k, d).clamp(0.0, 100.0) as f32;
                p.corner_pin = [
                    g("upperLeftX", 0.0),
                    g("upperLeftY", 0.0),
                    g("upperRightX", 100.0),
                    g("upperRightY", 0.0),
                    g("lowerRightX", 100.0),
                    g("lowerRightY", 100.0),
                    g("lowerLeftX", 0.0),
                    g("lowerLeftY", 100.0),
                ];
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
    /// Authored string for text effects (`simple-text` content). Empty for
    /// every other kind. Strings cannot ride `EffectParams` (Copy+f64 map),
    /// so they travel here, filled by evaluation from the effect bag.
    pub text: String,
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

/// Opaque provider-map token naming a clip's decoder cursor.
///
/// This is a stable IDENTITY (`(source, clip)`), not an allocation decision:
/// the provider cache separately decides how many physical decoder cursors
/// exist and aliases clips that never need independent positions. The token is
/// never a filesystem path — the cache resolves the real file from the `src`,
/// never from this key.
pub fn provider_key_for(src: &str, clip_id: &str) -> String {
    // The src is NORMALISED here, so that EVERY site that names a decoder
    // cursor derives the SAME key: the evaluator, the conflict-based slot
    // allocator, the export runtime's provider map, and the fast path.
    //
    // Without this, a clip whose `details.src` carried a stray space produced
    // a key the provider map did not hold — the renderer fell back to the
    // bare-`src` alias, which is the source's PRIMARY cursor, and the shared
    // cursor the per-clip key exists to avoid. The mismatch was silent: the
    // fallback is a documented, logged path.
    let src = src.trim();
    // `\u{1}` cannot occur in a file path, so a derived key can never collide
    // with a bare-`src` alias.
    format!("{src}\u{1}{clip_id}")
}

pub struct MediaRef {
    pub src: String,
    /// Opaque provider-map token naming the decoder CURSOR for this clip. Stable
    /// identity, produced by [`provider_key_for`]; the provider cache decides
    /// how many physical cursors exist and aliases non-conflicting clips to one.
    pub provider_key: String,
    pub local_time_ms: f64,
    pub width: f64,
    pub height: f64,
    /// Frame Blend % (Phase 6 temporal foundation, `details.frameBlend` 0–100):
    /// how much neighbouring source frames cross-fade into the current one
    /// during speed changes. 0 = nearest-frame sampling (identity); > 0 runs
    /// `vendor::temporal::blend_frames` against the adjacent source frame.
    pub frame_blend: f64,
    /// True when `details.reverse` mirrored this source time. The renderer
    /// uses it to pick a direction-consistent Frame Blend neighbour.
    pub source_reversed: bool,
    /// Valid source trim interval `[trim_from_ms, trim_to_ms)` (end-exclusive).
    /// Frame Blend neighbours are clamped inside it.
    pub trim_from_ms: f64,
    pub trim_to_ms: f64,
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
///   - `ner-render-graph` builder (loud cross-dissolve fallback + error diagnostic)
///   - `ner-gpu` executor (final loud fallback to `FALLBACK_TRANSITION_KIND`)
///
/// If a transition kind is NOT in this list, it is degraded LOUDLY to
/// `FALLBACK_TRANSITION_KIND` (= `cross-dissolve`) with an error/warning
/// diagnostic rather than crashing the export (NEVER-FAIL contract).
/// Keep this in sync with the `match kind` arms in `ner-gpu/src/executor.rs`
/// (`render_transition`).
pub const SUPPORTED_TRANSITION_KINDS: &[&str] = &[
    "iris-round",
    "rectangle",
    "star",
    "fade",
    "fi-mosaic-impact",
    "checkerboard",
    "pinwheel",
    "random-blocks",
    "random-wipe",
    "spiral-boxes",
    "wedge-wipe",
    "fi-typewriter-impact",
    "fi-burn-chroma",
    "fi-chaos",
    "fi-star-wipe-impact",
    "fi-shape-flow",
    "fi-panel-wipe",
    "fi-plateau-wipe",
    "fi-stretch-wipe",
    "fi-wave-impact",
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
    "fi-flip-motion",
    "fi-fold-motion",
    "fi-spin-motion",
    "fi-3d-roll",
    "fi-3d-spin",
    "fi-louver",
    "fi-page-peel-impact",
    "fi-glitch-2",
    "fi-blur-to-color",
    "fi-earthquake",
    "fi-flicker",
    "fi-liquid-distortion",
    "fi-vhs-damage",
    "cross-dissolve",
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
    "fi-typewriter-impact",
    "fi-chaos",
    "burn-alpha",
    "dip-to-color",
    "luma-fade",
    "linear-wipe",
    "soft-wipe",
    "star-wipe",
    "panel-wipe",
    "plateau-wipe",
    "stretch-wipe",
    "neon-wipe",
    "barn-doors",
    "rectangle",
    "star",
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid-distortion",
    "tv-power",
    "vhs-damage",
    "vr-light-leaks",
    "vr-light-rays",
    "vr-mobius-zoom",
    "shape-dissolve",
    "shape-flow",
    "text-animator",
    "typewriter",
    "burn-chroma",
    "chroma-leak",
    "light-leak",
    "zoom-blur",
    "directional-blur-transition",
    "flare",
    "flash",
    "glow",
    "lens-blur",
    "light-sweep",
    "phosphor",
    "radial-blur",
    "ray",
    "solarize",
    "stripe",
    "venetian-blinds",
    "checker-wipe",
    "gradient-wipe",
    "split-legacy",
    "flip-over",
    "cube-spin",
    "blur-dissolve",
    "mosaic-transition",
    "cross-dissolve-legacy",
    "additive-dissolve-legacy",
    "film-dissolve-legacy",
    "dip-to-black-legacy",
    "dip-to-white-legacy",
    "clock-wipe-legacy",
    "radial-wipe-legacy",
    "push-legacy",
    "whip-legacy",
    "slide-legacy",
    "cross-zoom-legacy",
    "split",
    "roll",
    "roll-3d",
    "film-roll",
    "stretch",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "frame",
    "louver",
    "mirror-transition",
    "slice",
    "wave",
    "motion-camera",
    "motion-tween",
];

/// The transition used when an unsupported (or corrupted/empty) kind is
/// encountered. Cross-dissolve preserves duration, timing, overlap and
/// animation semantics, unlike a hard cut.
pub const FALLBACK_TRANSITION_KIND: &str = "cross-dissolve";

/// Returns true if the GPU executor has a shader to render this transition kind.
pub fn is_rendered_transition_kind(kind: &str) -> bool {
    let kind = resolve_donor_transition_alias(kind);
    SUPPORTED_TRANSITION_KINDS.contains(&kind) || CPU_ONLY_TRANSITION_KINDS.contains(&kind)
}

/// Strict resolver: maps a transition kind (after donor-alias resolution) to
/// the canonical kind in `SUPPORTED_TRANSITION_KINDS`, or `None` when the kind
/// cannot be rendered at all.
///
/// This is the ONLY resolution the graph builder and the executors should use.
/// [`normalize_transition_kind`] deliberately keeps a forgiving
/// cross-dissolve fallback for a single internal shader-dispatch site, and
/// callers that can act on an unsupported kind must use THIS function instead
/// so an unknown kind is reported rather than quietly rendered as a dissolve.
///
/// A caller receiving `None` must fail loudly (or omit the transition and
/// report it) — it must never substitute `cross-dissolve` on its own.
pub fn resolve_transition_kind(kind: &str) -> Option<&'static str> {
    let kind = resolve_donor_transition_alias(kind);
    // A kind is renderable if EITHER backend can render it: the GPU list
    // (`SUPPORTED_TRANSITION_KINDS`) or the CPU-only donor ports
    // (`CPU_ONLY_TRANSITION_KINDS`). A CPU-only kind really does render -
    // on the CPU - so resolving it to `None` here would make it degrade to
    // cross-dissolve and the donor's kernel would never run.
    //
    // The GPU executor still bails loudly on a kind it has no shader for
    // (the never-fail contract), and the export's backend selection routes
    // a project that uses one to the CPU backend, so the GPU and the CPU
    // never draw DIFFERENT algorithms.
    SUPPORTED_TRANSITION_KINDS
        .iter()
        .chain(CPU_ONLY_TRANSITION_KINDS.iter())
        .copied()
        .find(|&k| k == kind)
}

/// Maps any transition kind (including unknown / corrupted / empty) to a kind
/// the GPU executor can render. Unknown kinds degrade to `cross-dissolve`.
///
/// **This is a last-resort internal shader-dispatch helper, not a policy.**
/// New code must use [`resolve_transition_kind`] and log loudly on `None`.
/// The export job emits a `[TRANSITION-DEGRADE]` warning at submission
/// (`runtime::job`), and the render-graph builder / GPU executor emit
/// `tracing::error!` when they fall back, so the substitution is never silent.
/// The NEVER-FAIL contract holds: an unsupported kind still exports (as
/// cross-dissolve) rather than aborting the job.
pub fn normalize_transition_kind(kind: &str) -> &'static str {
    resolve_transition_kind(kind).unwrap_or(FALLBACK_TRANSITION_KIND)
}

/// Donor (FilmCraft) legacy transition ids, pixel-identical to their base
/// arms (`filmcraft-main/crates/render/src/transitions/legacy.rs` strips
/// `_legacy` and dispatches on the base id). Resolves to the host canonical
/// kind so legacy ids validate and render as their verified base instead of
/// degrading to cross-dissolve. `split_legacy` is excluded on purpose (donor
/// `split` differs from host center-split; adopted as its own kind).
pub fn resolve_donor_transition_alias(kind: &str) -> &str {
    match kind {
        // `morph_cut` IS the donor's plain cross dissolve (donor
        // `transitions/mod.rs:21` says so outright), so it resolves to the
        // cross dissolve.
        "morph_cut" => "cross-dissolve",
        // The donor's `_legacy` ids are their OWN kernels, not aliases of the
        // modern ones. The donor's `legacy.rs` strips the suffix and
        // dispatches on the base id, but those arms render DIFFERENTLY from
        // the modern ones - the donor's own test asserts it (the legacy push,
        // clock wipe, cross zoom and whip all differ from their modern
        // counterparts by more than 1e-4). So each one is adopted as its
        // own kind.
        "cross_dissolve_legacy" => "cross-dissolve-legacy",
        "additive_dissolve_legacy" => "additive-dissolve-legacy",
        "film_dissolve_legacy" => "film-dissolve-legacy",
        "dip_to_black_legacy" => "dip-to-black-legacy",
        "dip_to_white_legacy" => "dip-to-white-legacy",
        "clock_wipe_legacy" => "clock-wipe-legacy",
        "radial_wipe_legacy" => "radial-wipe-legacy",
        "push_legacy" => "push-legacy",
        "whip_legacy" => "whip-legacy",
        "slide_legacy" => "slide-legacy",
        "cross_zoom_legacy" => "cross-zoom-legacy",
        "split_legacy" => "split-legacy",
        other => other,
    }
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
    let kind = resolve_donor_transition_alias(kind);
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
    "burn-alpha",
    "dip-to-color",
    "luma-fade",
    "linear-wipe",
    "soft-wipe",
    "star-wipe",
    "panel-wipe",
    "plateau-wipe",
    "stretch-wipe",
    "neon-wipe",
    "barn-doors",
    "vr-iris-wipe",
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid-distortion",
    "tv-power",
    "vhs-damage",
    "vr-chroma-leaks",
    "vr-light-leaks",
    "vr-gradient-wipe",
    "vr-light-rays",
    "vr-mobius-zoom",
    "vr-random-blocks",
    "vr-spherical-blur",
    "shape-dissolve",
    "shape-flow",
    "text-animator",
    "typewriter",
    "burn-chroma",
    "chroma-leak",
    "light-leak",
    "zoom-blur",
    "directional-blur-transition",
    "flare",
    "flash",
    "glow",
    "lens-blur",
    "light-sweep",
    "phosphor",
    "radial-blur",
    "ray",
    "solarize",
    "stripe",
    "venetian-blinds",
    "checker-wipe",
    "gradient-wipe",
    "split-legacy",
    "flip-over",
    "cube-spin",
    "blur-dissolve",
    "mosaic-transition",
    "cross-dissolve-legacy",
    "additive-dissolve-legacy",
    "film-dissolve-legacy",
    "dip-to-black-legacy",
    "dip-to-white-legacy",
    "clock-wipe-legacy",
    "radial-wipe-legacy",
    "push-legacy",
    "whip-legacy",
    "slide-legacy",
    "cross-zoom-legacy",
    "split",
    "roll",
    "roll-3d",
    "film-roll",
    "stretch",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "frame",
    "louver",
    "mirror-transition",
    "slice",
    "wave",
    "motion-camera",
    "motion-tween",
];

/// Transition kinds that have a native CPU kernel but NO WGSL shader.
///
/// WHY THIS TIER EXISTS
/// -------------------
/// A donor transition can be ported faithfully to the CPU long before it has
/// a GPU counterpart. Such a kind is a FIRST-CLASS citizen, not a gap: the
/// export detects it, runs the project on the CPU backend, and produces the
/// donor's result.
///
/// The list is the machine-checkable statement of "this kind is CPU-only".
/// It must be a SUBSET of [`CPU_IMPLEMENTED_TRANSITION_KINDS`] and
/// DISJOINT from `SUPPORTED_TRANSITION_KINDS` (which is the GPU-renderable
/// list). The CI gate `cpu_implemented_kinds_exist_in_gpu_lists` enforces
/// both invariants, so a kind cannot silently claim GPU support it does not
/// have, and cannot be CPU-only without saying so.
pub const CPU_ONLY_TRANSITION_KINDS: &[&str] = &[
    "burn-alpha",
    "dip-to-color",
    "luma-fade",
    "linear-wipe",
    "soft-wipe",
    "star-wipe",
    "panel-wipe",
    "plateau-wipe",
    "stretch-wipe",
    "neon-wipe",
    "barn-doors",
    "circle",
    "iris-box",
    "iris-diamond",
    "iris-cross",
    "inset",
    "radial-wipe",
    "clockWipe",
    "vr-iris-wipe",
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid-distortion",
    "tv-power",
    "vhs-damage",
    "vr-chroma-leaks",
    "vr-light-leaks",
    "vr-gradient-wipe",
    "vr-light-rays",
    "vr-mobius-zoom",
    "vr-random-blocks",
    "vr-spherical-blur",
    "shape-dissolve",
    "shape-flow",
    "text-animator",
    "typewriter",
    "burn-chroma",
    "chroma-leak",
    "light-leak",
    "cross-zoom",
    "zoom-blur",
    "directional-blur-transition",
    "flare",
    "flash",
    "glow",
    "lens-blur",
    "light-sweep",
    "phosphor",
    "radial-blur",
    "ray",
    "solarize",
    "stripe",
    "film-dissolve",
    "additive-dissolve",
    "dip-to-black",
    "dip-to-white",
    "wipe",
    "venetian-blinds",
    "checker-wipe",
    "gradient-wipe",
    "center-split",
    "split-legacy",
    "band-slide",
    "flip-over",
    "cube-spin",
    "page-turn",
    "blur-dissolve",
    "mosaic-transition",
    "non-additive-dissolve",
    "cross-dissolve-legacy",
    "additive-dissolve-legacy",
    "film-dissolve-legacy",
    "dip-to-black-legacy",
    "dip-to-white-legacy",
    "clock-wipe-legacy",
    "radial-wipe-legacy",
    "push-legacy",
    "whip-legacy",
    "slide-legacy",
    "cross-zoom-legacy",
    "push",
    "slide",
    "split",
    "whip",
    "roll",
    "roll-3d",
    "film-roll",
    "stretch",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "frame",
    "louver",
    "mirror-transition",
    "page-peel",
    "slice",
    "wave",
    "motion-camera",
    "motion-tween",
];

/// Returns true if the CPU renderer has a dedicated per-pixel implementation
/// for this transition kind (i.e. it does NOT degrade to cross-dissolve).
pub fn is_cpu_implemented_transition_kind(kind: &str) -> bool {
    CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&kind)
}

/// Returns true if the kind is CPU-only: it has a CPU kernel and no GPU
/// shader, so an export that uses it must run on the CPU backend.
pub fn is_cpu_only_transition_kind(kind: &str) -> bool {
    CPU_ONLY_TRANSITION_KINDS.contains(&kind)
}

pub use crate::transition_catalog::{capability_report, family_of, TransitionCapabilityReport};

#[cfg(test)]
mod provider_key_tests {
    use super::*;

    /// The provider key is the IDENTITY of a clip's decoder cursor, and
    /// every site that names one derives it here. A src that differs only by
    /// surrounding whitespace must therefore produce the SAME key — otherwise
    /// the provider map holds a key the renderer never asks for, the lookup
    /// falls back to the bare-`src` alias, and the clip is served the
    /// source's PRIMARY cursor: the shared cursor the per-clip key exists to
    /// avoid.
    #[test]
    fn a_padded_src_names_the_same_cursor_as_a_trimmed_one() {
        assert_eq!(
            provider_key_for("  clip.mp4  ", "c1"),
            provider_key_for("clip.mp4", "c1"),
            "a stray space must not move a clip onto another cursor"
        );
    }

    /// The key must still separate different clips and different sources.
    #[test]
    fn the_key_separates_clips_and_sources() {
        assert_ne!(
            provider_key_for("a.mp4", "c1"),
            provider_key_for("a.mp4", "c2")
        );
        assert_ne!(
            provider_key_for("a.mp4", "c1"),
            provider_key_for("b.mp4", "c1")
        );
    }

    /// The derived key can never collide with the bare-`src` alias it falls
    /// back to: the separator cannot occur in a path, so a key always
    /// contains it and a bare src never does.
    #[test]
    fn the_key_never_collides_with_the_bare_src_alias() {
        let key = provider_key_for("clip.mp4", "c1");
        assert!(
            key.contains('\u{1}'),
            "the key must carry the separator that no path can contain"
        );
        assert_eq!(key, "clip.mp4\u{1}c1");
        assert_ne!(key, "clip.mp4", "a key is never a bare src");
    }
}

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

    #[test]
    fn the_donors_legacy_ids_are_their_own_kinds() {
        // The donor's `_legacy` ids are NOT aliases of the modern ones. The
        // donor's `legacy.rs` strips the suffix and dispatches on the base id,
        // but those arms render DIFFERENTLY from the modern ones - the
        // donor's own test asserts it (the legacy push, clock wipe, cross
        // zoom and whip all differ from their modern counterparts by more
        // than 1e-4).
        //
        // So each `_legacy` id is adopted as its own Octavius kind, and the
        // donor's legacy kernel renders it.
        for (legacy, own) in [
            ("cross_dissolve_legacy", "cross-dissolve-legacy"),
            ("additive_dissolve_legacy", "additive-dissolve-legacy"),
            ("film_dissolve_legacy", "film-dissolve-legacy"),
            ("dip_to_black_legacy", "dip-to-black-legacy"),
            ("dip_to_white_legacy", "dip-to-white-legacy"),
            ("clock_wipe_legacy", "clock-wipe-legacy"),
            ("radial_wipe_legacy", "radial-wipe-legacy"),
            ("push_legacy", "push-legacy"),
            ("whip_legacy", "whip-legacy"),
            ("slide_legacy", "slide-legacy"),
            ("cross_zoom_legacy", "cross-zoom-legacy"),
            ("split_legacy", "split-legacy"),
        ] {
            assert_eq!(resolve_donor_transition_alias(legacy), own);
            assert_eq!(normalize_transition_kind(legacy), own);
            assert!(
                is_rendered_transition_kind(legacy),
                "{legacy} must render as {own}"
            );
            assert!(
                CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&own),
                "{own} must have a CPU kernel"
            );
        }

        // `morph_cut` IS the donor's plain cross dissolve (donor
        // transitions/mod.rs:21), so it resolves to the cross dissolve.
        assert_eq!(resolve_donor_transition_alias("morph_cut"), "cross-dissolve");
        assert_eq!(normalize_transition_kind("morph_cut"), "cross-dissolve");
    }
}
