//! Matte delivery bridge: staging commands → files → export provider.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::commands::mattes::{
    collect_matte_versions, matte_stage_abort, matte_stage_append, matte_stage_begin,
    matte_stage_finish, provider_for_project,
};
use crate::*;
use ner_mask_intel::{DirectoryMatteProvider, MatteFrameProvider, MediaTime};

/// Self-cleaning temp directory (the shell crate has no `tempfile` dev-dep).
struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("octavius-matte-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).expect("create test dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app_with_assets(base: &Path) -> AppState {
    let app = AppState::new();
    *app.assets_base.lock() = base.to_path_buf();
    app
}

fn drain_frames(app: &AppState, staging_id: &str, pts: &[i64], width: u32, height: u32) {
    for &value in pts {
        let bytes = vec![value as u8; (width * height) as usize];
        matte_stage_append(app, staging_id, value, &bytes).expect("append frame");
    }
}

fn matte_clip(mask_version: Option<u64>) -> serde_json::Value {
    let matte_version = mask_version.map(|v| serde_json::json!(v)).unwrap_or(serde_json::Value::Null);
    let mut mask = serde_json::json!({
        "id": "m-matte",
        "type": "matte",
        "matteSetId": "set-a",
        "matteTimeDomain": "source",
        "matteWidth": 4,
        "matteHeight": 2,
        "matteFormat": "r8",
        "matteAlpha": "coverage",
        "missingMatte": "fail",
        "points": []
    });
    if matte_version.is_null() {
        mask.as_object_mut().unwrap().remove("matteVersion");
    } else {
        mask["matteVersion"] = matte_version;
    }
    serde_json::json!({
        "id": "c1",
        "type": "video",
        "trackId": "v1",
        "display": { "from": 0.0, "to": 1000.0 },
        "trim": { "from": 0.0, "to": 1000.0 },
        "details": { "masks": { "masks": [mask] } }
    })
}

#[test]
fn staging_round_trip_publishes_a_set_the_export_provider_can_read() {
    let dir = TestDir::new();
    let app = app_with_assets(dir.path());
    let (set_id, version, fps) = ("roto-set-round-trip", 2u32, 30.0);
    let pts = vec![0i64, 33_333, 66_667];
    let begin = matte_stage_begin(
        &app,
        set_id.into(),
        version,
        4,
        2,
        Some("r8".into()),
        fps,
        pts.len() as u32,
        pts.clone(),
    )
    .expect("begin");
    assert_eq!(begin.frame_bytes, 8);
    drain_frames(&app, &begin.staging_id, &pts, 4, 2);

    // The transfer is invisible until finish: no manifest exists yet.
    let finished = matte_stage_finish(&app, &begin.staging_id).expect("finish");
    assert_eq!(finished.frame_count, 3);
    let manifest = Path::new(&finished.dir).join("manifest.json");
    assert!(manifest.is_file(), "manifest is the completion marker");

    let (id, name) = {
        let store = app.store.lock();
        (store.project.id.clone(), store.project.name.clone())
    };
    let root = octavius_app::asset_store::project_assets_dir(dir.path(), &id, &name)
        .expect("assets dir")
        .join("mattes");
    let provider = DirectoryMatteProvider::new(root, {
        let mut map = HashMap::new();
        map.insert(set_id.to_string(), version);
        map
    });
    provider.validate().expect("published set validates");
    let frame = provider
        .get_matte(set_id, MediaTime::new(33_333, 1, 1_000_000).unwrap())
        .expect("lookup")
        .expect("frame present");
    assert_eq!(frame.width, 4);
    assert_eq!(frame.height, 2);
    assert_eq!(frame.data[0], 33_333u32 as u8);
}

/// The real desktop order: the preview pass publishes the whole timeline, then
/// the user marks a range and exports it. A narrower window must reuse the
/// published frames instead of tripping the immutability guard.
#[test]
fn a_wider_published_version_serves_a_narrower_export_window() {
    let dir = TestDir::new();
    let app = app_with_assets(dir.path());
    let (set_id, version) = ("roto-set-windows", 1u32);
    let timeline = vec![0i64, 33_333, 66_667];
    let begin = matte_stage_begin(
        &app,
        set_id.into(),
        version,
        4,
        2,
        Some("r8".into()),
        30.0,
        timeline.len() as u32,
        timeline.clone(),
    )
    .expect("begin preview window");
    drain_frames(&app, &begin.staging_id, &timeline, 4, 2);
    let published = matte_stage_finish(&app, &begin.staging_id).expect("finish preview window");
    assert_eq!(published.frame_count, 3);

    // Export asks for one frame of that timeline and brings different pixels for
    // it — the published frame must win.
    let subrange = vec![33_333i64];
    let begin_export = matte_stage_begin(
        &app,
        set_id.into(),
        version,
        4,
        2,
        Some("r8".into()),
        30.0,
        subrange.len() as u32,
        subrange.clone(),
    )
    .expect("begin export window");
    matte_stage_append(&app, &begin_export.staging_id, 33_333, &[7u8; 8]).expect("append");
    let reused = matte_stage_finish(&app, &begin_export.staging_id).expect(
        "a narrower window over an already-published version must not be refused",
    );
    assert_eq!(reused.frame_count, 3, "the set keeps the union, not the last window");

    let provider = DirectoryMatteProvider::new(
        Path::new(&reused.dir)
            .parent()
            .and_then(|set_dir| set_dir.parent())
            .expect("mattes root")
            .to_path_buf(),
        HashMap::from([(set_id.to_string(), version)]),
    );
    provider.validate().expect("grown set validates");
    let frame = provider
        .get_matte(set_id, MediaTime::new(33_333, 1, 1_000_000).unwrap())
        .expect("lookup")
        .expect("frame present");
    assert_eq!(
        frame.data[0],
        33_333u32 as u8,
        "a later transfer never rewrites a published frame"
    );
}

#[test]
fn finish_refuses_an_incomplete_transfer_and_publishes_nothing() {
    let dir = TestDir::new();
    let app = app_with_assets(dir.path());
    let pts = vec![0i64, 100_000];
    let begin = matte_stage_begin(
        &app,
        "roto-set-incomplete".into(),
        1,
        2,
        2,
        None,
        25.0,
        2,
        pts.clone(),
    )
    .expect("begin");
    matte_stage_append(&app, &begin.staging_id, 0, &[1, 2, 3, 4]).expect("first frame");
    let error = matte_stage_finish(&app, &begin.staging_id).expect_err("must refuse");
    assert!(error.contains("incomplete"), "{error}");
    let (id, name) = {
        let store = app.store.lock();
        (store.project.id.clone(), store.project.name.clone())
    };
    let matte_root =
        octavius_app::asset_store::project_assets_dir(dir.path(), &id, &name)
            .expect("assets dir")
            .join("mattes");
    assert!(
        !matte_root.join("roto-set-incomplete").exists(),
        "an incomplete transfer must not leave a published version"
    );
}

#[test]
fn append_rejects_wrong_size_duplicates_and_unknown_sessions() {
    let dir = TestDir::new();
    let app = app_with_assets(dir.path());
    let begin = matte_stage_begin(
        &app,
        "roto-set-errors".into(),
        1,
        2,
        2,
        None,
        30.0,
        2,
        vec![0, 1],
    )
    .expect("begin");
    let wrong = matte_stage_append(&app, &begin.staging_id, 0, &[1, 2, 3]);
    assert!(wrong.unwrap_err().contains("expected 4 bytes"));
    matte_stage_append(&app, &begin.staging_id, 0, &[1, 2, 3, 4]).expect("append");
    let duplicate = matte_stage_append(&app, &begin.staging_id, 0, &[1, 2, 3, 4]);
    assert!(duplicate.unwrap_err().contains("twice"));
    let unexpected = matte_stage_append(&app, &begin.staging_id, 999, &[1, 2, 3, 4]);
    assert!(unexpected.unwrap_err().contains("not expecting"));
    assert!(!matte_stage_abort(&app, "no-such-session"));
    assert!(matte_stage_abort(&app, &begin.staging_id));
    let gone = matte_stage_append(&app, &begin.staging_id, 1, &[1, 2, 3, 4]);
    assert!(gone.unwrap_err().contains("unknown matte staging session"));
}

#[test]
fn collect_matte_versions_reads_masks_and_rotoscope_stamps() {
    let mut project = octavius_core::model::create_empty_project("matte-project");
    let mut clip: octavius_core::model::Clip =
        serde_json::from_value(matte_clip(Some(5))).expect("clip");
    clip.rotoscope_matte_set_id = Some("roto-set".into());
    clip.rotoscope_matte_version = Some(2);
    project.clips.insert(clip.id.clone(), clip);

    let versions = collect_matte_versions(&project).expect("collect");
    assert_eq!(versions.get("set-a"), Some(&5));
    assert_eq!(versions.get("roto-set"), Some(&2));
}

#[test]
fn collect_matte_versions_requires_explicit_versions_and_single_versions() {
    let mut project = octavius_core::model::create_empty_project("matte-project");
    let clip: octavius_core::model::Clip =
        serde_json::from_value(matte_clip(None)).expect("clip");
    project.clips.insert(clip.id.clone(), clip);
    let missing = collect_matte_versions(&project).expect_err("version required");
    assert!(missing.contains("without a matte version"), "{missing}");

    let mut project = octavius_core::model::create_empty_project("matte-project");
    let first: octavius_core::model::Clip =
        serde_json::from_value(matte_clip(Some(1))).expect("clip");
    let mut second: octavius_core::model::Clip =
        serde_json::from_value(matte_clip(Some(2))).expect("clip");
    second.id = "c2".into();
    project.clips.insert(first.id.clone(), first);
    project.clips.insert(second.id.clone(), second);
    let conflict = collect_matte_versions(&project).expect_err("conflict");
    assert!(conflict.contains("cannot have two versions"), "{conflict}");
}

#[test]
fn provider_is_absent_for_projects_without_mattes() {
    let dir = TestDir::new();
    let project = octavius_core::model::create_empty_project("plain-project");
    let provider = provider_for_project(dir.path(), &project).expect("prepare");
    assert!(provider.is_none(), "geometry-only projects pay nothing");
}
