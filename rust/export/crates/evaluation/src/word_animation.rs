//! word_animation.rs — Rust port of the headless caption word-animation
//! evaluator (Phase 2 TS `caption-word-evaluator.ts`).
//!
//! This module is the Rust evaluator's independent, dependency-free port of
//! the frame-based per-word animation math shared by PREVIEW and EXPORT in
//! TypeScript. It is the single Rust implementation of the animation
//! contract; renderers never duplicate this math.
//!
//! The contract is the Canonical Specification
//! (`specs/canonical-text-schema/`); parity with the TS evaluator is asserted
//! by the Phase 5 parity gate (key-set identity) and by the unit tests here
//! which pin the exact frame math.

use crate::types::AnimationKind;

/// Fully resolved per-word animation at a frame. Mirrors the TS
/// `ResolvedWordAnimation` exactly (field-for-field).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedWordAnimation {
    pub opacity: f64,
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
    pub blur: f64,
    pub is_active: bool,
    pub is_appeared: bool,
    pub anim_start_frame: f64,
    pub anim_end_frame: f64,
    pub progress: f64,
}

/// A computed animation state merged over the settled defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationState {
    pub opacity: f64,
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
    pub blur: f64,
}

impl Default for AnimationState {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            scale: 1.0,
            translate_x: 0.0,
            translate_y: 0.0,
            blur: 0.0,
        }
    }
}

// ─── Pure interpolation (Remotion-equivalent, dependency-free) ─────────────

/// Exact port of the TS `clampInterpolate`. Clamps `input` into the input
/// range (before easing), then maps to the output range.
pub fn clamp_interpolate(
    input: f64,
    input_range: (f64, f64),
    output_range: (f64, f64),
    easing: Option<fn(f64) -> f64>,
) -> f64 {
    let (i0, i1) = input_range;
    let (o0, o1) = output_range;
    let span = i1 - i0;
    let mut t = if span == 0.0 {
        0.0
    } else {
        (input - i0) / span
    };
    if input <= i0 {
        t = 0.0;
    } else if input >= i1 {
        t = 1.0;
    }
    if let Some(e) = easing {
        t = e(t);
    }
    o0 + (o1 - o0) * t
}

// ─── Helpers (ported verbatim from caption-word-animations.ts) ─────────────

/// Interpolation helpers carrying the current/animation frame window.
/// `safe` mirrors the TS `Number.isFinite(start) && Number.isFinite(end) &&
/// end > start` guard.
pub struct InterpolationHelpers {
    pub current_frame: f64,
    pub start_at_frame: f64,
    pub end_at_frame: f64,
    pub safe: bool,
}

impl InterpolationHelpers {
    pub fn new(current_frame: f64, start_at_frame: f64, end_at_frame: f64) -> Self {
        Self {
            current_frame,
            start_at_frame,
            end_at_frame,
            safe: start_at_frame.is_finite()
                && end_at_frame.is_finite()
                && end_at_frame > start_at_frame,
        }
    }

    pub fn interpolate_scale(&self, from: f64, to: f64) -> f64 {
        if !self.safe {
            return to;
        }
        clamp_interpolate(
            self.current_frame,
            (self.start_at_frame, self.end_at_frame),
            (from, to),
            None,
        )
    }

    pub fn interpolate_opacity(&self, from: f64, to: f64) -> f64 {
        self.interpolate_scale(from, to)
    }

    pub fn interpolate_pulse(&self) -> f64 {
        if !self.safe {
            return 1.0;
        }
        let mid_frame = (self.start_at_frame + self.end_at_frame) / 2.0;
        if self.current_frame <= mid_frame {
            clamp_interpolate(
                self.current_frame,
                (self.start_at_frame, mid_frame),
                (1.0, 1.2),
                None,
            )
        } else {
            clamp_interpolate(
                self.current_frame,
                (mid_frame, self.end_at_frame),
                (1.2, 1.0),
                None,
            )
        }
    }

