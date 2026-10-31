//! Model-independent backend interface for AI segmentation and temporal video object tracking.
//!
//! Provides extensible trait contracts for point-prompt segmentation (SAM/MobileSAM),
//! interactive box/scribble refinement, and temporal propagation with explicit tracking
//! quality states (Occluded, Lost, Reacquiring, NeedsReview).

use serde::{Deserialize, Serialize};

use crate::error::{MaskError, MaskResult};
use crate::matte::MatteFrame;
use crate::source::SelectionPrompt;
use crate::time::MediaTime;

/// Explicit tracking quality and lifecycle states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrackingState {
    /// Actively tracking with high confidence.
    Tracking,
    /// Low confidence or edge ambiguity; user verification recommended.
    NeedsReview,
    /// Target object is temporarily occluded by foreground elements.
    Occluded,
    /// Target object has left the visible camera frame.
    OutOfFrame,
    /// Tracking lost; object boundary can no longer be determined reliably.
    Lost,
    /// Attempting reacquisition after occlusion or scene cut.
    Reacquiring,
    /// Entire requested temporal window tracked successfully.
    Complete,
    /// Unrecoverable failure (e.g. invalid reference, unsupported format).
    Failed,
}

/// Comprehensive tracking status emitted per frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackStatusReport {
    pub state: TrackingState,
    pub confidence: f32,
    pub frame_idx: u64,
    pub pts: MediaTime,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<String>,
}

/// Hardware and feature capabilities advertised by a segmentation backend.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendCapabilities {
    pub supports_point_prompts: bool,
    pub supports_negative_points: bool,
    pub supports_box_prompts: bool,
    pub supports_scribble_prompts: bool,
    pub supports_text_prompts: bool,
    pub supports_temporal_propagation: bool,
    pub supports_gpu_acceleration: bool,
}

/// An interactive segmentation inference request for a single reference frame.
pub struct SegmentationRequest<'a> {
    pub image_rgba: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub prompts: &'a [SelectionPrompt],
    pub reference_time: MediaTime,
}

/// The output of a successful frame segmentation pass.
pub struct SegmentationResult {
    pub matte: MatteFrame,
    pub confidence: f32,
    pub bounds_norm: [f32; 4],
}

/// Model-independent AI segmentation and video object tracking backend contract.
pub trait SegmentationBackend: Send + Sync {
    /// Unique stable identifier of the backend and model (e.g. `mock:stub`, `onnx:sam2:1.0`).
    fn backend_id(&self) -> &str;

    /// Query backend capability flags.
    fn capabilities(&self) -> BackendCapabilities;

    /// Perform single-frame interactive segmentation based on prompts.
    fn segment_frame(&self, request: &SegmentationRequest) -> MaskResult<SegmentationResult>;

    /// Propagate a reference matte to a subsequent frame with temporal tracking.
    fn propagate_track(
        &self,
        prev_matte: &MatteFrame,
        curr_image_rgba: &[u8],
        width: u32,
        height: u32,
        target_pts: MediaTime,
    ) -> MaskResult<(MatteFrame, TrackStatusReport)>;
}

/// Deterministic mock segmentation backend for unit testing and offline execution.
#[derive(Debug, Default)]
pub struct MockSegmentationBackend {
    pub backend_name: String,
}

impl MockSegmentationBackend {
    pub fn new(name: &str) -> Self {
        Self {
            backend_name: name.to_string(),
        }
    }
}

impl SegmentationBackend for MockSegmentationBackend {
    fn backend_id(&self) -> &str {
        if self.backend_name.is_empty() {
            "mock:default"
        } else {
            &self.backend_name
        }
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            supports_point_prompts: true,
            supports_negative_points: true,
            supports_box_prompts: true,
            supports_scribble_prompts: false,
            supports_text_prompts: false,
            supports_temporal_propagation: true,
            supports_gpu_acceleration: false,
        }
    }

    fn segment_frame(&self, request: &SegmentationRequest) -> MaskResult<SegmentationResult> {
        let (w, h) = (request.width, request.height);
        if w == 0 || h == 0 || request.image_rgba.len() != (w * h * 4) as usize {
            return Err(MaskError::InvalidMatte("invalid image buffer dimensions".into()));
        }

        // Generate synthetic disk matte centered at the first positive point prompt,
        // or center of frame if no prompts supplied.
        let center = request
            .prompts
            .iter()
            .find_map(|p| match p {
                SelectionPrompt::Point { position, polarity } if *polarity == crate::source::PromptPolarity::Positive => {
                    Some([position[0] * w as f32, position[1] * h as f32])
                }
                SelectionPrompt::Box { bounds, .. } => {
                    Some([(bounds[0] + bounds[2] * 0.5) * w as f32, (bounds[1] + bounds[3] * 0.5) * h as f32])
                }
                _ => None,
            })
            .unwrap_or([w as f32 * 0.5, h as f32 * 0.5]);

        let radius = (w.min(h) as f32 * 0.25).max(10.0);
        let mut alpha = vec![0u8; (w * h) as usize];

        for y in 0..h {
            for x in 0..w {
                let dx = x as f32 - center[0];
                let dy = y as f32 - center[1];
                let dist = dx.hypot(dy);
                if dist <= radius {
                    alpha[(y * w + x) as usize] = 255;
                }
            }
        }

        let matte = MatteFrame::from_r8(w, h, request.reference_time, alpha, 1.0)?;
        Ok(SegmentationResult {
            matte,
            confidence: 0.95,
            bounds_norm: [
                (center[0] - radius) / w as f32,
                (center[1] - radius) / h as f32,
                (radius * 2.0) / w as f32,
                (radius * 2.0) / h as f32,
            ],
        })
    }

    fn propagate_track(
        &self,
        prev_matte: &MatteFrame,
        curr_image_rgba: &[u8],
        width: u32,
        height: u32,
        target_pts: MediaTime,
    ) -> MaskResult<(MatteFrame, TrackStatusReport)> {
        if prev_matte.width != width || prev_matte.height != height {
            return Err(MaskError::InvalidMatte("matte dimension mismatch during track propagation".into()));
        }
        if curr_image_rgba.len() != (width * height * 4) as usize {
            return Err(MaskError::InvalidMatte("invalid image buffer dimensions".into()));
        }

        // Mock propagation carries forward the matte with a slight confidence decay
        let data = prev_matte.data.clone();
        let matte = MatteFrame::from_r8(width, height, target_pts, data, 1.0)?;

        let report = TrackStatusReport {
            state: TrackingState::Tracking,
            confidence: 0.90,
            frame_idx: target_pts.pts as u64,
            pts: target_pts,
            diagnostics: Some("mock track step".to_string()),
        };

        Ok((matte, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::PromptPolarity;

    #[test]
    fn test_mock_segmentation_with_point_prompt() {
        let backend = MockSegmentationBackend::new("test:mock");
        let w = 64;
        let h = 64;
        let img = vec![128u8; w * h * 4];
        let prompts = vec![SelectionPrompt::Point {
            position: [0.5, 0.5],
            polarity: PromptPolarity::Positive,
        }];

        let req = SegmentationRequest {
            image_rgba: &img,
            width: w as u32,
            height: h as u32,
            prompts: &prompts,
            reference_time: MediaTime::new(1000, 1, 1000).unwrap(),
        };

        let res = backend.segment_frame(&req).unwrap();
        assert!(res.confidence > 0.9);
        assert_eq!(res.matte.width, 64);
        assert_eq!(res.matte.height, 64);

        // Center pixel should be white (255)
        let idx = 32 * 64 + 32;
        assert_eq!(res.matte.data[idx], 255);
    }
}
