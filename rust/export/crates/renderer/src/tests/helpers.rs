//! Common test fixtures, frame generators, and pixel helpers.

use super::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

    /// A frame with a BRIGHT subject in the middle and a dark background -
    /// the case the Perspective kernels need a silhouette for.
    pub(crate) fn subject_frame(w: u32, h: u32) -> Vec<u8> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let bright = x > w / 4 && x < w * 3 / 4 && y > h / 4 && y < h * 3 / 4;
                let v = if bright { 220 } else { 20 };
                let o = ((y * w + x) * 4) as usize;
                px[o] = v;
                px[o + 1] = v;
                px[o + 2] = v;
                px[o + 3] = 255;
            }
        }
        px
    }

    pub(crate) fn differs(a: &[u8], b: &[u8]) -> bool {
        a.iter().zip(b.iter()).any(|(x, y)| x != y)
    }



    pub(crate) fn shape_frame(
        width: u32,
        height: u32,
        fill: [u8; 4],
        radius_norm: f64,
        masks: Vec<Mask>,
        opacity: f64,
    ) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "shape-1".to_string(),
                clip_type: ClipType::Shape,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    width: width as f64,
                    height: height as f64,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                shape: Some(ShapeStyle {
                    fill,
                    border_radius_norm: radius_norm,
                }),
                merged_clip_data: None,
                track_type: "shape".to_string(),
                track_order: 0,
                masks,
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    pub(crate) fn pixel_at(canvas: &[u8], width: u32, x: u32, y: u32) -> (u8, u8, u8, u8) {

        let i = ((y * width + x) * 4) as usize;
        (canvas[i], canvas[i + 1], canvas[i + 2], canvas[i + 3])
    }


    pub(crate) fn split_source() -> Vec<u8> {
        let mut src = vec![0u8; 10 * 10 * 4];
        for y in 0..10 {
            for x in 0..10 {
                let i = (y * 10 + x) * 4;
                if x < 5 {
                    src[i..i + 4].copy_from_slice(&[255, 0, 0, 255]);
                } else {
                    src[i..i + 4].copy_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        src
    }



    pub(crate) fn text_bounds(graph: &ner_render_graph::types::RenderGraph) -> (f64, f64, f64, f64) {
        graph
            .nodes
            .iter()
            .find_map(|n| match n {
                ner_render_graph::types::RenderNode::Text { bounds, .. } => Some(*bounds),
                _ => None,
            })
            .expect("text node present")
    }

    /// Minimal evaluated text frame for geometry tests (word centered at
    /// canvas center; identity block transform by default).
    pub(crate) fn d4_frame_for_geometry() -> ner_evaluation::types::EvaluatedFrame {
        use ner_evaluation::types::*;
        use std::collections::HashMap;
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "geom-1".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    width: 0.0,
                    height: 0.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(EvaluatedTypography {
                    font_family: "Arial".to_string(),
                    font_size: 24.0,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: 0.0,
                    line_height: 0.0,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: 0.0,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![text_word("Hi", 960.0, 540.0, 24.0)],
                    canonical_words: None,
                    dynamic: None,
                    layout: LayoutResult {
                        version: LAYOUT_VERSION,
                        box_width: 0.0,
                        box_height: 0.0,
                        baseline: 0.0,
                        content_bounds: Bounds4 {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                        pivot: Point2D { x: 0.0, y: 0.0 },
                        line_metrics: vec![],
                        line_count: 0,
                        word_count: 1,
                        word_behavior: "plain".to_string(),
                        layout_hash: String::new(),
                    },
                    caption_group_box: None,
                }),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "text".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    pub(crate) fn text_word(text: &str, x: f64, y: f64, font_size: f64) -> WordLayout {
        WordLayout {
            text: text.to_string(),
            x,
            y,
            width: font_size * 0.6 * text.chars().count() as f64,
            height: font_size,
            is_active: true,
            color: "#ffffff".to_string(),
            opacity: 1.0,
            font_size,
            font_weight: 400.0,
            font_family: "Arial".to_string(),
            background_color: None,
            background_opacity: 1.0,
            color_override: None,
            opacity_override: None,
            font_size_override: None,
            font_weight_override: None,
            font_family_override: None,
            background_color_override: None,
            background_opacity_override: None,
            animation: None,
            anim_opacity: 1.0,
            anim_offset_x: 0.0,
            anim_offset_y: 0.0,
            anim_scale: 1.0,
            anim_rotation: 0.0,
            font_style: "normal".to_string(),
            rotation: 0.0,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            skew_x_deg: 0.0,
            skew_y_deg: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            blur: 0.0,
            word_box: None,
            underline: false,
            strikethrough: false,
            word_shadow: None,
            word_glow: None,
            word_stroke: None,
            outline: None,
            word_gradient: None,
            decoration_override: None,
            index: 0,
            line_index: 0,
            position_in_line: 0,
            line_word_count: 1,
            start_ms: 0.0,
            end_ms: f64::MAX,
            is_appeared: true,
            is_keyword: false,
            is_power: false,
            text_align: "left".to_string(),
            anim_blur: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn text_frame(
        _width: u32,
        _height: u32,
        scale_x: f64,
        scale_y: f64,
        rotate: f64,
        flip_x: bool,
        flip_y: bool,
        anchor_x: f64,
        anchor_y: f64,
        font_size: f64,
        word: WordLayout,
    ) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "text-1".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x,
                    scale_y,
                    rotate,
                    anchor_x,
                    anchor_y,
                    width: 0.0,
                    height: 0.0,
                    flip_x,
                    flip_y,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(EvaluatedTypography {
                    font_family: "Arial".to_string(),
                    font_size,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: f64::NAN,
                    line_height: f64::NAN,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: f64::NAN,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![word],
                    canonical_words: None,
                    dynamic: None,
                    layout: LayoutResult {
                        version: LAYOUT_VERSION,
                        box_width: 0.0,
                        box_height: 0.0,
                        baseline: 0.0,
                        content_bounds: Bounds4 {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                        pivot: Point2D { x: 0.0, y: 0.0 },
                        line_metrics: vec![],
                        line_count: 0,
                        word_count: 1,
                        word_behavior: "plain".to_string(),
                        layout_hash: String::new(),
                    },

                    caption_group_box: None,
                }),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "text".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    /// Inclusive min/max x of any non-background pixel (or (MAX, MIN) when
    /// nothing is painted). Background is assumed to be opaque black (0,0,0,255).
    pub(crate) fn painted_x_extent(rgba: &[u8], w: u32, h: u32) -> (i64, i64) {
        let mut x0 = i64::MAX;
        let mut x1 = i64::MIN;
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                // Non-background pixel: any RGB component > 0 (background is 0,0,0,255)
                if rgba[i] > 0 || rgba[i + 1] > 0 || rgba[i + 2] > 0 {
                    x0 = x0.min(x as i64);
                    x1 = x1.max(x as i64);
                }
            }
        }
        (x0, x1)
    }



    pub(crate) fn top_position_frame(word: WordLayout, scale: f64) -> EvaluatedFrame {
        let mut f = text_frame(
            256, 256, scale, scale, 0.0, false, false, 0.5, 0.5, 24.0, word,
        );
        let clip = &mut f.clips[0];
        clip.transform.y = -20.0; // word center y=20 → block spans y=-2..42 → cut at 0
        clip.typography.as_mut().unwrap().words[0].word_box =
            Some(ner_evaluation::types::WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                padding_x: 0.0,
                padding_y: 0.0,
                border: None,
                blur: 0.0,
                opacity: 1.0,
                gradient: None,
                shadow: None,
            });
        f
    }

    pub(crate) fn box_pixel(rgba: &[u8], w: u32, x: i64, y: i64) -> bool {
        // Red-dominant pixel = the word's opaque red background box.
        if x < 0 || y < 0 || x as usize >= w as usize {
            return false;
        }
        let stride = w as usize * 4;
        let idx = (y as usize * stride) + (x as usize * 4);
        if idx + 3 >= rgba.len() {
            return false;
        }
        rgba[idx] > 150 && rgba[idx + 1] < 100 && rgba[idx + 2] < 100
    }

    pub(crate) fn painted_row_extent(rgba: &[u8], w: u32, row: i64) -> (usize, usize) {
        let mut left = usize::MAX;
        let mut right = 0usize;
        for x in 0..w as usize {
            if box_pixel(rgba, w, x as i64, row) {
                left = left.min(x);
                right = right.max(x);
            }
        }
        (left, right)
    }

