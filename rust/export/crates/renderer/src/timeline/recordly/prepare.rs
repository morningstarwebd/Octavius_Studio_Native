//! Orchestration of the appearance frame: what the frame settings turn into,
//! what gets painted before the footage, and how the footage and the overlay
//! are cut and re-placed by them.
//!
//! The preview builds all of this from `recordly/frame.ts`
//! (`computeRecordingFrame`, `resolveFrameShadow`, `resolveBackgroundBlur`,
//! `resolveWallpaperBackground`) and the DOM of
//! `player/items/screen-recording-layer.tsx`. The numbers come from
//! `super::appearance` (the single mirror of that file), so this module only
//! *applies* them:
//!
//! * the **content map** `frame.content` is folded into the clip's own transform
//!   so the media composite places the decoded footage inside the frame rect.
//!   The footage lives *under* the camera in the DOM (the content div is inside
//!   the camera box), so the map is conjugated through the camera the evaluator
//!   already folded: with `g = (k, u)` for the content map and `C = (m, v)` for
//!   the camera, `h = C ∘ g ∘ C⁻¹ = (k, m·u + (1 − k)·v)`, and folding `h` into
//!   the composite's pivot convention is exact for any rotation, anchor or flip.
//! * the **frame clip** `frame.frame` is the native form of the div's
//!   `overflow: hidden` + `borderRadius`: a per-pixel coverage in canvas px
//!   (`super::rounded_clip`). The media composite multiplies it into the pixel it
//!   already computed, and the overlay composites its own result against it.
//! * the **wallpaper** and the **frame shadow** are painted before the footage
//!   (`super::frame_paint`), in DOM order, with the layer's own opacity.
//!
//! Units: every length the evaluation carries is project/stage px
//! (`apply_raster_scale` never touches `clip.recordly`), so each one is
//! multiplied by `media_raster_factor(clip)` here and nowhere else.
//!
//! Stated limitation, inherited from the overlay's own placement (see
//! `super::overlay`): the frame rect is placed as `raster · stage px`, i.e. the
//! clip's *user* transform is assumed identity — which is the normal shape of a
//! stage-filling recording. The content-map fold above is exact regardless.

use ner_evaluation::recordly::{
    CameraGeometry, EvaluatedScreenRecording, RecordlyCameraFrame, RecordlyCursorFrame,
};

use crate::composite_blend;
use crate::types::{BlendMode, EvaluatedClip};

use super::appearance::{
    compute_recording_frame, resolve_background_blur, resolve_frame_shadow, FrameShadow,
    RecordingFrameLayout,
};
use super::css_backdrop::{self, Backdrop};
use super::frame_paint::{paint_frame_shadow, paint_wallpaper};
use super::rounded_clip::FrameClip;

/// The frame settings of one clip, resolved once and shared by the footage hook
/// and the overlay hook.
#[derive(Clone, Debug)]
pub(crate) struct FrameLayout {
    /// `computeRecordingFrame`, in stage px.
    pub layout: RecordingFrameLayout,
    /// The clip's live raster factor (project px → canvas px).
    pub raster: f64,
    /// `resolveBackgroundBlur`: the wallpaper overscan, in stage px.
    pub overscan: f64,
    /// `resolveFrameShadow`, in stage px, or `None` at zero intensity.
    pub shadow: Option<FrameShadow>,
    /// The authored wallpaper, if it is paintable at all.
    pub backdrop: Option<Backdrop>,
    /// The frame rect in canvas px, when cutting the canvas would change it.
    pub clip: Option<FrameClip>,
    /// The same rect whether or not it cuts anything — what a shadow is cast
    /// from. `None` only for a degenerate (zero-area) rect.
    pub frame_rect: Option<FrameClip>,
}

/// Derive the frame layout for one evaluated clip, or `None` when the clip has
/// no enabled recording — the identity fast path every other clip takes.
pub(crate) fn analyse(clip: &EvaluatedClip, canvas_w: u32, canvas_h: u32) -> Option<FrameLayout> {
    let recording = clip.recordly.as_ref()?;
    if !recording.enabled {
        return None;
    }
    let raster = ner_evaluation::raster_scale::media_raster_factor(clip);
    if !(raster.is_finite() && raster > 0.0) {
        return None;
    }
    let appearance = &recording.appearance;
    let geometry = &recording.geometry;
    let layout = compute_recording_frame(
        geometry,
        &appearance.crop_region,
        geometry.stage_width,
        geometry.stage_height,
        appearance.border_radius,
    );
    let blur = resolve_background_blur(appearance.background_blur, geometry.stage_width);
    let shadow = resolve_frame_shadow(
        appearance.shadow_intensity,
        layout.frame.width,
        layout.frame.height,
    );
    let backdrop = css_backdrop::resolve(&appearance.wallpaper, appearance.remove_background);
    let frame_rect = FrameClip::from_frame(
        layout.frame.x,
        layout.frame.y,
        layout.frame.width,
        layout.frame.height,
        layout.frame.radius_px,
        raster,
    );
    // A rect that already covers the canvas with hard corners cuts nothing.
    let clip = frame_rect.filter(|rect| !rect.covers(canvas_w, canvas_h));
    Some(FrameLayout {
        layout,
        raster,
        overscan: blur.overscan_px,
        shadow,
        backdrop,
        clip,
        frame_rect,
    })
}

