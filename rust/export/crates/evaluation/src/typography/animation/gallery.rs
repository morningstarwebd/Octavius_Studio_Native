//! Gallery animation engine â€” Rust port of the TS frame-based system.
//!
//! Sources (line-for-line where mathematical):
//! - `video-editor/src/features/editor/player/animated/css-keyframes.ts`
//!   (`computeFrameBasedStyle`, easings `spring`/`impact`/`flow`/
//!   `variableMotion`, `resolveGalleryAnimation`)
//! - `player/animated/AnimationOverlay.tsx` (`getAnimationOverlayStyle`
//!   phase selector: in â‰¤50% clip â†’ loop â†’ out â‰¥50%)
//! - `player/items/text.tsx:53-84` (per-word entry: stagger, out reverse)
//!
//! The 20+ gallery preset names collapse into a small parameterized mode
//! table â€” the transition-family lesson. A new gallery preset is a new
//! table row, not a new implementation.

use crate::types::{EvaluatedTypography, TypographyDynamicState, WordRenderState};

// â”€â”€â”€ Easings (exact ports) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

/// Snappy ease-out â€” starts fast, stops sharp.
fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Overshoot spring â€” pops past 1.0 then settles.
fn spring(t: f64) -> f64 {
    let c4 = std::f64::consts::TAU / 3.0;
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        (2f64).powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
    }
}

/// Impact ease â€” starts fast, overshoots, snaps back.
/// intensity 0 = smooth stop, 1 = hard snap with recoil.
fn impact(t: f64, intensity: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let base = 1.0 - (1.0 - t).powi(3);
    let amp = intensity * intensity * 0.18;
    let bounce = (t * std::f64::consts::PI * 2.5).sin() * amp * (1.0 - t);
    base + bounce
}

/// Flow ease â€” slow start, fast burst, sudden snap-stop.
fn flow(t: f64, intensity: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let u = 1.0 - t;
    let base = 3.0 * u * u * t * 0.1 + 3.0 * u * t * t * 0.7 + t * t * t;
    let amp = intensity * 0.08;
    let bounce = if t > 0.7 {
        ((t - 0.7) * std::f64::consts::PI / 0.3).sin() * amp * (1.0 - t)
    } else {
        0.0
    };
    (base + bounce).min(1.0)
}

/// Variable motion ease â€” speed varies with `variability`.
/// BUG-COMPATIBLE with TS: no output clamp (values >1 possible for low v).
fn variable_motion(t: f64, variability: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let power = 1.0 - variability * 0.75; // 1.0 â†’ 0.25
    let s = t.powf(power) * (1.0 - (1.0 - t).powf(power));
    let mid = 0.5f64.powf(power) * (1.0 - 0.5f64.powf(power));
    s / (mid * 2.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

// â”€â”€â”€ Mode table â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Fade,
    Slide {
        up: bool,
        horizontal: bool,
    },
    Pop {
        from_below: bool,
    },
    Zoom,
    Typewriter,
    Rotation,
    /// 3D rotateY entrance â€” NO native equivalent (see DEGRADED_MODES).
    FlipEntry,
    /// Continuous Z rotation loop.
    Spin,
    /// 3D rotateY loop â€” NO native equivalent.
    Flip,
    PulseLoop,
    WaveLoop,
    HeartbeatLoop,
    Shake {
        horizontal: bool,
    },
}

impl Mode {
    fn is_degraded_3d(self) -> bool {
        matches!(self, Mode::FlipEntry | Mode::Flip)
    }
}

/// Capability status per mode — the registry-level answer to
/// "is this animation exported correctly?". Mirrors the transition
/// methodology: IMPLEMENTED and PARITY VERIFIED are different things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeCapability {
    /// Evaluator exists for this mode.
    pub implemented: bool,
    /// Renderer can draw the visual result.
    pub renderable: bool,
    /// Output is mathematically equivalent to Preview.
    pub parity_verified: bool,
    /// Human-readable behavior note.
    pub behavior: &'static str,
}

