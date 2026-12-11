//! Full GPU coverage for the effects that had no dedicated WGSL arm.
//!
//! The legacy generator in `shader.rs` owns the 52 original kinds. This module
//! owns the remaining 54 family shaders. Temporal, text-burn-in and (F-08-Alias)
//! plain alias kinds stay CPU-only (see
//! `ner_protocol::effect_backends::GPU_UNSUPPORTED_EFFECT_KINDS`).

use ner_evaluation::types::EffectParams;

/// Plain alias kinds formerly routed to the generic CSS-FX shader.
///
/// F-08-Alias: emptied. The generic shader packs only `fx_*` fields, which
/// `from_browser` never fills for plain kinds (it fills donor fields), so
/// GPU rendered all 16 as identity while CPU donor kernels rendered them
/// fully. They are now pinned CPU-only in
/// `ner_protocol::effect_backends::GPU_UNSUPPORTED_EFFECTS` and routed to
/// the CPU compositor per frame. Re-add a kind here only with a real WGSL
/// donor port behind it.
pub(crate) const ALIAS_KINDS: &[&str] = &[];

/// The 54 kinds with a shader body in this module.
pub(crate) const FAMILY_KINDS: &[&str] = &[
    // colour / grade
    "black-white", "color-pass", "gamma-correction", "channel-mix", "color-replace",
    "cineon-converter", "noise", "gradient", "four-color-gradient", "leave-color",
    "change-to-color",
    // keying / matte
    "ultra-key", "color-key", "luma-key", "alpha-adjust", "logo-cutout",
    // geometry / UV remap
    "horizontal-flip", "vertical-flip", "transform", "rotate-3d", "basic-3d", "crop",
    "corner-pin", "auto-align", "spacer",
    // blur
    "channel-blur", "compound-blur",
    // spatial / generative
    "grid", "circle", "checkerboard", "cell-pattern", "clone", "replicate", "ramp",
    "edge-feather", "paint-bucket", "bevel-alpha", "median", "ellipse",
    // stylize / impact
    "lightning", "linear-wipe", "brush-strokes", "color-emboss", "roughen-edges",
    "find-edges", "strobe", "lens-flare", "drop-shadow", "block-dissolve",
    // motion
    "grow", "shrink", "move", "spin", "wiggle",
];

/// Every kind this module can generate a shader for (aliases included).
pub const EXTRA_SHADER_KINDS: &[&str] = {
    // Const concatenation is not available; ALIAS_KINDS ++ FAMILY_KINDS is
    // assembled at runtime by `supports_shader_kind`.
    FAMILY_KINDS
};

/// True when this module (or the aliased generic shader) handles the kind.
pub fn supports_shader_kind(kind: &str) -> bool {
    ALIAS_KINDS.contains(&kind) || FAMILY_KINDS.contains(&kind)
}

fn family(kind: &str) -> Option<&'static str> {
    match kind {
        "black-white" | "color-pass" | "gamma-correction" | "channel-mix"
        | "color-replace" | "cineon-converter" | "noise" | "gradient"
        | "four-color-gradient" | "leave-color" | "change-to-color" => Some(COLOR_BODY),
        "ultra-key" | "color-key" | "luma-key" | "alpha-adjust" | "logo-cutout" => {
            Some(KEY_BODY)
        }
        "horizontal-flip" | "vertical-flip" | "transform" | "rotate-3d" | "basic-3d"
        | "crop" | "corner-pin" | "auto-align" | "spacer" => Some(GEOMETRY_BODY),
        "channel-blur" | "compound-blur" => Some(BLUR_BODY),
        "grid" | "circle" | "checkerboard" | "cell-pattern" | "clone" | "replicate"
        | "ramp" | "edge-feather" | "paint-bucket" | "bevel-alpha" | "median"
        | "ellipse" => Some(SPATIAL_BODY),
        "lightning" | "linear-wipe" | "brush-strokes" | "color-emboss"
        | "roughen-edges" | "find-edges" | "strobe" | "lens-flare" | "drop-shadow"
        | "block-dissolve" => Some(STYLIZE_BODY),
        "grow" | "shrink" | "move" | "spin" | "wiggle" => Some(MOTION_BODY),
        _ => None,
    }
}

