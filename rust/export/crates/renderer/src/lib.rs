pub(crate) use ner_effects::color_matrix;
pub(crate) use ner_evaluation::types::*;
pub(crate) use std::collections::HashMap;

pub mod fonts;
pub mod grading;
pub mod lumetri;
pub mod parallel;
pub mod pipeline;
pub mod vendor;

pub mod color;
pub mod effects;
pub mod frame;
pub mod timeline;
pub mod transform;
pub mod transitions;
pub mod types;

#[cfg(test)]
mod tests;

pub use fonts::*;
pub use grading::*;
pub use lumetri::*;
pub use parallel::*;
pub use pipeline::{Backend, RenderPipeline, SharedGpuDevice};
pub use ner_protocol::rendering_profile::RenderingProfile;
pub use vendor::*;

pub use color::*;
pub use effects::*;
pub use frame::{
    rendered_frame_from_canonical, rendered_frame_into_canonical, rendered_frame_into_canonical_at, rendered_frame_to_canonical,
    RENDERER_OUTPUT_ALPHA,
    RENDERER_OUTPUT_COLOR,
};
pub use timeline::*;
pub(crate) use transform::*;
pub use transitions::*;
pub use types::*;

/// Re-export FontStore from the evaluation crate (canonical home).
/// The GPU executor also depends on ner-evaluation, so this avoids a
/// circular dependency between ner-gpu and ner-renderer.
pub use ner_evaluation::text_renderer::FontStore;
