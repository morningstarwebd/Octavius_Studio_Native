//! Relationship integrity subsystem conforming to §7, §C4, and Invariant I4.

pub mod edge;
pub mod keyframes;
pub mod projection;
pub mod validation;

pub use edge::{extract_project_edges, EdgeKey, EdgeKind, RelationshipEdge};
pub use keyframes::merge_composite_keyframe_tracks;
pub use projection::{detect_relationship_conflicts, reconstruct_dual_projections};
pub use validation::{validate_project_relationships, RelationshipValidationError};
