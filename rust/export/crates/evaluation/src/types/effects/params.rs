use serde::Serialize;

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
    /// Lumetri Input LUT: stable index into `ner_color::builtin::INPUT_LUT_OPTIONS`.
    /// 0 is identity. Unsupported legacy values keep a nonzero slot whose
    /// colour space is `None`, which also resolves to identity. Numeric so
    /// this struct stays `Copy`; the owning wire→space mapping lives in
    /// ner-color.
    pub lumetri_input_lut: f32,
    /// ASC-CDL: slopeRGB, offsetRGB, powerRGB, saturation.
    pub asc_cdl: [f32; 10],
    /// DEPRECATED / unpopulated. Mute lives on the protocol effect's
    /// `params["__muted"]` + `enabled` pair and is enforced exclusively via
    /// `Effect::is_enabled()` before evaluation. This field is never set by
    /// `from_browser`; do not read it. Retained in layout for compatibility.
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
    /// Creative Look: internal shader selector derived from the semantic
    /// `creative.look` id (`ner_color::look::code`); 0 = identity. Never a
    /// persisted identity or UI value.
    pub lumetri_creative_look: u8,
    /// Creative Look: static 0..100 (0 = no contribution, 100 = full look).
    pub lumetri_creative_look_intensity: f32,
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
