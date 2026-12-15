//! `marker` property schemas — Phase 3, Item 13.
//!
//! `project.timeline_markers` — the time-ordered timeline marker registry
//! (`TimelineMarker { id, time_ms, end_time_ms?, label, color, type,
//! clip_id?, notes? }`; TS `TimelineMarker`, engine-core.ts:328).
//!
//! Ownership scope: all fields belong here. `project.markers`
//! (`HashMap<String, Value>`) is NOT owned — it is a dead/legacy map the
//! reducer clears on marker-clear operations but never writes; nothing
//! in the model reads it. Preserved verbatim.
//!
//! Scope note: markers are project-global; the project model has no
//! Sequence-scoped marker list (`Sequence` carries no marker field).
//! Clip-linked markers (`clip_id` set) are related to clips but OWNED here —
//! `clip_id` is not `ClipAdapter` territory (`clip` owns the clip record;
//! markers reference it). Clip-linked markers whose clip vanishes from the
//! project are the `MARKER_REFERENCE_DANGLING` publication error (deletion
//! can never silently orphan a marker).
//!
//! Marker time is `f64` milliseconds; the timebase is NOT rational for
//! markers (millisecond precision, not SequenceTimebase ticks).
//!
//! `type` is a free-form `String` in BOTH the model and the fixture
//! (`"comment"` appears in fixtures; the TS union `sequence|clip` is
//! UI-helper-only and deliberately not enforced here).
//!
//! Ordering: serialized order is canonical — `(time_ms, id)` ascending.
//! Membership is identity-keyed on `id`; independent edits merge per field
//! with presence semantics; same-key divergence conflicts typed.

use super::property::*;

pub static MARKER_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.timeline_markers",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::OrderedEntityList),
        merge_policy: MergePolicy::OrderedSequence,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.label",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.time_ms",
        value_type: ValueType::Number,
        unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Position, domain: TimeDomain::CommonTimeline, unit: Unit::Milliseconds }),
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.end_time_ms",
        value_type: ValueType::Number,
        unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Duration, domain: TimeDomain::CommonTimeline, unit: Unit::Milliseconds }),
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.color",
        value_type: ValueType::Enum,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.type",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.clip_id",
        value_type: ValueType::Reference,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "timeline_marker.notes",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    // Source Monitor markers (Phase 2): asset-scoped, owned here alongside
    // timeline markers (LibraryAdapter dual-collection precedent). Source
    // time domain, millisecond precision — never SequenceTimebase ticks.
    PropertySchema {
        path: "project.source_markers",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::OrderedEntityList),
        merge_policy: MergePolicy::OrderedSequence,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.asset_id",
        value_type: ValueType::Reference,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.position_ms",
        value_type: ValueType::Number,
        unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Position, domain: TimeDomain::SourceMedia, unit: Unit::Milliseconds }),
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.end_ms",
        value_type: ValueType::Number,
        unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Duration, domain: TimeDomain::SourceMedia, unit: Unit::Milliseconds }),
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.name",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.comment",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.color",
        value_type: ValueType::Enum,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "source_marker.created_at_ms",
        value_type: ValueType::Integer,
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
