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

/// The bounded-waveform path assumes `decode_audio_range` really stops at the
/// requested window. Existing output-equivalence tests cannot catch an
/// unbounded decode because slicing the samples to the window hides it, so
/// assert the decoder's own duration here.
/// The interleaved waveform fold must be byte-for-byte equivalent to the old
/// planar path it replaces, so zoom/merge behaviour is unchanged.
/// The fallible planar copy used by whole-file analysis must produce exactly
/// the same data as the old infallible constructor.
#[test]
fn fallible_planar_copy_matches_infallible_copy() {
    let frames = SR as usize;
    let pairs = tone(frames, 997.0, 0.5, 0);
    let samples: Vec<f32> = pairs.iter().flat_map(|(l, r)| [*l, *r]).collect();

    let want = ner_audio::analysis::Pcm::from_interleaved(&samples, SR, 2);
    let got = ner_audio::analysis::Pcm::try_from_interleaved(&samples, SR, 2).expect("fallible copy");
    assert_eq!(got.channels, want.channels);
    assert_eq!(got.frames, want.frames);
}

#[test]
fn interleaved_waveform_matches_planar_waveform() {
    let frames = SR as usize * 2;
    let pairs = tone(frames, 440.0, 0.5, 0);
    let samples: Vec<f32> = pairs.iter().flat_map(|(l, r)| [*l, *r]).collect();

    let got = ner_audio::analysis::waveform::waveform_level_interleaved(&samples, 2, frames, 120);
    let pcm = ner_audio::analysis::Pcm::from_interleaved(&samples, SR, 2);
    let want = ner_audio::analysis::waveform::waveform_level(&pcm.channels, pcm.frames, 120);

    assert_eq!(got, want);
}

#[test]
fn audio_range_decode_is_actually_bounded_for_wav() {
    let dir = temp_dir("range-bound");
    let path = dir.join("long.wav");
    let seconds = 40usize;
    write_wav16(&path, &tone(seconds * SR as usize, 440.0, 0.5, 0), SR);

    let mixer = ner_audio::AudioMixer::new(48_000, 2);
    let (decoded, _) = mixer
        .decode_audio_range(&path, 0.0, Some(32_000.0))
        .expect("range decode");
    assert!(
        decoded.duration_secs <= 32.5,
        "32 s window decoded {:.1}s",
        decoded.duration_secs
    );
}

#[test]
fn bounded_waveform_decode_matches_whole_file_across_a_window_boundary() {
    // 34 s spans the 32 s decode window, so this exercises the second window
    // and the leading-overlap trim. The whole-file path stays safe at 34 s
    // (~13 MB) and serves as the oracle for the bounded path.
    let dir = temp_dir("waveform-window");
    let path = dir.join("long.wav");
    let seconds = 34usize;
    write_wav16(&path, &tone(seconds * SR as usize, 440.0, 0.5, 0), SR);

    let (bounded, rate) =
        ner_audio::analysis::decode_file_to_waveform(&path, 16).expect("bounded waveform");
    let whole = ner_audio::analysis::decode_file_to_pcm(&path).expect("whole-file pcm");
    let oracle = ner_audio::analysis::waveform::waveform_level(&whole.channels, whole.frames, 16 * seconds);

    assert_eq!(rate, SR);
    assert_eq!(bounded.frames_per_bucket, oracle.frames_per_bucket);
    assert_eq!(bounded.frames, oracle.frames, "window trim must not drop samples");
    assert_eq!(bounded.buckets.len(), oracle.buckets.len());
    for (i, (got, want)) in bounded.buckets.iter().zip(oracle.buckets.iter()).enumerate() {
        assert!((got.peak - want.peak).abs() < 0.01, "bucket {i}: {} vs {}", got.peak, want.peak);
    }
}

