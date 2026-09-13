//! Selectors — pure queries over `EditorProject`, mirroring `engine/selectors.ts`.

use crate::model::*;

pub fn clips_on_track<'a>(project: &'a EditorProject, track_id: &str) -> Vec<&'a Clip> {
    project.clips.iter().filter(|c| c.track_id == track_id).collect()
}

pub fn visible_clips_at<'a>(project: &'a EditorProject, time_ms: f64) -> Vec<&'a Clip> {
    project.clips.iter().filter(|c| c.display.from <= time_ms && time_ms < c.display.to).collect()
}

pub fn selected_clips<'a>(project: &'a EditorProject) -> Vec<&'a Clip> {
    project.clips.iter().filter(|c| project.ui.selected_clip_ids.contains(&c.id)).collect()
}

pub fn linked_group(project: &EditorProject, group_id: &str) -> Vec<String> {
    project.clips.iter().filter(|c| c.link_group_id.as_deref() == Some(group_id)).map(|c| c.id.clone()).collect()
}

pub fn track_by_id<'a>(project: &'a EditorProject, id: &str) -> Option<&'a Track> {
    project.tracks.iter().find(|t| t.id == id)
}

pub fn clip_by_id<'a>(project: &'a EditorProject, id: &str) -> Option<&'a Clip> {
    project.clips.iter().find(|c| c.id == id)
}

pub fn ordered_tracks(project: &EditorProject) -> Vec<&Track> {
    let mut tracks: Vec<&Track> = project.tracks.iter().collect();
    tracks.sort_by_key(|t| t.order);
    tracks
}
