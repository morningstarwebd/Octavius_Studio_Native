//! Paints the replayed pointer and its click effect into an RGBA canvas.
//!
//! No number is invented here. The artwork comes from
//! `ner_evaluation::recordly::cursor_shapes::get_cursor_shape` (the same table the
//! preview's overlay looks up at draw time, keyed on the frame's `cursor_style` +
//! `cursor_type`) and the effect radii from
//! `ner_evaluation::recordly::cursor::click_effect_metrics`. This module adds only
//! the placement affine and the coverage blend, in the DOM's paint order — click
//! effect, then the shape's circles, then its polygons, each element's fill before
//! its stroke.
//!
//! Placement mirrors `player/items/screen-recording-cursor.tsx` nested inside
//! `player/items/screen-recording-layer.tsx`, read outward from the artwork:
//!
//! 1. the SVG's inner `<g transform="translate(size/2, size/2) scale(size/100)">`
//!    maps the 0..100 artwork box into the overlay's own px;
//! 2. the div is `rotate(cursor.rotation)` about its centre `(size, size)` (CSS
//!    `transform-origin` defaults to 50% 50% of the `2 * size` square) and
//!    translated to `(origin - size/2)`, with `origin = px - hotspot.x * size`.
//!    That anchoring is what puts the hotspot — never the box corner — on the
//!    sampled point;
//! 3. `px = geometry.maskX + cursor.cx * geometry.maskWidth` is a *stage* point
//!    inside the camera box, whose `translate(x, y) scale(s)` with
//!    `transformOrigin: 0 0` is `p' = scale * p + (x, y)`. The evaluator already
//!    folded that same similarity into the clip's own transform
//!    (`compose_camera_into_transform`), so re-applying it here is what keeps the
//!    pointer glued to the footage instead of sliding over it;
//! 4. the stage box sits at `left: -frame.x` inside a frame div at `left: frame.x`,
//!    so the two cancel and one stage px is one project px; the live raster factor
//!    is the last multiplier, taken from `media_raster_factor` so a Half preview
//!    shrinks the overlay with the canvas exactly like the media path does.
//!
//! Gaps stated rather than papered over, all owned by the appearance-frame slice:
//! the clip's own timeline rotation / scale / flip is not applied (the DOM wraps the
//! layer in the transformed container, so it does), and the frame rect's
//! `overflow: hidden` clip is not applied either — a pointer near the edge can
//! spill past the rounded frame.

use super::raster::{fill_disc, fill_polygon, parse_hex_color, stroke_polyline, stroke_ring};
use ner_evaluation::recordly::{
    click_effect_metrics, get_cursor_shape, CameraGeometry, ClickEffectStyle, RecordlyCameraFrame,
    RecordlyCursorFrame,
};

/// The centre the preview's `<ClickEffect>` draws at: it is rendered with the prop
/// `size={100}` and computes `const half = size`, so its circles land on
/// artwork-box units `(100, 100)` — not the box's geometric centre `(50, 50)`.
/// Mirrored literally, because the TypeScript overlay is the numeric authority for
/// this port; `click_effect_centre_matches_the_preview` pins it.
const EFFECT_CENTRE_BOX: [f64; 2] = [100.0, 100.0];

/// `#111111` / `#FFFFFF` / `#2563EB`: the tahoe artwork defaults and
/// `DEFAULT_CURSOR_CLICK_EFFECT_COLOR`. The shared tables only ever emit six-digit
/// hex, so these are guards against a malformed string, not a second palette.
const FALLBACK_FILL: [f64; 3] = [17.0, 17.0, 17.0];
const FALLBACK_STROKE: [f64; 3] = [255.0, 255.0, 255.0];
const FALLBACK_EFFECT: [f64; 3] = [37.0, 99.0, 235.0];

