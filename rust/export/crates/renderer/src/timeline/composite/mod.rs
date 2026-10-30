//! CPU timeline compositing.
//!
//! `media` and `transition` were split mechanically from the single
//! `composite.rs` this folder replaces, because the project caps every source
//! file at 400 lines and the screen-recording overlay entry point had to be
//! added inside `composite_clip` (see `media`). No signature, no blend branch
//! and no debug line changed in the move; `timeline::clips` keeps calling the
//! same `pub(crate)` inherent methods on `TimelineRenderer` — an inherent impl
//! is visible crate-wide no matter which module of the crate it lives in, so no
//! re-export is needed here. `group` is the screen-recording layer's atomic
//! opacity recombine.

mod group;
mod media;
mod transition;
