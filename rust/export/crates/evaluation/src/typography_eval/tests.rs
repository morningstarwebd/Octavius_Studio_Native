use super::*;
use crate::HeuristicTextMeasurer;
use ner_snapshot::Clip;
use std::collections::HashMap;

fn clip_with_details(details: HashMap<String, serde_json::Value>) -> Clip {
    empty_clip().with_details(details)
}

#[test]
fn text_transform_uppercase() {
    assert_eq!(apply_text_transform("hello", "uppercase"), "HELLO");
}

#[test]
fn text_transform_capitalize() {
    assert_eq!(apply_text_transform("hello", "capitalize"), "Hello");
}

#[test]
fn parse_word_data_consumes_words_array() {
    let details = serde_json::json!({
        "text": "Hello world",
        "words": [
            {"word": "Hello", "start": 0.0, "end": 500.0, "is_keyword": true},
            {"word": "world", "start": 500.0, "end": 1000.0}
        ]
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let data = parse_word_data(&clip_with_details(map));
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].text, "Hello");
    assert_eq!(data[0].start_ms, Some(0.0));
    assert_eq!(data[0].is_keyword, true);
    assert_eq!(data[1].end_ms, Some(1000.0));
}

#[test]
fn layout_preserves_inter_word_space() {
    // Regression (Round 8 / Fix A): "New Text" must lay out with a real
    // inter-word space advance, not as "New"+"Text" concatenated. The native
    // tokenizer (`split_whitespace`) discards the literal space, so the layout
    // must recover the space-glyph width; otherwise the line width equals the
    // bare sum of word widths and the words render stuck together.
    let details = serde_json::json!({
        "text": "New Text",
        "words": [
            {"word": "New", "start": 0.0, "end": 1000.0},
            {"word": "Text", "start": 0.0, "end": 1000.0}
        ],
        "wordBehavior": {"mode": "plain"},
        "fontSize": 48.0
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let out = layout_with_style_full(
        "New Text",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let words = &out.words;
    assert_eq!(words.len(), 2, "two words laid out");
    let w0 = &words[0];
    let w1 = &words[1];
    // Right edge of "New" to left edge of "Text" must be a positive gap.
    let gap = (w1.x - w1.width / 2.0) - (w0.x + w0.width / 2.0);
    assert!(
        gap > 1.0,
        "inter-word space advance must separate 'New' and 'Text' (got gap={})",
        gap
    );
    // Line width must exceed the bare sum of word widths by the space advance.
    let line_w = out.line_metrics[0].width;
    let bare = w0.width + w1.width;
    assert!(
        line_w > bare + 1.0,
        "line width must include space advance (line={}, bare={})",
        line_w,
        bare
    );
}

#[test]
fn parse_word_data_applies_override_maps() {
    let details = serde_json::json!({
        "text": "Hello world",
        "words": [
            {"word": "Hello", "start": 0.0, "end": 500.0},
            {"word": "world", "start": 500.0, "end": 1000.0}
        ],
        "wordColors": {"0": "#ff0000"},
        "wordOpacities": {"1": 0.5}
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let data = parse_word_data(&clip_with_details(map));
    assert_eq!(data[0].color.as_deref(), Some("#ff0000"));
    assert_eq!(data[1].opacity, Some(0.5));
}

#[test]
fn parse_word_data_falls_back_to_plain_text() {
    let details = serde_json::json!({ "text": "One two three" });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let data = parse_word_data(&clip_with_details(map));
    assert_eq!(data.len(), 3);
    assert_eq!(data[1].text, "two");
}

#[test]
fn parse_style_reads_flat_fields() {
    let details = serde_json::json!({
        "fontFamily": "Inter",
        "fontSize": 48.0,
        "fontWeight": 700.0,
        "color": "#000000",
        "textAlign": "right",
        "letterSpacing": 2.0,
        "lineHeight": 1.5,
        "textTransform": "uppercase",
        "textDecoration": "underline",
        "writingMode": "horizontal-tb",
        "maxWidth": 800.0
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let style = parse_typography_style(&clip_with_details(map), 1920.0);
    assert_eq!(style.font_family, "Inter");
    assert_eq!(style.font_size, 48.0);
    assert_eq!(style.text_transform, "uppercase");
    assert_eq!(style.text_decoration, "underline");
    assert_eq!(style.max_width, 800.0);
    assert_eq!(style.letter_spacing, 2.0);
}

#[test]
fn parse_style_reads_string_font_weight() {
    // The editor serializes fontWeight as a string for some clips.
    let details = serde_json::json!({ "fontWeight": "700" });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let style = parse_typography_style(&clip_with_details(map), 1920.0);
    assert_eq!(style.font_weight, 700.0);
}

#[test]
fn preset_keyword_font_weights_resolve() {
    // Presets and per-word maps carry CSS keyword weights ("bold",
    // "semibold"). Numeric-only parsing silently dropped them, so preset
    // bold exported as Regular while Preview showed bold.
    for (kw, want) in [
        ("bold", 700.0f64),
        ("normal", 400.0),
        ("semibold", 600.0),
        ("black", 900.0),
        ("light", 300.0),
    ] {
        let details = serde_json::json!({ "fontWeight": kw, "text": "x" });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let style = parse_typography_style(&clip_with_details(map), 1920.0);
        assert_eq!(style.font_weight, want, "keyword '{kw}' must resolve");
    }
    // Per-word map + words-array forms too.
    let details = serde_json::json!({
        "text": "a b",
        "wordWeights": { "0": "bold" },
        "words": [ {"word": "a", "start": 0.0, "end": 500.0, "fontWeight": "bold"},
                   {"word": "b", "start": 500.0, "end": 1000.0} ]
    });
    let parsed = parse_word_data(&clip_with_details(
        details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    ));
    assert_eq!(parsed[0].font_weight, Some(700.0));
    let style = parse_typography_style(
        &clip_with_details(
            serde_json::json!({ "text": "a b", "wordWeights": { "1": "semibold" } })
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        1920.0,
    );
    // Style-level stays default; the map is consumed at layout time —
    // just verify the helper path directly:
    assert_eq!(
        crate::text_render_ir::parse_font_weight_value(&serde_json::json!("semibold")),
        Some(600.0)
    );
    let _ = style;
}

#[test]
fn resolve_word_box_reads_snake_case_keys() {
    // The editor sends box properties under snake_case keys
    // (box_color, box_opacity, box_background_enabled, box_padding_y,
    // box_border_width, box_radius_*). Previously only camelCase was read,
    // so the box resolved to default (no color/opacity/padding/radius).
    let details = serde_json::json!({
        "text": "New Text",
        "box_background_enabled": true,
        "box_color": "#f90707",
        "box_opacity": 1.0,
        "box_padding_y": 57.0,
        "box_border_width": 10.0,
        "box_radius_tl": 120.0,
        "box_radius_tr": 0.0,
        "box_radius_br": 120.0,
        "box_radius_bl": 0.0
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!(b.color, [249, 7, 7, 255]);
    assert_eq!(b.opacity, 1.0);
    assert_eq!(b.padding_y, 57.0);
    assert_eq!(b.radius_tl, 120.0);
    assert_eq!(b.radius_br, 120.0);
    assert_eq!(b.radius_tr, 0.0);
    assert_eq!(b.border.as_ref().unwrap().width, 10.0);
}

#[test]
fn missing_corners_fall_back_to_editor_default_8_not_zero() {
    // Regression: a project that sets ONLY boxRadiusTL/boxRadiusBR (the
    // BackgroundSection per-corner sliders write individual keys; shared
    // boxRadius is absent) rendered radius=(120,0,0,120) in native export
    // while Preview showed (120,8,8,120). The renderer was faithful to
    // bad data — the corner resolver dropped missing corners to 0.0 where
    // the editor falls back to its 8px default.
    let details = serde_json::json!({
        "text": "New Text",
        "boxBackgroundEnabled": true,
        "boxColor": "#d54040",
        "boxOpacity": 0.8,
        "boxPaddingX": 16.0,
        "boxPaddingY": 8.0,
        "boxRadiusTL": 120.0,
        "boxRadiusBR": 120.0
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!(b.radius_tl, 120.0, "explicit TL must win");
    assert_eq!(b.radius_br, 120.0, "explicit BR must win");
    assert_eq!(
        b.radius_tr, 8.0,
        "missing TR falls back to editor default 8"
    );
    assert_eq!(
        b.radius_bl, 8.0,
        "missing BL falls back to editor default 8"
    );
}

#[test]
fn unlinked_radius_still_falls_back_to_editor_default_8_for_missing_corners() {
    // boxRadiusLinked=false suppresses the SHARED boxRadius in Preview,
    // but a corner with no explicit value still resolves through the
    // editor chain `?? boxRadius ?? 8` — never to square 0.
    let details = serde_json::json!({
        "text": "New Text",
        "boxBackgroundEnabled": true,
        "boxColor": "#d54040",
        "boxRadiusLinked": false,
        "boxRadiusTL": 120.0,
        "boxRadiusBR": 120.0
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!(b.radius_tr, 8.0);
    assert_eq!(b.radius_bl, 8.0);
}

fn txt016_details_map(v: serde_json::Value) -> HashMap<String, serde_json::Value> {
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, val)| (k.clone(), val.clone()))
        .collect()
}

#[test]
fn txt016_per_word_padding_isolated_from_clip_container() {
    // Quantity C: a per-word entry without padding resolves (8,4) — the
    // clip-level box/container values must NOT inherit into the word pill.
    let map = txt016_details_map(serde_json::json!({
        "text": "Hi",
        "boxBackgroundEnabled": true,
        "boxColor": "#112233",
        "boxPaddingX": 16, "boxPaddingY": 8,
        "containerPaddingX": 22, "containerPaddingY": 12,
        "wordBackgrounds": {"0": {"boxBackgroundEnabled": true}}
    }));
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!((b.padding_x, b.padding_y), (8.0, 4.0));
}

#[test]
fn txt016_per_word_padding_explicit_and_zero() {
    let map = txt016_details_map(serde_json::json!({
        "text": "Hi",
        "boxBackgroundEnabled": true,
        "boxColor": "#112233",
        "wordBackgrounds": {"0": {"boxBackgroundEnabled": true, "boxPaddingX": 3}}
    }));
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!((b.padding_x, b.padding_y), (3.0, 4.0));

    let map = txt016_details_map(serde_json::json!({
        "text": "Hi",
        "boxBackgroundEnabled": true,
        "boxColor": "#112233",
        "wordBackgrounds": {"0": {"boxBackgroundEnabled": true, "boxPaddingX": 0, "boxPaddingY": 0}}
    }));
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!((b.padding_x, b.padding_y), (0.0, 0.0), "explicit zero per-word padding preserved");
}

#[test]
fn txt016_clip_level_plain_default_unified_16_8() {
    // No wordBehavior (plain text), no padding keys: canonical default
    // (16,8) — the old plain (16,16) divergence is removed.
    let map = txt016_details_map(serde_json::json!({
        "text": "Hi",
        "boxBackgroundEnabled": true,
        "boxColor": "#112233"
    }));
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!((b.padding_x, b.padding_y), (16.0, 8.0));
}

#[test]
fn txt016_clip_level_container_and_scalar_fallbacks() {
    let map = txt016_details_map(serde_json::json!({
        "text": "Hi",
        "boxBackgroundEnabled": true,
        "boxColor": "#112233",
        "containerPaddingX": 22, "containerPaddingY": 12
    }));
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!((b.padding_x, b.padding_y), (22.0, 12.0));

    let map = txt016_details_map(serde_json::json!({
        "text": "Hi",
        "boxBackgroundEnabled": true,
        "boxColor": "#112233",
        "padding": 24
    }));
    let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
    assert_eq!((b.padding_x, b.padding_y), (24.0, 8.0));
}

#[test]
fn parse_style_reads_box_shadow_and_stroke() {
    let details = serde_json::json!({
        "boxShadow": {"x": 2.0, "y": 3.0, "blur": 4.0, "color": "#000000"},
        "borderWidth": 2.0,
        "borderColor": "#ff0000"
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let style = parse_typography_style(&clip_with_details(map), 1920.0);
    let bs = style.box_shadow.unwrap();
    assert_eq!(bs.x, 2.0);
    assert_eq!(bs.blur, 4.0);
    let st = style.stroke.unwrap();
    assert_eq!(st.width, 2.0);
    assert_eq!(st.color, [255, 0, 0, 255]);
}

#[test]
fn parse_style_reads_gradient_and_glow() {
    let details = serde_json::json!({
        "textGradient": {"enabled": true, "colorA": "#ffffff", "colorB": "#ff0000", "angle": 45.0},
        "glow": {"enabled": true, "color": "#00ff00", "blur": 10.0, "opacity": 0.8}
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let style = parse_typography_style(&clip_with_details(map), 1920.0);
    let tg = style.text_gradient.unwrap();
    assert_eq!(tg.stops[0].1, [255, 255, 255, 255]);
    assert_eq!(tg.stops[1].1, [255, 0, 0, 255]);
    let glow = style.glow.unwrap();
    assert_eq!(glow.color, [0, 255, 0, 255]);
    assert_eq!(glow.radius, 10.0);
}

#[test]
fn layout_respects_max_width_and_align() {
    let details = serde_json::json!({
        "text": "one two three four five six seven eight nine ten",
        "maxWidth": 300.0,
        "textAlign": "center",
        "textPosition": "center"
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    assert!(!words.is_empty());
    // Multiple lines are produced when wrapping at 300px.
    let ys: Vec<f64> = words.iter().map(|w| w.y).collect();
    assert!(
        ys.windows(2).any(|w| w[0] != w[1]),
        "expected line wrapping"
    );
}

#[test]
fn layout_applies_text_transform() {
    let details = serde_json::json!({
        "text": "hello world",
        "textTransform": "uppercase"
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    assert_eq!(words[0].text, "HELLO");
    assert_eq!(words[1].text, "WORLD");
}

#[test]
fn caption_animation_is_frame_based_and_settles() {
    let details = serde_json::json!({
        "text": "Hello world",
        "animation": "fadeIn",
        "animationDuration": 200.0,
        "perWordStaggerMs": 0.0,
        "words": [
            {"word": "Hello", "start": 0.0, "end": 2000.0},
            {"word": "world", "start": 0.0, "end": 2000.0}
        ]
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    // Mid-entry: opacity partial.
    let mid = layout_with_style(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        100.0,
        30.0,
    );
    assert!(mid[0].anim_opacity < 1.0);
    assert!(mid[0].opacity < 1.0);
    assert!(mid[0].is_active);
    assert!(mid[0].is_appeared);
    // Settled after animation window.
    let settled = layout_with_style(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        1000.0,
        30.0,
    );
    assert_eq!(settled[0].anim_opacity, 1.0);
    assert_eq!(settled[0].opacity, 1.0);
}

// ── TXT-021 (N5 investigation): applier-shaped corpus animations ──
// caption-template-apply.ts writes ONLY the gallery shape
// (animations{in:{name},out:null,loop:null} + animDurationMs) and never
// the legacy animation/animationDuration keys. The routing in
// evaluate_word_animation (builder.rs:713-716) prefers gallery whenever
// the animations object exists; resolve_gallery_animation has no corpus
// names, so applier-shaped corpus animations evaluate STATIC even
// though the template evaluator implements them. These three tests
// isolate routing as the cause (red until a correction is authorised).

fn txt021_layout(details: serde_json::Value, time_ms: f64) -> Vec<crate::types::layout::WordLayout> {
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    clip.display.to = 2000.0;
    let style = parse_typography_style(&clip, 1920.0);
    layout_with_style(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        time_ms,
        30.0,
    )
}

#[test]
fn txt021_applier_shaped_softfocus_animates_repro() {
    // EXPECTED-DESIRED (red until N5 correction): mid-animation at 100ms
    // of a 400ms softFocus entry must be non-static (opacity < 1, blur > 0).
    let mid = txt021_layout(
        serde_json::json!({
            "text": "Hello world",
            "animations": {"in": {"name": "softFocus"}, "out": null, "loop": null},
            "animDurationMs": 400.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        }),
        100.0,
    );
    assert!(
        mid[0].anim_opacity < 1.0,
        "applier-shaped softFocus must animate at t=100ms (got anim_opacity={})",
        mid[0].anim_opacity
    );
    assert!(
        mid[0].anim_blur > 0.0,
        "applier-shaped softFocus must defocus mid-animation (got anim_blur={})",
        mid[0].anim_blur
    );
}

#[test]
fn txt021_legacy_shaped_softfocus_animates_control() {
    // Control: identical animation via the legacy shape reaches the
    // template evaluator and animates — proves evaluator capability.
    let mid = txt021_layout(
        serde_json::json!({
            "text": "Hello world",
            "animation": "softFocus",
            "animationDuration": 400.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        }),
        100.0,
    );
    assert!(mid[0].anim_opacity < 1.0, "legacy softFocus opacity {}", mid[0].anim_opacity);
    assert!(mid[0].anim_blur > 0.0, "legacy softFocus blur {}", mid[0].anim_blur);
}

#[test]
fn txt021_applier_shaped_fadein_animates_via_gallery_control() {
    // Control: applier shape with a GALLERY-known name animates through
    // the gallery branch — proves the applier shape itself is fine.
    let mid = txt021_layout(
        serde_json::json!({
            "text": "Hello world",
            "animations": {"in": {"name": "fadeIn"}, "out": null, "loop": null},
            "animDurationMs": 400.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        }),
        100.0,
    );
    assert!(mid[0].anim_opacity < 1.0, "gallery fadeIn opacity {}", mid[0].anim_opacity);
}

// ── TXT-022 (N5 implementation, Option A): resolvability fallback ──
// Red-first pins written before the builder correction. Expected-fail
// pre-fix: corpus-name applier cases + duration fallbacks via
// animDurationMs. Controls (legacy, gallery fadeIn, both-shape gallery
// wins, settled) must pass before AND after.

fn txt022_applier(name: &str, dur_ms: f64) -> serde_json::Value {
    serde_json::json!({
        "text": "Hello world",
        "animations": {"in": {"name": name}, "out": null, "loop": null},
        "animDurationMs": dur_ms,
        "perWordStaggerMs": 0.0,
        "words": [
            {"word": "Hello", "start": 0.0, "end": 2000.0},
            {"word": "world", "start": 0.0, "end": 2000.0}
        ]
    })
}

#[test]
fn txt022_all_corpus_names_animate_applier_shaped() {
    // Mid-animation (t=100ms of 400ms) expected non-settled channel per
    // name, from the template evaluator constants (word_animation.rs)
    // for corpus names and gallery constants for fadeIn/slideUp.
    let cases: &[(&str, fn(&crate::types::layout::WordLayout) -> bool, &str)] = &[
        ("fadeIn", |w| w.anim_opacity < 1.0, "opacity<1 (gallery)"),
        ("slideUp", |w| w.anim_offset_y != 0.0, "offset_y!=0"),
        ("scalePop", |w| w.anim_scale != 1.0, "scale!=1 (easeOutBack)"),
        ("bounce", |w| w.anim_offset_y != 0.0, "offset_y!=0 (easeOutBounce)"),
        ("pulseGlow", |w| w.anim_opacity < 1.0, "opacity<1"),
        ("wordReveal", |w| w.anim_blur > 0.0, "blur>0"),
        ("karaoke", |w| w.anim_opacity < 1.0, "opacity<1 (0.3 floor)"),
        ("typeIn", |w| w.anim_opacity < 1.0, "opacity<1"),
        ("slideUpImpact", |w| w.anim_offset_y != 0.0, "offset_y!=0 (easeOutBack)"),
        ("staggeredLineReveal", |w| w.anim_offset_x != 0.0, "offset_x!=0"),
        ("softFocus", |w| w.anim_blur > 0.0, "blur>0"),
    ];
    for (name, check, what) in cases {
        let mid = txt021_layout(txt022_applier(name, 400.0), 100.0);
        assert!(
            check(&mid[0]),
            "applier-shaped {name} must be mid-animation ({what}) at t=100ms; \
             got opacity={} scale={} blur={} off=({},{})",
            mid[0].anim_opacity, mid[0].anim_scale, mid[0].anim_blur,
            mid[0].anim_offset_x, mid[0].anim_offset_y
        );
    }
}

#[test]
fn txt022_both_shape_resolvable_gallery_wins() {
    // animations.in=fadeIn (gallery-resolvable) + legacy animation=
    // softFocus: gallery semantics must win (blur hardcodes 0 there;
    // template softFocus would blur>0). Preserves today's precedence.
    let mid = txt021_layout(
        serde_json::json!({
            "text": "Hello world",
            "animations": {"in": {"name": "fadeIn"}, "out": null, "loop": null},
            "animDurationMs": 400.0,
            "animation": "softFocus",
            "animationDuration": 400.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        }),
        100.0,
    );
    assert!(mid[0].anim_opacity < 1.0, "both-shape gallery fadeIn animates");
    assert_eq!(mid[0].anim_blur, 0.0, "gallery branch hardcodes blur 0 (precedence proof)");
}

#[test]
fn txt022_both_shape_unresolvable_uses_in_name_template() {
    // animations.in=softFocus (unresolvable) + legacy animation=scalePop:
    // template fallthrough must use in_name (softFocus -> blur>0), not
    // the legacy kind (scalePop -> scale!=1, blur==0).
    let mid = txt021_layout(
        serde_json::json!({
            "text": "Hello world",
            "animations": {"in": {"name": "softFocus"}, "out": null, "loop": null},
            "animDurationMs": 400.0,
            "animation": "scalePop",
            "animationDuration": 400.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        }),
        100.0,
    );
    assert!(mid[0].anim_blur > 0.0, "in_name template entry softFocus blurs (got {})", mid[0].anim_blur);
}

#[test]
fn txt022_duration_fallback_matrix() {
    // (a) neither duration key: established template default 200ms.
    let neither = txt022_applier("softFocus", 400.0);
    let mut neither = neither.as_object().unwrap().clone();
    neither.remove("animDurationMs");
    let mid = txt021_layout(serde_json::Value::Object(neither.clone()), 100.0);
    assert!(mid[0].anim_blur > 0.0, "default-200 mid blur");
    let late = txt021_layout(serde_json::Value::Object(neither), 300.0);
    assert_eq!(late[0].anim_blur, 0.0, "default-200 settled by t=300");
    assert_eq!(late[0].anim_opacity, 1.0);

    // (b) animDurationMs=400 only: still animating at t=300.
    let late = txt021_layout(txt022_applier("softFocus", 400.0), 300.0);
    assert!(late[0].anim_blur > 0.0, "animDurationMs=400 still mid at t=300 (got {})", late[0].anim_blur);

    // (c) animationDuration=400 only (applier shape, no animDurationMs).
    let mut c = txt022_applier("softFocus", 400.0).as_object().unwrap().clone();
    c.remove("animDurationMs");
    c.insert("animationDuration".into(), serde_json::json!(400.0));
    let late = txt021_layout(serde_json::Value::Object(c), 300.0);
    assert!(late[0].anim_blur > 0.0, "animationDuration=400 still mid at t=300 (got {})", late[0].anim_blur);

    // (d) animDurationMs=0: established template guard settles instantly.
    let zero = txt021_layout(txt022_applier("softFocus", 0.0), 100.0);
    assert_eq!(zero[0].anim_blur, 0.0, "zero duration settles");
    assert_eq!(zero[0].anim_opacity, 1.0);

    // (e) malformed animDurationMs (string): as_f64 None -> default 200.
    let mut e = txt022_applier("softFocus", 400.0).as_object().unwrap().clone();
    e.insert("animDurationMs".into(), serde_json::json!("400"));
    let late = txt021_layout(serde_json::Value::Object(e), 300.0);
    assert_eq!(late[0].anim_blur, 0.0, "malformed duration falls back to 200 (settled by t=300)");

    // (f) negative animDurationMs: progress guard settles.
    let neg = txt021_layout(txt022_applier("softFocus", -100.0), 100.0);
    assert_eq!(neg[0].anim_blur, 0.0, "negative duration settles");
    assert_eq!(neg[0].anim_opacity, 1.0);
}

#[test]
fn txt022_settled_state_unchanged_applier_softfocus() {
    let late = txt021_layout(txt022_applier("softFocus", 400.0), 1500.0);
    assert_eq!(late[0].anim_opacity, 1.0);
    assert_eq!(late[0].anim_blur, 0.0);
    assert_eq!(late[0].anim_scale, 1.0);
}

// ── TXT-023 (N6 investigation): layout producer, per-word-targeted ──

#[test]
fn txt023_layout_perword_targeted_gallery_animates_listed_only() {
    // Producer A (layout anim_*) for a per-word-targeted gallery config:
    // listed word animates mid-flight, unlisted word stays static
    // (builder.rs evaluate_gallery_word targeting branch). Paired with
    // txt023_dynamic_perword_targeted_words_active (producer B active on
    // the same listed words) this proves both producers fire on listed
    // words — the per-word double-fold shape.
    let mid = txt021_layout(
        serde_json::json!({
            "text": "Hello world",
            "animations": {"in": {"name": "fadeIn"}, "out": null, "loop": null},
            "animDurationMs": 200.0,
            "perWordStaggerMs": 100.0,
            "animatedWordIndices": [0],
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        }),
        50.0,
    );
    assert!(mid[0].anim_opacity < 1.0, "listed word0 animates via layout (got {})", mid[0].anim_opacity);
    assert_eq!(mid[1].anim_opacity, 1.0, "unlisted word1 static via layout");
}

#[test]
fn caption_word_behavior_resolves_color_and_opacity() {
    let details = serde_json::json!({
        "text": "Hello world",
        "words": [
            {"word": "Hello", "start": 0.0, "end": 1000.0, "is_keyword": true},
            {"word": "world", "start": 1000.0, "end": 2000.0}
        ],
        "wordBehavior": {"mode": "currentWord", "activeWordColor": "#00ff00"},
        "activeColor": "#ff0000",
        "appearedColor": "#888888",
        "color": "#ffffff"
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    // Word 0 is active at t=500ms → activeColor.
    let words = layout_with_style(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        500.0,
        30.0,
    );
    assert_eq!(words[0].color, "#00ff00");
    assert_eq!(words[0].opacity, 1.0);
    // Word 1 not yet appeared → inactive opacity.
    assert_eq!(words[1].color, "#ffffff");
}

#[test]
fn box_model_resolves_word_box_from_flat_keys() {
    let details = serde_json::json!({
        "text": "Hello world",
        "boxBackgroundEnabled": true,
        "boxColor": "#ff0000",
        "boxOpacity": 0.5,
        "boxPaddingX": 6.0,
        "boxPaddingY": 4.0,
        "boxRadius": 8.0,
        "boxBorderWidth": 2.0,
        "boxBorderColor": "#00ff00",
        "boxBlur": 3.0,
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let wb = words.words[0].word_box.as_ref().expect("word box resolved");
    assert_eq!(wb.color, [255, 0, 0, 255]);
    assert_eq!(wb.opacity, 0.5);
    assert_eq!(wb.padding_x, 6.0);
    assert_eq!(wb.padding_y, 4.0);
    // radiusLinked defaults true → all corners follow boxRadius.
    assert_eq!(wb.radius_tl, 8.0);
    assert_eq!(wb.radius_br, 8.0);
    assert_eq!(wb.blur, 3.0);
    let border = wb.border.as_ref().expect("border");
    assert_eq!(border.width, 2.0);
    assert_eq!(border.color, [0, 255, 0, 255]);
}

#[test]
fn box_style_glass_and_gradient_consume_fill_type() {
    let details = serde_json::json!({
        "text": "Hello world",
        "boxBackgroundEnabled": true,
        "boxStyle": "glass",
        "boxColor": "#ff0000",
        "boxOpacity": 0.8,
        "boxPaddingX": 6.0,
        "boxPaddingY": 4.0,
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let wb = words.words[0].word_box.as_ref().expect("word box resolved");
    // glass forces a white pill at opacity x 0.15.
    assert_eq!(wb.color, [255, 255, 255, 255]);
    assert!((wb.opacity - 0.8 * 0.15).abs() < 1e-9);
    assert!(wb.gradient.is_none());

    let details = serde_json::json!({
        "text": "Hello world",
        "boxBackgroundEnabled": true,
        "boxStyle": "gradient",
        "boxGradientColorA": "#ff0000",
        "boxGradientColorB": "#0000ff",
        "boxGradientAngle": 45.0,
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let wb = words.words[0].word_box.as_ref().expect("word box resolved");
    let g = wb.gradient.as_ref().expect("gradient via boxStyle");
    assert_eq!(g.color_a, "#ff0000");
    assert_eq!(g.color_b, "#0000ff");
    assert_eq!(g.angle, 45.0);
}

#[test]
fn container_padding_and_backdrop_blur_fall_back_from_legacy_keys() {
    let details = serde_json::json!({
        "text": "Hello world",
        "boxBackgroundEnabled": true,
        "containerPaddingX": 12.0,
        "containerPaddingY": 8.0,
        "backdropBlur": 6.0,
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let wb = words.words[0].word_box.as_ref().expect("word box resolved");
    assert_eq!(wb.padding_x, 12.0);
    assert_eq!(wb.padding_y, 8.0);
    assert_eq!(wb.blur, 6.0);
    // canonicalWord.blur falls back to backdropBlur too.
    assert_eq!(words.words[0].blur, 6.0);
    // Flat style padding prefers the explicit key over containerPaddingX.
    assert_eq!(style.padding, 12.0);
}

#[test]
fn per_word_box_overrides_clip_box() {
    let details = serde_json::json!({
        "text": "Hello world",
        "boxBackgroundEnabled": true,
        "boxColor": "#ffffff",
        "wordBoxes": {
            "0": {"boxBackgroundEnabled": true, "boxColor": "#ff0000", "boxPaddingX": 10.0, "boxRadius": 4.0, "boxBorderWidth": 1.0}
        }
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let wb0 = words.words[0].word_box.as_ref().expect("word 0 box");
    assert_eq!(wb0.color, [255, 0, 0, 255]);
    assert_eq!(wb0.padding_x, 10.0);
    assert_eq!(wb0.radius_tl, 4.0);
    let wb1 = words.words[1]
        .word_box
        .as_ref()
        .expect("word 1 inherits clip box");
    assert_eq!(wb1.color, [255, 255, 255, 255]);
}

#[test]
fn per_word_maps_land_on_word_layout() {
    let details = serde_json::json!({
        "text": "alpha beta gamma",
        "wordRotations": {"0": 15.0},
        "wordScales": {"1": 1.5},
        "wordXs": {"2": 7.0},
        "wordYs": {"2": -3.0},
        "wordBlurAmount": {"2": 4.0},
        "wordFontStyles": {"0": "italic"},
        "wordDecorations": {"1": "underline line-through"},
        "wordTextTransforms": {"1": "uppercase"},
        "wordShadows": {"0": {"x": 1.0, "y": 2.0, "blur": 3.0, "color": "#111111"}},
        "wordGlows": {"1": {"color": "#00ff00", "blur": 9.0, "opacity": 0.7}},
        "wordStrokes": {"2": {"width": 3.0, "color": "#0000ff"}},
        "wordGradients": {"0": {"type": "linear", "angle": 45.0, "colorA": "#ff0000", "colorB": "#00ff00"}},
        "wordBackgrounds": {"0": "#222222"},
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let out = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let words = out.words;
    assert_eq!(words[0].rotation, 15.0);
    assert_eq!(words[0].font_style, "italic");
    assert_eq!(words[1].scale, 1.5);
    assert_eq!(words[1].text, "BETA");
    assert!(words[1].underline);
    assert!(words[1].strikethrough);
    assert_eq!(words[2].offset_x, 7.0);
    assert_eq!(words[2].offset_y, -3.0);
    assert_eq!(words[2].blur, 4.0);
    let sh = words[0].word_shadow.as_ref().expect("shadow");
    assert_eq!(sh.blur, 3.0);
    assert_eq!(sh.color, [17, 17, 17, 255]);
    let gl = words[1].word_glow.as_ref().expect("glow");
    assert_eq!(gl.radius, 9.0);
    let st = words[2].word_stroke.as_ref().expect("stroke");
    assert_eq!(st.width, 3.0);
    assert_eq!(st.color, [0, 0, 255, 255]);
    let gr = words[0].word_gradient.as_ref().expect("gradient");
    assert_eq!(gr.angle, 45.0);
    assert_eq!(gr.stops.len(), 2);
    assert_eq!(
        words[0].background_color_override.as_deref(),
        Some("#222222")
    );
}

#[test]
fn bodoni_radiance_details_land_on_words() {
    // Mirrors buildTemplateDetailsPatch(ocx-cap-bodoni-radiance) for a caption whose
    // first three words are power words (TS contract:
    // tests/bodoni-radiance-template.test.ts). Power words must land as Anton
    // uppercase at 133px with the 3-stop vertical gradient; the remaining
    // word keeps the Libre Bodoni lowercase base.
    let details = serde_json::json!({
        "text": "debug sessions drag on",
        "fontFamily": "Libre Bodoni",
        "fontWeight": 400,
        "fontSize": 105,
        "textTransform": "lowercase",
        "color": "#FFFFFF",
        "wordFontFamilies": {"0": "Anton", "1": "Anton", "2": "Anton"},
        "wordSizes": {"0": 133, "1": 133, "2": 133},
        "wordTextTransforms": {"0": "uppercase", "1": "uppercase", "2": "uppercase"},
        "wordGradients": {"1": {"type": "linear", "angle": 180.0, "stops": [
            {"color": "#FFEC00", "position": 0.0},
            {"color": "#FF8400", "position": 0.434},
            {"color": "#C14000", "position": 1.0}
        ]}},
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let out = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let words = out.words;
    assert_eq!(words[0].text, "DEBUG");
    // The layout builder resolves per-word overrides into the word's
    // effective font_family/font_size (override fields stay None here).
    assert_eq!(words[0].font_family, "Anton");
    assert_eq!(words[0].font_size, 133.0);
    assert_eq!(words[3].text, "on");
    assert_eq!(words[3].font_family, "Libre Bodoni");
    assert_eq!(words[3].font_size, 105.0);
    let gr = words[1].word_gradient.as_ref().expect("gradient");
    assert_eq!(gr.angle, 180.0);
    assert_eq!(gr.stops.len(), 3);
    assert_eq!(gr.stops[0].1, [255, 236, 0, 255]);
    assert_eq!(gr.stops[1].1, [255, 132, 0, 255]);
    assert_eq!(gr.stops[2].1, [193, 64, 0, 255]);
}

#[test]
fn style_decoration_is_not_frozen_into_word_flags() {
    // Regression (Phase 1a contract): the style-level textDecoration must
    // NOT be stamped into per-word explicit-decoration state. The renderer
    // consolidates the style line only when every word's
    // `decoration_override` is None — style-inherited state lives solely
    // in `typography.text_decoration`. The old evaluator collapsed both
    // into `word.underline`, making the renderer's consolidation gate
    // unsatisfiable in production (segmented per-word underlines).
    let details = serde_json::json!({
        "text": "alpha beta gamma",
        "textDecoration": "underline",
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    assert_eq!(style.text_decoration, "underline");
    let out = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    assert!(style.text_decoration.contains("underline"));
    for w in &out.words {
        assert!(
            w.decoration_override.is_none(),
            "word {} must not carry an explicit decoration override",
            w.index
        );
    }

    // Explicit per-word decoration still lands on that word only.
    let details = serde_json::json!({
        "text": "alpha beta gamma",
        "wordDecorations": {"1": "underline line-through"},
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let clip = clip_with_details(map);
    let style = parse_typography_style(&clip, 1920.0);
    let out = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    assert_eq!(
        out.words[1].decoration_override.as_deref(),
        Some("underline line-through")
    );
    assert!(out.words[0].decoration_override.is_none());
    assert!(out.words[2].decoration_override.is_none());
}

#[test]
fn per_word_effect_maps_accept_layer_arrays() {
    // The subtitle panel writes per-word effects as LAYER ARRAYS
    // (Record<number, Layer[]>). The parser previously required a bare
    // object, so arrays hit `as_object()` → None and the override was
    // silently dropped. Arrays must resolve to their first layer, with
    // glow radius following Preview semantics blur*intensity+spread.
    let details = serde_json::json!({
        "text": "alpha beta gamma",
        "wordGlows": {"0": [{"color": "#ffff00", "blur": 10.0, "intensity": 1.5, "spread": 2.0, "opacity": 0.9}]},
        "wordShadows": {"1": [{"x": 3.0, "y": 4.0, "blur": 5.0, "color": "#010203", "opacity": 0.8}]},
        "wordStrokes": {"2": [{"width": 4.0, "color": "#112233", "opacity": 0.5}]},
        "wordOutlines": {"2": [{"width": 6.0, "color": "#445566"}]}
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let out = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    let words = out.words;

    let gl = words[0].word_glow.as_ref().expect("array glow must land");
    assert_eq!(gl.amount, 0.9);
    // Preview caption DOM (caption-word-renderer.tsx:533-544) clamps the
    // radius to 14 BEFORE intensity, then spread widens the shared radius:
    // min(10,14)*1.5 + 2 = 17.
    assert_eq!(gl.radius, 17.0, "radius = min(blur,14)*intensity + spread");
    assert_eq!(gl.color, [255, 255, 0, 255]);

    let sh = words[1]
        .word_shadow
        .as_ref()
        .expect("array shadow must land");
    assert_eq!(sh.x, 3.0);
    assert_eq!(sh.blur, 5.0);

    let st = words[2]
        .word_stroke
        .as_ref()
        .expect("array stroke must land");
    assert_eq!(st.width, 4.0);
    let ol = words[2].outline.as_ref().expect("array outline must land");
    assert_eq!(ol.width, 6.0);
}

#[test]
fn untimed_caption_words_keep_base_color_not_active_yellow() {
    // Regression: caption clips WITHOUT a `words` timing array (typed or
    // phrase-level captions) split into untimed words. The old
    // `unwrap_or(0.0)..unwrap_or(f64::MAX)` marked every word permanently
    // active, so the plain-mode ladder painted them all in activeColor
    // (#FFD700) — "white in preview, yellow on export". Untimed words
    // must resolve to the clip fill color like Preview's plain-text
    // fallback (caption.tsx → calculateTextStyles).
    let details = serde_json::json!({
        "text": "alpha beta",
        "color": "#ffffff",
        "wordBehavior": { "mode": "plain" }
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        1500.0,
        30.0,
    )
    .words;
    for w in &words {
        assert_eq!(
            crate::text_renderer::parse_color(&w.color),
            Some([255, 255, 255, 255]),
            "untimed word must keep the base fill, got {}",
            w.color
        );
    }

    // Timed words still follow the karaoke ladder: the active window
    // resolves activeColor.
    let timed = serde_json::json!({
        "text": "alpha beta",
        "color": "#ffffff",
        "words": [
            {"word": "alpha", "start": 0.0, "end": 1000.0},
            {"word": "beta", "start": 1000.0, "end": 2000.0}
        ],
        "wordBehavior": { "mode": "plain" }
    });
    let map = timed
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        500.0,
        30.0,
    )
    .words;
    assert_eq!(
        crate::text_renderer::parse_color(&words[0].color),
        Some([255, 215, 0, 255]),
        "active timed word keeps the karaoke ladder"
    );
}

#[test]
fn caption_inter_word_gap_is_space_advance_plus_word_spacing() {
    // Parity with the TS canonical evaluator (caption-word-evaluator.ts:890):
    // the inter-word gap is the natural space-glyph width
    // (HeuristicTextMeasurer: fontSize * 0.6) plus configured wordSpacing.
    // This is the model the canonical goldens are generated with.
    let mk = |ws: f64| {
        let mut d = serde_json::Map::new();
        d.insert("text".into(), serde_json::json!("alpha beta"));
        d.insert("fontSize".into(), serde_json::json!(48.0));
        if ws > 0.0 {
            d.insert("wordSpacing".into(), serde_json::json!(format!("{ws}px")));
        }
        let mut clip = clip_with_details(d.into_iter().collect());
        clip.clip_type = ner_snapshot::ClipType::Caption;
        clip
    };
    let eval = |clip: &Clip| {
        let style = parse_typography_style(clip, 1920.0);
        layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        )
        .words
    };

    // Default: space-glyph advance (48 * 0.6 = 28.8px) between word boxes.
    let words = eval(&mk(0.0));
    let delta = (words[1].x - words[1].width * 0.5) - (words[0].x + words[0].width * 0.5);
    assert!(
        (delta - 28.8).abs() < 0.01,
        "gap must be fontSize*0.6, got {delta}"
    );

    // wordSpacing set: added on top of the space-glyph advance.
    let words = eval(&mk(10.0));
    let delta = (words[1].x - words[1].width * 0.5) - (words[0].x + words[0].width * 0.5);
    assert!(
        (delta - 38.8).abs() < 0.01,
        "gap must be fontSize*0.6 + wordSpacing, got {delta}"
    );
}

#[test]
fn inter_word_gap_uses_real_space_advance_with_font_store_measurer() {
    // Phase 1F regression: with a real FontStore measurer the inter-word gap
    // equals the actual space glyph advance (not the 0.6em heuristic 28.8px).
    use crate::text_renderer::{bundled_font_faces, FontStore};
    use crate::types::TextMeasurer as _;
    let mut store = FontStore::new();
    for f in bundled_font_faces("Inter").unwrap() {
        store.load_font("Inter", f.weight, f.style, f.bytes.to_vec());
    }
    let mut d = serde_json::Map::new();
    d.insert("text".into(), serde_json::json!("alpha beta"));
    d.insert("fontSize".into(), serde_json::json!(48.0));
    d.insert("fontFamily".into(), serde_json::json!("Inter"));
    d.insert("fontWeight".into(), serde_json::json!(400));
    let mut clip = clip_with_details(d.into_iter().collect());
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full("", &style, 1920.0, 1080.0, &clip, &store, 0.0, 30.0).words;
    assert_eq!(words.len(), 2);
    let delta = (words[1].x - words[1].width * 0.5) - (words[0].x + words[0].width * 0.5);
    let space_advance = store.measure(" ", 48.0, 400, "Inter");
    assert!(
        (delta - space_advance).abs() < 0.5,
        "gap must equal real space advance {space_advance}, got {delta}"
    );
    assert!(delta < 20.0, "real Inter space advance must stay below heuristic 28.8, got {delta}");
}

#[test]
fn per_word_letter_spacing_expands_measured_width() {
    let details = serde_json::json!({
        "text": "alpha beta",
        "wordLetterSpacings": {"0": 10.0}
    });
    let map = details
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut clip = clip_with_details(map);
    clip.clip_type = ner_snapshot::ClipType::Caption;
    let style = parse_typography_style(&clip, 1920.0);
    let words = layout_with_style_full(
        "",
        &style,
        1920.0,
        1080.0,
        &clip,
        &HeuristicTextMeasurer,
        0.0,
        30.0,
    );
    // "alpha" has 5 glyphs × 10px spacing added.
    let w0 = words.words[0].width;
    let w1 = words.words[1].width;
    assert!(
        (w0 - w1).abs() > 40.0,
        "letter-spaced word is wider by 5×10px"
    );
}

#[test]
fn text_preset_suite_resolves() {
    // Mirrors video-editor/src/features/editor/control-item/floating-controls/text-preset-picker.tsx TEXT_PRESETS.
    let presets: Vec<serde_json::Value> = serde_json::json!([
            {"backgroundColor":"#000","color":"#fff","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"#fff","color":"#000","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"borderWidth":12,"borderColor":"#000","borderRadius":0,"backgroundColor":"transparent","color":"#fff"},
            {"borderWidth":12,"borderColor":"#fff","borderRadius":0,"backgroundColor":"transparent","color":"#000"},
            {"backgroundColor":"#8120fd","color":"#fff","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"#ffde00","color":"#000","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"transparent","color":"#6eb5d6","borderRadius":10,"borderWidth":12,"borderColor":"#0f1fac","boxShadow":{"color":"#0f1fac","x":-12,"y":12,"blur":0}},
            {"backgroundColor":"transparent","color":"#fff","borderRadius":10,"borderWidth":12,"borderColor":"#000","boxShadow":{"color":"#000","x":-12,"y":12,"blur":0}},
            {"backgroundColor":"#000","color":"#6af1af","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"transparent","color":"#fff","borderRadius":10,"borderWidth":12,"borderColor":"#dd4882","boxShadow":{"color":"#dd4882","x":0,"y":0,"blur":100}},
            {"backgroundColor":"transparent","color":"#000000","borderRadius":10,"borderWidth":0,"borderColor":"transparent","boxShadow":{"color":"#5ed869","x":8,"y":8,"blur":0}},
            {"backgroundColor":"transparent","color":"#f5be36","borderRadius":10,"borderWidth":0,"borderColor":"transparent","boxShadow":{"color":"#b12019","x":8,"y":8,"blur":0}},
            {"backgroundColor":"transparent","color":"#eed955","borderRadius":10,"borderWidth":12,"borderColor":"#000000"},
            {"backgroundColor":"transparent","color":"#5ba2eb","borderRadius":10,"borderWidth":12,"borderColor":"#ffffff"}
        ]).as_array().unwrap().clone();

    for preset in &presets {
        let obj = preset.as_object().unwrap();
        let mut details = HashMap::new();
        details.insert("text".to_string(), serde_json::json!("Hello"));
        for (k, v) in obj {
            details.insert(k.clone(), v.clone());
        }
        let clip = clip_with_details(details);
        let style = parse_typography_style(&clip, 1920.0);
        // Every preset key must be consumed by the resolver.
        for (k, v) in obj {
            match k.as_str() {
                // A transparent legacy backgroundColor means "no
                // background" (removal state) — it must resolve to None,
                // not to a transparent paint.
                "backgroundColor" => {
                    let v = v.as_str().unwrap();
                    if v.eq_ignore_ascii_case("transparent") {
                        assert_eq!(style.background_color, None);
                    } else {
                        assert_eq!(style.background_color.as_deref(), Some(v));
                    }
                }
                "color" => assert_eq!(style.color, *v.as_str().unwrap()),
                "borderRadius" => {
                    assert!((style.border_radius - v.as_f64().unwrap()).abs() < 1e-9)
                }
                "borderWidth" => {
                    let bw = v.as_f64().unwrap();
                    let stroke = style.stroke_layers.first().map(|s| s.width);
                    if bw > 0.0 {
                        assert_eq!(
                            stroke,
                            Some(bw),
                            "borderWidth {} must produce a stroke layer",
                            bw
                        );
                    }
                }
                "borderColor" => {
                    if let Some(layer) = style.stroke_layers.first() {
                        assert_eq!(layer.color, parse_css_color(v.as_str().unwrap()));
                    }
                }
                "boxShadow" => {
                    let shadow = style.shadow_layers.first();
                    assert!(shadow.is_some(), "boxShadow must produce a shadow layer");
                }
                _ => {}
            }
        }
    }
}

// TEXT-001(a): infer_clip_font must not be last-match-wins over project.fonts.
#[test]
fn infer_clip_font_is_order_independent_for_bare_family() {
	use ner_snapshot::ProjectState;
	fn font(ps: &str) -> ner_protocol::snapshot::Font {
		ner_protocol::snapshot::Font {
			name: ps.trim_end_matches(|c: char| c.is_ascii_digit()).to_string(),
			post_script_name: ps.to_string(),
			url: None,
		}
	}
	fn project(fonts: Vec<ner_protocol::snapshot::Font>) -> ProjectState {
		ProjectState {
			width: 320,
			height: 180,
			fps: 30.0,
			duration_ms: 1000.0,
			background: ner_protocol::snapshot::Background {
				bg_type: "color".to_string(),
				value: "#000000".to_string(),
			},
			tracks: vec![],
			clips: vec![],
			transitions: vec![],
			keyframe_tracks: HashMap::new(),
			fonts,
			global_grading: ner_protocol::snapshot::GlobalGrading {
				enabled: false,
				params: HashMap::new(),
			},
			total_frames: 31,
		}
	}
	let regular = font("Roboto-Regular");
	let black_italic = font("Roboto-BlackItalic");
	for fonts in [vec![regular.clone(), black_italic.clone()], vec![black_italic, regular]] {
		let p = project(fonts);
		// Bare family (no explicit weight/style): the regular 400 face must
		// win over BlackItalic regardless of registry order.
		let clip = clip_with_details(serde_json::json!({ "fontFamily": "Roboto" })
			.as_object().unwrap().clone().into_iter().collect());
		assert_eq!(
			infer_clip_font(&p, &clip),
			Some((400, "regular".to_string()))
		);
		// Explicit italic request (any casing) selects the italic face.
		let clip_i = clip_with_details(serde_json::json!({ "fontFamily": "Roboto", "fontStyle": "Italic" })
			.as_object().unwrap().clone().into_iter().collect());
		assert_eq!(
			infer_clip_font(&p, &clip_i),
			Some((900, "italic".to_string()))
		);
	}
	// Unknown family resolves to None, never a neighbour's face.
	let p = project(vec![font("Roboto-Regular")]);
	let clip = clip_with_details(serde_json::json!({ "fontFamily": "MissingFamily" })
		.as_object().unwrap().clone().into_iter().collect());
	assert_eq!(infer_clip_font(&p, &clip), None);
}