/// WGSL body for a kind not handled by the legacy generator.
pub(crate) fn extra_shader_body(kind: &str) -> Option<&'static str> {
    family(kind)
}

/// Pack the uniform slots used by the family shaders.
///
/// Slots shared by all kinds: p0 opacity, p1 scale, p2 x-flip, p3/p4 offset,
/// p5 angle, p6 radius, p7 brightness, p8 saturation, p9 hue, p10 primary size,
/// p11 primary amount, p12/p13 centre, p14..p16 colour, p17 feather, p18 seed,
/// p19 mode. Kinds leave unrelated slots at zero so no branch fires by accident.
pub(crate) fn pack_extra_params(kind: &str, p: &EffectParams, out: &mut [f32]) -> bool {
    if !family(kind).is_some() {
        return false;
    }
    for v in out.iter_mut() {
        *v = 0.0;
    }
    out[0] = p.fx_opacity.max(0.0);
    out[1] = 1.0;
    out[7] = 1.0;
    out[8] = 1.0;
    let c3 = |out: &mut [f32], c: [f32; 3]| {
        out[14] = c[0] / 255.0;
        out[15] = c[1] / 255.0;
        out[16] = c[2] / 255.0;
    };
    match kind {
        "black-white" => out[2] = 1.0,
        "gamma-correction" => out[10] = p.gamma_value,
        "channel-mix" => out[9] = p.hue_rotate_deg,
        "color-pass" => {
            out[7] = p.brightness;
            out[8] = p.saturation;
        }
        "noise" => {
            out[10] = p.noise_grain_size;
            out[11] = p.noise_amount;
            out[18] = p.noise_t as f32;
        }
        "gradient" | "four-color-gradient" => {
            c3(out, p.grad_start_color);
            out[7] = p.grad_end_color[0] / 255.0;
            out[8] = p.grad_end_color[1] / 255.0;
            out[9] = p.grad_end_color[2] / 255.0;
            out[10] = p.grad_midpoint;
        }
        "color-replace" | "change-to-color" => {
            c3(out, p.replace_color);
            out[11] = p.replace_similarity;
        }
        "leave-color" => {
            c3(out, p.leave_color);
            out[11] = p.leave_tolerance_pct;
        }
        "cineon-converter" => out[10] = p.cineon_gamma as f32,
        "ultra-key" => {
            c3(out, p.ultra_key_color);
            out[11] = p.ultra_tolerance;
        }
        "color-key" => {
            c3(out, p.color_key_color);
            out[11] = p.color_tolerance;
        }
        "luma-key" => out[11] = p.luma_cutoff,
        "alpha-adjust" => {
            out[0] = p.alpha_opacity;
            out[2] = if p.alpha_invert { 1.0 } else { 0.0 };
        }
        "logo-cutout" => {
            c3(out, p.logo_color);
            out[11] = p.logo_threshold;
        }
        "horizontal-flip" => out[2] = 1.0,
        "vertical-flip" => out[19] = 1.0,
        "transform" => {
            out[3] = p.transform_pos_x_pct / 100.0;
            out[4] = p.transform_pos_y_pct / 100.0;
            out[5] = p.transform_rotation_deg;
            out[1] = p.transform_scale_w_pct / 100.0;
        }
        "rotate-3d" => out[5] = p.rot3d_az_deg,
        "basic-3d" => out[5] = p.basic_tilt_deg,
        "crop" => {
            out[10] = p.crop_left_pct;
            out[11] = p.crop_right_pct;
            out[12] = p.crop_top_pct;
            out[13] = p.crop_bottom_pct;
        }
        "corner-pin" => out[10] = p.rp_radius,
        "auto-align" => out[1] = p.simple_align,
        "spacer" => {}
        "channel-blur" => out[6] = p.blur_radius,
        "compound-blur" => out[6] = p.compound_max,
        "grid" => {
            out[10] = p.grid_size_px;
            out[11] = p.grid_opacity_pct;
            c3(out, p.grid_color);
        }
        "circle" => {
            out[10] = p.circle_radius_px;
            out[12] = p.circle_cx_pct;
            out[13] = p.circle_cy_pct;
            c3(out, p.circle_color);
        }
        "checkerboard" => {
            out[10] = p.checker_width_px;
            out[11] = p.checker_height_px;
            c3(out, p.checker_color);
        }
        "cell-pattern" => {
            out[10] = p.cell_size_px;
            out[18] = p.cell_seed;
        }
        "clone" => {
            out[10] = p.clone_columns as f32;
            out[11] = p.clone_rows as f32;
        }
        "replicate" => out[10] = p.replicate_count,
        "ramp" => {
            out[10] = p.ramp_blend_pct;
            out[12] = p.ramp_start_x_pct;
            out[13] = p.ramp_start_y_pct;
        }
        "edge-feather" => out[17] = p.edge_feather_amount,
        "paint-bucket" => {
            c3(out, p.paint_color);
            out[11] = p.paint_opacity_pct;
        }
        "bevel-alpha" => out[17] = p.bevel_intensity_pct,
        "alpha-glow" => out[6] = p.aglow_radius,
        "median" => out[10] = p.median_radius,
        "ellipse" => {
            out[10] = p.ellipse_width_px;
            out[11] = p.ellipse_height_px;
            out[12] = p.ellipse_cx_pct;
            out[13] = p.ellipse_cy_pct;
        }
        "lightning" => {
            out[10] = p.lightning_width_px;
            out[18] = p.lightning_seed;
        }
        "linear-wipe" => {
            out[11] = p.linear_wipe_completion_pct;
            out[5] = p.linear_wipe_angle_deg;
        }
        "brush-strokes" => {
            out[10] = p.brush_size;
            out[11] = p.brush_density;
        }
        "color-emboss" => out[17] = p.emboss_relief,
        "roughen-edges" => {
            out[10] = p.rough_scale_pct;
            out[18] = p.rough_seed;
        }
        "mosaic" => out[10] = p.fx_mosaic_block,
        "find-edges" => out[11] = p.edge_intensity,
        "strobe" => out[11] = if p.strobe_on { 1.0 } else { 0.0 },
        "lens-flare" => {
            out[10] = p.flare_size_pct;
            out[12] = p.flare_cx_pct;
            out[13] = p.flare_cy_pct;
        }
        "drop-shadow" => {
            out[10] = p.drop_distance_px;
            out[11] = p.drop_opacity;
            out[5] = p.drop_direction_deg;
        }
        "block-dissolve" => {
            out[10] = p.block_w_px;
            out[11] = p.block_h_px;
            out[12] = p.block_completion_pct;
        }
        "grow" => out[1] = p.grow_scale_pct / 100.0,
        "shrink" => out[1] = 2.0 - p.shrink_scale_pct / 100.0,
        "move" => {
            // CPU kernel: place_matrix uses PIXEL offsets from + (to-from)*progress.
            out[3] = p.move_from_x;
            out[4] = p.move_from_y;
            out[12] = p.move_to_x;
            out[13] = p.move_to_y;
            out[19] = p.move_progress;
        }
        "spin" => {
            out[5] = p.spin_angle_deg;
            out[12] = p.spin_cx_pct;
            out[13] = p.spin_cy_pct;
        }
        "wiggle" => {
            out[10] = p.wiggle_amount_px;
            out[18] = p.wiggle_seed;
            out[19] = p.wiggle_t as f32;
        }
        _ => return false,
    }
    true
}

use super::coverage_shaders::{BLUR_BODY, COLOR_BODY, GEOMETRY_BODY, KEY_BODY, MOTION_BODY, SPATIAL_BODY, STYLIZE_BODY};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_extra_kind_has_a_body_and_a_packer() {
        let p = EffectParams::default();
        for &kind in FAMILY_KINDS {
            let mut out = vec![0.0f32; 248];
            assert!(extra_shader_body(kind).is_some(), "{kind} missing shader body");
            assert!(pack_extra_params(kind, &p, &mut out), "{kind} missing param arm");
        }
        for &kind in ALIAS_KINDS {
            assert!(supports_shader_kind(kind), "{kind} alias missing");
        }
    }

    #[test]
    fn unknown_kind_is_not_claimed() {
        assert!(!supports_shader_kind("no-such-effect"));
        let mut out = vec![0.0f32; 248];
        assert!(!pack_extra_params("no-such-effect", &EffectParams::default(), &mut out));
    }
}
