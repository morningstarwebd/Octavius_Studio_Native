//! Authoritative types for SubsystemAdapter architecture (§B, §5, §10, §12).

use crate::merge::conflict::MergeConflict;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Strongly-typed identifier for an engine or VCS subsystem.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SubsystemId(pub String);

impl SubsystemId {
    pub const PROJECT: &'static str = "project";
    pub const SEQUENCE: &'static str = "sequence";
    pub const TRACK: &'static str = "track";
    pub const CLIP: &'static str = "clip";
    pub const CLIP_TRANSFORM: &'static str = "clip-transform";
    pub const TRANSITION: &'static str = "transition";
    pub const KEYFRAME: &'static str = "keyframe";
    pub const CAPTION: &'static str = "caption";
    pub const MARKER: &'static str = "marker";
    pub const EFFECT: &'static str = "effect";
    pub const MASK: &'static str = "mask";
    pub const FONTS: &'static str = "fonts";
    pub const LIBRARY: &'static str = "library";
    pub const MEDIA: &'static str = "media";
    pub const MARKERS: &'static str = "markers";

    pub const AUDIO: &'static str = "audio";

    pub const TEXT: &'static str = "text";

    pub const COLOR_GRADING: &'static str = "color-grading";

    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SubsystemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for SubsystemId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<String> for SubsystemId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl AsRef<str> for SubsystemId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Normalized, content-addressable representation of subsystem state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubsystemState {
    pub subsystem_id: SubsystemId,
    pub payload: Value,
    pub schema_version: u32,
}

impl SubsystemState {
    pub fn new(subsystem_id: SubsystemId, payload: Value, schema_version: u32) -> Self {
        Self {
            subsystem_id,
            payload,
            schema_version,
        }
    }
}

/// Classification of semantic changes in subsystem diffing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
}

/// Fine-grained change item produced by `SubsystemAdapter::diff`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub entity_id: Option<String>,
    pub kind: ChangeKind,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// Result of a three-way semantic merge for a subsystem.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MergeOutcome {
    Merged(SubsystemState),
    Conflicted {
        state: SubsystemState,
        conflicts: Vec<MergeConflict>,
    },
}

impl MergeOutcome {
    pub fn is_conflicted(&self) -> bool {
        matches!(self, MergeOutcome::Conflicted { .. })
    }

    pub fn state(&self) -> &SubsystemState {
        match self {
            MergeOutcome::Merged(s) => s,
            MergeOutcome::Conflicted { state, .. } => state,
        }
    }

    pub fn conflicts(&self) -> &[MergeConflict] {
        match self {
            MergeOutcome::Merged(_) => &[],
            MergeOutcome::Conflicted { conflicts, .. } => conflicts.as_slice(),
        }
    }
}

/// Discrete planned mutations produced during dry-run restore.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RestoreMutation {
    EntityAdded {
        entity_type: String,
        entity_id: String,
        state: Value,
    },
    EntityRemoved {
        entity_type: String,
        entity_id: String,
        prior_state: Value,
    },
    FieldChanged {
        entity_type: String,
        entity_id: String,
        field: String,
        before: Value,
        after: Value,
    },
}

/// Dry-run restore plan produced by `SubsystemAdapter::plan_restore`.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct RestorePlan {
    pub subsystem_id: Option<SubsystemId>,
    pub mutations: Vec<RestoreMutation>,
}

impl RestorePlan {
    pub fn new(subsystem_id: SubsystemId) -> Self {
        Self {
            subsystem_id: Some(subsystem_id),
            mutations: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.mutations.is_empty()
    }
}

/// Severity level for structural and domain validations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ViolationSeverity {
    Warning,
    Error,
    Fatal,
}

/// Validation issue found during `SubsystemAdapter::validate`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Violation {
    pub code: String,
    pub path: String,
    pub message: String,
    pub severity: ViolationSeverity,
}

/// Subsystem external dependency classification.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DependencyKind {
    MediaAsset,
    EffectPlugin,
    Font,
    ColorProfile,
    Custom(String),
}

/// Dependency item produced by `SubsystemAdapter::dependencies`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    pub id: String,
    pub kind: DependencyKind,
    pub path_or_uri: String,
    pub required: bool,
}
