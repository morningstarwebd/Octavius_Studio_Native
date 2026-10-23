use crate::dispatch::Store;
use crate::timeline::TimelineMetrics;
use octavius_core::commands::{
    add_clip, add_marker, add_track, clone_clip, delete_clips, link_clips, move_clip,
    remove_marker, remove_track, remove_transition, ripple_delete, set_mark_in, set_mark_out,
    set_playhead, set_selection, set_tool, set_zoom, split_clip, trim_clip_edge, unlink_clips,
    unmerge_clip, update_marker, update_track, RippleScope, TrimEdge, TrimRecovery,
};
use octavius_core::model::{
    ActiveTool, Clip, ClipType, MarkerColor, TimeRange, TimelineMarker, Track, TrackGroup,
    TrackType,
};
use octavius_core::ripple_delete::{plan_ripple_delete, ripple_plan_has_change, RippleOperation};
use octavius_core::selectors::{
    select_clip_at_playhead, select_fps, select_ordered_tracks, select_track_clips,
};
use octavius_core::time::js_round;
use serde::{Deserialize, Serialize};
use super::*;

// ---------------------------------------------------------------------------
// Snap engine port (`engine/subsystems/snap-engine.ts`)
// ---------------------------------------------------------------------------

/// Magnetic pull starts at this pixel distance from a boundary.
pub const MAGNETIC_THRESHOLD_PX: f64 = 20.0;
/// Within this distance, position hard-locks to the boundary.
pub const LOCK_THRESHOLD_PX: f64 = 2.0;
/// While locked, must pull beyond this distance to unlock (hysteresis).
pub const UNLOCK_THRESHOLD_PX: f64 = 6.0;
/// Default snap threshold for non-magnetic snapping (legacy).
pub const SNAP_THRESHOLD_PX: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapPointType {
    ClipStart,
    ClipEnd,
    Playhead,
    Grid,
}

#[derive(Debug, Clone)]
pub struct SnapPoint {
    pub position: f64,
    pub kind: SnapPointType,
    pub clip_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SnapResult {
    pub position: f64,
    pub snapped: bool,
    pub snap_type: Option<SnapPointType>,
}

#[derive(Debug, Clone)]
pub struct MagneticSnapResult {
    pub position: f64,
    pub in_magnetic_zone: bool,
    pub locked: bool,
    pub snap_edge: Option<f64>,
    pub snap_edge_type: Option<TrimEdge>,
    pub boundary_clip_id: Option<String>,
}

/// TS `SnapEngine` singleton, adapted: store state is passed in (clips,
/// playhead, fps) instead of read from `engineStore`.
#[derive(Debug, Clone)]
pub struct SnapEngine {
    pub enabled: bool,
    pub snap_to_grid: bool,
    pub snap_to_playhead: bool,
    pub snap_to_clips: bool,
    pub(crate) locked_edge: Option<f64>,
    pub(crate) locked_clip_id: Option<String>,
    pub(crate) locked_edge_is_start: bool,
    pub(crate) has_lock: bool,
}

impl Default for SnapEngine {
    fn default() -> Self {
        Self {
            enabled: true,
            snap_to_grid: true,
            snap_to_playhead: true,
            snap_to_clips: true,
            locked_edge: None,
            locked_clip_id: None,
            locked_edge_is_start: true,
            has_lock: false,
        }
    }
}

impl SnapEngine {
    pub fn clear_lock(&mut self) {
        self.locked_edge = None;
        self.locked_clip_id = None;
        self.has_lock = false;
    }

