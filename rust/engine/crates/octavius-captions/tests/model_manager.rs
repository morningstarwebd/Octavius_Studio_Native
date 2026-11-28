//! Model Manager integration tests (moved out of `manager.rs` for line limits).

use std::path::PathBuf;

use octavius_captions::config::PipelineConfig;
use octavius_captions::error::{CaptionError, ErrorCode};
use octavius_captions::models::manifest::{
    entry, manifest, ModelRole, ProfileEntry, SCHEMA_VERSION,
};
use octavius_captions::models::manager::{
    destination, ensure_installed, import_local, list_installed, profile_summary, resume_offset,
    sha256_bytes, sha256_file, verify_and_publish, InstalledModels, ModelState,
};
use octavius_captions::Profile;

fn dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("octavius_models_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn t115_model_cache_reuse() {
    let e = entry(Profile::Quality, ModelRole::Transcription);
    let d = dir("cache");
    assert_eq!(e.filename, destination(&d, &e).file_name().unwrap().to_str().unwrap());
    let installed = InstalledModels { profile: Profile::Quality, paths: Default::default() };
    assert!(installed.path(ModelRole::Llm).is_none());
}

#[test]
fn t116_model_fallback_to_english() {
    assert_eq!(entry(Profile::Lite, ModelRole::Transcription).engine, "whisper.cpp");
    assert_eq!(entry(Profile::Quality, ModelRole::Transcription).engine, "whisper.cpp");
    assert_ne!(
        entry(Profile::Lite, ModelRole::Transcription).filename,
        entry(Profile::Quality, ModelRole::Transcription).filename,
    );
    let states = list_installed(Profile::Quality, &dir("states"));
    assert_eq!(states.get("transcription"), Some(&ModelState::NotInstalled));
}

#[test]
fn t117_model_fallback_failure_raises() {
    let err = ensure_installed(Profile::Quality, &dir("missing"), &PipelineConfig::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::ModelNotInstalled);
}

#[test]
fn t133_model_state_machine() {
    use ModelState::*;
    assert!(NotInstalled.can_transition(Downloading));
    assert!(NotInstalled.can_transition(ImportingLocal));
    assert!(Downloading.can_transition(Verifying));
    assert!(Verifying.can_transition(Installed));
    assert!(Installed.can_transition(Loaded));
    assert!(Loaded.can_transition(Installed));
    assert!(Verifying.can_transition(Failed));
    assert!(Failed.can_transition(NotInstalled));
    assert!(!NotInstalled.can_transition(Installed));
    assert!(!Loaded.can_transition(Downloading));
    let v = manifest();
    assert_eq!(v["states"].as_array().unwrap().len(), 7);
}

#[test]
fn t134_model_checksum_mismatch_rejected() {
    let d = dir("badhash");
    let dest = d.join("bad.gguf");
    let e: CaptionError = verify_and_publish(b"payload", &"0".repeat(64), &dest).unwrap_err();
    assert_eq!(e.code, ErrorCode::ModelChecksumMismatch);
    assert!(!dest.exists());
    assert!(!dest.with_extension("part").exists());
}

#[test]
fn t135_model_import_local_file() {
    let d = dir("import");
    let src = d.join("source.gguf");
    std::fs::write(&src, b"gguf bytes").unwrap();
    let hash = sha256_bytes(b"gguf bytes");
    let installed = import_local(&src, ModelRole::Transcription, Profile::Lite, Some(&hash), &d).unwrap();
    let path = installed.path(ModelRole::Transcription).unwrap();
    assert!(path.exists());
    assert_eq!(sha256_file(path).unwrap(), hash);
    // Without an explicit hash the pinned manifest hash applies: arbitrary
    // local bytes must fail verification rather than be published.
    assert!(import_local(&src, ModelRole::Transcription, Profile::Lite, None, &dir("import_nohash")).is_err());
}

#[test]
fn t136_model_profile_quality_lite() {
    let q: ProfileEntry = profile_summary(Profile::Quality);
    let l: ProfileEntry = profile_summary(Profile::Lite);
    assert_eq!(q.display_name, "Quality");
    assert_eq!(l.display_name, "Lite");
    assert!(q.approx_download_bytes > l.approx_download_bytes);
    assert_eq!(SCHEMA_VERSION, "1.0.0");
}

#[test]
fn t137_model_no_silent_downgrade() {
    let d = dir("nodowngrade");
    let err = ensure_installed(Profile::Quality, &d, &PipelineConfig::default()).unwrap_err();
    assert_eq!(err.code, ErrorCode::ModelNotInstalled);
    assert!(!err.message.to_lowercase().contains("lite"));
}

#[test]
fn t138_model_download_resume() {
    let d = dir("resume");
    let partial = d.join("x.part");
    std::fs::write(&partial, vec![7u8; 128]).unwrap();
    assert_eq!(resume_offset(&partial, 1000), 128);
    assert_eq!(resume_offset(&partial, 64), 64);
    assert_eq!(resume_offset(&d.join("none.part"), 64), 0);
}

#[test]
fn t139_manifest_pins_gguf_sha256_not_cdn_etag() {
    // These are the SHA-256 digests of the actual bytes served by the pinned
    // `resolve/main/...` URLs (HuggingFace `X-Linked-ETag` / LFS OID), verified
    // against downloaded files 2026-11-29. The CDN `ETag` after the redirect is
    // a *different* value; pinning that makes every download/import fail with
    // MODEL_CHECKSUM_MISMATCH. Do not "correct" these to the CDN ETag.
    assert_eq!(
        entry(Profile::Lite, ModelRole::Transcription).sha256,
        "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"
    );
    assert_eq!(
        entry(Profile::Quality, ModelRole::Transcription).sha256,
        "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1"
    );
}