/// Whether this clip's frame settings ask for anything at all. `false` means the
/// whole appearance pass is a no-op, so the clip stays byte-identical.
fn needs_paint(frame: &FrameLayout) -> bool {
    !frame.layout.is_identity
        || frame.clip.is_some()
        || frame.backdrop.is_some()
        || frame.shadow.is_some()
}

/// The media-composite hook: paints the backdrop, then hands back the clip whose
/// transform places the footage inside the frame.
pub(crate) struct Prep {
    /// Only `Some` when the content map moves the footage; the composite then
    /// samples this clip instead of the original.
    pub(crate) framed: Option<EvaluatedClip>,
    clip: Option<FrameClip>,
}

impl Prep {
    /// Paint the wallpaper and the frame shadow, then prepare the framed clip.
    /// `None` when this clip has no appearance work, which is every clip without
    /// an enabled screen recording.
    pub(crate) fn begin(
        canvas: &mut [u8],
        width: u32,
        height: u32,
        src_w: u32,
        src_h: u32,
        clip: &EvaluatedClip,
    ) -> Option<Self> {
        let frame = analyse(clip, width, height)?;
        if !needs_paint(&frame) {
            return None;
        }
        let recording = clip.recordly.as_ref()?;
        let alpha = (clip.compositing.opacity * clip.transition_opacity).clamp(0.0, 1.0);
        if alpha > 0.0 {
            if let Some(backdrop) = frame.backdrop.as_ref() {
                paint_wallpaper(
                    canvas,
                    width,
                    height,
                    backdrop,
                    frame.overscan * frame.raster,
                    alpha,
                );
            }
            if let Some(shadow) = frame.shadow.as_ref() {
                let rect = frame.frame_rect?;
                paint_frame_shadow(
                    canvas,
                    width,
                    height,
                    &rect,
                    shadow.offset_y * frame.raster,
                    shadow.blur * frame.raster,
                    shadow.alpha * alpha,
                );
            }
        }
        Some(Self {
            framed: fold_content_map(clip, recording, &frame, src_w, src_h),
            clip: frame.clip,
        })
    }

    /// The frame's cut, in canvas px, or `None` when this clip's frame covers
    /// the canvas with hard corners — then the footage is multiplied by nothing
    /// and stays bit-identical to a clip with no recording.
    pub(crate) fn frame(&self) -> Option<&FrameClip> {
        self.clip.as_ref()
    }
}

/// Fold `h = C ∘ g ∘ C⁻¹` into a copy of the clip transform, so the media
/// composite places the footage inside the frame rect while the camera keeps
/// zooming *inside* that placed content. `None` when the map is the identity —
/// ordinary clips then sample the original clip, unchanged.
fn fold_content_map(
    clip: &EvaluatedClip,
    recording: &EvaluatedScreenRecording,
    frame: &FrameLayout,
    src_w: u32,
    src_h: u32,
) -> Option<EvaluatedClip> {
    if frame.layout.is_identity {
        return None;
    }
    let content = frame.layout.content;
    let k = content.scale;
    let camera = recording.camera.transform;
    let (raster, m) = (frame.raster, camera.scale);
    let (src_box_w, src_box_h) = (f64::from(src_w), f64::from(src_h));
    if !(k > 0.0 && k.is_finite() && m > 0.0 && m.is_finite() && src_box_w > 0.0 && src_box_h > 0.0)
    {
        return None;
    }
    let t = &clip.transform;
    // The conjugated map, in stage px.
    let q_x = m * content.translate_x + (1.0 - k) * camera.x;
    let q_y = m * content.translate_y + (1.0 - k) * camera.y;
    // The composite's forward map is `pivot_c + R · (eff · (src - pivot))`, with
    // `pivot_c = t.x + anchor · box · raster`. Re-expressing `k · (that) + q` in
    // the same parameters is what these two lines do; `R`, the anchor and the
    // flips are untouched, so the fold is exact for a rotated or flipped clip.
    let pivot_x = t.anchor_x * src_box_w * raster;
    let pivot_y = t.anchor_y * src_box_h * raster;
    let mut framed = clip.clone();
    framed.transform.x = k * t.x + (k - 1.0) * pivot_x + q_x * raster;
    framed.transform.y = k * t.y + (k - 1.0) * pivot_y + q_y * raster;
    framed.transform.scale_x = t.scale_x * k;
    framed.transform.scale_y = t.scale_y * k;
    Some(framed)
}

/// The overlay's clip window: the region the cursor artwork can touch, plus a
/// camera whose translate is shifted so the artwork lands inside a window-sized
/// scratch buffer instead of the whole canvas.
pub(crate) struct Clipped {
    /// Window origin and size in canvas px.
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// The frame rect in canvas px.
    pub(crate) frame: FrameClip,
    /// `camera` with its translate shifted by `(-x, -y)` canvas px.
    pub(crate) camera: RecordlyCameraFrame,
}

