//! Screen-recording overlay consumption in the native renderer.
//!
//! The evaluation crate (`ner-evaluation::recordly`) already parses
//! `clip.details.recordly`, folds the camera zoom into `EvaluatedClip.transform`
//! and attaches the per-frame result to `EvaluatedClip.recordly`. Until this
//! module, nothing in `ner-renderer` *read* it, so native preview and exported
//! frames painted no cursor and no appearance treatment — the single
//! highest-impact blocker in the migration (parity matrix rows 10.1 / 10.2 / 12.1).
//!
//! The module mirrors the DOM of `player/items/screen-recording-layer.tsx`, in
//! its paint order:
//!
//! 1. [`css_backdrop`] + [`frame_paint`] lay the **wallpaper** (with the blur's
//!    overscan) and the **frame shadow** down before the footage;
//! 2. [`prepare`] folds the appearance **content map** into the clip transform so
//!    the media composite places the footage inside the frame rect, and hands the
//!    pixel loop the rounded-rect coverage that is the native form of the frame's
//!    `overflow: hidden` + `borderRadius` ([`rounded_clip`]);
//! 3. [`overlay`] draws the replayed **cursor** and its spotlight / ripple / echo
//!    click effect, riding the camera exactly like the DOM nests it in the
//!    camera-transformed stage box, then [`prepare`] cuts it against the same
//!    frame rect;
//! 4. [`appearance`] is the numeric mirror of the preview's `frame.ts` /
//!    `scene-effects.ts`, pinned by the parity tests.
//!
//! What is deliberately NOT painted, reported rather than papered over:
//!
//! * `url()` / bare-http wallpapers (no asset decode path from a CSS string) and
//!   `radial-gradient()` / `conic-gradient()` (no sampler) paint nothing. See
//!   [`css_backdrop`].
//! * The wallpaper's `filter: blur()` is not convolved. For the two classes this
//!   port paints (flat colour, linear gradient) a blur whose layer is inset by
//!   `ceil(2σ·2)` px on every side is provably invisible on canvas, so only the
//!   gradient-box shift the blur causes is mirrored.
//! * The frame rect is placed as `raster · stage px`, so a recording clip with a
//!   *user* transform (timeline rotation / scale / offset other than the camera
//!   fold) would have its furniture and pointer mis-registered — the same
//!   assumption [`overlay`] already makes about the overlay. The content-map fold
//!   itself is exact for any rotation, anchor or flip.
//! * Webcam, captions and annotation overlays, cursor motion blur and the zoom
//!   motion blur are separate slices of the parity matrix and are not here.
//! * Only the CPU path is hooked: the GPU executor and `parallel_composite_clip`
//!   do not see the appearance frame.
//!
//! Identity fast path (hard requirement): a clip with `recordly: None`, a
//! disabled recording, or an idle camera with no cursor and no appearance change
//! paints nothing and leaves the canvas byte-identical.

mod appearance;
mod css_backdrop;
mod frame_paint;
mod overlay;
mod prepare;
mod raster;
mod rounded_clip;

// Re-exported for the parity tests in `src/tests/recordly_overlay_tests.rs`.
#[allow(unused_imports)]
pub(crate) use appearance::{
    compute_recording_frame, resolve_background_blur, resolve_frame_shadow,
    resolve_wallpaper_background, BlurLayout, ContentMap, FrameRect, FrameShadow,
    RecordingFrameLayout, Wallpaper,
};
// The media composite (`timeline/composite/media.rs`) drives the footage half of
// the appearance frame through these.
pub(crate) use prepare::Prep;

#[cfg(test)]
mod frame_tests;

#[cfg(test)]
mod tests;

use ner_evaluation::raster_scale::media_raster_factor;
use ner_evaluation::recordly::get_cursor_shape;
use ner_evaluation::types::EvaluatedClip;

/// Draw the screen-recording overlay for one already-composited clip.
///
/// Called after the media clip paints its footage so the cursor sits on top of
/// the video and rides the same camera the footage was zoomed by. No-op unless
/// the clip carries a visible cursor.
pub(crate) fn paint(canvas: &mut [u8], width: u32, height: u32, clip: &EvaluatedClip) {
    let Some(recording) = clip.recordly.as_ref() else {
        return;
    };
    if !recording.enabled {
        return;
    }
    // A disabled recording evaluates to `cursor: None`, so the identity and
    // idle-camera cases fall straight through without touching the canvas.
    let Some(cursor) = recording.cursor.as_ref() else {
        return;
    };
    if !cursor.visible {
        return;
    }
    let raster = media_raster_factor(clip);
    // The overlay belongs to the clip's pixels, so it dissolves with them: the
    // same `compositing.opacity * transition_opacity` the media composite used.
    let alpha = clip.compositing.opacity * clip.transition_opacity;
    let geometry = &recording.geometry;
    let camera = &recording.camera;
    // The frame div's `overflow: hidden` cuts the pointer too, and a pointer near
    // an edge would otherwise spill out of the rounded frame. Painting into a
    // window-sized scratch and compositing it against the frame coverage is the
    // exact same cut without a clip stack; a frame that already covers the
    // canvas skips the whole path.
    let Some(frame) = prepare::overlay_clip(clip, width, height) else {
        overlay::paint_cursor(canvas, width, height, cursor, geometry, camera, raster, alpha);
        return;
    };
    let outline = get_cursor_shape(&cursor.cursor_style, cursor.cursor_type).stroke_width;
    let Some(window) =
        prepare::clip_window(width, height, &frame, geometry, camera, cursor, raster, outline)
    else {
        return;
    };
    // Allocation pressure: skip the clipped-cursor pass this frame (the
    // helper already recorded pressure); never abort the process.
    let Ok(mut scratch) = window.scratch() else {
        return;
    };
    overlay::paint_cursor(
        &mut scratch,
        window.width,
        window.height,
        cursor,
        geometry,
        &window.camera,
        raster,
        alpha,
    );
    prepare::composite_window(canvas, width, &window, &scratch);
}
