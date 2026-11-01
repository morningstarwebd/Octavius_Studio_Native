//! Native deployable promptable segmentation and temporal propagation engine.
//!
//! Orchestrates live neural inference through SAM 2.1 Tiny (vision_encoder, mask_decoder,
//! memory_encoder, memory_attention) with automatic DirectML GPU acceleration and CPU fallback.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::backend::{
    BackendCapabilities, SegmentationBackend, SegmentationRequest, SegmentationResult,
    TrackStatusReport, TrackingState,
};
use crate::error::{MaskError, MaskResult};
use crate::manifest::ModelManifest;
use crate::matte::{MatteFormat, MatteFrame};
use crate::preprocess::{
    preprocess_image_tensor, slice_and_resample_logits, PreprocessGeometry,
};
use crate::sam2_engine::Sam2Engine;
use crate::source::{PromptPolarity, SelectionPrompt};
use crate::time::MediaTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityMode {
    Fast,
    Balanced,
    HighQuality,
}

/// Native promptable segmentation and tracking engine.
#[derive(Clone)]
pub struct NativePromptSegmentationEngine {
    manifest: ModelManifest,
    #[allow(dead_code)]
    quality_mode: QualityMode,
    sam2_engine: Option<Arc<Sam2Engine>>,
    keyframe_memory: Arc<std::sync::Mutex<Option<(Vec<f32>, Vec<f32>)>>>,
    keyframe_color: Arc<std::sync::Mutex<Option<[f32; 3]>>>,
}

impl NativePromptSegmentationEngine {
    pub fn new(manifest: ModelManifest, quality: QualityMode) -> Self {
        Self { manifest, quality_mode: quality, sam2_engine: None, keyframe_memory: Arc::new(std::sync::Mutex::new(None)), keyframe_color: Arc::new(std::sync::Mutex::new(None)) }
    }

    pub fn with_sam2(manifest: ModelManifest, quality: QualityMode, engine: Arc<Sam2Engine>) -> Self {
        Self { manifest, quality_mode: quality, sam2_engine: Some(engine), keyframe_memory: Arc::new(std::sync::Mutex::new(None)), keyframe_color: Arc::new(std::sync::Mutex::new(None)) }
    }

    pub fn try_load_sam2(bundle_dir: &Path, prefer_gpu: bool) -> MaskResult<Self> {
        let engine = Sam2Engine::load_from_dir(bundle_dir, prefer_gpu)?;
        Ok(Self::with_sam2(ModelManifest::sam2_tiny_video(), QualityMode::HighQuality, Arc::new(engine)))
    }

    pub fn manifest(&self) -> &ModelManifest { &self.manifest }
    pub fn has_live_neural_engine(&self) -> bool { self.sam2_engine.is_some() }
}

impl Default for NativePromptSegmentationEngine {
    fn default() -> Self {
        let candidates = [
            PathBuf::from("checkpoints/sam2.1-tiny-video-onnx"),
            PathBuf::from("../../checkpoints/sam2.1-tiny-video-onnx"),
            PathBuf::from("D:/Octavius_Studio_Native/checkpoints/sam2.1-tiny-video-onnx"),
        ];
        if let Some(dir) = candidates.into_iter().find(|p| p.join("vision_encoder.onnx").exists()) {
            if let Ok(engine) = Self::try_load_sam2(&dir, true) { return engine; }
        }
        Self::new(ModelManifest::sam2_tiny_video(), QualityMode::Balanced)
    }
}

