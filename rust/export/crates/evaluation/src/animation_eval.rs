//! Browser-faithful animation evaluation.
//!
//! The evaluator is the ONLY stage allowed to interpret animation semantics.
//! This module ports the editor's frame-based animation system line-for-line:
//!   - `player/animated/css-keyframes.ts` (`computeFrameBasedStyle`, the
//!     easing functions, `resolveGalleryAnimation`)
//!   - `player/animated/AnimationOverlay.tsx` (`getAnimationOverlayStyle`
//!     phase selection and in/loop/out progress)
//!   - `player/items/text.tsx` (per-word index-based stagger gated on
//!     `animatedWordIndices`)
//!
//! Renderers and executors receive only the canonical per-word values
//! (opacity, offsets, scale, rotation) produced here. They never learn what
//! "SlideRight", "PopUp", "Flip", etc. mean.

use ner_snapshot::Clip;

use crate::types::AnimationKind;

/// Canonical evaluated per-word animation values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameStyle {
    /// Extra opacity multiplier (0..1). `1.0` = fully visible.
    pub opacity: f64,
    /// Horizontal offset in canvas px.
    pub offset_x: f64,
    /// Vertical offset in canvas px.
    pub offset_y: f64,
    /// Uniform scale factor.
    pub scale: f64,
    /// Clockwise rotation in degrees (2D, around the word center).
    pub rotation_deg: f64,
}

impl FrameStyle {
    /// The resting/static state (matches a browser element with no animation).
    pub const STATIC: FrameStyle = FrameStyle {
        opacity: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
    };
}

// ─── Browser easing (ported verbatim from css-keyframes.ts) ─────────────────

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

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Resolve a gallery/animation preset name to a canonical frame-based name.
/// Port of `resolveGalleryAnimation` in css-keyframes.ts.
pub fn resolve_gallery_animation(name: &str) -> Option<&'static str> {
    let known = match name {
        "fadeIn" => "fadeIn",
        "slideUp" => "slideUp",
        "slideDown" => "slideDown",
        "slideLeft" => "slideLeft",
        "slideRight" => "slideRight",
        "popUp" => "popUp",
        "popDown" => "popDown",
        "zoomIn" => "zoomIn",
        "zoomOut" => "zoomOut",
        "typewriter" => "typewriter",
        "rotation" => "rotation",
        "flipEntry" => "flipEntry",
        "spin" => "spin",
        "flip" => "flip",
        "fadeOut" => "fadeIn",
        "scaleIn" => "zoomIn",
        "scaleOut" => "zoomOut",
        "slideInRight" => "slideRight",
        "slideOutRight" => "slideRight",
        "slideInLeft" => "slideLeft",
        "slideOutLeft" => "slideLeft",
        "slideInTop" => "slideUp",
        "slideOutTop" => "slideUp",
        "slideInBottom" => "slideDown",
        "slideOutBottom" => "slideDown",
        "typeWriterIn" => "typewriter",
        "typeWriterOut" => "typewriter",
        "popIn" => "popUp",
        "popOut" => "popDown",
        "rotateIn" => "rotation",
        "rotateOut" => "rotation",
        "flipIn" => "flipEntry",
        "flipOut" => "flipEntry",
        _ => return None,
    };
    Some(known)
}

