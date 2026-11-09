//! `mask` property schemas — Phase 3, Item 6 (clip-scope masks & mattes).
//!
//! Two clip-scope subsystems are owned here:
//! - `clip.details.masks.masks`   — typed clip masks (ordered, identity `mask.id`)
//! - `clip.details.maskAssets.assets` — clip-scoped shared mask assets (ordered, identity `asset.id`)
//! - five typed clip-level rotoscope provenance fields
//!
//! Deferred (NOT owned here): `applied_effects[].params.effectMasks.masks[]`
//! — effect-level masks belong to EffectAdapter, which owns the whole applied_effects
//! payload. Item 6 must not modify or delete effectMasks. See INDEX/§4.4 for the
//! deferred scope name `EffectMaskScope — deferred`.
//!
//! Unit notes: `feather` is a percentage 0..=100 (TS `mask-tools.ts`); `opacity`
//! is 0..=1 normalized; `expansion` is an element-unit float; `radiusX/Y` are
//! element coordinates.

use super::property::*;

pub static MASK_SCHEMA: &[PropertySchema] = &[
    PropertySchema { path: "clip.details.masks.masks", value_type: ValueType::Opaque, unit: Unit::Unitless, temporal: None, collection_kind: Some(CollectionKind::OrderedEntityList), merge_policy: MergePolicy::OrderedSequence, support_level: SupportLevel::FullySupported, identity: IdentityRule::EntityId, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.details.maskAssets.assets", value_type: ValueType::Opaque, unit: Unit::Unitless, temporal: None, collection_kind: Some(CollectionKind::OrderedEntityList), merge_policy: MergePolicy::OrderedSequence, support_level: SupportLevel::FullySupported, identity: IdentityRule::EntityId, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.is_rotoscope_subject", value_type: ValueType::Bool, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.rotoscope_source_track_id", value_type: ValueType::Reference, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.rotoscope_matte_set_id", value_type: ValueType::Reference, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.rotoscope_matte_version", value_type: ValueType::Integer, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.rotoscope_matte_quality", value_type: ValueType::Enum, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
];
