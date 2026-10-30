//! Placement of the evaluated screen-recording overlay in canvas pixels.
//!
//! Everything here is coordinate maths plus paint order; no pixel is touched
//! (that is `super::draw`). The maths mirrors the preview's DOM chain, which is
//! the behaviour contract:
//!
//! ```text
//! canvas = Container ∘ Camera ∘ Content ∘ footage
//! canvas = Container ∘ Camera ∘ (cursor's recording-stage point)
//! ```
//!
//! The overlay's stage point is `geometry.mask + cursor.cx * geometry.mask`
//! (`screen-recording-cursor.tsx`), and the browser mounts that overlay as a
//! sibling of the footage **inside the camera-transformed, stage-sized div** —
//! so the cursor rides the zoomed footage, not the bare stage. The native
//! evaluation already folded the camera into the clip transform
//! (`compose_camera_into_transform`), and that fold is the same similarity the
//! media composite then rasterises, so the overlay reuses the media's own
//! footage→canvas affine and never applies the camera a second time. That affine
//! and the canvas-space frame rect are [`super::layout`]'s; this module consumes
//! them and produces the ordered paint list.

use crate::*;
use ner_evaluation::recordly::{
    click_effect_metrics, get_cursor_shape, ClickEffectState, ClickEffectStyle, CursorShape,
    EvaluatedScreenRecording, RecordlyCursorFrame,
};
use vendor::geom::{Affine, Vec2};

use super::color::parse_hex_color;
use super::draw::Op;
use super::geometry::ClipQuad;
use super::layout::{crop_fractions, media_affine};

/// Unparseable effect colour → the documented `DEFAULT_CURSOR_CLICK_EFFECT_COLOR`.
const FALLBACK_EFFECT_COLOR: [u8; 4] = [0x25, 0x63, 0xEB, 255];
/// Unparseable paint colours: the tahoe ink/outline pair `get_cursor_shape`
/// itself falls back to.
const FALLBACK_FILL: [u8; 4] = [0x11, 0x11, 0x11, 255];
const FALLBACK_STROKE: [u8; 4] = [0xFF, 0xFF, 0xFF, 255];

/// The rasterisable result for one evaluated frame.
pub(crate) struct OverlayPaint {
    pub(crate) ops: Vec<Op>,
    pub(crate) clip: ClipQuad,
}

/// Canvas-space placement: the media leg (footage px → canvas px) and the
/// cursor's own shape leg on top of it.
#[derive(Clone, Copy, Debug)]
struct Placement {
    media: Affine,
    to_canvas: Affine,
    /// Canvas px per shape-space unit along the image's x / y axes (radii).
    unit_x: f64,
    unit_y: f64,
    /// Canvas px per recording-stage px. `vector-effect="non-scaling-stroke"`
    /// measures a stroke in the overlay's own stage-sized viewport, so the shape
    /// scale drops out of it and only the ancestor transforms remain.
    stage_unit: f64,
}

/// Build the ordered paint list for one evaluated frame, or `None` when the
/// clip's geometry cannot produce a usable overlay (degenerate scale or crop,
/// zero mask width with zero stage width, non-finite numbers).
pub(crate) fn build(
    clip: &EvaluatedClip,
    recording: &EvaluatedScreenRecording,
    cursor: &RecordlyCursorFrame,
    src_w: u32,
    src_h: u32,
    raster_s: f64,
) -> Option<OverlayPaint> {
    let shape = get_cursor_shape(&cursor.cursor_style, cursor.cursor_type);
    let placement = Placement::new(clip, recording, cursor, &shape, src_w, src_h, raster_s)?;
    let mut ops = Vec::new();
    if let Some(effect) = &cursor.click_effect {
        placement.push_click_effect(effect, &mut ops);
    }
    placement.push_cursor(&shape, &mut ops);
    if ops.is_empty() {
        return None;
    }
    Some(OverlayPaint {
        ops,
        clip: placement.frame_clip(clip, src_w, src_h)?,
    })
}