/// Compute the canonical frame style for an animation name + progress.
/// Port of `computeFrameBasedStyle` in css-keyframes.ts. The browser returns a
/// React style object; this returns the equivalent canonical numeric values.
///
/// `typewriter` uses a clip-path reveal that the canonical `WordLayout` cannot
/// express; the evaluated opacity (1) and transforms (none) match the browser
/// exactly. `flipEntry`/`flip` use `rotateY` (3D); the canonical rotation
/// channel carries the exact angle value the browser produces.
pub fn compute_frame_based_style(
    anim_name: &str,
    progress: f64,
    is_reverse: bool,
    impact_level: f64,
    motion_variable: f64,
) -> FrameStyle {
    let p = progress.clamp(0.0, 1.0);
    let t = if is_reverse { 1.0 - p } else { p };

    // Apply variable motion to the base progress
    let vt = variable_motion(t, motion_variable);

    match anim_name {
        // ── Fade — smooth reveal ──────────────────────────────────────
        "fadeIn" | "fadeOut" => FrameStyle {
            opacity: impact(vt, impact_level),
            ..FrameStyle::STATIC
        },

        // ── Slide — flowing motion with dynamic speed ──────────────────
        "slideUp" => FrameStyle {
            opacity: flow(vt, impact_level),
            offset_y: lerp(60.0, 0.0, flow(vt, impact_level)),
            ..FrameStyle::STATIC
        },
        "slideDown" => FrameStyle {
            opacity: flow(vt, impact_level),
            offset_y: lerp(-60.0, 0.0, flow(vt, impact_level)),
            ..FrameStyle::STATIC
        },
        "slideLeft" => FrameStyle {
            opacity: flow(vt, impact_level),
            offset_x: lerp(60.0, 0.0, flow(vt, impact_level)),
            ..FrameStyle::STATIC
        },
        "slideRight" => FrameStyle {
            opacity: flow(vt, impact_level),
            offset_x: lerp(-60.0, 0.0, flow(vt, impact_level)),
            ..FrameStyle::STATIC
        },

        // ── Pop — punchy scale bounce, Reels-style ───────────────────
        "popUp" | "popDown" => FrameStyle {
            opacity: (vt * 5.0).min(1.0),
            scale: lerp(0.8, 1.0, spring(vt)),
            ..FrameStyle::STATIC
        },

        // ── Zoom — camera focus feel, clean snap ─────────────────────
        "zoomIn" | "zoomOut" => FrameStyle {
            opacity: impact(vt, impact_level),
            scale: lerp(0.85, 1.0, spring(vt)),
            ..FrameStyle::STATIC
        },

        // ── Typewriter — smooth clip reveal ──────────────────────────
        "typewriter" => FrameStyle::STATIC,

        // ── Rotation — subtle head tilt, playful not mechanical ──────
        "rotation" => FrameStyle {
            opacity: impact(vt, impact_level),
            rotation_deg: lerp(-12.0, 0.0, spring(vt)),
            scale: lerp(0.95, 1.0, spring(vt)),
            ..FrameStyle::STATIC
        },

        // ── Flip — 35deg, clean perspective ───────────────────────────
        "flipEntry" => FrameStyle {
            opacity: impact(vt, impact_level),
            rotation_deg: lerp(-35.0, 0.0, spring(vt)),
            ..FrameStyle::STATIC
        },

        // ── Loops — smooth continuous ─────────────────────────────────
        "spin" => FrameStyle {
            rotation_deg: t * 360.0,
            ..FrameStyle::STATIC
        },
        "flip" => FrameStyle {
            rotation_deg: t * 360.0,
            ..FrameStyle::STATIC
        },
        "pulseAnimationLoop" => FrameStyle {
            scale: 1.0 + 0.05 * (t * std::f64::consts::PI * 2.0).sin(),
            ..FrameStyle::STATIC
        },
        "waveAnimationLoop" => FrameStyle {
            offset_y: 3.0 * (t * std::f64::consts::PI * 2.0).sin(),
            ..FrameStyle::STATIC
        },
        "heartbeatAnimationLoop" => {
            let beat = if t < 0.3 {
                (t / 0.3 * std::f64::consts::PI).sin()
            } else if t < 0.5 {
                0.0
            } else {
                ((t - 0.5) / 0.3 * std::f64::consts::PI).sin() * 0.6
            };
            FrameStyle {
                scale: 1.0 + beat * 0.08,
                ..FrameStyle::STATIC
            }
        }
        "shakeHorizontalIn" | "shakeHorizontalOut" => {
            let shake_x = (t * std::f64::consts::PI * 4.0).sin() * 3.0 * (1.0 - t);
            FrameStyle {
                offset_x: shake_x,
                ..FrameStyle::STATIC
            }
        }
        "shakeVerticalIn" | "shakeVerticalOut" => {
            let shake_y = (t * std::f64::consts::PI * 4.0).sin() * 3.0 * (1.0 - t);
            FrameStyle {
                offset_y: shake_y,
                ..FrameStyle::STATIC
            }
        }

        _ => FrameStyle::STATIC,
    }
}

// ─── Gallery animation config ───────────────────────────────────────────────

/// The unified gallery animation config parsed from `clip.details`.
/// Source of truth keys:
///   gallery: `animations.{in,out,loop}`, `animDurationMs`, `perWordStaggerMs`,
///            `animatedWordIndices`, `impactIntensity`, `motionVariability`
///   template: `animation`, `animationDuration`
/// When both exist, `animations.*` takes precedence.
#[derive(Debug, Clone, Default)]
pub struct AnimationConfig {
    pub gallery: Option<GalleryAnimation>,
    pub template: TemplateAnimation,
}

/// Gallery animation presets (the `animations.*` schema).
#[derive(Debug, Clone, Default)]
pub struct GalleryAnimation {
    pub in_name: Option<String>,
    pub in_direction_reverse: bool,
    pub out_name: Option<String>,
    pub loop_name: Option<String>,
    pub duration_ms: Option<f64>,
    pub per_word_stagger_ms: Option<f64>,
    pub animated_word_indices: Vec<u64>,
    pub impact_intensity: f64,
    pub motion_variability: f64,
}

/// Template (caption-preset) animation schema.
#[derive(Debug, Clone)]
pub struct TemplateAnimation {
    pub kind: String,
    pub duration_ms: f64,
    pub per_word_stagger_ms: f64,
}

impl Default for TemplateAnimation {
    fn default() -> Self {
        Self {
            kind: "none".to_string(),
            duration_ms: 200.0,
            per_word_stagger_ms: 0.0,
        }
    }
}

impl AnimationConfig {
    /// Parse the unified animation config from a clip's details.
    pub fn from_clip(clip: &Clip) -> AnimationConfig {
        let details = &clip.details;

        let gallery = details
            .get("animations")
            .and_then(|v| v.as_object())
            .map(|obj| {
                let in_anim = obj.get("in").and_then(|v| v.as_object());
                let out_anim = obj.get("out").and_then(|v| v.as_object());
                let loop_anim = obj.get("loop").and_then(|v| v.as_object());
                GalleryAnimation {
                    in_name: in_anim
                        .and_then(|o| o.get("name"))
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    in_direction_reverse: in_anim
                        .and_then(|o| o.get("direction"))
                        .and_then(|v| v.as_str())
                        .map_or(false, |d| d == "reverse"),
                    out_name: out_anim
                        .and_then(|o| o.get("name"))
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    loop_name: loop_anim
                        .and_then(|o| o.get("name"))
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    duration_ms: details.get("animDurationMs").and_then(|v| v.as_f64()),
                    per_word_stagger_ms: details.get("perWordStaggerMs").and_then(|v| v.as_f64()),
                    animated_word_indices: details
                        .get("animatedWordIndices")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|x| x.as_u64()).collect())
                        .unwrap_or_default(),
                    impact_intensity: details
                        .get("impactIntensity")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.5),
                    motion_variability: details
                        .get("motionVariability")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.5),
                }
            });

        let template = TemplateAnimation {
            kind: details
                .get("animation")
                .and_then(|v| v.as_str())
                .unwrap_or("none")
                .to_string(),
            duration_ms: details
                .get("animationDuration")
                .and_then(|v| v.as_f64())
                .unwrap_or(200.0),
            per_word_stagger_ms: details
                .get("perWordStaggerMs")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
        };

        AnimationConfig { gallery, template }
    }
}