/// Per-mode capability lookup. `flipEntry`/`flip` are 3D rotateY transforms:
/// they render a fade fallback and MUST stay `parity_verified: false` so the
/// capability surface never advertises true 3D support.
pub fn capability_for_mode(mode: Mode) -> ModeCapability {
    let c = |implemented: bool, renderable: bool, parity_verified: bool, behavior: &'static str| {
        ModeCapability {
            implemented,
            renderable,
            parity_verified,
            behavior,
        }
    };
    match mode {
        // DEGRADED — never advertise as verified:
        Mode::FlipEntry => c(
            true,
            true,
            false,
            "DEGRADED: 3D rotateY → fade fallback + warning",
        ),
        Mode::Flip => c(
            true,
            true,
            false,
            "DEGRADED: 3D rotateY loop → no transform + warning",
        ),
        // Spin is plain Z-rotation `rotate(t * 360)` in TS (raw t, no easing)
        // — fully portable to 2D. Verified by the TS golden grid.
        Mode::Spin => c(true, true, true, "exact (Z-rotation loop, raw-t)"),
        _ => c(true, true, true, "exact"),
    }
}

/// Look up the capability record for a gallery preset name.
pub fn capability_for(name: &str) -> Option<ModeCapability> {
    Some(capability_for_mode(resolve_gallery(name)?))
}

fn slide(up: bool, horizontal: bool) -> Mode {
    Mode::Slide { up, horizontal }
}

/// Resolve a gallery preset name to its mode. Exact port of
/// `resolveGalleryAnimation` plus the direct loop/shake case names.
pub fn resolve_gallery(name: &str) -> Option<Mode> {
    Some(match name {
        "fadeIn" | "fadeOut" => Mode::Fade,
        "slideUp" | "slideInTop" | "slideOutTop" => slide(true, false),
        "slideDown" | "slideInBottom" | "slideOutBottom" => slide(false, false),
        "slideLeft" | "slideInLeft" | "slideOutLeft" => slide(true, true),
        "slideRight" | "slideInRight" | "slideOutRight" => slide(false, true),
        "popUp" | "popIn" => Mode::Pop { from_below: true },
        "popDown" | "popOut" => Mode::Pop { from_below: false },
        "zoomIn" | "scaleIn" | "zoomOut" | "scaleOut" => Mode::Zoom,
        "typewriter" | "typeWriterIn" | "typeWriterOut" => Mode::Typewriter,
        "rotation" | "rotateIn" | "rotateOut" => Mode::Rotation,
        "flipEntry" | "flipIn" | "flipOut" => Mode::FlipEntry,
        "spin" => Mode::Spin,
        "flip" => Mode::Flip,
        "pulseAnimationLoop" => Mode::PulseLoop,
        "waveAnimationLoop" => Mode::WaveLoop,
        "heartbeatAnimationLoop" => Mode::HeartbeatLoop,
        "shakeHorizontalIn" | "shakeHorizontalOut" => Mode::Shake { horizontal: true },
        "shakeVerticalIn" | "shakeVerticalOut" => Mode::Shake { horizontal: false },
        _ => return None,
    })
}

/// One frame of gallery style, mirroring what the TS version returns as
/// inline CSS properties. `None` opacity = leave untouched (loops).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GalleryStyle {
    pub opacity: Option<f64>,
    pub translate_x: f64,
    pub translate_y: f64,
    /// Identity scale is 1.0 — a derived Default here would be 0.0 and
    /// collapse every word to nothing (caught by the TS golden grid).
    pub scale: f64,
    pub rotate_deg: f64,
    /// Typewriter wipe progress [0..1] (visible fraction).
    pub reveal_x: Option<f64>,
}

impl Default for GalleryStyle {
    fn default() -> Self {
        Self {
            opacity: None,
            translate_x: 0.0,
            translate_y: 0.0,
            scale: 1.0,
            rotate_deg: 0.0,
            reveal_x: None,
        }
    }
}

