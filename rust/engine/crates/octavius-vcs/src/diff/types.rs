//! Diff data types and report structures (§10.1, §12).

use crate::objects::DiffSummary;
use octavius_core::model::{Clip, TimeRange};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "detail")]
pub enum ClipChangeDetail {
    Moved {
        old_start_ms: f64,
        new_start_ms: f64,
        delta_ms: f64,
    },
    Trimmed {
        old_trim: TimeRange,
        new_trim: TimeRange,
    },
    DurationChanged {
        old_duration_ms: f64,
        new_duration_ms: f64,
    },
    TrackChanged {
        old_track_id: String,
        new_track_id: String,
    },
    VolumeChanged {
        old_volume: f64,
        new_volume: f64,
    },
    TransformModified {
        properties: Vec<String>,
    },
    EffectsModified {
        added: Vec<String>,
        removed: Vec<String>,
        modified: Vec<String>,
    },
    KeyframesModified {
        count_delta: i64,
    },
    DetailsModified {
        keys: Vec<String>,
    },
    RotoscopeMatteModified {
        old_set: Option<String>,
        new_set: Option<String>,
        old_version: Option<u64>,
        new_version: Option<u64>,
        old_quality: Option<String>,
        new_quality: Option<String>,
    },
    AssetReferenceChanged {
        old_asset_id: Option<String>,
        new_asset_id: Option<String>,
    },
    LinkGroupChanged {
        old_link_group_id: Option<String>,
        new_link_group_id: Option<String>,
    },
    AudioEffectsModified {
        added: Vec<String>,
        removed: Vec<String>,
        modified: Vec<String>,
    },
    KeyframeCurvesModified {
        properties: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClipDiffItem {
    pub clip_id: String,
    pub clip_name: String,
    pub track_id: String,
    pub change_type: ChangeType,
    pub changes: Vec<ClipChangeDetail>,
    pub before: Option<Clip>,
    pub after: Option<Clip>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChangeType {
    Added,
    Deleted,
    Modified,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackDiffItem {
    pub track_id: String,
    pub track_name: String,
    pub change_type: ChangeType,
    pub modified_properties: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransitionDiffItem {
    pub transition_id: String,
    pub transition_kind: String,
    pub change_type: ChangeType,
    pub incoming_clip_id: Option<String>,
    pub outgoing_clip_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MarkerDiffItem {
    pub marker_id: String,
    pub label: String,
    pub change_type: ChangeType,
    pub time_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaptionDiffItem {
    pub caption_id: String,
    pub change_type: ChangeType,
    pub text_before: Option<String>,
    pub text_after: Option<String>,
    pub time_before: Option<(f64, f64)>,
    pub time_after: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyframeDiffItem {
    pub clip_id: String,
    pub property: String,
    pub change_type: ChangeType,
    pub keyframes_before_count: usize,
    pub keyframes_after_count: usize,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DependencyDiffItem {
    pub source_entity: String,
    pub target_entity: String,
    pub relationship: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SemanticDiffReport {
    pub summary: DiffSummary,
    pub clip_diffs: Vec<ClipDiffItem>,
    pub track_diffs: Vec<TrackDiffItem>,
    pub transition_diffs: Vec<TransitionDiffItem>,
    pub marker_diffs: Vec<MarkerDiffItem>,
    pub caption_diffs: Vec<CaptionDiffItem>,
    pub keyframe_diffs: Vec<KeyframeDiffItem>,
    pub dependency_diffs: Vec<DependencyDiffItem>,
    pub project_name_changed: Option<(String, String)>,
    pub media_assets_added: Vec<String>,
    pub media_assets_removed: Vec<String>,
    pub grading_modified: bool,
    pub raw_json_differences: Option<Vec<String>>,
}

pub fn extract_caption_time(val: &serde_json::Value) -> Option<(f64, f64)> {
    let from = val.get("from").or_else(|| val.get("startTime")).and_then(|v| v.as_f64())?;
    let to = val.get("to").or_else(|| val.get("endTime")).and_then(|v| v.as_f64())?;
    Some((from, to))
}
