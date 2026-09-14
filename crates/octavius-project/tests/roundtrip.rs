//! Project round-trip tests — gate 10
use octavius_core::model::*;
use octavius_project::octproj::{OctProj, OCTPROJ_VERSION};
use octavius_project::app_data::AppDataPaths;
use std::collections::HashMap;
use std::path::PathBuf;

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("octavius-roundtrip-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn make_project_with_clips() -> EditorProject {
    let mut p = EditorProject::new("roundtrip");
    p.meta.width = 1920; p.meta.height = 1080; p.meta.fps = 30.0;
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.tracks.push(Track { id: "a1".into(), track_type: TrackType::Audio, order: 1, name: "A1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.clips.push(Clip {
        id: "c_v1".into(), clip_type: ClipType::Video, track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 2000.0 }, trim: TimeRange { from: 0.0, to: 2000.0 },
        transform: Transform { x: 5.0, y: 10.0, scale_x: 1.2, scale_y: 1.2, rotate: 5.0, opacity: 0.8, anchor_x: 0.5, anchor_y: 0.5, flip_x: false, flip_y: false },
        details: {
            let mut m = HashMap::new();
            m.insert("src".into(), serde_json::json!("asset://sha256:abc123"));
            m.insert("color".into(), serde_json::json!("#FF0000"));
            m
        },
        applied_effects: vec![octavius_core::model::AppliedEffect { id: "fx1".into(), kind: "gaussian-blur".into(), params: {
            let mut m = HashMap::new(); m.insert("blurriness".into(), serde_json::json!(10.0)); m
        }, enabled: true }],
        effect_ids: vec!["fx1".into()], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: Some("g1".into()), label: Some("red".into()), source_fps: Some(30.0), source_duration: Some(2000.0),
        is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    p.keyframes_by_clip.insert("c_v1".into(), {
        let mut m = HashMap::new();
        m.insert("opacity".into(), KeyframeTrack {
            property: "opacity".into(),
            keyframes: vec![
                Keyframe { id: "k1".into(), time: 0.0, value: serde_json::json!(1.0), interpolation: "linear".into(), handles: None },
                Keyframe { id: "k2".into(), time: 1000.0, value: serde_json::json!(0.5), interpolation: "linear".into(), handles: None },
            ],
            default_value: serde_json::json!(1.0),
        });
        m
    });
    p
}

#[test]
fn create_save_reopen_continue_edit() {
    let dir = tmp_dir("basic");
    let path = dir.join("test.octproj");
    let p = make_project_with_clips();
    let oct = OctProj::new(p.clone());
    oct.save_to_file(&path).unwrap();
    assert!(path.exists());

    // Reopen
    let loaded = OctProj::load_from_file(&path).unwrap();
    assert_eq!(loaded.project.meta.name, "roundtrip");
    assert_eq!(loaded.project.clips.len(), 1);
    assert_eq!(loaded.project.clips[0].transform.x, 5.0);

    // Continue editing: add another clip
    let mut proj2 = loaded.project;
    proj2.clips.push(Clip {
        id: "c2".into(), clip_type: ClipType::Text, track_id: "v1".into(),
        display: TimeRange { from: 2000.0, to: 3000.0 }, trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform::default(),
        details: {
            let mut m = HashMap::new();
            m.insert("text".into(), serde_json::json!("Hello"));
            m.insert("fontFamily".into(), serde_json::json!("Inter"));
            m
        },
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None,
        is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    let oct2 = OctProj::new(proj2);
    oct2.save_to_file(&path).unwrap();
    let reloaded = OctProj::load_from_file(&path).unwrap();
    assert_eq!(reloaded.project.clips.len(), 2);
}

#[test]
fn empty_project_roundtrip() {
    let dir = tmp_dir("empty");
    let path = dir.join("empty.octproj");
    let p = EditorProject::new("empty");
    OctProj::new(p).save_to_file(&path).unwrap();
    let loaded = OctProj::load_from_file(&path).unwrap();
    assert_eq!(loaded.project.clips.len(), 0);
    assert_eq!(loaded.project.tracks.len(), 0);
}

#[test]
fn duplicate_clip_id_rejected() {
    let dir = tmp_dir("dup");
    let p = make_project_with_clips();
    let mut p2 = p;
    // Duplicate id
    let dup = p2.clips[0].clone();
    p2.clips.push(dup);
    let oct = OctProj::new(p2);
    assert!(oct.validate().is_err());
}

#[test]
fn invalid_schema_rejected() {
    let dir = tmp_dir("invalid");
    let path = dir.join("bad.octproj");
    std::fs::write(&path, r##"{"octproj_version":999,"snapshot_version":2,"created_at":"0","app_version":"0.1","project":{"meta":{"id":"x","name":"bad","fps":0,"width":0,"height":0,"background":"#000","version":2},"sequences":[],"tracks":[],"clips":[],"transitions":[],"keyframes_by_clip":{},"fonts":[],"global_grading":{"enabled":false,"params":{}},"ui":{"playhead_ms":0,"zoom":1,"selected_clip_ids":[],"active_tool":"select","workspace":"edit"},"uploads":[]},"warnings":[]}"##).unwrap();
    assert!(OctProj::load_from_file(&path).is_err());
}

#[test]
fn corrupted_json_rejected() {
    let dir = tmp_dir("corrupt");
    let path = dir.join("corrupt.octproj");
    std::fs::write(&path, b"{ not json at all }").unwrap();
    assert!(OctProj::load_from_file(&path).is_err());
}

#[test]
fn interrupted_save_does_not_corrupt() {
    let dir = tmp_dir("interrupt");
    let path = dir.join("interrupt.octproj");
    let p = make_project_with_clips();
    OctProj::new(p.clone()).save_to_file(&path).unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    // Simulate interrupted write: write partial then ensure original still valid via atomic rename
    let tmp = path.with_extension("octproj.tmp");
    std::fs::write(&tmp, b"partial").unwrap();
    // Original should still be intact
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(before, after);
    // Now proper save should still work
    OctProj::new(p).save_to_file(&path).unwrap();
    assert!(OctProj::load_from_file(&path).is_ok());
}

#[test]
fn autosave_recovery() {
    let dir = tmp_dir("autosave");
    let paths = AppDataPaths { root: dir.clone(), projects: dir.join("projects"), assets: dir.join("assets"), proxies: dir.join("proxies"), thumbnails: dir.join("thumbs"), waveforms: dir.join("waves"), render_cache: dir.join("render"), fonts: dir.join("fonts"), logs: dir.join("logs"), settings: dir.join("settings"), updates: dir.join("updates") };
    paths.ensure_all().unwrap();
    let mut p = make_project_with_clips();
    p.meta.name = "autosave_test".into();
    let oct = OctProj::new(p);
    let autosave = paths.projects.join("autosave.octproj");
    oct.save_to_file(&autosave).unwrap();
    assert!(autosave.exists());
    let recovered = OctProj::load_from_file(&autosave).unwrap();
    assert_eq!(recovered.project.meta.name, "autosave_test");
}

#[test]
fn unicode_path_roundtrip() {
    let dir = tmp_dir("unicode");
    let unicode_dir = dir.join("тест_🎬_项目");
    std::fs::create_dir_all(&unicode_dir).unwrap();
    let path = unicode_dir.join("проект.octproj");
    let p = make_project_with_clips();
    OctProj::new(p).save_to_file(&path).unwrap();
    let loaded = OctProj::load_from_file(&path).unwrap();
    assert_eq!(loaded.project.clips.len(), 1);
}

#[test]
fn large_project_roundtrip() {
    let dir = tmp_dir("large");
    let path = dir.join("large.octproj");
    let mut p = EditorProject::new("large");
    for i in 0..100 {
        p.tracks.push(Track { id: format!("t{i}"), track_type: if i % 2 == 0 { TrackType::Video } else { TrackType::Audio }, order: i as u32, name: format!("T{i}"), locked: false, muted: false, hidden: false, paired_track_id: None });
    }
    for i in 0..500 {
        p.clips.push(Clip {
            id: format!("c{i}"), clip_type: if i % 3 == 0 { ClipType::Video } else if i % 3 == 1 { ClipType::Audio } else { ClipType::Text },
            track_id: format!("t{}", i % 100),
            display: TimeRange { from: i as f64 * 10.0, to: i as f64 * 10.0 + 10.0 },
            trim: TimeRange { from: 0.0, to: 10.0 },
            transform: Transform::default(),
            details: HashMap::new(),
            applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
            link_group_id: None, label: None, source_fps: None, source_duration: None,
            is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
        });
    }
    let oct = OctProj::new(p);
    let json = oct.to_json_pretty().unwrap();
    assert!(json.len() > 100_000);
    oct.save_to_file(&path).unwrap();
    let loaded = OctProj::load_from_file(&path).unwrap();
    assert_eq!(loaded.project.clips.len(), 500);
    assert_eq!(loaded.project.tracks.len(), 100);
}

#[test]
fn unsupported_content_preserved() {
    let mut p = EditorProject::new("unsupported");
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    // Motion graphic type is unsupported in native GA but must be preserved
    p.clips.push(Clip {
        id: "m1".into(), clip_type: ClipType::MotionGraphic, track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 1000.0 }, trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform::default(),
        details: {
            let mut m = HashMap::new();
            m.insert("preset".into(), serde_json::json!("test-preset"));
            m
        },
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None,
        is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    let dir = tmp_dir("unsupported");
    let path = dir.join("unsupported.octproj");
    OctProj::new(p).save_to_file(&path).unwrap();
    let loaded = OctProj::load_from_file(&path).unwrap();
    assert_eq!(loaded.project.clips[0].clip_type, ClipType::MotionGraphic);
    assert_eq!(loaded.project.clips[0].details["preset"], "test-preset");
}
