//! dsp.rs — Shared DSP primitives (specs/AUDIO_DSP_CONTRACT.md §3).
//!
//! TS mirror: video-editor/src/features/editor/audio/dsp/math.ts and the
//! radix-2 FFT in audio/dsp/processors.ts. Change control (§20.4): edits here
//! must be mirrored on the TS side in the same change.

/// dB → linear amplitude (−96 dB floor, matching the TS registry helper).
pub fn db_to_gain(db: f64) -> f32 {
    10f32.powf((db.max(-96.0)) as f32 / 20.0)
}

/// Amplitude → dB with a −120 dB floor.
pub fn amp_to_db(x: f32) -> f64 {
    let a = x.abs().max(1e-12) as f64;
    (20.0 * a.log10()).max(-120.0)
}

/// One-pole coefficient for a time constant in milliseconds.
pub fn coef_from_ms(ms: f64, sample_rate: f32) -> f32 {
    let s = ((ms / 1000.0).max(1e-4) as f32) * sample_rate;
    (-1.0 / s).exp() as f32
}

// ─── RBJ Audio EQ Cookbook biquad ───────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BiquadType {
    LowPass,
    HighPass,
    BandPass,
    LowShelf,
    HighShelf,
    Peaking,
    Notch,
    AllPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

/// RBJ cookbook coefficients (normalized by a0). Matches Web Audio's
/// BiquadFilterNode transfer functions closely enough for the §20.2
/// response-domain tolerance (≤0.25 dB swept-sine).
pub fn rbj_coeffs(
    ty: BiquadType,
    freq: f64,
    q: f64,
    gain_db: f64,
    sample_rate: f64,
) -> BiquadCoeffs {
    let f0 = freq.min(sample_rate * 0.45).max(10.0);
    let w0 = 2.0 * std::f64::consts::PI * f0 / sample_rate;
    let cw = w0.cos();
    let sw = w0.sin();
    let a = 10f64.powf(gain_db / 40.0);
    let q = q.max(1e-4);

    let (bb, aa) = match ty {
        BiquadType::LowPass => {
            let al = sw / (2.0 * q);
            (
                [(1.0 - cw) / 2.0, 1.0 - cw, (1.0 - cw) / 2.0],
                [1.0 + al, -2.0 * cw, 1.0 - al],
            )
        }
        BiquadType::HighPass => {
            let al = sw / (2.0 * q);
            (
                [(1.0 + cw) / 2.0, -(1.0 + cw), (1.0 + cw) / 2.0],
                [1.0 + al, -2.0 * cw, 1.0 - al],
            )
        }
        BiquadType::BandPass => {
            // Constant skirt gain (Web Audio uses this variant).
            let al = sw / (2.0 * q);
            ([al, 0.0, -al], [1.0 + al, -2.0 * cw, 1.0 - al])
        }
        BiquadType::Notch => {
            let al = sw / (2.0 * q);
            ([1.0, -2.0 * cw, 1.0], [1.0 + al, -2.0 * cw, 1.0 - al])
        }
        BiquadType::AllPass => {
            let al = sw / (2.0 * q);
            (
                [1.0 - al, -2.0 * cw, 1.0 + al],
                [1.0 + al, -2.0 * cw, 1.0 - al],
            )
        }
        BiquadType::LowShelf => {
            // RBJ S=1 shelf form: a0/a2 carry the 2*sqrt(A)*sin(w0) term
            // (NOT alpha); b terms carry an outer A factor.
            let two_sqa = 2.0 * a.sqrt() * sw;
            (
                [
                    a * ((a + 1.0) - (a - 1.0) * cw + two_sqa),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
                    a * ((a + 1.0) - (a - 1.0) * cw - two_sqa),
                ],
                [
                    (a + 1.0) + (a - 1.0) * cw + two_sqa,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cw),
                    (a + 1.0) + (a - 1.0) * cw - two_sqa,
                ],
            )
        }
        BiquadType::HighShelf => {
            let two_sqa = 2.0 * a.sqrt() * sw;
            (
                [
                    a * ((a + 1.0) + (a - 1.0) * cw + two_sqa),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
                    a * ((a + 1.0) + (a - 1.0) * cw - two_sqa),
                ],
                [
                    (a + 1.0) - (a - 1.0) * cw + two_sqa,
                    2.0 * ((a - 1.0) - (a + 1.0) * cw),
                    (a + 1.0) - (a - 1.0) * cw - two_sqa,
                ],
            )
        }
        BiquadType::Peaking => {
            let al = sw / (2.0 * q);
            (
                [1.0 + al * a, -2.0 * cw, 1.0 - al * a],
                [1.0 + al / a, -2.0 * cw, 1.0 - al / a],
            )
        }
    };

    BiquadCoeffs {
        b0: (bb[0] / aa[0]) as f32,
        b1: (bb[1] / aa[0]) as f32,
        b2: (bb[2] / aa[0]) as f32,
        a1: (aa[1] / aa[0]) as f32,
        a2: (aa[2] / aa[0]) as f32,
    }
}

