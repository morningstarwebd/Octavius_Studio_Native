use tracing::warn;

use super::*;
use crate::types::*;

/// Render a single word primitive (shadow, background, glyphs/fallback and
/// decoration) directly into `canvas`, centered on `word.x + off_x`,
/// `word.y + off_y` (word.x/y are the word's center point).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_word_block(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    clip_opacity: f64,
    typography: &EvaluatedTypography,
    font_store: &FontStore,
    frame_idx: u64,
    is_representative: bool,
    off_x: f64,
    off_y: f64,
    scale: f64,
    bbox: (f64, f64, f64, f64),
    reveal_cut_x: Option<f64>,
    skip_style_decoration: bool,
) {
    // Render word background (box model, with shadow layers behind it).
    // When a unified caption group box is present the evaluator has collapsed all
    // per-word backgrounds into it (`caption_group_box`), so per-word backgrounds
    // must be suppressed here — otherwise the clip-level `boxColor` (which the
    // evaluator inherits into every word's `background_color`) would repaint one
    // box per word on top of the single unified box, defeating the fix.
    let shadows: Vec<BoxShadow> = typography
        .shadow_layers
        .iter()
        .copied()
        .chain(
            word.word_box
                .as_ref()
                .and_then(|b| b.shadow)
                .iter()
                .copied(),
        )
        .collect();

    if typography.caption_group_box.is_none() {
        if let Some(box_) = &word.word_box {
            if box_.enabled && box_.opacity > 0.0 {
                for shadow in &shadows {
                    render_word_shadow(canvas, canvas_w, canvas_h, word, *shadow, off_x, off_y);
                }
                render_word_background(
                    canvas,
                    canvas_w,
                    canvas_h,
                    word,
                    box_,
                    clip_opacity,
                    off_x,
                    off_y,
                );
            }
        } else if let Some(ref bg_color) = word.background_color {
            if word.background_opacity > 0.0 {
                if let Some(color) = parse_color(bg_color) {
                    // One path only: a bare per-word `background_color` (Preview
                    // word-highlight with no full box model) is drawn by the same
                    // unified `render_box_at` the box-model path uses. The legacy
                    // highlight box was NOT symmetric padding: it anchored its
                    // top-left at `center - (w/2, h/2)` and added `+8`/`+4` only on
                    // the right/bottom, i.e. it was shifted `+4`/`+2` from the
                    // word centre. We reproduce that exact geometry so deleting
                    // the legacy solid-rect fill changes no export pixels.
                    let box_ = WordBox {
                        enabled: true,
                        color,
                        opacity: word.background_opacity,
                        padding_x: 4.0,
                        padding_y: 2.0,
                        radius_tl: 0.0,
                        radius_tr: 0.0,
                        radius_bl: 0.0,
                        radius_br: 0.0,
                        blur: 0.0,
                        border: None,
                        shadow: None,
                        gradient: None,
                    };
                    for shadow in &shadows {
                        render_word_shadow(canvas, canvas_w, canvas_h, word, *shadow, off_x, off_y);
                    }
                    ROUTE_WORD_CALLS.with(|c| c.set(c.get() + 1));
                    render_box_at(
                        canvas,
                        canvas_w,
                        canvas_h,
                        &box_,
                        word.x + off_x + 4.0,
                        word.y + off_y + 2.0,
                        word.width,
                        word.height,
                        clip_opacity,
                    );
                }
            }
        }
    }

    // Get font for this word with the resolved per-word font style.
    let weight = word.font_weight as u16;
    let font = font_store.get_font(&word.font_family, weight, &word.font_style);

    // Detect when the requested weight/style had to fall back to a lighter /
    // upright face so we can synthesize faux-bold / faux-italic.
    let matched = font_store.get_font_key(&word.font_family, weight, &word.font_style);
    let synthetic_bold = weight >= 700 && matched.as_ref().map(|k| k.weight) < Some(700);
    let synthetic_italic =
        word.font_style == "italic" && matched.as_ref().map(|k| k.style.as_str()) != Some("italic");

    if let Some(font) = font {
        // Resolved effect layers: per-word overrides win over the style arrays.
        let mut strokes: Vec<Stroke> = match word.word_stroke {
            Some(s) => vec![s],
            None if !typography.stroke_layers.is_empty() => typography.stroke_layers.clone(),
            None => typography.stroke.into_iter().collect(),
        };
        // TXT-032B Option A: widest-first paint order (see word_run.rs).
        sort_strokes_for_paint(&mut strokes);
        // Outline effect layers (effects.outline / wordOutlines). Preview
        // renders them as a transparent-fill wrapper span carrying a CENTERED
        // `-webkit-text-stroke` (caption-word-renderer.tsx:793-808), so only
        // the stroke's outer half is visible beyond the fill x the renderer
        // dilates by width/2 to match.
        let outlines: Vec<Stroke> = match word.outline {
            Some(o) => vec![o],
            None if !typography.outline_layers.is_empty() => typography.outline_layers.clone(),
            None => Vec::new(),
        };
        let glows: Vec<Glow> = match word.word_glow {
            Some(g) => {
                // Per-word glows are a caption-only surface and Preview paints
                // them through the same dual-stack loop as clip-level glows
                // (full radius + ×0.4 inner pass). The single Glow slot stores
                // the full-radius entry; derive the second pass here.
                vec![
                    g,
                    Glow {
                        radius: g.radius * 0.4,
                        ..g
                    },
                ]
            }
            None if !typography.glow_layers.is_empty() => typography.glow_layers.clone(),
            None => typography.glow.into_iter().collect(),
        };
        // Glyph text-shadow layers. Precedence (mirrors Preview):
        //   1. an explicit per-word shadow (`wordShadows` map) replaces the
        //      style stack entirely;
        //   2. otherwise ALL `effects.shadow` layers paint, in order.
        // Provenance: clip_eval stamps style layer[0] into `word_shadow`
        // ONLY when no per-word override exists, so word_shadow differing
        // from style[0] ? it IS a per-word override.
        let style_first = typography.glyph_shadow_layers.first();
        let per_word_override = match (&word.word_shadow, style_first) {
            (Some(w), Some(s0)) => (w.x, w.y, w.blur, w.color) != (s0.x, s0.y, s0.blur, s0.color),
            (Some(_), None) => true,
            _ => false,
        };
        let glyph_shadows: Vec<BoxShadow> = if per_word_override {
            word.word_shadow.iter().copied().collect()
        } else if !typography.glyph_shadow_layers.is_empty() {
            typography.glyph_shadow_layers.clone()
        } else {
            Vec::new()
        };
        let gradient = word
            .word_gradient
            .clone()
            .or_else(|| typography.text_gradient.clone());

        // Render with actual font glyphs
        render_word_with_font(
            canvas,
            canvas_w,
            canvas_h,
            word,
            font,
            opacity,
            font_store,
            &strokes,
            &outlines,
            gradient.as_ref(),
            &glows,
            &glyph_shadows,
            off_x,
            off_y,
            scale,
            bbox,
            synthetic_bold,
            synthetic_italic,
            typography.letter_spacing,
            typography.word_spacing,
            reveal_cut_x,
        );
    } else {
        // Effectively unreachable: `get_font` resolves every family to either
        // a loaded font or the bundled Inter fallback. Kept as a defensive
        // last resort (colored rectangles when the store is somehow empty).
        if is_representative {
            warn!(
                "[TEXT_FALLBACK] frame={} word='{}' no font found for family='{}' weight={}",
                frame_idx, word.text, word.font_family, weight
            );
        }
        render_word_fallback(canvas, canvas_w, canvas_h, word, opacity, off_x, off_y);
    }

    // Text decoration (underline / overline / line-through). Resolution order:
    // an explicit `wordDecorations` entry (decoration_override) wins — the
    // word span carries its own decoration in Preview; otherwise the
    // style-level decoration applies unless the line-continuous run pass
    // (draw_run_decoration) already drew it. The style-inherited
    // `word.underline`/`word.strikethrough` diagnostic flags are NOT consulted
    // here: the evaluator folds the style decoration into every word, so
    // reading them would double-draw and break consolidation.
    let word_deco = word
        .decoration_override
        .as_deref()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let decoration = if !word_deco.is_empty() && word_deco != "none" {
        word_deco
    } else if skip_style_decoration {
        "none".to_string()
    } else {
        typography.text_decoration.to_ascii_lowercase()
    };
    if decoration != "none" {
        for token in decoration.split_whitespace() {
            render_word_decoration(
                canvas,
                canvas_w,
                canvas_h,
                word,
                opacity,
                token,
                &word.color,
                off_x,
                off_y,
                scale,
            );
        }
    }
}

