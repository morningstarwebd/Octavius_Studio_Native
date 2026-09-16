//! octavius-desktop — native shell window (Slint backend-winit, N1).
//!
//! N3.5/N4: every engine mutation flows through one bridge — Slint event →
//! [`TimelineController`] → `EditorCommand` → [`Store::dispatch`] → reducer →
//! [`refresh`] re-projection. Panel visibility stays in [`AppState`] (the
//! React-context equivalent, not engine commands); undo/redo call the store
//! directly, never dispatched as commands (TS `engineStore.undo()`/`redo()`).

use anyhow::Result;
use octavius_app::app_state::{AppState, DEFAULT_STORED_PROJECT_NAME, LARGE_SCREEN_MIN_PX};
use octavius_desktop::{
    apply_effects_panel, apply_media_panel, apply_source_panel, apply_text_panel,
    apply_transitions_panel, bind_audio, bind_color, bind_effects, bind_export, bind_keyframe,
    bind_media_panel, bind_player, bind_source, bind_text, bind_timeline, bind_transitions,
    push_monitor, refresh, MediaUi, PlaybackController, SourceUi, TextUi, TimelineController,
    TransitionsUi,
};
use octavius_media::registry::AssetRegistry;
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
    let ctl = Rc::new(RefCell::new(TimelineController::new(DEFAULT_STORED_PROJECT_NAME)));
    let player = Rc::new(RefCell::new(PlaybackController::new()));
    let transitions_ui = Rc::new(RefCell::new(TransitionsUi::new()));
    let text_ui = Rc::new(RefCell::new(TextUi::new()));
    let media_ui = Rc::new(RefCell::new(MediaUi::new()));
    let source_ui = Rc::new(RefCell::new(SourceUi::new()));
    let _registry = AssetRegistry::new();

    let window = octavius_desktop::MainWindow::new()?;
    octavius_desktop::pin_window(&window);
    refresh(&window, &app.borrow(), &ctl.borrow());
    apply_effects_panel(&window, &ctl.borrow());
    apply_transitions_panel(&window, &ctl.borrow(), &transitions_ui.borrow());
    apply_text_panel(&window, &ctl.borrow(), &text_ui.borrow());
    apply_media_panel(&window, &ctl.borrow(), &media_ui.borrow());
    apply_source_panel(&window, &app.borrow(), &ctl.borrow(), &source_ui.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    window.set_wide(true);

    // All shell + timeline callbacks share one wiring authority.
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    bind_transitions(&window, &app, &ctl, &player, &transitions_ui);
    bind_text(&window, &app, &ctl, &player, &text_ui);
    bind_color(&window, &app, &ctl, &player, &text_ui);
    bind_audio(&window, &app, &ctl, &player, &text_ui);
    bind_keyframe(&window, &app, &ctl, &player, &text_ui);
    bind_media_panel(&window, &app, &ctl, &media_ui);
    bind_source(&window, &app, &ctl, &source_ui);
    bind_export(&window, &ctl);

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

    // N5 playback clock (~30Hz): the engine is the per-frame authority while
    // playing (live-playhead split); the store mirrors it via SET_PLAYHEAD.
    // When paused, the clock follows the store (ruler/timeline seeks) and the
    // monitor re-renders only when the playhead actually moved.
    let play_weak = window.as_weak();
    let play_app = app.clone();
    let play_ctl = ctl.clone();
    let play_player = player.clone();
    let last_tick = Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let last_pushed = Rc::new(std::cell::Cell::new(f64::NAN));
    let play_timer = slint::Timer::default();
    play_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(33),
        move || {
            let Some(w) = play_weak.upgrade() else {
                return;
            };
            let dt = last_tick.get().elapsed().as_secs_f64() * 1000.0;
            last_tick.set(std::time::Instant::now());
            // Store is the play/pause authority; the engine is the clock.
            let playing = play_player
                .borrow_mut()
                .reconcile(&mut play_ctl.borrow_mut(), dt.min(250.0));
            if playing {
                refresh(&w, &play_app.borrow(), &play_ctl.borrow());
                push_monitor(&w, &play_ctl.borrow().store.project, &play_player.borrow());
                last_pushed.set(play_player.borrow().engine.transport.playhead_ms);
            } else {
                let t = play_player.borrow().engine.transport.playhead_ms;
                if t != last_pushed.get() {
                    push_monitor(&w, &play_ctl.borrow().store.project, &play_player.borrow());
                    last_pushed.set(t);
                }
            }
        },
    );

    window.run()?;
    drop(timer);
    drop(play_timer);
    let _ = LARGE_SCREEN_MIN_PX;
    Ok(())
}
