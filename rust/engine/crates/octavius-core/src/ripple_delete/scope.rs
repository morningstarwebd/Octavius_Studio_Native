use std::cmp::Ordering;
use std::collections::HashSet;

use crate::commands::RippleScope;
use crate::model::{Clip, Project, Track};
use super::types::*;

pub fn resolve_scope(
    project: &Project,
    scope: &RippleScope,
    preserve_linked_sync: bool,
) -> ScopeResolution {
    let tracks = sorted_tracks(project);
    let mut explicit_track_ids = Vec::new();
    let mut blocked_track_ids = Vec::new();
    let mut warnings = Vec::new();

    match scope {
        RippleScope::AllUnlocked => {
            for track in tracks {
                if track.locked {
                    blocked_track_ids.push(track.id.clone());
                } else {
                    explicit_track_ids.push(track.id.clone());
                }
            }
        }
        RippleScope::SelectedTracks { trackIds } => {
            let mut requested: Vec<String> = Vec::new();
            for tid in trackIds {
                if !requested.contains(tid) {
                    requested.push(tid.clone());
                }
            }
            for tid in requested {
                match project.tracks.get(&tid) {
                    None => warnings.push(format!("Track {tid} not found — ignored.")),
                    Some(track) if track.locked => {
                        if !blocked_track_ids.contains(&tid) {
                            blocked_track_ids.push(tid.clone());
                        }
                        warnings.push(format!(
                            "Track {} is locked and will not be modified.",
                            track.name
                        ));
                    }
                    Some(_) => explicit_track_ids.push(tid),
                }
            }
        }
    }

    let mut implicit_linked_track_ids = Vec::new();
    if preserve_linked_sync {
        let explicit_set: HashSet<String> = explicit_track_ids.iter().cloned().collect();
        let mut implicit_set: HashSet<String> = HashSet::new();
        for tid in explicit_track_ids.clone() {
            let Some(track) = project.tracks.get(&tid) else {
                continue;
            };
            for cid in &track.clip_ids {
                let Some(clip) = project.clips.get(cid) else {
                    continue;
                };
                if clip.link_group_id.is_none() {
                    continue;
                }
                for lid in get_linked_clip_ids(project, cid) {
                    if lid == *cid {
                        continue;
                    }
                    let Some(linked) = project.clips.get(&lid) else {
                        continue;
                    };
                    let linked_tid = linked.track_id.clone();
                    if explicit_set.contains(&linked_tid) || implicit_set.contains(&linked_tid) {
                        continue;
                    }
                    let Some(linked_track) = project.tracks.get(&linked_tid) else {
                        continue;
                    };
                    if linked_track.locked {
                        if !blocked_track_ids.contains(&linked_tid) {
                            blocked_track_ids.push(linked_tid.clone());
                            warnings.push(format!(
                                "Linked track {} is locked and cannot follow ripple — linked sync will be broken for clips on {}.",
                                linked_track.name, linked_track.name
                            ));
                        }
                        continue;
                    }
                    implicit_set.insert(linked_tid);
                }
            }
        }
        implicit_linked_track_ids = sort_track_ids(project, implicit_set);
        if !implicit_linked_track_ids.is_empty() {
            let names = implicit_linked_track_ids
                .iter()
                .map(|id| {
                    project
                        .tracks
                        .get(id)
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .collect::<Vec<_>>()
                .join(", ");
            warnings.push(format!(
                "Linked tracks {names} will also be modified to preserve A/V sync."
            ));
        }
    }

    let effective_track_ids = explicit_track_ids
        .iter()
        .chain(implicit_linked_track_ids.iter())
        .cloned()
        .collect();
    ScopeResolution {
        explicit_track_ids,
        implicit_linked_track_ids,
        blocked_track_ids,
        effective_track_ids,
        warnings,
    }
}

pub fn sorted_tracks(project: &Project) -> Vec<&Track> {
    let mut tracks: Vec<&Track> = project.tracks.values().collect();
    tracks.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    tracks
}

pub fn sort_track_ids(project: &Project, ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut result: Vec<String> = ids.into_iter().collect();
    result.sort_by(|a, b| {
        let oa = project.tracks.get(a).map(|t| t.order);
        let ob = project.tracks.get(b).map(|t| t.order);
        oa.cmp(&ob).then_with(|| a.cmp(b))
    });
    result
}

pub fn get_linked_clip_ids(project: &Project, clip_id: &str) -> Vec<String> {
    let Some(clip) = project.clips.get(clip_id) else {
        return vec![clip_id.to_string()];
    };
    let Some(group) = &clip.link_group_id else {
        return vec![clip.id.clone()];
    };
    let mut ids: Vec<String> = project
        .clips
        .values()
        .filter(|c| c.link_group_id.as_deref() == Some(group.as_str()))
        .map(|c| c.id.clone())
        .collect();
    ids.sort();
    ids
}

pub fn clips_for_track<'a>(project: &'a Project, track_id: &str) -> Vec<&'a Clip> {
    let mut clips: Vec<&Clip> = project
        .clips
        .values()
        .filter(|c| c.track_id == track_id)
        .collect();
    clips.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    clips
}

