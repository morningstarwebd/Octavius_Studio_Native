//! octavius-desktop — native shell window (Slint backend-winit, N1).
//!
//! N3.5/N4: every engine mutation flows through one bridge — Slint event →
//! [`TimelineController`] → `EditorCommand` → [`Store::dispatch`] → reducer →
//! [`refresh`] re-projection. Panel visibility stays in [`AppState`] (the
//! React-context equivalent, not engine commands); undo/redo call the store
//! directly, never dispatched as commands (TS `engineStore.undo()`/`redo()`).

use anyhow::Result;
use octavius_app::app_state::{AppState, DEFAULT_PROJECT_NAME, LARGE_SCREEN_MIN_PX};
use octavius_desktop::{bind_timeline, refresh, TimelineController};
use octavius_media::registry::AssetRegistry;
use octavius_playback::engine::PlaybackEngine;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

#[cfg(windows)]
fn disable_dpi_scaling() {
    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDpiAwarenessContext(context: isize) -> bool;
    }
    const DPI_AWARENESS_CONTEXT_UNAWARE: isize = -1;
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
    }
}

#[cfg(not(windows))]
fn disable_dpi_scaling() {}

fn main() -> Result<()> {
    disable_dpi_scaling();
    let app = Rc::new(RefCell::new(AppState::default()));
    if std::env::var("OCTAVIUS_COMPACT")
        .map(|v| v == "1")
        .unwrap_or(false)
    {
        app.borrow_mut().compact = true;
    }
    let ctl = Rc::new(RefCell::new(TimelineController::new(DEFAULT_PROJECT_NAME)));
    let _registry = AssetRegistry::new();
    let _playback = PlaybackEngine::new();

    let window = octavius_desktop::MainWindow::new()?;
    octavius_desktop::pin_window(&window);
    refresh(&window, &app.borrow(), &ctl.borrow());
    window.set_wide(true);

    // All shell + timeline callbacks share one wiring authority.
    bind_timeline(&window, &app, &ctl);

    let weak_timer = window.as_weak();
    let app_timer = app.clone();
    let ctl_timer = ctl.clone();
    let seen = Rc::new(std::cell::Cell::new((-1.0f64, -1.0f64)));
    let seen_pos = Rc::new(std::cell::Cell::new((-1.0f64, -1.0f64)));
    let stable = Rc::new(std::cell::Cell::new(false));
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(250),
        move || {
            if let Some(w) = weak_timer.upgrade() {
                let (cw, ch) = octavius_desktop::content_size(&w);
                if cw < 100.0 || ch < 200.0 {
                    return;
                }
                let prev = seen.get();
                let pos = w.window().position();
                let ppos = seen_pos.get();
                let moving =
                    (pos.x as f64 - ppos.0).abs() > 1.0 || (pos.y as f64 - ppos.1).abs() > 1.0;
                if (cw - prev.0).abs() > 1.0 || (ch - prev.1).abs() > 1.0 {
                    seen.set((cw, ch));
                    stable.set(false);
                    return;
                }
                if moving {
                    stable.set(false);
                }
                seen_pos.set((pos.x as f64, pos.y as f64));
                if stable.get() {
                    return;
                }
                stable.set(true);
                refresh(&w, &app_timer.borrow(), &ctl_timer.borrow());
            }
        },
    );

    window.run()?;
    drop(timer);
    let _ = LARGE_SCREEN_MIN_PX;
    Ok(())
}