#[test]
fn range_waveform_decode_matches_whole_file_over_the_same_window() {
    let dir = temp_dir("waveform-range");
    let path = dir.join("long.wav");
    let seconds = 34usize;
    write_wav16(&path, &tone(seconds * SR as usize, 440.0, 0.5, 0), SR);

    let (range, rate, start_sec) =
        ner_audio::analysis::decode_range_to_waveform(&path, 10.0, 30.0, 16, &|| false)
            .expect("range waveform");
    assert_eq!(rate, SR);
    assert!((start_sec - 10.0).abs() < 1e-6);

    let whole = ner_audio::analysis::decode_file_to_pcm(&path).expect("whole pcm");
    let whole_level =
        ner_audio::analysis::waveform::waveform_level(&whole.channels, whole.frames, 16 * seconds);
    let oracle = ner_audio::analysis::waveform::slice_and_merge(
        &whole_level,
        (10.0 * SR as f64) as usize,
        (30.0 * SR as f64) as usize,
        16 * 20,
    );

    assert!(
        (range.frames as f64 - 20.0 * SR as f64).abs() < SR as f64 * 0.1,
        "range covered {} frames",
        range.frames
    );
    assert!(!range.buckets.is_empty());

    // The range grid is range-relative and the oracle grid is source-relative,
    // so compare both folded to the same coarse count.
    let fold = |lvl: &ner_audio::analysis::waveform::WaveformLevel, n: usize| {
        ner_audio::analysis::waveform::slice_and_merge(lvl, 0, lvl.frames, n)
    };
    let got = fold(&range, 64);
    let want = fold(&oracle, 64);
    assert_eq!(got.buckets.len(), want.buckets.len());
    for (i, (g, w)) in got.buckets.iter().zip(want.buckets.iter()).enumerate() {
        assert!((g.peak - w.peak).abs() < 0.02, "bucket {i}: {} vs {}", g.peak, w.peak);
    }
}

#[test]
fn range_waveform_decode_reads_only_the_requested_span() {
    let dir = temp_dir("waveform-range-bounded");
    let path = dir.join("long.wav");
    let seconds = 40usize;
    write_wav16(&path, &tone(seconds * SR as usize, 440.0, 0.5, 0), SR);

    let (range, _rate, _start) =
        ner_audio::analysis::decode_range_to_waveform(&path, 0.0, 5.0, 16, &|| false)
            .expect("range waveform");
    let covered = range.frames as f64 / SR as f64;
    assert!((covered - 5.0).abs() < 0.5, "covered {covered}s, expected ~5s");
    assert!(
        covered < seconds as f64 / 2.0,
        "a 5 s window must not decode the {seconds} s file"
    );
}

#[test]
fn range_waveform_decode_is_cancellable_between_windows() {
    let dir = temp_dir("waveform-range-cancel");
    let path = dir.join("long.wav");
    let seconds = 40usize;
    write_wav16(&path, &tone(seconds * SR as usize, 440.0, 0.5, 0), SR);

    let calls = std::sync::atomic::AtomicUsize::new(0);
    let cancel = || calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 1;
    let err = ner_audio::analysis::decode_range_to_waveform(&path, 0.0, 40.0, 16, &cancel)
        .expect_err("cancelled range decode");
    assert!(format!("{err:#}").contains("cancelled"), "{err:#}");
    assert!(
        calls.load(std::sync::atomic::Ordering::Relaxed) >= 2,
        "cancel must be observed after the first window"
    );
}

#[test]
fn decimated_pcm_bounds_a_long_file_without_decoding_it_whole() {
    let dir = temp_dir("decimate");
    let path = dir.join("tone.wav");
    let seconds = 5usize;
    write_wav16(&path, &tone(seconds * SR as usize, 440.0, 0.5, 0), SR);

    let (pcm, rate, channels) =
        ner_audio::analysis::decode_file_to_decimated_pcm(&path, 12_000).expect("decimate");
    assert_eq!(rate, 12_000);
    assert_eq!(channels, 2);
    let decoded_seconds = pcm.len() as f64 / (rate as f64 * channels as f64);
    assert!(
        (decoded_seconds - seconds as f64).abs() < 0.1,
        "decoded {decoded_seconds}s"
    );
    assert!(
        pcm.len() < seconds * SR as usize * channels / 3,
        "decimated payload must be far smaller than the source"
    );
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