/// A 2D affine `x' = a·x + b·y + e`, `y' = c·x + d·y + f`.
#[derive(Clone, Copy, Debug)]
struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Affine {
    fn translate(x: f64, y: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: x,
            f: y,
        }
    }

    fn scale(x: f64, y: f64) -> Self {
        Self {
            a: x,
            b: 0.0,
            c: 0.0,
            d: y,
            e: 0.0,
            f: 0.0,
        }
    }

    /// CSS `rotate(θ)` in a y-down space: `[[cos, -sin], [sin, cos]]`.
    fn rotate(rad: f64) -> Self {
        let (sin, cos) = rad.sin_cos();
        Self {
            a: cos,
            b: -sin,
            c: sin,
            d: cos,
            e: 0.0,
            f: 0.0,
        }
    }

    /// `self` applied first, `other` second.
    fn then(&self, other: &Self) -> Self {
        Self {
            a: other.a * self.a + other.b * self.c,
            b: other.a * self.b + other.b * self.d,
            c: other.c * self.a + other.d * self.c,
            d: other.c * self.b + other.d * self.d,
            e: other.a * self.e + other.b * self.f + other.e,
            f: other.c * self.e + other.d * self.f + other.f,
        }
    }

    /// Rotate `self`'s output about a point in its own output space (CSS
    /// `transform-origin`), which the cursor sway and nothing else here needs.
    fn rotated_about(&self, origin: f64, rad: f64) -> Self {
        self.then(&Self::translate(-origin, -origin))
            .then(&Self::rotate(rad))
            .then(&Self::translate(origin, origin))
    }

    fn point(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.b * y + self.e,
            self.c * x + self.d * y + self.f,
        )
    }

    /// Length multiplier (`sqrt(|det|)`, so rotation cancels): what SVG stroke
    /// widths and circle radii need when they are authored in the input space.
    fn length(&self) -> f64 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Paint one evaluated cursor frame and its click effect.
///
/// `alpha` is the layer's own opacity (`compositing.opacity * transition_opacity`
/// at the call site) so a dissolve fades the pointer with the footage it rides.
/// Returns without touching a single byte when the geometry, the camera or the
/// alpha is unusable.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_cursor(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    cursor: &RecordlyCursorFrame,
    geometry: &CameraGeometry,
    camera: &RecordlyCameraFrame,
    raster: f64,
    alpha: f64,
) {
    if alpha <= 0.0 || !geometry.is_usable() || !(raster.is_finite() && raster > 0.0) {
        return;
    }
    let transform = camera.transform;
    if !(transform.scale.is_finite()
        && transform.scale > 0.0
        && transform.x.is_finite()
        && transform.y.is_finite()
        && cursor.scale.is_finite()
        && cursor.rotation.is_finite()
        && cursor.cx.is_finite()
        && cursor.cy.is_finite())
    {
        return;
    }

    let shape = get_cursor_shape(&cursor.cursor_style, cursor.cursor_type);
    // `Math.max(1, cursor.scale)` in the overlay.
    let size = cursor.scale.max(1.0);
    let sampled_x = geometry.mask_x + cursor.cx * geometry.mask_width;
    let sampled_y = geometry.mask_y + cursor.cy * geometry.mask_height;
    // The frame's own hotspot and the shape's are the same number by contract
    // (`evaluate_cursor` derives the frame from this very lookup); the draw-time
    // table is what the DOM reads, so it is what anchors the box here.
    let origin_x = sampled_x - shape.hotspot.x * size;
    let origin_y = sampled_y - shape.hotspot.y * size;

    let box_to_stage = Affine::scale(size / 100.0, size / 100.0)
        .then(&Affine::translate(size / 2.0, size / 2.0))
        .rotated_about(size, cursor.rotation)
        .then(&Affine::translate(
            origin_x - size / 2.0,
            origin_y - size / 2.0,
        ));
    let stage_to_canvas = Affine::scale(transform.scale, transform.scale)
        .then(&Affine::translate(transform.x, transform.y))
        .then(&Affine::scale(raster, raster));
    let map = box_to_stage.then(&stage_to_canvas);
    let box_len = map.length();
    let stage_len = stage_to_canvas.length();
    if !(box_len.is_finite() && stage_len.is_finite() && box_len > 0.0) {
        return;
    }

    paint_click_effect(canvas, width, height, cursor, &map, box_len, alpha);

    let fill = parse_hex_color(&shape.fill).unwrap_or(FALLBACK_FILL);
    let stroke = parse_hex_color(&shape.stroke).unwrap_or(FALLBACK_STROKE);
    // `vector-effect="non-scaling-stroke"`: the outline width is authored in the
    // SVG viewport's units — stage px — so it follows the camera and the raster but
    // never the cursor size. A non-uniform clip scale is folded to its geometric
    // mean, the one approximation this slice makes.
    let stroke_width = shape.stroke_width * stage_len;

    for circle in &shape.circles {
        let (cx, cy) = map.point(circle.cx, circle.cy);
        fill_disc(
            canvas,
            width,
            height,
            cx,
            cy,
            circle.r * box_len,
            fill,
            alpha,
        );
        stroke_ring(
            canvas,
            width,
            height,
            cx,
            cy,
            circle.r * box_len,
            stroke_width,
            stroke,
            alpha,
        );
    }
    for polygon in &shape.polygons {
        let points: Vec<[f64; 2]> = polygon
            .iter()
            .map(|[x, y]| {
                let (px, py) = map.point(*x, *y);
                [px, py]
            })
            .collect();
        fill_polygon(canvas, width, height, &points, fill, alpha);
        stroke_polyline(
            canvas,
            width,
            height,
            &points,
            true,
            stroke_width,
            stroke,
            alpha,
        );
    }
}