    fn same_track<'a>(&self, clips: &'a [Clip], track_id: &str, exclude: &str) -> Vec<&'a Clip> {
        clips
            .iter()
            .filter(|c| c.track_id == track_id && c.id != exclude)
            .collect()
    }

    pub fn get_snap_points(
        &self,
        clips: &[Clip],
        playhead_ms: f64,
        exclude_clip_id: &str,
    ) -> Vec<SnapPoint> {
        let mut points = Vec::new();
        if self.snap_to_playhead {
            points.push(SnapPoint {
                position: playhead_ms,
                kind: SnapPointType::Playhead,
                clip_id: None,
            });
        }
        if self.snap_to_clips {
            for clip in clips {
                if clip.id == exclude_clip_id {
                    continue;
                }
                points.push(SnapPoint {
                    position: clip.display.from,
                    kind: SnapPointType::ClipStart,
                    clip_id: Some(clip.id.clone()),
                });
                points.push(SnapPoint {
                    position: clip.display.to,
                    kind: SnapPointType::ClipEnd,
                    clip_id: Some(clip.id.clone()),
                });
            }
        }
        points
    }

    /// TS `clampToCollision`: push out of same-track overlaps to the nearest
    /// non-overlapping position; floor at 0.
    pub fn clamp_to_collision(
        &self,
        desired_ms: f64,
        clip_duration_ms: f64,
        track_id: &str,
        clips: &[Clip],
        exclude_clip_id: &str,
    ) -> f64 {
        let mut pos = desired_ms;
        for c in self.same_track(clips, track_id, exclude_clip_id) {
            let would_overlap = pos < c.display.to && pos + clip_duration_ms > c.display.from;
            if !would_overlap {
                continue;
            }
            let push_right = c.display.to;
            let push_left = c.display.from - clip_duration_ms;
            if (pos - push_right).abs() <= (pos - push_left).abs() {
                pos = pos.max(push_right);
            } else {
                pos = pos.min(push_left);
            }
        }
        pos.max(0.0)
    }

    /// TS `magneticSnap` steps 1–5: collision clamp is applied as the final
    /// step so the position can never cross a boundary.
    pub fn magnetic_snap(
        &mut self,
        desired_ms: f64,
        clip_duration_ms: f64,
        pixels_per_ms: f64,
        exclude_clip_id: &str,
        track_id: &str,
        clips: &[Clip],
        playhead_ms: f64,
    ) -> MagneticSnapResult {
        let no_snap = MagneticSnapResult {
            position: desired_ms,
            in_magnetic_zone: false,
            locked: false,
            snap_edge: None,
            snap_edge_type: None,
            boundary_clip_id: None,
        };
        if !self.enabled {
            self.clear_lock();
            return no_snap;
        }
        let ppm = pixels_per_ms.max(1e-9);
        let magnetic_ms = MAGNETIC_THRESHOLD_PX / ppm;
        let lock_ms = LOCK_THRESHOLD_PX / ppm;
        let unlock_ms = UNLOCK_THRESHOLD_PX / ppm;

        let my_edges = [
            (desired_ms, TrimEdge::Left),
            (desired_ms + clip_duration_ms, TrimEdge::Right),
        ];
        let mut nearest: Option<(f64, f64, TrimEdge, Option<String>)> = None;
        for clip in self.same_track(clips, track_id, exclude_clip_id) {
            for edge in my_edges {
                for b in [
                    (clip.display.from, Some(clip.id.clone())),
                    (clip.display.to, Some(clip.id.clone())),
                ] {
                    let dist = (edge.0 - b.0).abs();
                    if nearest.as_ref().map_or(true, |n| dist < n.1) {
                        nearest = Some((b.0, dist, edge.1, b.1));
                    }
                }
            }
        }
        if self.snap_to_playhead {
            for edge in my_edges {
                let dist = (edge.0 - playhead_ms).abs();
                if nearest.as_ref().map_or(true, |n| dist < n.1) {
                    nearest = Some((playhead_ms, dist, edge.1, None));
                }
            }
        }

        // Hysteresis maintenance when no boundary is in range.
        let locked_pos = |is_start: bool, dur: f64, edge: f64| {
            if is_start {
                edge
            } else {
                edge - dur
            }
        };
        let in_range = match nearest.as_ref() {
            Some((_, dist, _, _)) => *dist <= magnetic_ms,
            None => false,
        };
        if !in_range {
            if self.has_lock {
                let edge = self.locked_edge.unwrap_or(desired_ms);
                let cur = if self.locked_edge_is_start {
                    desired_ms
                } else {
                    desired_ms + clip_duration_ms
                };
                if (cur - edge).abs() <= unlock_ms {
                    let p = self.clamp_to_collision(
                        locked_pos(self.locked_edge_is_start, clip_duration_ms, edge),
                        clip_duration_ms,
                        track_id,
                        clips,
                        exclude_clip_id,
                    );
                    return MagneticSnapResult {
                        position: p,
                        in_magnetic_zone: true,
                        locked: true,
                        snap_edge: Some(edge),
                        snap_edge_type: Some(if self.locked_edge_is_start {
                            TrimEdge::Left
                        } else {
                            TrimEdge::Right
                        }),
                        boundary_clip_id: self.locked_clip_id.clone(),
                    };
                }
                self.clear_lock();
            }
            let p = self.clamp_to_collision(
                desired_ms,
                clip_duration_ms,
                track_id,
                clips,
                exclude_clip_id,
            );
            return MagneticSnapResult {
                position: p,
                ..no_snap
            };
        }
        let (boundary, nearest_dist, edge_type, clip_id) =
            nearest
                .clone()
                .unwrap_or((desired_ms, f64::INFINITY, TrimEdge::Left, None));

        if self.has_lock {
            let edge = self.locked_edge.unwrap_or(boundary);
            let cur = if self.locked_edge_is_start {
                desired_ms
            } else {
                desired_ms + clip_duration_ms
            };
            if (cur - edge).abs() > unlock_ms {
                self.clear_lock();
            } else {
                let p = self.clamp_to_collision(
                    locked_pos(self.locked_edge_is_start, clip_duration_ms, edge),
                    clip_duration_ms,
                    track_id,
                    clips,
                    exclude_clip_id,
                );
                return MagneticSnapResult {
                    position: p,
                    in_magnetic_zone: true,
                    locked: true,
                    snap_edge: Some(edge),
                    snap_edge_type: Some(if self.locked_edge_is_start {
                        TrimEdge::Left
                    } else {
                        TrimEdge::Right
                    }),
                    boundary_clip_id: self.locked_clip_id.clone(),
                };
            }
        }

        if nearest_dist <= lock_ms {
            self.locked_edge = Some(boundary);
            self.locked_clip_id = clip_id.clone();
            self.locked_edge_is_start = edge_type == TrimEdge::Left;
            self.has_lock = true;
            let locked = locked_pos(self.locked_edge_is_start, clip_duration_ms, boundary);
            let p =
                self.clamp_to_collision(locked, clip_duration_ms, track_id, clips, exclude_clip_id);
            return MagneticSnapResult {
                position: p,
                in_magnetic_zone: true,
                locked: true,
                snap_edge: Some(boundary),
                snap_edge_type: Some(edge_type),
                boundary_clip_id: clip_id,
            };
        }

        // Magnetic pull, quadratic falloff, then collision clamp.
        let dist = nearest_dist;
        let t = (dist / magnetic_ms).min(1.0);
        let force = (1.0 - t) * (1.0 - t);
        let moving_edge = if edge_type == TrimEdge::Left {
            desired_ms
        } else {
            desired_ms + clip_duration_ms
        };
        let pulled_edge = moving_edge + (boundary - moving_edge) * force;
        let pulled = if edge_type == TrimEdge::Left {
            pulled_edge
        } else {
            pulled_edge - clip_duration_ms
        };
        let p = self.clamp_to_collision(pulled, clip_duration_ms, track_id, clips, exclude_clip_id);
        MagneticSnapResult {
            position: p,
            in_magnetic_zone: true,
            locked: false,
            snap_edge: Some(boundary),
            snap_edge_type: Some(edge_type),
            boundary_clip_id: clip_id,
        }
    }

    /// TS legacy `snap`: clip edges/playhead within 8px, else frame grid.
    pub fn snap(
        &self,
        position: f64,
        pixels_per_ms: f64,
        exclude_clip_id: &str,
        clips: &[Clip],
        playhead_ms: f64,
        fps: f64,
    ) -> SnapResult {
        if !self.enabled {
            return SnapResult {
                position,
                snapped: false,
                snap_type: None,
            };
        }
        let threshold = SNAP_THRESHOLD_PX / pixels_per_ms.max(1e-9);
        for point in self.get_snap_points(clips, playhead_ms, exclude_clip_id) {
            if (position - point.position).abs() <= threshold {
                return SnapResult {
                    position: point.position,
                    snapped: true,
                    snap_type: Some(point.kind),
                };
            }
        }
        if self.snap_to_grid {
            let frame_ms = 1000.0 / fps.max(1.0);
            let grid = frame_ms * 5.0;
            let snapped = js_round(position / grid) * grid;
            if (position - snapped).abs() <= threshold {
                return SnapResult {
                    position: snapped,
                    snapped: true,
                    snap_type: Some(SnapPointType::Grid),
                };
            }
        }
        SnapResult {
            position,
            snapped: false,
            snap_type: None,
        }
    }
}