/// Port of `computeFrameBasedStyle(animName, progress, isReverse, impactLevel,
/// motionVariability)`.
pub fn compute_frame_based_style(
    mode: Mode,
    progress: f64,
    is_reverse: bool,
    impact_level: f64,
    motion_variability: f64,
) -> GalleryStyle {
    let p = progress.clamp(0.0, 1.0);
    let t = if is_reverse { 1.0 - p } else { p };
    // NOTE: loops that use raw `t` (spin/flip/wave/shake/heartbeat/pulse) match
    // the TS switch arms exactly â€” some use vt, some use t.
    let vt = variable_motion(t, motion_variability);

    match mode {
        Mode::Fade => GalleryStyle {
            opacity: Some(impact(vt, impact_level)),
            ..Default::default()
        },
        Mode::Slide { up, horizontal } => {
            let f = flow(vt, impact_level);
            let (tx, ty) = if horizontal {
                let d = if up { 60.0 } else { -60.0 };
                (lerp(d, 0.0, f), 0.0)
            } else {
                let d = if up { 60.0 } else { -60.0 };
                (0.0, lerp(d, 0.0, f))
            };
            GalleryStyle {
                opacity: Some(f),
                translate_x: tx,
                translate_y: ty,
                ..Default::default()
            }
        }
        Mode::Pop { .. } => GalleryStyle {
            opacity: Some((vt * 5.0).min(1.0)),
            scale: lerp(0.8, 1.0, spring(vt)),
            ..Default::default()
        },
        Mode::Zoom => GalleryStyle {
            opacity: Some(impact(vt, impact_level)),
            scale: lerp(0.85, 1.0, spring(vt)),
            ..Default::default()
        },
        Mode::Typewriter => GalleryStyle {
            opacity: Some(1.0),
            reveal_x: Some(impact(vt, impact_level)),
            ..Default::default()
        },
        Mode::Rotation => {
            let s = spring(vt);
            GalleryStyle {
                opacity: Some(impact(vt, impact_level)),
                rotate_deg: lerp(-12.0, 0.0, s),
                scale: lerp(0.95, 1.0, s),
                ..Default::default()
            }
        }
        Mode::Spin => GalleryStyle {
            rotate_deg: t * 360.0,
            ..Default::default()
        },
        Mode::PulseLoop => GalleryStyle {
            scale: 1.0 + 0.05 * (t * std::f64::consts::PI * 2.0).sin(),
            ..Default::default()
        },
        Mode::WaveLoop => GalleryStyle {
            translate_y: 3.0 * (t * std::f64::consts::PI * 2.0).sin(),
            ..Default::default()
        },
        Mode::HeartbeatLoop => {
            let beat = if t < 0.3 {
                (t / 0.3 * std::f64::consts::PI).sin()
            } else if t < 0.5 {
                0.0
            } else {
                ((t - 0.5) / 0.3 * std::f64::consts::PI).sin() * 0.6
            };
            GalleryStyle {
                scale: 1.0 + beat * 0.08,
                ..Default::default()
            }
        }
        Mode::Shake { horizontal } => {
            let d = (t * std::f64::consts::PI * 4.0).sin() * 3.0 * (1.0 - t);
            GalleryStyle {
                translate_x: if horizontal { d } else { 0.0 },
                translate_y: if horizontal { 0.0 } else { d },
                ..Default::default()
            }
        }
        // Degraded 3D modes: fade-only fallback (recorded via tracing at the
        // call site). Never silently approximate geometry we can't reproduce.
        Mode::FlipEntry | Mode::Flip => GalleryStyle {
            opacity: Some(ease_out(vt)),
            ..Default::default()
        },
    }
}

// â”€â”€â”€ Phase selector (port of getAnimationOverlayStyle) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

struct ClipAnimations<'a> {
    #[allow(dead_code)]
    details: &'a std::collections::HashMap<String, serde_json::Value>,
    in_name: Option<String>,
    in_reverse: bool,
    out_name: Option<String>,
    loop_name: Option<String>,
}

fn parse_animations(
    details: &std::collections::HashMap<String, serde_json::Value>,
) -> ClipAnimations<'_> {
    let anims = details.get("animations").and_then(|v| v.as_object());
    let read = |key: &str| -> Option<(String, bool)> {
        anims?
            .get(key)?
            .as_object()
            .map(|o| {
                (
                    o.get("name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_default()
                        .to_string(),
                    o.get("direction").and_then(|v| v.as_str()) == Some("reverse"),
                )
            })
            .filter(|(n, _)| !n.is_empty())
    };
    let (in_name, in_reverse) = read("in").unwrap_or_default();
    let (out_name, _) = read("out").unwrap_or_default();
    let (loop_name, _) = read("loop").unwrap_or_default();
    ClipAnimations {
        details,
        in_name: Some(in_name).filter(|s| !s.is_empty()),
        in_reverse,
        out_name: Some(out_name).filter(|s| !s.is_empty()),
        loop_name: Some(loop_name).filter(|s| !s.is_empty()),
    }
}

fn detail_f64(
    details: &std::collections::HashMap<String, serde_json::Value>,
    key: &str,
) -> Option<f64> {
    details.get(key).and_then(|v| v.as_f64())
}

