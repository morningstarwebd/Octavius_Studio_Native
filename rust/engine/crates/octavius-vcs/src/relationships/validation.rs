//! Relationship closure and referential integrity validation conforming to §7.6 and Invariant I4.

use octavius_core::model::Project;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum RelationshipValidationError {
    #[error("OrphanedClip: Clip '{clip_id}' references non-existent track '{track_id}'")]
    OrphanedClip { clip_id: String, track_id: String },

    #[error("DanglingClipReference: Track '{track_id}' references non-existent clip '{clip_id}'")]
    DanglingClipReference { track_id: String, clip_id: String },

    #[error("DuplicateClipMembership: Clip '{clip_id}' is referenced by multiple tracks: {track_ids:?}")]
    DuplicateClipMembership { clip_id: String, track_ids: Vec<String> },

    #[error("DualProjectionMismatch: Clip '{clip_id}' declares track_id '{clip_track_id}', but is placed in '{owning_track_id}.clip_ids'")]
    DualProjectionMismatch { clip_id: String, clip_track_id: String, owning_track_id: String },

    #[error("DanglingTrackReference: Sequence '{sequence_id}' references non-existent track '{track_id}'")]
    DanglingTrackReference { sequence_id: String, track_id: String },

    #[error("DanglingRootSequence: Project root_sequence_id '{sequence_id}' does not exist")]
    DanglingRootSequence { sequence_id: String },

    #[error("DanglingTransitionClip: Transition '{transition_id}' references non-existent clip '{clip_id}'")]
    DanglingTransitionClip { transition_id: String, clip_id: String },

    #[error("DanglingPairedTrack: Track '{track_id}' pairs with non-existent track '{paired_track_id}'")]
    DanglingPairedTrack { track_id: String, paired_track_id: String },

    #[error("DanglingMarkerClip: TimelineMarker '{marker_id}' references non-existent clip '{clip_id}'")]
    DanglingMarkerClip { marker_id: String, clip_id: String },

    #[error("DanglingFolderReference: UploadedFile '{upload_id}' references non-existent folder '{folder_id}'")]
    DanglingFolderReference { upload_id: String, folder_id: String },

    #[error("DanglingKeyframeClip: keyframes_by_clip contains key '{clip_id}' which does not exist in project.clips")]
    DanglingKeyframeClip { clip_id: String },
}

/// Validates complete referential integrity and relationship closure across a Project.
/// Never mutates or silently repairs data; fails closed on any broken internal reference.
pub fn validate_project_relationships(project: &Project) -> Result<(), RelationshipValidationError> {
    // 1. Root sequence closure
    if !project.sequences.is_empty() && !project.sequences.contains_key(&project.root_sequence_id) {
        return Err(RelationshipValidationError::DanglingRootSequence {
            sequence_id: project.root_sequence_id.clone(),
        });
    }

    // 2. Sequence -> Track closure
    for (seq_id, seq) in &project.sequences {
        for track_id in &seq.track_ids {
            if !project.tracks.contains_key(track_id) {
                return Err(RelationshipValidationError::DanglingTrackReference {
                    sequence_id: seq_id.clone(),
                    track_id: track_id.clone(),
                });
            }
        }
    }

    // 3. Track -> Clip membership & single parent check
    let mut clip_to_tracks: HashMap<&str, Vec<&str>> = HashMap::new();
    for (track_id, track) in &project.tracks {
        if let Some(ref paired_id) = track.paired_track_id {
            if !project.tracks.contains_key(paired_id) {
                return Err(RelationshipValidationError::DanglingPairedTrack {
                    track_id: track_id.clone(),
                    paired_track_id: paired_id.clone(),
                });
            }
        }
        for clip_id in &track.clip_ids {
            if !project.clips.contains_key(clip_id) {
                return Err(RelationshipValidationError::DanglingClipReference {
                    track_id: track_id.clone(),
                    clip_id: clip_id.clone(),
                });
            }
            clip_to_tracks.entry(clip_id.as_str()).or_default().push(track_id.as_str());
        }
    }

    for (clip_id, track_ids) in clip_to_tracks {
        if track_ids.len() > 1 {
            return Err(RelationshipValidationError::DuplicateClipMembership {
                clip_id: clip_id.to_string(),
                track_ids: track_ids.into_iter().map(String::from).collect(),
            });
        }
    }

    // 4. Clip -> Track ownership and dual projection agreement
    for (clip_id, clip) in &project.clips {
        let owning_track = match project.tracks.get(&clip.track_id) {
            Some(t) => t,
            None => {
                return Err(RelationshipValidationError::OrphanedClip {
                    clip_id: clip_id.clone(),
                    track_id: clip.track_id.clone(),
                });
            }
        };

        if !owning_track.clip_ids.contains(clip_id) {
            return Err(RelationshipValidationError::DualProjectionMismatch {
                clip_id: clip_id.clone(),
                clip_track_id: clip.track_id.clone(),
                owning_track_id: owning_track.id.clone(),
            });
        }
    }

    // 5. Keyframes closure
    for clip_id in project.keyframes_by_clip.keys() {
        if !project.clips.contains_key(clip_id) {
            return Err(RelationshipValidationError::DanglingKeyframeClip {
                clip_id: clip_id.clone(),
            });
        }
    }

    // 6. Transition -> Clip closure
    for (trans_id, trans) in &project.transitions {
        if !project.clips.contains_key(&trans.outgoing_clip_id) {
            return Err(RelationshipValidationError::DanglingTransitionClip {
                transition_id: trans_id.clone(),
                clip_id: trans.outgoing_clip_id.clone(),
            });
        }
        if let Some(ref in_id) = trans.incoming_clip_id {
            if !project.clips.contains_key(in_id) {
                return Err(RelationshipValidationError::DanglingTransitionClip {
                    transition_id: trans_id.clone(),
                    clip_id: in_id.clone(),
                });
            }
        }
    }

    // 7. TimelineMarker -> Clip closure
    for marker in &project.timeline_markers {
        if let Some(ref clip_id) = marker.clip_id {
            if !project.clips.contains_key(clip_id) {
                return Err(RelationshipValidationError::DanglingMarkerClip {
                    marker_id: marker.id.clone(),
                    clip_id: clip_id.clone(),
                });
            }
        }
    }

    // 8. UploadedFile -> Folder closure
    let folder_ids: HashSet<&str> = project.folders.iter().map(|f| f.id.as_str()).collect();
    for upload in &project.uploads {
        if let Some(ref folder_id) = upload.folder_id {
            if !folder_ids.contains(folder_id.as_str()) {
                return Err(RelationshipValidationError::DanglingFolderReference {
                    upload_id: upload.id.clone(),
                    folder_id: folder_id.clone(),
                });
            }
        }
    }

    Ok(())
}
