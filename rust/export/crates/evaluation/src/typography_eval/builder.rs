use ner_protocol::snapshot::TimeRange;
use ner_snapshot::Clip;

use super::*;
use crate::animation_eval::{self, AnimationConfig, GalleryAnimation};
use crate::types::*;
use crate::word_animation;

/// Output of a single `build_layout` invocation: the immutable geometry
/// summary plus the canvas-absolute word snapshot it was derived from.
pub struct BuiltLayout {
    pub layout: LayoutResult,
    pub words: Vec<WordLayout>,
}

/// Build the full immutable `LayoutResult` (§3/§5): measure into the content
/// box, then place the box with its top-left at the object's position. Words
/// are returned canvas-absolute and final; `layout_hash` is deterministic.
pub fn build_layout(
    clip: &Clip,
    canvas_width: f64,
    canvas_height: f64,
    transform: &EvaluatedTransform,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
) -> BuiltLayout {
    let text = clip
        .details
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    // Caption clips may carry a `words` array with no `text` field (the TS
    // evaluator lays out purely from details.words). Proceed whenever either
    // source is present; only bail when both are empty.
    let has_parsed_words = !parse_word_data(clip).is_empty();

    let mut out = if text.is_empty() && !has_parsed_words {
        LayoutOutput {
            words: Vec::new(),
            line_metrics: Vec::new(),
            total_height: 0.0,
            box_width: canvas_width,
        }
    } else {
        let style = parse_typography_style(clip, canvas_width);
        layout_with_style_full(
            text,
            &style,
            canvas_width,
            canvas_height,
            clip,
            measurer,
            time_ms,
            fps,
        )
    };

    let box_x = transform.x;
    let box_y = transform.y;
    let box_w = out.box_width;
    let box_h = out.total_height;

    // Place the box (top-left lands at the object's position).
    for w in &mut out.words {
        w.x += box_x;
        w.y += box_y;
    }

    let content_bounds = Bounds4 {
        x0: box_x,
        y0: box_y,
        x1: box_x + box_w,
        y1: box_y + box_h,
    };
    let pivot = Point2D {
        x: box_x + transform.anchor_x * box_w,
        y: box_y + transform.anchor_y * box_h,
    };
    let baseline = box_y + out.line_metrics.first().map(|m| m.height).unwrap_or(0.0) * 0.8;

    let line_count = out.line_metrics.len() as u32;
    let word_count = out.words.len() as u32;
    let word_behavior = clip
        .details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("mode"))
        .and_then(|v| v.as_str())
        .unwrap_or("plain")
        .to_string();
    let mut layout = LayoutResult {
        version: LAYOUT_VERSION,
        box_width: box_w,
        box_height: box_h,
        baseline,
        content_bounds,
        pivot,
        line_metrics: out.line_metrics,
        line_count,
        word_count,
        word_behavior,
        layout_hash: String::new(),
    };
    layout.layout_hash = layout.compute_hash(&out.words);
    BuiltLayout {
        layout,
        words: out.words,
    }
}

// ─── Caption TS-parity layout ──────────────────────────────────────────────

/// Compute line break indices for a caption clip, mirroring TS
/// `computeLineBreaks` / `splitIntoRows`. Returns `Vec<Vec<usize>>` of lines,
/// each containing word indices.
fn compute_caption_lines(parsed_words: &[WordData], clip: &Clip) -> Vec<Vec<usize>> {
    let details = &clip.details;

    // Manual line breaks from details.lineBreaks.
    let mut manual_breaks: Vec<usize> = details
        .get("lineBreaks")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_f64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default();

    // wordBehavior break-mode: if layoutMode == "break", insert breaks around
    // the keyword/power word (matching TS computeBreakLineBreaks).
    let wb = details.get("wordBehavior").and_then(|v| v.as_object());
    let layout_mode = wb
        .and_then(|o| o.get("layoutMode"))
        .and_then(|v| v.as_str())
        .unwrap_or("straight");
    if layout_mode == "break" && manual_breaks.is_empty() {
        let power_idx = parsed_words.iter().position(|w| w.is_power || w.is_keyword);
        if let Some(idx) = power_idx {
            let before = idx;
            let after = parsed_words.len() - idx - 1;
            if before > 0 {
                manual_breaks.push(idx);
            }
            if after > 0 {
                manual_breaks.push(idx + 1);
            }
        }
    }

    manual_breaks.sort();
    manual_breaks.dedup();

    // Split into lines based on break indices.
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut current_line: Vec<usize> = Vec::new();
    let mut break_idx = 0;
    for (i, _w) in parsed_words.iter().enumerate() {
        if break_idx < manual_breaks.len()
            && i == manual_breaks[break_idx]
            && !current_line.is_empty()
        {
            lines.push(current_line);
            current_line = Vec::new();
            break_idx += 1;
        }
        current_line.push(i);
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }
    lines
}

