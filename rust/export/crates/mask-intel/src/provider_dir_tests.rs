use std::collections::HashMap;

use tempfile::TempDir;

use crate::matte::MatteFormat;
use crate::provider::MatteFrameProvider;
use crate::provider_dir::DirectoryMatteProvider;
use crate::staging::{MatteSetSpec, MatteSetStager};
use crate::time::MediaTime;

fn stage(assets: &TempDir, set_id: &str, version: u32, pts: &[i64]) {
    let temp = TempDir::new().unwrap();
    let spec = MatteSetSpec {
        set_id: set_id.into(),
        version,
        width: 4,
        height: 2,
        format: MatteFormat::R8Unorm,
        fps: 30.0,
        total_frames: pts.len() as u32,
        expected_pts_us: pts.to_vec(),
    };
    let mut stager = MatteSetStager::begin(temp.path(), "s", spec).unwrap();
    for (i, &pts) in pts.iter().enumerate() {
        stager.append(pts, &vec![i as u8; 8]).unwrap();
    }
    stager.finish(assets.path()).unwrap();
}

fn provider(assets: &TempDir, version: u32) -> DirectoryMatteProvider {
    DirectoryMatteProvider::new(
        assets.path(),
        HashMap::from([("set-a".to_string(), version)]),
    )
}

fn at(us: i64) -> MediaTime {
    MediaTime::new(us, 1, 1_000_000).unwrap()
}

#[test]
fn exact_timestamp_wins_over_neighbouring_frames() {
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0, 33_333, 66_667]);
    let provider = provider(&assets, 1);
    let frame = provider.get_matte("set-a", at(33_333)).unwrap().unwrap();
    assert_eq!(frame.data, vec![1u8; 8]);
    assert_eq!(frame.pts.micros(), 33_333);
}

#[test]
fn only_rounding_scale_differences_resolve_to_a_neighbour() {
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0, 33_333]);
    let provider = provider(&assets, 1);
    // One microsecond of clock-rounding drift is absorbed ...
    let frame = provider.get_matte("set-a", at(33_334)).unwrap().unwrap();
    assert_eq!(frame.pts.micros(), 33_333);
    // ... but a genuinely different timestamp is NOT substituted from a
    // neighbour, even one well inside a frame's distance.
    assert!(provider.get_matte("set-a", at(33_300)).unwrap().is_none());
    assert!(provider.get_matte("set-a", at(16_667)).unwrap().is_none());
}

#[test]
fn missing_expected_timestamp_is_none_even_when_neighbours_exist() {
    // Staging declares exact keys; if one never arrives the provider must not
    // paper over it with an adjacent frame. `missingMatte: "fail"` then fails.
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0, 66_667]);
    let provider = provider(&assets, 1);
    assert!(provider.get_matte("set-a", at(33_333)).unwrap().is_none());
    assert!(provider.get_matte("set-a", at(0)).unwrap().is_some());
    assert!(provider.get_matte("set-a", at(66_667)).unwrap().is_some());
}

#[test]
fn a_different_version_is_not_read_through_the_old_directory() {
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0]);
    stage(&assets, "set-a", 2, &[0]);
    let provider = provider(&assets, 2);
    provider.validate().unwrap();
    let frame = provider.get_matte("set-a", at(0)).unwrap().unwrap();
    assert_eq!(frame.width, 4);

    let stale = DirectoryMatteProvider::new(
        assets.path(),
        HashMap::from([("set-a".to_string(), 9)]),
    );
    let err = stale.validate().unwrap_err();
    assert!(format!("{err}").contains("not staged"));
}

#[test]
fn unknown_set_is_an_error_not_an_empty_frame() {
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0]);
    let provider = provider(&assets, 1);
    let err = provider.get_matte("set-b", at(0)).unwrap_err();
    assert!(format!("{err}").contains("unknown matte set"));
}

#[test]
fn corrupt_frame_bytes_are_reported() {
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0]);
    std::fs::write(
        assets.path().join("set-a/v1/frames/0.matte"),
        b"not a matte",
    )
    .unwrap();
    let provider = provider(&assets, 1);
    let err = provider.get_matte("set-a", at(0)).unwrap_err();
    assert!(format!("{err}").contains("bad magic"));
}

#[test]
fn decoded_frames_are_reused_from_the_cache() {
    let assets = TempDir::new().unwrap();
    stage(&assets, "set-a", 1, &[0]);
    let provider = provider(&assets, 1);
    let first = provider.get_matte("set-a", at(0)).unwrap().unwrap();
    let second = provider.get_matte("set-a", at(0)).unwrap().unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

#[test]
fn invalid_set_ids_are_rejected_by_staging() {
    let temp = TempDir::new().unwrap();
    let assets = TempDir::new().unwrap();
    let spec = MatteSetSpec {
        set_id: "../escape".into(),
        version: 1,
        width: 4,
        height: 2,
        format: MatteFormat::R8Unorm,
        fps: 30.0,
        total_frames: 1,
        expected_pts_us: vec![0],
    };
    assert!(MatteSetStager::begin(temp.path(), "s", spec).is_err());
    assert!(!assets.path().join("escape").exists());
}
