//! Screen-recording overlay drawing for the CPU timeline renderer.
//!
//! WHAT THIS DRAWS
//! ---------------
//! The per-frame state the evaluation attaches at `EvaluatedClip::recordly`
//! (`ner_evaluation::recordly::EvaluatedScreenRecording`):
//!
//! * the replayed cursor (shape, hotspot anchor, sway rotation, size, platform
//!   paint colours and stroke) and its click effect (ripple / spotlight / echo),
//!   placed by `layout` and rasterised by `plan` + `draw`;
//! * the recording's backdrop — the wallpaper layer and the frame's drop shadow
//!   — in `backdrop` + `wallpaper`, driven by the frame layout numbers in `frame`,
//!   which are the mirror of the preview's `recordly/frame.ts`.
//!
//! COORDINATE SPACE — the part that has to be right
//! ------------------------------------------------
//! The preview mounts the overlay as a sibling of the footage **inside the
//! stage-sized div that carries the camera transform**
//! (`player/items/screen-recording-layer.tsx`, and `ScreenRecordingCursorOverlay`
//! inside it), i.e. the cursor rides the *zoomed* footage; it is not a stage-space
//! sticker. Natively the camera is already folded into `clip.transform` by the
//! evaluation's `compose_camera_into_transform`, and `composite_clip` rasterises
//! the footage with the affine `layout::media_affine` transcribes, so the overlay
//! draws through **that same affine** and can never apply the camera twice. Two
//! consequences, both intended and both matching the preview: a camera zoom
//! enlarges and displaces the cursor exactly as it does the desktop underneath
//! it, and the cursor is cut by the recorded frame box — its four edges and its
//! authored corner radius, the preview's `overflow: "hidden"` plus
//! `borderRadius` on the same div.
//!
//! The cursor's own size arrives in recording-stage pixels (`cursor.scale`), so
//! it is converted with the displayed-region ratio `kept_source / mask_width`
//! from the evaluated geometry — the same ratio the preview's padded layout uses
//! for the footage it displays. `vector-effect="non-scaling-stroke"` on the
//! artwork is reproduced by measuring the stroke in stage pixels, so it survives
//! the clip/camera/raster scale but not the cursor's shape scale.
//!
//! CALL ORDER
//! ----------
//! `composite_clip` runs [`paint_backdrop`] before its pixel loop and
//! [`paint_overlay`] after, so the footage lands on top of the wallpaper and the
//! pointer lands on top of the footage — the preview's DOM order. Both take the
//! same `opacity` and `raster_s` the footage used, and a partially transparent
//! layer is painted at full strength and then recombined as one group
//! (`timeline/composite/group.rs`), matching the single element the preview
//! dims. [`Layer::footage_clip`] cuts the footage to the frame box the same way
//! (`overflow: hidden` plus the authored corner radius), and
//! [`Layer::content_fold`] re-places it for a padded or cropped frame.
//!
//! WHAT IS **NOT** RENDERED (no silent simplification)
//! ---------------------------------------------------
//! * **GPU backend.** This is the CPU `TimelineRenderer` path only; the GPU
//!   executor has no overlay pass. [`cpu_owns_frame`] is the gate that keeps that
//!   honest: `pipeline` routes any frame carrying a paintable recording to the
//!   CPU compositor, so preview and export both get the cursor — at CPU speed.
//! * **Webcam and auto-caption overlays.** Not part of the evaluated frame; a
//!   separate slice.
//! * **Motion blur.** `RecordlyCameraFrame::motion_blur` is carried but never
//!   applied — the preview does not blur either.
//! * **Custom cursor artwork.** `CursorSettings::custom_asset_ref` is ignored by
//!   both renderers: the shapes come from the procedural clean-room geometry in
//!   `ner_evaluation::recordly::cursor_shapes`, which has a polygon set for every
//!   `CursorType` and every style, so no style is left without geometry.
//! * **Image / gradient-url wallpapers.** Recognised, never painted: there is no
//!   decode path reachable from the compositor for a wallpaper asset, and
//!   inventing one would be a second media authority (see `wallpaper`).
//! * **A rotated or mirrored recording layer.** The backdrop and the frame clip
//!   need an axis-aligned map; `layout::canvas_frame` declines otherwise and only
//!   the cursor (which rides the media affine) is drawn.
//! * **Click-effect centre.** The preview centres the effect at shape-space
//!   `(100, 100)` — a documented quirk of that component, not the pointer and
//!   not the box centre. Reproduced exactly; see `plan::Placement::push_click_effect`.
//!
//! Identity fast path (hard requirement): a clip with `recordly: None`, a
//! disabled recording, a fully dissolved layer or an invisible cursor leaves the
//! canvas byte-identical — no backdrop, no overlay, no per-pixel work.
//!
//! No logging on this path: it runs per visible clip per frame.

pub(crate) mod backdrop;
pub(crate) mod color;
pub(crate) mod draw;
pub(crate) mod frame;
pub(crate) mod geometry;
pub(crate) mod layout;
pub(crate) mod plan;
pub(crate) mod wallpaper;

use crate::{EvaluatedClip, EvaluatedFrame};
use ner_evaluation::recordly::EvaluatedScreenRecording;

use wallpaper::resolve_wallpaper;

/// Shared inputs every entry point needs: the layer's own opacity and raster
/// factor plus the decoded frame dimensions the media composite just used.
#[derive(Clone, Copy)]
pub(crate) struct Layer<'a> {
    pub(crate) clip: &'a EvaluatedClip,
    pub(crate) recording: &'a EvaluatedScreenRecording,
    pub(crate) src_w: u32,
    pub(crate) src_h: u32,
    pub(crate) opacity: f64,
    pub(crate) raster_s: f64,
}

