use std::collections::{HashMap, HashSet};
use std::time::Duration;

use tempfile::TempDir;

use crate::matte::MatteFormat;
use crate::provider::MatteFrameProvider;
use crate::provider_dir::DirectoryMatteProvider;
use crate::staging::{gc_unreferenced_versions, sweep_stale_staging, MatteSetSpec, MatteSetStager};
use crate::store::MaskManifest;
use crate::time::MediaTime;

fn at(us: i64) -> MediaTime {
    MediaTime::new(us, 1, 1_000_000).unwrap()
}

fn spec(set_id: &str, version: u32, pts: &[i64]) -> MatteSetSpec {
    MatteSetSpec {
        set_id: set_id.into(),
        version,
        width: 4,
        height: 2,
        format: MatteFormat::R8Unorm,
        fps: 30.0,
        total_frames: pts.len() as u32,
        expected_pts_us: pts.to_vec(),
    }
}

fn frame(fill: u8) -> Vec<u8> {
    vec![fill; 4 * 2]
}

#[test]
fn finish_writes_manifest_last_and_provider_reads_exact_frame() {
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();
    let mut stager =
        MatteSetStager::begin(temp.path(), "stage-1", spec("set-a", 3, &[0, 33_333])).unwrap();
    stager.append(0, &frame(7)).unwrap();
    stager.append(33_333, &frame(9)).unwrap();
    let staged = stager.finish(assets.path()).unwrap();

    assert_eq!(staged.frame_count, 2);
    assert!(staged.dir.join("manifest.json").is_file());
    let manifest: MaskManifest =
        serde_json::from_slice(&std::fs::read(staged.dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest.version, 3);
    assert_eq!(manifest.analysis_width, 4);
    assert_eq!(manifest.fps, 30.0);

    let provider = crate::provider_dir::DirectoryMatteProvider::new(
        assets.path(),
        HashMap::from([("set-a".to_string(), 3)]),
    );
    provider.validate().unwrap();
    let time = crate::time::MediaTime::new(33_333, 1, 1_000_000).unwrap();
    let got = crate::provider::MatteFrameProvider::get_matte(&provider, "set-a", time)
        .unwrap()
        .unwrap();
    assert_eq!(got.data, frame(9));
}

#[test]
fn incomplete_transfer_never_publishes_a_manifest() {
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();
    let mut stager =
        MatteSetStager::begin(temp.path(), "stage-1", spec("set-a", 1, &[0, 33_333])).unwrap();
    stager.append(0, &frame(1)).unwrap();
    let err = stager.finish(assets.path()).unwrap_err();
    assert!(format!("{err}").contains("incomplete"));
    assert!(!assets.path().join("set-a/v1/manifest.json").exists());
}

#[test]
fn duplicate_and_unexpected_frames_are_rejected() {
    let temp = TempDir::new().unwrap();
    let mut stager =
        MatteSetStager::begin(temp.path(), "stage-1", spec("set-a", 1, &[0])).unwrap();
    stager.append(0, &frame(1)).unwrap();
    assert!(stager.append(0, &frame(1)).is_err());
    assert!(stager.append(1, &frame(1)).is_err());
    stager.abort();
}

#[test]
fn wrong_payload_length_is_rejected() {
    let temp = TempDir::new().unwrap();
    let mut stager =
        MatteSetStager::begin(temp.path(), "stage-1", spec("set-a", 1, &[0])).unwrap();
    let err = stager.append(0, &[0; 7]).unwrap_err();
    assert!(format!("{err}").contains("expected 8 bytes"));
    assert_eq!(stager.frames_written(), 0);
    stager.abort();
}

#[test]
fn published_versions_are_immutable_and_restaging_is_idempotent() {
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();
    let mut first =
        MatteSetStager::begin(temp.path(), "s1", spec("set-a", 2, &[0])).unwrap();
    first.append(0, &frame(4)).unwrap();
    let staged = first.finish(assets.path()).unwrap();
    let before = std::fs::read(staged.dir.join("frames/0.matte")).unwrap();

    let mut again =
        MatteSetStager::begin(temp.path(), "s2", spec("set-a", 2, &[0])).unwrap();
    again.append(0, &frame(200)).unwrap();
    let reused = again.finish(assets.path()).unwrap();
    let after = std::fs::read(reused.dir.join("frames/0.matte")).unwrap();
    assert_eq!(before, after, "re-staging must not rewrite a published version");

    let mut other = spec("set-a", 2, &[0]);
    other.width = 5;
    let mut conflicting = MatteSetStager::begin(temp.path(), "s4", other).unwrap();
    conflicting.append(0, &[0u8; 10]).unwrap();
    let err = conflicting.finish(assets.path()).unwrap_err();
    assert!(format!("{err}").contains("immutable"));
}

#[test]
fn corrupt_published_version_is_reported_not_repaired() {
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();
    let mut stager =
        MatteSetStager::begin(temp.path(), "s1", spec("set-a", 1, &[0, 1])).unwrap();
    stager.append(0, &frame(1)).unwrap();
    stager.append(1, &frame(2)).unwrap();
    let staged = stager.finish(assets.path()).unwrap();
    let survivor = std::fs::read(staged.dir.join("frames/0.matte")).unwrap();
    std::fs::remove_file(staged.dir.join("frames/1.matte")).unwrap();

    let mut again =
        MatteSetStager::begin(temp.path(), "s2", spec("set-a", 1, &[0, 1])).unwrap();
    again.append(0, &frame(1)).unwrap();
    again.append(1, &frame(2)).unwrap();
    let err = again.finish(assets.path()).unwrap_err();
    assert!(
        format!("{err}").contains("damaged"),
        "a version that lost frames is damage, not a gap to refill: {err}"
    );

    let provider = crate::provider_dir::DirectoryMatteProvider::new(
        assets.path(),
        HashMap::from([("set-a".to_string(), 1)]),
    );
    let err = provider.validate().unwrap_err();
    assert!(format!("{err}").contains("manifest promises 2 frames"));
    assert_eq!(
        std::fs::read(staged.dir.join("frames/0.matte")).unwrap(),
        survivor,
        "reporting the damage must leave the surviving frame untouched"
    );
}

#[test]
fn a_published_version_grows_to_cover_a_wider_window() {
    // The real desktop order: preview publishes the whole timeline, export then
    // asks for a mark range — and the reverse, when the timeline gets longer.
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();
    let mut preview =
        MatteSetStager::begin(temp.path(), "s-preview", spec("set-a", 1, &[0, 33_333])).unwrap();
    preview.append(0, &frame(1)).unwrap();
    preview.append(33_333, &frame(2)).unwrap();
    let published = preview.finish(assets.path()).unwrap();
    assert_eq!(published.frame_count, 2);

    let mut subrange = MatteSetStager::begin(temp.path(), "s-export", spec("set-a", 1, &[33_333])).unwrap();
    subrange.append(33_333, &frame(99)).unwrap();
    let reused = subrange.finish(assets.path()).unwrap();
    assert_eq!(reused.frame_count, 2, "a narrower window reuses the published set");
    let provider = DirectoryMatteProvider::new(assets.path(), HashMap::from([("set-a".to_string(), 1)]));
    provider.validate().unwrap();
    assert_eq!(
        provider.get_matte("set-a", at(33_333)).unwrap().unwrap().data,
        frame(2),
        "published pixels are never replaced by a later transfer"
    );

    let mut longer =
        MatteSetStager::begin(temp.path(), "s-longer", spec("set-a", 1, &[0, 33_333, 66_666])).unwrap();
    longer.append(0, &frame(1)).unwrap();
    longer.append(33_333, &frame(2)).unwrap();
    longer.append(66_666, &frame(3)).unwrap();
    let grown = longer.finish(assets.path()).unwrap();
    assert_eq!(grown.frame_count, 3, "a new timestamp is added, not refused");
    let provider = DirectoryMatteProvider::new(assets.path(), HashMap::from([("set-a".to_string(), 1)]));
    provider.validate().unwrap();
    assert_eq!(provider.get_matte("set-a", at(66_666)).unwrap().unwrap().data, frame(3));
}

#[test]
fn gc_only_removes_unreferenced_versions() {
    let assets = TempDir::new().unwrap();
    for version in [1u32, 2] {
        let temp = TempDir::new().unwrap();
        let mut stager =
            MatteSetStager::begin(temp.path(), "s", spec("set-a", version, &[0])).unwrap();
        stager.append(0, &frame(1)).unwrap();
        stager.finish(assets.path()).unwrap();
    }
    let removed = gc_unreferenced_versions(
        assets.path(),
        &HashSet::from([("set-a".to_string(), 2)]),
        Duration::ZERO,
    )
    .unwrap();
    assert_eq!(removed.len(), 1);
    assert!(!assets.path().join("set-a/v1").exists());
    assert!(assets.path().join("set-a/v2/manifest.json").is_file());
}

#[test]
fn sweep_removes_only_old_staging_directories() {
    let temp = TempDir::new().unwrap();
    std::fs::create_dir_all(temp.path().join("old/frames")).unwrap();
    let removed = sweep_stale_staging(temp.path(), Duration::ZERO).unwrap();
    assert_eq!(removed, 1);
    assert!(!temp.path().join("old").exists());
}

#[test]
fn a_new_version_never_changes_what_an_active_export_reads() {
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();

    let mut v1 =
        MatteSetStager::begin(temp.path(), "s-v1", spec("set-a", 1, &[0, 33_333])).unwrap();
    v1.append(0, &frame(1)).unwrap();
    v1.append(33_333, &frame(2)).unwrap();
    let staged_v1 = v1.finish(assets.path()).unwrap();
    let v1_bytes = [
        std::fs::read(staged_v1.dir.join("frames/0.matte")).unwrap(),
        std::fs::read(staged_v1.dir.join("frames/33333.matte")).unwrap(),
    ];

    // An export claims v1 and reads a frame before any new staging begins.
    let active =
        DirectoryMatteProvider::new(assets.path(), HashMap::from([("set-a".to_string(), 1)]));
    active.validate().unwrap();
    assert_eq!(active.get_matte("set-a", at(0)).unwrap().unwrap().data, frame(1));

    // A newer version is staged with different pixels.
    let mut v2 =
        MatteSetStager::begin(temp.path(), "s-v2", spec("set-a", 2, &[0, 33_333])).unwrap();
    v2.append(0, &frame(11)).unwrap();
    v2.append(33_333, &frame(12)).unwrap();
    v2.finish(assets.path()).unwrap();

    // v1 is byte-identical and remains the active export's source of truth.
    assert_eq!(
        std::fs::read(staged_v1.dir.join("frames/0.matte")).unwrap(),
        v1_bytes[0]
    );
    assert_eq!(
        std::fs::read(staged_v1.dir.join("frames/33333.matte")).unwrap(),
        v1_bytes[1]
    );
    assert_eq!(active.get_matte("set-a", at(0)).unwrap().unwrap().data, frame(1));
    assert_eq!(
        active.get_matte("set-a", at(33_333)).unwrap().unwrap().data,
        frame(2)
    );

    // A provider built afterwards for v2 sees only v2's pixels.
    let fresh =
        DirectoryMatteProvider::new(assets.path(), HashMap::from([("set-a".to_string(), 2)]));
    assert_eq!(fresh.get_matte("set-a", at(0)).unwrap().unwrap().data, frame(11));
}

#[test]
fn unmanifested_version_directory_is_never_a_completed_set() {
    let assets = TempDir::new().unwrap();
    // Simulate a crash after frames landed but before the manifest marker.
    std::fs::create_dir_all(assets.path().join("set-a/v2/frames")).unwrap();
    std::fs::write(assets.path().join("set-a/v2/frames/0.matte"), frame(1)).unwrap();

    let provider =
        DirectoryMatteProvider::new(assets.path(), HashMap::from([("set-a".to_string(), 2)]));
    let err = provider.validate().unwrap_err();
    assert!(format!("{err}").contains("not staged"));
    assert!(provider.get_matte("set-a", at(0)).is_err());
}

#[test]
fn gc_keeps_every_version_an_active_job_reads() {
    let assets = TempDir::new().unwrap();
    for version in [1u32, 2, 3] {
        let temp = TempDir::new().unwrap();
        let mut stager =
            MatteSetStager::begin(temp.path(), "s", spec("set-a", version, &[0])).unwrap();
        stager.append(0, &frame(version as u8)).unwrap();
        stager.finish(assets.path()).unwrap();
    }
    // The project moved to v3, but an active export still owns v1.
    let referenced: HashSet<(String, u32)> = HashSet::from([
        ("set-a".to_string(), 1),
        ("set-a".to_string(), 3),
    ]);
    let removed =
        gc_unreferenced_versions(assets.path(), &referenced, Duration::ZERO).unwrap();
    assert_eq!(removed.len(), 1);
    assert!(assets.path().join("set-a/v1/manifest.json").is_file());
    assert!(!assets.path().join("set-a/v2").exists());
    assert!(assets.path().join("set-a/v3/manifest.json").is_file());

    // The active export's provider still resolves its frame after GC.
    let provider =
        DirectoryMatteProvider::new(assets.path(), HashMap::from([("set-a".to_string(), 1)]));
    assert_eq!(provider.get_matte("set-a", at(0)).unwrap().unwrap().data, frame(1));
}

#[test]
fn sweep_leaves_fresh_staging_and_abort_removes_only_its_own_temp() {
    let temp = TempDir::new().unwrap();
    let mut stager = MatteSetStager::begin(temp.path(), "active", spec("set-a", 1, &[0])).unwrap();
    stager.append(0, &frame(1)).unwrap();

    let removed = sweep_stale_staging(temp.path(), Duration::from_secs(3_600)).unwrap();
    assert_eq!(removed, 0, "an in-flight transfer must survive the sweep");
    assert!(temp.path().join("active/frames/0.matte").is_file());

    stager.abort();
    assert!(!temp.path().join("active").exists());
}
