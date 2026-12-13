//! CPU timeline compositing.
//!
//! `media` and `transition` were split mechanically from the single
//! `composite.rs` this folder replaces, because the project caps every source
//! file at 400 lines. No signature, no blend branch and no debug line changed
//! in the move; `timeline::clips` keeps calling the same `pub(crate)`
//! inherent methods on `TimelineRenderer` — an inherent impl is visible
//! crate-wide no matter which module of the crate it lives in, so no
//! re-export is needed here.

mod media;
mod transition;
