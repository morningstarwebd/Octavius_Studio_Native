//! Live-preview raster scaling: project space → raster space.
//!
//! WHY THIS EXISTS
//! ---------------
//! The CPU preview renderer (`ner-renderer::TimelineRenderer`) rasterizes
//! whatever geometry it is given into a canvas of its own size. The evaluator,
//! on the other hand, always emits geometry in PROJECT pixels (positions come
//! from `ProjectState` canvas dims, never from the render target). Rendering a
//! 1920×1080 project for a 640×360 preview therefore rasterizes ~9× more
//! pixels than the monitor displays, then throws them away in a downsample.
//!
//! A half-resolution live raster fixes that, but ONLY if every canvas-space
//! coordinate shrinks with the canvas. Passing a smaller canvas to the
//! renderer while leaving the geometry in project space would paint every
//! layer at 2× size in the wrong position. This module is the single,
//! auditable place where that mapping lives.
//!
//! WHAT SCALES (canvas space)
//! --------------------------
//! - clip placement: `transform.x/y` and the layout box `width/height`
//!   (factors, rotation and anchors are unitless and stay);
//! - ALL typography draw geometry: font sizes, advances, spacing, padding,
//!   radii, box model, stroke/glow/shadow/outline widths and offsets, word
//!   geometry, layout results, group boxes, per-word overrides, the dynamic
//!   translate state and the canonical diagnostic mirror;
//! - merged-clip entry placement (`entry.transform.x/y`);
//! - the canvas itself (done by the caller via [`raster_size`]-style dims, not
//!   here — this module only rewrites geometry).
//!
//! WHAT DOES NOT SCALE (and why)
//! ------------------------------
//! - media source dims (`MediaRef.width/height`): the decoded texture is
//!   untouched; the composite resamples it into the smaller canvas, which
//!   carries source-space detail along for free;
//! - effect kernel radii (`EffectParams.blur_radius`, …): they run on the
//!   source-space working buffer, so they are already correct;
//! - masks, crops: normalized 0..1, resolution-independent by construction;
//! - transition params/progress: unitless controls (directions, fractions,
//!   counts) consumed relative to the canvas;
//! - colors, opacities, angles, factors, counts, hashes, ids, timings.
//!
//! The export path never calls this (it renders at scale 1.0), so preview
//! quality decisions cannot leak into exports.

use crate::canonical::{
    CanonicalAnimOutput, CanonicalBorder, CanonicalGlow, CanonicalShadow, CanonicalStroke,
    CanonicalTransform2D, CanonicalWord,
};
use crate::types::{
    Border, Bounds4, BoxShadow, EvaluatedClip, EvaluatedFrame, EvaluatedTransform,
    EvaluatedTypography, Glow, LayoutResult, LineMetric, MergedClipEntry, Point2D, Stroke, WordBox,
    WordLayout,
};
use crate::types::{TypographyDynamicState, WordRenderState};

/// The raster factor an already-scaled clip carries.
///
/// `apply_raster_scale` multiplies the layout box (`transform.width/height`,
/// stamped from the same `details.width/height` that `media.width/height`
/// carry unscaled) while source dims and unitless factors stay put. The ratio
/// is therefore exactly the raster scale, recovered per clip with no
/// render-target plumbing:
///
/// ```text
/// Full: transform.width == media.width    -> 1.0 (historical math, exact)
/// Half: transform.width == media.width/2  -> 0.5
/// ```
///
/// Renderers must use this for DESTINATION geometry only; source sampling
/// stays full-resolution. Falls back to `1.0` when the layout box is absent
/// (legacy frames, merged interiors without media), so export and unscaled
/// paths are bit-identical to before.
pub fn media_raster_factor(clip: &EvaluatedClip) -> f64 {
    let media = match clip.media.as_ref() {
        Some(media) => media,
        None => return 1.0,
    };
    let transform = &clip.transform;
    [
        (transform.width, media.width),
        (transform.height, media.height),
    ]
    .into_iter()
    .filter(|(scaled, unscaled)| *unscaled > 0.0 && *scaled > 0.0)
    .map(|(scaled, unscaled)| scaled / unscaled)
    .find(|factor| factor.is_finite() && *factor > 0.0)
    .unwrap_or(1.0)
}