/// Caption TS-parity layout: center coordinates, lineBreaks-based splitting,
/// no width-wrapping, left=0/right=boxWidth-lineWidth alignment margins.
/// Words are box-relative (top-left at 0,0). Matches TS
/// `evaluateCaptionWordAtTime` + `evaluateCaptionLayout` exactly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_caption_ts_parity(
    style: &TypographyStyle,
    box_width: f64,
    _canvas_height: f64,
    clip: &Clip,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
    parsed_words: &[WordData],
    letter_spacing: f64,
    word_spacing: f64,
) -> (Vec<WordLayout>, Vec<LineMetric>) {
    let details = &clip.details;

    if parsed_words.is_empty() {
        return (Vec::new(), Vec::new());
    }

    // ── Read per-word overrides from details maps (TS parity) ──────────────
    let word_colors = details.get("wordColors").and_then(|v| v.as_object());
    let word_opacities = details.get("wordOpacities").and_then(|v| v.as_object());
    let word_sizes = details.get("wordSizes").and_then(|v| v.as_object());
    let word_weights = details.get("wordWeights").and_then(|v| v.as_object());
    let word_font_families = details.get("wordFontFamilies").and_then(|v| v.as_object());
    let word_font_styles = details.get("wordFontStyles").and_then(|v| v.as_object());

    let word_behavior_mode = details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("mode"))
        .and_then(|v| v.as_str())
        .unwrap_or("plain");
    // Caption mode rendering: `splitBlocks` / `stackedLines` / `doubleLine`
    // paint a single container/line background (resolved into `caption_group_box`
    // by the caller) and suppress per-word backgrounds; `retroPixel` forces a
    // 2px letter-spacing unless an explicit spacing is already set. Plain text
    // also unifies onto the same group-box path when a clip-level box is present
    // A per-word background override (Preview word-highlight) lives in the
    // `wordBoxes` / `wordBackgrounds` detail objects — the same `per_word` latch
    // `resolve_word_box` uses to enable a word's own box. When present we keep
    // the per-word path; otherwise the clip-level group box is unified.
    let has_per_word_bg = details
        .get("wordBoxes")
        .and_then(|v| v.as_object())
        .map_or(false, |o| !o.is_empty())
        || details
            .get("wordBackgrounds")
            .and_then(|v| v.as_object())
            .map_or(false, |o| !o.is_empty());
    // and no word carries its own background override — see `resolve_text_group_box`.
    // Use the SAME resolution the clip-level evaluator uses (`resolve_text_group_box`)
    // rather than `caption_group_box_for`, which incorrectly requires the raw
    // `boxBackgroundEnabled` boolean and therefore disagrees with the clip path that
    // enables a box whenever `boxColor` is present. Using the clip-consistent path
    // keeps `suppress_per_word_bg` correct so a clip-level box suppresses the
    // redundant per-word boxes and renders as one unified `caption_group_box`.
    let caption_group = crate::word_resolve::resolve_text_group_box(
        clip,
        (style.background_color.as_deref(), style.background_opacity),
        has_per_word_bg,
    );
    let suppress_per_word_bg = caption_group.is_some() && !has_per_word_bg;
    let eff_letter_spacing = if word_behavior_mode == "retroPixel" {
        if letter_spacing == 0.0 {
            2.0
        } else {
            letter_spacing
        }
    } else {
        letter_spacing
    };
    // Natural inter-word space advance (width of a space glyph). `word_spacing` is
    // an EXTRA spacing; without the space advance, words render stuck together.
    // `text.split_whitespace()` discards the literal space, so recover its width.
    let space_advance = measurer.measure(
        " ",
        style.font_size,
        style.font_weight as u16,
        &style.font_family,
    );
    let active_color = details
        .get("activeColor")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFD700");
    let appeared_color = details
        .get("appearedColor")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFFFFF");
    let is_keyword_color = details
        .get("isKeywordColor")
        .and_then(|v| v.as_str())
        .unwrap_or("transparent");
    let inactive_word_opacity = details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("inactiveWordOpacity"))
        .and_then(|v| v.as_f64());
    let active_word_color = details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("activeWordColor"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let is_caption = clip.clip_type == ner_snapshot::ClipType::Caption
        || details
            .get("wordBehavior")
            .and_then(|v| v.as_object())
            .is_some();

    // ── Build items with per-word font overrides from maps ─────────────────
    struct CaptionItem {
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

    let mut items: Vec<CaptionItem> = Vec::with_capacity(parsed_words.len());
    for (i, w) in parsed_words.iter().enumerate() {
        let key = i.to_string();
        let f_size = word_sizes
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| w.font_size.unwrap_or(style.font_size));
        let f_weight = word_weights
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| w.font_weight.unwrap_or(style.font_weight));
        let f_family = word_font_families
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                w.font_family
                    .clone()
                    .unwrap_or_else(|| style.font_family.clone())
            });
        let f_style = word_font_styles
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_str())
            .unwrap_or(&style.font_style)
            .to_string();

        let item_text = apply_text_transform(
            &w.text,
            w.text_transform.as_deref().unwrap_or(&style.text_transform),
        );
        let width =
            measurer.measure_styled(&item_text, f_size, f_weight as u16, &f_style, &f_family)
                + (w.letter_spacing.unwrap_or(eff_letter_spacing))
                    * item_text.chars().count() as f64;

        items.push(CaptionItem {
            text: item_text,
            width,
            color: w.color.clone(),
            opacity: w.opacity,
            font_size: f_size,
            font_weight: f_weight,
            font_family: f_family,
            font_style: f_style,
            background_color: w
                .background_color
                .clone()
                .or_else(|| style.background_color.clone()),
            background_opacity: w.background_opacity.or(Some(style.background_opacity)),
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
        });
    }

    // ── Compute line breaks from details.lineBreaks or wordBehavior ────────
    let lines = compute_caption_lines(parsed_words, clip);

    // ── Compute per-line heights and total height ──────────────────────────
    let line_heights: Vec<f64> = lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                measurer.line_height(style.font_size, style.line_height)
            } else {
                let first_idx = line[0];
                measurer.line_height(items[first_idx].font_size, style.line_height)
            }
        })
        .collect();
    // Box height = sum of line heights; box top at (0,0). No vertical
    // centering inside the canvas (preview is the ground truth).

    // ── Compute word positions ─────────────────────────────────────────────
    let anim_config = AnimationConfig::from_clip(clip);

    let mut result: Vec<WordLayout> = Vec::with_capacity(parsed_words.len());
    let mut line_metrics: Vec<LineMetric> = Vec::with_capacity(lines.len());
    let mut global_idx = 0;

    for (line_idx, line) in lines.iter().enumerate() {
        let line_height = line_heights[line_idx];
        // TS parity: a line sits at `lineIndex * lineHeight` from the box top
        // (each word's own line-height drives its center y).
        let line_top = line_idx as f64 * line_height;

        // Line width = sum(word widths) PLUS the inter-word gaps. Word
        // positions below advance by the same per-gap step, so the line box
        // must include those gaps too — otherwise center/right alignment
        // shifts the line by half the missing space (Preview centers the flex
        // row INCLUDING gaps).
        //
        // Gap model parity with the TS canonical evaluator
        // (caption-word-evaluator.ts:884-902), which generates the golden
        // files this gate is checked against: EVERY layout — caption or
        // plain text — advances words by the natural space-glyph width
        // (+ configured wordSpacing). The earlier caption-only 2px flex-gap
        // matched the DOM preview renderer but drifted from the canonical
        // evaluator by ~0.55em per gap, shifting every centered/right line.
        let inter_gap = space_advance + word_spacing;
        let inter_extra_ls = if is_caption { 0.0 } else { eff_letter_spacing };
        let gap_step = inter_gap + inter_extra_ls;
        // Inline-block reflow: a word carrying its own background box grows by
        // its horizontal padding + border on BOTH sides — exactly like a CSS
        // inline-block span whose border box pushes flex neighbors apart
        // (caption-word-renderer.tsx:751-755). Without this, adjacent padded
        // boxes overlap in the middle because glyph positions never shift.
        // Uses the same resolve_word_box call (and the same global word
        // ordinal as map key) the WordLayout construction below uses.
        let ordinal_base = global_idx;
        let box_extra = |pos: usize, item: &CaptionItem| -> f64 {
            if suppress_per_word_bg {
                return 0.0;
            }
            match resolve_word_box(
                &clip.details,
                ordinal_base + pos,
                (
                    item.background_color
                        .as_deref()
                        .or(style.background_color.as_deref()),
                    item.background_opacity.unwrap_or(style.background_opacity),
                ),
            ) {
                Some(b) => 2.0 * (b.padding_x + b.border.as_ref().map_or(0.0, |bd| bd.width)),
                None => 0.0,
            }
        };
        let line_width: f64 = line
            .iter()
            .enumerate()
            .map(|(pos, &i)| items[i].width + box_extra(pos, &items[i]))
            .sum::<f64>()
            + gap_step * (line.len().saturating_sub(1)) as f64;

        // start_x: center→(box_width-line_width)/2, right→box_width-line_width, left→0
        let start_x = match style.text_align.as_str() {
            "center" => (box_width - line_width) / 2.0,
            "right" => box_width - line_width,
            _ => 0.0, // left
        };

        line_metrics.push(LineMetric {
            line_index: line_idx as u32,
            height: line_height,
            width: line_width,
            start_x,
            start_y: line_top,
            word_count: line.len() as u32,
        });

        let mut x = start_x;

        for (pos, &i) in line.iter().enumerate() {
            let item = &items[i];

            // Per-word animation state.
            let state = evaluate_word_animation(
                item.start_ms,
                item.end_ms,
                time_ms,
                clip,
                &anim_config,
                global_idx as u32,
                fps,
            );

            // Resolve color: wordColors map first, then mode logic.
            let key = i.to_string();
            let override_color = word_colors
                .and_then(|o| o.get(&key))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let resolved_color = override_color.unwrap_or_else(|| {
                // Words WITHOUT karaoke timings must never run the ladder:
                // Preview's plain-text fallback (caption.tsx →
                // calculateTextStyles) shows them in the clip fill color,
                // while `unwrap_or(0.0)..unwrap_or(f64::MAX)` below would mark
                // them permanently active and paint every word in
                // activeColor (#FFD700 yellow). That is exactly the
                // "white in preview, yellow on export" bug.
                if is_caption && item.start_ms.is_some() && item.end_ms.is_some() {
                    crate::word_resolve::resolve_word_color(
                        item.is_keyword || item.is_power,
                        state.active,
                        state.is_appeared,
                        &crate::word_resolve::WordBehavior {
                            mode: word_behavior_mode.to_string(),
                            active_word_color: active_word_color.clone(),
                            inactive_word_opacity,
                        },
                        &crate::word_resolve::WordBehaviorDefaults {
                            color: style.color.clone(),
                            active_color: active_color.to_string(),
                            appeared_color: appeared_color.to_string(),
                            is_keyword_color: is_keyword_color.to_string(),
                        },
                    )
                } else {
                    item.color.clone().unwrap_or_else(|| style.color.clone())
                }
            });

            // Resolve opacity: wordOpacities map first, then mode logic.
            let override_opacity = word_opacities.and_then(|o| o.get(&key)).and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            });
            let resolved_opacity = override_opacity.unwrap_or_else(|| {
                if is_caption {
                    crate::word_resolve::resolve_word_opacity(
                        word_behavior_mode,
                        state.active,
                        state.is_appeared,
                        state.opacity,
                        inactive_word_opacity,
                    )
                } else {
                    item.opacity.unwrap_or(1.0)
                }
            });

            // Build WordLayout with CENTER coordinates.
            let word = WordLayout {
                text: item.text.clone(),
                index: global_idx as u32,
                line_index: line_idx as u32,
                position_in_line: pos as u32,
                line_word_count: line.len() as u32,
                start_ms: item.start_ms.unwrap_or(0.0),
                end_ms: item.end_ms.unwrap_or(f64::MAX),
                x: x + item.width / 2.0,         // CENTER x
                y: line_top + line_height / 2.0, // CENTER y (box-relative)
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
                background_color: item.background_color.clone(),
                background_opacity: item.background_opacity.unwrap_or(0.0),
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
                word_box: if suppress_per_word_bg {
                    None
                } else {
                    resolve_word_box(
                        &clip.details,
                        global_idx,
                        (
                            item.background_color
                                .as_deref()
                                .or(style.background_color.as_deref()),
                            item.background_opacity.unwrap_or(style.background_opacity),
                        ),
                    )
                },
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

            result.push(word);
            // Advance past this word (plus its own box padding, which occupies
            // layout space like an inline-block border box) plus the inter-word
            // gap. `gap_step` carries the caption flex-gap / text space-advance
            // model resolved above.
            x += item.width + box_extra(pos, item) + gap_step;
            global_idx += 1;
        }
    }

    (result, line_metrics)
}

