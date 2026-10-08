//! Thin Rust-side browser backend facade.
//!
//! The real implementation is `chromium_host` (process + Win32 HWND hosting +
//! CDP). This module exists so upper layers read `browser::chromium::*`
//! rather than CEF-era paths.

pub use super::chromium_host::*;
