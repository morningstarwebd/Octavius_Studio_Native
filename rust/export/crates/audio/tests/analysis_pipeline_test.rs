//! End-to-end analysis over REAL files on disk.
//!
//! The unit tests exercise the algorithms on in-memory PCM. These prove the
//! production path: `decode_file_to_pcm` (the mixer's own symphonia/ffmpeg
//! chain) → `analyze`, and that re-analysing after a file changes produces the
//! new numbers — the "analysis results correctly update after edits" gate.
//!
//! No project render is involved anywhere here: analysis takes a path and
//! returns measurements, so it cannot trigger a full-project mix.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use ner_audio::analysis::{analyze_file, AnalysisOptions};

const SR: u32 = 48_000;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ner-audio-analysis-{tag}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// Minimal PCM-16 WAV writer (stereo, interleaved by frame).
fn write_wav16(path: &Path, frames: &[(f32, f32)], sample_rate: u32) {
    let channels: u16 = 2;
    let bits: u16 = 16;
    let data_size = (frames.len() * channels as usize * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_size as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * channels as u32 * bits as u32 / 8).to_le_bytes());
    bytes.extend_from_slice(&(channels * bits / 8).to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    for (l, r) in frames {
        for v in [l, r] {
            let pcm = (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            bytes.extend_from_slice(&pcm.to_le_bytes());
        }
    }
    std::fs::write(path, bytes).expect("write wav");
}

fn tone(frames: usize, hz: f64, amp: f32, start_frame: usize) -> Vec<(f32, f32)> {
    (0..frames)
        .map(|i| {
            let t = (start_frame + i) as f64 / SR as f64;
            let s = (2.0 * PI * hz * t).sin() as f32 * amp;
            (s, s)
        })
        .collect()
}

fn full_options() -> AnalysisOptions {
    AnalysisOptions {
        waveform_buckets: 256,
        waveform_levels: 3,
        spectrum_fft_size: 2048,
        loudness: true,
        true_peak: true,
        stereo: true,
        detection: true,
        ..AnalysisOptions::default()
    }
}

#[test]
fn real_wav_file_is_decoded_and_measured() {
    let dir = temp_dir("decode");
    let path = dir.join("tone.wav");
    write_wav16(&path, &tone(SR as usize, 997.0, 0.5, 0), SR);

    let report = analyze_file(&path, &full_options()).expect("analyse");

    assert_eq!(48_000, report.sample_rate);
    assert_eq!(2, report.channel_count);
    assert!((report.duration_secs - 1.0).abs() < 1e-3, "{}", report.duration_secs);
    // PCM-16 quantisation keeps this within a hundredth of a dB.
    assert!(
        (report.levels.peak_db + 6.02).abs() < 0.05,
        "peak {}",
        report.levels.peak_db
    );
    assert!(
        (report.levels.rms_db + 9.03).abs() < 0.1,
        "rms {}",
        report.levels.rms_db
    );
    let loud = report.loudness.expect("loudness");
    assert!(loud.integrated_lufs.is_finite());
    assert_eq!(loud.total_blocks, 7, "1 s has 7 overlapping 400 ms blocks");
    let tp = report.true_peak.expect("true peak");
    assert!(tp.peak_dbtp >= report.levels.peak_db - 1e-9);
    let stereo = report.stereo.expect("stereo");
    assert!(stereo.correlation > 0.999 && stereo.width < 1e-3);
    assert!(!report.waveform.is_empty());
    assert!(report.spectrum.is_some());
    let det = report.detection.expect("detection");
    assert!(det.clipping.is_empty());
    assert!(det.silence.is_empty());
}

/// Re-analysing a changed file reports the NEW values — the update gate.
#[test]
fn reanalysis_after_the_file_changes_reports_new_numbers() {
    let dir = temp_dir("update");
    let path = dir.join("take.wav");
    write_wav16(&path, &tone(SR as usize, 440.0, 0.5, 0), SR);
    let opts = AnalysisOptions {
        loudness: true,
        true_peak: true,
        ..AnalysisOptions::default()
    };
    let quiet = analyze_file(&path, &opts).expect("first");

    // Same length, +12 dB: the file is rewritten, the analysis is re-run.
    write_wav16(&path, &tone(SR as usize, 440.0, 0.5, 0), SR);
    write_wav16(&path, &tone(SR as usize, 440.0, 1.0, 0), SR);
    let loud = analyze_file(&path, &opts).expect("second");

    assert!(
        (loud.levels.peak_db - quiet.levels.peak_db - 6.02).abs() < 0.05,
        "peak must rise by 6 dB: {} → {}",
        quiet.levels.peak_db,
        loud.levels.peak_db
    );
    assert!(
        (loud.loudness.as_ref().expect("loudness").integrated_lufs
            - quiet.loudness.as_ref().expect("loudness").integrated_lufs
            - 6.02)
            .abs()
            < 0.3,
        "integrated loudness must follow the file"
    );
}

/// Digital silence on disk: peak/RMS are `-inf` and the whole span is one
/// silence region. This is the fixture that proves JSON `null` mapping matters.
#[test]
fn silent_file_reports_silence_regions_and_non_finite_levels() {
    let dir = temp_dir("silence");
    let path = dir.join("silence.wav");
    write_wav16(&path, &vec![(0.0, 0.0); SR as usize], SR);

    let report = analyze_file(&path, &full_options()).expect("analyse");
    assert!(report.levels.peak_db.is_infinite() && report.levels.peak_db < 0.0);
    assert!(report.levels.rms_db.is_infinite());
    assert!(report.loudness.expect("loudness").integrated_lufs.is_infinite());
    let det = report.detection.expect("detection");
    assert_eq!(1, det.silence.len(), "{:?}", det.silence);
    assert!(det.silence[0].start_sec < 0.02);
    assert!(report.waveform[0].buckets.iter().all(|b| b.peak == 0.0));
}

/// Clipping on disk is reported at the same level the file holds.
#[test]
fn clipped_file_reports_a_clipping_region() {
    let dir = temp_dir("clipping");
    let path = dir.join("clipped.wav");
    let frames: Vec<(f32, f32)> = (0..SR as usize)
        .map(|i| {
            let hot = i < SR as usize / 2;
            let v = if hot { 1.0 } else { 0.01 };
            (v, -v)
        })
        .collect();
    write_wav16(&path, &frames, SR);

    let report = analyze_file(&path, &full_options()).expect("analyse");
    let det = report.detection.expect("detection");
    assert_eq!(1, det.clipping.len(), "{:?}", det.clipping);
    assert!(
        (det.clipping[0].end_sec - 0.5).abs() < 0.01,
        "clipping must end at the half-second mark, got {}",
        det.clipping[0].end_sec
    );
    assert!((det.clipping[0].level_db - 0.0).abs() < 0.01);
}

/// A missing file is a typed error, never a silent zero-report.
#[test]
fn missing_file_is_an_error() {
    let dir = temp_dir("missing");
    let err = analyze_file(&dir.join("nope.wav"), &AnalysisOptions::default())
        .expect_err("missing file must fail");
    let msg = format!("{err:#}");
    assert!(
        msg.to_lowercase().contains("open") || msg.to_lowercase().contains("nope"),
        "error must name the failure: {msg}"
    );
}
