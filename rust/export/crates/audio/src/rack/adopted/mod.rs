//! adopted — audio effects ported from `filmcraft-main/crates/audio-dsp`
//! (2026-11-12 adoption batch, one module per effect).
//!
//! Porting contract (shared by every module in this directory):
//!   * The Filmcraft DSP math is preserved as-is (formulas, constants,
//!     ordering); only the host shell was translated.
//!   * Filmcraft's `AudioEffect` trait (`set_param` + full-buffer `process`)
//!     was translated to this engine's `Stage` trait: parameters are read
//!     per 128-frame block from the automation table (`EffectAutomation`),
//!     exactly like every other adopted rack stage. Filmcraft's internal
//!     one-pole `Smoothed` ramps were dropped — the native session slews
//!     continuous params (Lane A) and reads lanes at block boundaries, so
//!     inner smoothing would double-smooth.
//!   * Stereo is the only supported channel layout (engine `StereoBuf`).
//!   * Param keys match the TS effect defs (`data/audio-effects/*`), which
//!     in turn mirror the Filmcraft param ids verbatim.
//!
//! NOT adopted here: `loudness_meter` (analysis panel tool, native meter
//! lives behind `octavius_audio_session_tap`), `mute`, `route*`, `invert`,
//! `stereo_expander` (already covered by `stereo-tools`), `balance` (covered
//! by `stereo-tools` pan law), `channel_route` (covered by swap in
//! stereo-tools), `convolution_reverb` (our reverb IS an IR convolver).

pub mod ambisonics_panner;
pub mod binauralizer;
pub mod channel_volume;
pub mod distortion;
pub mod dynamics_rack;
pub mod guitar_suite;
pub mod mastering;
pub mod notch_filter;
pub mod simple_eq;
pub mod surround_reverb;
pub mod vocal_enhancer;

pub use ambisonics_panner::AmbisonicsPanner;
pub use binauralizer::Binauralizer;
pub use channel_volume::ChannelVolume;
pub use distortion::Distortion;
pub use dynamics_rack::DynamicsRack;
pub use guitar_suite::GuitarSuite;
pub use mastering::Mastering;
pub use notch_filter::NotchFilter;
pub use simple_eq::SimpleEq;
pub use surround_reverb::SurroundReverb;
pub use vocal_enhancer::VocalEnhancer;

#[inline]
pub(crate) fn coef(ms: f32, sr: f32) -> f32 {
    if ms <= 0.0 {
        0.0
    } else {
        (-1.0 / (ms * 0.001 * sr)).exp()
    }
}

/// Linear → dB with a −200 dB floor.
#[inline]
pub(crate) fn lin_db(x: f32) -> f32 {
    20.0 * x.max(1e-10).log10()
}

/// Cubic soft clipper with ceiling `t` (linear): identity below t/2, smooth to exactly ±t.
#[inline]
pub(crate) fn soft_clip(x: f32, t: f32) -> f32 {
    let k = 0.5 * t;
    let a = x.abs();
    if a <= k {
        x
    } else {
        let u = ((a - k) / (2.0 * (t - k))).min(1.0);
        let y = k + (t - k) * (2.0 * u - u * u);
        y.copysign(x)
    }
}

/// Static downward-expander curve (output dB), attenuation limited to `range` dB.
#[inline]
pub(crate) fn expander_curve(x: f32, threshold: f32, ratio: f32, range: f32) -> f32 {
    if x >= threshold {
        x
    } else {
        x + ((x - threshold) * (ratio - 1.0)).max(-range)
    }
}

/// Static compressor curve with optional soft knee (dB).
#[inline]
pub(crate) fn compressor_curve(x: f32, threshold: f32, ratio: f32, knee: f32) -> f32 {
    let d = x - threshold;
    if knee > 0.0 && 2.0 * d.abs() <= knee {
        x + (1.0 / ratio - 1.0) * (d + knee / 2.0).powi(2) / (2.0 * knee)
    } else if d > 0.0 {
        threshold + d / ratio
    } else {
        x
    }
}

