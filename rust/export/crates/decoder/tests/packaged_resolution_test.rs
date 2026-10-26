//! Packaged-build resolution tests.
//!
//! Verifies that the pinned FFmpeg 9.0.2 build is resolved correctly in both
//! development (cargo test) and the resolution order (packaged before PATH).

use ner_decoder::ffmpeg::resolver::resolve_tool as resolver_resolve_tool;
use ner_decoder::split_path_entries;
use ner_decoder::{
    find_ffmpeg, find_ffprobe, PINNED_BUILD_DIR, PINNED_FFMPEG_HASH, PINNED_FFPROBE_HASH,
    PINNED_VERSION,
};
use std::fs;
use std::path::PathBuf;

/// Returns the manifest-dir staged build bin path (dev location).
fn dev_build_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(PINNED_BUILD_DIR)
        .join("bin")
}

/// [Test] find_ffmpeg resolves to the packaged build in dev mode.
#[test]
fn find_ffmpeg_uses_packaged_build_in_dev() {
    let ffmpeg = find_ffmpeg().expect("ffmpeg should resolve in dev");
    let ffmpeg_path = PathBuf::from(&ffmpeg);
    assert!(
        ffmpeg_path.starts_with(dev_build_bin()),
        "ffmpeg should resolve from the staged build dir, got {ffmpeg}"
    );
}

/// [Test] find_ffprobe resolves to the packaged build in dev mode.
#[test]
fn find_ffprobe_uses_packaged_build_in_dev() {
    let ffprobe = find_ffprobe().expect("ffprobe should resolve in dev");
    let ffprobe_path = PathBuf::from(&ffprobe);
    assert!(
        ffprobe_path.starts_with(dev_build_bin()),
        "ffprobe should resolve from the staged build dir, got {ffprobe}"
    );
}

/// [Test] env override wins over packaged build.
///
/// Uses `resolve_tool` directly with a dedicated test env var to avoid
/// mutating the process-global `OCTAVIUS_FFMPEG` (which causes flakiness
/// under parallel test execution).
#[test]
fn env_override_wins_over_packaged_build() {
    let fake = std::env::temp_dir().join("ner-test-ffmpeg-override.exe");
    fs::write(&fake, b"fake").expect("write fake ffmpeg");

    // Use a dedicated env var name so we don't collide with parallel tests.
    const TEST_ENV: &str = "NER_TEST_FFMPEG_OVERRIDE";
    let original = std::env::var_os(TEST_ENV);
    unsafe { std::env::set_var(TEST_ENV, &fake) };

    let resolved = resolver_resolve_tool(TEST_ENV, &["ffmpeg.exe"], &[], Some(PINNED_BUILD_DIR));

    // Restore.
    match original {
        Some(p) => unsafe { std::env::set_var(TEST_ENV, p) },
        None => unsafe { std::env::remove_var(TEST_ENV) },
    }
    let _ = fs::remove_file(&fake);

    assert!(
        resolved.is_some(),
        "env override should resolve: {resolved:?}"
    );
    assert_eq!(
        resolved.as_deref(),
        Some(fake.to_string_lossy().as_ref()),
        "env override should point at the fake binary"
    );
}

/// [Test] resolve_tool with build_dir=None skips the packaged step (backward
/// compat for direct callers).
#[test]
fn resolve_tool_without_build_dir_skips_packaged() {
    // Point PATH at a temp dir with a uniquely-named fake.
    let tmp = std::env::temp_dir().join(format!("ner-resolve-test-{}", std::process::id()));
    fs::create_dir_all(&tmp).expect("mkdir tmp");
    let fake_name = "ner-resolve-test-unique-tool.exe";
    fs::write(tmp.join(fake_name), b"probe").expect("write fake tool");

    let original_path = std::env::var_os("PATH");
    unsafe { std::env::set_var("PATH", &tmp) };

    let resolved = resolver_resolve_tool("NER_TEST_NO_BUILD_DIR", &[fake_name], &[], None);

    // Restore PATH before assertions.
    match original_path {
        Some(p) => unsafe { std::env::set_var("PATH", &p) },
        None => unsafe { std::env::remove_var("PATH") },
    }
    let _ = fs::remove_dir_all(&tmp);

    assert_eq!(
        resolved.as_deref(),
        Some(tmp.join(fake_name).to_string_lossy().as_ref()),
        "without build_dir, resolve_tool should find the PATH copy"
    );
}

/// [Test] PINNED constants match the recorded values.
#[test]
fn pinned_constants_match_recorded_values() {
    assert_eq!(PINNED_VERSION, "9.0.2");
    assert_eq!(PINNED_BUILD_DIR, "ffmpeg-9.0.2-essentials_build");
    assert_eq!(
        PINNED_FFMPEG_HASH,
        "3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec"
    );
    assert_eq!(
        PINNED_FFPROBE_HASH,
        "f0d36ecbbdd3bcfac3efa078c96c7271c2e68b3810595552ac3b7f17e9a65c52"
    );
}

/// [Test] split_path_entries recovers directories from quoted glued PATH.
#[test]
fn split_path_entries_recovers_quoted_glued() {
    let raw = r#""C:\a;C:\b;C:\c""#;
    let dirs = split_path_entries(std::ffi::OsStr::new(raw));
    let got: Vec<String> = dirs
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(got, vec![r"C:\a", r"C:\b", r"C:\c"]);
}

/// [Test] packaged build binaries exist on disk.
#[test]
fn packaged_build_binaries_exist() {
    let bin = dev_build_bin();
    assert!(
        bin.join("ffmpeg.exe").is_file(),
        "ffmpeg.exe missing at {:?}",
        bin
    );
    assert!(
        bin.join("ffprobe.exe").is_file(),
        "ffprobe.exe missing at {:?}",
        bin
    );
}