/// Evaluate container + per-word dynamic state for one clip/frame and write
/// it into `typo.dynamic`. No-op (stays `None`) when nothing is configured.
///
/// Port of `AnimationOverlay.getAnimationOverlayStyle` +
/// `text.tsx` per-word entry path.
pub fn evaluate_dynamic(
    details: &std::collections::HashMap<String, serde_json::Value>,
    time_ms: f64,
    display_from_ms: f64,
    display_to_ms: f64,
    typo: &mut EvaluatedTypography,
) {
    let anims = parse_animations(details);
    let has_word_entry = details
        .get("animatedWordIndices")
        .and_then(|v| v.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    if anims.in_name.is_none()
        && anims.out_name.is_none()
        && anims.loop_name.is_none()
        && !has_word_entry
    {
        return;
    }

    let clip_start = display_from_ms;
    let clip_duration = (display_to_ms - display_from_ms).max(0.0);
    let rel = (time_ms - clip_start).max(0.0);

    let impact_level = detail_f64(details, "impactIntensity").unwrap_or(0.5);
    let motion_variability = detail_f64(details, "motionVariability").unwrap_or(0.5);
    let effective_duration = detail_f64(details, "animDurationMs");

    let mut state = TypographyDynamicState {
        words: vec![WordRenderState::default(); typo.words.len()],
        ..Default::default()
    };

    // â”€â”€ Container phase selection (in > loop > out priority, exact port) â”€â”€â”€â”€
    let mut degraded: Vec<String> = Vec::new();
    let container: Option<(GalleryStyle, Option<String>)> = 'phase: {
        if let Some(name) = &anims.in_name {
            if rel <= clip_duration * 0.5 {
                if let Some(m) = resolve_gallery(name) {
                    let style = compute_frame_based_style(
                        m,
                        (rel / default_in_out_dur(effective_duration)).min(1.0),
                        anims.in_reverse,
                        impact_level,
                        motion_variability,
                    );
                    break 'phase Some((
                        style,
                        m.is_degraded_3d().then(|| format!("gallery-3d:{name}")),
                    ));
                }
            }
        }
        if let Some(name) = &anims.loop_name {
            if let Some(m) = resolve_gallery(name) {
                let loop_dur = effective_duration.unwrap_or(1200.0).max(1.0);
                let loop_progress = (rel % loop_dur) / loop_dur;
                break 'phase Some((
                    compute_frame_based_style(
                        m,
                        loop_progress,
                        false,
                        impact_level,
                        motion_variability,
                    ),
                    m.is_degraded_3d().then(|| format!("gallery-3d:{name}")),
                ));
            }
        }
        if let Some(name) = &anims.out_name {
            if rel >= clip_duration * 0.5 {
                if let Some(m) = resolve_gallery(name) {
                    let remaining = clip_duration - rel;
                    let out_dur = default_in_out_dur(effective_duration).max(remaining);
                    let progress = (1.0 - remaining / out_dur.max(1e-9)).max(0.0);
                    break 'phase Some((
                        compute_frame_based_style(
                            m,
                            progress,
                            true,
                            impact_level,
                            motion_variability,
                        ),
                        m.is_degraded_3d().then(|| format!("gallery-3d:{name}")),
                    ));
                }
            }
        }
        None
    };
    if let Some((style, deg)) = container {
        if let Some(o) = style.opacity {
            state.container_opacity = o;
        }
        state.container_translate_x = style.translate_x;
        state.container_translate_y = style.translate_y;
        state.container_rotation_deg = style.rotate_deg;
        state.container_scale = style.scale;
        state.container_reveal_x = style.reveal_x;
        if let Some(name) = deg {
            degraded.push(name);
        }
    }

    // â”€â”€ Convert container wipe into per-word reveal cuts â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    if let Some(p) = state.container_reveal_x {
        if !typo.words.is_empty() {
            let (bx0, bx1) = typo.words.iter().fold((f64::MAX, f64::MIN), |(a, b), w| {
                ((w.x - w.width * 0.5).min(a), (w.x + w.width * 0.5).max(b))
            });
            let block_width = (bx1 - bx0).max(1.0);
            for w in &typo.words {
                let i = w.index as usize;
                if let Some(ws) = state.words.get_mut(i) {
                    let left = w.x - w.width * 0.5;
                    let right = w.x + w.width * 0.5;
                    let cut = bx0 + p.clamp(0.0, 1.0) * block_width;
                    if cut <= left {
                        ws.visible = false;
                    } else if cut < right {
                        ws.reveal_x = Some(cut); // renderer masks pixels past cut
                    }
                }
            }
        }
        state.container_reveal_x = None; // consumed per-word
    }

    // â”€â”€ Per-word entry animation (port of text.tsx:53-84) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    if has_word_entry {
        let indices: Vec<u32> = details
            .get("animatedWordIndices")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_u64().map(|n| n as u32))
                    .collect()
            })
            .unwrap_or_default();
        let anim_name = anims.in_name.clone().or_else(|| anims.out_name.clone());
        if let Some(mode) = anim_name.as_deref().and_then(resolve_gallery) {
            let eff_dur = 120.0f64.max(effective_duration.unwrap_or(280.0));
            let stagger = detail_f64(details, "perWordStaggerMs")
                .unwrap_or(40.0)
                .max(0.0);
            let is_out = anims.out_name.is_some() && anims.in_name.is_none();
            let out_remaining = clip_duration - rel;
            let out_dur = eff_dur.max(out_remaining);
            for idx in indices {
                let delay = idx as f64 * stagger;
                let progress = if is_out {
                    (1.0 - (out_remaining - delay).max(0.0) / out_dur.max(1e-9)).max(0.0)
                } else {
                    ((rel - delay).max(0.0) / eff_dur).min(1.0)
                };
                let style = compute_frame_based_style(
                    mode,
                    progress,
                    is_out,
                    impact_level,
                    motion_variability,
                );
                if let Some(ws) = state.words.get_mut(idx as usize) {
                    if let Some(o) = style.opacity {
                        ws.opacity *= o;
                    }
                    ws.scale *= style.scale;
                    ws.translate_x += style.translate_x;
                    ws.translate_y += style.translate_y;
                    ws.rotation_deg += style.rotate_deg;
                    if style.reveal_x.is_some() {
                        ws.reveal_x = style.reveal_x;
                    }
                    if mode.is_degraded_3d() {
                        let w = "gallery-3d:word".to_string();
                        if !degraded.contains(&w) {
                            degraded.push(w);
                        }
                    }
                }
            }
        }
    }

    if !degraded.is_empty() {
        state.warnings = degraded;
    }

    // Trim to actual word count (indices may exceed laid-out words).
    state.words.truncate(typo.words.len());
    typo.dynamic = Some(state);
}

