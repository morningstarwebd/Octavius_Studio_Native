//! Shell-side preview ↔ export matte parity.
//!
//! The delivery bridge (`octavius_matte_stage_*`) publishes frames to disk for
//! EXPORT. These tests prove the same published set is what the NATIVE PREVIEW
//! renders: a staged set installs a preview provider, the preview renderer
//! resolves a matte mask through those exact files, and the pixels it returns
//! are the staged coverage — not geometry, not a stand-in.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use octavius_playback::scene::{project_to_state, PreviewRenderContext};

use crate::commands::mattes::{
    matte_stage_append, matte_stage_begin, matte_stage_finish, sync_preview_matte,
};
use crate::state::core::AppState;

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("octavius-preview-matte-{}", uuid::Uuid::new_v4()));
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

const SET: &str = "preview-roto";
const W: u32 = 4;
const H: u32 = 2;

/// Project with one red 4×2 color matte whose clip mask is a clip-domain matte
/// reference to `SET` at `version`.
fn project_with_matte_mask(version: u64) -> octavius_core::model::Project {
    let mut project = octavius_core::model::create_empty_project("preview-matte");
    let mask = serde_json::json!({
        "id": "m1",
        "type": "matte",
        "combine": "lighten",
        "opacity": 1,
        "feather": 0,
        "points": [],
        "matteSetId": SET,
        "matteVersion": version,
        "matteTimeDomain": "clip",
        "matteWidth": W,
        "matteHeight": H,
        "matteFormat": "r8",
        "matteAlpha": "coverage",
        "missingMatte": "fail",
    });
    let clip: octavius_core::model::Clip = serde_json::from_value(serde_json::json!({
        "id": "c1",
        "type": "colormatte",
        "trackId": "v1",
        "display": { "from": 0.0, "to": 1000.0 },
        "trim": { "from": 0.0, "to": 1000.0 },
        "details": { "color": "#ff0000", "masks": { "masks": [mask] } }
    }))
    .expect("clip");
    for seq in project.sequences.values_mut() {
        seq.canvas.width = W;
        seq.canvas.height = H;
    }
    for track in project.tracks.values_mut() {
        track.clip_ids = vec![clip.id.clone()];
    }
    for seq in project.sequences.values_mut() {
        seq.track_ids = project.tracks.values().map(|t| t.id.clone()).collect();
    }
    project.clips.insert(clip.id.clone(), clip);
    project
}

/// The published set lives under the CURRENT project's assets directory, so the
/// project must be installed before anything is staged.
fn app_for_project(project: &octavius_core::model::Project) -> (TestDir, AppState) {
    let dir = TestDir::new();
    let app = AppState::new();
    *app.assets_base.lock() = dir.path().to_path_buf();
    {
        let mut store = app.store.lock();
        store.replace_project(project.clone());
    }
    app.sync_project_assets().expect("assets dir");
    (dir, app)
}

/// Point the clip's matte mask at `version` without changing the project's
/// identity — the only thing a version bump is allowed to touch.
fn set_mask_version(project: &mut octavius_core::model::Project, version: u64) {
    let clip = project.clips.get_mut("c1").expect("clip");
    let masks = clip.details["masks"]["masks"]
        .as_array_mut()
        .expect("mask stack");
    masks[0]["matteVersion"] = serde_json::json!(version);
}

/// Stage one 4×2 set: left two columns `left`, right two `right`, at pts 0.
fn stage_split_set(app: &AppState, version: u32, left: u8, right: u8) {
    let begin = matte_stage_begin(
        app,
        SET.into(),
        version,
        W,
        H,
        Some("r8".into()),
        30.0,
        1,
        vec![0],
    )
    .expect("begin");
    let mut bytes = Vec::new();
    for _ in 0..H {
        bytes.extend_from_slice(&[left, left, right, right]);
    }
    matte_stage_append(app, &begin.staging_id, 0, &bytes).expect("append");
    matte_stage_finish(app, &begin.staging_id).expect("finish");
}

