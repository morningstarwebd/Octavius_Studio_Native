//! `effect` property schemas — Phase 3, Item 4 (`clip.applied_effects`, `clip.effect_ids`, `project.effects`).
//!
//! Model facts encoded here (verified against `octavius-core::model` and the web
//! editor, 2026-11-08):
//! - `AppliedEffect` is `{ id, kind, params, enabled }` (engine-core `types.ts:444`).
//!   Stack order = array order = application order. `id` is the stable identity.
//! - `Clip.effect_ids` is a *derived projection* of `applied_effects` (never read by
//!   the web UI; only initialized there). It is merged by reconstruction from the
//!   merged stack, never merged independently — reconstructed every time like
//!   `Clip.track_id` from `Track.clip_ids`.
//! - `Project.effects` is `HashMap<String, Value>` of project-local effect definition
//!   objects. The web writer never writes it (native-only); there are NO typed
//!   instance→definition references in the current model — `AppliedEffect.kind`
//!   names built-in effect families, not `Project.effects` keys.

use super::property::*;

pub static EFFECT_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "clip.applied_effects",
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
        path: "clip.effect_ids",
        value_type: ValueType::Reference,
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
        path: "project.effects",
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
];
