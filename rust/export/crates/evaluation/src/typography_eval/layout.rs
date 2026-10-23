use std::collections::HashMap;

use ner_protocol::snapshot::TimeRange;
use ner_snapshot::Clip;

use crate::animation_eval::{self, AnimationConfig, GalleryAnimation};
use crate::types::*;
use crate::word_animation;
use crate::word_resolve;
use super::*;

pub fn layout_caption(
    text: &str,
    font_size: f64,
    align: &str,
    canvas_width: f64,
    canvas_height: f64,
) -> Vec<WordLayout> {
    let style = TypographyStyle {
        font_family: "Arial".to_string(),
        font_size,
        font_weight: 400.0,
        color: "#ffffff".to_string(),
        text_align: align.to_string(),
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
        font_style: "normal".to_string(),
        text_transform: "none".to_string(),
        text_decoration: "none".to_string(),
        word_spacing: f64::NAN,
        word_break: "normal".to_string(),
        writing_mode: "horizontal-tb".to_string(),
        max_width: canvas_width * 0.8,
        stroke_layers: Vec::new(),
        glow_layers: Vec::new(),
        shadow_layers: Vec::new(),
        outline_layers: Vec::new(),
        background_gradient: None,
    };
    let measurer = HeuristicTextMeasurer;
    let words = layout_with_style(
        text,
        &style,
        canvas_width,
        canvas_height,
        &empty_clip(),
        &measurer,
        0.0,
        30.0,
    );
    words
}

pub fn layout_caption_with_style(
    text: &str,
    font_size: f64,
    font_weight: f64,
    font_family: &str,
    color: &str,
    align: &str,
    background_color: Option<&str>,
    background_opacity: f64,
    canvas_width: f64,
    canvas_height: f64,
    clip: &Clip,
) -> Vec<WordLayout> {
    let style = TypographyStyle {
        font_family: font_family.to_string(),
        font_size,
        font_weight,
        color: color.to_string(),
        text_align: align.to_string(),
        background_color: background_color.map(|s| s.to_string()),
        background_opacity,
        border_radius: 0.0,
        padding: 0.0,
        box_shadow: None,
        stroke: None,
        text_gradient: None,
        glow: None,
        letter_spacing: f64::NAN,
        line_height: f64::NAN,
        font_style: "normal".to_string(),
        text_transform: "none".to_string(),
        text_decoration: "none".to_string(),
        word_spacing: f64::NAN,
        word_break: "normal".to_string(),
        writing_mode: "horizontal-tb".to_string(),
        max_width: canvas_width * 0.8,
        stroke_layers: Vec::new(),
        glow_layers: Vec::new(),
        shadow_layers: Vec::new(),
        outline_layers: Vec::new(),
        background_gradient: None,
    };
    let measurer = HeuristicTextMeasurer;
    layout_with_style(
        text,
        &style,
        canvas_width,
        canvas_height,
        clip,
        &measurer,
        0.0,
        30.0,
    )
}

/// Core layout output: box-relative words plus per-line metrics. Words are
/// positioned with the layout box's top-left at (0,0); `build_layout` applies
/// the object placement (transform.x/y) and resolves the pivot/bounds/hash.
pub struct LayoutOutput {
    pub words: Vec<WordLayout>,
    pub line_metrics: Vec<LineMetric>,
    pub total_height: f64,
    pub box_width: f64,
}

/// Backwards-compatible wrapper returning only the words.
pub fn layout_with_style(
    text: &str,
    style: &TypographyStyle,
    canvas_width: f64,
    canvas_height: f64,
    clip: &Clip,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
) -> Vec<WordLayout> {
    layout_with_style_full(
        text,
        style,
        canvas_width,
        canvas_height,
        clip,
        measurer,
        time_ms,
        fps,
    )
    .words
}

