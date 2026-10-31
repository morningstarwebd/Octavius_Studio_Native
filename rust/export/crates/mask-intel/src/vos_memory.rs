//! Video Object Segmentation (VOS) memory bank and temporal attention state.
//!
//! SAM 2.1 Video Architecture Contract:
//! - Up to 7 temporal frame-memory slots (FIFO eviction with keyframe priority).
//! - 16 object pointer tokens for compact temporal representation.
//! - Temporal positional encoding delta calculation (`pointer_tpos`).
//! - Multi-state tracking classification (Tracking, Occluded, NeedsReview, OutOfFrame, Lost).

use std::collections::VecDeque;
use serde::{Deserialize, Serialize};

use crate::backend::{TrackStatusReport, TrackingState};
use crate::error::{MaskError, MaskResult};
use crate::matte::MatteFrame;
use crate::time::MediaTime;

pub const MAX_MEMORY_SLOTS: usize = 7;
pub const MAX_OBJECT_POINTERS: usize = 16;
pub const MEMORY_FEATURE_DIM: usize = 64;

/// One timestamped memory slot stored in the recurrent memory bank.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemorySlot {
    pub pts: MediaTime,
    pub is_user_prompt: bool,
    pub spatial_features: Vec<f32>,
    pub object_pointers: Vec<f32>,
    pub confidence: f32,
    pub area_mass: f32,
    pub centroid: [f32; 2],
}

/// Recurrent VOS memory bank maintaining temporal history across video frames.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VosMemoryBank {
    slots: VecDeque<MemorySlot>,
    total_frames_tracked: u64,
}

