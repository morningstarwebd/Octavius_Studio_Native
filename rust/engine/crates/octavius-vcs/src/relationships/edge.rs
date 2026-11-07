//! First-class typed relationship edge model and extraction conforming to §7.1, §7.2, and §C4.

use octavius_core::model::Project;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeKind {
    SequenceContainsTrack,
    TrackContainsClip,
    ClipUsesAsset,
    ClipHasKeyframeTrack,
    TransitionJoinsClip,
    TrackPairedWith,
    ClipRotoscopeSource,
    MarkerBelongsToClip,
    UploadBelongsToFolder,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EdgeKey {
    pub kind: EdgeKind,
    pub from_id: String,
    pub to_id: String,
}

impl EdgeKey {
    pub fn new(kind: EdgeKind, from_id: impl Into<String>, to_id: impl Into<String>) -> Self {
        Self {
            kind,
            from_id: from_id.into(),
            to_id: to_id.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipEdge {
    pub key: EdgeKey,
    pub order: Option<u32>,
}

impl RelationshipEdge {
    pub fn ordered(kind: EdgeKind, from_id: impl Into<String>, to_id: impl Into<String>, order: u32) -> Self {
        Self {
            key: EdgeKey::new(kind, from_id, to_id),
            order: Some(order),
        }
    }

    pub fn unordered(kind: EdgeKind, from_id: impl Into<String>, to_id: impl Into<String>) -> Self {
        Self {
            key: EdgeKey::new(kind, from_id, to_id),
            order: None,
        }
    }
}

/// Extracts all explicit relationship edges currently active in a Project model.
pub fn extract_project_edges(project: &Project) -> Vec<RelationshipEdge> {
    let mut edges = Vec::new();

    // 1. Sequence -> Track (Authoritative: sequence.track_ids, Ordered)
    for (seq_id, seq) in &project.sequences {
        for (idx, track_id) in seq.track_ids.iter().enumerate() {
            edges.push(RelationshipEdge::ordered(
                EdgeKind::SequenceContainsTrack,
                seq_id,
                track_id,
                idx as u32,
            ));
        }
    }

    // 2. Track -> Clip (Authoritative: track.clip_ids, Ordered)
    for (track_id, track) in &project.tracks {
        for (idx, clip_id) in track.clip_ids.iter().enumerate() {
            edges.push(RelationshipEdge::ordered(
                EdgeKind::TrackContainsClip,
                track_id,
                clip_id,
                idx as u32,
            ));
        }
        if let Some(ref paired_id) = track.paired_track_id {
            edges.push(RelationshipEdge::unordered(
                EdgeKind::TrackPairedWith,
                track_id,
                paired_id,
            ));
        }
    }

    // 3. Clip relationships (Asset, Rotoscope, Keyframe tracks)
    for (clip_id, clip) in &project.clips {
        if let Some(ref asset_id) = clip.asset_id {
            edges.push(RelationshipEdge::unordered(
                EdgeKind::ClipUsesAsset,
                clip_id,
                asset_id,
            ));
        }
        if let Some(ref roto_track_id) = clip.rotoscope_source_track_id {
            edges.push(RelationshipEdge::unordered(
                EdgeKind::ClipRotoscopeSource,
                clip_id,
                roto_track_id,
            ));
        }
    }

    // 4. Clip -> Keyframe Tracks (from keyframes_by_clip)
    for (clip_id, tracks_val) in &project.keyframes_by_clip {
        if let Some(tracks_obj) = tracks_val.as_object() {
            for prop_path in tracks_obj.keys() {
                edges.push(RelationshipEdge::unordered(
                    EdgeKind::ClipHasKeyframeTrack,
                    clip_id,
                    prop_path,
                ));
            }
        }
    }

    // 5. Transition -> Clip
    for (trans_id, trans) in &project.transitions {
        edges.push(RelationshipEdge::ordered(
            EdgeKind::TransitionJoinsClip,
            trans_id,
            &trans.outgoing_clip_id,
            0,
        ));
        if let Some(ref in_id) = trans.incoming_clip_id {
            edges.push(RelationshipEdge::ordered(
                EdgeKind::TransitionJoinsClip,
                trans_id,
                in_id,
                1,
            ));
        }
    }

    // 6. TimelineMarker -> Clip
    for marker in &project.timeline_markers {
        if let Some(ref clip_id) = marker.clip_id {
            edges.push(RelationshipEdge::unordered(
                EdgeKind::MarkerBelongsToClip,
                &marker.id,
                clip_id,
            ));
        }
    }

    // 7. UploadedFile -> Folder
    for upload in &project.uploads {
        if let Some(ref folder_id) = upload.folder_id {
            edges.push(RelationshipEdge::unordered(
                EdgeKind::UploadBelongsToFolder,
                &upload.id,
                folder_id,
            ));
        }
    }

    edges
}
