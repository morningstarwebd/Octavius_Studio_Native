//! `color-grading` property schemas — Phase 3, Item 11.
//!
//! Clip-level color grading (Lumetri modules: basicCorrection, creative,
//! colorWheelsAndMatch, curves, hslSecondary, vignette + `inputLUT` name)
//! lives inside `clip.applied_effects` and is owned by EffectAdapter — this
//! adapter never reads or writes it.
//!
//! `Project.global_grading` is the Color workspace's project-wide grading
//! layer. The model (TS-fallbacks in `GlobalGradingState`):
//!   - `enabled` (bool) — presence/scalar merge;
//!   - `params`  (JSON object) — presence merge at leaf level; independent
//!     sub-key edits on both branches merge cleanly; divergent edits at a
//!     shared sub-key fail closed with a typed `ScalarDivergence` conflict.
//!     Whole-object fail-closed (previous `merge_opaque_field` behavior)
//!     blocked publication for no semantic reason — presence merge is the
//!     correct rule, identical to `clip.details` and `project.captions`.
//!
//! Sequence-level color space/output does NOT exist in the project model
//! (checked: `Sequence` in model.rs carries only `id/name/fps/duration/
//! track_ids/canvas/background`). Nothing invented; nothing owned here.
//!
//! LUT library references and external grading dependencies: `inputLUT`
//! names live inside lumetri applied-effect params (EffectAdapter opaque
//! Presence-merge with any LUT registry check explicitly delegated to
//! Item 15/Library; no project-model LUT entity exists today).

use super::property::*;

pub static COLOR_GRADING_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.global_grading.enabled",
        value_type: ValueType::Bool,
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
        path: "project.global_grading.params",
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
