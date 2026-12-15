use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

use super::*;
use crate::types::*;

/// WordRun - single glyph-layout generation shared between shadow and fill
/// passes (correctness invariant: shadow mask MUST derive from the exact
/// same placed glyphs as the fill, otherwise kerning/fallback drift creates
/// preview/export divergence).
pub(crate) struct WordRun {
    pub(crate) placed: Vec<(ab_glyph::OutlinedGlyph, f64, f64)>,
    pub(crate) rx0: i64,
    pub(crate) ry0: i64,
    pub(crate) rw: u32,
    pub(crate) rh: u32,
    pub(crate) base_mask: Vec<f32>,
    pub(crate) cx: f64,
    pub(crate) cy: f64,
}

/// TXT-032B (approved Option A per TXT-032A ruling): order eligible stroke
/// layers for compositing widest-first, narrowest last, so distinct-width
/// layers remain visible as nested outline rings. Sequential paint in
/// authored order let any wider later layer fully cover narrower earlier
/// ones (TXT-032A root cause). The sort is stable: equal widths keep their
/// authored relative order and the last authored equal layer still paints
/// last, exactly as before the ruling — deterministic tie-break derived
/// from the existing authored-order semantics (IR preserves authored
/// order, TXT-013). Authored/IR data is never mutated; this only reorders
/// the painter's local selection copy.
pub(crate) fn sort_strokes_for_paint(strokes: &mut [Stroke]) {
    strokes.sort_by(|a, b| {
        b.width
            .partial_cmp(&a.width)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

pub(crate) fn build_word_run(
    word: &WordLayout,
    font: &FontRef<'static>,
    scale: f64,
    off_x: f64,
    off_y: f64,
    synthetic_italic: bool,
    letter_spacing: f64,
    word_spacing: f64,
    reveal_cut_x: Option<f64>,
    _bbox: (f64, f64, f64, f64),
    canvas_w: u32,
    canvas_h: u32,
    pad: i64,
) -> Option<WordRun> {
    let ppem = (word.font_size * scale) as f32;
    let scaled_font = font.as_scaled(super::font_store::em_px_scale(font, ppem));
    let slant = if synthetic_italic { 0.30 } else { 0.0 };
    let skew_x = (word.skew_x_deg * std::f64::consts::PI / 180.0).tan();
    let skew_y = (word.skew_y_deg * std::f64::consts::PI / 180.0).tan();
    let cx = word.x + off_x;
    let cy = word.y + off_y;
    let baseline_y =
        word.y + off_y + (scaled_font.ascent() as f64 + scaled_font.descent() as f64) * 0.5;
    let ls = (if letter_spacing.is_finite() {
        letter_spacing
    } else {
        0.0
    }) * scale;
    let ws = (if word_spacing.is_finite() {
        word_spacing
    } else {
        0.0
    }) * scale;
    let n_chars = word.text.chars().count().max(1) as f64;
    let n_spaces = word.text.chars().filter(|c| c.is_whitespace()).count() as f64;
    let glyph_advance: f64 = word
        .text
        .chars()
        .map(|c| scaled_font.h_advance(font.glyph_id(c)) as f64)
        .sum();
    let total_advance: f64 = glyph_advance + ls * n_chars + ws * n_spaces;
    let mut cursor_x = word.x + off_x - total_advance * 0.5;
    let mut placed: Vec<(ab_glyph::OutlinedGlyph, f64, f64)> = Vec::new();
    for ch in word.text.chars() {
        let glyph_id = font.glyph_id(ch);
        let advance = scaled_font.h_advance(glyph_id);
        let glyph =
            glyph_id.with_scale_and_position(super::font_store::em_px_scale(font, ppem), ab_glyph::point(0.0, 0.0));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            let glyph_x = cursor_x + bounds.min.x as f64;
            let glyph_y = baseline_y + bounds.min.y as f64;
            let sx = cx + (glyph_x - cx) * scale;
            let sy = cy + (glyph_y - cy) * scale;
            let rel_x = sx - cx;
            let rel_y = sy - cy;
            let sx = sx + (slant + skew_x) * rel_y;
            let sy = sy + skew_y * rel_x;
            placed.push((outline, sx, sy));
        }
        cursor_x += advance as f64 + ls + if ch.is_whitespace() { ws } else { 0.0 };
    }
    if placed.is_empty() {
        return None;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (outline, sx, sy) in &placed {
        let b = outline.px_bounds();
        let (x0, y0) = (*sx, *sy);
        let (x1, y1) = (sx + b.width() as f64, sy + b.height() as f64);
        min_x = min_x.min(x0);
        min_y = min_y.min(y0);
        max_x = max_x.max(x1);
        max_y = max_y.max(y1);
    }
    let rx0 = ((min_x.floor() as i64) - pad).max(0);
    let ry0 = ((min_y.floor() as i64) - pad).max(0);
    let rx1 = ((max_x.ceil() as i64) + pad).min(canvas_w as i64);
    let ry1 = ((max_y.ceil() as i64) + pad).min(canvas_h as i64);
    if rx1 <= rx0 || ry1 <= ry0 {
        return None;
    }
    let rw = (rx1 - rx0) as u32;
    let rh = (ry1 - ry0) as u32;
    let mut base_mask: Vec<f32> = vec![0.0; (rw as usize) * (rh as usize)];
    for (outline, sx, sy) in &placed {
        stamp_glyph_alpha(
            &mut base_mask,
            rw,
            rh,
            outline,
            *sx - rx0 as f64,
            *sy - ry0 as f64,
            reveal_cut_x.map(|c| c - rx0 as f64),
        );
    }
    Some(WordRun {
        placed,
        rx0,
        ry0,
        rw,
        rh,
        base_mask,
        cx,
        cy,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_word_with_font(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    font: &FontRef<'static>,
    opacity: f64,
    _font_store: &FontStore,
    strokes: &[Stroke],
    outlines: &[Stroke],
    gradient: Option<&TextGradient>,
    glows: &[Glow],
    glyph_shadows: &[BoxShadow],
    off_x: f64,
    off_y: f64,
    scale: f64,
    bbox: (f64, f64, f64, f64),
    synthetic_bold: bool,
    synthetic_italic: bool,
    letter_spacing: f64,
    word_spacing: f64,
    reveal_cut_x: Option<f64>,
) {
    let base_color = parse_color(&word.color).unwrap_or([255, 255, 255, 255]);
    let ppem = (word.font_size * scale) as f32;
    let scaled_font = font.as_scaled(super::font_store::em_px_scale(font, ppem));

    // Faux-bold: when the requested weight (≥700) fell back to a lighter face,
    // thicken the glyphs by stamping them at a small horizontal offset. The
    // editor's Preview synthesizes bold the same way when no bold file ships.
    let bold_offset = if synthetic_bold {
        (word.font_size * 0.04).max(1.0) * scale
    } else {
        0.0
    };
    // Faux-italic: shear glyphs horizontally (oblique) when the requested italic
    // fell back to an upright face. 0.30 ≈ 16.7° matches the browser's faux
    // oblique for variable fonts (Inter Variable) and is visibly stronger
    // than the previous 0.22 (≈12.4°) so "italic" is unambiguously italic
    // even without a true Italic TTF. Explicit skew_x/y added on top.
    let slant = if synthetic_italic { 0.30 } else { 0.0 };
    let skew_x = (word.skew_x_deg * std::f64::consts::PI / 180.0).tan();
    let skew_y = (word.skew_y_deg * std::f64::consts::PI / 180.0).tan();

    // word.x/y are the CENTER point of the word (browser contract: the canvas
    // draws with textAlign=center / textBaseline=middle at word.x/word.y).
    let cx = word.x + off_x;
    let cy = word.y + off_y;

    // textBaseline="middle": place the font's em box (ascent..descent) centered
    // on word.y. ab_glyph ascent() is positive, descent() is negative, so the
    // baseline sits (ascent + descent) / 2 below the center point.
    let baseline_y =
        word.y + off_y + (scaled_font.ascent() as f64 + scaled_font.descent() as f64) * 0.5;

    // Horizontally center the run on word.x (textAlign=center). P1:
    // letter_spacing / word_spacing (formerly dead) are folded into the advance
    // so glyphs are spaced exactly as in Preview. Non-finite values are the
    // "unset" sentinel (Preview `letter-spacing: normal`); treat them as 0 so
    // NaN never leaks into glyph positioning.
    let ls = (if letter_spacing.is_finite() {
        letter_spacing
    } else {
        0.0
    }) * scale;
    let ws = (if word_spacing.is_finite() {
        word_spacing
    } else {
        0.0
    }) * scale;
    let n_chars = word.text.chars().count().max(1) as f64;
    let n_spaces = word.text.chars().filter(|c| c.is_whitespace()).count() as f64;
    let glyph_advance: f64 = word
        .text
        .chars()
        .map(|c| scaled_font.h_advance(font.glyph_id(c)) as f64)
        .sum();
    let total_advance: f64 = glyph_advance + ls * n_chars + ws * n_spaces;
    let mut cursor_x = word.x + off_x - total_advance * 0.5;

    // -- Pass 1: layout every glyph (transformed positions collected once so
    // the glow pass can operate on the whole run's alpha mask instead of
    // stamping per-glyph rings). --------------------------------------------
    let mut placed: Vec<(ab_glyph::OutlinedGlyph, f64, f64)> = Vec::new();
    for ch in word.text.chars() {
        let glyph_id = font.glyph_id(ch);
        let advance = scaled_font.h_advance(glyph_id);

        let glyph =
            glyph_id.with_scale_and_position(super::font_store::em_px_scale(font, ppem), ab_glyph::point(0.0, 0.0));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            let glyph_x = cursor_x + bounds.min.x as f64;
            let glyph_y = baseline_y + bounds.min.y as f64;
            // Scale about the word center.
            let sx = cx + (glyph_x - cx) * scale;
            let sy = cy + (glyph_y - cy) * scale;
            // Faux-italic + explicit skew: shear each glyph about the word centre
            // (oblique transform). Horizontal shear uses (slant + skew_x); vertical
            // skew (skew_y) shears vertically. Formerly the skew fields were dead.
            let rel_x = sx - cx;
            let rel_y = sy - cy;
            let sx = sx + (slant + skew_x) * rel_y;
            let sy = sy + skew_y * rel_x;

            // Forensic: record this glyph's raster metrics (level 4).
            if ner_forensic::glyph_level_enabled() {
                ner_forensic::push_glyph(&ner_forensic::GlyphMetric {
                    char_: ch,
                    glyph_id: glyph_id.0,
                    advance,
                    bounds_min_x: bounds.min.x,
                    bounds_min_y: bounds.min.y,
                    bounds_width: bounds.width(),
                    bounds_height: bounds.height(),
                    x: sx,
                    y: sy,
                    ppem,
                    cursor_x,
                    baseline_y,
                });
            }

            placed.push((outline, sx, sy));
        }

        cursor_x += advance as f64 + ls + if ch.is_whitespace() { ws } else { 0.0 };
    }

    // -- Effect passes x CSS paint order on the whole run's silhouette ----
    // Preview paints every text-shadow/glow layer BEHIND the entire word span
    // (one `text-shadow` string per word span), so a later glyph can never
    // overdraw an earlier glyph's shadow or stroke. All layers therefore
    // operate on ONE run-wide alpha mask, painted bottom?top:
    //
    //   glow layers   (CSS `0 0 Bpx color` entries x gaussian sigma B/2)
    //   glyph shadows (CSS `X Y Bpx color` entries x blur + offset)
    //   strokes       (-webkit-text-stroke, centered ? W/2 visible outside)
    //   outline       (transparent-fill wrapper stroke ? W/2 outside,
    //                  caption-word-renderer.tsx:793-808)
    //   glyph fill
    //
    // The previous implementation stamped full glyphs per direction/ring on
    // the canvas: shadows used a hard 3-ring halo with arbitrary alpha falloff
    // plus a full-alpha core stamp (visibly wrong falloff), strokes/outlines
    // overdrawn per glyph, and multi-layer glow re-blurred an already-blurred
    // shared mask.
    if !placed.is_empty() {
        let max_glow = glows
            .iter()
            .map(|g| g.radius * scale)
            .fold(0.0f64, f64::max);
        let max_shadow_pad = glyph_shadows
            .iter()
            .map(|s| s.blur * scale * 1.5 + s.x.abs().max(s.y.abs()) * scale)
            .fold(0.0f64, f64::max);
        let max_stroke = strokes.iter().map(|s| s.width * 0.5).fold(0.0f64, f64::max);
        let max_outline = outlines
            .iter()
            .map(|o| o.width * 0.5)
            .fold(0.0f64, f64::max);
        let pad = (max_glow
            .max(max_shadow_pad)
            .max(max_stroke)
            .max(max_outline))
        .ceil() as i64
            + 2;

        // Tight pixel bounds of the run (in canvas coordinates). `placed`
        // positions are ALREADY the glyph-bounds top-left (Pass 1 folded
        // `px_bounds().min` in), and `OutlinedGlyph::draw` iterates 0-based
        // from that corner — so extents are [s, s + size], NOT s + min/max
        // (double-counting `min` put every effect layer one glyph-height too
        // high).
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (outline, sx, sy) in &placed {
            let b = outline.px_bounds();
            let (x0, y0) = (*sx, *sy);
            let (x1, y1) = (sx + b.width() as f64, sy + b.height() as f64);
            min_x = min_x.min(x0);
            min_y = min_y.min(y0);
            max_x = max_x.max(x1);
            max_y = max_y.max(y1);
        }
        let rx0 = ((min_x.floor() as i64) - pad).max(0);
        let ry0 = ((min_y.floor() as i64) - pad).max(0);
        let rx1 = ((max_x.ceil() as i64) + pad).min(canvas_w as i64);
        let ry1 = ((max_y.ceil() as i64) + pad).min(canvas_h as i64);
        if rx1 > rx0 && ry1 > ry0 {
            let region_w = (rx1 - rx0) as u32;
            let region_h = (ry1 - ry0) as u32;
            // Single-channel coverage mask of the whole run, 0..=1 in f32.
            let mut base_mask: Vec<f32> = vec![0.0; (region_w as usize) * (region_h as usize)];
            for (outline, sx, sy) in &placed {
                stamp_glyph_alpha(
                    &mut base_mask,
                    region_w,
                    region_h,
                    outline,
                    *sx - rx0 as f64,
                    *sy - ry0 as f64,
                    reveal_cut_x.map(|c| c - rx0 as f64),
                );
            }

            // Gaussian-blur a FRESH copy of the run mask and colorize it at a
            // signed canvas offset. CSS text-shadow blur B  gaussian s B/2.
            macro_rules! paint_layer {
                ($mask:expr, $color:expr, $alpha:expr, $dx:expr, $dy:expr) => {
                    composite_colorized_mask_at(
                        canvas,
                        canvas_w,
                        canvas_h,
                        &$mask,
                        region_w,
                        region_h,
                        rx0 + $dx,
                        ry0 + $dy,
                        $color,
                        $alpha,
                        reveal_cut_x,
                    );
                };
            }

            // 1) Glow layers x each is an independent zero-offset blurred
            //    silhouette (bottom-most). The IR emits Preview's exact stack:
            //    two entries per editor layer with the caption clamp/factor
            //    baked in, so no per-layer mutation of a shared mask.
            for gl in glows {
                let sigma = (gl.radius * scale) / 2.0;
                if sigma < 0.3 {
                    continue;
                }
                let mut m = base_mask.clone();
                blur_alpha_mask_f32(&mut m, region_w, region_h, sigma);
                paint_layer!(
                    m,
                    gl.color,
                    (gl.amount * opacity).clamp(0.0, 1.0),
                    0i64,
                    0i64
                );
            }

            // 2) Glyph text-shadow layers (`effects.shadow` / wordShadows).
            for sh in glyph_shadows {
                let sa = (sh.color[3] as f64 / 255.0) * opacity;
                if sa <= 0.0 {
                    continue;
                }
                let sox = (sh.x * scale).round() as i64;
                let soy = (sh.y * scale).round() as i64;
                let mut m = base_mask.clone();
                if sh.blur > 0.0 {
                    let sigma = (sh.blur * scale) / 2.0;
                    if sigma >= 0.3 {
                        blur_alpha_mask_f32(&mut m, region_w, region_h, sigma);
                    }
                }
                let solid = [sh.color[0], sh.color[1], sh.color[2], 255u8];
                paint_layer!(m, solid, sa, sox, soy);
            }

            // 3) Stroke x centered like `-webkit-text-stroke`: dilate the run
            //    silhouette by width/2 into one accumulated mask, composite
            //    ONCE (per-glyph stamping let later glyphs overpaint earlier
            //    glyphs' stroke rings).
            for st in strokes {
                if st.width > 0.0 {
                    let w = (st.width * scale * 0.5).max(0.5);
                    let mut m = base_mask.clone();
                    stamp_dilated(
                        &mut m,
                        region_w,
                        region_h,
                        &placed,
                        rx0 as f64,
                        ry0 as f64,
                        w,
                        reveal_cut_x,
                    );
                    paint_layer!(m, st.color, opacity, 0i64, 0i64);
                }
            }

            // 4) Outline x Preview renders it as a transparent-fill wrapper
            //    span carrying `-webkit-text-stroke: <width>px` around the
            //    inner painted span (caption-word-renderer.tsx:793-808). A
            //    centered stroke shows only its OUTER half above the fill, so
            //    the visible ring extends width/2 beyond the glyph edge x NOT
            //    the full width the old dilation used (outline rendered 2
            //    thicker than Preview).
            for ol in outlines {
                if ol.width > 0.0 {
                    let w = (ol.width * scale * 0.5).max(0.5);
                    let mut m = base_mask.clone();
                    stamp_dilated(
                        &mut m,
                        region_w,
                        region_h,
                        &placed,
                        rx0 as f64,
                        ry0 as f64,
                        w,
                        reveal_cut_x,
                    );
                    paint_layer!(m, ol.color, opacity, 0i64, 0i64);
                }
            }
        }
    }

    // -- Main glyph pass (topmost x above every effect layer). -------------
    for (outline, sx, sy) in &placed {
        let bounds = outline.px_bounds();

        // Glyph center used for gradient color.
        let gc_x = cx + ((*sx + bounds.width() as f64 * 0.5) - cx) * scale;
        let gc_y = cy + ((*sy + bounds.height() as f64 * 0.5) - cy) * scale;

        let color = match gradient {
            Some(g) => gradient_color_at(g, gc_x, gc_y, bbox),
            None => base_color,
        };

        composite_glyph(
            canvas,
            canvas_w,
            canvas_h,
            outline,
            *sx,
            *sy,
            color,
            opacity,
            reveal_cut_x,
        );
        // Faux-bold: stamp the glyph a small offset to either side to thicken
        // strokes when no real bold face was loaded.
        if bold_offset > 0.0 {
            composite_glyph(
                canvas,
                canvas_w,
                canvas_h,
                outline,
                sx + bold_offset,
                *sy,
                color,
                opacity,
                reveal_cut_x,
            );
            composite_glyph(
                canvas,
                canvas_w,
                canvas_h,
                outline,
                sx - bold_offset,
                *sy,
                color,
                opacity,
                reveal_cut_x,
            );
        }
    }
}

/// Stamp every glyph of the run into `mask` offset around a circle of radius
/// `r` x a dilation used for stroke/outline rings. Union-max semantics keep
/// overlapping stamps from exceeding full coverage; compositing happens once
/// on the finished mask so later glyphs can't overdraw earlier rings.

pub(crate) fn render_word_shadow(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    shadow: BoxShadow,
    off_x: f64,
    off_y: f64,
) {
    let (pad_x, pad_y, border_w) = match &word.word_box {
        Some(b) => (b.padding_x, b.padding_y, b.border.map_or(0.0, |b| b.width)),
        None => (4.0, 2.0, 0.0),
    };
    // Padding invariant (same as word_block_bounds): the box padding seen here
    // is evaluator-resolved, so it must be non-negative and finite.
    if let Some(b) = &word.word_box {
        debug_assert!(
            b.padding_x >= 0.0
                && b.padding_y >= 0.0
                && b.padding_x.is_finite()
                && b.padding_y.is_finite(),
            "resolved box padding must be non-negative and finite, got ({}, {})",
            b.padding_x,
            b.padding_y
        );
    }
    let (r_tl, r_tr, r_bl, r_br) = match &word.word_box {
        Some(b) => (b.radius_tl, b.radius_tr, b.radius_bl, b.radius_br),
        None => (0.0, 0.0, 0.0, 0.0),
    };
    render_rect_shadow(
        canvas,
        canvas_w,
        canvas_h,
        word.x + off_x,
        word.y + off_y,
        word.width,
        word.height,
        pad_x,
        pad_y,
        border_w,
        r_tl,
        r_tr,
        r_bl,
        r_br,
        shadow,
    );
}

/// Signed distance to a rounded rectangle centered at the origin (negative
/// inside). Supports four independent corner radii (tl, tr, bl, br) so the soft
/// shadow silhouette matches Preview's per-corner `border-radius` instead of
/// collapsing to a single averaged radius.

pub(crate) fn render_word_fallback(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    off_x: f64,
    off_y: f64,
) {
    let color = parse_color(&word.color).unwrap_or([255, 255, 255, 255]);
    let char_width = word.font_size * 0.6;

    for (i, _ch) in word.text.chars().enumerate() {
        let x = word.x + off_x - word.width * 0.5 + (i as f64 * char_width);
        let y = word.y + off_y - word.height * 0.5;
        let char_w = char_width as i64;
        let char_h = word.font_size as i64;

        // Draw filled rectangle (50% of char bounding box)
        let fill_w = char_w / 2;
        let fill_h = char_h / 2;
        let offset_x = char_w / 4;
        let offset_y = char_h / 4;

        for dy in 0..fill_h {
            for dx in 0..fill_w {
                let px = x as i64 + offset_x + dx;
                let py = y as i64 + offset_y + dy;

                if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                    continue;
                }

                let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
                if idx + 3 >= canvas.len() {
                    continue;
                }

                let src_a = opacity;
                let dst_a = canvas[idx + 3] as f64 / 255.0;
                let out_a = src_a + dst_a * (1.0 - src_a);
                if out_a > 0.0 {
                    canvas[idx] = ((color[0] as f64 * src_a
                        + canvas[idx] as f64 * dst_a * (1.0 - src_a))
                        / out_a) as u8;
                    canvas[idx + 1] = ((color[1] as f64 * src_a
                        + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
                        / out_a) as u8;
                    canvas[idx + 2] = ((color[2] as f64 * src_a
                        + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
                        / out_a) as u8;
                    canvas[idx + 3] = (out_a * 255.0) as u8;
                }
            }
        }
    }
}
