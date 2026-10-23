//! Preview pipeline — monotonic transport anchor + newest-frame-wins renderer
//! + delivery worker.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use octavius_playback::frame_cache::FrameKey;
use octavius_playback::scene::{PreviewBackend, PreviewRenderContext, SceneStageTimings};

use ner_decoder::FrameProvider;
use ner_renderer::fonts::build_font_store_with_deadline;
use ner_renderer::FontStore;
use octavius_core::model::{ClipType, Project};

pub(crate) use crate::media_providers;
pub(crate) use crate::PreviewConfig;

pub mod settings;
pub mod timing;
pub mod scheduler;
pub mod ring;
pub mod tap;
pub mod waker;
pub mod snapshot;
pub mod render;
#[cfg(test)]
mod tests;

pub use settings::*;
pub use timing::*;
pub use scheduler::*;
pub use ring::*;
pub use tap::*;
pub use waker::*;
pub use snapshot::*;
pub use render::*;
