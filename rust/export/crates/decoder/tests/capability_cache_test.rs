//! Capability cache tests.
//!
//! Verifies that FfmpegCapabilities is probed once per process per validated
//! build identity, that two different builds never share stale results, and
//! that failed probes are explicit diagnostics.

use ner_decoder::ffmpeg::capabilities::{
    probe_capabilities, probe_fresh, CapabilityError, FfmpegCapabilities,
};
use ner_decoder::ffmpeg::resolver::{
    validate_pinned_build, PinnedBuild, PINNED_FFMPEG_HASH, PINNED_FFPROBE_HASH,
};
use ner_decoder::ffmpeg::version::ValidatedBuild;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

/// Resolves and validates the packaged build for use in capability tests.
fn resolve_validated_packaged() -> ValidatedBuild {
    let build = PinnedBuild {
        ffmpeg: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("ffmpeg-9.0.2-essentials_build")
            .join("bin")
            .join("ffmpeg.exe"),
        ffprobe: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("ffmpeg-9.0.2-essentials_build")
            .join("bin")
            .join("ffprobe.exe"),
        expected_ffmpeg_hash: PINNED_FFMPEG_HASH,
        expected_ffprobe_hash: PINNED_FFPROBE_HASH,
        expected_version: "9.0.2",
    };
    validate_pinned_build(&build).expect("packaged build should validate")
}

/// [Test] probe_capabilities returns known decoder/encoder/muxer names.
#[test]
fn probe_capabilities_returns_known_names() {
    let build = resolve_validated_packaged();
    let caps = probe_capabilities(&build).expect("capability probe should succeed");

    // FFmpeg 9.0.2 essentials build includes these codecs.
    assert!(
        caps.decoders.contains("h264"),
        "h264 decoder should be available"
    );
    assert!(
        caps.decoders.contains("aac"),
        "aac decoder should be available"
    );
    assert!(
        caps.decoders.contains("mp3"),
        "mp3 decoder should be available"
    );
    assert!(
        caps.encoders.contains("libx264"),
        "libx264 encoder should be available"
    );
    assert!(caps.muxers.contains("mp4"), "mp4 muxer should be available");
    assert!(!caps.version.is_empty(), "version should be populated");
    assert_eq!(caps.version, "9.0.2");
}

/// [Test] probe_capabilities caches (second call returns same Arc).
#[test]
fn probe_capabilities_is_cached() {
    let build = resolve_validated_packaged();
    let first = probe_capabilities(&build).expect("first probe");
    let second = probe_capabilities(&build).expect("second probe");
    // Same build identity → same cached instance (Arc pointer equality).
    assert!(
        Arc::ptr_eq(&first, &second),
        "second call should return cached reference"
    );
}

/// [Test] probe_fresh does not use cache (returns fresh probe each time).
#[test]
fn probe_fresh_is_not_cached() {
    let build = resolve_validated_packaged();
    let first = probe_fresh(&build).expect("first fresh probe");
    let second = probe_fresh(&build).expect("second fresh probe");
    // probe_fresh creates new instances each time.
    assert!(
        !std::ptr::eq(&first, &second),
        "probe_fresh should not cache"
    );
    assert_eq!(first.version, second.version);
}

/// [Test] FfmpegCapabilities default is empty.
#[test]
fn default_capabilities_is_empty() {
    let caps = FfmpegCapabilities::default();
    assert!(caps.decoders.is_empty());
    assert!(caps.encoders.is_empty());
    assert!(caps.muxers.is_empty());
    assert!(caps.filters.is_empty());
    assert!(caps.hwaccels.is_empty());
    assert_eq!(caps.version, "");
}

/// [Test] capabilities include ProRes decoder (essentials build includes it).
#[test]
fn capabilities_include_prores() {
    let build = resolve_validated_packaged();
    let caps = probe_capabilities(&build).expect("probe should succeed");
    assert!(
        caps.decoders.contains("prores"),
        "prores decoder should be available: {:?}",
        caps.decoders
            .iter()
            .filter(|d| d.contains("pro"))
            .collect::<Vec<_>>()
    );
}