    /// Mid-frame animation: scaleFrom → scaleTo on the first half, back to
    /// scaleFrom on the second. Mirrors TS `handleMidFrameAnimation`.
    pub fn handle_mid_frame_animation(
        &self,
        scale_from: f64,
        scale_to: f64,
        opacity_from: Option<f64>,
        opacity_to: Option<f64>,
    ) -> AnimationState {
        let mut result = AnimationState::default();
        if !self.safe {
            result.scale = scale_to;
            if let (Some(_), Some(op_to)) = (opacity_from, opacity_to) {
                result.opacity = op_to;
            }
            return result;
        }
        let mid_frame = self.start_at_frame + (self.end_at_frame - self.start_at_frame) / 2.0;
        if self.current_frame <= mid_frame {
            result.scale = clamp_interpolate(
                self.current_frame,
                (self.start_at_frame, mid_frame),
                (scale_from, scale_to),
                None,
            );
            if let (Some(op_from), Some(op_to)) = (opacity_from, opacity_to) {
                result.opacity = clamp_interpolate(
                    self.current_frame,
                    (self.start_at_frame, mid_frame),
                    (op_from, op_to),
                    None,
                );
            }
        } else {
            result.scale = clamp_interpolate(
                self.current_frame,
                (mid_frame, self.end_at_frame),
                (scale_to, scale_from),
                None,
            );
        }
        result
    }
}

/// The concrete animation function bundle (port of `createAnimationFunctions`).
pub struct AnimationFunctions<'a> {
    pub helpers: &'a InterpolationHelpers,
}

impl<'a> AnimationFunctions<'a> {
    fn fade_in(&self, from: f64, to: f64) -> AnimationState {
        let mut s = AnimationState::default();
        s.opacity = self.helpers.interpolate_opacity(from, to);
        s
    }

    fn scale_anim(&self, from: f64, to: f64, easing: Option<fn(f64) -> f64>) -> AnimationState {
        let mut s = AnimationState::default();
        s.scale = if !self.helpers.safe {
            to
        } else {
            clamp_interpolate(
                self.helpers.current_frame,
                (self.helpers.start_at_frame, self.helpers.end_at_frame),
                (from, to),
                easing,
            )
        };
        s
    }

    fn translate_x_anim(&self, from: f64, to: f64) -> AnimationState {
        let mut s = AnimationState::default();
        s.translate_x = self.helpers.interpolate_scale(from, to);
        s
    }

    fn translate_y_anim(
        &self,
        from: f64,
        to: f64,
        easing: Option<fn(f64) -> f64>,
    ) -> AnimationState {
        let mut s = AnimationState::default();
        s.translate_y = if !self.helpers.safe {
            to
        } else {
            clamp_interpolate(
                self.helpers.current_frame,
                (self.helpers.start_at_frame, self.helpers.end_at_frame),
                (from, to),
                Some(easing.unwrap_or(|t| t)),
            )
        };
        s
    }

    /// Mid-frame helper. Only reachable through the `midFrameAnim` surface of
    /// the TS `createAnimationFunctions`; the 22 `ANIMATION_FUNCTIONS` keys
    /// never use it (the `captionAnimation*` presets do, and those are not part
    /// of the headless `ANIMATION_FUNCTIONS` table).
    #[allow(dead_code)]
    fn mid_frame_anim(
        &self,
        scale_from: f64,
        scale_to: f64,
        opacity_from: Option<f64>,
        opacity_to: Option<f64>,
    ) -> AnimationState {
        self.helpers
            .handle_mid_frame_animation(scale_from, scale_to, opacity_from, opacity_to)
    }

    fn pulse_anim(&self) -> AnimationState {
        let mut s = AnimationState::default();
        s.scale = self.helpers.interpolate_pulse();
        s
    }
}

// ─── Easing functions (verbatim from ANIMATION_FUNCTIONS) ──────────────────

fn ease_out_back(t: f64) -> f64 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn ease_out_bounce(t: f64) -> f64 {
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        let c4 = (2.0 * std::f64::consts::PI) / 3.0;
        (2.0f64).powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
    }
}

