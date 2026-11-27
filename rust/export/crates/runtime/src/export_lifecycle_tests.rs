//! Export lifecycle regressions: native backend opt-in, cancellation, repeat exports and audible audio.
//! Split from `baseline_recovery_tests.rs` to keep that module within the line limit.

use std::process::Command;
use std::time::Duration;

use ner_protocol::export_config::ExportConfiguration;
use ner_protocol::messages::{AudioCodec, Container, ExportSettings, VideoCodec};
use ner_snapshot::ProjectState;
use tokio_util::sync::CancellationToken;

use crate::{run_export_job, EventSink, ExportError, PipelineInput, RecordingSink};
use crate::baseline_recovery_tests::{
    export_snapshot, export_with_config, ffmpeg, fixtures, probe, snapshot, src_clip, H, W,
};

/// The opt-in native H.264 backend must reach the encoded FILE, not just the
/// adapter unit tests. Same timeline as Phase 0, but the canonical config names
/// `native-h264`; the file is still validated by ffprobe and promoted
/// atomically by the unchanged delivery layer.
#[tokio::test]
async fn phase6_native_h264_config_reaches_the_encoded_file() {
    let dir = std::env::temp_dir().join("octavius-phase6-native");
    std::fs::create_dir_all(&dir).expect("create native work dir");
    let (video, audio) = fixtures(&dir);
    let clips = vec![
        src_clip("video", "video", "v1", &video),
        src_clip("audio", "audio", "v1", &audio),
    ];

    let mut native = ExportConfiguration::from_settings(&ExportSettings::default(), W, H);
    native.video.backend = Some("native-h264".into());
    native.video.pixel_format = Some("yuv420p".into());
    native.validate().expect("native config must be valid");
    let out = export_with_config(&dir, snapshot(clips), "native.mp4", Some(native)).await;

    let probe = probe(&out);
    assert!(probe.contains("\"codec_name\": \"h264\"") || probe.contains("\"codec_name\":\"h264\""),
        "native backend must encode h264: {probe}");
    assert!(probe.contains("\"codec_name\": \"aac\"") || probe.contains("\"codec_name\":\"aac\""),
        "native backend export must keep audio: {probe}");
    assert!(std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0) > 1000,
        "native backend must produce a real file");
    println!("[PHASE6] native export: {} bytes -> {}", std::fs::metadata(&out).unwrap().len(), out.display());

    // Unsupported combinations are refused by config validation, not silently
    // downgraded to FFmpeg.
    let mut bad = ExportConfiguration::from_settings(&ExportSettings::default(), W, H);
    bad.container = Container::Webm;
    bad.video.codec = VideoCodec::Vp9;
    bad.video.backend = Some("native-h264".into());
    assert!(bad.validate().is_err(), "native backend must refuse WebM/VP9");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Cancelling a streaming export must kill the FFmpeg child, remove the temp
/// output and the temporary WAV, and must NEVER promote a partial file.
#[tokio::test]
async fn cancellation_during_streaming_leaves_no_output_or_temp_files() {
    use std::time::Duration;

    let dir = std::env::temp_dir().join("octavius-cancel-streaming");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create cancel work dir");
    let (video, audio) = fixtures(&dir);
    let clips = vec![
        src_clip("video", "video", "v1", &video),
        src_clip("audio", "audio", "v1", &audio),
    ];
    let snap = snapshot(clips);
    let state = ProjectState::from_snapshot(snap.clone()).expect("snapshot converts");
    let out = dir.join("cancelled.mp4");
    let input = PipelineInput {
        job_id: "cancel-stream".into(),
        snapshot: snap,
        state,
        settings: ExportSettings::default(),
        config: None,
        assets_dir: dir.clone(),
        output_path: out.clone(),
        diagnostic: false,
        matte_provider: None,
    };

    let cancel = CancellationToken::new();
    let worker_cancel = cancel.clone();
    let worker = tokio::spawn(async move {
        let sink = RecordingSink::default();
        run_export_job(input, &sink, &worker_cancel).await
    });
    tokio::time::sleep(Duration::from_millis(60)).await;
    cancel.cancel();
    let result = worker.await.expect("worker must not panic");
    assert!(
        matches!(result, Err(ExportError::Cancelled)),
        "cancelled streaming export must report cancellation: {result:?}"
    );
    assert!(!out.exists(), "a cancelled export must never be promoted");
    let leftovers = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.contains("part-") || name.contains("stream.tmp") || name.contains("audio_stream_")
                })
                .map(|e| e.path().display().to_string())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    assert!(leftovers.is_empty(), "cancellation leaked temp files: {leftovers:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two sequential exports in one process must both be valid. This is the small
/// fixture analogue of the repeated-release-export memory check.
#[tokio::test]
async fn repeated_exports_in_one_process_both_produce_valid_files() {
    let dir = std::env::temp_dir().join("octavius-repeat-export");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create repeat work dir");
    let (video, audio) = fixtures(&dir);
    let clips = vec![
        src_clip("video", "video", "v1", &video),
        src_clip("audio", "audio", "v1", &audio),
    ];
    for n in 0..2 {
        let out = export_snapshot(&dir, snapshot(clips.clone()), &format!("repeat-{n}.mp4")).await;
        let p = probe(&out);
        assert!(p.contains("\"codec_name\": \"h264\"") || p.contains("\"codec_name\":\"h264\""));
        assert!(p.contains("\"codec_name\": \"aac\"") || p.contains("\"codec_name\":\"aac\""));
        assert!(std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0) > 1000);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A stream in the container is not proof of audible audio. Decode the
/// exported AAC and require a real signal level (the fixture is a 440 Hz sine).
#[tokio::test]
async fn exported_audio_is_audible_and_not_silent() {
    let dir = std::env::temp_dir().join("octavius-audible-audio");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create audio work dir");
    let (video, audio) = fixtures(&dir);
    let clips = vec![
        src_clip("video", "video", "v1", &video),
        src_clip("audio", "audio", "v1", &audio),
    ];
    let out = export_snapshot(&dir, snapshot(clips), "audible.mp4").await;

    let analysis = Command::new(ffmpeg())
        .args([
            "-hide_banner",
            "-nostats",
            "-i",
            &out.to_string_lossy(),
            "-vn",
            "-af",
            "volumedetect",
            "-f",
            "null",
            "-",
        ])
        .output()
        .expect("run volumedetect");
    let text = String::from_utf8_lossy(&analysis.stderr);
    let mean_db = text
        .lines()
        .find_map(|line| {
            let i = line.find("mean_volume:")?;
            let value = &line[i + "mean_volume:".len()..];
            value.trim().strip_suffix("dB")?.trim().parse::<f64>().ok()
        })
        .expect("volumedetect must report mean_volume");
    assert!(
        mean_db > -50.0,
        "exported audio must contain the audible test tone, got {mean_db} dB"
    );
    let probe = probe(&out);
    assert!(probe.contains("\"codec_name\": \"aac\"") || probe.contains("\"codec_name\":\"aac\""));
    println!("[AUDIO] mean_volume={mean_db} dB, file={}", out.display());
    let _ = std::fs::remove_dir_all(&dir);
}
