//! Headless raster contract for N2 icon mounting. This verifies the actual
//! Slint scene at the Rust-owned 1600x900 logical layout, independent of OS
//! window managers and DPI capture issues.

use octavius_app::app_state::AppState;
use octavius_core::model::create_empty_project;
use octavius_desktop::apply_state;
use slint::{ComponentHandle, LogicalSize, Rgba8Pixel};
use std::sync::Once;

static BACKEND: Once = Once::new();

#[derive(Debug)]
struct ShellGeometry {
    center_x: f32,
    center_w: f32,
    right_x: f32,
    right_w: f32,
    timeline_y: f32,
}

fn pixel(buffer: &[Rgba8Pixel], width: usize, x: usize, y: usize) -> Rgba8Pixel {
    buffer[y * width + x]
}

fn near(p: Rgba8Pixel, target: (u8, u8, u8), tolerance: i32) -> bool {
    [(p.r, target.0), (p.g, target.1), (p.b, target.2)]
        .into_iter()
        .all(|(actual, wanted)| (actual as i32 - wanted as i32).abs() <= tolerance)
}

fn any_near(
    buffer: &[Rgba8Pixel],
    width: usize,
    x1: usize,
    y1: usize,
    x2: usize,
    y2: usize,
    target: (u8, u8, u8),
) -> bool {
    let x1 = x1.min(width.saturating_sub(1));
    let y1 = y1.min(1600_usize.max(y1));
    let x2 = x2.clamp(1, width);
    let y2 = y2.clamp(1, 900);
    for y in y1..y2 {
        for x in x1..x2 {
            if near(pixel(buffer, width, x, y), target, 30) {
                return true;
            }
        }
    }
    false
}

fn any_distinct(
    buffer: &[Rgba8Pixel],
    width: usize,
    x1: usize,
    y1: usize,
    x2: usize,
    y2: usize,
    background: (u8, u8, u8),
) -> bool {
    let x2 = x2.clamp(1, width);
    let y2 = y2.clamp(1, 900);
    for y in y1..y2 {
        for x in x1..x2 {
            if !near(pixel(buffer, width, x, y), background, 10) {
                return true;
            }
        }
    }
    false
}

fn render_shell() -> (slint::SharedPixelBuffer<Rgba8Pixel>, ShellGeometry) {
    BACKEND.call_once(|| {
        slint::platform::set_platform(Box::new(i_slint_backend_testing::TestingBackend::new(
            i_slint_backend_testing::TestingBackendOptions {
                mock_time: true,
                threading: false,
                renderer_name: Some(slint::SharedString::from("software")),
            },
        )))
        .expect("headless software renderer initializes");
    });

    let window = octavius_desktop::MainWindow::new().expect("MainWindow constructs");
    let app = AppState::default();
    let project = create_empty_project("Untitled video");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window.window().set_size(LogicalSize::new(1600.0, 900.0));
    apply_state(&window, &app, &project, false, false);
    window.set_wide(true);
    window.show().expect("testing backend show");
    // The Slint testing backend is process-global (`BACKEND.call_once`). A
    // window created earlier in the same process (e.g. the ColorPickerPreview
    // in the sibling test) can leave the platform reporting a stale size, which
    // made this snapshot come back at the wrong dimensions depending on test
    // order. Re-assert the logical size AFTER `show()` so the snapshot is
    // always taken at the documented 1600x900 contract.
    window.window().set_size(LogicalSize::new(1600.0, 900.0));
    window.window().request_redraw();
    let buffer = window.window().take_snapshot().expect("software snapshot");
    let geometry = ShellGeometry {
        center_x: window.get_center_x(),
        center_w: window.get_center_w(),
        right_x: window.get_right_x(),
        right_w: window.get_right_w(),
        timeline_y: window.get_timeline_y(),
    };
    (buffer, geometry)
}

#[test]
fn navbar_rail_and_media_icons_rasterize() {
    let (buffer, g) = render_shell();
    assert_eq!(buffer.width(), 1600);
    assert_eq!(buffer.height(), 900);
    let pixels = buffer.as_slice();

    // React 1600x900 contract: right column is the final 316.8px band.
    let right_x = g.right_x as usize;
    let right_end = (g.right_x + g.right_w) as usize;
    assert!(
        any_near(pixels, 1600, right_x, 10, right_end, 40, (154, 154, 163)),
        "Agent X muted text/icon did not rasterize in the right navbar column"
    );
    assert!(
        any_near(pixels, 1600, right_x, 10, right_end, 40, (184, 162, 254)),
        "Download purple gradient did not rasterize in the right navbar column"
    );

    // First editing-rail button: TS editing-toolbar.tsx:215-216 gives the rail
    // `py-2` (8px) vertical padding, a 4px `gap-1`, and top alignment
    // (`items-center` only centres horizontally — there is no `justify-center`).
    // So button 1 spans rail_top+8 .. rail_top+40 and its icon centres at
    // rail_top + 24. The rail is the first child of the timeline panel, so
    // rail_top == timeline_y.
    let rail_x = g.center_x as usize;
    let rail_y = (g.timeline_y + 8.0 + 16.0) as usize;
    assert!(
        any_near(
            pixels,
            1600,
            rail_x + 16,
            rail_y - 6,
            rail_x + 28,
            rail_y + 6,
            (154, 154, 163)
        ),
        "first editing-rail icon did not rasterize"
    );

    // Nine media buttons, centered in the timeline center column.
    let row_w = 9 * 32 + 8 * 8;
    let media_start = (g.center_x + (g.center_w - row_w as f32) / 2.0) as usize;
    let media_y = (g.timeline_y + 24.0) as usize;
    for idx in 0..9usize {
        let x = media_start + idx * 40 + 9;
        assert!(
            any_distinct(
                pixels,
                1600,
                x,
                media_y - 7,
                x + 14,
                media_y + 7,
                (27, 27, 34)
            ),
            "media-toolbar icon {} did not rasterize at x {}",
            idx + 1,
            x
        );
    }
}

#[test]
fn color_picker_preview_rasterizes_checkerboard_and_board() {
    let _ = render_shell(); // initializes shared headless backend
    let preview = octavius_desktop::ColorPickerPreview::new().expect("color preview");
    preview
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    preview.show().expect("show color preview");
    preview.window().request_redraw();
    let buffer = preview.window().take_snapshot().expect("color snapshot");
    assert_eq!(buffer.width(), 288);
    assert_eq!(buffer.height(), 304);
    let pixels = buffer.as_slice();
    assert!(
        near(pixel(pixels, 288, 16, 64), (255, 255, 255), 30),
        "board saturation layer is not white"
    );
    assert!(
        near(pixel(pixels, 288, 16, 248), (255, 255, 255), 30),
        "alpha checkerboard white tile missing"
    );
    assert!(
        near(pixel(pixels, 288, 22, 248), (128, 128, 128), 30),
        "alpha checkerboard gray tile missing"
    );
}