impl Placement {
    fn new(
        clip: &EvaluatedClip,
        recording: &EvaluatedScreenRecording,
        cursor: &RecordlyCursorFrame,
        shape: &CursorShape,
        src_w: u32,
        src_h: u32,
        raster_s: f64,
    ) -> Option<Self> {
        let src_box_w = f64::from(src_w);
        let src_box_h = f64::from(src_h);
        // The footage→canvas leg is the media composite's own affine, so the
        // overlay cannot drift from the frame it rides on.
        let media = media_affine(clip, src_w, src_h, raster_s)?;

        let (crop_left, crop_top, crop_right, crop_bottom) = crop_fractions(clip);
        if [crop_left, crop_top, crop_right, crop_bottom]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
        {
            return None;
        }
        let kept_w = (1.0 - crop_left - crop_right).max(0.0);
        let kept_h = (1.0 - crop_top - crop_bottom).max(0.0);
        if kept_w <= 0.0 || kept_h <= 0.0 {
            return None;
        }

        // Recording-stage px → footage px for the *displayed* (cropped) content.
        // The evaluator's mask rect is that same region measured in stage px, so
        // this ratio is the one place the overlay's size is tied to the footage
        // rather than to the canvas: a cursor authored 28 stage px tall covers
        // the same piece of the recorded desktop in both renderers.
        let geometry = &recording.geometry;
        let per_stage_x = if geometry.mask_width > 0.0 && geometry.mask_width.is_finite() {
            kept_w * src_box_w / geometry.mask_width
        } else if geometry.stage_width > 0.0 && geometry.stage_width.is_finite() {
            src_box_w / geometry.stage_width
        } else {
            return None;
        };

        // `cursor.scale` is the rendered cursor height in stage px and the shape
        // box is 100 units tall, so one shape unit is `size / 100` stage px.
        let size = cursor.scale.max(1.0);
        if !size.is_finite() {
            return None;
        }
        let shape_scale = size * per_stage_x / 100.0;
        if !shape_scale.is_finite() || shape_scale <= 0.0 {
            return None;
        }

        // The pointer in footage px: `cx`/`cy` are crop-projected, so 0..1 spans
        // exactly the kept source rect the media composite samples.
        let pointer = Vec2::new(
            (crop_left + cursor.cx * kept_w) * src_box_w,
            (crop_top + cursor.cy * kept_h) * src_box_h,
        );
        // The hotspot must land on the pointer. The preview adds
        // `size * (0.5 - hotspot)` *outside* the sway rotation, so it is carried
        // here in the same un-rotated footage terms.
        let anchor = Vec2::new(
            pointer.x + shape_scale * (50.0 - shape.hotspot.x * 100.0),
            pointer.y + shape_scale * (50.0 - shape.hotspot.y * 100.0),
        );

        let (sin_r, cos_r) = if cursor.rotation.is_finite() {
            cursor.rotation.sin_cos()
        } else {
            (0.0, 1.0)
        };
        // Clockwise on a y-down canvas — the sign convention of
        // `Affine::rotate_deg`, which only takes degrees while the sway arrives
        // in radians (the preview writes `rotate(${cursor.rotation}rad)`).
        let sway = Affine {
            a: cos_r,
            b: sin_r,
            c: -sin_r,
            d: cos_r,
            e: 0.0,
            f: 0.0,
        };
        let to_canvas = media
            .then_apply(&Affine::translate(anchor.x, anchor.y))
            .then_apply(&sway)
            .then_apply(&Affine::scale(shape_scale, shape_scale))
            .then_apply(&Affine::translate(-50.0, -50.0));

        let unit_x = (to_canvas.a * to_canvas.a + to_canvas.b * to_canvas.b).sqrt();
        let unit_y = (to_canvas.c * to_canvas.c + to_canvas.d * to_canvas.d).sqrt();
        if !unit_x.is_finite() || !unit_y.is_finite() || unit_x <= 0.0 || unit_y <= 0.0 {
            return None;
        }
        Some(Self {
            media,
            to_canvas,
            unit_x,
            unit_y,
            stage_unit: unit_x * 100.0 / size,
        })
    }

    fn point(&self, x: f64, y: f64) -> Vec2 {
        self.to_canvas.apply(Vec2::new(x, y))
    }

    /// The recorded frame rect in canvas px: the region the preview's
    /// `overflow: hidden` cuts the overlay against, which for the native
    /// renderer is exactly the rect the media composite paints.
    fn frame_clip(&self, clip: &EvaluatedClip, src_w: u32, src_h: u32) -> Option<ClipQuad> {
        let (crop_left, crop_top, crop_right, crop_bottom) = crop_fractions(clip);
        let x0 = crop_left * f64::from(src_w);
        let x1 = (1.0 - crop_right) * f64::from(src_w);
        let y0 = crop_top * f64::from(src_h);
        let y1 = (1.0 - crop_bottom) * f64::from(src_h);
        ClipQuad::new([
            self.media.apply(Vec2::new(x0, y0)),
            self.media.apply(Vec2::new(x1, y0)),
            self.media.apply(Vec2::new(x1, y1)),
            self.media.apply(Vec2::new(x0, y1)),
        ])
    }

