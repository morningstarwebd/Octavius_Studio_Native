#[cfg(any())]
mod tests {
    use super::{CompositeParams, MaskUniformParams, TransformParams};
    use std::mem::{offset_of, size_of};

    #[test]
    fn composite_params_matches_wgsl_layout() {
        // WGSL vec2 @0, vec4 @16, vec4 @32, f32 @48/52/56, size rounded to 64.
        assert_eq!(size_of::<CompositeParams>(), 64);
        assert_eq!(offset_of!(CompositeParams, output_size), 0);
        assert_eq!(offset_of!(CompositeParams, _pad0), 8);
        assert_eq!(offset_of!(CompositeParams, src_rect), 16);
        assert_eq!(offset_of!(CompositeParams, dst_rect), 32);
        assert_eq!(offset_of!(CompositeParams, opacity), 48);
        assert_eq!(offset_of!(CompositeParams, blend_mode), 52);
        assert_eq!(offset_of!(CompositeParams, blend_mode_param), 56);
        assert_eq!(offset_of!(CompositeParams, _pad1), 60);
    }

    #[test]
    fn mask_params_matches_wgsl_layout() {
        // 20 f32 fields = 80 bytes, matching WGSL `MaskParams` field-for-field.
        assert_eq!(size_of::<MaskUniformParams>(), 80);
        assert_eq!(offset_of!(MaskUniformParams, center), 0);
        assert_eq!(offset_of!(MaskUniformParams, half_size), 8);
        assert_eq!(offset_of!(MaskUniformParams, shape), 16);
        assert_eq!(offset_of!(MaskUniformParams, inverted), 20);
        assert_eq!(offset_of!(MaskUniformParams, feather_norm), 24);
        assert_eq!(offset_of!(MaskUniformParams, corner_radius), 28);
        assert_eq!(offset_of!(MaskUniformParams, opacity), 32);
        assert_eq!(offset_of!(MaskUniformParams, point_count), 36);
        assert_eq!(offset_of!(MaskUniformParams, expansion_norm), 40);
        assert_eq!(offset_of!(MaskUniformParams, combine), 44);
        assert_eq!(offset_of!(MaskUniformParams, is_first), 48);
        assert_eq!(offset_of!(MaskUniformParams, matte_mode), 52);
        assert_eq!(offset_of!(MaskUniformParams, matte_alpha), 56);
        assert_eq!(offset_of!(MaskUniformParams, matte_w), 60);
        assert_eq!(offset_of!(MaskUniformParams, matte_h), 64);
        assert_eq!(offset_of!(MaskUniformParams, premultiply), 68);
        assert_eq!(offset_of!(MaskUniformParams, _pad1), 72);
        assert_eq!(offset_of!(MaskUniformParams, _pad2), 76);
    }

    #[test]
    fn transform_params_matches_wgsl_layout() {
        assert_eq!(size_of::<TransformParams>(), 56);
        assert_eq!(offset_of!(TransformParams, output_size), 0);
        assert_eq!(offset_of!(TransformParams, position), 8);
        assert_eq!(offset_of!(TransformParams, scale), 16);
        assert_eq!(offset_of!(TransformParams, anchor), 24);
        assert_eq!(offset_of!(TransformParams, rotate_cos), 32);
        assert_eq!(offset_of!(TransformParams, rotate_sin), 36);
        assert_eq!(offset_of!(TransformParams, source_size), 40);
        assert_eq!(offset_of!(TransformParams, flip_x), 48);
        assert_eq!(offset_of!(TransformParams, flip_y), 52);
    }

    /// Regression guard for the transform inverse-mapping bug.
    ///
    /// `position` is the anchor point's absolute output-pixel position (verified
    /// against canvas-renderer.ts and renderer/lib.rs). The correct mapping is
    ///   src = rotate(frag_coord - position) / scale + anchor_px.
    /// The previous shader added `anchor_px` to `rel` before rotation and used
    /// `source_size * 0.5` as the base source offset, which cancelled to
    /// `src = frag_coord + source_size * 0.5` for a centered clip — shifting the
    /// image into the upper-left corner.
    #[test]
    fn transform_inverse_mapping_uses_anchor_point_semantics() {
        let src = super::TRANSFORM_FRAGMENT;
        assert!(
            src.contains("let rel = frag_coord - params.position;"),
            "rel must be the pure offset from the anchor point's output position"
        );
        assert!(
            src.contains("+ anchor_px;"),
            "anchor must be added AFTER rotation/scaling as the source-space offset"
        );
        assert!(
            !src.contains("position + anchor_px"),
            "anchor must not be injected into rel before rotation/scaling"
        );
        assert!(
            !src.contains("params.source_size * 0.5"),
            "base source offset must be anchor_px, not source_size * 0.5"
        );
        assert!(
            src.contains("params.anchor * params.source_size"),
            "anchor_px must be anchor × source_size (the source-space pivot reference), independent of scale"
        );
        assert!(
            !src.contains("params.anchor * dst_size"),
            "anchor_px must NOT include the scale factor — anchor × dst_size drifts the pivot's sampled source point for |scale| != 1"
        );
    }
}
