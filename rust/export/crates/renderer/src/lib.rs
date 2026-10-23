pub(crate) use anyhow::Result;
pub(crate) use ner_decoder::FrameProvider;
pub(crate) use ner_effects::color_matrix;
pub(crate) use ner_evaluation::types::*;
pub(crate) use std::collections::HashMap;
pub(crate) use std::sync::Arc;

pub mod fonts;
pub mod grading;
pub mod lumetri;
pub mod parallel;
pub mod pipeline;
pub mod vendor;

pub mod types;
pub mod color;
pub mod transform;
pub mod transitions;
pub mod effects;
pub mod timeline;

#[cfg(test)]
mod tests;

pub use fonts::*;
pub use grading::*;
pub use lumetri::*;
pub use parallel::*;
pub use pipeline::{Backend, RenderPipeline, SharedGpuDevice};
pub use vendor::*;

pub use types::*;
pub use color::*;
pub(crate) use transform::*;
pub use transitions::*;
pub use effects::*;
pub use timeline::*;

/// Re-export FontStore from the evaluation crate (canonical home).
/// The GPU executor also depends on ner-evaluation, so this avoids a
/// circular dependency between ner-gpu and ner-renderer.
pub use ner_evaluation::text_renderer::FontStore;