impl<'a> Layer<'a> {
    /// Read the screen-recording state off a clip. `None` for every clip that
    /// is not a recording, and for a disabled one, so those frames never reach
    /// a single paint helper.
    pub(crate) fn new(
        clip: &'a EvaluatedClip,
        src_w: u32,
        src_h: u32,
        opacity: f64,
        raster_s: f64,
    ) -> Option<Self> {
        let recording = clip.recordly.as_ref()?;
        if !recording.enabled || opacity <= 0.0 {
            return None;
        }
        Some(Self {
            clip,
            recording,
            src_w,
            src_h,
            opacity,
            raster_s,
        })
    }

    /// The padded/cropped re-placement of the footage (`frame.content`), in
    /// footage px, or `None` when the frame is the whole stage at full crop.
    /// The media composite folds it into its own inverse map; the overlay never
    /// sees it, because the preview's cursor is a sibling of the content div.
    ///
    /// Gated on [`Self::footage_clip`] — the same axis-aligned map the frame
    /// rect needs — so the folded crop lands exactly on the rect cutting it; a
    /// rotated or mirrored layer declines both and keeps the unfolded footage.
    pub(crate) fn content_fold(&self) -> Option<layout::ContentFold> {
        self.footage_clip()?;
        layout::content_fold(self.recording, self.src_w, self.src_h)
    }

    /// The rect the footage is cut to, in canvas px: the preview's frame box,
    /// which carries `overflow: "hidden"` plus the authored `borderRadius`
    /// (`player/items/screen-recording-layer.tsx`). `None` for a rotated or
    /// mirrored map, where a rounded rect cannot be mapped without resampling
    /// it — that footage then paints uncut, like every ordinary clip.
    pub(crate) fn footage_clip(&self) -> Option<frame::FrameClip> {
        layout::canvas_frame(
            self.clip,
            self.recording,
            self.src_w,
            self.src_h,
            self.raster_s,
        )
        .map(|placement| placement.frame)
    }
}

/// Whether the CPU compositor must produce this clip's overlay.
///
/// The GPU executor has no overlay pass, so `pipeline` routes a frame carrying
/// a clip this returns `true` for to the `TimelineRenderer`. The condition
/// mirrors [`Layer::new`] plus the invisible-clip skip in `timeline/core.rs`: a
/// hidden, disabled or fully dissolved recording paints zero pixels, so it must
/// not cost the frame its GPU backend.
pub(crate) fn cpu_owns_clip(clip: &EvaluatedClip) -> bool {
    clip.visible
        && clip
            .recordly
            .as_ref()
            .is_some_and(|recording| recording.enabled)
        && clip.compositing.opacity * clip.transition_opacity > 0.0
}

/// [`cpu_owns_clip`] for a whole frame. One paintable recording is enough: the
/// executor renders the frame as a single graph, with no per-clip backend.
pub(crate) fn cpu_owns_frame(evaluated: &EvaluatedFrame) -> bool {
    evaluated.clips.iter().any(|clip| cpu_owns_clip(clip))
}

/// Paint the wallpaper and the frame shadow across the canvas, under the
/// footage. Nothing here is a no-op guess: the default wallpaper resolves to
/// `None` (the preview mounts no backdrop element for `color:#0B0B0F`), a zero
/// shadow intensity resolves to `None`, and a frame that already spans the
/// canvas hides both behind the footage — so an idle appearance paints exactly
/// zero pixels.
pub(crate) fn paint_backdrop(
    canvas: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    layer: &Layer,
) {
    let appearance = &layer.recording.appearance;
    let Some(placement) = layout::canvas_frame(
        layer.clip,
        layer.recording,
        layer.src_w,
        layer.src_h,
        layer.raster_s,
    ) else {
        return;
    };
    let frame = &placement.frame;
    if frame.covers(f64::from(canvas_width), f64::from(canvas_height)) {
        return;
    }
    let per_stage = placement.per_stage;
    if let Some(wallpaper) = resolve_wallpaper(&appearance.wallpaper, appearance.remove_background)
    {
        let blur = frame::resolve_background_blur(
            appearance.background_blur,
            layer.recording.geometry.stage_width,
        );
        backdrop::paint_wallpaper(
            canvas,
            canvas_width,
            canvas_height,
            &wallpaper,
            blur.overscan_px * per_stage,
            layer.opacity,
        );
    }
    if let Some(shadow) = frame::resolve_frame_shadow(
        appearance.shadow_intensity,
        layer.recording.geometry.mask_width,
        layer.recording.geometry.mask_height,
    ) {
        let shadow = frame::FrameShadow {
            offset_y: shadow.offset_y * per_stage,
            blur: shadow.blur * per_stage,
            alpha: shadow.alpha,
        };
        backdrop::paint_frame_shadow(
            canvas,
            canvas_width,
            canvas_height,
            frame,
            &shadow,
            layer.opacity,
        );
    }
}

/// Paint the replayed cursor and its click effect over the footage.
pub(crate) fn paint_overlay(
    canvas: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    layer: &Layer,
) {
    let Some(cursor) = layer.recording.cursor.as_ref() else {
        return;
    };
    if !cursor.visible {
        return;
    }
    let Some(paint) = plan::build(
        layer.clip,
        layer.recording,
        cursor,
        layer.src_w,
        layer.src_h,
        layer.raster_s,
    ) else {
        return;
    };
    let mut surface = draw::Surface::new(
        canvas,
        canvas_width,
        canvas_height,
        layer.opacity,
        Some(paint.clip),
        layer.footage_clip(),
    );
    for op in &paint.ops {
        surface.paint(op);
    }
}
