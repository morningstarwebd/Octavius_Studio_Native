//! Vendored FilmCraft donor algorithms.
//!
//! Every module here is a **copy** of working donor code from the
//! `filmcraft-main` folder in this repository, adapted only at the type
//! boundary (Octavius works on sRGB `u8` straight-alpha buffers; the donor
//! works on linear-light premultiplied `f32` images). There is **no**
//! dependency on `filmcraft-main`: nothing in Octavius may `use` donor
//! crates. Upstream fixes are pulled by re-copying the cited source and
//! updating `VENDOR.md`.
//!
//! License: each file states its donor source path; all donor code is
//! MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft contributors.
//! Full texts: `LICENSE-MIT`, `LICENSE-APACHE` in this directory.

pub mod adopted;
pub mod auto_align;
pub mod blur;
pub mod clone;
pub mod color;
pub mod cornerpin;
pub mod generate;
pub mod geom;
pub mod keying;
pub mod lens;
pub mod lights;
pub mod magnify;
pub mod mirror;
pub mod perspective;
pub mod rounded_crop;
pub mod spherize;
pub mod stylize;
pub mod temporal;
pub mod track_donor;
pub mod transform;
pub mod transitions;
pub mod turbulent;
pub mod twirl;
pub mod warp;
pub mod wave;
