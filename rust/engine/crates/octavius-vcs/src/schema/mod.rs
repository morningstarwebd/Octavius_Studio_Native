//! Schema definition module for Octavius VCS.

pub mod library_schema;
pub mod fonts_schema;
pub mod markers_schema;
pub mod caption_schema;
pub mod color_grading_schema;
pub mod audio_schema;
pub mod text_schema;
pub mod clip_schema;
pub mod media_schema;
pub mod clip_transform_schema;
pub mod core_schema;
pub mod effect_schema;
pub mod keyframe_schema;
pub mod mask_schema;
pub mod transition_schema;
pub mod manifest;
pub mod project_schema;
pub mod property;
pub mod validation;

pub use manifest::{all_properties, lookup_property};
pub use property::*;
pub use validation::*;