/// Render a word that needs a composited pass — non-zero animation rotation
/// and/or per-word blur (e.g. wordReveal). The entire word primitive
/// (background, shadow, glyphs and decoration) is drawn into a temporary
/// buffer covering the word's bounding region, blurred and/or rotated around
/// the word centre, then composited back onto the canvas.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_word_composited(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    clip_opacity: f64,
    typography: &EvaluatedTypography,
    font_store: &FontStore,
    frame_idx: u64,
    is_representative: bool,
    off_x: f64,
    off_y: f64,
    scale: f64,
    rotation_deg: f64,
    blur_radius: f64,
    bbox: (f64, f64, f64, f64),
    reveal_cut_x: Option<f64>,
    skip_style_decoration: bool,
) {
    let (bx, by, bx1, by1) = word_block_bounds(word, typography, off_x, off_y, scale);
    let bx = bx - blur_radius;
    let by = by - blur_radius;
    let bx1 = bx1 + blur_radius;
    let by1 = by1 + blur_radius;
    let lw = (bx1 - bx).ceil().max(1.0) as u32;
    let lh = (by1 - by).ceil().max(1.0) as u32;

    let mut buffer = vec![0u8; (lw as usize) * (lh as usize) * 4];

    let mut shifted = word.clone();
    shifted.x -= bx;
    shifted.y -= by;

    render_word_block(
        &mut buffer,
        lw,
        lh,
        &shifted,
        opacity,
        clip_opacity,
        typography,
        font_store,
        frame_idx,
        is_representative,
        off_x,
        off_y,
        scale,
        (bbox.0 - bx, bbox.1 - by, bbox.2 - bx, bbox.3 - by),
        // The cut is an absolute canvas x; the shifted buffer starts at bx.
        reveal_cut_x.map(|c| c - bx),
        skip_style_decoration,
    );

    if blur_radius > 0.0 {
        let radius = (blur_radius.round() as u32).max(1);
        ner_effects::blur::gaussian_blur(&mut buffer, lw, lh, radius);
    }

    if rotation_deg != 0.0 {
        let center_x = word.x + off_x;
        let center_y = word.y + off_y;
        composite_rotated(
            canvas,
            canvas_w,
            canvas_h,
            &buffer,
            lw,
            lh,
            center_x,
            center_y,
            rotation_deg.to_radians(),
        );
    } else {
        composite_rect(canvas, canvas_w, canvas_h, &buffer, lw, lh, bx, by);
    }
}

