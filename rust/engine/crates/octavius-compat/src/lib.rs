//! Compatibility adapters between Octavius and the FilmCraft donor workspace.
//!
//! Octavius owns the project, timeline, UI and render/export flow. FilmCraft
//! donates pixel/audio algorithms. Every boundary crossing goes through this
//! crate so conversions live in one tested place instead of scattered inline
//! math.
//!
//! Provenance: donor conventions verified against
//! `filmcraft-main/crates/time/src/lib.rs`,
//! `filmcraft-main/crates/render/src/image.rs`,
//! `filmcraft-main/crates/render/src/effects.rs` and
//! `filmcraft-main/crates/project/src/{lib,effect,keyframe}.rs`.

pub mod ids;
pub mod pixels;
pub mod time;
