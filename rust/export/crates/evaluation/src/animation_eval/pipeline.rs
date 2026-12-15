//! Gallery animation evaluation pipeline.

use super::config::*;
use super::styles::*;
use crate::types::AnimationKind;

/// Whether the gallery animation targets individual words (non-empty
/// `animatedWordIndices`). When false, the whole text block animates.
pub fn gallery_per_word_targeted(g: &GalleryAnimation) -> bool {
    !g.animated_word_indices.is_empty()
}

/// TXT-024 (N6): the ONE routing decision shared by Producer A (layout
/// `anim_*`, typography_eval builder) and the Producer-B gate in
/// clip_eval. Built only on the two existing resolvers — no new tables:
/// `resolve_gallery_animation` (Producer A's table) decides consumption;
/// `resolve_gallery` (Producer B's Mode table) decides the channel-gap
/// exceptions. Equivalence is pinned by enumeration tests in tests.rs.
#[derive(Debug, Clone, PartialEq)]
pub enum GalleryRoute {
    /// Producer A consumed the gallery config; Producer B would fold the
    /// same animation a second time — clip_eval must skip it.
    GallerySkipDynamic,
    /// Producer A consumed the gallery config, but Producer B carries
    /// channel-gap behaviour A cannot express (typewriter reveal cuts,
    /// flip/flipEntry degraded fade + warning) — keep Producer B.
    GalleryKeepDynamic,
    /// Producer A fell through to the template evaluator (TXT-022);
    /// `Some(entry)` is the in_name entry override when present.
    TemplateFallback(Option<String>),
}

pub fn gallery_route(config: &AnimationConfig) -> GalleryRoute {
    use crate::typography::animation::gallery::{resolve_gallery, Mode};

    let Some(gallery) = &config.gallery else {
        return GalleryRoute::TemplateFallback(None);
    };
    let resolvable = [&gallery.in_name, &gallery.out_name, &gallery.loop_name]
        .into_iter()
        .any(|n| {
            n.as_deref()
                .map(|s| !s.is_empty() && resolve_gallery_animation(s).is_some())
                .unwrap_or(false)
        });
    let exception = [&gallery.in_name, &gallery.out_name, &gallery.loop_name]
        .into_iter()
        .any(|n| {
            n.as_deref()
                .and_then(resolve_gallery)
                .map(|m| matches!(m, Mode::Typewriter | Mode::FlipEntry | Mode::Flip))
                .unwrap_or(false)
        });
    if gallery_per_word_targeted(gallery) || resolvable {
        if exception {
            GalleryRoute::GalleryKeepDynamic
        } else {
            GalleryRoute::GallerySkipDynamic
        }
    } else {
        GalleryRoute::TemplateFallback(
            gallery.in_name.clone().filter(|s| !s.is_empty()),
        )
    }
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
