//! Renderer-side parity tests for the screen-recording backdrop, and the
//! frame-layout arithmetic shared by the backdrop and the overlay.
//!
//! Numbers are pinned to the preview's own resolvers (`recordly-frame.test.ts`
//! in the TS tree) through the Rust mirrors under `crate::recordly`. Fixtures
//! live in `recordly_test_support.rs`.

use super::recordly_test_support::*;
use ner_evaluation::recordly::CameraGeometry;

// ─── the backdrop ────────────────────────────────────────────────────────────
#[test]
fn a_padded_recording_paints_its_wallpaper_where_the_footage_is_not() {
    let mut rec = recording(None);
    rec.geometry = padded_stage();
    rec.appearance = appearance_with(|a| {
        a.wallpaper = "#FF0000".to_string();
        a.shadow_intensity = 0.0;
    });
    let mut canvas = blank(SIDE);
    paint_recording(&mut canvas, SIDE, &clip_with(Some(rec)), SIDE, SIDE);

    assert_eq!(
        pixel(&canvas, SIDE, 5, 5),
        [255, 0, 0, 255],
        "the backdrop shows in the padding the footage does not cover"
    );
}

#[test]
fn the_frame_shadow_lives_outside_the_frame() {
    let mut rec = recording(None);
    rec.geometry = padded_stage();
    rec.appearance = appearance_with(|a| {
        a.wallpaper = String::new();
        a.shadow_intensity = 0.5;
    });
    let mut canvas = blank(SIDE);
    paint_recording(&mut canvas, SIDE, &clip_with(Some(rec)), SIDE, SIDE);

    // 2 px outside the frame's left edge: inside the shadow's 16 px blur.
    let outside = pixel(&canvas, SIDE, 48, 150);
    assert!(
        (30..160).contains(&outside[3]),
        "a shadow must fall just outside the frame, got {outside:?}"
    );
    assert!(
        outside[..3].iter().all(|c| *c < 40),
        "the shadow is black, got {outside:?}"
    );
    assert_eq!(
        pixel(&canvas, SIDE, 150, 150),
        [0, 0, 0, 0],
        "a CSS box-shadow without `inset` never darkens the frame's own rect"
    );
}

// ─── the frame-layout numbers, pinned to recordly-frame.test.ts ──────────────
#[test]
fn compute_recording_frame_matches_the_ts_numbers() {
    use crate::recordly::frame::compute_recording_frame;
    use ner_evaluation::recordly::CropRegion;

    let full = CropRegion::full();
    let id = compute_recording_frame(&full_stage_1920(), &full, 1920.0, 1080.0, 0.0);
    assert!(id.is_identity);
    assert_eq!(
        (
            id.content.scale,
            id.content.translate_x,
            id.content.translate_y
        ),
        (1.0, 0.0, 0.0)
    );
    assert_eq!(id.frame.radius, 0.0);

    // Padding shrinks to an 80% centred box.
    let pad_geo = CameraGeometry {
        stage_width: 1920.0,
        stage_height: 1080.0,
        mask_x: 192.0,
        mask_y: 108.0,
        mask_width: 1536.0,
        mask_height: 864.0,
    };
    let pad = compute_recording_frame(&pad_geo, &full, 1920.0, 1080.0, 0.0);
    assert!(!pad.is_identity);
    assert!((pad.content.scale - 0.8).abs() < 1e-9);
    assert!((pad.content.translate_x - 192.0).abs() < 1e-9);
    assert!((pad.content.translate_y - 108.0).abs() < 1e-9);

    // The crop origin lands on the frame and the crop stays centred.
    let crop = CropRegion {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
    };
    let cropped = compute_recording_frame(&full_stage_1920(), &crop, 1920.0, 1080.0, 0.0);
    assert!((cropped.content.scale - 2.0).abs() < 1e-9);
    let project = |x: f64, y: f64| {
        (
            cropped.content.translate_x + cropped.content.scale * x,
            cropped.content.translate_y + cropped.content.scale * y,
        )
    };
    let (ox, oy) = project(0.25 * 1920.0, 0.25 * 1080.0);
    assert!(ox.abs() < 1e-9 && oy.abs() < 1e-9);
    let (cxs, cys) = project(0.5 * 1920.0, 0.5 * 1080.0);
    assert!((cxs - 960.0).abs() < 1e-9 && (cys - 540.0).abs() < 1e-9);

    // The radius scales with the short side and the frame never exceeds the stage.
    let round = compute_recording_frame(&full_stage_1920(), &full, 1920.0, 1080.0, 50.0);
    assert!((round.frame.radius - 540.0).abs() < 1e-9);
    let over = compute_recording_frame(
        &CameraGeometry {
            stage_width: 1920.0,
            stage_height: 1080.0,
            mask_x: 0.0,
            mask_y: 0.0,
            mask_width: 4000.0,
            mask_height: 4000.0,
        },
        &full,
        1920.0,
        1080.0,
        50.0,
    );
    assert_eq!(over.frame.width, 1920.0);
    assert_eq!(over.frame.height, 1080.0);
}

#[test]
fn the_appearance_resolvers_match_the_ts_numbers() {
    use crate::recordly::frame::{resolve_background_blur, resolve_frame_shadow};
    use crate::recordly::wallpaper::{resolve_wallpaper, Wallpaper};

    // resolveBackgroundBlur: authored in 640px reference px.
    assert_eq!(resolve_background_blur(8.0, 1920.0).blur_px, 24.0);
    assert_eq!(resolve_background_blur(8.0, 1920.0).overscan_px, 48.0);
    assert_eq!(resolve_background_blur(8.0, 640.0).blur_px, 8.0);
    assert_eq!(resolve_background_blur(8.0, 320.0).blur_px, 4.0);
    assert_eq!(resolve_background_blur(0.0, 1920.0).blur_px, 0.0);
    assert_eq!(resolve_background_blur(-12.0, 1920.0).blur_px, 0.0);
    assert_eq!(resolve_background_blur(f64::NAN, 1920.0).blur_px, 0.0);

    // resolveFrameShadow: 0.67 → offset 17, blur 69, alpha 0.67 at 1536×864.
    let shadow = resolve_frame_shadow(0.67, 1536.0, 864.0).unwrap();
    assert_eq!(
        (shadow.offset_y, shadow.blur, shadow.alpha),
        (17.0, 69.0, 0.67)
    );
    assert!(resolve_frame_shadow(0.0, 1000.0, 600.0).is_none());
    assert_eq!(resolve_frame_shadow(4.0, 1536.0, 864.0).unwrap().alpha, 1.0);

    // resolveWallpaper mirrors the preview's paint/no-paint split.
    assert!(matches!(
        resolve_wallpaper("#0f0f0f", false),
        Some(Wallpaper::Solid(_))
    ));
    assert!(matches!(
        resolve_wallpaper("linear-gradient(45deg, #000, #fff)", false),
        Some(Wallpaper::Linear(_))
    ));
    assert!(matches!(
        resolve_wallpaper("https://cdn.example/wall.png", false),
        Some(Wallpaper::Unsupported(_))
    ));
    // The default wallpaper paints no backdrop element in the preview → None.
    assert!(resolve_wallpaper("color:#0B0B0F", false).is_none());
    assert!(resolve_wallpaper("", false).is_none());
    assert!(resolve_wallpaper("javascript:alert(1)", false).is_none());
    // `removeBackground` unmounts the layer entirely.
    assert!(resolve_wallpaper("#0f0f0f", true).is_none());
}