/// Composite `src` (an `lw`x`lh` RGBA buffer) into `canvas` at `(dst_x, dst_y)`
/// with source-over alpha compositing.
pub(crate) fn composite_rect(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_x: f64,
    dst_y: f64,
) {
    for y in 0..src_h {
        for x in 0..src_w {
            let si = ((y * src_w + x) * 4) as usize;
            let src_a = src[si + 3] as f64 / 255.0;
            if src_a <= 0.0 {
                continue;
            }
            let px = dst_x as i64 + x as i64;
            let py = dst_y as i64 + y as i64;
            if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                continue;
            }
            let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                canvas[idx] = ((src[si] as f64 * src_a
                    + canvas[idx] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 1] = ((src[si + 1] as f64 * src_a
                    + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 2] = ((src[si + 2] as f64 * src_a
                    + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Bounding region (in canvas coordinates) covering the full word primitive:
/// glyphs/decoration, background box (padding + border), shadow, plus padding
/// for scaled glyphs, stroke, glow and font overhang.
///
/// The container-level animation transform (`typography.dynamic`) is applied
/// here too x `render_text` folds it into every word's offset/scale, so a
/// bounds region computed from STATIC positions would clip both glyphs and the
/// group box whenever an entrance/container animation is mid-flight.
pub(crate) fn dynamic_container_xform(
    typography: &EvaluatedTypography,
) -> Option<(f64, f64, f64, f64, f64, f64, f64)> {
    let dyn_state = typography.dynamic.as_ref()?;
    if typography.words.is_empty() {
        return None;
    }
    let (bx0, by0, bx1, by1) = typography.words.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(x0, y0, x1, y1), w| {
            (
                x0.min(w.x - w.width * 0.5),
                y0.min(w.y - w.height * 0.5),
                x1.max(w.x + w.width * 0.5),
                y1.max(w.y + w.height * 0.5),
            )
        },
    );
    let rad = dyn_state.container_rotation_deg.to_radians();
    Some((
        (bx0 + bx1) * 0.5,
        (by0 + by1) * 0.5,
        rad.cos(),
        rad.sin(),
        dyn_state.container_scale,
        dyn_state.container_translate_x,
        dyn_state.container_translate_y,
    ))
}

/// Map one point through the container similarity returned by
/// [`dynamic_container_xform`] (identical math to the per-word mapping in
/// `render_text`).
pub(crate) fn apply_container_xform(
    x: f64,
    y: f64,
    xf: &(f64, f64, f64, f64, f64, f64, f64),
) -> (f64, f64) {
    let (px, py, cos_r, sin_r, scale, tx, ty) = *xf;
    let dx = x - px;
    let dy = y - py;
    (
        px + (dx * cos_r - dy * sin_r) * scale + tx,
        py + (dx * sin_r + dy * cos_r) * scale + ty,
    )
}

/// Expand an axis-aligned bounds rect to cover its image under the container
/// similarity (conservative AABB over the four transformed corners).
pub(crate) fn expand_bounds_by_container(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    xf: &(f64, f64, f64, f64, f64, f64, f64),
) -> (f64, f64, f64, f64) {
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    let mut nx0 = f64::MAX;
    let mut ny0 = f64::MAX;
    let mut nx1 = f64::MIN;
    let mut ny1 = f64::MIN;
    for (cx, cy) in corners {
        let (tx, ty) = apply_container_xform(cx, cy, xf);
        nx0 = nx0.min(tx);
        ny0 = ny0.min(ty);
        nx1 = nx1.max(tx);
        ny1 = ny1.max(ty);
    }
    (nx0, ny0, nx1, ny1)
}

pub(crate) fn word_block_bounds(
    word: &WordLayout,
    typography: &EvaluatedTypography,
    off_x: f64,
    off_y: f64,
    scale: f64,
) -> (f64, f64, f64, f64) {
    // When a unified caption group box is active, the per-word background
    // (padding/border/radius) and the box drop-shadow are drawn ONCE at the run
    // level (`draw_caption_group_background` / the GPU builder's group box).
    // The per-word raster texture must therefore contain only the glyph run
    // (plus any per-word stroke/glow) — never the box padding or the group's
    // shadow. Otherwise every word would re-draw its own padded/shadowed box.
    let group_box_active = typography.caption_group_box.is_some();
    let (pad_x, pad_y, border_w) = if group_box_active {
        (0.0, 0.0, 0.0)
    } else {
        // Resolved box geometry: padding + border from the word box model when
        // present. Legacy (box-less) backgrounds kept their +8/+4 padding — map
        // that to the equivalent resolved padding so the region still covers it.
        match &word.word_box {
            Some(b) => (b.padding_x, b.padding_y, b.border.map_or(0.0, |b| b.width)),
            None => (4.0, 2.0, 0.0),
        }
    };
    // Padding invariant: padding is RESOLVED by the evaluator (from the box
    // model, with containerPaddingX/Y as the legacy fallback), never a
    // renderer magic number. Negative or NaN padding would silently shift the
    // box away from Preview, so validate the resolved value in debug builds.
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
    let mut x0 = word.x + off_x - word.width * 0.5 - pad_x - border_w;
    let mut y0 = word.y + off_y - word.height * 0.5 - pad_y - border_w;
    let mut x1 = x0 + word.width + 2.0 * (pad_x + border_w);
    let mut y1 = y0 + word.height + 2.0 * (pad_y + border_w);

    // Glyph shadows (effects.shadow) live on the glyphs themselves — they
    // must expand the raster bounds even when a unified group box is active
    // (the group box only owns the BOX drop-shadow). Box shadows are skipped
    // when the group box draws them once at run level to avoid double-paint.
    // For composited (rotated/blurred) words the buffer is rotated around the
    // word center, so shadow extents must expand symmetrically to keep the
    // buffer centered; otherwise the glyph shifts off-center after rotation.
    let rot = word.rotation + word.anim_rotation;
    let blur_v = word.blur + word.anim_blur;
    let is_composited = rot != 0.0 || blur_v != 0.0;
    for shadow in typography
        .glyph_shadow_layers
        .iter()
        .chain(word.word_shadow.iter())
    {
        if is_composited {
            let dx = shadow.x.abs() + shadow.blur * 1.5;
            let dy = shadow.y.abs() + shadow.blur * 1.5;
            x0 -= dx;
            x1 += dx;
            y0 -= dy;
            y1 += dy;
        } else {
            let sx0 = x0 + shadow.x - shadow.blur * 1.5;
            let sy0 = y0 + shadow.y - shadow.blur * 1.5;
            x0 = x0.min(sx0);
            y0 = y0.min(sy0);
            x1 = x1.max(sx0 + word.width + 2.0 * (pad_x + border_w) + 2.0 * shadow.blur * 1.5);
            y1 = y1.max(sy0 + word.height + 2.0 * (pad_y + border_w) + 2.0 * shadow.blur * 1.5);
        }
    }
    if !group_box_active {
        for shadow in typography
            .shadow_layers
            .iter()
            .chain(word.word_box.as_ref().and_then(|b| b.shadow).iter())
        {
            let sx0 = x0 + shadow.x - shadow.blur * 1.5;
            let sy0 = y0 + shadow.y - shadow.blur * 1.5;
            x0 = x0.min(sx0);
            y0 = y0.min(sy0);
            x1 = x1.max(sx0 + word.width + 2.0 * (pad_x + border_w) + 2.0 * shadow.blur * 1.5);
            y1 = y1.max(sy0 + word.height + 2.0 * (pad_y + border_w) + 2.0 * shadow.blur * 1.5);
        }
    }

    let spread = (scale - 1.0).abs() * word.width.max(word.height) * 0.5;
    // Per-word stroke/glow overrides win over the style layer arrays.
    let stroke_w = word
        .word_stroke
        .map_or_else(
            || {
                typography
                    .stroke_layers
                    .iter()
                    .map(|s| s.width)
                    .fold(0.0, f64::max)
            },
            |s| s.width,
        )
        .max(typography.stroke.map_or(0.0, |s| s.width));
    let glow_r = word
        .word_glow
        .map_or_else(
            || {
                typography
                    .glow_layers
                    .iter()
                    .map(|g| g.radius)
                    .fold(0.0, f64::max)
            },
            |g| g.radius,
        )
        .max(typography.glow.map_or(0.0, |g| g.radius));
    // Outline effect extends a full width OUTSIDE the glyph edge — same
    // override rule as strokes (per-word > style layers).
    let outline_w = word.outline.map_or_else(
        || {
            typography
                .outline_layers
                .iter()
                .map(|s| s.width)
                .fold(0.0, f64::max)
        },
        |o| o.width,
    );
    let pad = spread + stroke_w + glow_r + outline_w + word.font_size * 0.5 + 2.0;

    let (bx0, by0, bx1, by1) = (x0 - pad, y0 - pad, x1 + pad, y1 + pad);
    match dynamic_container_xform(typography) {
        Some(xf) => expand_bounds_by_container(bx0, by0, bx1, by1, &xf),
        None => (bx0, by0, bx1, by1),
    }
}

/// Composite `src` (an `lw`x`lh` RGBA buffer) into `canvas` rotated by
/// `angle_rad` around `(center_x, center_y)` using inverse-mapped bilinear
/// sampling.
pub(crate) fn composite_rotated(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    center_x: f64,
    center_y: f64,
    angle_rad: f64,
) {
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let src_cx = src_w as f64 * 0.5;
    let src_cy = src_h as f64 * 0.5;

    let half_w = src_w as f64 * 0.5;
    let half_h = src_h as f64 * 0.5;
    let rx = half_w * cos_a.abs() + half_h * sin_a.abs();
    let ry = half_w * sin_a.abs() + half_h * cos_a.abs();

    let x0 = (center_x - rx).floor() as i64;
    let y0 = (center_y - ry).floor() as i64;
    let x1 = (center_x + rx).ceil() as i64;
    let y1 = (center_y + ry).ceil() as i64;

    for py in y0..y1 {
        for px in x0..x1 {
            if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                continue;
            }

            let dx = px as f64 - center_x;
            let dy = py as f64 - center_y;
            let sx = cos_a * dx + sin_a * dy + src_cx;
            let sy = -sin_a * dx + cos_a * dy + src_cy;
            if sx < -0.5 || sy < -0.5 || sx >= src_w as f64 + 0.5 || sy >= src_h as f64 + 0.5 {
                continue;
            }

            let sx_clamped = sx.clamp(0.0, (src_w - 1) as f64);
            let sy_clamped = sy.clamp(0.0, (src_h - 1) as f64);
            let x0i = sx_clamped.floor() as usize;
            let y0i = sy_clamped.floor() as usize;
            let x1i = (x0i + 1).min(src_w as usize - 1);
            let y1i = (y0i + 1).min(src_h as usize - 1);
            let fx = sx_clamped - x0i as f64;
            let fy = sy_clamped - y0i as f64;

            let i00 = (y0i * src_w as usize + x0i) * 4;
            let i10 = (y0i * src_w as usize + x1i) * 4;
            let i01 = (y1i * src_w as usize + x0i) * 4;
            let i11 = (y1i * src_w as usize + x1i) * 4;

            let mut r = 0.0f64;
            let mut g = 0.0f64;
            let mut b = 0.0f64;
            let mut a = 0.0f64;
            for c in 0..4 {
                let v00 = src[i00 + c] as f64;
                let v10 = src[i10 + c] as f64;
                let v01 = src[i01 + c] as f64;
                let v11 = src[i11 + c] as f64;
                let top = v00 * (1.0 - fx) + v10 * fx;
                let bot = v01 * (1.0 - fx) + v11 * fx;
                let v = top * (1.0 - fy) + bot * fy;
                match c {
                    0 => r = v,
                    1 => g = v,
                    2 => b = v,
                    _ => a = v,
                }
            }

            let src_a = a / 255.0;
            if src_a <= 0.0 {
                continue;
            }
            let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                canvas[idx] =
                    ((r * src_a + canvas[idx] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
                canvas[idx + 1] =
                    ((g * src_a + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
                canvas[idx + 2] =
                    ((b * src_a + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Composite a single glyph at `px`,`py` (top-left of its pixel bounds) into the
/// canvas with `color` and a per-glyph coverage multiplier.
///
/// `reveal_cut_x` x reveal technology mask (horizontal wipe): pixels at or
/// right of the cut are skipped, giving a pixel-exact CSS `clip-path: inset`
/// equivalent. `None` = unmasked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn composite_glyph(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    outline: &ab_glyph::OutlinedGlyph,
    px: f64,
    py: f64,
    color: [u8; 4],
    opacity: f64,
    reveal_cut_x: Option<f64>,
) {
    outline.draw(|x, y, coverage| {
        let ax = px as i64 + x as i64;
        let ay = py as i64 + y as i64;

        if ax < 0 || ax >= canvas_w as i64 || ay < 0 || ay >= canvas_h as i64 {
            return;
        }

        // Reveal wipe: exact per-pixel column cut.
        if let Some(cut) = reveal_cut_x {
            if ax as f64 >= cut {
                return;
            }
        }

        // Pixel coverage is a fraction of the pixel; ab_glyph can report values
        // above 1.0 where a glyph's contours overlap in the same pixel (e.g.
        // counters). Clamp so a single glyph pass never exceeds the requested
        // opacity — matches browser rasterization, keeps alpha ≤ opacity * 255.
        let src_a = coverage.clamp(0.0, 1.0) * opacity as f32;
        if src_a <= 0.0 {
            return;
        }

        let idx = ((ay as u32 * canvas_w + ax as u32) * 4) as usize;
        if idx + 3 >= canvas.len() {
            return;
        }

        let dst_a = canvas[idx + 3] as f64 / 255.0;
        let out_a = src_a as f64 + dst_a * (1.0 - src_a as f64);
        if out_a > 0.0 {
            canvas[idx] = ((color[0] as f64 * src_a as f64
                + canvas[idx] as f64 * dst_a * (1.0 - src_a as f64))
                / out_a) as u8;
            canvas[idx + 1] = ((color[1] as f64 * src_a as f64
                + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a as f64))
                / out_a) as u8;
            canvas[idx + 2] = ((color[2] as f64 * src_a as f64
                + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a as f64))
                / out_a) as u8;
            canvas[idx + 3] = (out_a * 255.0) as u8;
        }
    });
}

/// Stamp a glyph's coverage into a single-channel alpha mask (union/max of
/// overlapping coverage). Coordinates are top-left of the glyph's pixel bounds
/// in mask space. `cut_x` optionally clips columns at/right of a reveal wipe
/// (already in mask space).

pub fn word_block_bounds_for_trace(
    word: &WordLayout,
    typography: &EvaluatedTypography,
) -> (f64, f64, f64, f64) {
    // Legacy box-less invariant (Phase 4): for NORMAL Text/Caption exports the
    // evaluator always resolves a WordBox for any word that has a background
    // (`resolve_word_box` forces `enabled` when a legacy background color is
    // present). A word carrying a background but no box here means export raster
    // geometry would silently depend on the hardcoded +4/+2 legacy padding
    // instead of the resolved box model. Only directly-constructed WordLayouts
    // (unit tests) may skip the box, so this proves the legacy path is
    // unreachable for evaluated export geometry. Ping this if you hit it: the
    // word came from a clip that mixes a legacy background with a disabled box.
    // The unified caption group box is a legitimate case where a word carries
    // an inherited `background_color` but no per-word `word_box`: the background
    // is drawn once at the run level (see word_block_bounds / draw_caption_group_background).
    debug_assert!(
        word.word_box.is_some()
            || word.background_color.is_none()
            || typography.caption_group_box.is_some(),
        "legacy box-less padded background for word '{}': evaluated exports must resolve a WordBox",
        word.text
    );
    let off_x = word.anim_offset_x + word.offset_x;
    let off_y = word.anim_offset_y + word.offset_y;
    let scale = if word.anim_scale > 0.0 {
        word.anim_scale
    } else {
        1.0
    } * word.scale;
    let rotation = word.rotation + word.anim_rotation;
    let blur = word.blur + word.anim_blur;

    let (x0, y0, x1, y1) = word_block_bounds(word, typography, off_x, off_y, scale);

    // Rotation over-extent: a rotated rect needs extra margin equal to the
    // difference between its half-diagonal and half-min-extent, so the
    // rasterized texture holds the rotated word without clipping.
    let rot_pad = if rotation != 0.0 {
        let rad = rotation.to_radians();
        let ex = (x1 - x0) * 0.5;
        let ey = (y1 - y0) * 0.5;
        let nx = ex * rad.cos().abs() + ey * rad.sin().abs();
        let ny = ex * rad.sin().abs() + ey * rad.cos().abs();
        (nx - ex).max(ny - ey)
    } else {
        0.0
    };

    let pad = rot_pad + blur;
    match dynamic_container_xform(typography) {
        Some(xf) => expand_bounds_by_container(x0 - pad, y0 - pad, x1 + pad, y1 + pad, &xf),
        None => (x0 - pad, y0 - pad, x1 + pad, y1 + pad),
    }
}
