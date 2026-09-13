//! Octavius Studio Native — Media asset system
//!
//! Content-addressed asset identity: `SHA-256(content)` as `asset://sha256:<hex>`.
//! Durable storage under `%LOCALAPPDATA%\OctaviusStudio\` (never `%TEMP%`).

pub mod asset_id;
pub mod probe;
pub mod registry;
pub mod thumbnail;

pub use asset_id::{AssetId, compute_sha256};
pub use probe::{MediaProbe, ProbeError, probe_file};
pub use registry::{AssetEntry, AssetRegistry, RegistryError};
pub use thumbnail::{Thumbnail, WaveformPeaks};
