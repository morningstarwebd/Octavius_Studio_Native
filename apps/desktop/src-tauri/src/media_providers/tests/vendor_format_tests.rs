//! Vendor-raw detection + typed refusal.
//!
//! These tests need **no vendor SDK and no sample media**: detection is by file
//! extension, and the refusal is observable through the provider cache's
//! failure map. A vendor-raw clip must be refused *before* a decoder is
//! spawned, with a reason that names the format and the SDK it needs.

use crate::media_providers::*;
use super::fixtures::*;

#[test]
fn detects_each_vendor_extension_case_insensitively() {
    use std::path::Path;
    for (name, want) in [
        ("a.braw", VendorSdkFormat::BlackmagicRaw),
        ("a.BRAW", VendorSdkFormat::BlackmagicRaw),
        ("b.r3d", VendorSdkFormat::RedRaw),
        ("c.ari", VendorSdkFormat::ArriRaw),
        ("d.cdng", VendorSdkFormat::CinemaDng),
    ] {
        assert_eq!(vendor_format_for_path(Path::new(name)), Some(want), "{name}");
    }
}

#[test]
fn does_not_refuse_normal_or_ambiguous_extensions() {
    use std::path::Path;
    for name in ["clip.mp4", "still.png", "still.dng", "audio.wav", "noext"] {
        assert_eq!(
            vendor_format_for_path(Path::new(name)),
            None,
            "{name} must not be refused as vendor-raw"
        );
    }
}

/// END-TO-END (cache level): a vendor-raw source is refused with a typed
/// reason, recorded once, and never opened by a decoder.
#[test]
fn vendor_raw_source_is_refused_with_a_typed_error_before_any_decoder_spawns() {
    let dir = std::env::temp_dir().join("octavius-preview-vendor-raw");
    std::fs::create_dir_all(&dir).unwrap();
    // The bytes are irrelevant: detection is by extension and the refusal
    // happens before the file is opened as media.
    std::fs::write(dir.join("shot.braw"), b"\x00\x01\x02\x03").unwrap();

    let cache = MediaProviderCache::new(dir);
    let project = project_with(vec![clip_with_src("v1", "video", Some("shot.braw"))]);

    assert!(
        cache.snapshot(&project).is_empty(),
        "no decoder may open for a vendor-raw file"
    );
    assert_eq!(cache.failed_count(), 1);

    let reason = cache
        .failure_reason("shot.braw")
        .expect("failure reason must be recorded");
    assert!(
        reason.contains("external"),
        "reason must name the external SDK requirement: {reason}"
    );
    assert!(
        reason.contains("Blackmagic RAW"),
        "reason must name the detected format: {reason}"
    );
    assert_eq!(
        cache.unresolved_sources(),
        vec!["shot.braw".to_string()],
        "the frame must be able to say which clip is missing from it"
    );

    // A second snapshot must reuse the recorded refusal, not retry the open.
    assert!(cache.snapshot(&project).is_empty());
    assert_eq!(cache.failed_count(), 1);
}
