use super::*;
use crate::types::*;
use tracing::debug;

/// Render a soft drop shadow behind a box, given its content rect (center
/// `content_x,content_y` + content size `content_w,content_h`) plus the resolved
/// padding/border/radius. Blurred rounded-rect (SDF Gaussian falloff) — a faithful
/// analogue of the browser's `box-shadow` blur. Shared by per-word boxes and the
/// unified caption group box.
pub(crate) fn render_rect_shadow(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    content_x: f64,
    content_y: f64,
    content_w: f64,
    content_h: f64,
    pad_x: f64,
    pad_y: f64,
    border_w: f64,
    radius_tl: f64,
    radius_tr: f64,
    radius_bl: f64,
    radius_br: f64,
    shadow: BoxShadow,
) {
    // Inner (hard) rounded-rect = the box geometry, offset by the shadow vector.
    let inner_w = content_w + 2.0 * (pad_x + border_w);
    let inner_h = content_h + 2.0 * (pad_y + border_w);
    let inner_left = content_x - content_w * 0.5 - pad_x - border_w + shadow.x;
    let inner_top = content_y - content_h * 0.5 - pad_y - border_w + shadow.y;
    let sigma = (shadow.blur * 0.5).max(0.5);
    let base = shadow.color[3] as f64 / 255.0;
    if base <= 0.0 {
        return;
    }

    // Bounds cover the visible Gaussian tail (~3σ ≈ 1.5·blur).
    let x0 = (inner_left - shadow.blur * 1.5).floor() as i64;
    let y0 = (inner_top - shadow.blur * 1.5).floor() as i64;
    let x1 = (inner_left + inner_w + shadow.blur * 1.5).ceil() as i64;
    let y1 = (inner_top + inner_h + shadow.blur * 1.5).ceil() as i64;
    let cx = inner_left + inner_w * 0.5;
    let cy = inner_top + inner_h * 0.5;
    // Original box center (for outer-only clipping) — CSS box-shadow is
    // outside the border-box, so any shadow pixel that falls inside the
    // original box must be skipped (otherwise a translucent box would wash).
    let box_cx = content_x;
    let box_cy = content_y;

    for py in y0..y1 {
        for px in x0..x1 {
            if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                continue;
            }
            // Clip to outside the original border-box (outer-only).
            let bx = px as f64 - box_cx;
            let by = py as f64 - box_cy;
            let box_sdf = rounded_rect_sdf(
                bx, by, inner_w, inner_h, radius_tl, radius_tr, radius_bl, radius_br,
            );
            if box_sdf <= 0.0 {
                continue;
            }
            let lx = px as f64 - cx;
            let ly = py as f64 - cy;
            let sdf = rounded_rect_sdf(
                lx, ly, inner_w, inner_h, radius_tl, radius_tr, radius_bl, radius_br,
            );
            let alpha = if sdf <= 0.0 {
                base
            } else {
                let profile = (-0.5 * (sdf / sigma).powi(2)).exp();
                profile * base
            };
            if alpha <= 0.0 {
                continue;
            }
            let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
            if idx + 3 >= canvas.len() {
                continue;
            }
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = alpha + dst_a * (1.0 - alpha);
            if out_a > 0.0 {
                canvas[idx] = ((shadow.color[0] as f64 * alpha
                    + canvas[idx] as f64 * dst_a * (1.0 - alpha))
                    / out_a) as u8;
                canvas[idx + 1] = ((shadow.color[1] as f64 * alpha
                    + canvas[idx + 1] as f64 * dst_a * (1.0 - alpha))
                    / out_a) as u8;
                canvas[idx + 2] = ((shadow.color[2] as f64 * alpha
                    + canvas[idx + 2] as f64 * dst_a * (1.0 - alpha))
                    / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Render a soft shadow rectangle behind the word background (delegates to the
/// shared `render_rect_shadow` with the word's resolved box geometry).

pub(crate) fn rounded_rect_sdf(
    px: f64,
    py: f64,
    w: f64,
    h: f64,
    r_tl: f64,
    r_tr: f64,
    r_bl: f64,
    r_br: f64,
) -> f64 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let max_r = (w.min(h) * 0.5).max(0.0);
    // Pick the corner radius for the quadrant the point lies in (+x right, +y down).
    let r = if px >= 0.0 && py >= 0.0 {
        r_br
    } else if px >= 0.0 && py < 0.0 {
        r_tr
    } else if px < 0.0 && py >= 0.0 {
        r_bl
    } else {
        r_tl
    }
    .clamp(0.0, max_r);
    let qx = px.abs() - (half_w - r);
    let qy = py.abs() - (half_h - r);
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    let outside = (ax * ax + ay * ay).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

/// Draw a box-model background at an explicit *content* rect (the inner area
/// the text occupies). Padding + border extend outward from this rect, mirroring
/// Preview's `boxRadius` semantics. Shared by per-word backgrounds and the
/// caption group background (`splitBlocks` / `stackedLines` / `doubleLine`),
/// which paint one box behind the whole container or behind each line.
pub(crate) fn render_box_at(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    box_: &WordBox,
    content_x: f64,
    content_y: f64,
    content_w: f64,
    content_h: f64,
    clip_opacity: f64,
) {
    if !(box_.enabled && box_.opacity > 0.0) {
        return;
    }
    let border_w = box_.border.map_or(0.0, |b| b.width);
    let x = content_x - content_w * 0.5 - box_.padding_x - border_w;
    let y = content_y - content_h * 0.5 - box_.padding_y - border_w;
    let w = content_w + 2.0 * (box_.padding_x + border_w);
    let h = content_h + 2.0 * (box_.padding_y + border_w);

    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let x1 = (x + w).ceil() as i64;
    let y1 = (y + h).ceil() as i64;

    let radii = css_scaled_radii(
        w,
        h,
        (
            box_.radius_tl,
            box_.radius_tr,
            box_.radius_bl,
            box_.radius_br,
        ),
    );
    let bg_a = box_.opacity * clip_opacity;

    for py in y0..y1 {
        for px in x0..x1 {
            let lx = px as f64 - x;
            let ly = py as f64 - y;
            let cov = rounded_rect_coverage(lx, ly, w, h, radii);
            if cov <= 0.0 {
                continue;
            }
            // Fill: solid box color or box gradient.
            let color = match &box_.gradient {
                Some(g) => box_gradient_at(g, lx, ly, w, h),
                None => box_.color,
            };
            composite_src_over(canvas, canvas_w, canvas_h, px, py, color, bg_a * cov);
        }
    }

    // Border ring: pixels inside the outer rounded rect but outside the inner
    // rect inset by the border width (corner radii shrink accordingly). The
    // ring is anti-aliased with the same subsampled coverage.
    if let Some(b) = &box_.border {
        if b.width > 0.0 {
            let bw = b.width;
            let inner_radii = css_scaled_radii(
                w - 2.0 * bw,
                h - 2.0 * bw,
                (
                    (box_.radius_tl - bw).max(0.0),
                    (box_.radius_tr - bw).max(0.0),
                    (box_.radius_bl - bw).max(0.0),
                    (box_.radius_br - bw).max(0.0),
                ),
            );
            for py in y0..y1 {
                for px in x0..x1 {
                    let lx = px as f64 - x;
                    let ly = py as f64 - y;
                    const OFFS: [(f64, f64); 4] =
                        [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
                    let mut hits = 0u32;
                    for (dx, dy) in OFFS {
                        let sx = lx + dx;
                        let sy = ly + dy;
                        if corner_contains(sx, sy, w, h, radii.0, radii.1, radii.2, radii.3)
                            && !corner_contains(
                                sx - bw,
                                sy - bw,
                                w - 2.0 * bw,
                                h - 2.0 * bw,
                                inner_radii.0,
                                inner_radii.1,
                                inner_radii.2,
                                inner_radii.3,
                            )
                        {
                            hits += 1;
                        }
                    }
                    let cov = hits as f64 / 4.0;
                    if cov > 0.0 {
                        composite_src_over(canvas, canvas_w, canvas_h, px, py, b.color, bg_a * cov);
                    }
                }
            }
        }
    }
}

/// Per-word box-model background (delegates to `render_box_at` with the word's
/// content rect). This is the ONLY per-word background path — bare
/// `background_color` highlights and full `word_box` overrides both route here.
pub(crate) fn render_word_background(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    box_: &WordBox,
    clip_opacity: f64,
    off_x: f64,
    off_y: f64,
) {
    ROUTE_WORD_CALLS.with(|c| c.set(c.get() + 1));
    if crate::diag::diag_enabled() {
        debug!(
            "[TEXT_RENDER_ROUTE] ENTER render_word_background (per-word box model) word={} opacity={:.2}",
            word.index, box_.opacity
        );
    }
    render_box_at(
        canvas,
        canvas_w,
        canvas_h,
        box_,
        word.x + off_x,
        word.y + off_y,
        word.width,
        word.height,
        clip_opacity,
    );
}

/// Draw the caption group background for the "boxed" modes (`splitBlocks` /
/// `stackedLines` / `doubleLine`). `splitBlocks` paints ONE box behind the
/// whole caption; `stackedLines` / `doubleLine` paint one per line. The box is
/// the clip-level container box (`EvaluatedTypography.caption_group_box`), which
/// the evaluator resolves from the `box*` details. Drawn behind the words, with
/// per-word backgrounds suppressed for these modes.
pub(crate) fn draw_caption_group_background(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    typography: &EvaluatedTypography,
    group_box: &WordBox,
    clip_opacity: f64,
) {
    ROUTE_GROUP_CALLS.with(|c| c.set(c.get() + 1));
    if crate::diag::diag_enabled() {
        emit_route(format!(
            "[TEXT_RENDER_ROUTE] ENTER draw_caption_group_background (Path A: unified group box) opacity={:.2}",
            group_box.opacity
        ));
    }
    let mode = typography.layout.word_behavior.as_str();
    // Geometry parity: Preview's container is `fit-content` around the WHOLE
    // laid-out block (caption-word-renderer.tsx:1017) — the background strip
    // does NOT shrink to the currently spoken word. Union every word of the
    // block (or of each line for the per-line pill modes); only line-pill
    // VISIBILITY follows karaoke state (`isActive || isAppeared`, :1313).
    let all_words: Vec<&WordLayout> = typography.words.iter().collect();
    if all_words.is_empty() {
        return;
    }

    // Group word content boxes into one or more rects (content area only; the
    // box padding/border extend outward inside `render_box_at`).
    let mut rects: Vec<(f64, f64, f64, f64)> = Vec::new();
    if mode == "splitBlocks" || mode == "plain" {
        // One box spanning the entire run (the whole block for multi-line plain
        // text) — matching Preview's "text run background".
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for w in &all_words {
            x0 = x0.min(w.x - w.width * 0.5);
            y0 = y0.min(w.y - w.height * 0.5);
            x1 = x1.max(w.x + w.width * 0.5);
            y1 = y1.max(w.y + w.height * 0.5);
        }
        rects.push((x0, y0, x1 - x0, y1 - y0));
    } else {
        use std::collections::BTreeMap;
        let mut by_line: BTreeMap<u32, (f64, f64, f64, f64)> = BTreeMap::new();
        let mut line_visible: BTreeMap<u32, bool> = BTreeMap::new();
        for w in &all_words {
            let e = by_line
                .entry(w.line_index)
                .or_insert((f64::MAX, f64::MAX, f64::MIN, f64::MIN));
            e.0 = e.0.min(w.x - w.width * 0.5);
            e.1 = e.1.min(w.y - w.height * 0.5);
            e.2 = e.2.max(w.x + w.width * 0.5);
            e.3 = e.3.max(w.y + w.height * 0.5);
            *line_visible.entry(w.line_index).or_insert(false) |= w.is_active || w.is_appeared;
        }
        for (line_idx, (x0, y0, x1, y1)) in by_line {
            if line_visible.get(&line_idx).copied().unwrap_or(false) {
                rects.push((x0, y0, x1 - x0, y1 - y0));
            }
        }
    }

    // Container animation transform (entrance/pop animations): Preview moves
    // the WHOLE text element (box + glyphs) through one CSS wrapper transform.
    // The native renderer folds it per-word into glyph offsets, so the group
    // box rects must map through the SAME similarity or the box stays behind
    // at the static position while the text flies away from it.
    let container_xf = dynamic_container_xform(typography);

    // Half-leading / ink-center correction: DOM distributes lineHeight
    // half-leading equally above/below the glyph ink, while the native
    // union rect is centered on the line box (w.y ± h/2). The glyph ink
    // center sits slightly above the line-box center (ascent > descent),
    // so a symmetric padded box appears to extend more below the text.
    // Shift the unified box up by a small fraction of fontSize to align
    // the padded box's visual center with the ink center (matches preview).
    let line_h = if typography.line_height > 0.0 {
        typography.line_height
    } else {
        typography.font_size * 1.2
    };
    let _lead = (line_h - typography.font_size).max(0.0);
    // Empirical ink-center offset: ~6% of fontSize for Inter-like metrics
    // (ascent ≈ 0.8*em, descent ≈ 0.2*em). Keeps box visually centered.
    let y_correct = typography.font_size * 0.06;

    for (rx, ry, rw, rh) in rects {
        // Apply vertical centering correction (upwards).
        let ry = ry - y_correct;
        let (rx, ry, rw, rh) = match container_xf {
            Some(ref xf) => {
                // Map the rect center through the similarity; expand
                // half-extents conservatively for scale and rotation so the
                // axis-aligned box still covers its rotated image.
                let (cx_t, cy_t) = apply_container_xform(rx + rw * 0.5, ry + rh * 0.5, xf);
                let (_, _, cos_r, sin_r, scale, _, _) = *xf;
                let s = scale.abs();
                let hw = (rw * 0.5 * cos_r.abs() + rh * 0.5 * sin_r.abs()) * s;
                let hh = (rw * 0.5 * sin_r.abs() + rh * 0.5 * cos_r.abs()) * s;
                (cx_t - hw, cy_t - hh, hw * 2.0, hh * 2.0)
            }
            None => (rx, ry, rw, rh),
        };
        // Drop shadow behind the unified box (the group box carries the
        // clip-level `effects.shadow` / `boxShadow`, attached by the evaluator).
        // Previously `render_box_at` only painted fill+border, so the unified box
        // rendered with no shadow — the per-word legacy path was the only thing
        // drawing it, which over-painted the single box with per-word boxes.
        if let Some(sh) = group_box.shadow {
            let border_w = group_box.border.map_or(0.0, |b| b.width);
            render_rect_shadow(
                canvas,
                canvas_w,
                canvas_h,
                rx + rw * 0.5,
                ry + rh * 0.5,
                rw,
                rh,
                group_box.padding_x,
                group_box.padding_y,
                border_w,
                group_box.radius_tl,
                group_box.radius_tr,
                group_box.radius_bl,
                group_box.radius_br,
                sh,
            );
        }
        render_box_at(
            canvas,
            canvas_w,
            canvas_h,
            group_box,
            rx + rw * 0.5,
            ry + rh * 0.5,
            rw,
            rh,
            clip_opacity,
        );
    }
}

/// Exact CSS border-radius interior test. Radii MUST already be resolved with
/// the S5.5 proportional scale (see below) so adjacent arcs never overlap x
/// under that invariant each corner's arc lives entirely inside its
/// `rr` influence square, and the interior is:
///   outside every influence square ? plain edge/center (inside)
///   inside one influence square    ? inside iff within that corner's circle
///
/// (The previous quadrant-at-w/2,h/2 split was wrong whenever a radius
/// exceeded half the box dimension x e.g. TL=120 on a 148px-tall box: the TL
/// arc sweeps past the mid-line into the "BL quadrant", whose tiny radius
/// then wrongly filled the chopped-off part of the curve.)
pub(crate) fn corner_contains(
    lx: f64,
    ly: f64,
    w: f64,
    h: f64,
    r_tl: f64,
    r_tr: f64,
    r_bl: f64,
    r_br: f64,
) -> bool {
    // Out-of-bounds points are outside the rect. Without this guard the
    // influence checks below silently report "inside" for negative
    // coordinates (e.g. the border ring's inset inner-rect test).
    if lx < 0.0 || ly < 0.0 || lx > w || ly > h {
        return false;
    }
    // TL
    if lx < r_tl && ly < r_tl {
        let dx = lx - r_tl;
        let dy = ly - r_tl;
        return dx * dx + dy * dy <= r_tl * r_tl;
    }
    // TR
    if lx > w - r_tr && ly < r_tr {
        let dx = lx - (w - r_tr);
        let dy = ly - r_tr;
        return dx * dx + dy * dy <= r_tr * r_tr;
    }
    // BL
    if lx < r_bl && ly > h - r_bl {
        let dx = lx - r_bl;
        let dy = ly - (h - r_bl);
        return dx * dx + dy * dy <= r_bl * r_bl;
    }
    // BR
    if lx > w - r_br && ly > h - r_br {
        let dx = lx - (w - r_br);
        let dy = ly - (h - r_br);
        return dx * dx + dy * dy <= r_br * r_br;
    }
    true
}

/// Resolve radii with the CSS S5.5 proportional scale for a `wh` box.
pub(crate) fn css_scaled_radii(
    w: f64,
    h: f64,
    radii: (f64, f64, f64, f64),
) -> (f64, f64, f64, f64) {
    let (r_tl, r_tr, r_bl, r_br) = radii;
    let mut f = 1.0f64;
    for (edge, sum) in [
        (w, r_tl + r_tr),
        (w, r_bl + r_br),
        (h, r_tl + r_bl),
        (h, r_tr + r_br),
    ] {
        if sum > edge {
            f = f.min(edge / sum);
        }
    }
    (
        (r_tl * f).max(0.0),
        (r_tr * f).max(0.0),
        (r_bl * f).max(0.0),
        (r_br * f).max(0.0),
    )
}

/// Standard per-corner rounded-rect interior test matching Preview's
/// `boxRadius` semantics (CSS `border-radius`). `radii` is (tl, tr, bl, br)
/// in px.
pub fn rounded_rect_contains(
    lx: f64,
    ly: f64,
    w: f64,
    h: f64,
    radii: (f64, f64, f64, f64),
) -> bool {
    if lx < 0.0 || ly < 0.0 || lx > w || ly > h {
        return false;
    }
    let rr = css_scaled_radii(w, h, radii);
    corner_contains(lx, ly, w, h, rr.0, rr.1, rr.2, rr.3)
}

/// Anti-aliased coverage (0..1) of the rounded rect for one pixel whose sample
/// point sits at `(lx, ly)`: 22 rotated-grid subsampling around the point.
/// Binary containment produces staircase curves that survive downscaling as
/// lumpy arcs; Preview (Chrome) renders analytically anti-aliased borders, so
/// the native raster must soften the silhouette the same way.
pub(crate) fn rounded_rect_coverage(
    lx: f64,
    ly: f64,
    w: f64,
    h: f64,
    radii: (f64, f64, f64, f64),
) -> f64 {
    const OFFSETS: [(f64, f64); 4] = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
    let mut hits = 0u32;
    for (dx, dy) in OFFSETS {
        if corner_contains(lx + dx, ly + dy, w, h, radii.0, radii.1, radii.2, radii.3) {
            hits += 1;
        }
    }
    hits as f64 / 4.0
}

/// Box background gradient color at a local point (linear/radial, angle, 2
/// stops as CSS strings). Stops are fixed at positions 0.0 and 1.0.
pub(crate) fn box_gradient_at(g: &BoxGradient, x: f64, y: f64, w: f64, h: f64) -> [u8; 4] {
    let color_a = parse_color(&g.color_a).unwrap_or([255, 255, 255, 255]);
    let color_b = parse_color(&g.color_b).unwrap_or([255, 255, 255, 255]);
    let t = match g.kind.as_str() {
        "radial" => {
            let cx = w * 0.5;
            let cy = h * 0.5;
            let r = (w.max(h)).max(1.0) * 0.5;
            ((x - cx).hypot(y - cy) / r).clamp(0.0, 1.0)
        }
        _ => {
            let rad = g.angle.to_radians();
            let (dx, dy) = (rad.cos(), rad.sin());
            let proj = x * dx + y * dy;
            let span = w * dx.abs() + h * dy.abs();
            if span > 0.0 {
                (proj / span).clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
    };
    lerp_color(color_a, color_b, t)
}
