//! Integration tests for the public pipeline API (moved out of `pipeline.rs`
//! to keep source files within the 320-line limit).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use octavius_captions::error::{CaptionError, ErrorCode};
use octavius_captions::inference::{EngineBundle, WordAligner};
use octavius_captions::models::manifest::SCHEMA_VERSION as MANIFEST_SCHEMA;
use octavius_captions::{
    run_pipeline, CaptionOptions, Language, PipelineConfig, ProgressEvent, Segment, TimedText,
};

static N: AtomicUsize = AtomicUsize::new(0);

fn write_wav(p: &Path, seconds: usize) {
    let mut w = hound::WavWriter::create(p, hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    }).unwrap();
    for i in 0..seconds * 16_000 {
        let v = ((i as f32 * 0.01).sin() * 8000.0) as i16;
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

fn wav(seconds: usize) -> PathBuf {
    let n = N.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!(
        "octavius_pipe_{}_{}_{}.wav", seconds, std::process::id(), n
    ));
    write_wav(&p, seconds);
    p
}

fn default_engines() -> EngineBundle {
    EngineBundle::with_transcripts(vec!["hello world".into()])
}

fn default_opts() -> CaptionOptions { CaptionOptions::default() }

#[test]
fn t126_pipeline_progress_sequence() {
    let p = wav(1);
    let mut got = Vec::new();
    let r = run_pipeline(&p, &default_opts(), &default_engines(), &PipelineConfig::default(),
        |e: ProgressEvent| got.push(e), || false).unwrap();
    assert_eq!(got.first().unwrap().percent, 5);
    assert_eq!(got.last().unwrap().percent, 100);
    assert!(got.iter().any(|e| e.percent == 15));
    assert!(got.iter().any(|e| e.percent == 70));
    assert!(got.iter().any(|e| e.percent == 92));
    assert!(!got.iter().any(|e| e.percent == 95), "D-11: no Generating Formats event");
    assert!(!r.segments.is_empty());
}

#[test]
fn t127_pipeline_empty_chunk_skips_log() {
    let p = wav(1);
    let engines = EngineBundle::with_transcripts(vec![String::new()]);
    let r = run_pipeline(&p, &default_opts(), &engines, &PipelineConfig::default(),
        |_| {}, || false).unwrap();
    assert_eq!(r.metrics.total_chunks, 0);
    assert!(r.segments.is_empty());
}

#[test]
fn t128_pipeline_hinglish_bypass() {
    let p = wav(1);
    let engines = EngineBundle::with_transcripts(vec!["नमस्ते दोस्त".into()]);
    let opts = CaptionOptions { target_lang: Language::Hinglish, ..Default::default() };
    let r = run_pipeline(&p, &opts, &engines, &PipelineConfig::default(), |_| {}, || false).unwrap();
    assert!(!r.segments.is_empty());
    assert!(r.segments.iter().flat_map(|s| &s.words).any(|w| w.is_power));
}

#[test]
fn t129_pipeline_fatal_alignment_error() {
    struct Bad;
    impl WordAligner for Bad {
        fn align(&self, _: &[TimedText], _: f64) -> Result<Vec<Segment>, CaptionError> {
            Err(CaptionError::new(ErrorCode::AlignmentFailed, "engine", "boom"))
        }
    }
    let p = wav(1);
    let mut engines = default_engines();
    engines.aligner = Box::new(Bad);
    let e = run_pipeline(&p, &default_opts(), &engines, &PipelineConfig::default(),
        |_| {}, || false).unwrap_err();
    assert_eq!(e.code, ErrorCode::AlignmentFailed);
}

#[test]
fn t130_pipeline_no_temp_files() {
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("octavius_notmp_{}_{}", std::process::id(), n));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("timeline.wav");
    write_wav(&p, 1);
    let r = run_pipeline(&p, &default_opts(), &default_engines(), &PipelineConfig::default(),
        |_| {}, || false).unwrap();
    assert!(!r.segments.is_empty());
    let after: Vec<String> = std::fs::read_dir(&d).unwrap()
        .filter_map(|e| e.ok().and_then(|e| e.file_name().into_string().ok()))
        .collect();
    // The crate wrote nothing: the only file is the caller's timeline WAV.
    assert_eq!(after, vec!["timeline.wav".to_string()]);
}

#[test]
fn t131_pipeline_error_result_shape() {
    let p = std::env::temp_dir().join("octavius-does-not-exist.wav");
    let e = run_pipeline(&p, &default_opts(), &EngineBundle::offline(), &PipelineConfig::default(),
        |_| {}, || false).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidAudio);
    assert!(!e.stage.is_empty());
    assert!(!e.message.is_empty());
}

#[test]
fn t132_pipeline_segments_only_no_srt() {
    let p = wav(1);
    let r = run_pipeline(&p, &default_opts(), &default_engines(), &PipelineConfig::default(),
        |_| {}, || false).unwrap();
    let v = serde_json::to_value(&r).unwrap();
    assert!(!v.as_object().unwrap().contains_key("srt"));
    assert!(!v.as_object().unwrap().contains_key("vtt"));
    assert!(v.get("segments").is_some());
}

#[test]
fn t152_parity_pipeline_golden_audio() {
    let p = wav(2);
    let engines = EngineBundle::with_transcripts(vec!["margin revenue profit".into()]);
    let r = run_pipeline(&p, &default_opts(), &engines, &PipelineConfig::default(),
        |_| {}, || false).unwrap();
    assert!(r.audio_duration_s > 0.0);
    let words: Vec<_> = r.segments.iter().flat_map(|s| &s.words).collect();
    assert_eq!(words.len(), 3);
    for w in &words { assert!(w.end >= w.start); }
}

#[test]
fn t156_parity_progress_sequence() {
    let p = wav(1);
    let mut got = Vec::new();
    run_pipeline(&p, &default_opts(), &default_engines(), &PipelineConfig::default(),
        |e| got.push(e.percent), || false).unwrap();
    assert_eq!(&got[..3], &[5, 10, 15]);
    let tail = &got[got.len() - 5..];
    assert_eq!(tail, &[80, 85, 90, 92, 100]);
    assert_eq!(MANIFEST_SCHEMA, "1.0.0");
}

#[test]
fn successful_pipeline_records_duration() {
    let p = wav(1);
    let r = run_pipeline(&p, &default_opts(), &default_engines(), &PipelineConfig::default(),
        |_| {}, || false).unwrap();
    assert!(
        r.metrics.duration_s > 0.0,
        "success path must end the logger run before reading metrics"
    );
    assert!(r.metrics.error.is_none());
}

#[test]
fn cancellation_stops_pipeline() {
    let p = wav(1);
    let e = run_pipeline(&p, &default_opts(), &default_engines(), &PipelineConfig::default(),
        |_| {}, || true).unwrap_err();
    assert_eq!(e.code, ErrorCode::Cancelled);
}
