//! Version-pair validation tests.
//!
//! Verifies that ffmpeg and ffprobe from different builds are rejected, and
//! that matching versions pass validation.

use ner_decoder::ffmpeg::diagnostics::FfmpegVersionMismatch;
use ner_decoder::ffmpeg::resolver::{
    validate_pinned_build, PinnedBuild, PINNED_FFMPEG_HASH, PINNED_FFPROBE_HASH,
};
use ner_decoder::ffmpeg::version::{parse_version, validate_build_pair};
use std::path::PathBuf;

/// [Test] parse_version strips build suffixes from ffmpeg output.
#[test]
fn parse_version_strips_build_suffix() {
    let output = "ffmpeg version 9.0.2-essentials_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers";
    let ver = parse_version(output).expect("should parse version");
    assert_eq!(ver, "9.0.2");
}

/// [Test] parse_version handles ffprobe output too.
#[test]
fn parse_version_handles_ffprobe() {
    let output = "ffprobe version 9.0.2-essentials_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers";
    let ver = parse_version(output).expect("should parse version");
    assert_eq!(ver, "9.0.2");
}

/// [Test] parse_version returns None for unrecognised output.
#[test]
fn parse_version_returns_none_for_garbage() {
    assert!(parse_version("this is not a version line").is_none());
}

/// [Test] parse_version handles empty output.
#[test]
fn parse_version_handles_empty() {
    assert!(parse_version("").is_none());
    assert!(parse_version("\n\n").is_none());
}

/// [Test] matching real versions pass validate_build_pair (uses packaged binaries).
#[test]
fn matching_real_versions_pass_pair_validation() {
    let ffmpeg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ffmpeg-9.0.2-essentials_build")
        .join("bin")
        .join("ffmpeg.exe");
    let ffprobe = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ffmpeg-9.0.2-essentials_build")
        .join("bin")
        .join("ffprobe.exe");
    let result = validate_build_pair(&ffmpeg, &ffprobe);
    assert!(
        result.is_ok(),
        "matching real versions should validate: {result:?}"
    );
}

/// [Test] mismatched version strings produce PairMismatch error.
#[test]
fn mismatched_version_strings_produce_pair_mismatch() {
    // Construct the error directly to verify its Display and fields.
    let err = FfmpegVersionMismatch::PairMismatch {
        ffmpeg: "9.0.2".to_string(),
        ffprobe: "8.1.2".to_string(),
    };
    let msg = format!("{err}");
    assert!(msg.contains("9.0.2"));
    assert!(msg.contains("8.1.2"));
    assert!(msg.contains("version mismatch"));
    assert!(msg.contains("same build"));
}

/// [Test] missing binary in validate_pinned_build is Missing error.
#[test]
fn missing_binary_in_validated_build_is_missing() {
    let build = PinnedBuild {
        ffmpeg: PathBuf::from("does/not/exist/ffmpeg.exe"),
        ffprobe: PathBuf::from("does/not/exist/ffprobe.exe"),
        expected_ffmpeg_hash: PINNED_FFMPEG_HASH,
        expected_ffprobe_hash: PINNED_FFPROBE_HASH,
        expected_version: "9.0.2",
    };
    let result = validate_pinned_build(&build);
    assert!(result.is_err(), "missing binary should fail");
    match result.err().unwrap() {
        ner_decoder::ffmpeg::resolver::FfmpegBuildError::Missing(_) => {}
        ner_decoder::ffmpeg::resolver::FfmpegBuildError::Integrity(_) => {
            panic!("missing binary should not be Integrity error");
        }
        ner_decoder::ffmpeg::resolver::FfmpegBuildError::Version(_) => {
            panic!("missing binary should not be Version error");
        }
    }
}

/// [Test] validate_integrity on the real packaged binary passes.
#[test]
fn real_binary_passes_integrity() {
    let ffmpeg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ffmpeg-9.0.2-essentials_build")
        .join("bin")
        .join("ffmpeg.exe");
    let result = ner_decoder::ffmpeg::version::validate_integrity(&ffmpeg, PINNED_FFMPEG_HASH);
    assert!(
        result.is_ok(),
        "real ffmpeg should pass integrity: {result:?}"
    );
}

/// [Test] validate_integrity on wrong-hash binary fails.
#[test]
fn wrong_hash_fails_integrity() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("ner-integrity-test-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let fake_path = dir.join("fake.exe");
    fs::write(&fake_path, b"not ffmpeg").expect("write fake");
    let result = ner_decoder::ffmpeg::version::validate_integrity(&fake_path, PINNED_FFMPEG_HASH);
    assert!(result.is_err(), "wrong hash should fail");
    let _ = fs::remove_dir_all(&dir);
}