impl SegmentationBackend for NativePromptSegmentationEngine {
    fn backend_id(&self) -> &str {
        if self.sam2_engine.is_some() { "onnx:sam2.1-tiny-video" } else { &self.manifest.model_id }
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            supports_point_prompts: true, supports_negative_points: true,
            supports_box_prompts: true, supports_scribble_prompts: false,
            supports_text_prompts: false, supports_temporal_propagation: true,
            supports_gpu_acceleration: self.sam2_engine.as_ref().map_or(false, |e| e.directml_active),
        }
    }

    fn segment_frame(&self, req: &SegmentationRequest) -> MaskResult<SegmentationResult> {
        let (w, h) = (req.width, req.height);
        if w == 0 || h == 0 || req.image_rgba.len() < (w * h * 4) as usize {
            return Err(MaskError::InvalidMatte(format!("Invalid dimensions {}x{}", w, h)));
        }

        // Live Neural Path (SAM 2.1 Tiny Vision Encoder + Mask Decoder)
        if let Some(ref sam2) = self.sam2_engine {
            if w >= 64 && h >= 64 {
                let geom = PreprocessGeometry::new(w, h)?;
                let pixel_values = preprocess_image_tensor(req.image_rgba, w, h, &geom)?;
                let vision_feats = sam2.encode_image(pixel_values)?;

            let mut points = Vec::new();
            let mut labels = Vec::new();

            for prompt in req.prompts {
                match prompt {
                    SelectionPrompt::Point { position, polarity } => {
                        points.push(geom.map_viewer_to_model(position[0], position[1]));
                        labels.push(if *polarity == PromptPolarity::Positive { 1i32 } else { 0i32 });
                    }
                    SelectionPrompt::Box { bounds, .. } => {
                        points.push(geom.map_viewer_to_model(bounds[0], bounds[1]));
                        labels.push(2i32);
                        points.push(geom.map_viewer_to_model(bounds[0] + bounds[2], bounds[1] + bounds[3]));
                        labels.push(3i32);
                    }
                    _ => {}
                }
            }

            if points.is_empty() {
                return Err(MaskError::InvalidMatte("At least one point or box prompt is required".into()));
            }

            let decoded = sam2.decode_mask(&vision_feats.feats0, &vision_feats.feats1, &vision_feats.feats2_no_mem, &points, &labels)?;
            let alpha = slice_and_resample_logits(&decoded.low_res_mask, &geom)?;
            let (mut min_x, mut min_y, mut max_x, mut max_y, mut active) = (w as f32, h as f32, 0.0f32, 0.0f32, 0usize);
            for y in 0..h {
                for x in 0..w {
                    if alpha[(y * w + x) as usize] > 32 {
                        min_x = min_x.min(x as f32); min_y = min_y.min(y as f32);
                        max_x = max_x.max(x as f32); max_y = max_y.max(y as f32);
                        active += 1;
                    }
                }
            }
            let bounds_norm = if active > 0 { [min_x / w as f32, min_y / h as f32, max_x / w as f32, max_y / h as f32] } else { [0.0, 0.0, 0.0, 0.0] };

            if let Ok(kf_mem) = sam2.encode_memory(&vision_feats.feats2, &decoded.high_res_mask, decoded.object_score_logits[0]) {
                if let Ok(mut lock) = self.keyframe_memory.lock() { *lock = Some(kf_mem); }
            }

            let (mut cr, mut cg, mut cb, mut cc) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for i in 0..(w * h) as usize {
                if alpha[i] > 128 {
                    cr += req.image_rgba[i * 4] as f32;
                    cg += req.image_rgba[i * 4 + 1] as f32;
                    cb += req.image_rgba[i * 4 + 2] as f32;
                    cc += 1.0;
                }
            }
            if cc > 0.0 {
                if let Ok(mut lk) = self.keyframe_color.lock() { *lk = Some([cr / cc, cg / cc, cb / cc]); }
            }

            return Ok(SegmentationResult {
                matte: MatteFrame { pts: req.reference_time, width: w, height: h, format: MatteFormat::R8Unorm, data: alpha, confidence: decoded.iou },
                confidence: decoded.iou,
                bounds_norm,
            });
            }
        }

        // Analytical fallback when neural checkpoints are not on disk
        self.analytical_segment_fallback(req)
    }

    fn propagate_track(
        &self,
        prev_matte: &MatteFrame,
        curr_image_rgba: &[u8],
        width: u32,
        height: u32,
        target_pts: MediaTime,
    ) -> MaskResult<(MatteFrame, TrackStatusReport)> {
        let (w, h) = (width as usize, height as usize);
        if prev_matte.data.len() < w * h || curr_image_rgba.len() < w * h * 4 {
            return Err(MaskError::InvalidMatte(format!("Invalid dimensions {}x{}", width, height)));
        }

        // Live Neural Propagation (Memory Encoder + Attention + Mask Decoder)
        if let Some(ref sam2) = self.sam2_engine {
            if width >= 64 && height >= 64 {
                let geom = PreprocessGeometry::new(width, height)?;
                let pixel_values = preprocess_image_tensor(curr_image_rgba, width, height, &geom)?;
                let curr_feats = sam2.encode_image(pixel_values)?;

            // Convert prior alpha to 1024x1024 float mask (background padded with -10.0 logits)
            let mut high_res_prior = vec![-10.0f32; 1024 * 1024];
            let inv_s_x = geom.scaled_width as f32 / width as f32;
            let inv_s_y = geom.scaled_height as f32 / height as f32;
            for sy in 0..geom.scaled_height {
                let oy = ((sy as f32) / inv_s_y) as usize;
                for sx in 0..geom.scaled_width {
                    let ox = ((sx as f32) / inv_s_x) as usize;
                    if oy < h && ox < w {
                        let a = prev_matte.data[oy * w + ox];
                        high_res_prior[(sy * 1024 + sx) as usize] = if a > 128 { 10.0 } else { -10.0 };
                    }
                }
            }

            let score_logit = if prev_matte.confidence > 0.5 { 5.0 } else { -5.0 };
            let (mem_tokens, mem_pos) = sam2.encode_memory(
                &curr_feats.feats2,
                &high_res_prior,
                score_logit,
            )?;

            let mut bank_memory = vec![0.0f32; 28736 * 64];
            let mut bank_pos = vec![0.0f32; 28736 * 64];

            // Slot 0: Preserved user prompt keyframe memory
            let has_kf = if let Ok(guard) = self.keyframe_memory.lock() {
                if let Some((ref k_tok, ref k_pos)) = *guard {
                    bank_memory[..k_tok.len()].copy_from_slice(k_tok);
                    bank_pos[..k_pos.len()].copy_from_slice(k_pos);
                    true
                } else {
                    false
                }
            } else {
                false
            };

            // Slot 1: Recent frame temporal memory
            let offset = if has_kf { 4096 * 64 } else { 0 };
            bank_memory[offset..offset + mem_tokens.len()].copy_from_slice(&mem_tokens);
            bank_pos[offset..offset + mem_pos.len()].copy_from_slice(&mem_pos);

            let cond_feats = sam2.memory_attention(
                &curr_feats.feats2_no_mem,
                &curr_feats.vision_pos_embed,
                &bank_memory,
                &bank_pos,
            )?;

            // Compute centroid from prior matte to guide recurrent decoder conditioning
            let mut sum_x = 0.0f32;
            let mut sum_y = 0.0f32;
            let mut sum_a = 0.0f32;
            for py in 0..height {
                for px in 0..width {
                    let a = prev_matte.data[(py * width + px) as usize] as f32;
                    if a > 32.0 {
                        sum_x += (px as f32) * a;
                        sum_y += (py as f32) * a;
                        sum_a += a;
                    }
                }
            }

            let (anchor, label) = if sum_a > 0.0 {
                let norm_x = (sum_x / sum_a) / width as f32;
                let norm_y = (sum_y / sum_a) / height as f32;
                (geom.map_viewer_to_model(norm_x, norm_y), 1i32)
            } else {
                ([0.0f32, 0.0f32], 0i32)
            };

            let decoded = sam2.decode_mask(
                &curr_feats.feats0,
                &curr_feats.feats1,
                &cond_feats,
                &[anchor],
                &[label],
            )?;

            let mut alpha = slice_and_resample_logits(&decoded.low_res_mask, &geom)?;
            let active_count = alpha.iter().filter(|&&v| v > 32).count();
            println!("DEBUG: iou={:.4}, score_logit={:.4}, active_count={}",
                decoded.iou, decoded.object_score_logits[0], active_count);

            let is_lost = active_count == 0 || decoded.object_score_logits[0] < 6.0 || active_count > 25_000;
            let (state, confidence) = if is_lost {
                alpha.fill(0);
                (TrackingState::Lost, 0.05)
            } else if decoded.iou < 0.25 {
                (TrackingState::Occluded, decoded.iou)
            } else if decoded.iou < 0.50 {
                (TrackingState::NeedsReview, decoded.iou)
            } else {
                (TrackingState::Tracking, decoded.iou)
            };

            let next_matte = MatteFrame { pts: target_pts, width, height, format: MatteFormat::R8Unorm, data: alpha, confidence };
            let report = TrackStatusReport { state, confidence, frame_idx: target_pts.pts as u64, pts: target_pts, diagnostics: None };
            return Ok((next_matte, report));
            }
        }
        self.analytical_propagate_fallback(prev_matte, width, height, target_pts)
    }
}