impl Clipped {
    /// The scratch buffer the artwork is painted into first.
    /// Fallible: `vec![0u8; w*h*4]` aborts under commit exhaustion.
    pub(crate) fn scratch(&self) -> anyhow::Result<Vec<u8>> {
        crate::types::try_zeroed_rgba(
            "cpu_recordly_scratch",
            crate::types::rgba8_len(self.width, self.height)?,
        )
    }
}

/// The frame rect the overlay must be cut against, in canvas px, or `None` when
/// clipping would change nothing (a full-stage frame with no radius).
pub(crate) fn overlay_clip(clip: &EvaluatedClip, canvas_w: u32, canvas_h: u32) -> Option<FrameClip> {
    analyse(clip, canvas_w, canvas_h)?.clip
}

/// Build the clip window for one cursor frame: a box generous enough for the
/// artwork around the sampled point, offset into a scratch buffer. `None` when
/// the window would be empty, so the caller paints straight onto the canvas.
pub(crate) fn clip_window(
    canvas_w: u32,
    canvas_h: u32,
    frame: &FrameClip,
    geometry: &CameraGeometry,
    camera: &RecordlyCameraFrame,
    cursor: &RecordlyCursorFrame,
    raster: f64,
    outline_px: f64,
) -> Option<Clipped> {
    let zoom = camera.transform.scale;
    let stage = raster * zoom;
    let size = cursor.scale.max(1.0);
    if !(stage.is_finite() && stage > 0.0 && size.is_finite() && cursor.cx.is_finite()
        && cursor.cy.is_finite()
        && camera.transform.x.is_finite()
        && camera.transform.y.is_finite())
    {
        return None;
    }
    // The sampled stage point, then camera and raster into canvas px: exactly
    // the map `super::overlay` applies, so the window follows the artwork.
    let sampled_x = geometry.mask_x + cursor.cx * geometry.mask_width;
    let sampled_y = geometry.mask_y + cursor.cy * geometry.mask_height;
    let centre_x = stage * sampled_x + raster * camera.transform.x;
    let centre_y = stage * sampled_y + raster * camera.transform.y;
    // The overlay div is `2 · size` square, offset by the hotspot, and the click
    // effect can reach past it; `3 · size` bounds the whole artwork around the
    // sampled point, and the non-scaling outline is authored in stage px.
    let radius = stage * (3.0 * size + 4.0 * outline_px) + 2.0;
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let left = (centre_x - radius).floor().clamp(0.0, f64::from(canvas_w)) as u32;
    let top = (centre_y - radius).floor().clamp(0.0, f64::from(canvas_h)) as u32;
    let right = (centre_x + radius).ceil().clamp(0.0, f64::from(canvas_w)) as u32;
    let bottom = (centre_y + radius).ceil().clamp(0.0, f64::from(canvas_h)) as u32;
    if right <= left || bottom <= top {
        return None;
    }
    let mut shifted = camera.clone();
    shifted.transform.x -= f64::from(left) / raster;
    shifted.transform.y -= f64::from(top) / raster;
    Some(Clipped {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
        frame: *frame,
        camera: shifted,
    })
}

/// Composite the scratch window onto the canvas, multiplying every pixel's
/// source alpha by the frame coverage — the exact native form of the div's
/// `overflow: hidden` for artwork painted without a clip stack.
pub(crate) fn composite_window(canvas: &mut [u8], canvas_w: u32, window: &Clipped, scratch: &[u8]) {
    for y in 0..window.height {
        for x in 0..window.width {
            let from = ((y * window.width + x) * 4) as usize;
            let Some(src) = scratch.get(from..from + 4) else {
                continue;
            };
            let src_a = f64::from(src[3]) / 255.0;
            if src_a <= 0.0 {
                continue;
            }
            let canvas_x = window.x + x;
            let canvas_y = window.y + y;
            let coverage = window
                .frame
                .coverage(f64::from(canvas_x) + 0.5, f64::from(canvas_y) + 0.5);
            if coverage <= 0.0 {
                continue;
            }
            let to = ((canvas_y * canvas_w + canvas_x) * 4) as usize;
            let Some(dst) = canvas.get(to..to + 4) else {
                continue;
            };
            let (r, g, b, a) = composite_blend(
                f64::from(dst[0]) / 255.0,
                f64::from(dst[1]) / 255.0,
                f64::from(dst[2]) / 255.0,
                f64::from(dst[3]) / 255.0,
                f64::from(src[0]) / 255.0,
                f64::from(src[1]) / 255.0,
                f64::from(src[2]) / 255.0,
                src_a * coverage,
                BlendMode::Normal,
                0.0,
            );
            let Some(slot) = canvas.get_mut(to..to + 4) else {
                continue;
            };
            slot[0] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            slot[1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            slot[2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            slot[3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}