/// Port of the 22-key `ANIMATION_FUNCTIONS` table. Each key applies its
/// function(s) over the settled defaults (fields not touched stay settled).
pub fn apply_animation_functions(key: &str, fns: &AnimationFunctions) -> AnimationState {
    let mut state = AnimationState::default();
    match key {
        "none" => {}
        "fade-in-full" => state.opacity = fns.fade_in(0.0, 1.0).opacity,
        "fade-in-partial-05" => state.opacity = fns.fade_in(0.5, 1.0).opacity,
        "fade-in-partial-07" => state.opacity = fns.fade_in(0.7, 1.0).opacity,
        "scale-up-0" => state.scale = fns.scale_anim(0.0, 1.0, None).scale,
        "scale-up-08" => state.scale = fns.scale_anim(0.8, 1.0, None).scale,
        "scale-down-12" => state.scale = fns.scale_anim(1.2, 1.0, None).scale,
        "scale-down-14" => state.scale = fns.scale_anim(1.4, 1.0, None).scale,
        "translate-x" => state.translate_x = fns.translate_x_anim(30.0, 0.0).translate_x,
        "translate-y" => {
            state.translate_y = fns.translate_y_anim(0.0, 10.0, Some(|t| t * t)).translate_y
        }
        "jump" => {
            state.scale = fns.scale_anim(0.8, 1.0, None).scale;
            state.translate_x = fns.translate_x_anim(30.0, 0.0).translate_x;
        }
        "pulse" => state.scale = fns.pulse_anim().scale,

        // Power Word Detection animation types (frame-based equivalents)
        "fadeIn" => state.opacity = fns.fade_in(0.0, 1.0).opacity,
        "slideUp" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.translate_y = fns.translate_y_anim(30.0, 0.0, None).translate_y;
        }
        "scalePop" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.scale = fns.scale_anim(0.6, 1.0, Some(ease_out_back)).scale;
        }
        "slideUpImpact" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.translate_y = fns
                .translate_y_anim(30.0, 0.0, Some(ease_out_back))
                .translate_y;
            state.scale = fns.scale_anim(0.85, 1.0, Some(ease_out_back)).scale;
        }
        "bounce" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.translate_y = fns
                .translate_y_anim(-40.0, 0.0, Some(ease_out_bounce))
                .translate_y;
        }
        "pulseGlow" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.scale = fns.pulse_anim().scale;
        }
        "wordReveal" => {
            state.opacity = fns.helpers.interpolate_opacity(0.0, 1.0);
            state.blur = fns.helpers.interpolate_opacity(8.0, 0.0);
        }
        // Soft-focus entrance (Kalakar KP-001 recreation): fade + defocus
        // blur + slight scale settle. Mid-state calibrated to the source
        // observation (opacity .368 / blur 5.78px / scale .916).
        "softFocus" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.scale = fns.scale_anim(0.87, 1.0, None).scale;
            state.blur = fns.helpers.interpolate_opacity(9.0, 0.0);
        }
        "karaoke" => {
            state.opacity = fns.fade_in(0.3, 1.0).opacity;
            state.scale = fns.scale_anim(0.9, 1.0, None).scale;
        }
        "typeIn" => state.opacity = fns.fade_in(0.0, 1.0).opacity,
        "staggeredLineReveal" => {
            state.opacity = fns.fade_in(0.0, 1.0).opacity;
            state.translate_x = fns.translate_x_anim(-20.0, 0.0).translate_x;
        }
        _ => {}
    }
    state
}

/// The set of animation keys with a concrete function (mirror of the TS
/// `ANIMATION_FUNCTIONS` key-set). Anything else is treated as unknown and
/// evaluates to the settled state (like the TS fallback).
pub fn is_known_animation(key: &str) -> bool {
    matches!(
        key,
        "none"
            | "fade-in-full"
            | "fade-in-partial-05"
            | "fade-in-partial-07"
            | "scale-up-0"
            | "scale-up-08"
            | "scale-down-12"
            | "scale-down-14"
            | "translate-x"
            | "translate-y"
            | "jump"
            | "pulse"
            | "fadeIn"
            | "slideUp"
            | "scalePop"
            | "slideUpImpact"
            | "bounce"
            | "pulseGlow"
            | "wordReveal"
            | "softFocus"
            | "karaoke"
            | "typeIn"
            | "staggeredLineReveal"
    )
}

// ─── Per-word animation evaluation (the renderer's exact math, headless) ───

