use super::*;
use crate::types::AnimationKind;
use ner_protocol::snapshot::TimeRange;
use ner_snapshot::{Clip, ClipType};
use std::collections::HashMap;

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
        (compute_frame_based_style("spin", 0.25, false, 0.5, 0.5).rotation_deg - 90.0).abs() < 1e-9
    );
    assert!(
        (compute_frame_based_style("spin", 0.5, false, 0.5, 0.5).rotation_deg - 180.0).abs() < 1e-9
    );
    assert!(
        (compute_frame_based_style("spin", 1.0, false, 0.5, 0.5).rotation_deg - 360.0).abs() < 1e-9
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

// ── TXT-024 (N6 implementation): shared gallery_route equivalence ──
// Oracle replicated in-test from the two EXISTING resolvers:
//   Producer A consumed gallery  <=> targeted || any phase name
//   resolve_gallery_animation resolves (builder.rs TXT-022 predicate).
//   Exception (keep Producer B) <=> any phase name resolves via
//   resolve_gallery to Mode::Typewriter|FlipEntry|Flip (channel gaps).
// Enumeration covers both resolver tables + corpus names + edge slots.

fn txt024_expected_route(config: &AnimationConfig) -> GalleryRoute {
    use crate::typography::animation::gallery::{resolve_gallery, Mode};
    match &config.gallery {
        None => GalleryRoute::TemplateFallback(None),
        Some(g) => {
            let a_resolves = [&g.in_name, &g.out_name, &g.loop_name]
                .into_iter()
                .any(|n| {
                    n.as_deref()
                        .map(|s| !s.is_empty() && resolve_gallery_animation(s).is_some())
                        .unwrap_or(false)
                });
            let exception = [&g.in_name, &g.out_name, &g.loop_name]
                .into_iter()
                .any(|n| {
                    n.as_deref()
                        .and_then(resolve_gallery)
                        .map(|m| matches!(m, Mode::Typewriter | Mode::FlipEntry | Mode::Flip))
                        .unwrap_or(false)
                });
            if gallery_per_word_targeted(g) || a_resolves {
                if exception {
                    GalleryRoute::GalleryKeepDynamic
                } else {
                    GalleryRoute::GallerySkipDynamic
                }
            } else {
                GalleryRoute::TemplateFallback(
                    g.in_name.clone().filter(|s| !s.is_empty()),
                )
            }
        }
    }
}

fn txt024_config(details: serde_json::Value) -> AnimationConfig {
    AnimationConfig::from_clip(&clip_with_details(details))
}

#[test]
fn txt024_gallery_route_equivalence_enumeration() {
    let names = [
        // Producer-A table (styles.rs resolve_gallery_animation, 32 keys)
        "fadeIn", "slideUp", "slideDown", "slideLeft", "slideRight", "popUp",
        "popDown", "zoomIn", "zoomOut", "typewriter", "rotation", "flipEntry",
        "spin", "flip", "fadeOut", "scaleIn", "scaleOut", "slideInRight",
        "slideOutRight", "slideInLeft", "slideOutLeft", "slideInTop",
        "slideOutTop", "slideInBottom", "slideOutBottom", "typeWriterIn",
        "typeWriterOut", "popIn", "popOut", "rotateIn", "rotateOut", "flipIn",
        "flipOut",
        // Producer-B-only loop/shake names (A unresolved -> template fallback)
        "pulseAnimationLoop", "waveAnimationLoop", "heartbeatAnimationLoop",
        "shakeHorizontalIn", "shakeHorizontalOut", "shakeVerticalIn",
        "shakeVerticalOut",
        // Corpus/template names (A unresolved -> template fallback)
        "none", "scalePop", "bounce", "pulseGlow", "wordReveal", "karaoke",
        "typeIn", "slideUpImpact", "staggeredLineReveal", "softFocus",
        // Edge values
        "", "bogusName",
    ];
    for name in names {
        for targeted in [false, true] {
            let mut details = serde_json::json!({
                "animations": {"in": {"name": name}, "out": null, "loop": null},
                "animDurationMs": 400.0,
            });
            if targeted {
                details
                    .as_object_mut()
                    .unwrap()
                    .insert("animatedWordIndices".into(), serde_json::json!([0]));
            }
            let config = txt024_config(details);
            assert_eq!(
                gallery_route(&config),
                txt024_expected_route(&config),
                "route mismatch for name={name:?} targeted={targeted}"
            );
        }
    }
}

#[test]
fn txt024_gallery_route_phase_slots() {
    // Loop-slot-only resolvable name still counts as consumed.
    let config = txt024_config(serde_json::json!({
        "animations": {"in": null, "out": null, "loop": {"name": "spin"}},
    }));
    assert_eq!(gallery_route(&config), GalleryRoute::GallerySkipDynamic);

    // Corpus in + resolvable loop: consumed via loop slot.
    let config = txt024_config(serde_json::json!({
        "animations": {"in": {"name": "softFocus"}, "out": null, "loop": {"name": "spin"}},
    }));
    assert_eq!(gallery_route(&config), GalleryRoute::GallerySkipDynamic);

    // Typewriter in any slot triggers the keep-dynamic exception.
    let config = txt024_config(serde_json::json!({
        "animations": {"in": {"name": "typewriter"}, "out": {"name": "fadeIn"}, "loop": null},
    }));
    assert_eq!(gallery_route(&config), GalleryRoute::GalleryKeepDynamic);

    // All-null animations object: template fallback with no entry override.
    let config = txt024_config(serde_json::json!({
        "animations": {"in": null, "out": null, "loop": null},
    }));
    assert_eq!(gallery_route(&config), GalleryRoute::TemplateFallback(None));

    // No animations object at all: template fallback, no entry override.
    let config = txt024_config(serde_json::json!({"animation": "softFocus"}));
    assert_eq!(gallery_route(&config), GalleryRoute::TemplateFallback(None));
}