/// Apply CSS `text-transform` to a word.
pub(crate) fn apply_text_transform(word: &str, transform: &str) -> String {
    match transform {
        "uppercase" => word.to_uppercase(),
        "lowercase" => word.to_lowercase(),
        "capitalize" => {
            let mut chars = word.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        }
        _ => word.to_string(),
    }
}

/// Per-word evaluated animation state. `meta` carries the canonical
/// `WordAnimation` (kind + timing) recorded on the `WordLayout`; it is `None`
/// for static words and `Some(..)` whenever an animation is active.
pub(crate) struct WordAnimState {
    pub(crate) active: bool,
    pub(crate) is_appeared: bool,
    pub(crate) opacity: f64,
    pub(crate) offset_x: f64,
    pub(crate) offset_y: f64,
    pub(crate) scale: f64,
    pub(crate) rotation: f64,
    pub(crate) blur: f64,
    pub(crate) meta: Option<WordAnimation>,
}

/// Evaluate per-word animation state at `time_ms` (absolute timeline).
///
/// Gallery animations (`animations.*`, browser parity) take precedence over
/// the template schema (`animation` / `animationDuration`) when both exist.
/// The template path is frame-based: it calls the headless evaluator
/// (`word_animation::evaluate_word_animation_at_frame`), the Rust port of the
/// TS evaluator shared by preview + export.
#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate_word_animation(
    start_ms: Option<f64>,
    end_ms: Option<f64>,
    time_ms: f64,
    clip: &Clip,
    config: &AnimationConfig,
    word_index: u32,
    fps: f64,
) -> WordAnimState {
    // ── Gallery schema (`animations.*`) — browser parity ────────────────
    // TXT-022 (N5, Option A): the gallery branch is taken only when it
    // can actually animate — per-word-targeted configs keep gallery
    // targeting semantics, and a name resolving in any phase keeps
    // gallery precedence (both-shape clips included). Gallery names
    // that resolve nowhere (the corpus/template names the preset
    // applier writes, e.g. softFocus) fall through to the template
    // evaluator below with entry = animations.in.name and duration =
    // animDurationMs ?? animationDuration ?? 200
    // (config.template.duration_ms already carries the last two).
    // TXT-024 (N6): route via the shared helper (single source with the
    // clip_eval Producer-B gate). Behaviour identical to the inline
    // TXT-022 predicate this replaces.
    let gallery_fallback_entry: Option<String> = match animation_eval::gallery_route(config) {
        animation_eval::GalleryRoute::GallerySkipDynamic
        | animation_eval::GalleryRoute::GalleryKeepDynamic => {
            let gallery = config
                .gallery
                .as_ref()
                .expect("consumed route implies gallery config present");
            return evaluate_gallery_word(gallery, time_ms, clip, word_index);
        }
        animation_eval::GalleryRoute::TemplateFallback(entry) => entry,
    };

    // ── Template (caption-preset) schema — frame-based parity ───────────
    let (start, end) = (start_ms.unwrap_or(0.0), end_ms.unwrap_or(f64::MAX));
    let is_active = time_ms >= start && time_ms < end;
    let is_appeared = time_ms >= start;

    let entry_owned: String = gallery_fallback_entry
        .unwrap_or_else(|| config.template.kind.clone());
    let entry = entry_owned.as_str();
    let anim_duration_ms = match &config.gallery {
        Some(gallery) => gallery.duration_ms.unwrap_or(config.template.duration_ms),
        None => config.template.duration_ms,
    };
    let per_word_stagger = config.template.per_word_stagger_ms;
    let frame = (time_ms / 1000.0 * fps).round();

    let resolved = word_animation::evaluate_word_animation_at_frame(
        start,
        end,
        word_index,
        frame,
        fps,
        entry,
        per_word_stagger,
        anim_duration_ms / 1000.0,
    );

    let meta = if word_animation::animation_kind_for(entry) == "none" {
        start_ms.map(|s| WordAnimation {
            kind: AnimationKind::None,
            delay_ms: s,
            duration_ms: 0.0,
            order: word_index,
        })
    } else {
        Some(WordAnimation {
            kind: word_animation::animation_kind_from_key(entry),
            delay_ms: per_word_stagger * word_index as f64,
            duration_ms: anim_duration_ms,
            order: word_index,
        })
    };

    WordAnimState {
        active: is_active,
        is_appeared,
        opacity: resolved.opacity,
        offset_x: resolved.translate_x,
        offset_y: resolved.translate_y,
        scale: resolved.scale,
        rotation: 0.0,
        blur: resolved.blur,
        meta,
    }
}

