//! Vendor-raw format detection for the preview path.
//!
//! Some professional camera formats — Blackmagic RAW, RED RAW, ARRIRAW and
//! CinemaDNG — cannot be decoded by GStreamer. They need the vendor's own SDK,
//! which this build does not ship. Trying to open one anyway spawns a decoder
//! that fails, and the user sees a black monitor with a generic "could not be
//! opened" reason that names neither the format nor the missing piece.
//!
//! This module recognises those formats from the file EXTENSION so the provider
//! cache can refuse them with a typed, attributable diagnostic *before* any
//! decoder is spawned.
//!
//! Scope boundary: this is a DETECTION + REFUSAL layer, **not** SDK
//! integration. A genuine vendor-raw clip is still not playable in preview.
//! The point is that the refusal names the format and the SDK it needs instead
//! of failing silently or generically.
//!
//! Detection is deliberately conservative. Only extensions that unambiguously
//! denote a vendor-only raw format are refused:
//!
//! * `.braw` — Blackmagic RAW
//! * `.r3d`  — RED RAW
//! * `.ari`  — ARRIRAW
//! * `.cdng` — CinemaDNG
//!
//! `.dng` is deliberately **not** refused: it is also Adobe's ordinary
//! decodable still-image format, and treating every `.dng` as vendor-only would
//! refuse media that plays fine. A vendor-raw file carrying a normal extension
//! still fails closed as `MediaOpenFailed` (no invented pixels); it simply does
//! not receive the specialised hint.

use std::fmt;
use std::path::Path;

/// A camera-raw container that only the vendor SDK can decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VendorSdkFormat {
    BlackmagicRaw,
    RedRaw,
    ArriRaw,
    CinemaDng,
}

impl VendorSdkFormat {
    /// The product name used in diagnostics.
    pub fn label(self) -> &'static str {
        match self {
            Self::BlackmagicRaw => "Blackmagic RAW",
            Self::RedRaw => "RED RAW",
            Self::ArriRaw => "ARRIRAW",
            Self::CinemaDng => "CinemaDNG",
        }
    }
}

impl fmt::Display for VendorSdkFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// The vendor-raw format `path` names by extension, if any.
///
/// Case-insensitive. Returns `None` for anything that is not an unambiguous
/// vendor-only raw extension (see the module docs).
pub fn vendor_format_for_path(path: &Path) -> Option<VendorSdkFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "braw" => Some(VendorSdkFormat::BlackmagicRaw),
        "r3d" => Some(VendorSdkFormat::RedRaw),
        "ari" => Some(VendorSdkFormat::ArriRaw),
        "cdng" => Some(VendorSdkFormat::CinemaDng),
        _ => None,
    }
}
