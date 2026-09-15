//! octavius-desktop — native shell window (Slint backend-winit, N1).

use anyhow::Result;
use octavius_app::app_state::{AppState, DEFAULT_PROJECT_NAME, LARGE_SCREEN_MIN_PX};
use octavius_app::shell_bindings::apply_toggle;
use octavius_core::history::History;
use octavius_core::model::create_empty_project;
use octavius_desktop::{apply_state, content_size, pin_window, MainWindow};
use octavius_media::registry::AssetRegistry;
use octavius_playback::engine::PlaybackEngine;
use slint::ComponentHandle;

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
    let app = std::rc::Rc::new(std::cell::RefCell::new(AppState::default()));
    if std::env::var("OCTAVIUS_COMPACT").map(|v| v == "1").unwrap_or(false) {
        app.borrow_mut().compact = true;
    }
    let history = std::rc::Rc::new(std::cell::RefCell::new(History::new()));
    let project = std::rc::Rc::new(std::cell::RefCell::new(create_empty_project(DEFAULT_PROJECT_NAME)));
    let _registry = AssetRegistry::new();
    let _playback = PlaybackEngine::new();

    let window = MainWindow::new()?;
    pin_window(&window);
    apply_state(
        &window,
        &app.borrow(),
        &project.borrow(),
        history.borrow().depth() > 0,
        history.borrow().redo_depth() > 0,
    );
    window.set_wide(true);

    let weak_toggle = window.as_weak();
    let app_toggle = app.clone();
    let hist_toggle = history.clone();
    let proj_toggle = project.clone();
    window.on_toggle_panel(move |id| {
        apply_toggle(&mut app_toggle.borrow_mut(), &id);
        if let Some(w) = weak_toggle.upgrade() {
            apply_state(
                &w,
                &app_toggle.borrow(),
                &proj_toggle.borrow(),
                hist_toggle.borrow().depth() > 0,
                hist_toggle.borrow().redo_depth() > 0,
            );
        }
    });

    let weak_undo = window.as_weak();
    let app_undo = app.clone();
    let hist_undo = history.clone();
    let proj_undo = project.clone();
    window.on_undo(move || {
        if let Some(w) = weak_undo.upgrade() {
            let mut p = proj_undo.borrow_mut();
            if hist_undo.borrow_mut().undo(&mut p) {
                apply_state(
                    &w,
                    &app_undo.borrow(),
                    &p,
                    hist_undo.borrow().depth() > 0,
                    hist_undo.borrow().redo_depth() > 0,
                );
            }
        }
    });
    let weak_redo = window.as_weak();
    let app_redo = app.clone();
    let hist_redo = history.clone();
    let proj_redo = project.clone();
    window.on_redo(move || {
        if let Some(w) = weak_redo.upgrade() {
            let mut p = proj_redo.borrow_mut();
            if hist_redo.borrow_mut().redo(&mut p) {
                apply_state(
                    &w,
                    &app_redo.borrow(),
                    &p,
                    hist_redo.borrow().depth() > 0,
                    hist_redo.borrow().redo_depth() > 0,
                );
            }
        }
    });

    let weak_timer = window.as_weak();
    let app_timer = app.clone();
    let hist_timer = history.clone();
    let proj_timer = project.clone();
    let seen = std::rc::Rc::new(std::cell::Cell::new((-1.0f64, -1.0f64)));
    let seen_pos = std::rc::Rc::new(std::cell::Cell::new((-1.0f64, -1.0f64)));
    let stable = std::rc::Rc::new(std::cell::Cell::new(false));
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(250),
        move || {
            if let Some(w) = weak_timer.upgrade() {
                let (cw, ch) = content_size(&w);
                if cw < 100.0 || ch < 200.0 {
                    return;
                }
                let prev = seen.get();
                let pos = w.window().position();
                let ppos = seen_pos.get();
                let moving = (pos.x as f64 - ppos.0).abs() > 1.0
                    || (pos.y as f64 - ppos.1).abs() > 1.0;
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
                apply_state(
                    &w,
                    &app_timer.borrow(),
                    &proj_timer.borrow(),
                    hist_timer.borrow().depth() > 0,
                    hist_timer.borrow().redo_depth() > 0,
                );
            }
        },
    );

    window.run()?;
    drop(timer);
    let _ = LARGE_SCREEN_MIN_PX;
    Ok(())
}