/// Evaluate the gallery (`animations.*`) animation for a single word.
fn evaluate_gallery_word(
    gallery: &GalleryAnimation,
    time_ms: f64,
    clip: &Clip,
    word_index: u32,
) -> WordAnimState {
    let clip_duration = (clip.display.to - clip.display.from).max(0.0);
    let rel = (time_ms - clip.display.from).max(0.0);

    let per_word = animation_eval::gallery_per_word_targeted(gallery);

    // Per-word mode: only words listed in `animatedWordIndices` animate.
    // Unlisted words stay static (matches player/items/text.tsx).
    if per_word && !animation_eval::gallery_word_listed(gallery, word_index) {
        return WordAnimState {
            active: true,
            is_appeared: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation: 0.0,
            blur: 0.0,
            meta: None,
        };
    }

    let frame = if per_word {
        animation_eval::evaluate_gallery_per_word(gallery, rel, clip_duration, word_index)
    } else {
        animation_eval::evaluate_gallery_whole_text(gallery, rel, clip_duration)
    };

    // Canonical metadata: the resolved animation kind + timing.
    let meta = if per_word {
        gallery
            .in_name
            .clone()
            .or_else(|| gallery.out_name.clone())
            .and_then(|n| animation_eval::resolve_gallery_animation(&n))
            .map(|resolved| WordAnimation {
                kind: animation_eval::animation_kind_for(resolved),
                delay_ms: word_index as f64 * gallery.per_word_stagger_ms.unwrap_or(40.0).max(0.0),
                duration_ms: gallery.duration_ms.unwrap_or(280.0).max(120.0),
                order: word_index,
            })
    } else {
        animation_eval::gallery_whole_text_name(gallery, rel, clip_duration).map(|resolved| {
            WordAnimation {
                kind: animation_eval::animation_kind_for(resolved),
                delay_ms: 0.0,
                duration_ms: gallery.duration_ms.unwrap_or(280.0).max(120.0),
                order: word_index,
            }
        })
    };

    WordAnimState {
        active: true,
        is_appeared: true,
        opacity: frame.opacity,
        offset_x: frame.offset_x,
        offset_y: frame.offset_y,
        scale: frame.scale,
        rotation: frame.rotation_deg,
        blur: 0.0,
        meta,
    }
}

pub(crate) fn empty_clip() -> Clip {
    Clip {
        id: String::new(),
        name: String::new(),
        clip_type: ner_snapshot::ClipType::Text,
        track_id: String::new(),
        display: TimeRange { from: 0.0, to: 0.0 },
        trim: TimeRange { from: 0.0, to: 0.0 },
        transform: ner_protocol::snapshot::Transform::default(),
        details: std::collections::HashMap::new(),
        effects: Vec::new(),
        keyframe_ids: Vec::new(),
        source_fps: None,
        source_duration: None,
        is_merged: false,
        merged_clip_data: Vec::new(),
        colormatte_color: None,
    }
}
