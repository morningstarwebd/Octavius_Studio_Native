//! Native export integration tests — real in-process render → encode → mux,
//! validated with ffprobe, plus a repeated-export determinism gate.
//!
//! These exercise the SAME pipeline the desktop app calls (Rule D): no HTTP,
//! no WebSocket, no browser. If FFmpeg is unavailable the media-dependent
//! tests skip; the colormatte-only path still validates render+mux.

use octavius_app::export_manager::{
    probe_output, ExportJob, ExportManager, ExportPreset, ExportRuntimeConfig,
};
use octavius_core::model::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn tmp_cfg(tag: &str) -> ExportRuntimeConfig {
    let dir = std::env::temp_dir().join(format!("octavius-export-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::create_dir_all(dir.join("fonts")).unwrap();
    ExportRuntimeConfig {
        assets_dir: dir.join("assets"),
        font_cache_dir: dir.join("fonts"),
    }
}

/// A deterministic 1-second red matte project at 64×64 @ 24fps.
fn matte_project(hex: &str) -> EditorProject {
    let mut p = EditorProject::new("matte");
    p.meta.width = 64;
    p.meta.height = 64;
    p.meta.fps = 24.0;
    p.meta.background = "#000000".to_string();
    p.tracks.push(Track {
        id: "v1".to_string(),
        track_type: TrackType::Video,
        order: 0,
        name: "V1".to_string(),
        locked: false,
        muted: false,
        hidden: false,
        paired_track_id: None,
    });
    p.clips.push(Clip {
        id: "c1".to_string(),
        clip_type: ClipType::Colormatte,
        track_id: "v1".to_string(),
        display: TimeRange { from: 0.0, to: 1000.0 },
        trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform::default(),
        details: {
            let mut m = HashMap::new();
            m.insert("color".to_string(), serde_json::Value::String(hex.to_string()));
            m
        },
        applied_effects: vec![],
        effect_ids: vec![],
        keyframe_ids: vec![],
        metadata: HashMap::new(),
        link_group_id: None,
        label: None,
        source_fps: None,
        source_duration: None,
        is_merged: false,
        merged_clip_data: None,
        is_rotoscope_subject: false,
    });
    p
}

fn ffmpeg_available() -> bool {
    ner_decoder::find_ffmpeg().is_ok()
}

fn run_export(cfg: &ExportRuntimeConfig, out: &Path, project: EditorProject, preset: ExportPreset) {
    let mgr = ExportManager::new();
    let job = ExportJob {
        id: uuid::Uuid::new_v4().to_string(),
        preset,
        output_path: out.to_path_buf(),
        project,
    };
    let mut stages = Vec::new();
    let res = mgr.run(job, cfg, |p| stages.push(p.stage.clone()));
    assert!(res.is_ok(), "export failed: {:?}", res.err());
    assert!(stages.iter().any(|s| s == "completed"), "no completion stage: {stages:?}");
    assert!(stages.iter().any(|s| s == "rendering"), "no rendering stage: {stages:?}");
    assert!(out.exists() && out.metadata().map(|m| m.len()).unwrap_or(0) > 1024, "output too small");
}

#[test]
fn export_colormatte_to_valid_mp4_and_probe() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let cfg = tmp_cfg("basic");
    let out = cfg.assets_dir.parent().unwrap().join("export_basic.mp4");
    let _ = std::fs::remove_file(&out);
    run_export(&cfg, &out, matte_project("#FF0000"), ExportPreset::test_deterministic(64, 64, 24.0));

    // Real media validation with ffprobe (only when ffmpeg present).
    if ffmpeg_available() {
        let (dur, fps, w, h, _has_audio) =
            probe_output(&out).expect("ffprobe should validate the output");
        assert_eq!((w, h), (64, 64), "resolution mismatch");
        assert!((fps - 24.0).abs() < 0.5, "fps {fps}");
        assert!((dur - 1.0).abs() < 0.2, "duration {dur}s");
    }
}

#[test]
fn export_is_deterministic_repeated_run() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let cfg = tmp_cfg("det");
    let a = cfg.assets_dir.parent().unwrap().join("run_a.mp4");
    let b = cfg.assets_dir.parent().unwrap().join("run_b.mp4");
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);
    let preset = ExportPreset::test_deterministic(64, 64, 24.0);

    run_export(&cfg, &a, matte_project("#00FF00"), preset.clone());
    run_export(&cfg, &b, matte_project("#00FF00"), preset);

    let ha = sha_file(&a);
    let hb = sha_file(&b);
    assert_eq!(ha, hb, "identical projects must produce byte-identical mp4 (deterministic threads=1)");
}

#[test]
fn export_cancel_midway_is_clean_and_retryable() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let cfg = tmp_cfg("cancel");
    let out = cfg.assets_dir.parent().unwrap().join("cancel.mp4");
    let _ = std::fs::remove_file(&out);

    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mgr = ExportManager::with_cancel(cancel.clone());
    let job = ExportJob {
        id: "cancel-job".to_string(),
        preset: ExportPreset::test_deterministic(64, 64, 24.0),
        output_path: out.clone(),
        // Long: 120 s @ 24fps = 2880 frames so cancellation lands mid-render.
        project: {
            let mut p = matte_project("#0000FF");
            p.clips[0].display.to = 120_000.0;
            p.clips[0].trim.to = 120_000.0;
            p
        },
    };
    // Deterministic cancellation: trigger from the progress callback the first
    // time a real frame (index >= 5) is reported. No wall-clock race.
    let c2 = cancel.clone();
    let res = mgr.run(job, &cfg, move |p| {
        if p.stage == "rendering"
            && p.frame_index.unwrap_or(0) >= 5
            && !c2.load(std::sync::atomic::Ordering::SeqCst)
        {
            c2.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    });
    assert!(res.is_err(), "cancelled export must return Err");
    let msg = res.err().unwrap().to_string();
    assert!(msg.to_lowercase().contains("cancel"), "error should mention cancellation: {msg}");

    // No partial file left behind.
    assert!(!out.exists(), "cancelled export must not leave a final output");
    assert!(
        !PathBuf::from(out.with_extension("mp4.stream.tmp")).exists(),
        "cancelled export must clean its temp file"
    );

    // A fresh export with a cleared flag still works (retryable).
    let out2 = cfg.assets_dir.parent().unwrap().join("retry.mp4");
    run_export(&cfg, &out2, matte_project("#FFFFFF"), ExportPreset::test_deterministic(64, 64, 24.0));
}

fn sha_file(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path).unwrap(), &mut h).unwrap();
    hex::encode(h.finalize())
}
