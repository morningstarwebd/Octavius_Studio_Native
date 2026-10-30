//! Fixtures shared by the screen-recording renderer tests.
//!
//! Placement arithmetic for the identity layer (300×300 canvas, mask = whole
//! stage, raster 1, camera folded into an identity transform):
//!
//! ```text
//! pointer  = (cx, cy) * src          = (60, 60)
//! anchor   = pointer + (50 - hotspot*100) = (96, 104)
//! box(p)   = anchor + p - 50         = (46 + p.x, 54 + p.y)   [size 100]
//! ```

use super::helpers::shape_frame;
use crate::recordly::{paint_backdrop, paint_overlay, Layer};
use crate::EvaluatedClip;
use ner_evaluation::recordly::{
    idle_camera, AppearanceSettings, CameraGeometry, ClickEffectState, ClickEffectStyle,
    CursorType, EvaluatedScreenRecording, Hotspot, RecordlyCursorFrame,
};

pub(crate) const SIDE: u32 = 300;
/// tahoe `Arrow` hotspot `(14, 6)` normalised — the tip of the pointer.
pub(crate) const ARROW_HOTSPOT: Hotspot = Hotspot { x: 0.14, y: 0.06 };
/// The pointer position these tests sample at, in stage px.
pub(crate) const SAMPLED: [f64; 2] = [60.0, 60.0];
/// `anchor - 50` for `size = 100`: the top-left of the mapped artwork box.
pub(crate) const ORIGIN: [f64; 2] = [46.0, 54.0];
/// `#2563EB` — `default_click_effect_color()`.
pub(crate) const EFFECT_RGB: [u8; 3] = [37, 99, 235];

pub(crate) fn full_stage() -> CameraGeometry {
    CameraGeometry {
        stage_width: f64::from(SIDE),
        stage_height: f64::from(SIDE),
        mask_x: 0.0,
        mask_y: 0.0,
        mask_width: f64::from(SIDE),
        mask_height: f64::from(SIDE),
    }
}

/// The same stage at the frame-layout tests' reference resolution.
pub(crate) fn full_stage_1920() -> CameraGeometry {
    CameraGeometry {
        stage_width: 1920.0,
        stage_height: 1080.0,
        mask_x: 0.0,
        mask_y: 0.0,
        mask_width: 1920.0,
        mask_height: 1080.0,
    }
}

/// A 200×200 recording frame centred in the 300×300 stage: 50 px of padding on
/// every side, the shape the backdrop tests paint into.
pub(crate) fn padded_stage() -> CameraGeometry {
    CameraGeometry {
        stage_width: f64::from(SIDE),
        stage_height: f64::from(SIDE),
        mask_x: 50.0,
        mask_y: 50.0,
        mask_width: 200.0,
        mask_height: 200.0,
    }
}

pub(crate) fn appearance_with(mut edit: impl FnMut(&mut AppearanceSettings)) -> AppearanceSettings {
    let mut appearance = AppearanceSettings::default();
    edit(&mut appearance);
    appearance
}

pub(crate) fn cursor(click_effect: Option<ClickEffectState>) -> RecordlyCursorFrame {
    RecordlyCursorFrame {
        visible: true,
        cx: SAMPLED[0] / f64::from(SIDE),
        cy: SAMPLED[1] / f64::from(SIDE),
        scale: 100.0,
        rotation: 0.0,
        cursor_type: CursorType::Arrow,
        hotspot: ARROW_HOTSPOT,
        cursor_style: "tahoe".to_string(),
        click_effect,
    }
}

pub(crate) fn effect(kind: ClickEffectStyle, progress: f64) -> ClickEffectState {
    ClickEffectState {
        kind,
        progress,
        color: ner_evaluation::recordly::default_click_effect_color().to_string(),
        scale: 1.0,
        opacity: 1.0,
    }
}

/// An idle recording over the full stage with the backdrop disarmed: an empty
/// wallpaper paints nothing, and a zero shadow and radius make the frame cover
/// the canvas, which is the documented fast path. The backdrop tests install the
/// appearance they are about.
pub(crate) fn recording(cursor: Option<RecordlyCursorFrame>) -> EvaluatedScreenRecording {
    EvaluatedScreenRecording {
        camera: idle_camera(),
        cursor,
        geometry: full_stage(),
        enabled: true,
        appearance: appearance_with(|a| {
            a.wallpaper = String::new();
            a.shadow_intensity = 0.0;
            a.border_radius = 0.0;
        }),
    }
}

/// The artwork cursor at `cx`/`cy` over a bare frame of the given corner radius.
pub(crate) fn cursor_at(cx: f64, cy: f64, border_radius: f64) -> EvaluatedScreenRecording {
    let mut rec = recording(Some(RecordlyCursorFrame {
        cx,
        cy,
        ..cursor(None)
    }));
    rec.appearance = appearance_with(|a| {
        a.wallpaper = String::new();
        a.shadow_intensity = 0.0;
        a.border_radius = border_radius;
    });
    rec
}

pub(crate) fn clip_with(recordly: Option<EvaluatedScreenRecording>) -> EvaluatedClip {
    let mut frame = shape_frame(SIDE, SIDE, [0, 0, 0, 0], 0.0, vec![], 1.0);
    let mut clip = frame.clips.pop().unwrap();
    clip.recordly = recordly;
    clip
}

pub(crate) fn blank(size: u32) -> Vec<u8> {
    vec![0u8; (size * size * 4) as usize]
}

pub(crate) fn noisy(size: u32) -> Vec<u8> {
    (0..(size * size * 4))
        .map(|i| (i as usize % 241) as u8)
        .collect()
}

pub(crate) fn pixel(canvas: &[u8], size: u32, x: i64, y: i64) -> [u8; 4] {
    let i = ((y * i64::from(size) + x) * 4) as usize;
    [canvas[i], canvas[i + 1], canvas[i + 2], canvas[i + 3]]
}

/// One composite: the backdrop under the footage, the overlay over it.
pub(crate) fn paint_recording(
    canvas: &mut [u8],
    size: u32,
    clip: &EvaluatedClip,
    src_w: u32,
    src_h: u32,
) {
    let opacity = clip.compositing.opacity * clip.transition_opacity;
    let Some(layer) = Layer::new(clip, src_w, src_h, opacity, 1.0) else {
        return;
    };
    paint_backdrop(canvas, size, size, &layer);
    paint_overlay(canvas, size, size, &layer);
}

/// Paint each recording alone onto a fresh canvas and report how many pixels it
/// touched (the backdrop is disarmed in every case, so these are overlay pixels).
pub(crate) fn painted(recordings: [EvaluatedScreenRecording; 2], size: u32) -> [usize; 2] {
    recordings.map(|rec| {
        let clip = clip_with(Some(rec));
        let mut canvas = blank(size);
        paint_recording(&mut canvas, size, &clip, size, size);
        canvas.chunks_exact(4).filter(|pixel| pixel[3] != 0).count()
    })
}
