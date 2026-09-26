//! octavius-media — native import pipeline identity (N12).
//!
//! TS sources:
//! - `media/storage/asset-ref.ts`, `asset-resolver.ts`, `hashing.ts`
//! - `media/probe/*` (browser-probe replaced by native probe at the edge;
//!   `mediainfo-mapper`, `probe-manager` logic transcribed)
//! - `media/kinds.ts`, `media/types.ts`
//! Browser-only modules (`browser-decoding.ts`, `decode-session.ts`,
//! `browser-probe.ts`, `opfs-media-store.ts`) get native shims here with
//! behavior tests (plan §6 N12 acceptance: mp4/webm/mp3/wav/ogg/jpg/png/svg/gif/webp).

pub mod asset_id;
pub mod media_hash;
pub mod media_probe;
pub mod media_thumb;
pub mod registry;
pub mod source;

pub use asset_id::AssetId;
pub use registry::{AssetKind, AssetRecord, AssetRegistry};
pub use source::{contain_native_asset, resolve_clip_media, resolve_media_source, ResolvedSource};
