//! Proxy identity, validation and playback-source selection (GAP-03 / E5).
//!
//! A proxy is a DERIVED asset of exactly one original: attaching one never
//! replaces the original path, hash or storage mode. Preview may follow an
//! ACTIVE proxy; export always resolves the original; a stale or failed proxy
//! falls back to the original, while a SELECTED-BUT-MISSING proxy is a typed
//! error -- never a silent fallback and never a black frame.
//!
//! This module owns the persisted shape and the policy. Generation jobs and
//! the project-state commands live above it.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Version of the persisted proxy shape. Bumping it means old saved proxies
/// are read through an explicit migration, never guessed.
pub const PROXY_SCHEMA_VERSION: u32 = 1;

/// The encode profile that produced a proxy. Dimensions never upscale and are
/// always even (yuv420p chroma pairing - the same rule as the preview codec).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyProfile {
    /// Stable profile name. Part of the proxy identity.
    pub id: String,
    /// Longest edge of the proxy, in pixels.
    pub max_long_edge: u32,
    pub crf: u8,
    /// 1 = all-intra (seek-exact).
    pub gop: u32,
    /// Generator semantics version. Part of the proxy identity.
    pub generator_version: u32,
}

impl ProxyProfile {
    /// The v1 profile: all-intra H.264 MP4, 720p long edge, CRF 20, no audio.
    pub fn v1() -> Self {
        Self {
            id: "h264-mp4-yuv420p-720p-crf20".to_string(),
            max_long_edge: 1280,
            crf: 20,
            gop: 1,
            generator_version: 1,
        }
    }

    /// Proxy dimensions for a source of `src_width` x `src_height`:
    /// preserve aspect, never upscale, always even. `(0, 0)` means the source
    /// dimensions are unusable (a proxy must not be attempted).
    pub fn dimensions(&self, src_width: u32, src_height: u32) -> (u32, u32) {
        if src_width < 2 || src_height < 2 {
            return (0, 0);
        }
        let (w, h) = (src_width as f64, src_height as f64);
        let scale = (self.max_long_edge as f64 / w.max(h)).min(1.0);
        let even = |v: f64| -> u32 { ((v * scale).floor() as u32).max(2) & !1 };
        (
            even(w).min(src_width & !1).max(2),
            even(h).min(src_height & !1).max(2),
        )
    }
}

/// Lifecycle of one attached proxy. `Ready` is the only state preview may
/// decode; everything else is either a fallback (`Stale`, `Failed`) or a typed
/// error when the proxy is selected (`Missing`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum ProxyStatus {
    #[default]
    Ready,
    /// The proxy file is gone (deleted, moved or never materialized).
    Missing {
        #[serde(rename = "checkedAtMs")]
        checked_at_ms: u64,
    },
    /// The original changed since generation; regenerate to refresh.
    Stale { reason: String },
    /// Generation or validation failed; the reason is kept for the user.
    Failed { reason: String },
}

/// Persisted proxy reference attached to one original asset.
///
/// Identity is content-based (`proxy_identity`), so renaming or moving the
/// proxy file invalidates `path` but not identity -- relink repairs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyMediaRef {
    /// Id of the derived asset in the media registry.
    pub proxy_asset_id: String,
    /// SHA-256 of the proxy bytes (blob identity / GC handle).
    pub blob_hash: String,
    /// Absolute path of the proxy file.
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub profile_id: String,
    pub generator_version: u32,
    /// Content hash of the original this proxy was made from, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_content_hash: Option<String>,
    /// Per-asset activation. Export ignores it by contract.
    pub active: bool,
    pub status: ProxyStatus,
}

/// Stable, content-based proxy identity.
///
/// Deliberately excludes the proxy file's path and mtime: the same original,
/// profile and generator produce the same identity wherever the bytes live,
/// so a moved proxy can be relinked instead of regenerated.
pub fn proxy_identity(
    original_identity: &str,
    profile_id: &str,
    generator_version: u32,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"proxy:v1\0");
    hasher.update(original_identity.as_bytes());
    hasher.update(b"\0");
    hasher.update(profile_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(generator_version.to_le_bytes());
    format!("{:x}", hasher.finalize())
}

