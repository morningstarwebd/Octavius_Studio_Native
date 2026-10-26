//! Integrity failure tests.
//!
//! Verifies that SHA-256 checksum mismatches are detected and distinguished
//! from missing-binaries and version-mismatch errors.

use ner_decoder::ffmpeg::diagnostics::FfmpegIntegrityError;
use ner_decoder::ffmpeg::resolver::{
    validate_pinned_build, PinnedBuild, PINNED_FFMPEG_HASH, PINNED_FFPROBE_HASH,
};
use ner_decoder::ffmpeg::version::{validate_integrity, ValidatedBuild};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// Writes a fake binary file with given bytes at the given path.
fn write_fake_binary(path: &PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = fs::File::create(path)?;
    f.write_all(bytes)?;
    Ok(())
}

/// [Test] checksum mismatch is detected as Integrity error.
#[test]
fn checksum_mismatch_is_integrity_error() {
    let dir = std::env::temp_dir().join(format!("ner-integrity-test-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let fake_path = dir.join("ffmpeg-fake.exe");
    // Write wrong bytes (not the real ffmpeg).
    write_fake_binary(&fake_path, b"not ffmpeg").expect("write fake");

    let result = validate_integrity(&fake_path, PINNED_FFMPEG_HASH);
    assert!(result.is_err(), "wrong hash should fail");
    match result.err().unwrap() {
        FfmpegIntegrityError::ChecksumMismatch {
            path,
            actual,
            expected,
        } => {
            assert!(path.contains("ffmpeg-fake.exe"));
            assert_ne!(actual, expected);
            assert_eq!(expected, PINNED_FFMPEG_HASH);
        }
        other => panic!("expected ChecksumMismatch, got {other:?}"),
    }
    let _ = fs::remove_dir_all(&dir);
}

/// [Test] unreadable file is a ReadError, not ChecksumMismatch.
#[test]
fn unreadable_file_is_read_error() {
    let dir = std::env::temp_dir().join(format!("ner-readerr-test-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let fake_path = dir.join("nonexistent.exe");

    let result = validate_integrity(&fake_path, PINNED_FFMPEG_HASH);
    assert!(result.is_err(), "missing file should fail");
    match result.err().unwrap() {
        FfmpegIntegrityError::ReadError { path, .. } => {
            assert!(path.contains("nonexistent.exe"));
        }
        other => panic!("expected ReadError, got {other:?}"),
    }
    let _ = fs::remove_dir_all(&dir);
}

/// [Test] matching hash passes integrity validation.
#[test]
fn matching_hash_passes_integrity() {
    let dir = std::env::temp_dir().join(format!("ner-integrity-ok-test-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let fake_path = dir.join("ffmpeg-fake.exe");
    // Copy the real ffmpeg so its hash matches.
    let real_ffmpeg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ffmpeg-9.0.2-essentials_build")
        .join("bin")
        .join("ffmpeg.exe");
    fs::copy(&real_ffmpeg, &fake_path).expect("copy real ffmpeg");

    let result = validate_integrity(&fake_path, PINNED_FFMPEG_HASH);
    assert!(result.is_ok(), "matching hash should pass: {result:?}");
    let _ = fs::remove_dir_all(&dir);
}

/// [Test] missing binaries are reported as Missing, not Integrity.
#[test]
fn missing_binary_is_distinct_from_integrity() {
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
        ner_decoder::ffmpeg::resolver::FfmpegBuildError::Missing(_) => {
            // Correct: missing binary is a Missing error, not Integrity.
        }
        ner_decoder::ffmpeg::resolver::FfmpegBuildError::Integrity(_) => {
            panic!("missing binary should not be Integrity error");
        }
        ner_decoder::ffmpeg::resolver::FfmpegBuildError::Version(_) => {
            panic!("missing binary should not be Version error");
        }
    }
}

/// [Test] ValidatedBuild struct holds expected fields.
#[test]
fn validated_build_contains_expected_fields() {
    let dir = std::env::temp_dir().join(format!("ner-validated-test-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let ffmpeg_path = dir.join("ffmpeg.exe");
    let ffprobe_path = dir.join("ffprobe.exe");

    let real_ffmpeg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ffmpeg-9.0.2-essentials_build")
        .join("bin")
        .join("ffmpeg.exe");
    let real_ffprobe = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ffmpeg-9.0.2-essentials_build")
        .join("bin")
        .join("ffprobe.exe");
    fs::copy(&real_ffmpeg, &ffmpeg_path).expect("copy ffmpeg");
    fs::copy(&real_ffprobe, &ffprobe_path).expect("copy ffprobe");

    // Manually construct a ValidatedBuild (validate_pinned_build would need
    // version probing which needs real executables; this tests the struct).
    let _build = ValidatedBuild {
        ffmpeg: ffmpeg_path.clone(),
        ffprobe: ffprobe_path.clone(),
        version: "9.0.2".to_string(),
        ffmpeg_hash: PINNED_FFMPEG_HASH.to_string(),
        ffprobe_hash: PINNED_FFPROBE_HASH.to_string(),
    };

    assert_eq!(_build.version, "9.0.2");
    assert_eq!(_build.ffmpeg_hash, PINNED_FFMPEG_HASH);
    assert_eq!(_build.ffprobe_hash, PINNED_FFPROBE_HASH);

    let _ = fs::remove_dir_all(&dir);
}
