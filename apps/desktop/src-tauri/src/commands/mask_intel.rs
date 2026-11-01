//! Domain module: mask_intel.rs — native promptable segmentation, neural VOS sequence tracking, and matte staging.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{Emitter, State};

use ner_mask_intel::{
    extract_contour_points, refine_frame, select_connected_foreground, MatteFormat, MatteSetSpec,
    MatteSetStager, MediaTime, NativePromptSegmentationEngine, PromptPolarity,
    SegmentationBackend, SegmentationRequest, SelectionPrompt, TrackingState,
};
use crate::mask_tracking::find_mask;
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
    pub matte_r8: Option<Vec<u8>>,
    pub contour_points: Option<Vec<[f32; 2]>>,
}

/// Prompt segmentation command using native offline neural inference on actual source frame.
#[tauri::command]
pub(crate) async fn octavius_mask_segment_frame(
    state: State<'_, AppState>,
    clip_id: Option<String>,
    mask_id: Option<String>,
    time_ms: Option<f64>,
    prompts: Vec<PromptInput>,
) -> Result<SegmentFrameResponse, String> {
    let engine = NativePromptSegmentationEngine::default();
    let mut native_prompts = Vec::new();

    for p in &prompts {
        let pol = if p.polarity.as_deref() == Some("negative") { PromptPolarity::Negative } else { PromptPolarity::Positive };
        native_prompts.push(SelectionPrompt::Point { position: p.position, polarity: pol });
    }
    if native_prompts.is_empty() {
        native_prompts.push(SelectionPrompt::Point { position: [0.5, 0.5], polarity: PromptPolarity::Positive });
    }

    let mut w = 128u32;
    let mut h = 128u32;
    let mut rgba_bytes = vec![128u8; 128 * 128 * 4];

    if let Some(ref cid) = clip_id {
        let (project, providers) = {
            let store = state.store.lock();
            (store.project.clone(), state.media.snapshot(&store.project))
        };
        if let Some(clip) = project.clips.get(cid) {
            if let Some(src) = clip.details.get("src").and_then(|v| v.as_str()) {
                if let Some(provider) = providers.get(src) {
                    let (pw, ph) = provider.dimensions();
                    let t = time_ms.unwrap_or(clip.trim.from);
                    if let Ok(vf) = provider.get_frame(t) {
                        w = vf.width;
                        h = vf.height;
                        rgba_bytes = vf.data;
                    } else if pw > 0 && ph > 0 {
                        w = pw;
                        h = ph;
                    }
                }
            }
        }
    }

    let pts_us = (time_ms.unwrap_or(0.0) * 1000.0).round() as i64;
    let req = SegmentationRequest {
        image_rgba: &rgba_bytes,
        width: w,
        height: h,
        prompts: &native_prompts,
        reference_time: MediaTime::new(pts_us, 1, 1_000_000)
            .unwrap_or_else(|| MediaTime::new(0, 1, 1000).unwrap()),
    };

    let mut res = engine.segment_frame(&req).map_err(|e| e.to_string())?;

    let norm_seeds: Vec<[f32; 2]> = prompts
        .iter()
        .filter(|p| p.polarity.as_deref() != Some("negative"))
        .map(|p| p.position)
        .collect();
    select_connected_foreground(&mut res.matte.data, res.matte.width, res.matte.height, &norm_seeds);

    let active_pixels = res.matte.data.iter().filter(|&&a| a > 32).count();
    let total_pixels = (res.matte.width * res.matte.height) as usize;
    let pct = (active_pixels as f32 / total_pixels.max(1) as f32) * 100.0;
    println!(
        "[mask_intel] segment: size={}x{}, prompts={}, active={:.1}% ({} px), bounds={:?}, conf={:.2}",
        res.matte.width, res.matte.height, prompts.len(), pct, active_pixels, res.bounds_norm, res.confidence
    );

    let contour = extract_contour_points(&res.matte.data, res.matte.width, res.matte.height, 36);

    Ok(SegmentFrameResponse {
        confidence: res.confidence,
        bounds_norm: res.bounds_norm,
        width: res.matte.width,
        height: res.matte.height,
        mask_id,
        clip_id,
        matte_r8: Some(res.matte.data),
        contour_points: if contour.is_empty() { None } else { Some(contour) },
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
    pub request_id: Option<String>,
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
    pub state: TrackingState,
    pub confidence: f32,
    pub matte_set_id: String,
    pub matte_version: u32,
}

/// Video Object Segmentation (VOS) sequence tracking and dense matte staging.
#[tauri::command]
pub(crate) async fn octavius_mask_track_sequence(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    input: TrackSequenceInput,
) -> Result<TrackSequenceResponse, String> {
    let (project, providers, base) = {
        let store = state.store.lock();
        (store.project.clone(), state.media.snapshot(&store.project), state.assets_base.lock().clone())
    };

    let clip_id = input.clip_id.clone();
    let mask_id = input.mask_id.clone();
    let times_ms = input.times_ms;
    if times_ms.is_empty() {
        return Err("No frame times specified for sequence tracking".into());
    }

    let clip = project.clips.get(&clip_id)
        .ok_or_else(|| format!("clip {clip_id} not found"))?;
    let src = clip.details.get("src").and_then(|v| v.as_str())
        .ok_or_else(|| format!("clip {clip_id} has no media src"))?;
    let provider = providers.get(src)
        .ok_or_else(|| format!("no provider for {src}"))?;
    let (src_w, src_h) = provider.dimensions();

    let mask = find_mask(clip, &mask_id)
        .ok_or_else(|| format!("mask {mask_id} not found"))?;

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let req_id = input.request_id.clone().unwrap_or_else(|| format!("vos-{}", input.mask_id));
    state.mask_track_cancels.lock().insert(req_id.clone(), cancel_flag.clone());

    let source_start = input.source_start_ms.unwrap_or(clip.trim.from);
    let rate = input.source_rate.unwrap_or(1.0).max(0.0625);

    let engine = NativePromptSegmentationEngine::default();

    // Extract seed prompts or centroid from existing mask points
    let mut seed_prompts = Vec::new();
    if let Some(pts_arr) = mask.get("promptPoints").and_then(|v| v.as_array()) {
        for p in pts_arr {
            let px = p.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32 / src_w.max(1) as f32;
            let py = p.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32 / src_h.max(1) as f32;
            let positive = p.get("positive").and_then(|v| v.as_bool()).unwrap_or(true);
            seed_prompts.push(SelectionPrompt::Point {
                position: [px, py],
                polarity: if positive { PromptPolarity::Positive } else { PromptPolarity::Negative },
            });
        }
    }
    if seed_prompts.is_empty() {
        seed_prompts.push(SelectionPrompt::Point {
            position: [0.5, 0.5],
            polarity: PromptPolarity::Positive,
        });
    }

    // Step 1: Decode seed frame and initialize recurrent memory
    let seed_t = times_ms[0];
    let seed_frame = provider.get_frame((source_start + seed_t * rate).max(0.0))
        .map_err(|e| format!("decode seed frame: {e}"))?;
    let (sw, sh) = (seed_frame.width, seed_frame.height);

    let seed_pts_us = (seed_t * 1000.0).round() as i64;
    let seed_req = SegmentationRequest {
        image_rgba: &seed_frame.data,
        width: sw,
        height: sh,
        prompts: &seed_prompts,
        reference_time: MediaTime::new(seed_pts_us, 1, 1_000_000)
            .unwrap_or_else(|| MediaTime::new(0, 1, 1000).unwrap()),
    };

    let seed_res = engine.segment_frame(&seed_req).map_err(|e| e.to_string())?;
    let mut current_matte = seed_res.matte;

    // Step 2: Initialize MatteSetStager
    let matte_set_id = format!("matte-{}", mask_id);
    let matte_version = 1u32;
    let expected_pts_us: Vec<i64> = times_ms.iter().map(|&t| (t * 1000.0).round() as i64).collect();

    let spec = MatteSetSpec {
        set_id: matte_set_id.clone(),
        version: matte_version,
        width: sw,
        height: sh,
        format: MatteFormat::R8Unorm,
        fps: 30.0,
        total_frames: times_ms.len() as u32,
        expected_pts_us,
    };

    let staging_temp = std::env::temp_dir().join("octavius-matte-staging");
    let mut stager = MatteSetStager::begin(&staging_temp, &format!("stage-{}", mask_id), spec)
        .map_err(|e| e.to_string())?;

    stager.append(seed_pts_us, &current_matte.data).map_err(|e| e.to_string())?;

    let mut last_tracked_frame = 0i64;
    let mut lost_reason = None;
    let mut cancelled = false;
    let mut final_state = TrackingState::Tracking;
    let mut total_conf = current_matte.confidence;
    let mut frame_count = 1usize;

    // Step 3: Recurrent VOS tracking across sequence
    for (i, &t) in times_ms.iter().enumerate().skip(1) {
        if cancel_flag.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }

        let media_time = (source_start + t * rate).max(0.0);
        let frame = match provider.get_frame(media_time) {
            Ok(f) => f,
            Err(e) => {
                lost_reason = Some(format!("decode failed at frame {i}: {e}"));
                final_state = TrackingState::Failed;
                break;
            }
        };

        let pts_us = (t * 1000.0).round() as i64;
        let target_pts = MediaTime::new(pts_us, 1, 1_000_000)
            .unwrap_or_else(|| MediaTime::new(0, 1, 1000).unwrap());

        let (mut next_matte, report) = match engine.propagate_track(
            &current_matte,
            &frame.data,
            frame.width,
            frame.height,
            target_pts,
        ) {
            Ok(pair) => pair,
            Err(e) => {
                lost_reason = Some(format!("tracking error at frame {i}: {e}"));
                final_state = TrackingState::Failed;
                break;
            }
        };

        if report.state == TrackingState::Lost || report.state == TrackingState::OutOfFrame {
            next_matte.data.fill(0);
            final_state = report.state;
            lost_reason = Some(format!("object disappeared at frame {i}"));
        } else {
            last_tracked_frame = i as i64;
            final_state = report.state;
        }

        stager.append(pts_us, &next_matte.data).map_err(|e| e.to_string())?;
        total_conf += report.confidence;
        frame_count += 1;
        current_matte = next_matte;

        if (i % 2 == 0) || i + 1 == times_ms.len() {
            let _ = app.emit(
                "octavius://mask-track-progress",
                serde_json::json!({
                    "requestId": req_id,
                    "clipId": clip_id,
                    "maskId": mask_id,
                    "done": i + 1,
                    "total": times_ms.len(),
                    "state": format!("{:?}", final_state),
                    "confidence": report.confidence,
                }),
            );
        }
    }

    // Step 4: Promote staged mattes to project assets directory
    let assets_root = crate::commands::mattes::matte_asset_root(&base, &project.id, &project.name)?;
    let _ = stager.finish(&assets_root);

    // Step 5: Refresh native preview matte provider
    let _ = crate::commands::mattes::sync_preview_matte(&state, true);

    state.mask_track_cancels.lock().remove(&req_id);

    Ok(TrackSequenceResponse {
        keyframes: Vec::new(),
        last_tracked_frame,
        lost_reason,
        cancelled,
        state: final_state,
        confidence: if frame_count > 0 { total_conf / frame_count as f32 } else { 0.0 },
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
