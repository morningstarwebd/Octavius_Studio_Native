//! `font` property schemas — Phase 3, Item 14.
//!
//! `project.fonts` — the custom font registry (`FontData { name,
//! post_script_name, url?, category?, preview? }`; TS `FontData`,
//! engine-core.ts:131). Membership-presence keyed on the canonical face
//! identity `post_script_name` (NOT the family name, which identifies
//! neither a file nor a face). Output order is canonical —
//! `post_script_name` ascending — so registry serialization is deterministic.
//!
//! `clip.details.fontFamily` / `clip.details.fontUrl` remain TextAdapter-owned;
//! caption font selection remains CaptionAdapter-owned. `postScriptName` on a
//! clip rides the details-bag presence merge untouched.
//!
//! Bundled faces (Inter, JetBrains Mono) ship with the editor and resolve
//! without any registry entry or network/file fetch. `project.fonts` carries
//! custom/editor-resolved faces only. The publication gate validates
//! reference shape and closure (TEXT_FONT_REFERENCE_MISSING) but NEVER fetches
//! a URL — availability is a render/restore concern (Item 5.3 manifest),
//! recorded as a known limitation, not a gate failure.

use super::property::*;

pub static FONTS_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.fonts",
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
        path: "font.name",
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
        path: "font.post_script_name",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "font.url",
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
        path: "font.category",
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
        path: "font.preview",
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
];