/// Whether the gallery animation targets individual words (non-empty
/// `animatedWordIndices`). When false, the whole text block animates.
pub fn gallery_per_word_targeted(g: &GalleryAnimation) -> bool {
    !g.animated_word_indices.is_empty()
}

/// Whether `word_index` is listed in `animatedWordIndices`.
pub fn gallery_word_listed(g: &GalleryAnimation, word_index: u32) -> bool {
    g.animated_word_indices.contains(&(word_index as u64))
}

/// Pick the active phase (in/loop/out) and animation name, mirroring
/// `getAnimationOverlayStyle` in AnimationOverlay.tsx.
fn pick_phase(
    g: &GalleryAnimation,
    rel: f64,
    clip_duration_ms: f64,
) -> (&'static str, Option<&str>, bool) {
    if let Some(ref name) = g.in_name {
        if !name.is_empty() && rel <= clip_duration_ms * 0.5 {
            return ("in", Some(name.as_str()), g.in_direction_reverse);
        }
    }
    if let Some(ref name) = g.loop_name {
        if !name.is_empty() {
            return ("loop", Some(name.as_str()), false);
        }
    }
    if let Some(ref name) = g.out_name {
        if !name.is_empty() && rel >= clip_duration_ms * 0.5 {
            return ("out", Some(name.as_str()), true);
        }
    }
    ("none", None, false)
}

/// Resolved (canonical) animation name active for the whole-text path at
/// `rel`, or `None` when no phase/animation is active. Used by the evaluator
/// to record canonical metadata on the `WordLayout`.
pub fn gallery_whole_text_name(
    g: &GalleryAnimation,
    rel: f64,
    clip_duration_ms: f64,
) -> Option<&'static str> {
    let (_, name, _) = pick_phase(g, rel, clip_duration_ms);
    let name = name?;
    resolve_gallery_animation(name)
}

/// Evaluate the whole-text gallery animation at clip-relative time `rel`.
/// Port of `getAnimationOverlayStyle` in AnimationOverlay.tsx.
pub fn evaluate_gallery_whole_text(
    g: &GalleryAnimation,
    rel: f64,
    clip_duration_ms: f64,
) -> FrameStyle {
    let (phase, anim_name, is_reverse) = pick_phase(g, rel, clip_duration_ms);
    let Some(anim_name) = anim_name else {
        return FrameStyle::STATIC;
    };
    let Some(resolved) = resolve_gallery_animation(anim_name) else {
        return FrameStyle::STATIC;
    };

    let effective_duration = g.duration_ms;

    if phase == "loop" {
        // Loops: use a repeating cycle based on effectiveDuration or default 1.2s
        let loop_duration_ms = effective_duration.unwrap_or(1200.0);
        let loop_progress = (rel % loop_duration_ms) / loop_duration_ms;
        return compute_frame_based_style(
            resolved,
            loop_progress,
            false,
            g.impact_intensity,
            g.motion_variability,
        );
    }

    // In / Out: compute progress from playhead position within the animation
    // window. Fast default (280ms) for Reels/Shorts feel.
    let default_dur = effective_duration.unwrap_or(280.0).max(120.0);

    if phase == "in" {
        // Progress: 0 at clip start → 1 when animation completes
        let progress = (rel / default_dur).min(1.0);
        return compute_frame_based_style(
            resolved,
            progress,
            is_reverse,
            g.impact_intensity,
            g.motion_variability,
        );
    }

    // phase === "out": animate from current position to end of clip
    let remaining_ms = clip_duration_ms - rel;
    let out_dur = default_dur.max(remaining_ms);
    // Progress: 0 when out starts → 1 at clip end
    let out_progress = (1.0 - remaining_ms / out_dur).max(0.0);
    compute_frame_based_style(
        resolved,
        out_progress,
        is_reverse,
        g.impact_intensity,
        g.motion_variability,
    )
}

/// Evaluate the per-word gallery animation for a word at clip-relative time
/// `rel`. Port of the `perWordEntryStyles` memo in player/items/text.tsx.
/// Only words listed in `animatedWordIndices` animate; unlisted words are
/// static (see `gallery_word_listed`).
pub fn evaluate_gallery_per_word(
    g: &GalleryAnimation,
    rel: f64,
    clip_duration_ms: f64,
    word_index: u32,
) -> FrameStyle {
    let anim_name = g.in_name.clone().or_else(|| g.out_name.clone());
    let Some(anim_name) = anim_name else {
        return FrameStyle::STATIC;
    };
    let Some(resolved) = resolve_gallery_animation(&anim_name) else {
        return FrameStyle::STATIC;
    };

    let is_out = g.out_name.is_some() && g.in_name.is_none();
    let effective_duration = g.duration_ms.unwrap_or(280.0).max(120.0);
    let stagger = g.per_word_stagger_ms.unwrap_or(40.0).max(0.0);

    let delay = word_index as f64 * stagger;
    let delayed_rel = (rel - delay).max(0.0);
    let progress = if is_out {
        let remaining_ms = clip_duration_ms - rel;
        let out_dur = effective_duration.max(remaining_ms);
        (1.0 - (remaining_ms - delay).max(0.0) / out_dur).max(0.0)
    } else {
        (delayed_rel / effective_duration).min(1.0)
    };
    compute_frame_based_style(
        resolved,
        progress,
        is_out,
        g.impact_intensity,
        g.motion_variability,
    )
}

