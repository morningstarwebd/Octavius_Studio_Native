//! `keyframe` property schemas — Phase 3, Item 5 (`project.keyframes_by_clip`, `clip.keyframe_ids`, `project.keyframes`).
//!
//! Model facts (verified 2026-11-08 against `octavius-core::model` and the frozen spec):
//! - `keyframes_by_clip`: typed map clip_id -> { property: KeyframeTrack }; track identity is the
//!   COMPOSITE (clip_id, canonical_property_path). Merged by the domain engine with
//!   whole-track presence semantics (relationships::merge_composite_keyframe_tracks); adapter owns
//!   the same contract at the JSON boundary. Keyframes, interpolation, Bézier handles, preset_ref
//!   are preserved verbatim (fail-closed on divergence).
//! - `clip.keyframe_ids`: opaque legacy projection, currently unwritten by commands (U13).
//!   NOT authoritative; NOT reconstructed from keyframes_by_clip. Owned explicitly, preserved
//!   verbatim, reported as UnverifiedLegacyProjection when non-empty. Never merged semantically.
//! - `project.keyframes`: legacy project-level map; RETIRED per spec — preserved verbatim
//!   (per-key presence merge), reported as legacy when non-empty. NO migration performed.

use super::property::*;

pub static KEYFRAME_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.keyframes_by_clip",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::KeyedMap),
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "clip.keyframe_ids",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::OrderedEntityList),
        merge_policy: MergePolicy::Singleton,
        support_level: SupportLevel::Opaque,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "project.keyframes",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::KeyedMap),
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::Opaque,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
];