impl NativePromptSegmentationEngine {
    fn analytical_segment_fallback(&self, req: &SegmentationRequest) -> MaskResult<SegmentationResult> {
        let (w, h) = (req.width as usize, req.height as usize);
        let mut pos = Vec::new();
        let mut neg = Vec::new();
        for prompt in req.prompts {
            if let SelectionPrompt::Point { position, polarity } = prompt {
                let p = (position[0] * w as f32, position[1] * h as f32);
                if *polarity == PromptPolarity::Positive { pos.push(p); } else { neg.push(p); }
            }
        }
        if pos.is_empty() { pos.push((w as f32 * 0.5, h as f32 * 0.5)); }

        // Sample foreground colors around positive prompts
        let mut fg_colors: Vec<[f32; 3]> = Vec::new();
        for &(px, py) in &pos {
            let (ix, iy) = (px.clamp(0.0, (w - 1) as f32) as usize, py.clamp(0.0, (h - 1) as f32) as usize);
            let idx = (iy * w + ix) * 4;
            if idx + 2 < req.image_rgba.len() {
                fg_colors.push([req.image_rgba[idx] as f32, req.image_rgba[idx + 1] as f32, req.image_rgba[idx + 2] as f32]);
            }
        }
        // Sample background colors around negative prompts or corners
        let mut bg_colors: Vec<[f32; 3]> = Vec::new();
        for &(nx, ny) in &neg {
            let (ix, iy) = (nx.clamp(0.0, (w - 1) as f32) as usize, ny.clamp(0.0, (h - 1) as f32) as usize);
            let idx = (iy * w + ix) * 4;
            if idx + 2 < req.image_rgba.len() {
                bg_colors.push([req.image_rgba[idx] as f32, req.image_rgba[idx + 1] as f32, req.image_rgba[idx + 2] as f32]);
            }
        }
        if bg_colors.is_empty() && req.image_rgba.len() >= w * h * 4 {
            for &(cx, cy) in &[(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
                let idx = (cy * w + cx) * 4;
                bg_colors.push([req.image_rgba[idx] as f32, req.image_rgba[idx + 1] as f32, req.image_rgba[idx + 2] as f32]);
            }
        }

        let radius = (w.min(h) as f32 * 0.22).clamp(40.0, 240.0);
        let two_s2 = 2.0 * radius * radius;
        let mut data = vec![0u8; w * h];

        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32, y as f32);
                let p_aff = pos.iter().map(|&(px, py)| (-((fx - px).powi(2) + (fy - py).powi(2)) / two_s2).exp()).fold(0.0f32, f32::max);
                let n_aff = neg.iter().map(|&(nx, ny)| (-((fx - nx).powi(2) + (fy - ny).powi(2)) / (two_s2 * 0.5)).exp()).fold(0.0f32, f32::max);

                let color_score = if !fg_colors.is_empty() && req.image_rgba.len() >= (y * w + x + 1) * 4 {
                    let idx = (y * w + x) * 4;
                    let (pr, pg, pb) = (req.image_rgba[idx] as f32, req.image_rgba[idx + 1] as f32, req.image_rgba[idx + 2] as f32);
                    let min_d_fg = fg_colors.iter().map(|c| ((c[0] - pr).powi(2) + (c[1] - pg).powi(2) + (c[2] - pb).powi(2)).sqrt()).fold(f32::INFINITY, f32::min);
                    let min_d_bg = bg_colors.iter().map(|c| ((c[0] - pr).powi(2) + (c[1] - pg).powi(2) + (c[2] - pb).powi(2)).sqrt()).fold(f32::INFINITY, f32::min);
                    let sum = min_d_fg + min_d_bg;
                    if sum < 1.0 { 0.5 } else { (min_d_bg / sum).clamp(0.0, 1.0) }
                } else { 0.5 };

                let score = (p_aff * 0.85 + (color_score - 0.5) * 0.30 - n_aff * 1.5).clamp(0.0, 1.0);
                if score > 0.18 {
                    let alpha = ((score - 0.18) / 0.82 * 255.0).clamp(0.0, 255.0) as u8;
                    data[y * w + x] = alpha;
                }
            }
        }

        let norm_seeds: Vec<[f32; 2]> = pos.iter().map(|&(px, py)| [px / w as f32, py / h as f32]).collect();
        crate::geometry::select_connected_foreground(&mut data, req.width, req.height, &norm_seeds);

        let (mut min_x, mut min_y, mut max_x, mut max_y, mut active) = (w as f32, h as f32, 0.0f32, 0.0f32, 0usize);
        for y in 0..h {
            for x in 0..w {
                if data[y * w + x] > 32 {
                    min_x = min_x.min(x as f32); min_y = min_y.min(y as f32);
                    max_x = max_x.max(x as f32); max_y = max_y.max(y as f32);
                    active += 1;
                }
            }
        }

        let bounds_norm = if active > 0 {
            [min_x / w as f32, min_y / h as f32, max_x / w as f32, max_y / h as f32]
        } else { [0.0, 0.0, 1.0, 1.0] };

        Ok(SegmentationResult {
            matte: MatteFrame { pts: req.reference_time, width: req.width, height: req.height, format: MatteFormat::R8Unorm, data, confidence: 0.88 },
            confidence: 0.88,
            bounds_norm,
        })
    }

    fn analytical_propagate_fallback(&self, prev_matte: &MatteFrame, width: u32, height: u32, target_pts: MediaTime) -> MaskResult<(MatteFrame, TrackStatusReport)> {
        let next_data = prev_matte.data.clone();
        let active = next_data.iter().filter(|&&v| v > 32).count();
        let (state, conf) = if active > 0 { (TrackingState::Tracking, 0.85) } else { (TrackingState::Lost, 0.0) };
        Ok((
            MatteFrame { pts: target_pts, width, height, format: MatteFormat::R8Unorm, data: next_data, confidence: conf },
            TrackStatusReport { state, confidence: conf, frame_idx: target_pts.pts as u64, pts: target_pts, diagnostics: None }
        ))
    }
}
