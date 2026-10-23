//! **Chromium-backed browser transport.**
//!
//! Same public contract as the old CEF module, but the browser underneath is
//! a real, packaged Chromium process that owns its own window UI: real tabs,
//! real omnibox, real downloads. Rust only manages the process, hosts the
//! browser's HWND inside the Octavius browser workspace, and talks to it over
//! CDP.
//!
//! Everything upper layers already relied on — `BrowserHost`, the research
//! pipeline, the perception engine, Agent X's tool dialect — is preserved;
//! only the substrate changed.

// Re-export common browser module dependencies so submodules can access them via super::* or super::<module>
pub(crate) use crate::browser::{
    cdp_client, diag, dispatch, downloads, events, host, interaction, region,
};

pub use std::ffi::c_void;
pub use std::collections::HashMap;
pub use std::path::{Path, PathBuf};
pub use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
pub use std::sync::mpsc;
pub use std::sync::{Arc, Mutex, MutexGuard};
pub use std::time::{Duration, Instant};

pub use crate::browser::cdp_client::CdpClient;
pub use crate::browser::dispatch::{Cancellation, Priority};
pub use crate::browser::events::DownloadState;
pub use crate::browser::host::{
    BrowserReadiness, CdpPurpose, DownloadRecord, HostSessionInfo, SurfacePlacement, TabInfo,
    TabState, CssRectWire,
};
pub use crate::browser::interaction::{Attribution, InputSignal, InteractionMonitor};
pub use crate::browser::region::{CssRect, GeometryProof, PhysicalRect, RegionPlan};
pub use crate::browser::region::CssRectWire as RegionCssRectWire;

pub mod types;
pub mod shared_state;
pub mod win32_window;
pub mod process;
pub mod diagnostics;
pub mod lifecycle;
pub mod tabs_cdp;
pub mod events_input;
#[cfg(test)]
mod tests;

pub use types::*;
pub use shared_state::*;
pub use win32_window::*;
pub use process::*;
pub use diagnostics::*;
pub use lifecycle::*;
pub use tabs_cdp::*;
pub use events_input::*;