/// Scale every canvas-space coordinate in `frame` by `s` (e.g. `0.5` = Half).
///
/// The frame must have been evaluated at full project resolution; after this
/// call its geometry addresses a canvas of
/// `round(project * s)` — the size the caller passes to
/// `TimelineRenderer::new`. Idempotent only in the trivial sense: callers pass
/// exactly one scale per render. Scales ≤ 0, NaN, infinite, or 1.0 are
/// no-ops, so a misconfigured quality can never produce an empty canvas.
pub fn apply_raster_scale(frame: &mut EvaluatedFrame, s: f64) {
    if !is_applicable(s) {
        return;
    }
    frame.clips.iter_mut().for_each(|clip| scale_clip(clip, s));
}

fn is_applicable(s: f64) -> bool {
    s.is_finite() && s > 0.0 && (s - 1.0).abs() > f64::EPSILON
}

fn scale_clip(clip: &mut EvaluatedClip, s: f64) {
    scale_transform(&mut clip.transform, s);
    if let Some(typography) = clip.typography.as_mut() {
        scale_typography(typography, s);
    }
    if let Some(entries) = clip.merged_clip_data.as_mut() {
        entries
            .iter_mut()
            .for_each(|entry| scale_merged_entry(entry, s));
    }
}

fn scale_transform(t: &mut EvaluatedTransform, s: f64) {
    t.x *= s;
    t.y *= s;
    t.width *= s;
    t.height *= s;
}

fn scale_merged_entry(entry: &mut MergedClipEntry, s: f64) {
    // Placement only. `entry.details` re-enters the pipeline as source-space
    // media/effect JSON at render time (see `render_merged_clip`), so it must
    // NOT be touched here.
    entry.transform.x *= s;
    entry.transform.y *= s;
}

fn scale_box_shadow(shadow: &mut BoxShadow, s: f64) {
    shadow.x *= s;
    shadow.y *= s;
    shadow.blur *= s;
}

fn scale_stroke(stroke: &mut Stroke, s: f64) {
    stroke.width *= s;
}

fn scale_glow(glow: &mut Glow, s: f64) {
    // `amount` is a factor; only the pixel radius scales.
    glow.radius *= s;
}

fn scale_border(border: &mut Border, s: f64) {
    border.width *= s;
}

fn scale_word_box(word_box: &mut WordBox, s: f64) {
    word_box.padding_x *= s;
    word_box.padding_y *= s;
    word_box.radius_tl *= s;
    word_box.radius_tr *= s;
    word_box.radius_bl *= s;
    word_box.radius_br *= s;
    word_box.blur *= s;
    if let Some(border) = word_box.border.as_mut() {
        scale_border(border, s);
    }
    if let Some(shadow) = word_box.shadow.as_mut() {
        scale_box_shadow(shadow, s);
    }
}

fn scale_bounds(bounds: &mut Bounds4, s: f64) {
    bounds.x0 *= s;
    bounds.y0 *= s;
    bounds.x1 *= s;
    bounds.y1 *= s;
}

fn scale_point(point: &mut Point2D, s: f64) {
    point.x *= s;
    point.y *= s;
}

fn scale_line_metric(metric: &mut LineMetric, s: f64) {
    metric.height *= s;
    metric.width *= s;
    metric.start_x *= s;
    metric.start_y *= s;
}

fn scale_layout(layout: &mut LayoutResult, s: f64) {
    layout.box_width *= s;
    layout.box_height *= s;
    layout.baseline *= s;
    scale_bounds(&mut layout.content_bounds, s);
    scale_point(&mut layout.pivot, s);
    layout
        .line_metrics
        .iter_mut()
        .for_each(|metric| scale_line_metric(metric, s));
}

fn scale_word_render_state(state: &mut WordRenderState, s: f64) {
    state.translate_x *= s;
    state.translate_y *= s;
}

fn scale_dynamic_state(dynamic: &mut TypographyDynamicState, s: f64) {
    dynamic.container_translate_x *= s;
    dynamic.container_translate_y *= s;
    dynamic
        .words
        .iter_mut()
        .for_each(|word| scale_word_render_state(word, s));
}

