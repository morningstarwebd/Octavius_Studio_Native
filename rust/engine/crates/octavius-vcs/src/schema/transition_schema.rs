//! `transition` property schemas — Phase 3, Item 7 (Transitions).
//!
//! Transitions live top-level in `Project.transitions` (`HashMap<String, Transition>`,
//! keyed by transition `id`). `clip.details.transition` is legacy residue written by
//! the web UI with the TS transition payload; it is owned here as an opaque
//! presence-merged sub-key (`ClipTransformAdapter` does not touch it).
//!
//! Unit notes: `duration_ms` is clip-local milliseconds (`engine-core.ts:260`);
//! `handles.left/rightAvailableMs` are milliseconds of available media on each
//! side. `handles.warning` is advisory telemetry, never a publication blocker
//! (Warning severity only).

use super::property::*;

pub static TRANSITION_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.transitions",
        value_type: ValueType::Opaque,
        unit: Unit::Milliseconds,
        temporal: None,
        collection_kind: Some(CollectionKind::KeyedMap),
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "clip.details.transition",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
];