impl VosMemoryBank {
    pub fn new() -> Self {
        Self {
            slots: VecDeque::with_capacity(MAX_MEMORY_SLOTS),
            total_frames_tracked: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.total_frames_tracked = 0;
    }

    pub fn slots(&self) -> &VecDeque<MemorySlot> {
        &self.slots
    }

    /// Insert a new frame into the memory bank.
    /// Preserves user-prompted keyframe slots during eviction.
    pub fn insert_frame(&mut self, slot: MemorySlot) {
        if self.slots.len() >= MAX_MEMORY_SLOTS {
            // Find first non-user-prompt slot to evict; if all are prompts, evict oldest
            let evict_idx = self
                .slots
                .iter()
                .position(|s| !s.is_user_prompt)
                .unwrap_or(0);
            self.slots.remove(evict_idx);
        }
        self.slots.push_back(slot);
        self.total_frames_tracked += 1;
    }

    /// Compute temporal distance delta (in microseconds) to all memory slots.
    pub fn temporal_deltas_micros(&self, query_pts: MediaTime) -> Vec<i64> {
        let q_us = query_pts.micros();
        self.slots.iter().map(|s| q_us - s.pts.micros()).collect()
    }

    /// Evaluate current tracking coverage and classify tracking state.
    pub fn evaluate_state(
        &self,
        curr_matte: &MatteFrame,
        curr_image_rgba: &[u8],
        target_pts: MediaTime,
    ) -> MaskResult<TrackStatusReport> {
        let w = curr_matte.width as usize;
        let h = curr_matte.height as usize;
        if curr_matte.data.len() < w * h || curr_image_rgba.len() < w * h * 4 {
            return Err(MaskError::InvalidMatte("Dimension mismatch in state evaluation".into()));
        }

        let mut curr_mass = 0.0f32;
        let mut cx_sum = 0.0f32;
        let mut cy_sum = 0.0f32;
        let mut edge_touches = 0usize;

        for y in 0..h {
            for x in 0..w {
                let a = curr_matte.data[y * w + x] as f32;
                if a > 32.0 {
                    let a_norm = a / 255.0;
                    curr_mass += a_norm;
                    cx_sum += (x as f32) * a_norm;
                    cy_sum += (y as f32) * a_norm;

                    // Frustum boundary check
                    if x == 0 || x == w - 1 || y == 0 || y == h - 1 {
                        edge_touches += 1;
                    }
                }
            }
        }

        if self.slots.is_empty() {
            let state = if curr_mass > 1e-3 {
                TrackingState::Tracking
            } else {
                TrackingState::Lost
            };
            return Ok(TrackStatusReport {
                state,
                confidence: curr_matte.confidence,
                frame_idx: self.total_frames_tracked,
                pts: target_pts,
                diagnostics: None,
            });
        }

        // Compare against reference mass (from the latest user prompt or initial slot)
        let ref_slot = self
            .slots
            .iter()
            .rev()
            .find(|s| s.is_user_prompt)
            .unwrap_or_else(|| self.slots.back().unwrap());

        let ref_mass = ref_slot.area_mass.max(1.0);
        let mass_ratio = curr_mass / ref_mass;

        let curr_centroid = if curr_mass > 0.0 {
            [cx_sum / curr_mass, cy_sum / curr_mass]
        } else {
            [0.0, 0.0]
        };

        let centroid_drift = ((curr_centroid[0] - ref_slot.centroid[0]).powi(2)
            + (curr_centroid[1] - ref_slot.centroid[1]).powi(2))
        .sqrt();

        // State Machine Decision Logic
        let (state, confidence) = if curr_mass <= 1e-3 {
            // Check if centroid was approaching frustum edge before disappearing
            if edge_touches > 0 || ref_slot.centroid[0] < 5.0 || ref_slot.centroid[0] > (w - 5) as f32 {
                (TrackingState::OutOfFrame, 0.20)
            } else {
                (TrackingState::Lost, 0.05)
            }
        } else if mass_ratio < 0.15 {
            // Sudden mass drop while some pixels remain: Occlusion
            (TrackingState::Occluded, 0.35)
        } else if mass_ratio < 0.45 || centroid_drift > (w.min(h) as f32 * 0.4) {
            // Significant deformation or large jump: NeedsReview
            (TrackingState::NeedsReview, 0.60)
        } else {
            // Healthy tracking
            (TrackingState::Tracking, (0.85 + (mass_ratio.min(1.0) * 0.12)).min(0.98))
        };

        Ok(TrackStatusReport {
            state,
            confidence,
            frame_idx: self.total_frames_tracked,
            pts: target_pts,
            diagnostics: if state != TrackingState::Tracking {
                Some(format!("mass_ratio: {:.2}, drift: {:.1}px, touches: {}", mass_ratio, centroid_drift, edge_touches))
            } else {
                None
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ms: i64) -> MediaTime {
        MediaTime::new(ms, 1, 1000).unwrap()
    }

    #[test]
    fn test_memory_bank_slot_capacity_and_keyframe_preservation() {
        let mut bank = VosMemoryBank::new();

        // Insert 7 slots, slot 0 is a user prompt
        for i in 0..7 {
            bank.insert_frame(MemorySlot {
                pts: t(i * 40),
                is_user_prompt: i == 0,
                spatial_features: vec![0.0; MEMORY_FEATURE_DIM],
                object_pointers: vec![0.0; MAX_OBJECT_POINTERS],
                confidence: 0.9,
                area_mass: 1000.0,
                centroid: [50.0, 50.0],
            });
        }
        assert_eq!(bank.len(), 7);

        // Insert 8th slot: should evict slot 1 (first non-prompt), keeping slot 0
        bank.insert_frame(MemorySlot {
            pts: t(280),
            is_user_prompt: false,
            spatial_features: vec![0.0; MEMORY_FEATURE_DIM],
            object_pointers: vec![0.0; MAX_OBJECT_POINTERS],
            confidence: 0.9,
            area_mass: 1000.0,
            centroid: [50.0, 50.0],
        });

        assert_eq!(bank.len(), 7);
        // Slot 0 (pts 0) must still exist
        assert!(bank.slots().iter().any(|s| s.pts.micros() == 0 && s.is_user_prompt));
        // Slot 1 (pts 40) was evicted
        assert!(!bank.slots().iter().any(|s| s.pts.micros() == 40_000));
    }

    #[test]
    fn test_tracking_state_machine_transitions() {
        let mut bank = VosMemoryBank::new();
        bank.insert_frame(MemorySlot {
            pts: t(0),
            is_user_prompt: true,
            spatial_features: vec![0.0; MEMORY_FEATURE_DIM],
            object_pointers: vec![0.0; MAX_OBJECT_POINTERS],
            confidence: 0.95,
            area_mass: 400.0,
            centroid: [32.0, 32.0],
        });

        let dummy_rgba = vec![128u8; 64 * 64 * 4];

        // 1. Full tracking: 400 pixels
        let mut full_data = vec![0u8; 64 * 64];
        for y in 20..40 {
            for x in 20..40 {
                full_data[y * 64 + x] = 255;
            }
        }
        let full_matte = MatteFrame::from_r8(64, 64, t(33), full_data, 0.9).unwrap();
        let rep1 = bank.evaluate_state(&full_matte, &dummy_rgba, t(33)).unwrap();
        assert_eq!(rep1.state, TrackingState::Tracking);

        // 2. Occlusion: only 20 pixels left (mass ratio < 0.15)
        let mut occ_data = vec![0u8; 64 * 64];
        for x in 20..30 {
            occ_data[20 * 64 + x] = 255;
        }
        let occ_matte = MatteFrame::from_r8(64, 64, t(66), occ_data, 0.5).unwrap();
        let rep2 = bank.evaluate_state(&occ_matte, &dummy_rgba, t(66)).unwrap();
        assert_eq!(rep2.state, TrackingState::Occluded);

        // 3. Complete disappearance: Lost
        let empty_matte = MatteFrame::from_r8(64, 64, t(99), vec![0u8; 64 * 64], 0.0).unwrap();
        let rep3 = bank.evaluate_state(&empty_matte, &dummy_rgba, t(99)).unwrap();
        assert_eq!(rep3.state, TrackingState::Lost);
    }
}