fn scale_word(word: &mut WordLayout, s: f64) {
    word.x *= s;
    word.y *= s;
    word.width *= s;
    word.height *= s;
    word.font_size *= s;
    if let Some(size) = word.font_size_override.as_mut() {
        *size *= s;
    }
    word.anim_offset_x *= s;
    word.anim_offset_y *= s;
    word.anim_blur *= s;
    word.offset_x *= s;
    word.offset_y *= s;
    word.blur *= s;
    if let Some(word_box) = word.word_box.as_mut() {
        scale_word_box(word_box, s);
    }
    if let Some(shadow) = word.word_shadow.as_mut() {
        scale_box_shadow(shadow, s);
    }
    if let Some(glow) = word.word_glow.as_mut() {
        scale_glow(glow, s);
    }
    if let Some(stroke) = word.word_stroke.as_mut() {
        scale_stroke(stroke, s);
    }
    if let Some(outline) = word.outline.as_mut() {
        scale_stroke(outline, s);
    }
}

fn scale_canonical_stroke(stroke: &mut CanonicalStroke, s: f64) {
    stroke.width *= s;
}

fn scale_canonical_shadow(shadow: &mut CanonicalShadow, s: f64) {
    shadow.x *= s;
    shadow.y *= s;
    shadow.blur *= s;
}

fn scale_canonical_glow(glow: &mut CanonicalGlow, s: f64) {
    glow.radius *= s;
}

fn scale_canonical_border(border: &mut CanonicalBorder, s: f64) {
    border.width *= s;
}

fn scale_canonical_transform(transform: &mut CanonicalTransform2D, s: f64) {
    transform.x *= s;
    transform.y *= s;
}

fn scale_canonical_anim_output(output: &mut CanonicalAnimOutput, s: f64) {
    output.offset_x *= s;
    output.offset_y *= s;
    output.blur *= s;
}

fn scale_canonical_word(word: &mut CanonicalWord, s: f64) {
    word.x *= s;
    word.y *= s;
    word.width *= s;
    word.height *= s;
    word.font_size *= s;
    word.letter_spacing *= s;
    word.line_height *= s;
    word.word_spacing *= s;
    word.border_radius *= s;
    word.padding *= s;
    word.offset_x *= s;
    word.offset_y *= s;
    word.blur *= s;
    if let Some(stroke) = word.stroke.as_mut() {
        scale_canonical_stroke(stroke, s);
    }
    if let Some(shadow) = word.shadow.as_mut() {
        scale_canonical_shadow(shadow, s);
    }
    if let Some(glow) = word.glow.as_mut() {
        scale_canonical_glow(glow, s);
    }
    if let Some(border) = word.border.as_mut() {
        scale_canonical_border(border, s);
    }
    scale_canonical_transform(&mut word.clip_transform, s);
    scale_canonical_anim_output(&mut word.anim_output, s);
}

