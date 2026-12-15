//! `media` property schemas — Phase 3, Item 12.
//!
//! `project.media_assets` — the project's media asset registry. Each asset
//! record carries its own identity (`id`), ingested metadata, content
//! references (`asset_ref`, `provenance.sha256`) and provenance. The record
//! is the durable identity a version system must never silently rewrite:
//! VCS preserves `id`, `asset_ref`, `native_path`, `source_url` and
//! `provenance.*` verbatim unless the user edits them, and encodes divergent
//! edits as typed conflicts.
//!
//! Membership (inclusion of an asset id in the project) merges with presence
//! semantics identical to the other project collections; independent metadata
//! edits merge cleanly per field; conflicting edits at a shared field or
//! sub-key raise typed conflicts (ours kept; publication blocks).
//!
//! `clip.asset_id` is OWNED BY ClipAdapter — NOT here. MediaAdapter never
//! reads or writes clip records beyond validation
//! (`MEDIA_REFERENCE_DANGLING`: a clip referencing an absent asset fails the
//! publication gate so deletion can never silently orphan clips).
//!
//! Not represented in the project model (and therefore NOT owned): proxies
//! (no proxy linkage field exists), relinking operations (asset_ref /
//! native_path edits ARE the relink metadata; no separate relink entity),
//! media hash verification workflows (preserved verbatim, not verified),
//! UploadedFile registrys (`Project.uploads`, Item 15 Library).
//!
//! Persisted `persistStatus`/`decodeStrategy` are TS unions
//! (zero/high-confidence gate validation): anything outside the union fails
//! closed. `provenance.sha256` must be 64 lowercase hex when present.

use super::property::*;

pub static MEDIA_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.media_assets",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::OrderedEntityList),
        merge_policy: MergePolicy::Set,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "media_asset.name",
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
        path: "media_asset.kind",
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
        path: "media_asset.duration",
        value_type: ValueType::Number,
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
        path: "media_asset.width",
        value_type: ValueType::Integer,
        unit: Unit::Pixels,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "media_asset.height",
        value_type: ValueType::Integer,
        unit: Unit::Pixels,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "media_asset.fps",
        value_type: ValueType::Number,
        unit: Unit::Frames,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "media_asset.persist_status",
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
        path: "media_asset.asset_ref",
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
        path: "media_asset.decode_strategy",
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
        path: "media_asset.native_path",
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
        path: "media_asset.source_url",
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
    // F3 step 2: persistent storage identity. Additive optional fields —
    // since_schema stays at the current repo version (2): snapshots decode
    // via serde defaults, so no repo migration is required (verified:
    // `since_schema` is descriptive; nothing gates on it).
    PropertySchema {
        path: "media_asset.storage_mode",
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
        path: "media_asset.content_hash",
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
        path: "media_asset.size_bytes",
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
    PropertySchema {
        path: "media_asset.probe",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "media_asset.provenance",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "media_asset.source_review",
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
];
