//! `folder` / `upload` property schemas — Phase 3, Item 15.
//!
//! `project.folders` — custom-library folder records (`ProjectFolder { id,
//! name, created_at }`; TS `ProjectFolder`, engine-core.ts:105). Membership
//! presence keyed on `id`. Output order: `id` ascending.
//!
//! `project.uploads` — uploaded/imported file records (`UploadedFile`,
//! TS engine-core.ts:75). Membership presence keyed on `id`. Output order:
//! `id` ascending. `upload.probe` is opaque JSON presence-merged (never
//! parsed). `folder_id` references a `ProjectFolder.id` — an upload that
//! points at an absent folder fails publication (relationships arm fires
//! first; adapter-level LIBRARY_FOLDER_REFERENCE_DANGLING is defense in
//! depth — same pattern as markers/clips).
//!
//! Uploaded file BYTES ARE NOT stored in commit snapshots. The record is the
//! VCS authority over identity, location and provenance; byte-level archive
//! of custom uploads is a product decision handled at restore/render time
//! (Item 5.3 render dependency manifest consumes `dependencies()`).
//!
//! `asset_ref` references a `Project.media_assets` id — owned by MediaAdapter;
//! the relationship is recorded as a dependency, never duplicated as ownership.

use super::property::*;

const fn collection(path: &'static str, merge_policy: MergePolicy) -> PropertySchema {
    PropertySchema {
        path,
        value_type: ValueType::Opaque,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: Some(CollectionKind::OrderedEntityList),
        merge_policy,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    }
}

const fn scalar(path: &'static str, value_type: ValueType, unit: Unit) -> PropertySchema {
    PropertySchema {
        path,
        value_type,
        unit,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    }
}

const S: Unit = Unit::Unitless;

pub static LIBRARY_SCHEMA: &[PropertySchema] = &[
    collection("project.folders", MergePolicy::OrderedSequence),
    collection("project.uploads", MergePolicy::OrderedSequence),
    scalar("folder.name", ValueType::String, S),
    scalar("folder.created_at", ValueType::Number, S),
    scalar("upload.file_name", ValueType::String, S),
    scalar("upload.file_path", ValueType::String, S),
    scalar("upload.file_size", ValueType::Number, S),
    scalar("upload.content_type", ValueType::String, S),
    scalar("upload.type", ValueType::Enum, S),
    scalar("upload.object_url", ValueType::String, S),
    scalar("upload.status", ValueType::String, S),
    scalar("upload.progress", ValueType::Number, S),
    scalar("upload.created_at", ValueType::Number, S),
    scalar("upload.duration", ValueType::Number, Unit::Unitless),
    scalar("upload.width", ValueType::Number, S),
    scalar("upload.height", ValueType::Number, S),
    scalar("upload.fps", ValueType::Number, S),
    scalar("upload.color", ValueType::String, S),
    scalar("upload.folder_id", ValueType::Reference, S),
    scalar("upload.probe", ValueType::Opaque, S),
    scalar("upload.persist_status", ValueType::String, S),
    scalar("upload.asset_ref", ValueType::Reference, S),
    scalar("upload.decode_strategy", ValueType::String, S),
    scalar("upload.native_path", ValueType::String, S),
    scalar("upload.source_url", ValueType::String, S),
];