/// Port of the TS `evaluateWordAnimationAtFrame`.
///
/// `frame` = round(timeMs / 1000 * fps). `animation_duration_sec` is the
/// resolved `details.animationDuration` in seconds (default 200 ms).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_word_animation_at_frame(
    start_ms: f64,
    end_ms: f64,
    index: u32,
    frame: f64,
    fps: f64,
    animation_key: &str,
    per_word_stagger_ms: f64,
    animation_duration_sec: f64,
) -> ResolvedWordAnimation {
    let start_sec = start_ms / 1000.0;
    let end_sec = end_ms / 1000.0;
    let start_frame = (start_sec * fps).round();
    let end_frame = (end_sec * fps).round();

    let is_active = frame >= start_frame && frame <= end_frame;
    let is_appeared = frame > start_frame;

    // Stagger delay.
    let stagger_frames = ((per_word_stagger_ms * index as f64) / 1000.0 * fps).round();
    let anim_start_frame = start_frame + stagger_frames;
    let anim_end_frame = anim_start_frame + (animation_duration_sec * fps).round();
    let progress = if anim_end_frame > anim_start_frame {
        ((frame - anim_start_frame) / (anim_end_frame - anim_start_frame)).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let settled = ResolvedWordAnimation {
        opacity: 1.0,
        scale: 1.0,
        translate_x: 0.0,
        translate_y: 0.0,
        blur: 0.0,
        is_active,
        is_appeared,
        anim_start_frame,
        anim_end_frame,
        progress: 1.0,
    };

    // Fast path: settled word.
    if frame >= anim_end_frame {
        return settled;
    }

    // Unknown animation key → settled state (TS returns defaults + progress).
    if !is_known_animation(animation_key) {
        return ResolvedWordAnimation {
            progress,
            ..settled
        };
    }

    let helpers = InterpolationHelpers::new(frame, anim_start_frame, anim_end_frame);
    let fns = AnimationFunctions { helpers: &helpers };
    let state = apply_animation_functions(animation_key, &fns);

    ResolvedWordAnimation {
        opacity: state.opacity,
        scale: state.scale,
        translate_x: state.translate_x,
        translate_y: state.translate_y,
        blur: state.blur,
        is_active,
        is_appeared,
        anim_start_frame,
        anim_end_frame,
        progress,
    }
}

// ─── Canonical animation kind (port of `animationKindFor`) ─────────────────

pub fn animation_kind_for(key: &str) -> &'static str {
    let k = key.to_lowercase();
    if k == "none" || k.is_empty() || k == "plain" {
        return "none";
    }
    if k.contains("slideupimpact") {
        return "slide-up-impact";
    }
    if k.contains("staggeredlinereveal") {
        return "staggered-line-reveal";
    }
    if k.contains("wordreveal") {
        return "word-reveal";
    }
    if k.contains("pulseglow") || k == "pulse" {
        return "pulse-glow";
    }
    if k.contains("karaoke") {
        return "karaoke";
    }
    if k.contains("typein") || k.contains("typewriter") {
        return "type-in";
    }
    if k.contains("slideup") {
        return "slide-up";
    }
    if k.contains("slidedown") {
        return "slide-down";
    }
    if k.contains("slideleft") {
        return "slide-left";
    }
    if k.contains("slideright") {
        return "slide-right";
    }
    if k.contains("scalepop") || k.contains("scale") || k.contains("jump") {
        return "scale-pop";
    }
    if k.contains("bounce") {
        return "bounce";
    }
    if k.contains("fade") || k.contains("captionanimation") {
        return "fade-in";
    }
    "fade-in"
}

