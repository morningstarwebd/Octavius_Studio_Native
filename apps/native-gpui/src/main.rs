//! GPUI native shell entry point (Phase 1 foundation).
//! Verified against docs.rs/gpui/0.2.2 — see docs/10_UI_PORT_ATLAS/gpuui_conversion/03_*.md.

mod backend;
mod bridge;
mod design_tokens;
mod geometry;
mod shell;
mod timeline_view;
mod transport;
mod ui;
mod video_frame;
mod video_surface;

use gpui::{App, AppContext, Application, Bounds, Point, Size, WindowBounds, WindowOptions};
use shell::AppShell;

fn enable_dpi_awareness() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::HiDpi::{
            SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        // Ignore the error when awareness was already set by the manifest.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn main() {
    enable_dpi_awareness();
    Application::new().run(|cx: &mut App| {
        let width = std::env::var("OCTAVIUS_W")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(geometry::WINDOW_WIDTH);
        let height = std::env::var("OCTAVIUS_H")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(geometry::WINDOW_HEIGHT);

        let bounds = Bounds::new(
            Point {
                x: gpui::px(80.0),
                y: gpui::px(40.0),
            },
            Size {
                width: gpui::px(width),
                height: gpui::px(height),
            },
        );

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Octavius Studio Native (GPUI)".into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let handle = cx
            .open_window(options, |_window, cx| cx.new(|cx| AppShell::new(cx)))
            .expect("failed to open the GPUI application window");

        #[cfg(windows)]
        if std::env::var_os("OCTAVIUS_GPUI_VIDEO_SURFACE")
            .is_some_and(|value| value == "1" || value == "true")
        {
            match video_surface::find_gpui_window(
                "Octavius Studio Native (GPUI)",
                std::process::id(),
            ) {
                Some(parent) => {
                    if let Err(error) = handle.update(cx, |shell, window, cx| {
                        shell.activate_video_surface(window, cx, parent)
                    }) {
                        eprintln!("video surface activation failed: {error}");
                    }
                }
                None => eprintln!("video surface: GPUI window HWND not found"),
            }

            if std::env::var_os("OCTAVIUS_GPUI_TEST_FRAME")
                .is_some_and(|value| value == "1" || value == "true")
            {
                if let Err(error) =
                    handle.update(cx, |shell, _window, cx| shell.present_debug_frame(cx))
                {
                    eprintln!("debug frame presentation failed: {error}");
                }
            }
        }

        // Verification-only: apply an initial UI state for reproducible captures.
        // Production path is untouched unless OCTAVIUS_GPUI_VERIFY is set.
        if let Some(state) = std::env::var_os("OCTAVIUS_GPUI_VERIFY") {
            let state = state.to_string_lossy().into_owned();
            let _ = handle.update(cx, |shell, _window, cx| {
                shell.apply_verify_state(&state, cx);
            });
        }
    });
}
