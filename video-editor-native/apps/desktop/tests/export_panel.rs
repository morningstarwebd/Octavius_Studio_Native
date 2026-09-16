//! N13 export bridge end-to-end proof.
//!
//! Headless `MainWindow` over the software testing backend: build a project
//! with one ColorMatte clip, set `export-output-path` to an isolated temp
//! file, invoke the navbar `export()` callback, and assert the window
//! reports `done` with a real on-disk MP4 (ffprobe-verified shape is covered
//! by `export_chain` unit tests; here we assert the shell wiring moves
//! engine state → file → window projection).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Once;

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_selection};
use octavius_core::model::{
    ClipType, TimeRange as SrcTimeRange, TrackGroup, TrackType, Transform as SrcTransform,
};
use octavius_desktop::{bind_export, MainWindow, PlaybackController, TextUi, TimelineController};
use serde_json::json;
use slint::ComponentHandle;

static BACKEND: Once = Once::new();
fn backend() {
    BACKEND.call_once(|| {
        slint::platform::set_platform(Box::new(i_slint_backend_testing::TestingBackend::new(
            i_slint_backend_testing::TestingBackendOptions {
                mock_time: true,
                threading: false,
                renderer_name: Some(slint::SharedString::from("software")),
            },
        )))
        .expect("headless software renderer initializes");
    });
}

#[test]
fn navbar_export_writes_mp4_and_reports_done() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let _app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("n13-panel")));
    let _player = Rc::new(RefCell::new(PlaybackController::new()));
    let _ui = Rc::new(RefCell::new(TextUi::new()));

    ctl.borrow_mut()
        .store
        .dispatch(add_track(octavius_core::model::Track {
            id: "v1".into(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            name: "V1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["c1".into()],
            paired_track_id: None,
        }));
    ctl.borrow_mut().store.dispatch(add_clip(
        octavius_core::model::Clip {
            id: "c1".into(),
            clip_type: ClipType::ColorMatte,
            track_id: "v1".into(),
            asset_id: None,
            name: "c1".into(),
            display: SrcTimeRange {
                from: 0.0,
                to: 250.0,
            },
            trim: SrcTimeRange {
                from: 0.0,
                to: 250.0,
            },
            transform: SrcTransform::default(),
            details: json!({"color": "#ff8000"}),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        },
        None,
    ));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["c1".into()]));

    bind_export(&window, &ctl);

    let dir = std::env::temp_dir().join(format!(
        "octavius-n13-panel-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("panel.mp4");
    window.set_export_output_path(out.to_string_lossy().to_string().into());
    assert_eq!(window.get_export_status(), "idle");

    window.invoke_export();
    assert_eq!(
        window.get_export_status(),
        "done",
        "export output: {}",
        window.get_export_output()
    );
    assert_eq!(
        window.get_export_output(),
        slint::SharedString::from(out.to_string_lossy().to_string())
    );
    let meta = std::fs::metadata(&out).expect("mp4 on disk");
    assert!(meta.len() > 100, "MP4 too small: {}", meta.len());
    let bytes = std::fs::read(&out).expect("read mp4");
    assert_eq!(&bytes[4..8], b"ftyp", "missing ftyp box");
}
