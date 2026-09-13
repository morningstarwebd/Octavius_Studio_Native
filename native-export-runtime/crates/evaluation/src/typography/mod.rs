//! Typography technology boundary.
//!
//! Ownership model (see specs/canonical-text-schema/typography-export-plan.md):
//! - `animation` — animation technologies producing `TypographyDynamicState`
//!   (caption karaoke via `crate::word_animation`, gallery family here)
//! - `reveal`    — mask/reveal technology (typewriter wipe today)
//!
//! Legacy engines (`typography_eval.rs`, `word_resolve.rs`, `word_animation.rs`,
//! `text_render_ir.rs`) remain top-level until a dedicated move-refactor; this
//! module is the canonical namespace new code must live under.

pub mod animation;
pub mod reveal;
