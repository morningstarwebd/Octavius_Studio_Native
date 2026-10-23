//! Reducer — TS-EXACT port of `engine-core.ts` reducer branches.
//!
//! TS source: `video-editor/src/features/editor/engine/engine-core.ts`
//! reducer switch. Semantics preserved:
//! - Time = `display{from,to}` + `trim{from,to}` (absolute, NOT deltas).
//! - `ADD_CLIP` requires an existing track, appends the clip id, defaults
//!   missing `appliedEffects`, and extends the root sequence duration.
//! - `ADD_TRACK` requires the root sequence and appends the track id.
//! - `REMOVE_TRACK` deletes exactly `track.clipIds` and the root sequence
//!   membership; it does not perform the broader clip/track cleanup used by
//!   `DELETE_CLIP`.
//! - Linking = shared `linkGroupId`; `LINK_CLIPS` requires at least two ids.
//! - `MOVE_CLIP` moves only the named clip and validates compatible target
//!   track groups; it does not shift linked siblings or clamp negatives.
//! - `SPLIT_CLIP` splits the whole linked group at the same point, creates
//!   left/right group ids for multi-clip groups, computes trim linearly,
//!   renames `(1)`/`(2)`, partitions clip-local keyframes, appends halves to
//!   the source track, and selects all halves.
//! - `CLONE_CLIP`/`CLONE_CLIP_TO_NEW_LANE` create type-numbered lanes,
//!   `(copy)` clips, cloned keyframes, and clone selection.
//! - `MERGE_CLIPS` requires two adjacent same-track/same-type clips and
//!   builds the TS compound clip; `CLEAR_ALL` resets the TS project fields.
//! - `APPLY_EFFECT` duplicate ids are no-ops; effect `effectIds` are not
//!   maintained by effect commands.
//! - `APPLY_TRANSITION` validates clips/track/duplicate/overlap, infers
//!   explicit placement, clamps duration, generates id/handles/telemetry.
//! - `REMOVE_TRANSITION` also clears outgoing `details.transition`.
//! - Playhead writes use `clampPlayheadToContent`; zoom/scroll/marks/canvas/
//!   label/layout/grading preserve TS guards, bounds, and null semantics.
//! - `SET_SELECTION`/playhead-only changes never touch history (the store
//!   skips them; see `history.rs` + `is_undoable()`).
//! - Volume/opacity canonical locations (details.volume % / transform.opacity).
//!
//! NOTE: destructured payload bindings keep TS camelCase (`trackId`, `newStart`)
//! for wire parity (non_snake_case allowed at file scope for this reason only).

#![allow(non_snake_case)]

use crate::commands::{EditorCommand, PartialTimeRange, TransformPatch, TrimEdge, TrimRecovery};
use crate::model::{
    Clip, ClipType, CropSize, Position, Project, TimeRange, Track, TrackGroup, TrackType,
    Transition, TransitionAlignment, TransitionEasing, TransitionHandles, TransitionPlacement,
    UploadedFile,
};

pub mod helpers;
pub mod clips;
pub mod tracks;
pub mod transitions;
pub mod trim;
pub mod keyframes;
pub mod text;
pub mod reduce;

pub use helpers::*;
pub use clips::*;
pub use tracks::*;
pub use transitions::*;
pub use trim::*;
pub use keyframes::*;
pub use text::*;
pub use reduce::*;

#[cfg(test)]
mod tests;
