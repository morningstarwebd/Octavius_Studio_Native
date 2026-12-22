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
pub mod blob_registry;
pub mod media_hash;
pub mod media_probe;
pub mod media_thumb;
pub mod registry;
pub mod proxy;
pub mod source;

pub use asset_id::AssetId;
pub use blob_registry::{
    DerivationType, MediaAssetEntry, MediaBlob, MediaReference, OwnerType,
    ThreeLevelMediaRegistry,
};
pub use registry::{AssetKind, AssetRecord, AssetRegistry};
pub use source::{
    contain_native_asset, resolve_clip_media, resolve_media_source,
    src_resolved_against_assets_dir, ResolvedSource,
};

/// The canonical media-format registry, re-exported.
///
/// It lives in `ner-decoder` because that is the lowest layer every crate in the
/// product depends on — including the Tauri shell's preview providers — so the
/// editor's import path, the preview decoder, the export decoder and the audio
/// mixer all answer "what is this file" from one table. Re-exported here so the
/// engine depends on `octavius-media` rather than reaching past it.
///
/// See [`ner_decoder::formats`] for the extension tables, the MIME table and the
/// magic-byte sniffer, and for why an extension is a routing hint rather than a
/// permission gate.
pub use ner_decoder::formats;
pub use ner_decoder::{class_for_extension, class_for_path, mime_for_extension, MediaClass};