/// Structural validation of an attached proxy.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProxyValidationError {
    #[error("proxy asset id is empty")]
    EmptyAssetId,
    #[error("proxy path must be absolute, got {0:?}")]
    PathNotAbsolute(String),
    #[error("proxy dimensions must be positive and even, got {0}x{1}")]
    InvalidDimensions(u32, u32),
    #[error("proxy blob hash must be 64 lowercase hex characters")]
    InvalidBlobHash,
}

pub fn validate(proxy: &ProxyMediaRef) -> Result<(), ProxyValidationError> {
    if proxy.proxy_asset_id.trim().is_empty() {
        return Err(ProxyValidationError::EmptyAssetId);
    }
    if !std::path::Path::new(&proxy.path).is_absolute() {
        return Err(ProxyValidationError::PathNotAbsolute(proxy.path.clone()));
    }
    if proxy.width == 0 || proxy.height == 0 || proxy.width % 2 != 0 || proxy.height % 2 != 0 {
        return Err(ProxyValidationError::InvalidDimensions(
            proxy.width,
            proxy.height,
        ));
    }
    let hash_ok = proxy.blob_hash.len() == 64
        && proxy
            .blob_hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !hash_ok {
        return Err(ProxyValidationError::InvalidBlobHash);
    }
    Ok(())
}

/// Which consumer is asking for a source path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceSelection {
    /// Interactive playback: may follow an active proxy.
    Preview,
    /// Delivery: never follows a proxy.
    Export,
}

/// The resolved source for one asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceChoice<'a> {
    Original,
    Proxy(&'a str),
}

/// A proxy was selected but cannot be used. Never converted into a fallback.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProxySelectionError {
    #[error("the active proxy is missing on disk")]
    SelectedProxyMissing,
    #[error("the active proxy is invalid: {0}")]
    InvalidProxy(String),
}

/// The one selection rule, shared by preview and export call sites.
///
/// - Export ALWAYS resolves the original, whatever the proxy says.
/// - Preview follows an active proxy only while it is `Ready` and present.
/// - A selected proxy that is `Missing` (or vanished while `Ready`) is a typed
///   error, not a fallback.
/// - `Stale` and `Failed` proxies fall back to the original: the original is
///   always a correct picture, just not the fast one.
pub fn select_source(
    proxy: Option<&ProxyMediaRef>,
    selection: SourceSelection,
    proxy_file_exists: bool,
) -> Result<SourceChoice<'_>, ProxySelectionError> {
    if selection == SourceSelection::Export {
        return Ok(SourceChoice::Original);
    }
    let Some(proxy) = proxy else {
        return Ok(SourceChoice::Original);
    };
    if !proxy.active {
        return Ok(SourceChoice::Original);
    }
    match &proxy.status {
        ProxyStatus::Missing { .. } => Err(ProxySelectionError::SelectedProxyMissing),
        ProxyStatus::Stale { .. } | ProxyStatus::Failed { .. } => Ok(SourceChoice::Original),
        ProxyStatus::Ready => {
            if !proxy_file_exists {
                return Err(ProxySelectionError::SelectedProxyMissing);
            }
            validate(proxy).map_err(|e| ProxySelectionError::InvalidProxy(e.to_string()))?;
            Ok(SourceChoice::Proxy(proxy.path.as_str()))
        }
    }
}

/// True when the proxy was built from a different original identity.
///
/// `None` on either side is "cannot prove stale": an unhashed original or a
/// proxy made before hashing existed must not be invalidated by a guess.
pub fn is_stale(proxy: &ProxyMediaRef, current_source_content_hash: Option<&str>) -> bool {
    match (&proxy.source_content_hash, current_source_content_hash) {
        (Some(built), Some(current)) => built != current,
        _ => false,
    }
}