/// Canonical `AnimationKind` for a resolved frame-based name (gallery
/// semantics). Template kinds are mapped separately by the template path.
pub fn animation_kind_for(resolved: &str) -> AnimationKind {
    match resolved {
        "fadeIn" => AnimationKind::FadeIn,
        "slideUp" => AnimationKind::SlideUp,
        "slideDown" => AnimationKind::SlideDown,
        "slideLeft" => AnimationKind::SlideLeft,
        "slideRight" => AnimationKind::SlideRight,
        "popUp" => AnimationKind::PopUp,
        "popDown" => AnimationKind::PopDown,
        "zoomIn" => AnimationKind::ZoomIn,
        "zoomOut" => AnimationKind::ZoomOut,
        "typewriter" => AnimationKind::Typewriter,
        "rotation" => AnimationKind::Rotation,
        "flipEntry" => AnimationKind::Flip,
        "spin" => AnimationKind::Spin,
        "flip" => AnimationKind::Flip,
        _ => AnimationKind::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use ner_protocol::snapshot::TimeRange;
    use ner_snapshot::{Clip, ClipType};

    fn empty_clip() -> Clip {
        Clip {
            id: String::new(),
            name: String::new(),
            clip_type: ClipType::Text,
            track_id: String::new(),
            display: TimeRange { from: 0.0, to: 0.0 },
            trim: TimeRange { from: 0.0, to: 0.0 },
            transform: ner_protocol::snapshot::Transform::default(),
            details: HashMap::new(),
            effects: Vec::new(),
            keyframe_ids: Vec::new(),
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: Vec::new(),
            colormatte_color: None,
        }
    }

    fn clip_with_details(details: serde_json::Value) -> Clip {
        let map = details
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        empty_clip().with_details(map)
    }

    // ── Easing endpoints ────────────────────────────────────────────────

    #[test]
    fn ease_out_endpoints() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(0.5), 0.75);
    }

    #[test]
    fn spring_overshoots() {
        assert_eq!(spring(0.0), 0.0);
        assert_eq!(spring(1.0), 1.0);
        assert!(spring(0.5) > 1.0, "spring must overshoot past 1.0");
        assert!(spring(0.5) < 1.1, "spring overshoot must stay bounded");
    }

    #[test]
    fn impact_bounds_and_intensity() {
        assert_eq!(impact(0.0, 0.5), 0.0);
        assert_eq!(impact(1.0, 0.5), 1.0);
        assert!((0.0..=1.05).contains(&impact(0.5, 0.5)));
        // intensity 0 → pure cubic ease-out (no bounce).
        let no_bounce = impact(0.5, 0.0);
        assert!((1.0 - 0.5f64.powi(3) - no_bounce).abs() < 1e-9);
    }

    #[test]
    fn flow_bounds() {
        assert_eq!(flow(0.0, 0.5), 0.0);
        assert_eq!(flow(1.0, 0.5), 1.0);
        assert!((0.0..=1.0).contains(&flow(0.5, 0.0)));
    }

    #[test]
    fn variable_motion_linear_at_zero_variability() {
        assert_eq!(variable_motion(0.0, 0.5), 0.0);
        assert_eq!(variable_motion(1.0, 0.5), 1.0);
        assert!((0.5 - variable_motion(0.5, 0.0)).abs() < 1e-9);
    }

    #[test]
    fn ease_in_out_endpoints() {
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert_eq!(ease_in_out(0.5), 0.5);
    }

    // ── Gallery alias resolution ─────────────────────────────────────────

    #[test]
    fn resolve_gallery_animation_aliases() {
        assert_eq!(
            resolve_gallery_animation("slideInRight"),
            Some("slideRight")
        );
        assert_eq!(
            resolve_gallery_animation("slideOutRight"),
            Some("slideRight")
        );
        assert_eq!(resolve_gallery_animation("slideInLeft"), Some("slideLeft"));
        assert_eq!(resolve_gallery_animation("slideInTop"), Some("slideUp"));
        assert_eq!(
            resolve_gallery_animation("slideInBottom"),
            Some("slideDown")
        );
        assert_eq!(resolve_gallery_animation("scaleIn"), Some("zoomIn"));
        assert_eq!(resolve_gallery_animation("scaleOut"), Some("zoomOut"));
        assert_eq!(resolve_gallery_animation("fadeOut"), Some("fadeIn"));
        assert_eq!(resolve_gallery_animation("popIn"), Some("popUp"));
        assert_eq!(resolve_gallery_animation("rotateIn"), Some("rotation"));
        assert_eq!(resolve_gallery_animation("flipIn"), Some("flipEntry"));
        assert_eq!(resolve_gallery_animation("nope"), None);
    }

    // ── Frame style per kind ────────────────────────────────────────────

    #[test]
    fn frame_style_fade_in_ends_visible() {
        let start = compute_frame_based_style("fadeIn", 0.0, false, 0.5, 0.5);
        assert_eq!(start.opacity, 0.0);
        assert_eq!(
            start,
            FrameStyle {
                opacity: 0.0,
                ..FrameStyle::STATIC
            }
        );
        let end = compute_frame_based_style("fadeIn", 1.0, false, 0.5, 0.5);
        assert_eq!(end, FrameStyle::STATIC);
    }

    #[test]
    fn frame_style_reverse_fades_to_visible() {
        // Out phase runs the animation backwards: start fully visible.
        let start = compute_frame_based_style("fadeIn", 0.0, true, 0.5, 0.5);
        assert_eq!(start, FrameStyle::STATIC);
        let end = compute_frame_based_style("fadeIn", 1.0, true, 0.5, 0.5);
        assert_eq!(end.opacity, 0.0);
    }

    #[test]
    fn frame_style_slide_up_travels_60px() {
        let start = compute_frame_based_style("slideUp", 0.0, false, 0.5, 0.5);
        assert!((start.offset_y - 60.0).abs() < 1e-9);
        assert_eq!(start.opacity, 0.0);
        let end = compute_frame_based_style("slideUp", 1.0, false, 0.5, 0.5);
        assert_eq!(end.offset_y, 0.0);
        assert_eq!(end, FrameStyle::STATIC);
    }

    #[test]
    fn frame_style_slide_directions() {
        let down = compute_frame_based_style("slideDown", 0.0, false, 0.5, 0.5);
        assert!((down.offset_y + 60.0).abs() < 1e-9);
        let left = compute_frame_based_style("slideLeft", 0.0, false, 0.5, 0.5);
        assert!((left.offset_x - 60.0).abs() < 1e-9);
        let right = compute_frame_based_style("slideRight", 0.0, false, 0.5, 0.5);
        assert!((right.offset_x + 60.0).abs() < 1e-9);
    }

    #[test]
    fn frame_style_pop_scale_bounce() {
        let start = compute_frame_based_style("popUp", 0.0, false, 0.5, 0.5);
        assert!((start.scale - 0.8).abs() < 1e-9);
        assert_eq!(start.opacity, 0.0);
        let end = compute_frame_based_style("popUp", 1.0, false, 0.5, 0.5);
        assert_eq!(end, FrameStyle::STATIC);
    }

    #[test]
    fn frame_style_zoom_scale_bounce() {
        let start = compute_frame_based_style("zoomIn", 0.0, false, 0.5, 0.5);
        assert!((start.scale - 0.85).abs() < 1e-9);
        let end = compute_frame_based_style("zoomIn", 1.0, false, 0.5, 0.5);
        assert_eq!(end, FrameStyle::STATIC);
    }

    #[test]
    fn frame_style_rotation_tilts_minus_12() {
        let start = compute_frame_based_style("rotation", 0.0, false, 0.5, 0.5);
        assert!((start.rotation_deg + 12.0).abs() < 1e-9);
        assert!((start.scale - 0.95).abs() < 1e-9);
        let end = compute_frame_based_style("rotation", 1.0, false, 0.5, 0.5);
        assert_eq!(end, FrameStyle::STATIC);
    }

    #[test]
    fn frame_style_flip_entry_tilts_minus_35() {
        let start = compute_frame_based_style("flipEntry", 0.0, false, 0.5, 0.5);
        assert!((start.rotation_deg + 35.0).abs() < 1e-9);
        let end = compute_frame_based_style("flipEntry", 1.0, false, 0.5, 0.5);
        assert_eq!(end, FrameStyle::STATIC);
    }

    #[test]
    fn frame_style_spin_full_rotation() {
        assert!(
            (compute_frame_based_style("spin", 0.25, false, 0.5, 0.5).rotation_deg - 90.0).abs()
                < 1e-9
        );
        assert!(
            (compute_frame_based_style("spin", 0.5, false, 0.5, 0.5).rotation_deg - 180.0).abs()
                < 1e-9
        );
        assert!(
            (compute_frame_based_style("spin", 1.0, false, 0.5, 0.5).rotation_deg - 360.0).abs()
                < 1e-9
        );
    }

    #[test]
    fn frame_style_typewriter_is_static() {
        assert_eq!(
            compute_frame_based_style("typewriter", 0.0, false, 0.5, 0.5),
            FrameStyle::STATIC
        );
    }

    #[test]
    fn frame_style_unknown_is_static() {
        assert_eq!(
            compute_frame_based_style("bogus", 0.5, false, 0.5, 0.5),
            FrameStyle::STATIC
        );
    }

    // ── Config parsing ───────────────────────────────────────────────────

    #[test]
    fn parse_gallery_config() {
        let config = AnimationConfig::from_clip(&clip_with_details(serde_json::json!({
            "animations": {
                "in": { "name": "slideInRight", "direction": "reverse" },
                "out": { "name": "fadeOut" },
                "loop": { "name": "spin" }
            },
            "animDurationMs": 400.0,
            "perWordStaggerMs": 50.0,
            "animatedWordIndices": [0, 2],
            "impactIntensity": 0.8,
            "motionVariability": 0.2
        })));
        let g = config.gallery.expect("gallery should parse");
        assert_eq!(g.in_name.as_deref(), Some("slideInRight"));
        assert_eq!(g.in_direction_reverse, true);
        assert_eq!(g.out_name.as_deref(), Some("fadeOut"));
        assert_eq!(g.loop_name.as_deref(), Some("spin"));
        assert_eq!(g.duration_ms, Some(400.0));
        assert_eq!(g.per_word_stagger_ms, Some(50.0));
        assert_eq!(g.animated_word_indices, vec![0, 2]);
        assert!((g.impact_intensity - 0.8).abs() < 1e-9);
        assert!((g.motion_variability - 0.2).abs() < 1e-9);
    }

    #[test]
    fn parse_gallery_defaults() {
        let config = AnimationConfig::from_clip(&clip_with_details(serde_json::json!({
            "animations": { "in": { "name": "fadeIn" } }
        })));
        let g = config.gallery.unwrap();
        assert_eq!(g.duration_ms, None);
        assert_eq!(g.per_word_stagger_ms, None);
        assert!(g.animated_word_indices.is_empty());
        assert!((g.impact_intensity - 0.5).abs() < 1e-9);
        assert!((g.motion_variability - 0.5).abs() < 1e-9);
    }

    #[test]
    fn parse_template_config() {
        let config = AnimationConfig::from_clip(&clip_with_details(serde_json::json!({
            "animation": "slideUp",
            "animationDuration": 400.0,
            "perWordStaggerMs": 50.0
        })));
        assert!(config.gallery.is_none());
        assert_eq!(config.template.kind, "slideUp");
        assert_eq!(config.template.duration_ms, 400.0);
        assert_eq!(config.template.per_word_stagger_ms, 50.0);
    }

    #[test]
    fn template_defaults_when_absent() {
        let config = AnimationConfig::from_clip(&empty_clip());
        assert!(config.gallery.is_none());
        assert_eq!(config.template.kind, "none");
        assert_eq!(config.template.duration_ms, 200.0);
        assert_eq!(config.template.per_word_stagger_ms, 0.0);
    }

    #[test]
    fn gallery_takes_precedence_over_template() {
        let config = AnimationConfig::from_clip(&clip_with_details(serde_json::json!({
            "animation": "slideUp",
            "animationDuration": 400.0,
            "animations": { "in": { "name": "fadeIn" } }
        })));
        assert!(
            config.gallery.is_some(),
            "gallery must win when both shapes exist"
        );
        assert_eq!(config.template.kind, "slideUp", "template is still parsed");
    }

    // ── Whole-text evaluation ────────────────────────────────────────────

    #[test]
    fn whole_text_fade_in_progress() {
        let g = GalleryAnimation {
            in_name: Some("fadeIn".to_string()),
            ..GalleryAnimation::default()
        };
        assert_eq!(
            evaluate_gallery_whole_text(&g, 0.0, 2000.0),
            FrameStyle {
                opacity: 0.0,
                ..FrameStyle::STATIC
            }
        );
        assert_eq!(
            evaluate_gallery_whole_text(&g, 280.0, 2000.0),
            FrameStyle::STATIC
        );
        let mid = evaluate_gallery_whole_text(&g, 100.0, 2000.0);
        assert!(mid.opacity > 0.0 && mid.opacity < 1.0);
    }

    #[test]
    fn whole_text_loop_uses_1200ms_cycle() {
        let g = GalleryAnimation {
            loop_name: Some("spin".to_string()),
            ..GalleryAnimation::default()
        };
        assert_eq!(
            evaluate_gallery_whole_text(&g, 1200.0, 5000.0),
            FrameStyle::STATIC
        );
        assert!((evaluate_gallery_whole_text(&g, 300.0, 5000.0).rotation_deg - 90.0).abs() < 1e-9);
    }

    #[test]
    fn whole_text_out_phase_ends_hidden() {
        let g = GalleryAnimation {
            out_name: Some("fadeOut".to_string()),
            ..GalleryAnimation::default()
        };
        // rel=0.5: out just starts → fully visible (reverse).
        assert_eq!(
            evaluate_gallery_whole_text(&g, 1000.0, 2000.0),
            FrameStyle::STATIC
        );
        // rel=clip end → fully hidden.
        assert_eq!(
            evaluate_gallery_whole_text(&g, 2000.0, 2000.0),
            FrameStyle {
                opacity: 0.0,
                ..FrameStyle::STATIC
            }
        );
    }

    #[test]
    fn whole_text_inactive_without_animation() {
        let g = GalleryAnimation::default();
        assert_eq!(
            evaluate_gallery_whole_text(&g, 500.0, 2000.0),
            FrameStyle::STATIC
        );
    }

    #[test]
    fn whole_text_name_resolution() {
        let g = GalleryAnimation {
            in_name: Some("slideInRight".to_string()),
            ..GalleryAnimation::default()
        };
        assert_eq!(
            gallery_whole_text_name(&g, 100.0, 2000.0),
            Some("slideRight")
        );
        let g = GalleryAnimation::default();
        assert_eq!(gallery_whole_text_name(&g, 100.0, 2000.0), None);
    }

    // ── Per-word evaluation ──────────────────────────────────────────────

    #[test]
    fn per_word_stagger_delays_later_words() {
        let g = GalleryAnimation {
            in_name: Some("fadeIn".to_string()),
            duration_ms: Some(280.0),
            per_word_stagger_ms: Some(40.0),
            ..GalleryAnimation::default()
        };
        // Word 0 at rel=0 → progress 0.
        assert_eq!(
            evaluate_gallery_per_word(&g, 0.0, 2000.0, 0),
            FrameStyle {
                opacity: 0.0,
                ..FrameStyle::STATIC
            }
        );
        // Word 1 still not started at rel=40 (its delay is 40ms).
        assert_eq!(
            evaluate_gallery_per_word(&g, 40.0, 2000.0, 1),
            FrameStyle {
                opacity: 0.0,
                ..FrameStyle::STATIC
            }
        );
        // Word 0 done at rel=280.
        assert_eq!(
            evaluate_gallery_per_word(&g, 280.0, 2000.0, 0),
            FrameStyle::STATIC
        );
        // Word 1 mid-progress.
        let mid = evaluate_gallery_per_word(&g, 200.0, 2000.0, 1);
        assert!(mid.opacity > 0.0 && mid.opacity < 1.0);
    }

    #[test]
    fn per_word_out_phase() {
        let g = GalleryAnimation {
            out_name: Some("fadeOut".to_string()),
            duration_ms: Some(280.0),
            per_word_stagger_ms: Some(40.0),
            ..GalleryAnimation::default()
        };
        // is_out → reverse: visible at out start.
        assert_eq!(
            evaluate_gallery_per_word(&g, 1000.0, 2000.0, 0),
            FrameStyle::STATIC
        );
        assert_eq!(
            evaluate_gallery_per_word(&g, 2000.0, 2000.0, 0),
            FrameStyle {
                opacity: 0.0,
                ..FrameStyle::STATIC
            }
        );
    }

    #[test]
    fn per_word_no_animation_is_static() {
        let g = GalleryAnimation::default();
        assert_eq!(
            evaluate_gallery_per_word(&g, 500.0, 2000.0, 3),
            FrameStyle::STATIC
        );
    }

    #[test]
    fn per_word_unknown_name_is_static() {
        let g = GalleryAnimation {
            in_name: Some("mystery".to_string()),
            ..GalleryAnimation::default()
        };
        assert_eq!(
            evaluate_gallery_per_word(&g, 500.0, 2000.0, 0),
            FrameStyle::STATIC
        );
    }

    #[test]
    fn animated_word_indices_gating() {
        let g = GalleryAnimation {
            animated_word_indices: vec![1],
            ..GalleryAnimation::default()
        };
        assert!(gallery_per_word_targeted(&g));
        assert!(!gallery_word_listed(&g, 0));
        assert!(gallery_word_listed(&g, 1));
        let g2 = GalleryAnimation::default();
        assert!(!gallery_per_word_targeted(&g2));
    }

    // ── Canonical kind mapping ───────────────────────────────────────────

    #[test]
    fn animation_kind_mapping() {
        assert_eq!(animation_kind_for("fadeIn"), AnimationKind::FadeIn);
        assert_eq!(animation_kind_for("slideUp"), AnimationKind::SlideUp);
        assert_eq!(animation_kind_for("slideDown"), AnimationKind::SlideDown);
        assert_eq!(animation_kind_for("slideLeft"), AnimationKind::SlideLeft);
        assert_eq!(animation_kind_for("slideRight"), AnimationKind::SlideRight);
        assert_eq!(animation_kind_for("popUp"), AnimationKind::PopUp);
        assert_eq!(animation_kind_for("popDown"), AnimationKind::PopDown);
        assert_eq!(animation_kind_for("zoomIn"), AnimationKind::ZoomIn);
        assert_eq!(animation_kind_for("zoomOut"), AnimationKind::ZoomOut);
        assert_eq!(animation_kind_for("typewriter"), AnimationKind::Typewriter);
        assert_eq!(animation_kind_for("rotation"), AnimationKind::Rotation);
        assert_eq!(animation_kind_for("flipEntry"), AnimationKind::Flip);
        assert_eq!(animation_kind_for("spin"), AnimationKind::Spin);
        assert_eq!(animation_kind_for("flip"), AnimationKind::Flip);
        assert_eq!(animation_kind_for("unknown"), AnimationKind::None);
    }

    // ── Template path regression (evaluate_word_animation lives in
    //    typography_eval; here we pin the config contract it consumes). ──

    #[test]
    fn config_default_is_no_animation_identity() {
        let config = AnimationConfig::default();
        assert!(config.gallery.is_none());
        assert_eq!(config.template.kind, "none");
        assert_eq!(config.template.duration_ms, 200.0);
    }

    // ── Golden browser parity ──────────────────────────────────────────────
    // Reference values captured from the browser's computeFrameBasedStyle
    // (video-editor css-keyframes.ts) via scripts/golden-anim-parity.mts at
    // progress {0, 0.25, 0.5, 0.75, 1}, impact 0.5, variability 0.5. The Rust
    // evaluator must reproduce them exactly.

    struct BrowserRef {
        name: &'static str,
        progress: f64,
        reverse: bool,
        opacity: f64,
        offset_x: f64,
        offset_y: f64,
        scale: f64,
        rotation_deg: f64,
    }

    const BROWSER_REFS: &[BrowserRef] = &[
        BrowserRef {
            name: "fadeIn",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.25,
            reverse: false,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.5,
            reverse: false,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.5,
            reverse: true,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "fadeIn",
            progress: 0.75,
            reverse: true,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 60.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 60.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.25,
            reverse: false,
            opacity: 0.077273303671000659,
            offset_x: 0.0,
            offset_y: 55.363601779739959,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.5,
            reverse: false,
            opacity: 0.42499999999999993,
            offset_x: 0.0,
            offset_y: 34.5,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.5,
            reverse: true,
            opacity: 0.42499999999999993,
            offset_x: 0.0,
            offset_y: 34.5,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideUp",
            progress: 0.75,
            reverse: true,
            opacity: 0.077273303671000659,
            offset_x: 0.0,
            offset_y: 55.363601779739959,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: -60.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: -60.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.25,
            reverse: false,
            opacity: 0.077273303671000659,
            offset_x: 0.0,
            offset_y: -55.363601779739959,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.5,
            reverse: false,
            opacity: 0.42499999999999993,
            offset_x: 0.0,
            offset_y: -34.5,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.5,
            reverse: true,
            opacity: 0.42499999999999993,
            offset_x: 0.0,
            offset_y: -34.5,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideDown",
            progress: 0.75,
            reverse: true,
            opacity: 0.077273303671000659,
            offset_x: 0.0,
            offset_y: -55.363601779739959,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 60.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 60.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.25,
            reverse: false,
            opacity: 0.077273303671000659,
            offset_x: 55.363601779739959,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.5,
            reverse: false,
            opacity: 0.42499999999999993,
            offset_x: 34.5,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.5,
            reverse: true,
            opacity: 0.42499999999999993,
            offset_x: 34.5,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideLeft",
            progress: 0.75,
            reverse: true,
            opacity: 0.077273303671000659,
            offset_x: 55.363601779739959,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: -60.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: -60.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.25,
            reverse: false,
            opacity: 0.077273303671000659,
            offset_x: -55.363601779739959,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.5,
            reverse: false,
            opacity: 0.42499999999999993,
            offset_x: -34.5,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.5,
            reverse: true,
            opacity: 0.42499999999999993,
            offset_x: -34.5,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "slideRight",
            progress: 0.75,
            reverse: true,
            opacity: 0.077273303671000659,
            offset_x: -55.363601779739959,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.80000000000000004,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.80000000000000004,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.25,
            reverse: false,
            opacity: 0.75876297675628179,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0698098211438958,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0001232013639614,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.5,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.003125,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.5,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.003125,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0001232013639614,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popUp",
            progress: 0.75,
            reverse: true,
            opacity: 0.75876297675628179,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0698098211438958,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.80000000000000004,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.80000000000000004,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.25,
            reverse: false,
            opacity: 0.75876297675628179,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0698098211438958,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0001232013639614,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.5,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.003125,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.5,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.003125,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0001232013639614,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "popDown",
            progress: 0.75,
            reverse: true,
            opacity: 0.75876297675628179,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0698098211438958,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.84999999999999998,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.84999999999999998,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.25,
            reverse: false,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0523573658579219,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.000092401022971,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.5,
            reverse: false,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0023437500000001,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.5,
            reverse: true,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0023437500000001,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.000092401022971,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomIn",
            progress: 0.75,
            reverse: true,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0523573658579219,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.84999999999999998,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.84999999999999998,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.25,
            reverse: false,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0523573658579219,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.000092401022971,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.5,
            reverse: false,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0023437500000001,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.5,
            reverse: true,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0023437500000001,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.000092401022971,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "zoomOut",
            progress: 0.75,
            reverse: true,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0523573658579219,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.94999999999999996,
            rotation_deg: -12.0,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "rotation",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "rotation",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 0.94999999999999996,
            rotation_deg: -12.0,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.25,
            reverse: false,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0174524552859741,
            rotation_deg: 4.1885892686337485,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0000308003409903,
            rotation_deg: 0.0073920818376880248,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.5,
            reverse: false,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.00078125,
            rotation_deg: 0.1875,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.5,
            reverse: true,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.00078125,
            rotation_deg: 0.1875,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0000308003409903,
            rotation_deg: 0.0073920818376880248,
        },
        BrowserRef {
            name: "rotation",
            progress: 0.75,
            reverse: true,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0174524552859741,
            rotation_deg: 4.1885892686337485,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.0,
            reverse: false,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: -35.0,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 1.0,
            reverse: true,
            opacity: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: -35.0,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.25,
            reverse: false,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 12.216718700181772,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.021560238693254519,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.5,
            reverse: false,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.546875,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.5,
            reverse: true,
            opacity: 0.85909009742330267,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.546875,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.021560238693254519,
        },
        BrowserRef {
            name: "flipEntry",
            progress: 0.75,
            reverse: true,
            opacity: 0.42512917428386976,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 12.216718700181772,
        },
        BrowserRef {
            name: "spin",
            progress: 0.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 360.0,
        },
        BrowserRef {
            name: "spin",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 360.0,
        },
        BrowserRef {
            name: "spin",
            progress: 1.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.25,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 90.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 270.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.5,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 180.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.5,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 180.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 270.0,
        },
        BrowserRef {
            name: "spin",
            progress: 0.75,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 90.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 360.0,
        },
        BrowserRef {
            name: "flip",
            progress: 1.0,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 360.0,
        },
        BrowserRef {
            name: "flip",
            progress: 1.0,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.25,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 90.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.25,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 270.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.5,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 180.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.5,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 180.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.75,
            reverse: false,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 270.0,
        },
        BrowserRef {
            name: "flip",
            progress: 0.75,
            reverse: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation_deg: 90.0,
        },
    ];

    #[test]
    fn matches_browser_frame_style_references() {
        for r in BROWSER_REFS {
            let got = compute_frame_based_style(r.name, r.progress, r.reverse, 0.5, 0.5);
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            assert!(
                close(got.opacity, r.opacity)
                    && close(got.offset_x, r.offset_x)
                    && close(got.offset_y, r.offset_y)
                    && close(got.scale, r.scale)
                    && close(got.rotation_deg, r.rotation_deg),
                "mismatch {} progress={} reverse={}: got {:?} expected {{ opacity: {}, offset_x: {}, offset_y: {}, scale: {}, rotation_deg: {} }}",
                r.name, r.progress, r.reverse, got, r.opacity, r.offset_x, r.offset_y, r.scale, r.rotation_deg,
            );
        }
    }
}
