//! Damped harmonic oscillator used for cursor and camera smoothing.
//!
//! Mirror of `recordly/spring.ts` — the closed-form solution of
//! `m·x'' + c·x' + k·x = 0` across the three damping regimes. The camera track
//! advances this state once per 1/60 s of SOURCE time, which is what makes the
//! result independent of render cadence.

use super::types::SpringTuning;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringState {
    pub value: f64,
    pub velocity: f64,
    pub initialized: bool,
}

impl SpringState {
    pub fn new(initial_value: f64) -> Self {
        Self {
            value: initial_value,
            velocity: 0.0,
            initialized: false,
        }
    }
    pub fn reset(&mut self, initial_value: f64) {
        self.value = initial_value;
        self.velocity = 0.0;
        self.initialized = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
    pub rest_delta: f64,
    pub rest_speed: f64,
}

/// `clampDeltaMs`: non-finite or ≤ 0 collapses to 1/60 s, else clamped to 1..80.
pub fn clamp_delta_ms(delta_ms: f64) -> f64 {
    if !delta_ms.is_finite() || delta_ms <= 0.0 {
        return 1000.0 / 60.0;
    }
    delta_ms.clamp(1.0, 80.0)
}

fn clamp_multiplier(value: f64) -> f64 {
    if !value.is_finite() {
        return 1.0;
    }
    value.clamp(0.25, 3.0)
}

fn tune(config: SpringConfig, tuning: &SpringTuning) -> SpringConfig {
    SpringConfig {
        stiffness: config.stiffness * clamp_multiplier(tuning.stiffness_multiplier),
        damping: config.damping * clamp_multiplier(tuning.damping_multiplier),
        mass: config.mass * clamp_multiplier(tuning.mass_multiplier),
        rest_delta: config.rest_delta,
        rest_speed: config.rest_speed,
    }
}

fn position_at(
    t: f64,
    target: f64,
    initial_delta: f64,
    initial_velocity: f64,
    damping_ratio: f64,
    angular_freq: f64,
) -> f64 {
    if damping_ratio < 1.0 {
        let damped_freq = angular_freq * (1.0 - damping_ratio * damping_ratio).sqrt();
        let envelope = (-damping_ratio * angular_freq * t).exp();
        target
            - envelope
                * (((initial_velocity + damping_ratio * angular_freq * initial_delta)
                    / damped_freq)
                    * (damped_freq * t).sin()
                    + initial_delta * (damped_freq * t).cos())
    } else if damping_ratio == 1.0 {
        target
            - (-angular_freq * t).exp()
                * (initial_delta + (initial_velocity + angular_freq * initial_delta) * t)
    } else {
        let damped_freq = angular_freq * (damping_ratio * damping_ratio - 1.0).sqrt();
        let envelope = (-damping_ratio * angular_freq * t).exp();
        let freq_t = (damped_freq * t).min(300.0);
        target
            - (envelope
                * ((initial_velocity + damping_ratio * angular_freq * initial_delta)
                    * freq_t.sinh()
                    + damped_freq * initial_delta * freq_t.cosh()))
                / damped_freq
    }
}

pub fn step_spring_value(
    state: &mut SpringState,
    target: f64,
    delta_ms: f64,
    config: &SpringConfig,
) -> f64 {
    let safe_delta_ms = clamp_delta_ms(delta_ms);

    if !state.initialized || !state.value.is_finite() {
        state.value = target;
        state.velocity = 0.0;
        state.initialized = true;
        return state.value;
    }

    let rest_delta = config.rest_delta;
    let rest_speed = config.rest_speed;

    if (target - state.value).abs() <= rest_delta && state.velocity.abs() <= rest_speed {
        state.value = target;
        state.velocity = 0.0;
        return state.value;
    }

    let angular_freq = (config.stiffness / config.mass).sqrt();
    let damping_ratio = config.damping / (2.0 * (config.stiffness * config.mass).sqrt());
    let initial_delta = target - state.value;
    let initial_velocity = -state.velocity;
    let t_sec = safe_delta_ms / 1000.0;

    let current = position_at(
        t_sec,
        target,
        initial_delta,
        initial_velocity,
        damping_ratio,
        angular_freq,
    );

    // A moving target can push a non-oscillating spring past the new target;
    // clamping removes the jelly-like reversal without slowing the approach.
    if damping_ratio >= 1.0 {
        let crossed = (state.value <= target && current > target)
            || (state.value >= target && current < target);
        if crossed {
            state.value = target;
            state.velocity = 0.0;
            return state.value;
        }
    }

    let epsilon = 0.0001;
    let ahead = position_at(
        t_sec + epsilon,
        target,
        initial_delta,
        initial_velocity,
        damping_ratio,
        angular_freq,
    );
    let analytical_velocity = (ahead - current) / epsilon;

    if analytical_velocity.abs() <= rest_speed && (target - current).abs() <= rest_delta {
        state.value = target;
        state.velocity = 0.0;
    } else {
        state.value = current;
        state.velocity = analytical_velocity;
    }

    state.value
}

pub fn get_cursor_spring_config(smoothing_factor: f64, tuning: &SpringTuning) -> SpringConfig {
    let clamped = smoothing_factor.clamp(0.0, 2.0);

    if clamped <= 0.0 {
        return tune(
            SpringConfig {
                stiffness: 1000.0,
                damping: 100.0,
                mass: 1.0,
                rest_delta: 0.0001,
                rest_speed: 0.001,
            },
            tuning,
        );
    }

    if clamped <= 0.5 {
        let normalized = clamped / 0.5;
        return tune(
            SpringConfig {
                stiffness: (760.0 - normalized * 420.0) * 1.12,
                damping: 34.0 + normalized * 24.0,
                mass: 0.85 + normalized * 0.55,
                rest_delta: 0.0002,
                rest_speed: 0.01,
            },
            tuning,
        );
    }

    let normalized = (clamped - 0.5) / 1.5;
    tune(
        SpringConfig {
            stiffness: (340.0 - normalized * 180.0) * 1.12,
            damping: 58.0 + normalized * 22.0,
            mass: 1.35 + normalized * 0.45,
            rest_delta: 0.0002,
            rest_speed: 0.01,
        },
        tuning,
    )
}

pub fn get_zoom_spring_config(smoothness_factor: f64, tuning: &SpringTuning) -> SpringConfig {
    let clamped = smoothness_factor.clamp(0.0, 1.0);
    if clamped <= 0.0 {
        return tune(
            SpringConfig {
                stiffness: 1000.0,
                damping: 100.0,
                mass: 1.0,
                rest_delta: 0.0001,
                rest_speed: 0.001,
            },
            tuning,
        );
    }
    let scaled = clamped * 2.0;
    tune(
        SpringConfig {
            stiffness: 100.0 / scaled,
            damping: 21.0,
            mass: scaled,
            rest_delta: 0.0005,
            rest_speed: 0.015,
        },
        tuning,
    )
}
