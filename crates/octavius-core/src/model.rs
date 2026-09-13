//! Project data model — Rust port of `engine-core.ts` domain types.
//! Mirrors the TS `Project` / `Clip` / `Track` shapes, but as Rust structs
//! with serde support for .octproj persistence.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorProject {
    pub meta: ProjectMeta,
    #[serde(default)]
    pub sequences: Vec<Sequence>,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub clips: Vec<Clip>,
    #[serde(default)]
    pub transitions: Vec<Transition>,
    /// `keyframesByClip[clipId][property] = KeyframeTrack` — canonical names
    /// (`opacity`, `x`, `effect.{id}.{param}` etc.) per `protocol::snapshot::canonical`.
    #[serde(default)]
    pub keyframes_by_clip: HashMap<String, HashMap<String, KeyframeTrack>>,
    #[serde(default)]
    pub fonts: Vec<FontEntry>,
    #[serde(default)]
    pub global_grading: GlobalGrading,
    #[serde(default)]
    pub ui: UiState,
    /// Media uploads / asset refs (see `octavius-media` crate for resolution).
    #[serde(default)]
    pub uploads: Vec<UploadEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub background: String,
    #[serde(default = "default_version")]
    pub version: u32,
}

fn default_version() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sequence {
    pub id: String,
    pub name: String,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TrackType {
    Video,
    Audio,
    Text,
    Caption,
    Overlay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    #[serde(rename = "type")]
    pub track_type: TrackType,
    pub order: u32,
    pub name: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub paired_track_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ClipType {
    Video,
    Audio,
    Image,
    Text,
    Caption,
    #[serde(rename = "motion-graphic")]
    MotionGraphic,
    Shape,
    Overlay,
    Adjustment,
    #[serde(alias = "color-matte")]
    Colormatte,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    #[serde(rename = "type")]
    pub clip_type: ClipType,
    pub track_id: String,
    pub display: TimeRange,
    pub trim: TimeRange,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub details: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub applied_effects: Vec<AppliedEffect>,
    #[serde(default)]
    pub effect_ids: Vec<String>,
    #[serde(default)]
    pub keyframe_ids: Vec<String>,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub link_group_id: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub source_fps: Option<f64>,
    #[serde(default)]
    pub source_duration: Option<f64>,
    #[serde(default)]
    pub is_merged: bool,
    #[serde(default)]
    pub merged_clip_data: Option<serde_json::Value>,
    #[serde(default)]
    pub is_rotoscope_subject: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TimeRange {
    pub from: f64,
    pub to: f64,
}

impl TimeRange {
    pub fn duration(&self) -> f64 {
        (self.to - self.from).max(0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transform {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotate: f64,
    pub opacity: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    #[serde(default)]
    pub flip_x: bool,
    #[serde(default)]
    pub flip_y: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            opacity: 1.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            flip_x: false,
            flip_y: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppliedEffect {
    pub id: String,
    pub kind: String,
    pub params: HashMap<String, serde_json::Value>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transition {
    pub id: String,
    pub kind: String,
    pub outgoing_clip_id: String,
    pub incoming_clip_id: Option<String>,
    pub duration_ms: f64,
    #[serde(default = "default_alignment")]
    pub alignment: String,
    #[serde(default = "default_easing")]
    pub easing: String,
    #[serde(default)]
    pub params: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub placement: Option<String>,
}

fn default_alignment() -> String {
    "center".to_string()
}
fn default_easing() -> String {
    "linear".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyframeTrack {
    pub property: String,
    pub keyframes: Vec<Keyframe>,
    pub default_value: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keyframe {
    pub id: String,
    pub time: f64,
    pub value: serde_json::Value,
    #[serde(default = "default_linear")]
    pub interpolation: String,
    #[serde(default)]
    pub handles: Option<KeyframeHandles>,
}

fn default_linear() -> String {
    "linear".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyframeHandles {
    pub in_handle: Option<[f64; 2]>,
    pub out_handle: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FontEntry {
    pub name: String,
    pub family: String,
    pub url: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlobalGrading {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub params: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UploadEntry {
    pub id: String,
    pub file_name: String,
    pub file_path: String,
    pub asset_id: Option<String>,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UiState {
    #[serde(default)]
    pub playhead_ms: f64,
    #[serde(default)]
    pub zoom: f64,
    #[serde(default)]
    pub selected_clip_ids: Vec<String>,
    #[serde(default)]
    pub selected_track_id: Option<String>,
    #[serde(default)]
    pub active_tool: String,
    #[serde(default)]
    pub workspace: String,
    #[serde(default)]
    pub mark_in: Option<f64>,
    #[serde(default)]
    pub mark_out: Option<f64>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

impl EditorProject {
    pub fn new(name: impl Into<String>) -> Self {
        let id = uuid::Uuid::new_v4().to_string();
        Self {
            meta: ProjectMeta {
                id: id.clone(),
                name: name.into(),
                fps: 30.0,
                width: 1920,
                height: 1080,
                background: "#000000".to_string(),
                version: 2,
            },
            sequences: vec![Sequence {
                id: id.clone(),
                name: "Sequence 01".to_string(),
                fps: 30.0,
                width: 1920,
                height: 1080,
                duration_ms: 0.0,
            }],
            tracks: Vec::new(),
            clips: Vec::new(),
            transitions: Vec::new(),
            keyframes_by_clip: HashMap::new(),
            fonts: Vec::new(),
            global_grading: GlobalGrading::default(),
            ui: UiState {
                zoom: 1.0,
                workspace: "edit".to_string(),
                active_tool: "select".to_string(),
                ..Default::default()
            },
            uploads: Vec::new(),
        }
    }

    pub fn duration_ms(&self) -> f64 {
        self.clips
            .iter()
            .map(|c| c.display.to)
            .fold(0.0_f64, f64::max)
    }

    pub fn natural_end_ms(&self) -> f64 {
        let d = self.duration_ms();
        if d == 0.0 {
            5000.0
        } else {
            d
        }
    }
}

/// Convert an EditorProject into the export snapshot contract
/// (`ner_protocol::snapshot::ExportSnapshot`, version 2). This is the
/// canonical boundary consumed by `ner-snapshot` / `ner-evaluation` /
/// `ner-renderer` — preview and export share it.
pub fn to_snapshot(project: &EditorProject) -> ner_protocol::snapshot::ExportSnapshot {
    use ner_protocol::snapshot::*;
    let total_frames = ((project.natural_end_ms() / 1000.0) * project.meta.fps).ceil() as u64;

    let clips = project
        .clips
        .iter()
        .map(|c| {
            let clip_type = match c.clip_type {
                ClipType::Video => "video",
                ClipType::Audio => "audio",
                ClipType::Image => "image",
                ClipType::Text => "text",
                ClipType::Caption => "caption",
                ClipType::Shape => "shape",
                ClipType::Overlay => "overlay",
                ClipType::Adjustment => "adjustment",
                ClipType::Colormatte => "colormatte",
                ClipType::MotionGraphic => "motion-graphic",
                ClipType::Unknown => "video",
            }
            .to_string();

            let transform = Transform {
                x: c.transform.x,
                y: c.transform.y,
                scale_x: c.transform.scale_x,
                scale_y: c.transform.scale_y,
                rotate: c.transform.rotate,
                opacity: c.transform.opacity,
                flip_x: c.transform.flip_x,
                flip_y: c.transform.flip_y,
                anchor_x: c.transform.anchor_x,
                anchor_y: c.transform.anchor_y,
            };

            let applied_effects = c
                .applied_effects
                .iter()
                .map(|e| Effect {
                    id: e.id.clone(),
                    kind: e.kind.clone(),
                    params: e
                        .params
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                    enabled: e.enabled,
                })
                .collect();

            ExportClip {
                id: c.id.clone(),
                clip_type,
                track_id: c.track_id.clone(),
                name: c
                    .details
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&c.id)
                    .to_string(),
                display: TimeRange {
                    from: c.display.from,
                    to: c.display.to,
                },
                trim: TimeRange {
                    from: c.trim.from,
                    to: c.trim.to,
                },
                transform,
                details: c.details.clone(),
                applied_effects,
                keyframe_ids: c.keyframe_ids.clone(),
                source_fps: c.source_fps,
                source_duration: c.source_duration,
                is_merged: if c.is_merged { Some(true) } else { None },
                merged_clip_data: None,
            }
        })
        .collect();

    let tracks = project
        .tracks
        .iter()
        .map(|t| {
            let track_type = match t.track_type {
                TrackType::Video => "video",
                TrackType::Audio => "audio",
                TrackType::Text => "text",
                TrackType::Caption => "caption",
                TrackType::Overlay => "overlay",
            }
            .to_string();
            ExportTrack {
                id: t.id.clone(),
                track_type: track_type.clone(),
                group: track_type,
                name: t.name.clone(),
                order: t.order,
                locked: t.locked,
                muted: t.muted,
                hidden: t.hidden,
                clip_ids: project
                    .clips
                    .iter()
                    .filter(|c| c.track_id == t.id)
                    .map(|c| c.id.clone())
                    .collect(),
            }
        })
        .collect();

    let transitions = project
        .transitions
        .iter()
        .map(|t| ExportTransition {
            id: t.id.clone(),
            kind: t.kind.clone(),
            family: String::new(),
            shader: t.kind.clone(),
            outgoing_clip_id: t.outgoing_clip_id.clone(),
            incoming_clip_id: t.incoming_clip_id.clone(),
            duration_ms: t.duration_ms,
            easing: t.easing.clone(),
            params: t
                .params
                .iter()
                .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                .collect(),
            resolved_controls: HashMap::new(),
            alignment: t.alignment.clone(),
            placement: t.placement.clone(),
            reverse: false,
        })
        .collect();

    // Convert keyframes_by_clip into the snapshot's keyframe map
    let mut keyframes_by_clip: std::collections::HashMap<
        String,
        std::collections::HashMap<String, ner_protocol::snapshot::ExportKeyframeTrack>,
    > = HashMap::new();

    for (clip_id, tracks_map) in &project.keyframes_by_clip {
        let mut out_tracks = HashMap::new();
        for (prop, track) in tracks_map {
            let kfs = track
                .keyframes
                .iter()
                .map(|k| {
                    let value = match &k.value {
                        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
                        _ => 0.0,
                    };
                    ner_protocol::snapshot::Keyframe {
                        id: k.id.clone(),
                        time: k.time,
                        value,
                        interpolation: k.interpolation.clone(),
                        handles: None,
                        outgoing_interpolation: None,
                        incoming_interpolation: None,
                        out_handle: k.handles.as_ref().and_then(|h| h.out_handle),
                        in_handle: k.handles.as_ref().and_then(|h| h.in_handle),
                        preset_id: None,
                        preset_params: None,
                    }
                })
                .collect();
            out_tracks.insert(
                prop.clone(),
                ner_protocol::snapshot::ExportKeyframeTrack {
                    property: track.property.clone(),
                    keyframes: kfs,
                    default_value: track
                        .default_value
                        .as_f64()
                        .unwrap_or(0.0),
                    value_type_name: None,
                },
            );
        }
        keyframes_by_clip.insert(clip_id.clone(), out_tracks);
    }

    let total_u32 = total_frames as u32;
    ExportSnapshot {
        version: 2,
        evaluator_version: 1,
        scene_revision: 1,
        id: project.meta.id.clone(),
        name: project.meta.name.clone(),
        fps: project.meta.fps,
        width: project.meta.width,
        height: project.meta.height,
        duration_ms: project.natural_end_ms(),
        start_frame: 0,
        end_frame: total_u32.saturating_sub(1),
        total_frames: total_u32.max(1),
        background: Background {
            bg_type: "color".to_string(),
            value: project.meta.background.clone(),
        },
        tracks,
        clips,
        transitions,
        keyframes_by_clip,
        fonts: vec![],
        global_grading: GlobalGrading {
            enabled: project.global_grading.enabled,
            params: project.global_grading.params.clone(),
        },
    }
}
