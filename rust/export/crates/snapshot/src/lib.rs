pub mod normalize;
pub mod project_state;
pub mod validate;

pub use ner_protocol::snapshot::{TypedKeyValue, TypedPathPoint};
pub use project_state::{
    Clip, ClipType, Keyframe, KeyframeTrack, MergedClipEntry, ProjectState, Track, Transition,
    TransitionPlacement, keyframe_track_from_protocol,
};

use anyhow::Result;
use ner_protocol::snapshot::ExportSnapshot;

pub fn process_snapshot(snapshot: ExportSnapshot) -> Result<ProjectState> {
    ProjectState::from_snapshot(snapshot)
}
