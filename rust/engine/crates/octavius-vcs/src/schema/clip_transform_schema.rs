//! `clip-transform` property schemas — Phase 3, Item 3 (`clip.transform`, core `clip.details`, `clip.label`, `clip.link_group_id`).
//!
//! Unit notes (web writer is canonical, `engine-core/commands.ts`): `rotate` stores DEGREES.
//! `Unit::Unitless` is used deliberately — the `Unit` enum has no `Degrees` variant; a spec
//! amendment would be required to introduce one. `opacity`/`anchor` semantics on Item 3 are
//! 0–1 normalized; `volume` percent 0–200 (100 = unity); `speed` playback rate, 1.0 = unity.

use super::property::*;

pub static CLIP_TRANSFORM_SCHEMA: &[PropertySchema] = &[
    PropertySchema { path: "clip.transform.position.x", value_type: ValueType::Number, unit: Unit::Pixels, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.position.y", value_type: ValueType::Number, unit: Unit::Pixels, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.scale.x", value_type: ValueType::Number, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.scale.y", value_type: ValueType::Number, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.rotation", value_type: ValueType::Number, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.opacity", value_type: ValueType::Number, unit: Unit::Normalized, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.details.speed", value_type: ValueType::Number, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.details.volume", value_type: ValueType::Number, unit: Unit::Percent, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.details.muted", value_type: ValueType::Bool, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.label", value_type: ValueType::String, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.link_group_id", value_type: ValueType::String, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.flip_x", value_type: ValueType::Bool, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.flip_y", value_type: ValueType::Bool, unit: Unit::Unitless, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.anchor_x", value_type: ValueType::Number, unit: Unit::Normalized, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
    PropertySchema { path: "clip.transform.anchor_y", value_type: ValueType::Number, unit: Unit::Normalized, temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported, identity: IdentityRule::None, transient: false, since_schema: 2 },
];
