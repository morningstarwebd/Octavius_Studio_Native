use crate::types::*;
use super::*;

/// Paint one solid decoration rect (alpha-blended source-over). Shared by the
/// per-word decoration pass and the line-continuous run pass so both produce
/// identical pixels for the same geometry.
pub(crate) fn draw_decoration_rect(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    x0: i64,
    x1: i64,
    y_top: i64,
    y_bottom: i64,
    color: [u8; 4],
    opacity: f64,
) {
    for dy in y_top..y_bottom {
        for px in x0..x1 {
            if px < 0 || px >= canvas_w as i64 || dy < 0 || dy >= canvas_h as i64 {
                continue;
            }
            let idx = ((dy as u32 * canvas_w + px as u32) * 4) as usize;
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

/// Render underline / overline / line-through for a word.
pub(crate) fn render_word_decoration(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    decoration: &str,
    color_str: &str,
    off_x: f64,
    off_y: f64,
    scale: f64,
) {
    let color = parse_color(color_str).unwrap_or([255, 255, 255, 255]);
    let thickness = (word.font_size * 0.08 * scale).max(1.0);
    let x0 = (word.x + off_x - word.width * 0.5) as i64;
    let x1 = (word.x + off_x + word.width * 0.5) as i64;

    let base_y = word.y + off_y + word.height * 0.45;
    let (y_top, y_bottom) = match decoration {
        "underline" => (base_y as i64, (base_y + thickness) as i64),
        "overline" => {
            let top = word.y + off_y - word.height * 0.45;
            (top as i64, (top + thickness) as i64)
        }
        "line-through" => {
            let mid = word.y + off_y;
            (mid as i64, (mid + thickness) as i64)
        }
        _ => return,
    };

    draw_decoration_rect(
        canvas, canvas_w, canvas_h, x0, x1, y_top, y_bottom, color, opacity,
    );
}

/// Draw ONE continuous decoration line spanning `run` — a maximal group of
/// same-line words that share the same effective decoration and are all
/// currently visible. DOM parity: a style-level `textDecoration` on the text
/// div draws a single line across words AND the spaces between them; the old
/// per-word rects left a gap at every space ("broken underline").
///
/// Each entry is `(word, off_x, off_y)` — the same effective offsets the word
/// pass used, so the line lands exactly where the glyph runs render.
/// `clip_opacity` is combined with the first word's own opacity chain (the
/// same value the per-word pass drew with).
pub(crate) fn draw_run_decoration(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    run: &[(&WordLayout, f64, f64)],
    decoration: &str,
    clip_opacity: f64,
) {
    let Some((first, off_x0, off_y0)) = run.first().copied() else {
        return;
    };
    let Some((last, off_x1, _)) = run.last().copied() else {
        return;
    };
    // Style-level decoration paints in the word's own color (CSS: the
    // decoration takes the text color of the decorated box).
    let color = parse_color(&first.color).unwrap_or([255, 255, 255, 255]);
    let scale = 1.0;
    let thickness = (first.font_size * 0.08 * scale).max(1.0);
    let x0 = (first.x + off_x0 - first.width * 0.5) as i64;
    let x1 = (last.x + off_x1 + last.width * 0.5) as i64;
    let opacity = clip_opacity * first.opacity * first.anim_opacity;

    let base_y = first.y + off_y0 + first.height * 0.45;
    let (y_top, y_bottom) = match decoration {
        "underline" => (base_y as i64, (base_y + thickness) as i64),
        "overline" => {
            let top = first.y + off_y0 - first.height * 0.45;
            (top as i64, (top + thickness) as i64)
        }
        "line-through" => (
            (first.y + off_y0) as i64,
            (first.y + off_y0 + thickness) as i64,
        ),
        _ => return,
    };

    draw_decoration_rect(
        canvas, canvas_w, canvas_h, x0, x1, y_top, y_bottom, color, opacity,
    );
}

/// Flush a decoration run: draw one line per decoration token, then clear.
pub(crate) fn flush_deco_run(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    run: &mut Vec<(&WordLayout, f64, f64)>,
    decoration: &str,
    clip_opacity: f64,
) {
    if !run.is_empty() {
        for token in decoration.split_whitespace() {
            draw_run_decoration(canvas, canvas_w, canvas_h, run, token, clip_opacity);
        }
        run.clear();
    }
}

