    use super::nr::*;
    use super::restore::*;
    use craft_audio::AudioBuffer;

    fn tone_buf(sr: u32, secs: f32, f: impl Fn(f32) -> f32) -> AudioBuffer {
        let n = (sr as f32 * secs) as usize;
        let ch: Vec<f32> = (0..n).map(|i| f(i as f32 / sr as f32)).collect();
        AudioBuffer { sample_rate: sr, channels: vec![ch] }
    }

    #[test]
    fn declick_detects_planted_clicks_and_scales_with_sensitivity() {
        // Clean sine + 5 planted impulses. Higher sensitivity must never
        // detect fewer clicks than lower sensitivity on this fixture.
        let make = || {
            let mut b = tone_buf(48_000, 1.0, |t| 0.3 * (2.0 * std::f32::consts::PI * 200.0 * t).sin());
            for k in 0..5 { b.channels[0][9_600 + k * 9_000] = 0.95; }
            b
        };
        let lo = declick(&mut make(), 0.0, true);
        let mid = declick(&mut make(), 0.5, true);
        let hi = declick(&mut make(), 1.0, true);
        assert!(hi >= 5, "expected >=5 detections at sens=1.0, got {hi}");
        assert!(hi >= mid && mid >= lo, "non-monotonic: lo={lo} mid={mid} hi={hi}");
        // No false-positive storm on clean speech-like tone.
        let mut clean = tone_buf(48_000, 1.0, |t| 0.3 * (2.0 * std::f32::consts::PI * 200.0 * t).sin());
        let fp = declick(&mut clean, 0.5, true);
        assert!(fp <= 2, "clean-tone false positives: {fp}");
    }

    #[test]
    fn hum_notch_removes_50hz_across_sample_rates() {
        for sr in [44_100u32, 48_000, 96_000] {
            let mut b = tone_buf(sr, 0.5, |t| 0.5 * (2.0 * std::f32::consts::PI * 50.0 * t).sin() + 0.3 * (2.0 * std::f32::consts::PI * 200.0 * t).sin());
            let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            let orig = rms(&b.channels[0].clone());
            hum_notch(&mut b, 50.0, 5);
            let after = rms(&b.channels[0]);
            // 50 Hz component gone: remaining ~0.3/sqrt(2)=0.212 vs orig sqrt((.25+.09)/2)=0.412
            assert!(after < orig * 0.65, "sr={sr}: rms {orig} -> {after}");
        }
    }

    #[test]
    fn hum_ring_probe() {
        // Phase-2D characterization probe: prints tail/hum/speech metrics
        // per Q (data in docs/PHASE2D_HUM_RINGING_REPORT.md). Assertions
        // for the adopted candidate (Q=15, before NR) are in the tests
        // immediately following this probe.
        let sr = 48_000u32;
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt();
        let db = |x: f32| 20.0 * x.max(1e-12).log10();
        // Loud harmonic stack (100 Hz f0, energy at notch freqs) 1 s -> silence 1 s
        let loud_then_silence = |transient: bool| -> Vec<f32> {
            let n = sr as usize * 2;
            (0..n).map(|i| {
                let t = i as f32 / sr as f32;
                if transient {
                    let env = if t < 0.02 { 1.0 } else { 0.0 };
                    let mut r = (i as u64).wrapping_mul(2654435761) % 1000;
                    r = r.wrapping_mul(1103515245).wrapping_add(12345);
                    env * 0.9 * (((r >> 8) as f32 / 524288.0) - 1.0)
                } else if t < 1.0 {
                    0.5 * (2.0 * std::f32::consts::PI * 100.0 * t).sin()
                        + 0.25 * (2.0 * std::f32::consts::PI * 200.0 * t).sin()
                        + 0.15 * (2.0 * std::f32::consts::PI * 300.0 * t).sin()
                } else { 0.0 }
            }).collect()
        };
        let hum_only = |hz: f32| -> Vec<f32> {
            let n = sr as usize * 2;
            (0..n).map(|i| {
                let t = i as f32 / sr as f32;
                (1..=5).map(|h| 0.2 / h as f32 * (2.0 * std::f32::consts::PI * hz * h as f32 * t).sin()).sum::<f32>()
            }).collect()
        };
        let clean_speech = |f0: f32| -> Vec<f32> {
            let n = sr as usize * 2;
            (0..n).map(|i| {
                let t = i as f32 / sr as f32;
                0.3 * (2.0 * std::f32::consts::PI * f0 * t).sin()
                    + 0.18 * (2.0 * std::f32::consts::PI * f0 * 2.7 * t).sin()
                    + 0.10 * (2.0 * std::f32::consts::PI * f0 * 6.1 * t).sin()
            }).collect()
        };
        for q in [30.0f32, 15.0, 8.0, 5.0, 3.0] {
            for transient in [false, true] {
                let src = loud_then_silence(transient);
                let mut b = AudioBuffer { sample_rate: sr, channels: vec![src.clone()] };
                hum_notch_q(&mut b, 50.0, 5, q);
                let ch = &b.channels[0];
                let s = sr as usize;
                let pre = rms(&ch[s/2..s]);
                let t1 = rms(&ch[s..s + s/10]);
                let t2 = rms(&ch[s + s/10..s + s*3/10]);
                let t3 = rms(&ch[s + s*3/10..s + s*6/10]);
                let t4 = rms(&ch[s + s*6/10..s + s]);
                eprintln!("Q={q} transient={transient} pre={:.1}dB tail0-100ms={:.1} 100-300={:.1} 300-600={:.1} 600-1000={:.1} (rel pre {:.1}/{:.1}/{:.1}/{:.1})",
                    db(pre), db(t1), db(t2), db(t3), db(t4), db(t1/pre), db(t2/pre), db(t3/pre), db(t4/pre));
            }
            // hum attenuation (steady, second half) 50 & 60
            for hz in [50.0f32, 60.0] {
                let src = hum_only(hz);
                let mut b = AudioBuffer { sample_rate: sr, channels: vec![src.clone()] };
                hum_notch_q(&mut b, hz, 5, q);
                let before = rms(&src[sr as usize..]);
                let after = rms(&b.channels[0][sr as usize..]);
                eprintln!("Q={q} hum{hz} attenuation={:.1} dB", db(before/after));
            }
            // speech preservation: error vs clean input (f0=120 and 85)
            for f0 in [120.0f32, 85.0] {
                let src = clean_speech(f0);
                let mut b = AudioBuffer { sample_rate: sr, channels: vec![src.clone()] };
                hum_notch_q(&mut b, 50.0, 5, q);
                let mid = sr as usize / 2;
                let err: Vec<f32> = b.channels[0][mid..].iter().zip(&src[mid..]).map(|(a, c)| a - c).collect();
                eprintln!("Q={q} speech f0={f0} errRel={:.1} dB outRmsRatio={:.2} dB",
                    db(rms(&err)/rms(&src[mid..])), db(rms(&b.channels[0][mid..])/rms(&src[mid..])));
            }
        }
    }

    // ---- Phase 2D regression tests for the adopted hum candidate:
    // Q=15 notches applied BEFORE NR+gate (server ordering; candidate C).
    fn hum_rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
    fn hum_db(x: f32) -> f32 { 20.0 * x.max(1e-12).log10() }

    #[test]
    fn hum_candidate_attenuates_50_60_harmonics_all_sample_rates() {
        for sr in [44_100u32, 48_000, 96_000] {
            for hz in [50.0f32, 60.0] {
                let n = (sr * 2) as usize;
                let src: Vec<f32> = (0..n).map(|i| {
                    let t = i as f32 / sr as f32;
                    (1..=5).map(|h| 0.2 / h as f32 * (2.0 * std::f32::consts::PI * hz * h as f32 * t).sin()).sum::<f32>()
                }).collect();
                let mut b = AudioBuffer { sample_rate: sr, channels: vec![src.clone()] };
                hum_notch_q(&mut b, hz, 5, 15.0);
                let half = n / 2;
                let att = hum_db(hum_rms(&src[half..]) / hum_rms(&b.channels[0][half..]));
                assert!(att >= 25.0, "sr={sr} hz={hz}: hum attenuation {att:.1} dB < 25");
                assert!(b.channels[0].iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn hum_candidate_tail_decays_after_loud_speech_and_transient() {
        let sr = 48_000u32;
        let s = sr as usize;
        // Loud harmonic stack 1 s -> digital silence 1 s.
        let loud: Vec<f32> = (0..2 * s).map(|i| {
            let t = i as f32 / sr as f32;
            if t < 1.0 {
                0.5 * (2.0 * std::f32::consts::PI * 100.0 * t).sin()
                    + 0.25 * (2.0 * std::f32::consts::PI * 200.0 * t).sin()
                    + 0.15 * (2.0 * std::f32::consts::PI * 300.0 * t).sin()
            } else { 0.0 }
        }).collect();
        let mut b = AudioBuffer { sample_rate: sr, channels: vec![loud.clone()] };
        hum_notch_q(&mut b, 50.0, 5, 15.0);
        let ch = &b.channels[0];
        let t100_300 = hum_rms(&ch[s + s / 10..s + s * 3 / 10]);
        let t300_600 = hum_rms(&ch[s + s * 3 / 10..s + s * 6 / 10]);
        eprintln!("Q15 loud->silence tail 100-300ms={:.1}dBFS 300-600={:.1}", hum_db(t100_300), hum_db(t300_600));
        assert!(hum_db(t100_300) <= -30.0, "tail 100-300ms too high: {:.1} dBFS (Q30 baseline was -24.4)", hum_db(t100_300));
        assert!(hum_db(t300_600) <= -55.0, "tail 300-600ms too high: {:.1} dBFS (Q30 was -44.2)", hum_db(t300_600));
        // No discontinuities in the tail: sample-to-sample steps stay tiny
        // (input tail is exact digital silence).
        let max_delta = ch[s + s * 3 / 10..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
        assert!(max_delta < 0.002, "tail discontinuity: max delta {max_delta}");
        assert!(ch[s..].iter().all(|v| v.is_finite()));

        // NOTE (Phase 2D finding): a hum->Wiener->gate chain does NOT clean
        // this fixture's tonal ringing â€” the ringing tones sit ~20 dB above
        // the hiss profile in their bins, so Wiener passes them (gain ~1,
        // same ceiling as speech-masked noise), and the gate's 80 ms
        // closing lag leaves the early tail energy. The adopted ordering's
        // benefit is therefore evidenced at server level on real material
        // (tests/audit/phase2d_measure.py: hum+rnnoise+gate and
        // hum+wiener+gate quiet windows vs the old after-NR hum
        // placement), not by this synthetic fixture. See report Â§6.

        // Loud transient (20 ms noise burst at 0.9 s) -> silence.
        let mut r: u64 = 4242;
        let mut next = move || { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((r >> 40) as f32 / (1u64 << 23) as f32) - 1.0 };
        let burst: Vec<f32> = (0..2 * s).map(|i| {
            let t = i as f32 / sr as f32;
            if (0.9..0.92).contains(&t) { 0.9 * next() } else { 0.0 }
        }).collect();
        let mut tb = AudioBuffer { sample_rate: sr, channels: vec![burst] };
        hum_notch_q(&mut tb, 50.0, 5, 15.0);
        let tt = hum_rms(&tb.channels[0][s + s / 5..s + s / 2]); // 0.28-0.58 s after burst end
        eprintln!("Q15 transient tail (280-580ms post)={:.1}dBFS", hum_db(tt));
        assert!(hum_db(tt) <= -60.0, "transient tail too high: {:.1} dBFS", hum_db(tt));
    }

    #[test]
    fn hum_candidate_preserves_speech_stereo_and_adds_no_dc() {
        let sr = 48_000u32;
        for f0 in [85.0f32, 120.0] {
            let n = (sr * 2) as usize;
            let src: Vec<f32> = (0..n).map(|i| {
                let t = i as f32 / sr as f32;
                0.3 * (2.0 * std::f32::consts::PI * f0 * t).sin()
                    + 0.18 * (2.0 * std::f32::consts::PI * f0 * 2.7 * t).sin()
                    + 0.10 * (2.0 * std::f32::consts::PI * f0 * 6.1 * t).sin()
            }).collect();
            // Identical stereo must remain identical (no channel imbalance),
            // and each channel sees the same cascaded state reset.
            let mut b = AudioBuffer { sample_rate: sr, channels: vec![src.clone(), src.clone()] };
            hum_notch_q(&mut b, 50.0, 5, 15.0);
            assert_eq!(b.channels[0], b.channels[1], "stereo channels diverged");
            let mid = n / 2;
            let level = hum_db(hum_rms(&b.channels[0][mid..]) / hum_rms(&src[mid..]));
            let err: Vec<f32> = b.channels[0][mid..].iter().zip(&src[mid..]).map(|(a, c)| a - c).collect();
            let err_rel = hum_db(hum_rms(&err) / hum_rms(&src[mid..]));
            eprintln!("Q15 speech f0={f0} level={level:.2}dB errRel={err_rel:.1}dB");
            assert!(level > -1.5 && level < 0.5, "f0={f0} level change {level:.2} dB");
            assert!(err_rel <= -10.0, "f0={f0} speech waveform error {err_rel:.1} dB (Q30 was -19.3/-23.3)");
            let dc = b.channels[0].iter().sum::<f32>() / n as f32;
            assert!(dc.abs() < 1e-3, "DC offset introduced: {dc}");
        }
        // Continuous background noise: hum stage must neither explode nor
        // pump it (notches remove only narrow LF slices).
        let mut rng: u64 = 7;
        let mut next = move || { rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0 };
        let noise: Vec<f32> = (0..96_000).map(|_| next() * 0.02).collect();
        let mut b = AudioBuffer { sample_rate: sr, channels: vec![noise.clone()] };
        hum_notch_q(&mut b, 50.0, 5, 15.0);
        let ratio = hum_rms(&b.channels[0][4800..]) / hum_rms(&noise[4800..]);
        assert!(b.channels[0].iter().all(|v| v.is_finite()));
        assert!(ratio > 0.7 && ratio < 1.05, "noise level changed implausibly: ratio {ratio}");
        let dc = b.channels[0].iter().sum::<f32>() / b.channels[0].len() as f32;
        assert!(dc.abs() < 1e-4, "noise DC offset: {dc}");
    }

    #[test]
    fn noise_reduce_preserves_stereo_identity_and_reduces_hiss() {
        let mut rng: u64 = 42;
        let mut next = move || { rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0 };
        let sr = 48_000u32;
        let n = sr as usize * 2;
        let mut ch0 = vec![0f32; n];
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let env = if t > 0.5 { 1.0 } else { 0.0 };
            ch0[i] = 0.3 * (2.0 * std::f32::consts::PI * 180.0 * t).sin() * env + next() * 0.05;
        }
        let mut buf = AudioBuffer { sample_rate: sr, channels: vec![ch0.clone(), ch0.clone()] };
        noise_reduce(&mut buf, 0.85, None);
        // identical channels must remain identical (shared gain)
        assert_eq!(buf.channels[0], buf.channels[1]);
        // hiss-only first 0.4 s quieter after processing
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let end = (sr as f32 * 0.4) as usize;
        let after = rms(&buf.channels[0][..end]);
        let orig = rms(&ch0[..end]);
        assert!(after < orig * 0.8, "hiss rms {orig} -> {after}");
    }

    #[test]
    fn wiener_reduces_hiss_and_preserves_stereo_identity() {
        let mut rng: u64 = 7;
        let mut next = move || { rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0 };
        let sr = 48_000u32;
        let n = sr as usize * 2;
        let mut ch0 = vec![0f32; n];
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let env = if t > 0.5 { 1.0 } else { 0.0 };
            ch0[i] = 0.3 * (2.0 * std::f32::consts::PI * 180.0 * t).sin() * env + next() * 0.05;
        }
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let end = (sr as f32 * 0.4) as usize;
        let orig = rms(&ch0[..end]);
        let mut buf = AudioBuffer { sample_rate: sr, channels: vec![ch0.clone(), ch0] };
        noise_reduce_wiener(&mut buf, 0.85, None);
        assert_eq!(buf.channels[0], buf.channels[1]);
        assert!(rms(&buf.channels[0][..end]) < orig * 0.85, "wiener hiss rms {orig} -> {}", rms(&buf.channels[0][..end]));
    }

    #[test]
    fn wiener_diag_matches_plain_output_and_classifies() {
        let mut rng: u64 = 99;
        let mut next = move || { rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0 };
        let sr = 48_000u32;
        let n = sr as usize * 2;
        let mut ch0 = vec![0f32; n];
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let env = if t > 0.5 { 1.0 } else { 0.0 };
            ch0[i] = 0.3 * (2.0 * std::f32::consts::PI * 180.0 * t).sin() * env + next() * 0.05;
        }
        let mut plain = AudioBuffer { sample_rate: sr, channels: vec![ch0.clone()] };
        noise_reduce_wiener(&mut plain, 0.85, None);
        let mut diagbuf = AudioBuffer { sample_rate: sr, channels: vec![ch0] };
        let d = noise_reduce_wiener_diag(&mut diagbuf, 0.85, None);
        assert_eq!(plain.channels[0], diagbuf.channels[0], "diagnostics must not change output samples");
        assert!(d.total_bins > 0 && d.speech_bins > 0 && d.noise_bins > 0, "diag counts: {d:?}");
        // Unweighted bin means are both ~floor (most bins are empty even
        // during speech); the ENERGY-weighted means must separate clearly.
        assert!(d.speech_weighted_mean_gain_db > d.noise_weighted_mean_gain_db + 2.0,
            "weighted: noise {} speech {} (unweighted noise {} speech {})",
            d.noise_weighted_mean_gain_db, d.speech_weighted_mean_gain_db,
            d.noise_mean_gain_db, d.speech_mean_gain_db);
        assert!(d.pct_at_least_3db >= d.pct_at_least_6db && d.pct_at_least_6db >= d.pct_at_least_10db
                && d.pct_at_least_10db >= d.pct_at_least_15db, "pct monotonicity: {d:?}");
        assert!(d.band_profile_power.iter().all(|v| *v >= 0.0));
    }

    #[test]
    fn declick_locations_and_profile_spectrum_are_reported() {
        let mut b = tone_buf(48_000, 1.0, |t| 0.3 * (2.0 * std::f32::consts::PI * 200.0 * t).sin());
        for k in 0..3 { b.channels[0][9_600 + k * 9_000] = 0.95; }
        let locs = declick_with_locations(&mut b, 1.0, true);
        assert!(locs.len() >= 3, "locations: {locs:?}");
        let spec = profile_spectrum_db(&b, None, 64);
        assert_eq!(spec.len(), 64);
        assert!(spec.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn pause_gate_suppresses_quiet_preserves_loud() {
        let mut b = tone_buf(48_000, 2.0, |t| {
            let amp = if t < 1.0 { 0.5 } else { 0.002 };
            amp * (2.0 * std::f32::consts::PI * 200.0 * t).sin()
        });
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let loud0 = rms(&b.channels[0][..44_000]);
        let quiet0 = rms(&b.channels[0][62_000..92_000]);
        pause_gate(&mut b, -30.0, 3.0, 42.0);
        let loud1 = rms(&b.channels[0][..44_000]);
        let quiet1 = rms(&b.channels[0][62_000..92_000]);
        assert!(loud1 > loud0 * 0.85, "loud {loud0} -> {loud1}");
        assert!(quiet1 < quiet0 * 0.2, "quiet {quiet0} -> {quiet1}");
    }

    #[test]
    fn fill_uses_explicit_tone_range_not_start() {
        let mut b = tone_buf(48_000, 1.0, |t| if t < 0.25 { 1.0 } else if t < 0.5 { 0.1 } else { 0.9 });
        // tone = quiet 0.1 segment [0.25s,0.5s); region in loud 0.9 area
        let sr = 48_000usize;
        fill_regions_with_tone(&mut b, &[(sr / 2, sr / 2 + 1000)], (sr / 4, sr / 2));
        let mid = b.channels[0][sr / 2 + 500];
        assert!(mid < 0.4, "filled sample should be near tone 0.1, got {mid}");
    }
