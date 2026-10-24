//! Browser-faithful animation evaluation.
//!
//! The evaluator is the ONLY stage allowed to interpret animation semantics.
//! This module ports the editor's frame-based animation system line-for-line:
//!   - `player/animated/css-keyframes.ts` (`computeFrameBasedStyle`, the
//!     easing functions, `resolveGalleryAnimation`)
//!   - `player/animated/AnimationOverlay.tsx` (`getAnimationOverlayStyle`
//!     phase selection and in/loop/out progress)
//!   - `player/items/text.tsx` (per-word index-based stagger gated on
//!     `animatedWordIndices`)
//!
//! Renderers and executors receive only the canonical per-word values
//! (opacity, offsets, scale, rotation) produced here. They never learn what
//! "SlideRight", "PopUp", "Flip", etc. mean.


pub mod config;
pub mod easing;
pub mod pipeline;
pub mod styles;

pub use config::*;
pub use easing::*;
pub use pipeline::*;
pub use styles::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_browser_ref;