fn default_in_out_dur(effective_duration: Option<f64>) -> f64 {
    120.0f64.max(effective_duration.unwrap_or(280.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details(v: serde_json::Value) -> std::collections::HashMap<String, serde_json::Value> {
        v.as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    // ─── Easing ports ───────────────────────────────────────────────────────

    #[test]
    fn spring_endpoints_match_ts() {
        assert_eq!(spring(0.0), 0.0);
        assert_eq!(spring(1.0), 1.0);
    }

    #[test]
    fn impact_zero_intensity_is_cubic_out() {
        // amp = 0 → base only: 1-(1-t)^3
        let t: f64 = 0.5;
        let expected = 1.0 - (1.0 - t).powi(3);
        assert!((impact(t, 0.0) - expected).abs() < 1e-12);
    }

    #[test]
    fn variable_motion_at_midpoint_is_exact_half() {
        // s == mid at t=0.5 for any power → result exactly 0.5
        let v = variable_motion(0.5, 0.5);
        assert!((v - 0.5).abs() < 1e-12);
    }

    #[test]
    fn fade_halfway_uses_impact_of_variable_motion() {
        let style = compute_frame_based_style(Mode::Fade, 0.5, false, 0.5, 0.5);
        let expected = impact(variable_motion(0.5, 0.5), 0.5);
        assert_eq!(style.opacity, Some(expected));
        assert!(expected > 0.8 && expected < 0.9);
    }

    // ─── Mode table ────────────────────────────────────────────────────────

    #[test]
    fn alias_table_matches_resolve_gallery_animation() {
        // Spot-check every alias family from resolveGalleryAnimation.
        for name in [
            "fadeIn",
            "fadeOut",
            "slideUp",
            "slideDown",
            "slideLeft",
            "slideRight",
            "popUp",
            "popDown",
            "zoomIn",
            "zoomOut",
            "typewriter",
            "rotation",
            "flipEntry",
            "spin",
            "flip",
            "scaleIn",
            "scaleOut",
            "slideInRight",
            "slideOutRight",
            "slideInLeft",
            "slideOutLeft",
            "slideInTop",
            "slideOutTop",
            "slideInBottom",
            "slideOutBottom",
            "typeWriterIn",
            "typeWriterOut",
            "popIn",
            "popOut",
            "rotateIn",
            "rotateOut",
            "flipIn",
            "flipOut",
            "pulseAnimationLoop",
            "waveAnimationLoop",
            "heartbeatAnimationLoop",
            "shakeHorizontalIn",
            "shakeHorizontalOut",
            "shakeVerticalIn",
            "shakeVerticalOut",
        ] {
            assert!(resolve_gallery(name).is_some(), "{name} must resolve");
        }
        assert_eq!(resolve_gallery("not-an-animation"), None);
    }

    #[test]
    fn typewriter_produces_reveal_not_opacity_fade() {
        let style = compute_frame_based_style(Mode::Typewriter, 0.5, false, 0.5, 0.5);
        assert_eq!(style.opacity, Some(1.0));
        assert!(style.reveal_x.is_some());
    }

    #[test]
    fn three_d_modes_flag_degraded() {
        assert!(Mode::FlipEntry.is_degraded_3d());
        assert!(Mode::Flip.is_degraded_3d());
        assert!(!Mode::Rotation.is_degraded_3d());
    }

    #[test]
    fn capability_registry_never_marks_degraded_as_verified() {
        // The transition-methodology invariant: IMPLEMENTED ≠ PARITY VERIFIED.
        for name in ["flipEntry", "flipIn", "flipOut", "flip"] {
            let cap = capability_for(name).expect("resolves");
            assert!(
                !cap.parity_verified,
                "{name} is a degraded 3D fallback and must never read parity-verified"
            );
            assert!(
                cap.behavior.starts_with("DEGRADED"),
                "{name} must be labeled"
            );
        }
    }

    // ─── evaluate_dynamic integration ──────────────────────────────────────

    /// Minimal typography block: `n` words laid out left→right at 100px pitch,
    /// each 80px wide, centered vertically at y=50.
    fn typo_with_words(n: usize) -> EvaluatedTypography {
        use crate::types::{Bounds4, LayoutResult, Point2D, WordLayout};
        let words = (0..n)
            .map(|i| WordLayout {
                text: format!("w{i}"),
                index: i as u32,
                line_index: 0,
                position_in_line: i as u32,
                line_word_count: n as u32,
                start_ms: 0.0,
                end_ms: f64::MAX,
                x: 100.0 + i as f64 * 100.0 + 40.0, // center x
                y: 50.0,
                width: 80.0,
                height: 48.0,
                is_active: true,
                is_appeared: true,
                is_keyword: false,
                is_power: false,
                color: "#ffffff".into(),
                opacity: 1.0,
                font_size: 48.0,
                font_weight: 400.0,
                font_family: "Inter".into(),
                background_color: None,
                background_opacity: 0.0,
                color_override: None,
                opacity_override: None,
                font_size_override: None,
                font_weight_override: None,
                font_family_override: None,
                background_color_override: None,
                background_opacity_override: None,
                text_align: "center".into(),
                animation: None,
                anim_opacity: 1.0,
                anim_offset_x: 0.0,
                anim_offset_y: 0.0,
                anim_scale: 1.0,
                anim_blur: 0.0,
                anim_rotation: 0.0,
                font_style: "normal".into(),
                rotation: 0.0,
                scale: 1.0,
                offset_x: 0.0,
                offset_y: 0.0,
                skew_x_deg: 0.0,
                skew_y_deg: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                blur: 0.0,
                word_box: None,
                underline: false,
                strikethrough: false,
                word_shadow: None,
                word_glow: None,
                word_stroke: None,
                outline: None,
                word_gradient: None,
                decoration_override: None,
            })
            .collect();
        EvaluatedTypography {
            font_family: "Inter".into(),
            font_size: 48.0,
            font_weight: 400.0,
            color: "#ffffff".into(),
            text_align: "center".into(),
            background_color: None,
            background_opacity: 0.0,
            border_radius: 0.0,
            padding: 0.0,
            box_shadow: None,
            stroke: None,
            text_gradient: None,
            glow: None,
            letter_spacing: f64::NAN,
            line_height: f64::NAN,
            font_style: "normal".into(),
            text_transform: "none".into(),
            text_decoration: "none".into(),
            word_spacing: f64::NAN,
            word_break: "normal".into(),
            writing_mode: "horizontal-tb".into(),
            max_width: 0.0,
            stroke_layers: vec![],
            glow_layers: vec![],
            shadow_layers: vec![],
            glyph_shadow_layers: vec![],
            outline_layers: vec![],
            background_gradient: None,
            words,
            layout: LayoutResult {
                version: 0,
                box_width: 0.0,
                box_height: 0.0,
                baseline: 0.0,
                content_bounds: Bounds4 {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 0.0,
                    y1: 0.0,
                },
                pivot: Point2D { x: 0.0, y: 0.0 },
                line_metrics: vec![],
                line_count: 1,
                word_count: n as u32,
                word_behavior: "plain".into(),
                layout_hash: String::new(),
            },
            caption_group_box: None,
            canonical_words: None,
            dynamic: None,
        }
    }

    #[test]
    fn static_clip_stays_none() {
        let mut typo = typo_with_words(2);
        let d = details(serde_json::json!({
            "text": "a b",
            "fontSize": 48.0,
        }));
        evaluate_dynamic(&d, 500.0, 0.0, 1000.0, &mut typo);
        assert!(
            typo.dynamic.is_none(),
            "no animations configured → no dynamic state"
        );
    }

    #[test]
    fn fade_in_progresses_and_settles() {
        let anims = serde_json::json!({
            "animations": { "in": { "name": "fadeIn" } },
            "animDurationMs": 280.0,
        });
        let mut typo = typo_with_words(2);

        evaluate_dynamic(&details(anims.clone()), 140.0, 0.0, 1000.0, &mut typo);
        let mid = typo.dynamic.as_ref().unwrap();
        let expected_mid = impact(variable_motion(0.5, 0.5), 0.5);
        assert!((mid.container_opacity - expected_mid).abs() < 1e-9);
        // Words untouched by per-word entry keep default identity.
        assert!(mid.words.iter().all(|w| w.visible));

        evaluate_dynamic(&details(anims), 9000.0, 0.0, 1000.0, &mut typo);
        let settled = typo.dynamic.as_ref().unwrap();
        assert!(
            (settled.container_opacity - 1.0).abs() < 1e-9,
            "in-phase clamps at 1"
        );
    }

    #[test]
    fn loop_wins_over_out_when_both_configured() {
        // TS priority: in > loop > out. With loop set, out never fires.
        let d = details(serde_json::json!({
            "animations": {
                "loop": { "name": "waveAnimationLoop" },
                "out": { "name": "fadeOut" },
            },
        }));
        let mut typo = typo_with_words(1);
        evaluate_dynamic(&d, 999.0, 0.0, 1000.0, &mut typo); // deep out territory
        let state = typo.dynamic.as_ref().unwrap();
        assert!(
            state.container_opacity == 1.0,
            "wave loop has no opacity; out must NOT have fired (got {})",
            state.container_opacity
        );
        assert_ne!(state.container_translate_y, 0.0, "wave loop must translate");
    }

    #[test]
    fn typewriter_reveal_becomes_per_word_cuts() {
        let d = details(serde_json::json!({
            "animations": { "in": { "name": "typewriter" } },
            "animDurationMs": 280.0,
        }));
        let mut typo = typo_with_words(3);
        // Fully revealed.
        evaluate_dynamic(&d, 5000.0, 0.0, 1000.0, &mut typo);
        let done = typo.dynamic.as_ref().unwrap();
        assert!(done.words.iter().all(|w| w.visible && w.reveal_x.is_none()));

        // Early progress (~0.1 after easings): rightmost words still past the cut.
        evaluate_dynamic(&d, 28.0, 0.0, 1000.0, &mut typo);
        let half = typo.dynamic.as_ref().unwrap();
        assert!(
            half.words.iter().any(|w| !w.visible),
            "at progress ~0.5 some words must be past the cut"
        );
    }

    #[test]
    fn per_word_entry_staggers_later_words() {
        let d = details(serde_json::json!({
            "animatedWordIndices": [0, 1],
            "perWordStaggerMs": 100.0,
            "animDurationMs": 200.0,
            "animations": { "in": { "name": "fadeIn" } },
        }));
        let mut typo = typo_with_words(2);
        evaluate_dynamic(&d, 150.0, 0.0, 4000.0, &mut typo);
        let s = typo.dynamic.as_ref().unwrap();
        // Word 0 finished (progress 1 → opacity 1); word 1 still mid-flight.
        let w0 = s.words[0].opacity;
        let w1 = s.words[1].opacity;
        assert!(w0 > w1, "stagger delays later words ({w0} vs {w1})");
        assert!(w1 < 1.0);
    }

    // ── TXT-023 (N6 investigation): dynamic producer per clip shape ──
    // Characterization of CURRENT behaviour (pins, green before/after any
    // future correction): which shapes make evaluate_dynamic produce
    // Some(state), and are its values identity or active at mid-flight?

    #[test]
    fn txt023_dynamic_corpus_softfocus_present_but_identity() {
        // Applier-shaped corpus name: names present -> no early return,
        // but resolve_gallery("softFocus") is None in every phase, so the
        // state is Some(...) with identity defaults throughout.
        let d = details(serde_json::json!({
            "animations": { "in": { "name": "softFocus" }, "out": null, "loop": null },
            "animDurationMs": 400.0,
        }));
        let mut typo = typo_with_words(2);
        evaluate_dynamic(&d, 100.0, 0.0, 2000.0, &mut typo);
        let s = typo.dynamic.as_ref().expect("dynamic state present for corpus shape");
        assert_eq!(s.container_opacity, 1.0);
        assert_eq!(s.container_scale, 1.0);
        assert_eq!(s.container_translate_x, 0.0);
        assert_eq!(s.container_translate_y, 0.0);
        assert!(s.words.iter().all(|w| w.visible && w.opacity == 1.0 && w.scale == 1.0));
    }

    #[test]
    fn txt023_dynamic_gallery_fadein_active() {
        let d = details(serde_json::json!({
            "animations": { "in": { "name": "fadeIn" }, "out": null, "loop": null },
            "animDurationMs": 400.0,
        }));
        let mut typo = typo_with_words(2);
        evaluate_dynamic(&d, 100.0, 0.0, 2000.0, &mut typo);
        let s = typo.dynamic.as_ref().expect("dynamic state present for gallery shape");
        assert!(
            s.container_opacity < 1.0 && s.container_opacity > 0.0,
            "gallery fadeIn container active mid-flight (got {})",
            s.container_opacity
        );
    }

    #[test]
    fn txt023_dynamic_legacy_shape_stays_none() {
        // Legacy keys only (details.animation): parse_animations reads the
        // animations object exclusively -> early return, dynamic None.
        let d = details(serde_json::json!({
            "animation": "softFocus",
            "animationDuration": 400.0,
        }));
        let mut typo = typo_with_words(2);
        evaluate_dynamic(&d, 100.0, 0.0, 2000.0, &mut typo);
        assert!(typo.dynamic.is_none(), "legacy shape -> no dynamic state");
    }

    #[test]
    fn txt023_dynamic_both_shape_resolvable_active() {
        // animations.in=fadeIn (resolvable) + legacy animation=softFocus:
        // dynamic producer follows the gallery shape only.
        let d = details(serde_json::json!({
            "animations": { "in": { "name": "fadeIn" }, "out": null, "loop": null },
            "animDurationMs": 400.0,
            "animation": "softFocus",
            "animationDuration": 400.0,
        }));
        let mut typo = typo_with_words(2);
        evaluate_dynamic(&d, 100.0, 0.0, 2000.0, &mut typo);
        let s = typo.dynamic.as_ref().expect("dynamic present (both-shape resolvable)");
        assert!(s.container_opacity < 1.0, "both-shape resolvable: gallery dynamic active");
    }

    #[test]
    fn txt023_dynamic_perword_targeted_words_active() {
        let d = details(serde_json::json!({
            "animatedWordIndices": [0, 1],
            "perWordStaggerMs": 100.0,
            "animDurationMs": 200.0,
            "animations": { "in": { "name": "fadeIn" } },
        }));
        let mut typo = typo_with_words(2);
        evaluate_dynamic(&d, 50.0, 0.0, 4000.0, &mut typo);
        let s = typo.dynamic.as_ref().expect("dynamic present (per-word targeted)");
        assert!(s.words[0].opacity < 1.0, "listed word0 mid-flight at t=50 (got {})", s.words[0].opacity);
    }

    #[test]
    fn txt023_dynamic_typewriter_reveal_cuts_present() {
        let d = details(serde_json::json!({
            "animations": { "in": { "name": "typewriter" }, "out": null, "loop": null },
            "animDurationMs": 400.0,
        }));
        let mut typo = typo_with_words(2);
        // t=100/400ms -> wipe progress 0.25: first word partially cut.
        evaluate_dynamic(&d, 100.0, 0.0, 1000.0, &mut typo);
        let s = typo.dynamic.as_ref().expect("dynamic present (typewriter)");
        assert!(
            s.words.iter().any(|w| !w.visible || w.reveal_x.is_some()),
            "typewriter per-word reveal cuts present at mid-flight"
        );
    }
}
