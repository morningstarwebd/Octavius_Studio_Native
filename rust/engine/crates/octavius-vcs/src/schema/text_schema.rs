//! `text` clip-local typography schemas — Phase 3, Item 10 (Text).
//!
//! Text entities in the project are ordinary clips (`clip_type: ClipType::Text`)
//! with font/style details carried in the clip details bag. Ownership is
//! limited to three detail keys that have unambiguous scalar semantics; the
//! rest of the typographic bag rides the details-presence merge:
//!
//!   - `clip.details.text` — the text content string (multi-line, Unicode).
//!     Empty string is legal (user mid-edit); non-string is corruption.
//!   - `clip.details.fontFamily` — canonical family name (`data/fonts.ts`
//!     catalog, or an entry in `project.fonts` for customs).
//!   - `clip.details.fontUrl` — optional explicit URL for a custom font face.
//!
//! Font REFERENCES (`fontFamily`/`fontUrl`) are validated for shape here;
//! resolution against the `Project.fonts` custom list happens at the gate
//! (`TEXT_FONT_REFERENCE_MISSING`, Error) — a missing custom face is a
//! dangling dependency and must not publish silently.

use super::property::*;

pub static TEXT_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "clip.details.text",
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
        path: "clip.details.fontFamily",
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
        path: "clip.details.fontUrl",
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