fn pixel(rgba: &[u8], x: u32, y: u32) -> (u8, u8, u8, u8) {
    let i = ((y * W + x) as usize) * 4;
    (rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3])
}

/// Render one preview frame at t=0 through the state's installed provider.
fn render_preview(app: &AppState, project: &octavius_core::model::Project) -> Vec<u8> {
    let state = project_to_state(project);
    let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
    let font_store = Arc::new(ner_renderer::FontStore::new());
    let cancel = Arc::new(AtomicBool::new(false));
    let mut ctx = PreviewRenderContext::new();
    ctx.set_matte_provider(app.preview_matte_provider());
    let (rendered, _) = ctx
        .render_preview_cancellable_with_state(
            &state,
            state.fps,
            0.0,
            W,
            H,
            &providers,
            &font_store,
            &cancel,
            1.0,
        )
        .expect("preview render")
        .expect("frame produced");
    rendered.rgba
}

#[test]
fn a_staged_set_installs_the_preview_provider_and_drives_preview_pixels() {
    let project = project_with_matte_mask(1);
    let (_dir, app) = app_for_project(&project);

    stage_split_set(&app, 1, 255, 0);
    let installed = sync_preview_matte(&app, false).expect("sync");
    assert!(installed, "a newly referenced set must install a provider");
    assert!(app.preview_matte_provider().is_some(), "provider is installed");

    let rgba = render_preview(&app, &project);
    assert_eq!(pixel(&rgba, 0, 0).0, 255, "staged coverage includes the left");
    assert_eq!(pixel(&rgba, 0, 1).0, 255, "on both rows");
    assert_eq!(
        pixel(&rgba, W - 1, 0),
        (0, 0, 0, 255),
        "staged zeros exclude the right — the file, not geometry, decides"
    );

    // Re-syncing without a change is a no-op (no re-seat, no cache invalidation).
    assert!(
        !sync_preview_matte(&app, false).expect("second sync"),
        "an unchanged reference set must not re-seat the provider"
    );
}

#[test]
fn a_newer_staged_version_reseats_the_preview_provider() {
    let mut project = project_with_matte_mask(1);
    let (_dir, app) = app_for_project(&project);

    stage_split_set(&app, 1, 255, 0);
    stage_split_set(&app, 2, 0, 255);
    sync_preview_matte(&app, false).expect("first sync");

    // v2 is on disk but the project still points at v1: the preview keeps
    // reading v1, and the unchanged reference set must not re-seat anything.
    assert!(
        !sync_preview_matte(&app, false).expect("sync with v2 published"),
        "referencing v1 while v2 exists changes nothing"
    );
    assert_eq!(pixel(&render_preview(&app, &project), 0, 0).0, 255);

    set_mask_version(&mut project, 2);
    {
        let mut store = app.store.lock();
        store.replace_project(project.clone());
    }
    assert!(
        sync_preview_matte(&app, false).expect("sync v2"),
        "a version bump in the references re-seats the provider"
    );
    let flipped = render_preview(&app, &project);
    assert_eq!(
        pixel(&flipped, W - 1, 0).0,
        255,
        "v2's staged pixels are what the preview shows"
    );
    assert_eq!(pixel(&flipped, 0, 0), (0, 0, 0, 255));
}

#[test]
fn referencing_a_set_that_was_never_staged_fails_loudly() {
    let project = project_with_matte_mask(7);
    let (_dir, app) = app_for_project(&project);

    assert!(
        sync_preview_matte(&app, false).expect("sync"),
        "the reference alone installs a provider"
    );
    let error = {
        let state = project_to_state(&project);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(ner_renderer::FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ctx = PreviewRenderContext::new();
        ctx.set_matte_provider(app.preview_matte_provider());
        ctx.render_preview_cancellable_with_state(
            &state,
            state.fps,
            0.0,
            W,
            H,
            &providers,
            &font_store,
            &cancel,
            1.0,
        )
        .err()
        .expect("an unstaged set must fail the preview frame")
    };
    let text = format!("{error:#}");
    assert!(
        text.contains("not staged") || text.contains(SET),
        "the failure must say the matte is not staged, got: {text}"
    );
}
