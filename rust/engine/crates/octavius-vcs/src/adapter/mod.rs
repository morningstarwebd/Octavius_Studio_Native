//! SubsystemAdapter Trait & Capability Composition Architecture (§B).
//!
//! Exposes the authoritative adapter trait, capability flags, tiers,
//! registry, and typed error handling.
//!
//! Canonical production factory: `create_core_subsystem_registry()`. Every
//! adapter registered here participates in the shared publication gate
//! (`validate_publication_gate` in `operations/mod.rs`) for `save_version`,
//! `save_merge_commit`, and `save_candidate_version`. Future Phase 3 adapters
//! MUST be registered in this same factory; registering elsewhere leaves
//! their validators out of the production gate.

pub mod clip;
pub mod clip_transform;
pub(crate) mod clip_transform_merge;
pub mod effect;
pub mod audio;
pub mod caption;
pub mod color_grading;
pub mod library;
pub mod fonts;
pub mod media;
pub mod markers;
pub mod keyframe;
pub mod text;
pub mod mask;
pub mod mask_write;
pub mod transition;
pub(crate) mod keyframe_merge;
pub mod error;
pub mod project;
pub mod registry;
pub mod sequence;
pub(crate) mod sequence_validation;
pub mod track;
pub mod traits;
pub mod types;

pub use clip::ClipAdapter;
pub use clip_transform::ClipTransformAdapter;
pub use effect::EffectAdapter;
pub use keyframe::KeyframeAdapter;
pub use audio::AudioAdapter;
pub use caption::CaptionAdapter;
pub use color_grading::ColorGradingAdapter;
pub use library::LibraryAdapter;
pub use fonts::FontAdapter;
pub use media::MediaAdapter;
pub use markers::MarkerAdapter;
pub use text::TextAdapter;
pub use mask::MaskAdapter;
pub use transition::TransitionAdapter;
pub use error::{AdapterError, RegistryError};
pub use project::ProjectAdapter;
pub use registry::{
    canonical_schema_path, SubsystemCoverageEntry, SubsystemCoverageReport,
    SubsystemCoverageStatus, SubsystemRegistry,
};
pub use sequence::SequenceAdapter;
pub use track::TrackAdapter;
pub use traits::{CapabilitySet, CapabilityTier, SubsystemAdapter};
pub use types::{
    Change, ChangeKind, Dependency, DependencyKind, MergeOutcome, RestoreMutation, RestorePlan,
    SubsystemId, SubsystemState, Violation, ViolationSeverity,
};

use std::sync::Arc;

/// Creates a default `SubsystemRegistry` pre-populated with the production adapters (§B):
/// `ProjectAdapter`, `SequenceAdapter`, `TrackAdapter`, `ClipAdapter` (Phase 2),
/// `ClipTransformAdapter` (Phase 3, Item 3), `EffectAdapter` (Phase 3, Item 4),
/// `KeyframeAdapter` (Phase 3, Item 5), `MaskAdapter` (Phase 3, Item 6),
/// `TransitionAdapter` (Phase 3, Item 7), `AudioAdapter` (Phase 3,
/// Item 8), `CaptionAdapter` (Phase 3, Item 9), `TextAdapter`
/// (Phase 3, Item 10), `ColorGradingAdapter` (Phase 3, Item 11), and
/// `MediaAdapter` (Phase 3, Item 12), `MarkerAdapter` (Phase 3, Item 13),
/// `FontAdapter` (Phase 3, Item 14), `LibraryAdapter` (Phase 3, Item 15).
///
/// Registration panics on failure: a duplicate subsystem id or duplicate schema
/// path is a programming error (violated single-ownership), and failing loudly
/// here is safer than silently dropping a production validator from the gate.
pub fn create_core_subsystem_registry() -> SubsystemRegistry {
    let mut reg = SubsystemRegistry::new();
    for adapter in [
        Arc::new(ProjectAdapter::new()) as Arc<dyn SubsystemAdapter>,
        Arc::new(SequenceAdapter::new()),
        Arc::new(TrackAdapter::new()),
        Arc::new(ClipAdapter::new()),
        Arc::new(ClipTransformAdapter::new()),
        Arc::new(EffectAdapter::new()),
        Arc::new(KeyframeAdapter::new()),
        Arc::new(MaskAdapter::new()),
        Arc::new(TransitionAdapter::new()),
        Arc::new(AudioAdapter::new()),
        Arc::new(CaptionAdapter::new()),
        Arc::new(TextAdapter::new()),
        Arc::new(ColorGradingAdapter::new()),
        Arc::new(MediaAdapter::new()),
        Arc::new(MarkerAdapter::new()),
        Arc::new(FontAdapter::new()),
        Arc::new(LibraryAdapter::new()),
    ] {
        reg.register(adapter)
            .expect("production subsystem registry must not have duplicate ids or schema paths");
    }
    reg
}
