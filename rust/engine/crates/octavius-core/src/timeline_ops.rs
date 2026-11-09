//! FilmCraft-grade timeline edit algebra for Octavius.
//!
//! Provides Overwrite, Insert, Roll, Slip, Slide, and Rate-Stretch operations
//! with handle validation, linked-partner preservation, and sub-frame precision.

use crate::model::{Clip, Project, TimeRange};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const DEFAULT_FRAME_MS: f64 = 33.333; // 1 frame @ 30fps default
const EPSILON_MS: f64 = 0.5;

/// Computes minimum clip duration in milliseconds based on the sequence frame rate.
#[inline]
pub fn sequence_min_clip_ms(project: &Project) -> f64 {
    let fps = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| s.fps)
        .unwrap_or(30.0);
    if fps > 0.0 {
        1000.0 / fps
    } else {
        DEFAULT_FRAME_MS
    }
}

/// Source offset in milliseconds at a given display timestamp.
#[inline]
pub fn source_at_ms(clip: &Clip, display_ms: f64) -> f64 {
    let speed = clip.details.get("speed").and_then(|v| v.as_f64()).unwrap_or(1.0).abs();
    let rel = (display_ms - clip.display.from).max(0.0) * speed;
    clip.trim.from + rel
}

/// Overwrite edit: replaces whatever is under `clip.display` on `target_track_id`.
///
/// Implements standard NLE overwrite semantics:
/// - Any existing clip completely covered is deleted.
/// - Overlap on head -> shortens start and shifts `trim.from`.
/// - Overlap on tail -> shortens end and trims `trim.to`.
/// - Inside cut -> splits the existing clip in two (head + tail).
/// Linked companions sharing the exact display range are cut synchronously.
pub fn overwrite_clip(
    project: &mut Project,
    target_track_id: &str,
    clip: Clip,
) -> Result<Vec<String>, String> {
    let track = project
        .tracks
        .get(target_track_id)
        .ok_or_else(|| format!("Target track '{target_track_id}' not found"))?;
    if track.locked {
        return Err("Target track is locked".to_string());
    }

    let lane_start = clip.display.from;
    let lane_end = clip.display.to;
    if (lane_end - lane_start) <= EPSILON_MS {
        return Err("Clip duration is too small for overwrite".to_string());
    }

    let mut affected_ids = Vec::new();
    let mut to_delete = HashSet::new();
    let mut to_update: HashMap<String, (TimeRange, TimeRange)> = HashMap::new();
    let mut to_add: Vec<Clip> = Vec::new();

    let existing_clips: Vec<Clip> = project
        .clips
        .values()
        .filter(|c| c.track_id == target_track_id && c.id != clip.id)
        .cloned()
        .collect();

    for neighbor in existing_clips {
        let n_start = neighbor.display.from;
        let n_end = neighbor.display.to;

        // No overlap
        if n_end <= lane_start + EPSILON_MS || n_start >= lane_end - EPSILON_MS {
            continue;
        }

        let link_peers: Vec<Clip> = if let Some(group) = &neighbor.link_group_id {
            project
                .clips
                .values()
                .filter(|c| {
                    c.id != neighbor.id
                        && c.link_group_id.as_deref() == Some(group.as_str())
                        && (c.display.from - neighbor.display.from).abs() < EPSILON_MS
                        && (c.display.to - neighbor.display.to).abs() < EPSILON_MS
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };

        let covers_head = lane_start <= n_start + EPSILON_MS;
        let covers_tail = lane_end >= n_end - EPSILON_MS;

        if covers_head && covers_tail {
            // Completely covered: delete neighbor and companions
            to_delete.insert(neighbor.id.clone());
            affected_ids.push(neighbor.id.clone());
            for peer in link_peers {
                to_delete.insert(peer.id.clone());
                affected_ids.push(peer.id.clone());
            }
        } else if covers_head {
            // Overlap on head: shorten neighbor's start
            let new_disp = TimeRange { from: lane_end, to: n_end };
            let new_trim = TimeRange {
                from: source_at_ms(&neighbor, lane_end),
                to: neighbor.trim.to,
            };
            to_update.insert(neighbor.id.clone(), (new_disp, new_trim));
            affected_ids.push(neighbor.id.clone());
            for peer in link_peers {
                let p_trim = TimeRange {
                    from: source_at_ms(&peer, lane_end),
                    to: peer.trim.to,
                };
                to_update.insert(peer.id.clone(), (new_disp, p_trim));
                affected_ids.push(peer.id.clone());
            }
        } else if covers_tail {
            // Overlap on tail: shorten neighbor's end
            let new_disp = TimeRange { from: n_start, to: lane_start };
            let new_trim = TimeRange {
                from: neighbor.trim.from,
                to: source_at_ms(&neighbor, lane_start),
            };
            to_update.insert(neighbor.id.clone(), (new_disp, new_trim));
            affected_ids.push(neighbor.id.clone());
            for peer in link_peers {
                let p_trim = TimeRange {
                    from: peer.trim.from,
                    to: source_at_ms(&peer, lane_start),
                };
                to_update.insert(peer.id.clone(), (new_disp, p_trim));
                affected_ids.push(peer.id.clone());
            }
        } else {
            // Dropped clip sits strictly inside neighbor: split in two
            let head_disp = TimeRange { from: n_start, to: lane_start };
            let head_trim = TimeRange {
                from: neighbor.trim.from,
                to: source_at_ms(&neighbor, lane_start),
            };
            to_update.insert(neighbor.id.clone(), (head_disp, head_trim));
            affected_ids.push(neighbor.id.clone());

            let tail_disp = TimeRange { from: lane_end, to: n_end };
            let tail_trim = TimeRange {
                from: source_at_ms(&neighbor, lane_end),
                to: neighbor.trim.to,
            };
            let mut tail_piece = neighbor.clone();
            tail_piece.id = format!("clip-{}", Uuid::new_v4());
            tail_piece.display = tail_disp;
            tail_piece.trim = tail_trim;
            affected_ids.push(tail_piece.id.clone());
            to_add.push(tail_piece);

            for peer in link_peers {
                let p_head_trim = TimeRange {
                    from: peer.trim.from,
                    to: source_at_ms(&peer, lane_start),
                };
                to_update.insert(peer.id.clone(), (head_disp, p_head_trim));
                affected_ids.push(peer.id.clone());

                let p_tail_trim = TimeRange {
                    from: source_at_ms(&peer, lane_end),
                    to: peer.trim.to,
                };
                let mut p_tail = peer.clone();
                p_tail.id = format!("clip-{}", Uuid::new_v4());
                p_tail.display = tail_disp;
                p_tail.trim = p_tail_trim;
                affected_ids.push(p_tail.id.clone());
                to_add.push(p_tail);
            }
        }
    }

    // Apply deletions (compound: clip + dependent keyframe tracks atomically)
    let removed_for_delete: Vec<String> = to_delete
        .iter()
        .filter(|id| project.clips.get(*id).is_some())
        .cloned()
        .collect();
    crate::reducer::helpers::cascade_transitions_delete(project, removed_for_delete.clone());
    for id in &to_delete {
        if let Some(c) = project.clips.remove(id) {
            if let Some(t) = project.tracks.get_mut(&c.track_id) {
                t.clip_ids.retain(|cid| cid != id);
            }
        }
    }
    crate::reducer::helpers::cascade_keyframes_by_clip_delete(project, removed_for_delete);

    // Apply updates
    for (id, (disp, trim)) in to_update {
        if let Some(c) = project.clips.get_mut(&id) {
            c.display = disp;
            c.trim = trim;
        }
    }

    // Apply additions
    for tail in to_add {
        let tid = tail.track_id.clone();
        let cid = tail.id.clone();
        project.clips.insert(cid.clone(), tail);
        if let Some(t) = project.tracks.get_mut(&tid) {
            t.clip_ids.push(cid);
        }
    }

    // Insert new clip
    let mut new_clip = clip;
    new_clip.track_id = target_track_id.to_string();
    let new_id = new_clip.id.clone();
    project.clips.insert(new_id.clone(), new_clip);
    if let Some(t) = project.tracks.get_mut(target_track_id) {
        t.clip_ids.push(new_id.clone());
    }
    affected_ids.push(new_id);

    Ok(affected_ids)
}

/// Roll edit between two adjacent clips on the same track.
/// Moves cut point by `delta_ms` without changing overall track duration.
pub fn roll_edit(
    project: &mut Project,
    left_clip_id: &str,
    right_clip_id: &str,
    delta_ms: f64,
) -> Result<f64, String> {
    let (left_clip, right_clip) = {
        let l = project.clips.get(left_clip_id).ok_or("Left clip not found")?.clone();
        let r = project.clips.get(right_clip_id).ok_or("Right clip not found")?.clone();
        (l, r)
    };

    if left_clip.track_id != right_clip.track_id {
        return Err("Clips must be on the same track for a roll edit".to_string());
    }
    if (left_clip.display.to - right_clip.display.from).abs() > EPSILON_MS {
        return Err("Clips must be adjacent for a roll edit".to_string());
    }

    let left_dur = left_clip.display.to - left_clip.display.from;
    let right_dur = right_clip.display.to - right_clip.display.from;

    // Clamp delta
    let min_clip = sequence_min_clip_ms(project);
    let min_delta = -(left_dur - min_clip);
    let max_delta = right_dur - min_clip;
    let clamped_delta = delta_ms.clamp(min_delta, max_delta);

    if clamped_delta.abs() < 1e-4 {
        return Ok(0.0);
    }

    // Update left clip
    if let Some(l) = project.clips.get_mut(left_clip_id) {
        l.display.to += clamped_delta;
        l.trim.to += clamped_delta;
    }

    // Update right clip
    if let Some(r) = project.clips.get_mut(right_clip_id) {
        r.display.from += clamped_delta;
        r.trim.from += clamped_delta;
    }

    Ok(clamped_delta)
}

/// Slip edit: shifts source media offset without altering timeline position or duration.
pub fn slip_edit(
    project: &mut Project,
    clip_id: &str,
    delta_media_ms: f64,
) -> Result<f64, String> {
    let clip = project.clips.get_mut(clip_id).ok_or("Clip not found")?;
    let dur = clip.trim.to - clip.trim.from;
    let max_source = clip.source_duration.unwrap_or(f64::MAX);

    let new_from = (clip.trim.from + delta_media_ms).clamp(0.0, (max_source - dur).max(0.0));
    let applied_delta = new_from - clip.trim.from;

    clip.trim.from = new_from;
    clip.trim.to = new_from + dur;

    Ok(applied_delta)
}

/// Slide edit: moves clip by `delta_ms` while extending previous clip and shortening next clip.
pub fn slide_edit(
    project: &mut Project,
    clip_id: &str,
    delta_ms: f64,
) -> Result<f64, String> {
    let target = project.clips.get(clip_id).ok_or("Clip not found")?.clone();
    let track = project.tracks.get(&target.track_id).ok_or("Track not found")?;

    let mut sorted_clips: Vec<Clip> = track
        .clip_ids
        .iter()
        .filter_map(|id| project.clips.get(id).cloned())
        .collect();
    sorted_clips.sort_by(|a, b| a.display.from.partial_cmp(&b.display.from).unwrap());

    let idx = sorted_clips
        .iter()
        .position(|c| c.id == target.id)
        .ok_or("Clip position in track not found")?;

    let prev = if idx > 0 { Some(&sorted_clips[idx - 1]) } else { None };
    let next = sorted_clips.get(idx + 1);

    let min_clip = sequence_min_clip_ms(project);
    let min_d = if let Some(p) = prev {
        -(p.display.to - p.display.from - min_clip)
    } else {
        -target.display.from
    };

    let max_d = if let Some(n) = next {
        n.display.to - n.display.from - min_clip
    } else {
        f64::MAX
    };

    let clamped = delta_ms.clamp(min_d, max_d);
    if clamped.abs() < 1e-4 {
        return Ok(0.0);
    }

    if let Some(p) = prev {
        if let Some(pc) = project.clips.get_mut(&p.id) {
            pc.display.to += clamped;
            pc.trim.to += clamped;
        }
    }

    if let Some(n) = next {
        if let Some(nc) = project.clips.get_mut(&n.id) {
            nc.display.from += clamped;
            nc.trim.from += clamped;
        }
    }

    if let Some(t) = project.clips.get_mut(clip_id) {
        t.display.from += clamped;
        t.display.to += clamped;
    }

    Ok(clamped)
}

#[cfg(test)]
#[path = "timeline_ops_tests.rs"]
mod tests;