/// Map a canonical animation kind string back to the `AnimationKind` enum
/// (used for the `WordLayout.animation` diagnostic metadata).
pub fn animation_kind_from_key(key: &str) -> AnimationKind {
    match animation_kind_for(key) {
        "none" => AnimationKind::None,
        "fade-in" => AnimationKind::FadeIn,
        "slide-up" => AnimationKind::SlideUp,
        "scale-pop" => AnimationKind::ScalePop,
        "bounce" => AnimationKind::Bounce,
        "pulse-glow" => AnimationKind::PulseGlow,
        "word-reveal" => AnimationKind::WordReveal,
        "karaoke" => AnimationKind::Karaoke,
        "type-in" => AnimationKind::TypeIn,
        "slide-up-impact" => AnimationKind::SlideUpImpact,
        "staggered-line-reveal" => AnimationKind::StaggeredLineReveal,
        "slide-down" => AnimationKind::SlideDown,
        "slide-left" => AnimationKind::SlideLeft,
        "slide-right" => AnimationKind::SlideRight,
        "pop-up" => AnimationKind::PopUp,
        "pop-down" => AnimationKind::PopDown,
        "zoom-in" => AnimationKind::ZoomIn,
        "zoom-out" => AnimationKind::ZoomOut,
        "typewriter" => AnimationKind::Typewriter,
        "rotation" => AnimationKind::Rotation,
        "flip" => AnimationKind::Flip,
        "spin" => AnimationKind::Spin,
        _ => AnimationKind::None,
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn clamp_interpolate_matches_ts_semantics() {
        // Below range → first output.
        assert_eq!(
            clamp_interpolate(0.0, (10.0, 20.0), (0.0, 100.0), None),
            0.0
        );
        // Above range → last output.
        assert_eq!(
            clamp_interpolate(999.0, (10.0, 20.0), (0.0, 100.0), None),
            100.0
        );
        // Mid → linear.
        assert_eq!(
            clamp_interpolate(15.0, (10.0, 20.0), (0.0, 100.0), None),
            50.0
        );
        // Zero span → t = 0 → first output.
        assert_eq!(clamp_interpolate(5.0, (10.0, 10.0), (1.0, 2.0), None), 1.0);
        // Zero span with input == i0: the first branch (`<=`) fires, so the
        // `else if (>=)` is never evaluated (JS `else if` semantics) → t = 0.
        assert_eq!(clamp_interpolate(10.0, (10.0, 10.0), (1.0, 2.0), None), 1.0);
    }

    #[test]
    fn settled_fast_path_returns_frozen_state() {
        // Word window [0, 2000ms] = frames [0, 60]; animation ends frame 6;
        // frame 30 is past the entry animation but inside the word window.
        let r = evaluate_word_animation_at_frame(0.0, 2000.0, 0, 30.0, 30.0, "fadeIn", 0.0, 0.2);
        assert!(near(r.opacity, 1.0));
        assert!(near(r.scale, 1.0));
        assert!(near(r.blur, 0.0));
        assert_eq!(r.progress, 1.0);
        assert!(r.is_active);
        assert!(r.is_appeared);
    }

    #[test]
    fn fade_in_partial_progress_between_bounds() {
        // start 1000ms @30fps = frame 30; duration 200ms = 6 frames.
        let r = evaluate_word_animation_at_frame(1000.0, 2000.0, 0, 33.0, 30.0, "fadeIn", 0.0, 0.2);
        assert!(r.opacity > 0.0 && r.opacity < 1.0);
        assert!(near(r.progress, 0.5));
        assert!(r.is_active);
    }

    #[test]
    fn word_reveal_blurs_then_clears() {
        let mid =
            evaluate_word_animation_at_frame(0.0, 2000.0, 0, 3.0, 30.0, "wordReveal", 0.0, 0.2);
        assert!(mid.blur > 0.0);
        assert!(mid.opacity < 1.0);
        let settled =
            evaluate_word_animation_at_frame(0.0, 2000.0, 0, 10.0, 30.0, "wordReveal", 0.0, 0.2);
        assert_eq!(settled.blur, 0.0);
        assert_eq!(settled.opacity, 1.0);
    }

    #[test]
    fn scale_pop_back_ease_overshoots_mid() {
        // At frame 5 of a 6-frame entry, the back ease has overshot past 1.
        let r = evaluate_word_animation_at_frame(0.0, 2000.0, 0, 5.0, 30.0, "scalePop", 0.0, 0.2);
        assert!(
            r.scale > 1.0,
            "back ease overshoots past 1 near the end: {}",
            r.scale
        );
        assert!(r.opacity < 1.0);
    }

    #[test]
    fn stagger_delays_later_words() {
        let first =
            evaluate_word_animation_at_frame(0.0, 2000.0, 0, 2.0, 30.0, "fadeIn", 50.0, 0.2);
        let second =
            evaluate_word_animation_at_frame(0.0, 2000.0, 1, 2.0, 30.0, "fadeIn", 50.0, 0.2);
        assert!(
            second.anim_start_frame > first.anim_start_frame,
            "word 1 starts {} frames later",
            second.anim_start_frame - first.anim_start_frame
        );
        assert!(second.opacity < first.opacity);
    }

    #[test]
    fn unknown_animation_key_is_settled_with_progress() {
        let r = evaluate_word_animation_at_frame(
            1000.0,
            2000.0,
            0,
            33.0,
            30.0,
            "some-unknown-preset",
            0.0,
            0.2,
        );
        assert_eq!(r.opacity, 1.0);
        assert_eq!(r.scale, 1.0);
        assert!(near(r.progress, 0.5));
    }

    #[test]
    fn is_active_appeared_use_per_word_window() {
        // Word window [1s, 2s]. At frame 50 (1.667s) active+appeared.
        let r = evaluate_word_animation_at_frame(1000.0, 2000.0, 0, 50.0, 30.0, "none", 0.0, 0.2);
        assert!(r.is_active);
        assert!(r.is_appeared);
        // Before window.
        let before =
            evaluate_word_animation_at_frame(1000.0, 2000.0, 0, 20.0, 30.0, "none", 0.0, 0.2);
        assert!(!before.is_active);
        assert!(!before.is_appeared);
        // Exactly on start frame → appeared requires frame > startFrame.
        let on_start =
            evaluate_word_animation_at_frame(1000.0, 2000.0, 0, 30.0, 30.0, "none", 0.0, 0.2);
        assert!(on_start.is_active);
        assert!(!on_start.is_appeared);
    }

    #[test]
    fn animation_kind_for_mappings() {
        assert_eq!(animation_kind_for("none"), "none");
        assert_eq!(animation_kind_for(""), "none");
        assert_eq!(animation_kind_for("captionAnimation5"), "fade-in");
        assert_eq!(animation_kind_for("captionAnimation23"), "fade-in");
        assert_eq!(animation_kind_for("scale-up-0"), "scale-pop");
        assert_eq!(animation_kind_for("jump"), "scale-pop");
        assert_eq!(animation_kind_for("wordReveal"), "word-reveal");
        assert_eq!(animation_kind_for("karaoke"), "karaoke");
        assert_eq!(animation_kind_for("pulseGlow"), "pulse-glow");
        assert_eq!(animation_kind_for("slideUp"), "slide-up");
        assert_eq!(animation_kind_for("slideUpImpact"), "slide-up-impact");
        assert_eq!(
            animation_kind_for("staggeredLineReveal"),
            "staggered-line-reveal"
        );
        assert_eq!(animation_kind_for("typeIn"), "type-in");
        assert_eq!(animation_kind_for("bounce"), "bounce");
        assert_eq!(animation_kind_for("fade-in-partial-07"), "fade-in");
    }

    #[test]
    fn known_key_set_matches_ts_function_table() {
        let expected = 23;
        let keys = [
            "none",
            "fade-in-full",
            "fade-in-partial-05",
            "fade-in-partial-07",
            "scale-up-0",
            "scale-up-08",
            "scale-down-12",
            "scale-down-14",
            "translate-x",
            "translate-y",
            "jump",
            "pulse",
            "fadeIn",
            "slideUp",
            "scalePop",
            "slideUpImpact",
            "bounce",
            "pulseGlow",
            "wordReveal",
            "softFocus",
            "karaoke",
            "typeIn",
            "staggeredLineReveal",
        ];
        assert_eq!(keys.len(), expected);
        for k in keys {
            assert!(is_known_animation(k), "{k} must be a known animation key");
        }
    }

    #[test]
    fn soft_focus_defocuses_midway_and_settles() {
        // Mid-entrance (frame 6 of the 12-frame window): partially faded,
        // still blurred, still scaling toward 1.
        let mid = evaluate_word_animation_at_frame(
            0.0, 2000.0, 0, 6.0, 30.0, "softFocus", 0.0, 0.4,
        );
        assert!(
            mid.opacity > 0.0 && mid.opacity < 1.0,
            "mid opacity {}",
            mid.opacity
        );
        assert!(mid.blur > 0.0, "mid blur {}", mid.blur);
        assert!(
            mid.scale > 0.87 && mid.scale < 1.0,
            "mid scale {}",
            mid.scale
        );
        // Start: fully defocused.
        let start = evaluate_word_animation_at_frame(
            0.0, 2000.0, 0, 0.0, 30.0, "softFocus", 0.0, 0.4,
        );
        assert!(start.blur >= 8.0, "start blur {}", start.blur);
        // Settled once the entrance window has passed.
        let done = evaluate_word_animation_at_frame(
            0.0, 2000.0, 0, 30.0, 30.0, "softFocus", 0.0, 0.4,
        );
        assert_eq!(done.opacity, 1.0);
        assert_eq!(done.blur, 0.0);
        assert_eq!(done.scale, 1.0);
    }
}