    /// The cursor artwork in the preview's paint order: `<circle>`s first, then
    /// `<path>`s, each element filled and then stroked (SVG semantics).
    fn push_cursor(&self, shape: &CursorShape, ops: &mut Vec<Op>) {
        let fill = parse_hex_color(&shape.fill).unwrap_or(FALLBACK_FILL);
        let stroke = parse_hex_color(&shape.stroke).unwrap_or(FALLBACK_STROKE);
        // `vector-effect="non-scaling-stroke"`: measured in the stage-sized
        // overlay viewport, so it carries the clip/camera/raster scale but not
        // the cursor's own shape scale.
        let outline_width = shape.stroke_width * self.stage_unit;

        for circle in &shape.circles {
            let centre = self.point(circle.cx, circle.cy);
            ops.push(Op::Disc {
                centre,
                rx: circle.r * self.unit_x,
                ry: circle.r * self.unit_y,
                color: fill,
                alpha: 1.0,
            });
            ops.push(Op::Ring {
                centre,
                rx: circle.r * self.unit_x,
                ry: circle.r * self.unit_y,
                thickness: outline_width,
                color: stroke,
                alpha: 1.0,
            });
        }

        for polygon in &shape.polygons {
            let points: Vec<Vec2> = polygon.iter().map(|[x, y]| self.point(*x, *y)).collect();
            ops.push(Op::FillPolygon {
                points: points.clone(),
                color: fill,
                alpha: 1.0,
            });
            ops.push(Op::StrokePolygon {
                points,
                width: outline_width,
                color: stroke,
                alpha: 1.0,
            });
        }
    }

    /// Ripple / spotlight / echo, all centred where the preview centres them.
    ///
    /// PARITY NOTE (reproduced, not simplified): the preview mounts its
    /// `ClickEffect` with `size = 100` and draws every circle at
    /// `cx = cy = half = size`, i.e. at shape-space `(100, 100)` — the corner of
    /// the 0..100 cursor box, offset down-and-right of the pointer by half the
    /// cursor plus the hotspot shift — even though that component's own comment
    /// claims the box centre and the upstream original draws at the pointer.
    /// The evaluated frame is the contract this port mirrors, so the ring lands
    /// there too; if the preview is corrected, only this centre point moves.
    fn push_click_effect(&self, effect: &ClickEffectState, ops: &mut Vec<Op>) {
        if effect.kind == ClickEffectStyle::None {
            return;
        }
        let metrics = click_effect_metrics(
            effect.kind,
            100.0,
            effect.progress,
            effect.scale,
            effect.opacity,
        );
        let color = parse_hex_color(&effect.color).unwrap_or(FALLBACK_EFFECT_COLOR);
        let centre = self.point(100.0, 100.0);
        // Effect strokes carry no `vector-effect`, so they scale with the shape.
        let stroke_scale = self.unit_x;

        match metrics.kind {
            ClickEffectStyle::Ripple => ops.push(Op::Ring {
                centre,
                rx: metrics.ripple_radius * self.unit_x,
                ry: metrics.ripple_radius * self.unit_y,
                thickness: metrics.ripple_stroke_width * stroke_scale,
                color,
                alpha: metrics.ripple_alpha,
            }),
            ClickEffectStyle::Spotlight => {
                ops.push(Op::Disc {
                    centre,
                    rx: metrics.outer_radius * self.unit_x,
                    ry: metrics.outer_radius * self.unit_y,
                    color,
                    alpha: metrics.alpha * 0.35,
                });
                ops.push(Op::Ring {
                    centre,
                    rx: metrics.inner_radius * self.unit_x,
                    ry: metrics.inner_radius * self.unit_y,
                    thickness: metrics.stroke_width * stroke_scale,
                    color,
                    alpha: metrics.alpha,
                });
            }
            ClickEffectStyle::Echo => {
                ops.push(Op::Ring {
                    centre,
                    rx: metrics.outer_radius * self.unit_x,
                    ry: metrics.outer_radius * self.unit_y,
                    thickness: metrics.stroke_width * stroke_scale,
                    color,
                    alpha: metrics.alpha,
                });
                ops.push(Op::Disc {
                    centre,
                    rx: metrics.dot_radius * self.unit_x,
                    ry: metrics.dot_radius * self.unit_y,
                    color,
                    alpha: metrics.alpha,
                });
            }
            ClickEffectStyle::None => {}
        }
    }
}