/// Full layout (TRANSFORM_CONTRACT.md §2/§5): measure into a content-sized
/// box (width = details.width || canvas width, height = total line height),
/// box-relative words, top-aligned (start_y = 0). No vertical centering of
/// the block inside the canvas — the editor preview is the ground truth.
pub fn layout_with_style_full(
    text: &str,
    style: &TypographyStyle,
    canvas_width: f64,
    canvas_height: f64,
    clip: &Clip,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
) -> LayoutOutput {
    let box_width = clip
        .details
        .get("width")
        .and_then(|v| v.as_f64())
        .filter(|w| *w > 0.0)
        .unwrap_or(canvas_width);

    // Determine word list.
    let parsed_words = parse_word_data(clip);
    let word_count = if parsed_words.is_empty() {
        text.split_whitespace().count()
    } else {
        parsed_words.len()
    };

    let font_size = style.font_size;
    let letter_spacing = if style.letter_spacing.is_finite() {
        style.letter_spacing
    } else {
        0.0
    };
    let word_spacing = if style.word_spacing.is_finite() {
        style.word_spacing
    } else {
        0.0
    };
    // Natural inter-word space advance: the width of a space glyph. `word_spacing`
    // is EXTRA spacing on top of this; without the space advance, words render
    // stuck together ("New"+"Text" instead of "New Text"). `text.split_whitespace()`
    // discards the literal space, so we recover its width from the measurer.
    let space_advance = measurer.measure(
        " ",
        style.font_size,
        style.font_weight as u16,
        &style.font_family,
    );

    // Caption clips use TS-parity layout (center coords, lineBreaks, no width-wrap).
    let is_caption = clip.clip_type == ner_snapshot::ClipType::Caption
        || clip
            .details
            .get("wordBehavior")
            .and_then(|v| v.as_object())
            .is_some();

    if is_caption {
        let (words, line_metrics) = layout_caption_ts_parity(
            style,
            box_width,
            canvas_height,
            clip,
            measurer,
            time_ms,
            fps,
            &parsed_words,
            letter_spacing,
            word_spacing,
        );
        let total_height: f64 = line_metrics.iter().map(|m| m.height).sum();
        return LayoutOutput {
            words,
            line_metrics,
            total_height,
            box_width,
        };
    }

    // ── Plain text clips: width-based layout (DOM parity) ──────────────────
    let line_height = measurer.line_height(font_size, style.line_height);
    // Wrap-width parity with the DOM text layer (styles.ts:356): the text div
    // is constrained by `maxWidth: details.maxWidth || details.width || 600`
    // inside a container of `details.width || canvas width`, and wraps at that
    // content width. The old `box_width * 0.8` fallback wrapped at a width the
    // preview never used, so exports re-flowed lines (2 lines in Preview ↔
    // 1 line in export and vice versa).
    let css_max_width = if style.max_width > 0.0 {
        style.max_width
    } else {
        600.0
    };
    // Border-box parity: with the box background enabled the container's
    // padding sits INSIDE its width (the editor's global `box-sizing:
    // border-box` reset), so the wrap width shrinks by the horizontal
    // padding. Precedence matches resolve_word_box's plain-text defaults.
    let box_wrap_inset = {
        let flag = clip
            .details
            .get("boxBackgroundEnabled")
            .and_then(|v| v.as_bool())
            .or_else(|| {
                clip.details
                    .get("box_background_enabled")
                    .and_then(|v| v.as_bool())
            });
        let legacy_bg = clip.details.get("backgroundColor").and_then(|v| v.as_str());
        if crate::text_render_ir::box_background_visible_from(flag, legacy_bg) {
            let pad_x = clip
                .details
                .get("boxPaddingX")
                .and_then(|v| v.as_f64())
                .or_else(|| clip.details.get("box_padding_x").and_then(|v| v.as_f64()))
                .or_else(|| {
                    clip.details
                        .get("containerPaddingX")
                        .and_then(|v| v.as_f64())
                })
                .unwrap_or(16.0);
            2.0 * pad_x.max(0.0)
        } else {
            0.0
        }
    };
    let max_line_width = (css_max_width.min(box_width) - box_wrap_inset).max(0.0);

    struct Item {
        text: String,
        width: f64,
        color: Option<String>,
        opacity: Option<f64>,
        font_size: f64,
        font_weight: f64,
        font_family: String,
        font_style: String,
        background_color: Option<String>,
        background_opacity: Option<f64>,
        start_ms: Option<f64>,
        end_ms: Option<f64>,
        is_keyword: bool,
        is_power: bool,
        decoration: Option<String>,
        text_align: Option<String>,
        offset_x: Option<f64>,
        offset_y: Option<f64>,
        rotation: Option<f64>,
        scale: Option<f64>,
        blur: Option<f64>,
        shadow: Option<BoxShadow>,
        glow: Option<Glow>,
        stroke: Option<Stroke>,
        outline: Option<Stroke>,
        gradient: Option<TextGradient>,
    }

    let mut items: Vec<Item> = Vec::with_capacity(word_count);

    if parsed_words.is_empty() {
        for tok in text.split_whitespace() {
            let transformed = apply_text_transform(tok, &style.text_transform);
            let mut item = Item {
                text: transformed,
                width: 0.0,
                color: None,
                opacity: None,
                font_size: style.font_size,
                font_weight: style.font_weight,
                font_family: style.font_family.clone(),
                font_style: style.font_style.clone(),
                background_color: None,
                background_opacity: None,
                start_ms: None,
                end_ms: None,
                is_keyword: false,
                is_power: false,
                decoration: None,
                text_align: None,
                offset_x: None,
                offset_y: None,
                rotation: None,
                scale: None,
                blur: None,
                shadow: None,
                glow: None,
                stroke: None,
                outline: None,
                gradient: None,
            };
            item.width = measurer.measure_styled(
                &item.text,
                item.font_size,
                item.font_weight as u16,
                &item.font_style,
                &item.font_family,
            ) + letter_spacing * item.text.chars().count() as f64;
            items.push(item);
        }
    } else {
        for w in &parsed_words {
            let transformed = apply_text_transform(
                &w.text,
                w.text_transform.as_deref().unwrap_or(&style.text_transform),
            );
            let f_size = w.font_size.unwrap_or(style.font_size);
            let f_weight = w.font_weight.unwrap_or(style.font_weight);
            let mut item = Item {
                text: transformed,
                width: 0.0,
                color: w.color.clone(),
                opacity: w.opacity,
                font_size: f_size,
                font_weight: f_weight,
                font_family: w
                    .font_family
                    .clone()
                    .unwrap_or_else(|| style.font_family.clone()),
                font_style: w
                    .font_style
                    .clone()
                    .unwrap_or_else(|| style.font_style.clone()),
                background_color: w.background_color.clone(),
                background_opacity: w.background_opacity,
                start_ms: w.start_ms,
                end_ms: w.end_ms,
                is_keyword: w.is_keyword,
                is_power: w.is_power,
                decoration: w.decoration.clone(),
                text_align: w.text_align.clone(),
                offset_x: w.offset_x,
                offset_y: w.offset_y,
                rotation: w.rotation,
                scale: w.scale,
                blur: w.blur,
                shadow: w.shadow,
                glow: w.glow,
                stroke: w.stroke,
                outline: w.outline,
                gradient: w.gradient.clone(),
            };
            item.width = measurer.measure_styled(
                &item.text,
                item.font_size,
                item.font_weight as u16,
                &item.font_style,
                &item.font_family,
            ) + (w.letter_spacing.unwrap_or(letter_spacing))
                * item.text.chars().count() as f64;
            items.push(item);
        }
    }

    // Line wrapping (width-based for plain text).
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut current_line_width = 0.0;
    for (i, item) in items.iter().enumerate() {
        let gap = if lines.last().unwrap().is_empty() {
            0.0
        } else {
            space_advance + word_spacing
        };
        let item_w = item.width + gap;
        if current_line_width + item_w > max_line_width && !lines.last().unwrap().is_empty() {
            lines.push(vec![]);
            current_line_width = 0.0;
        }
        lines.last_mut().unwrap().push(i);
        current_line_width += item_w;
    }

    let total_height = lines.len() as f64 * line_height;
    // Box top at (0,0) — placement is applied by `build_layout` from the
    // object's transform. The block is never centered inside the canvas.
    let start_y = 0.0;

    let vertical = style.writing_mode.contains("vertical");

    // Unified animation config (gallery `animations.*` + template schema).
    // Parsed once per clip; gallery takes precedence over template.
    let anim_config = AnimationConfig::from_clip(clip);

    // Caption clips resolve per-word color/opacity through the word-behavior
    // modes (parity with the TS headless evaluator). Plain text clips keep the
    // legacy color/opacity contract.
    let is_caption = clip.clip_type == ner_snapshot::ClipType::Caption
        || clip
            .details
            .get("wordBehavior")
            .and_then(|v| v.as_object())
            .is_some();
    let caption_ctx: Option<(
        word_resolve::WordBehavior,
        word_resolve::WordBehaviorDefaults,
    )> = if is_caption {
        Some((
            word_resolve::read_word_behavior(clip),
            word_resolve::read_word_defaults(clip),
        ))
    } else {
        None
    };

    let mut result = Vec::new();
    let mut line_metrics: Vec<LineMetric> = Vec::new();
    let mut y = start_y;

    for (line_idx, line) in lines.iter().enumerate() {
        let line_width: f64 = line.iter().map(|&i| items[i].width).sum::<f64>()
            + (space_advance + word_spacing) * (line.len().saturating_sub(1)) as f64;
        // DOM parity (styles.ts): the text div has no hardcoded horizontal
        // inset — lines start flush at the box edge (left) or end flush at
        // the box edge (right). The old ±20px margins shifted every
        // left/right-aligned line and pushed right-aligned text into the
        // raster clamp (letters cut at the right edge).
        let start_x = match style.text_align.as_str() {
            "center" => (box_width - line_width) / 2.0,
            "right" => box_width - line_width,
            _ => 0.0,
        };

        line_metrics.push(LineMetric {
            line_index: line_idx as u32,
            height: line_height,
            width: line_width,
            start_x,
            start_y: line_idx as f64 * line_height,
            word_count: line.len() as u32,
        });

        let mut x = start_x;
        for (pos, &i) in line.iter().enumerate() {
            let item = &items[i];
            let gap_before = if pos == 0 {
                0.0
            } else {
                space_advance + word_spacing
            };
            x += gap_before;

            // Per-word animation timing (frame-based parity).
            let state = evaluate_word_animation(
                item.start_ms,
                item.end_ms,
                time_ms,
                clip,
                &anim_config,
                i as u32,
                fps,
            );

            let (resolved_color, resolved_opacity) = match &caption_ctx {
                Some((wb, defaults)) => {
                    let mode = wb.mode.clone();
                    let color = item.color.clone().unwrap_or_else(|| {
                        word_resolve::resolve_word_color(
                            item.is_keyword || item.is_power,
                            state.active,
                            state.is_appeared,
                            wb,
                            defaults,
                        )
                    });
                    let opacity = item.opacity.unwrap_or_else(|| {
                        word_resolve::resolve_word_opacity(
                            &mode,
                            state.active,
                            state.is_appeared,
                            state.opacity,
                            wb.inactive_word_opacity,
                        )
                    });
                    (color, opacity)
                }
                None => (
                    item.color.clone().unwrap_or_else(|| style.color.clone()),
                    item.opacity.unwrap_or(1.0),
                ),
            };

            let word = WordLayout {
                text: item.text.clone(),
                index: i as u32,
                line_index: line_idx as u32,
                position_in_line: pos as u32,
                line_word_count: line.len() as u32,
                start_ms: item.start_ms.unwrap_or(0.0),
                end_ms: item.end_ms.unwrap_or(f64::MAX),
                // Center-point contract (parity with the caption path below and
                // the browser: word.x/y = the word's CENTER).
                x: x + item.width / 2.0,
                y: y + line_height / 2.0,
                width: item.width,
                height: line_height,
                is_active: state.active,
                is_appeared: state.is_appeared,
                is_keyword: item.is_keyword,
                is_power: item.is_power,
                color: resolved_color,
                opacity: resolved_opacity,
                font_size: item.font_size,
                font_weight: item.font_weight,
                font_family: item.font_family.clone(),
                background_color: item
                    .background_color
                    .clone()
                    .or_else(|| style.background_color.clone()),
                background_opacity: item.background_opacity.unwrap_or(style.background_opacity),
                color_override: None,
                opacity_override: item.opacity,
                font_size_override: None,
                font_weight_override: None,
                font_family_override: None,
                background_color_override: item.background_color.clone(),
                background_opacity_override: item.background_opacity,
                text_align: item
                    .text_align
                    .clone()
                    .unwrap_or_else(|| style.text_align.clone()),
                animation: state.meta,
                anim_opacity: state.opacity,
                anim_offset_x: state.offset_x,
                anim_offset_y: state.offset_y,
                anim_scale: state.scale,
                anim_blur: state.blur,
                anim_rotation: state.rotation,
                font_style: item.font_style.clone(),
                rotation: item.rotation.unwrap_or(0.0),
                scale: item.scale.unwrap_or(1.0),
                offset_x: item.offset_x.unwrap_or(0.0),
                offset_y: item.offset_y.unwrap_or(0.0),
                skew_x_deg: 0.0,
                skew_y_deg: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                // Per-word wordBlurAmount wins; backdropBlur is the legacy
                // clip-level fallback (canonicalWord.blur parity with Preview).
                blur: item
                    .blur
                    .or_else(|| clip.details.get("backdropBlur").and_then(|v| v.as_f64()))
                    .unwrap_or(0.0),
                word_box: resolve_word_box(
                    &clip.details,
                    i,
                    (
                        item.background_color
                            .as_deref()
                            .or(style.background_color.as_deref()),
                        item.background_opacity.unwrap_or(style.background_opacity),
                    ),
                ),
                // Style-inherited diagnostic flags (canonicalWord parity).
                // The renderer must not consult these for painting — the
                // style-level decoration lives on `typography.text_decoration`
                // and is consolidated line-continuously there. Explicit
                // per-word decoration from `wordDecorations` is carried
                // separately in `decoration_override`.
                underline: item
                    .decoration
                    .as_deref()
                    .unwrap_or(&style.text_decoration)
                    .contains("underline"),
                strikethrough: item
                    .decoration
                    .as_deref()
                    .unwrap_or(&style.text_decoration)
                    .contains("line-through"),
                word_shadow: item.shadow,
                word_glow: item.glow,
                word_stroke: item.stroke,
                outline: item.outline,
                word_gradient: item.gradient.clone(),
                decoration_override: item.decoration.clone(),
            };

            if vertical {
                // Vertical writing: each word below the previous.
                let _ = pos;
                result.push(WordLayout { y: x, x: y, ..word });
            } else {
                result.push(word);
            }
            x += item.width;
        }
        y += line_height;
    }

    LayoutOutput {
        words: result,
        line_metrics,
        total_height,
        box_width,
    }
}

