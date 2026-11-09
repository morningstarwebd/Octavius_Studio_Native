//! Phase 4.3: render dependency manifest — determinism, coverage, verification.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{FontData, Project, UploadType, UploadedFile};
use octavius_vcs::operations::{
    build_render_manifest, manifest_to_json, verify_render_manifest, EXPORT_SNAPSHOT_ABI,
};
use serde_json::json;
use tempfile::tempdir;

fn fixture_with_assets(tag: &str) -> Project {
    let mut p = create_test_project(tag);
    // The shared fixture already registers two media assets (interview, broll).
    p.uploads.push(UploadedFile {
        id: "upload-a".into(), file_name: "broll.mp4".into(), file_path: "/media/broll.mp4".into(),
        file_size: 1234, content_type: "video/mp4".into(), upload_type: UploadType::Video,
        object_url: "file:///media/broll.mp4".into(), status: "completed".into(), progress: 1.0,
        created_at: 1_700_000_000_500, duration: Some(10.0), width: Some(1920), height: Some(1080),
        fps: Some(30.0), color: None, folder_id: None,
        probe: None, persist_status: None, asset_ref: Some("asset-broll-city".into()),
        decode_strategy: None, native_path: Some("/media/broll.mp4".into()), source_url: None,
    });
    p.fonts.push(FontData {
        name: "Bebas Neue".into(), post_script_name: "BebasNeue-Regular".into(),
        url: Some("https://fonts.example.test/bebas.woff2".into()),
        category: Some("sans-serif".into()), preview: None,
    });
    p
}

#[test]
fn manifest_is_deterministic_across_calls() {
    let p = fixture_with_assets("manifest_det");
    let a = build_render_manifest(&p, "0.1.0");
    let b = build_render_manifest(&p, "0.1.0");
    assert_eq!(a, b, "identical project + version must yield byte-identical manifests");
    assert_eq!(a.manifest_sha256, b.manifest_sha256);
    // Same content, different in-memory map order: rebuild from a re-serialized project.
    let roundtrip: Project = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(a.manifest_sha256, build_render_manifest(&roundtrip, "0.1.0").manifest_sha256);
}

#[test]
fn manifest_covers_media_uploads_fonts_and_abi() {
    let p = fixture_with_assets("manifest_cov");
    let m = build_render_manifest(&p, "0.1.0");
    let kinds: Vec<&str> = m.entries.iter().map(|e| e.kind.as_str()).collect();
    assert!(kinds.contains(&"media_asset"));
    assert!(kinds.contains(&"upload"));
    assert!(kinds.contains(&"font"));
    assert!(kinds.contains(&"render_abi"));
    assert!(kinds.contains(&"mask_segmentation_runtime"));
    assert_eq!(m.render_abi, EXPORT_SNAPSHOT_ABI);
    // Fixture ships maskOpacity in clip details, so mask runtime is REQUIRED.
    let mask = m.entries.iter().find(|e| e.kind == "mask_segmentation_runtime").unwrap();
    assert!(mask.required);
    // Strip the mask details -> entry flips to optional.
    let mut minimal = p.clone();
    for clip in minimal.clips.values_mut() {
        if let Some(d) = clip.details.as_object_mut() {
            d.retain(|k, _| !k.to_ascii_lowercase().starts_with("mask"));
        }
        clip.rotoscope_matte_set_id = None;
        clip.is_rotoscope_subject = false;
    }
    let m2 = build_render_manifest(&minimal, "0.1.0");
    let mask2 = m2.entries.iter().find(|e| e.kind == "mask_segmentation_runtime").unwrap();
    assert!(!mask2.required, "mask runtime must be optional when no mask/rotoscope state remains");
    // media asset carries the project's recorded integrity (fixture's broll asset)
    let expect = p.media_assets.iter().find(|a| a.id == "asset-broll-city").unwrap()
        .provenance.as_ref().unwrap().sha256.clone();
    let asset = m.entries.iter().find(|e| e.id == "asset-broll-city").unwrap();
    assert_eq!(asset.integrity_sha256.as_deref(), Some(expect.as_str()));
    // entries sorted by (kind, id) — deterministic output contract
    let mut sorted = m.entries.clone();
    sorted.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.id.cmp(&b.id)));
    assert_eq!(m.entries, sorted);
}

#[test]
fn manifest_marks_mask_runtime_required_when_rotoscope_state_present() {
    let mut p = fixture_with_assets("manifest_mask");
    let clip = p.clips.values_mut().next().unwrap();
    clip.rotoscope_matte_set_id = Some("matte-1".into());
    let m = build_render_manifest(&p, "0.1.0");
    let mask = m.entries.iter().find(|e| e.kind == "mask_segmentation_runtime").unwrap();
    assert!(mask.required, "mask segmentation is required when a rotoscope matte set exists");
}

#[test]
fn manifest_marks_mask_runtime_required_via_details_key() {
    let mut p = fixture_with_assets("manifest_mask_details");
    let clip = p.clips.values_mut().next().unwrap();
    let mut d = clip.details.as_object().cloned().unwrap_or_default();
    d.insert("maskOpacity".into(), json!(0.4));
    clip.details = serde_json::Value::Object(d);
    let m = build_render_manifest(&p, "0.1.0");
    let mask = m.entries.iter().find(|e| e.kind == "mask_segmentation_runtime").unwrap();
    assert!(mask.required);
}

#[test]
fn verify_manifest_reports_missing_and_integrity_failures() {
    let dir = tempdir().unwrap();
    let p = fixture_with_assets("manifest_verify");
    let m = build_render_manifest(&p, "0.1.0");
    // Nothing on disk -> media asset + upload required entries report missing.
    let resolver = |_: &str| None;
    let report = verify_render_manifest(&m, &resolver);
    assert!(!report.ok);
    assert!(report.missing_required.contains(&"asset-broll-city".to_string()));
    assert!(report.missing_required.contains(&"upload-a".to_string()));
    // The custom font URL is a network resource and is skipped, NOT failed.
    assert!(report.skipped_non_file.contains(&"BebasNeue-Regular".to_string()));

    // Arbitrary in-memory bytes for the hash-check path — the resolver controls bytes entirely.
    let real = vec![7u8; 64];
    let resolver_ok = |_: &str| Some(real.clone());
    // asset-broll-city expects "aa"*32 sha256 of content — bytes won't match.
    let report = verify_render_manifest(&m, &resolver_ok);
    assert!(!report.integrity_failed.is_empty(), "hash-bearing entries must fail integrity on mismatched bytes");

    // Uploads have no recorded hash; they only need to exist.
    assert!(report.verified.contains(&"upload-a".to_string()));
    drop(dir);
}

#[test]
fn manifest_json_roundtrip_is_stable() {
    let p = fixture_with_assets("manifest_json");
    let m = build_render_manifest(&p, "0.1.0");
    let json1 = manifest_to_json(&m).unwrap();
    let json2 = manifest_to_json(&build_render_manifest(&p, "0.1.0")).unwrap();
    assert_eq!(json1, json2);
    assert!(json1.contains("\"renderAbi\": \"export-snapshot:2\""));
}