fn scale_typography(typography: &mut EvaluatedTypography, s: f64) {
    typography.font_size *= s;
    typography.letter_spacing *= s;
    typography.line_height *= s;
    typography.word_spacing *= s;
    typography.max_width *= s;
    typography.border_radius *= s;
    typography.padding *= s;
    if let Some(shadow) = typography.box_shadow.as_mut() {
        scale_box_shadow(shadow, s);
    }
    typography
        .stroke_layers
        .iter_mut()
        .for_each(|stroke| scale_stroke(stroke, s));
    if let Some(stroke) = typography.stroke.as_mut() {
        scale_stroke(stroke, s);
    }
    typography
        .glow_layers
        .iter_mut()
        .for_each(|glow| scale_glow(glow, s));
    if let Some(glow) = typography.glow.as_mut() {
        scale_glow(glow, s);
    }
    typography
        .shadow_layers
        .iter_mut()
        .for_each(|shadow| scale_box_shadow(shadow, s));
    typography
        .glyph_shadow_layers
        .iter_mut()
        .for_each(|shadow| scale_box_shadow(shadow, s));
    typography
        .outline_layers
        .iter_mut()
        .for_each(|stroke| scale_stroke(stroke, s));
    typography
        .words
        .iter_mut()
        .for_each(|word| scale_word(word, s));
    scale_layout(&mut typography.layout, s);
    if let Some(group_box) = typography.caption_group_box.as_mut() {
        scale_word_box(group_box, s);
    }
    if let Some(words) = typography.canonical_words.as_mut() {
        words
            .iter_mut()
            .for_each(|word| scale_canonical_word(word, s));
    }
    if let Some(dynamic) = typography.dynamic.as_mut() {
        scale_dynamic_state(dynamic, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ClipType, EvaluatedCompositing, MediaRef};
    use std::collections::HashMap;

    fn test_clip() -> EvaluatedClip {
        EvaluatedClip {
            clip_id: "clip-1".to_string(),
            clip_type: ClipType::Video,
            visible: true,
            z_index: 3,
            transform: EvaluatedTransform {
                x: 100.0,
                y: 50.0,
                scale_x: 2.0,
                scale_y: 0.5,
                rotate: 30.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 640.0,
                height: 360.0,
                flip_x: false,
                flip_y: true,
            },
            compositing: EvaluatedCompositing {
                opacity: 0.8,
                blend_mode: crate::types::BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: Vec::new(),
            crop: None,
            typography: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            shape: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: Vec::new(),
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
            recordly: None,
        }
    }

    fn test_frame() -> EvaluatedFrame {
        EvaluatedFrame {
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![test_clip()],
            global_grading: crate::grading::GlobalGradingParams::default(),
            background_color: None,
        }
    }

    #[test]
    fn degenerate_scales_leave_the_frame_untouched() {
        for scale in [0.0, -0.5, f64::NAN, f64::INFINITY, 1.0] {
            let mut frame = test_frame();
            apply_raster_scale(&mut frame, scale);
            let transform = &frame.clips[0].transform;
            assert_eq!(transform.x, 100.0, "scale {scale}");
            assert_eq!(transform.y, 50.0, "scale {scale}");
            assert_eq!(transform.width, 640.0, "scale {scale}");
        }
    }

    #[test]
    fn half_scale_halves_placement_and_keeps_factors() {
        let mut frame = test_frame();
        apply_raster_scale(&mut frame, 0.5);
        let clip = &frame.clips[0];
        assert_eq!(clip.transform.x, 50.0);
        assert_eq!(clip.transform.y, 25.0);
        assert_eq!(clip.transform.width, 320.0);
        assert_eq!(clip.transform.height, 180.0);
        assert_eq!(clip.transform.scale_x, 2.0);
        assert_eq!(clip.transform.scale_y, 0.5);
        assert_eq!(clip.transform.rotate, 30.0);
        assert_eq!(clip.transform.anchor_x, 0.5);
        assert!(clip.transform.flip_y);
        // Untouched identity: quality-irrelevant fields survive verbatim.
        assert_eq!(clip.z_index, 3);
        assert_eq!(clip.compositing.opacity, 0.8);
    }

    fn media_clip(layout_w: f64, layout_h: f64) -> EvaluatedClip {
        let mut clip = test_clip();
        clip.transform.width = layout_w;
        clip.transform.height = layout_h;
        clip.media = Some(MediaRef {
            src: "test://clip.mp4".to_string(),
            provider_key: "test://clip.mp4".to_string(),
            local_time_ms: 0.0,
            width: 640.0,
            height: 360.0,
            frame_blend: 0.0,
            time_interpolation: Default::default(),
            speed_changed: false,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        });
        clip
    }

    #[test]
    fn raster_factor_is_identity_for_unscaled_clips() {
        assert_eq!(media_raster_factor(&media_clip(640.0, 360.0)), 1.0);
    }

    #[test]
    fn raster_factor_recovers_the_applied_scale() {
        let mut frame = test_frame();
        frame.clips[0].media = Some(MediaRef {
            src: "test://clip.mp4".to_string(),
            provider_key: "test://clip.mp4".to_string(),
            local_time_ms: 0.0,
            width: 640.0,
            height: 360.0,
            frame_blend: 0.0,
            time_interpolation: Default::default(),
            speed_changed: false,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        });
        apply_raster_scale(&mut frame, 0.5);
        assert_eq!(media_raster_factor(&frame.clips[0]), 0.5);
    }

    #[test]
    fn raster_factor_falls_back_to_identity_without_a_layout_box() {
        // No media: merged interiors and legacy frames keep history.
        assert_eq!(media_raster_factor(&test_clip()), 1.0);
        // Zero layout box: nothing to take a ratio against.
        assert_eq!(media_raster_factor(&media_clip(0.0, 0.0)), 1.0);
    }
}
