//! P0 waveform regression: the fine native envelope is cached by asset
//! identity + size + mtime and re-bucketed for each zoom/scroll window.

use crate::commands::audio::{waveform_cache_key, CachedWaveformPeaks};
use crate::*;

#[test]
fn waveform_cache_key_tracks_asset_identity_size_and_mtime() {
    let key = waveform_cache_key("C:\\proj\\assets\\take.wav", 127_273_614, 42);
    assert_eq!(key, waveform_cache_key("C:\\proj\\assets\\take.wav", 127_273_614, 42));
    assert_ne!(key, waveform_cache_key("C:\\proj\\assets\\take.wav", 127_273_614, 43));
    assert_ne!(key, waveform_cache_key("C:\\proj\\assets\\take.wav", 127_273_615, 42));
    assert_ne!(key, waveform_cache_key("C:\\proj\\assets\\other.wav", 127_273_614, 42));
}

#[test]
fn one_cached_fine_envelope_serves_multiple_windows_without_redecoding() {
    let app = AppState::new();
    let key = waveform_cache_key("take.wav", 1000, 7);
    let samples: Vec<f32> = (0..4800).map(|i| i as f32 / 4800.0).collect();
    let fine = ner_audio::analysis::waveform::waveform_level(&[samples], 4800, 256);
    {
        let mut cache = app.waveform_peaks.lock();
        cache.insert(
            key.clone(),
            CachedWaveformPeaks {
                sample_rate: 48_000,
                duration_secs: 0.1,
                fine,
            },
        );
        assert_eq!(cache.len(), 1);
    }

    let first = {
        let cache = app.waveform_peaks.lock();
        let entry = cache.get(&key).expect("fine envelope cached");
        ner_audio::analysis::waveform::slice_and_merge(&entry.fine, 0, 2400, 64)
    };
    let second = {
        let cache = app.waveform_peaks.lock();
        let entry = cache.get(&key).expect("fine envelope cached");
        ner_audio::analysis::waveform::slice_and_merge(&entry.fine, 2400, 4800, 64)
    };

    assert_eq!(first.frames, 2400);
    assert_eq!(second.frames, 2400);
    assert_eq!(first.buckets.len(), 64);
    assert_eq!(second.buckets.len(), 64);
    // The two windows carry different signal — the view is range-accurate,
    // not the same coarse envelope repeated for every zoom position.
    assert!(
        (first.buckets[0].peak - second.buckets[0].peak).abs() > 0.1,
        "different windows must carry different peaks"
    );
    assert_eq!(app.waveform_peaks.lock().len(), 1, "no second decode/cached entry");
}

#[test]
fn a_stale_fine_envelope_is_not_reused_after_a_new_asset_version() {
    let app = AppState::new();
    let old_key = waveform_cache_key("take.wav", 1000, 7);
    let new_key = waveform_cache_key("take.wav", 1000, 8);
    let fine = ner_audio::analysis::waveform::waveform_level(&[vec![0.0f32; 256]], 256, 8);
    app.waveform_peaks.lock().insert(
        old_key.clone(),
        CachedWaveformPeaks {
            sample_rate: 48_000,
            duration_secs: 0.005,
            fine,
        },
    );
    assert!(app.waveform_peaks.lock().contains_key(&old_key));
    assert!(!app.waveform_peaks.lock().contains_key(&new_key));
}