/// Envelope follower smoother in dB domain (falling = attack, rising = release).
#[inline]
pub(crate) fn smooth(env: &mut f32, target: f32, att: f32, rel: f32) {
    let c = if target < *env { att } else { rel };
    *env = c * *env + (1.0 - c) * target;
    if env.abs() < 1e-7 {
        *env = 0.0;
    }
}

/// DC blocker (`y = x − x₋₁ + R·y₋₁`, R ≈ 0.995 at 48 kHz → ~20 Hz).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DcBlock {
    x1: f64,
    y1: f64,
}

impl DcBlock {
    pub(crate) fn r(sr: f32) -> f64 {
        1.0 - 2.0 * std::f64::consts::PI * 20.0 / sr as f64
    }
    #[inline]
    pub(crate) fn tick(&mut self, r: f64, x: f32) -> f32 {
        let y = x as f64 - self.x1 + r * self.y1;
        self.x1 = x as f64;
        self.y1 = y;
        y as f32
    }
}

/// One-pole low-pass (`y += a·(x − y)`), coefficient from cutoff frequency.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OnePole {
    y: f64,
}

impl OnePole {
    pub(crate) fn alpha(hz: f32, sr: f32) -> f64 {
        1.0 - (-2.0 * std::f64::consts::PI * (hz.clamp(1.0, sr * 0.49) as f64) / sr as f64).exp()
    }
    #[inline]
    pub(crate) fn lp(&mut self, a: f64, x: f32) -> f32 {
        self.y += a * (x as f64 - self.y);
        self.y as f32
    }
    /// High-pass as the complement of the low-pass.
    #[inline]
    pub(crate) fn hp(&mut self, a: f64, x: f32) -> f32 {
        x - self.lp(a, x)
    }
}

/// Circular delay line with linear-interpolated fractional reads.
#[derive(Clone, Debug)]
pub(crate) struct DelayLine {
    buf: Vec<f32>,
    w: usize,
}

impl DelayLine {
    pub(crate) fn new(max: usize) -> Self {
        DelayLine { buf: vec![0.0; max + 3], w: 0 }
    }
    #[inline]
    pub(crate) fn read(&self, d: f32) -> f32 {
        let len = self.buf.len();
        let d = d.clamp(0.0, (len - 3) as f32);
        let di = d.floor();
        let frac = d - di;
        let i0 = (self.w + len - 1 - di as usize) % len;
        let i1 = (i0 + len - 1) % len;
        self.buf[i0] + (self.buf[i1] - self.buf[i0]) * frac
    }
    #[inline]
    pub(crate) fn push(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w += 1;
        if self.w == self.buf.len() {
            self.w = 0;
        }
    }
}

/// Air-absorption model for the binauralizer (head shadow as a pure delay +
/// one-pole low-pass tuned by source azimuth).
#[derive(Clone, Debug, Default)]
pub(crate) struct Shadow {
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    a: f64,
}

impl Shadow {
    pub(crate) fn design(angle_deg: f32, _head_radius: f32, sr: f32) -> Self {
        // Approximation of the diffraction low-pass: cutoff falls as the source
        // moves toward the far ear (90°+ becomes heavily shadowed).
        let f = 2000.0 + (20000.0 - 2000.0) * (1.0 - (angle_deg.to_radians() / std::f32::consts::PI).sin().abs());
        Shadow { x1: 0.0, y1: 0.0, a: OnePole::alpha(f, sr) }
    }
    pub(crate) fn set_coeffs(&mut self, other: &Shadow) {
        self.a = other.a;
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
    #[inline]
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let y = self.y1 + self.a * (x as f64 - self.y1);
        self.y1 = y;
        y as f32
    }
}

/// Speed of sound in m/s (matches the Filmcraft constant).
pub(crate) const SPEED_OF_SOUND: f32 = 343.0;

/// Early-reflection tap table (ms followed by tap gain), alternating L/R signs.
pub(crate) const ER_TAPS: usize = 8;
pub(crate) const ER_MS: [f32; ER_TAPS] = [7.1, 11.3, 15.7, 19.9, 24.2, 31.7, 38.3, 47.9];
pub(crate) const ER_GAIN: [f32; ER_TAPS] = [0.8, -0.7, 0.62, -0.55, 0.47, -0.4, 0.33, -0.27];