/// Per-channel biquad state with denormal protection (contract §1).
#[derive(Debug, Clone)]
pub struct Biquad {
    pub c: BiquadCoeffs,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    pub fn new(ty: BiquadType, freq: f64, q: f64, gain_db: f64, sample_rate: f64) -> Self {
        Self {
            c: rbj_coeffs(ty, freq, q, gain_db, sample_rate),
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    /// Build from explicit coefficients (e.g. the BS.1770 K-weighting stages).
    pub fn from_coeffs(c: BiquadCoeffs) -> Self {
        Self {
            c,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, c: BiquadCoeffs) {
        self.c = c;
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.c.b0 * x + self.c.b1 * self.x1 + self.c.b2 * self.x2
            - self.c.a1 * self.y1
            - self.c.a2 * self.y2;
        // Denormal flush (contract §1: add tiny DC to state feedback).
        const DC: f32 = 1e-20;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y + DC;
        y
    }
}

// ─── Radix-2 in-place FFT (mirror of processors.ts `fft`) ───────────────────

/// sign: forward=false, inverse=true (inverse also scales by 1/N).
pub fn fft(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    // Bit-reversal permutation.
    let mut j: usize = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len: usize = 2;
    while len <= n {
        let ang = (if inverse { 2.0 } else { -2.0 }) * std::f32::consts::PI / len as f32;
        let wr = ang.cos();
        let wi = ang.sin();
        let mut i = 0;
        while i < n {
            let mut cr = 1.0f32;
            let mut ci = 0.0f32;
            for k in 0..len / 2 {
                let a = i + k;
                let b = i + k + len / 2;
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
    if inverse {
        for k in 0..n {
            re[k] /= n as f32;
            im[k] /= n as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_db_roundtrip() {
        assert!((db_to_gain(6.0) - 1.9953).abs() < 1e-3);
        assert!((db_to_gain(-6.0) - 0.5012).abs() < 1e-3);
    }

    #[test]
    fn lowpass_attenuates_high() {
        let mut bq = Biquad::new(BiquadType::LowPass, 1000.0, 0.707, 0.0, 48000.0);
        // Feed 8 kHz sine, measure steady-state amplitude.
        let n = 4800;
        let mut peak = 0.0f32;
        for i in 0..n {
            let x = (2.0 * std::f64::consts::PI * 8000.0 * i as f64 / 48000.0).sin() as f32;
            let y = bq.tick(x);
            if i > n / 2 {
                peak = peak.max(y.abs());
            }
        }
        assert!(
            peak < 0.2,
            "8kHz through 1kHz LPF should be attenuated (peak={})",
            peak
        );
    }

    #[test]
    fn fft_sine_bin() {
        let n = 1024;
        let mut re: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 8.0 * i as f32 / n as f32).cos())
            .collect();
        let mut im = vec![0.0f32; n];
        fft(&mut re, &mut im, false);
        // Energy concentrated at bin 8.
        let mag = |k: usize| (re[k] * re[k] + im[k] * im[k]).sqrt();
        assert!(mag(8) > 400.0, "bin 8 magnitude {}", mag(8));
        // f32 accumulation allows tiny numerical leakage into neighbors.
        assert!(mag(7) < 5.0, "bin 7 leakage {}", mag(7));
        assert!(mag(9) < 5.0, "bin 9 leakage {}", mag(9));
    }
}