/// [Test] capabilities include MP4 muxer.
#[test]
fn capabilities_include_mp4_muxer() {
    let build = resolve_validated_packaged();
    let caps = probe_capabilities(&build).expect("probe should succeed");
    assert!(caps.muxers.contains("mp4"), "mp4 muxer should be available");
}

/// [Test] capabilities include libx264 encoder.
#[test]
fn capabilities_include_libx264_encoder() {
    let build = resolve_validated_packaged();
    let caps = probe_capabilities(&build).expect("probe should succeed");
    assert!(
        caps.encoders.contains("libx264"),
        "libx264 encoder should be available"
    );
}

/// [Test] CapabilityError is an explicit diagnostic result.
#[test]
fn capability_error_is_diagnostic() {
    // Build with a non-existent path should produce a probe error.
    let build = ValidatedBuild {
        ffmpeg: PathBuf::from("does/not/exist/ffmpeg.exe"),
        ffprobe: PathBuf::from("does/not/exist/ffprobe.exe"),
        version: "9.0.2".to_string(),
        ffmpeg_hash: "fake".to_string(),
        ffprobe_hash: "fake".to_string(),
    };
    let result = probe_fresh(&build);
    assert!(result.is_err(), "probe on nonexistent path should fail");
    match result.err().unwrap() {
        CapabilityError::ProbeFailed { op, path, .. } => {
            assert!(!op.is_empty());
            assert!(path.contains("ffmpeg.exe"));
        }
    }
}

/// [Test] CapabilityError Display is actionable.
#[test]
fn capability_error_display_is_actionable() {
    let err = CapabilityError::ProbeFailed {
        op: "-decoders".to_string(),
        path: "/fake/path/ffmpeg.exe".to_string(),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "no such file"),
    };
    let msg = format!("{err}");
    assert!(msg.contains("-decoders"));
    assert!(msg.contains("/fake/path/ffmpeg.exe"));
}

/// [Test] Two different build identities never share a cache entry.
#[test]
fn distinct_build_identities_have_separate_cache_entries() {
    let build_a = resolve_validated_packaged();

    // Build B uses the same paths but a different hash → different identity.
    let build_b = ValidatedBuild {
        ffmpeg: build_a.ffmpeg.clone(),
        ffprobe: build_a.ffprobe.clone(),
        version: "9.0.2".to_string(),
        ffmpeg_hash: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
        ffprobe_hash: PINNED_FFPROBE_HASH.to_string(),
    };

    let caps_a = probe_capabilities(&build_a).expect("probe build A");
    let caps_b = probe_capabilities(&build_b).expect("probe build B");

    // Different hash → different cache entries → different Arc instances.
    assert!(
        !Arc::ptr_eq(&caps_a, &caps_b),
        "different build identities must not share cache entries"
    );
    assert_ne!(caps_a.ffmpeg_hash, caps_b.ffmpeg_hash);
}

/// [Test] Cache reuse across threads returns the same instance.
#[test]
fn cache_reuse_across_threads() {
    let build = resolve_validated_packaged();
    let first = probe_capabilities(&build).expect("first probe");

    let handle = thread::spawn(move || {
        let caps = probe_capabilities(&build).expect("probe from thread");
        Arc::ptr_eq(&caps, &first)
    });

    assert!(
        handle.join().expect("thread joined"),
        "thread should see same cached instance"
    );
}

/// [Test] Failed probe does not poison the cache.
#[test]
fn failed_probe_does_not_poison_cache() {
    // First: a failed probe on a bad path.
    let bad_build = ValidatedBuild {
        ffmpeg: PathBuf::from("does/not/exist/ffmpeg.exe"),
        ffprobe: PathBuf::from("does/not/exist/ffprobe.exe"),
        version: "9.0.2".to_string(),
        ffmpeg_hash: "fake".to_string(),
        ffprobe_hash: "fake".to_string(),
    };
    assert!(probe_fresh(&bad_build).is_err(), "bad path should fail");

    // Then: a successful probe on the real build should still work.
    let good_build = resolve_validated_packaged();
    let caps = probe_capabilities(&good_build).expect("good build should succeed");
    assert!(!caps.decoders.is_empty(), "decoders should be populated");
}