/// Recompute the persisted status from observable facts. Idempotent and
/// side-effect free: callers persist the result through the project state.
pub fn refreshed_status(
    proxy: &ProxyMediaRef,
    file_exists: bool,
    current_source_content_hash: Option<&str>,
    now_ms: u64,
) -> ProxyStatus {
    if is_stale(proxy, current_source_content_hash) {
        return ProxyStatus::Stale {
            reason: "original content changed since generation".to_string(),
        };
    }
    if !file_exists {
        return ProxyStatus::Missing {
            checked_at_ms: now_ms,
        };
    }
    ProxyStatus::Ready
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxy() -> ProxyMediaRef {
        ProxyMediaRef {
            proxy_asset_id: "proxy-a1".into(),
            blob_hash: "a".repeat(64),
            path: "C:/projects/p1/proxies/a1_720p.mp4".into(),
            width: 1280,
            height: 720,
            profile_id: ProxyProfile::v1().id,
            generator_version: 1,
            source_content_hash: Some("orig-hash".into()),
            active: true,
            status: ProxyStatus::Ready,
        }
    }

    #[test]
    fn identity_is_content_based_not_path_based() {
        let a = proxy_identity("orig-hash", "p720", 1);
        // Same inputs, different call: identical identity.
        assert_eq!(a, proxy_identity("orig-hash", "p720", 1));
        // Path is not an input at all: moving the proxy cannot change it.
        let mut moved = proxy();
        moved.path = "D:/elsewhere/a1.mp4".into();
        assert_eq!(
            proxy_identity("orig-hash", &moved.profile_id, moved.generator_version),
            proxy_identity("orig-hash", &proxy().profile_id, proxy().generator_version)
        );
        // A different original, profile or generator version changes it.
        assert_ne!(a, proxy_identity("other-hash", "p720", 1));
        assert_ne!(a, proxy_identity("orig-hash", "p1080", 1));
        assert_ne!(a, proxy_identity("orig-hash", "p720", 2));
    }

    #[test]
    fn dimensions_never_upscale_and_stay_even() {
        let p = ProxyProfile::v1();
        assert_eq!(p.dimensions(3840, 2160), (1280, 720));
        assert_eq!(p.dimensions(1920, 1080), (1280, 720));
        // Already small: unchanged, never upscaled.
        assert_eq!(p.dimensions(1280, 720), (1280, 720));
        assert_eq!(p.dimensions(640, 360), (640, 360));
        // Odd source: result is even and never larger than the source.
        let (w, h) = p.dimensions(1921, 1081);
        assert_eq!((w, h), (1280, 720));
        assert!(w % 2 == 0 && h % 2 == 0);
        let (w, h) = p.dimensions(1920, 1081);
        assert!(w % 2 == 0 && h % 2 == 0 && h <= 1081);
        // Unusable source: no proxy attempt.
        assert_eq!(p.dimensions(0, 0), (0, 0));
        assert_eq!(p.dimensions(1, 1), (0, 0));
        // Portrait keeps the long edge on height.
        assert_eq!(p.dimensions(2160, 3840), (720, 1280));
    }

    #[test]
    fn validation_rejects_relative_path_odd_dims_and_bad_hash() {
        assert_eq!(validate(&proxy()), Ok(()));
        for (mutate, expected) in [
            (
                Box::new(|p: &mut ProxyMediaRef| p.path = "relative/a.mp4".into())
                    as Box<dyn Fn(&mut ProxyMediaRef)>,
                ProxyValidationError::PathNotAbsolute("relative/a.mp4".into()),
            ),
            (
                Box::new(|p: &mut ProxyMediaRef| p.width = 1281),
                ProxyValidationError::InvalidDimensions(1281, 720),
            ),
            (
                Box::new(|p: &mut ProxyMediaRef| p.blob_hash = "XYZ".into()),
                ProxyValidationError::InvalidBlobHash,
            ),
            (
                Box::new(|p: &mut ProxyMediaRef| p.proxy_asset_id = " ".into()),
                ProxyValidationError::EmptyAssetId,
            ),
        ] {
            let mut p = proxy();
            mutate(&mut p);
            assert_eq!(validate(&p), Err(expected));
        }
    }

    #[test]
    fn selection_preview_may_follow_export_never_does() {
        let p = proxy();
        // Active, ready, present: preview follows, export does not.
        assert_eq!(
            select_source(Some(&p), SourceSelection::Preview, true),
            Ok(SourceChoice::Proxy(p.path.as_str()))
        );
        assert_eq!(
            select_source(Some(&p), SourceSelection::Export, true),
            Ok(SourceChoice::Original)
        );
        // Export ignores even a broken proxy state entirely.
        let mut broken = p.clone();
        broken.status = ProxyStatus::Missing { checked_at_ms: 1 };
        assert_eq!(
            select_source(Some(&broken), SourceSelection::Export, false),
            Ok(SourceChoice::Original)
        );
        // Inactive: original for preview too.
        let mut inactive = p.clone();
        inactive.active = false;
        assert_eq!(
            select_source(Some(&inactive), SourceSelection::Preview, true),
            Ok(SourceChoice::Original)
        );
        // No proxy at all.
        assert_eq!(
            select_source(None, SourceSelection::Preview, true),
            Ok(SourceChoice::Original)
        );
    }

    #[test]
    fn selection_missing_is_an_error_while_stale_and_failed_fallback() {
        let mut p = proxy();
        p.status = ProxyStatus::Missing { checked_at_ms: 7 };
        assert_eq!(
            select_source(Some(&p), SourceSelection::Preview, false),
            Err(ProxySelectionError::SelectedProxyMissing)
        );
        // Ready but the file vanished: same typed error, no silent fallback.
        let ready = proxy();
        assert_eq!(
            select_source(Some(&ready), SourceSelection::Preview, false),
            Err(ProxySelectionError::SelectedProxyMissing)
        );
        // Stale and failed fall back to the original (always a correct picture).
        for status in [
            ProxyStatus::Stale { reason: "r".into() },
            ProxyStatus::Failed { reason: "r".into() },
        ] {
            let mut p = proxy();
            p.status = status;
            assert_eq!(
                select_source(Some(&p), SourceSelection::Preview, true),
                Ok(SourceChoice::Original)
            );
        }
    }

    #[test]
    fn staleness_requires_a_provable_hash_mismatch() {
        let p = proxy();
        assert!(!is_stale(&p, Some("orig-hash")), "same hash is fresh");
        assert!(is_stale(&p, Some("changed")), "different hash is stale");
        assert!(!is_stale(&p, None), "unknown current hash cannot prove stale");
        let mut no_hash = proxy();
        no_hash.source_content_hash = None;
        assert!(!is_stale(&no_hash, Some("anything")));
    }

    #[test]
    fn refreshed_status_prefers_stale_then_missing_then_ready() {
        let p = proxy();
        assert_eq!(
            refreshed_status(&p, true, Some("changed"), 9),
            ProxyStatus::Stale {
                reason: "original content changed since generation".into()
            }
        );
        assert_eq!(
            refreshed_status(&p, false, Some("orig-hash"), 9),
            ProxyStatus::Missing { checked_at_ms: 9 }
        );
        assert_eq!(refreshed_status(&p, true, Some("orig-hash"), 9), ProxyStatus::Ready);
    }

    #[test]
    fn proxy_ref_round_trips_through_json() {
        let p = proxy();
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["proxyAssetId"], serde_json::json!("proxy-a1"));
        assert_eq!(json["status"]["state"], serde_json::json!("ready"));
        let back: ProxyMediaRef = serde_json::from_value(json).unwrap();
        assert_eq!(back, p);
        // Absent source hash serializes omitted and reads back as None.
        let mut no_hash = proxy();
        no_hash.source_content_hash = None;
        let json = serde_json::to_value(&no_hash).unwrap();
        assert!(json.get("sourceContentHash").is_none());
        let back: ProxyMediaRef = serde_json::from_value(json).unwrap();
        assert_eq!(back.source_content_hash, None);
    }
}