/// The `spotlight` / `ripple` / `echo` state as the overlay draws it: `fill: none`,
/// `stroke: effect.color`, plus the spotlight's soft disc and the echo's solid dot.
/// Those `<circle>`s carry no `vector-effect`, so their radii AND stroke widths are
/// artwork-box units and scale with the cursor.
fn paint_click_effect(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    cursor: &RecordlyCursorFrame,
    map: &Affine,
    box_len: f64,
    alpha: f64,
) {
    let Some(effect) = cursor.click_effect.as_ref() else {
        return;
    };
    if effect.kind == ClickEffectStyle::None {
        return;
    }
    let metrics = click_effect_metrics(
        effect.kind,
        // The overlay passes the artwork box (100), never the pixel size.
        100.0,
        effect.progress,
        effect.scale,
        effect.opacity,
    );
    let (cx, cy) = map.point(EFFECT_CENTRE_BOX[0], EFFECT_CENTRE_BOX[1]);
    let color = parse_hex_color(&effect.color).unwrap_or(FALLBACK_EFFECT);

    match effect.kind {
        ClickEffectStyle::Ripple => stroke_ring(
            canvas,
            width,
            height,
            cx,
            cy,
            metrics.ripple_radius * box_len,
            metrics.ripple_stroke_width * box_len,
            color,
            metrics.ripple_alpha * alpha,
        ),
        ClickEffectStyle::Spotlight => {
            fill_disc(
                canvas,
                width,
                height,
                cx,
                cy,
                metrics.outer_radius * box_len,
                color,
                metrics.alpha * 0.35 * alpha,
            );
            stroke_ring(
                canvas,
                width,
                height,
                cx,
                cy,
                metrics.inner_radius * box_len,
                metrics.stroke_width * box_len,
                color,
                metrics.alpha * alpha,
            );
        }
        ClickEffectStyle::Echo => {
            stroke_ring(
                canvas,
                width,
                height,
                cx,
                cy,
                metrics.outer_radius * box_len,
                metrics.stroke_width * box_len,
                color,
                metrics.alpha * alpha,
            );
            fill_disc(
                canvas,
                width,
                height,
                cx,
                cy,
                metrics.dot_radius * box_len,
                color,
                metrics.alpha * alpha,
            );
        }
        ClickEffectStyle::None => {}
    }
}
