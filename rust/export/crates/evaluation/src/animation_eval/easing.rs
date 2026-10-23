//! Browser easing functions.

/// Snappy ease-out — starts fast, stops sharp. Reels/Shorts feel.
pub fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Overshoot spring — pops past 1.0 then settles. Impactful.
pub fn spring(t: f64) -> f64 {
    let c4 = (2.0 * std::f64::consts::PI) / 3.0;
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        (2.0f64).powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
    }
}

/// Impact ease — starts fast, overshoots, snaps back. Braking feel.
/// `intensity` 0 = no bounce (smooth stop), 1 = hard snap with recoil.
pub fn impact(t: f64, intensity: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let base = 1.0 - (1.0 - t).powi(3);
    // Bounce amplitude scales with intensity: 0→0, 0.5→0.08, 1→0.18
    let amp = intensity * intensity * 0.18;
    let bounce = (t * std::f64::consts::PI * 2.5).sin() * amp * (1.0 - t);
    base + bounce
}

/// Flow ease — slow start, fast burst, sudden snap-stop with impact.
/// `intensity` 0 = no snap (gradual stop), 1 = hard sudden stop.
pub fn flow(t: f64, intensity: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let u = 1.0 - t;
    let base = 3.0 * u * u * t * 0.1 + 3.0 * u * t * t * 0.7 + t * t * t;
    // Bounce near end scales with intensity
    let amp = intensity * 0.08;
    let bounce = if t > 0.7 {
        ((t - 0.7) * std::f64::consts::PI / 0.3).sin() * amp * (1.0 - t)
    } else {
        0.0
    };
    (base + bounce).min(1.0)
}

/// Variable motion ease — speed varies more or less.
/// `variability` 0 = near-linear (uniform speed), 1 = extreme slow→fast→slow.
pub fn variable_motion(t: f64, variability: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    // Power exponent: variability 0 → exponent 1 (linear), variability 1 →
    // exponent 0.25 (extreme S-curve).
    let power = 1.0 - variability * 0.75; // 1.0 → 0.25
    let s = t.powf(power) * (1.0 - (1.0 - t).powf(power));
    // Normalize: at t=0.5, s should be ~0.5
    let mid = 0.5f64.powf(power) * (1.0 - 0.5f64.powf(power));
    s / (mid * 2.0)
}

/// Snappy ease-in-out for loops.
pub fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

