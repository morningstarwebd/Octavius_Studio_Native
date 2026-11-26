use ner_evaluation::types::{
    BlendMode, ClipType, EffectParams, EvaluatedClip, EvaluatedCompositing, EvaluatedEffect,
    EvaluatedFrame, EvaluatedTransform, MediaRef, PipelineStage, TechnologyFamily,
};
use std::collections::HashMap;

/// Helper: create a minimal EvaluatedFrame with a single video clip.
pub(crate) fn simple_video_frame() -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "clip_1".to_string(),
            clip_type: ClipType::Video,
            visible: true,
            z_index: 1000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 540.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 1920.0,
                height: 1080.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![EvaluatedEffect {
                effect_id: "fx_1".to_string(),
                kind: "brightness".to_string(),
                params: EffectParams {
                    brightness: 0.2,
                    ..Default::default()
                },
                text: String::new(),
                order: 0,
                technology_family: TechnologyFamily::CssFilter,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
            }],
            crop: None,
            typography: None,
            shape: None,
            media: Some(MediaRef {
                src: "runtime://sha256:abcdef".to_string(),
                provider_key: "runtime://sha256:abcdef".to_string(),
                local_time_ms: 500.0,
                width: 1920.0,
                height: 1080.0,
                frame_blend: 0.0,
                time_interpolation: Default::default(),
                speed_changed: false,
                source_reversed: false,
                trim_from_ms: 0.0,
                trim_to_ms: 0.0,
            }),
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
            recordly: None,
        }],
        background_color: Some([0, 0, 0, 255]),
    }
}
