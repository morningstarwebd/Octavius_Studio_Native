//! Frame-based animation styling.

use super::easing::*;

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

