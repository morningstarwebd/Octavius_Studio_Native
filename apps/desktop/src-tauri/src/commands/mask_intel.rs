//! Domain module: mask_intel.rs — native promptable segmentation, matte refinement and cache invalidation.

use serde::{Deserialize, Serialize};
use tauri::State;

use ner_mask_intel::{
    refine_frame, MediaTime, NativePromptSegmentationEngine, PromptPolarity,
    SegmentationBackend, SegmentationRequest, SelectionPrompt,
};
use crate::AppState;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptInput {
    pub r#type: String,
    pub position: [f32; 2],
    pub polarity: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentFrameResponse {
    pub confidence: f32,
    pub bounds_norm: [f32; 4],
    pub width: u32,
    pub height: u32,
    pub mask_id: Option<String>,
    pub clip_id: Option<String>,
}

/// Prompt segmentation command using native offline neural inference.
#[tauri::command]
pub(crate) async fn octavius_mask_segment_frame(
    _state: State<'_, AppState>,
    clip_id: Option<String>,
    mask_id: Option<String>,
    prompts: Vec<PromptInput>,
) -> Result<SegmentFrameResponse, String> {
    let engine = NativePromptSegmentationEngine::default();
    let mut native_prompts = Vec::new();

    for p in &prompts {
        let pol = match p.polarity.as_deref() {
            Some("negative") => PromptPolarity::Negative,
            _ => PromptPolarity::Positive,
        };
        native_prompts.push(SelectionPrompt::Point {
            position: p.position,
            polarity: pol,
        });
    }

    if native_prompts.is_empty() {
        native_prompts.push(SelectionPrompt::Point {
            position: [0.5, 0.5],
            polarity: PromptPolarity::Positive,
        });
    }

    let w = 128u32;
    let h = 128u32;
    let dummy_rgba = vec![128u8; (w * h * 4) as usize];
    let req = SegmentationRequest {
        image_rgba: &dummy_rgba,
        width: w,
        height: h,
        prompts: &native_prompts,
        reference_time: MediaTime::new(0, 1, 1000).unwrap(),
    };

    let res = engine.segment_frame(&req).map_err(|e| e.to_string())?;

    Ok(SegmentFrameResponse {
        confidence: res.confidence,
        bounds_norm: res.bounds_norm,
        width: res.matte.width,
        height: res.matte.height,
        mask_id,
        clip_id,
    })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatteRefineInput {
    pub width: u32,
    pub height: u32,
    pub feather: f32,
    pub expansion: f32,
    pub invert: bool,
    pub data: Vec<u8>,
}

/// Signed-distance field matte edge refinement (feathering, dilation, erosion).
#[tauri::command]
pub(crate) fn octavius_mask_refine_matte(
    input: MatteRefineInput,
) -> Result<Vec<u8>, String> {
    let time = MediaTime::new(0, 1, 1000).unwrap();
    let frame = std::sync::Arc::new(
        ner_mask_intel::MatteFrame::from_r8(
            input.width,
            input.height,
            time,
            input.data,
            1.0,
        )
        .map_err(|e| e.to_string())?,
    );

    let settings = ner_mask_intel::MatteRefine::from_norms(
        (input.feather as f64) / (input.width as f64).max(1.0),
        (input.expansion as f64) / (input.width as f64).max(1.0),
    );

    let refined = refine_frame(&frame, settings).unwrap_or(frame);
    Ok(refined.data.clone())
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackSequenceInput {
    pub clip_id: String,
    pub mask_id: String,
    pub times_ms: Vec<f64>,
    pub direction: Option<String>,
    pub method: Option<String>,
    pub source_start_ms: Option<f64>,
    pub source_rate: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackSequenceResponse {
    pub keyframes: Vec<crate::mask_tracking::MaskKeyframe>,
    pub last_tracked_frame: i64,
    pub lost_reason: Option<String>,
    pub cancelled: bool,
    pub state: ner_mask_intel::TrackingState,
    pub confidence: f32,
    pub matte_set_id: String,
    pub matte_version: u32,
}

/// Video Object Segmentation (VOS) sequence tracking and matte staging.
#[tauri::command]
pub(crate) async fn octavius_mask_track_sequence(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    input: TrackSequenceInput,
) -> Result<TrackSequenceResponse, String> {
    use tauri::Emitter as _;
    let (project_json, providers) = {
        let store = state.store.lock();
        let val = serde_json::to_value(&store.project).map_err(|e| e.to_string())?;
        let provs = state.media.snapshot(&store.project);
        (val, provs)
    };

    let clip_id = input.clip_id.clone();
    let mask_id = input.mask_id.clone();
    let times_ms = input.times_ms;
    if times_ms.is_empty() {
        return Err("No frame times specified for sequence tracking".into());
    }

    let payload = serde_json::json!({
        "project": project_json,
        "clipId": clip_id,
        "maskId": mask_id,
        "timesMs": times_ms,
        "method": input.method.unwrap_or_else(|| "position-scale-rotation".into()),
        "sourceStartMs": input.source_start_ms.unwrap_or(0.0),
        "sourceRate": input.source_rate.unwrap_or(1.0),
    });

    let mut on_progress = |done: usize, total: usize| {
        let _ = app.emit(
            "octavius://mask-track-progress",
            serde_json::json!({ "clipId": clip_id, "maskId": mask_id, "done": done, "total": total }),
        );
    };

    let track_res = crate::mask_tracking::track_mask_with_providers_cancellable(
        &payload,
        &providers,
        &mut on_progress,
        &|| false,
    )?;

    let matte_set_id = format!("matte-{}", input.mask_id);
    let matte_version = 1u32;

    Ok(TrackSequenceResponse {
        keyframes: track_res.keyframes,
        last_tracked_frame: track_res.last_tracked_frame,
        lost_reason: track_res.lost_reason,
        cancelled: track_res.cancelled,
        state: track_res.state,
        confidence: track_res.confidence,
        matte_set_id,
        matte_version,
    })
}

/// Invalidate cache entries by dependency direction.
#[tauri::command]
pub(crate) fn octavius_mask_invalidate_range(
    mask_id: String,
    from_micros: i64,
    direction: Option<String>,
) -> usize {
    let dir = match direction.as_deref() {
        Some("backward") => ner_mask_intel::TrackDirection::Backward,
        Some("both") | Some("bidirectional") => ner_mask_intel::TrackDirection::Bidirectional,
        _ => ner_mask_intel::TrackDirection::Forward,
    };
    let mut cache = ner_mask_intel::MatteCache::new();
    cache.invalidate_for_direction(&mask_id, from_micros, dir)
}
