//! Native H.264 backend for the unified Octavius encoder interface.
//!
//! The codec implementation lives in `ner-h264enc` (clean-room port, MIT OR
//! Apache-2.0). This crate contains only the Octavius-specific mapping,
//! validation and capability description. It is opt-in: the default pipeline
//! still uses FFmpeg until the parity and performance gates are passed.

pub mod adapter;

pub use adapter::{native_capability, NativeH264Backend};
