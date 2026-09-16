//! N8 text/caption panel wiring proof in the generated native window.
//!
//! Real application verification, not merely command state: every control is
//! invoked through its Slint callback and the resulting project is evaluated +
//! rasterized through the native pipeline. One `#[test]` because headless Slint
//! windows are thread-pinned.

use octavius_app::app_state::AppState;
use octavius_core::commands::set_playhead;
use octavius_desktop::{
    apply_effects_panel, apply_text_panel, apply_transitions_panel, bind_effects, bind_player,
    bind_text, bind_timeline, bind_transitions, push_monitor, refresh, MainWindow,
    PlaybackController, TextUi, TimelineController, TransitionsUi,
};
use octavius_playback::scene::{render_monitor, MONITOR_H, MONITOR_W};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Once;

static BACKEND: Once = Once::new();

fn backend() {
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
}

fn checksum(rgba: &[u8]) -> u64 {
    rgba.iter()
        .fold(0u64, |acc, b| acc.wrapping_mul(31).wrapping_add(*b as u64))
}

fn white_ink_count(rgba: &[u8]) -> usize {
    rgba.chunks_exact(4)
        .filter(|px| px[0] > 180 && px[1] > 180 && px[2] > 180 && px[3] > 40)
        .count()
}

fn frame_bytes(project: &octavius_core::model::Project, t: f64) -> Vec<u8> {
    render_monitor(project, t, MONITOR_W, MONITOR_H)
        .unwrap()
        .rgba
}

#[test]
fn text_font_caption_animation_panel_drives_real_monitor_frames() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("n8")));
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    let tui: Rc<RefCell<TransitionsUi>> = Rc::new(RefCell::new(TransitionsUi::new()));
    let ui: Rc<RefCell<TextUi>> = Rc::new(RefCell::new(TextUi::new()));
    let sync = |ctl: &TimelineController| {
        let project = ctl.store.project.clone();
        checksum(&frame_bytes(&project, 500.0))
    };
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    bind_transitions(&window, &app, &ctl, &player, &tui);
    bind_text(&window, &app, &ctl, &player, &ui);
    refresh(&window, &app.borrow(), &ctl.borrow());
    apply_effects_panel(&window, &ctl.borrow());
    apply_transitions_panel(&window, &ctl.borrow(), &tui.borrow());
    apply_text_panel(&window, &ctl.borrow(), &ui.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());

    assert_eq!(window.get_font_families().iter().count(), 187);
    assert_eq!(window.get_text_animations().iter().count(), 12);
    assert_eq!(window.get_caption_templates().iter().count(), 30);

    let blank = sync(&ctl.borrow());
    window.invoke_text_add();
    let id = window.get_text_target_id().to_string();
    assert!(window.get_has_text_target());
    assert_eq!(window.get_text_target_type(), "Text");
    assert_eq!(window.get_text_content(), "New Text");
    let rendered_text = frame_bytes(&ctl.borrow().store.project, 500.0);
    assert!(
        white_ink_count(&rendered_text) > 0,
        "Add Text should rasterize white ink"
    );
    assert_ne!(
        blank,
        checksum(&rendered_text),
        "Add Text changes the monitor"
    );

    window.invoke_text_content_edited(id.as_str().into(), "edited native text".into());
    assert_eq!(window.get_text_content(), "edited native text");
    let edited = sync(&ctl.borrow());
    assert_ne!(blank, edited);
    assert_ne!(checksum(&rendered_text), edited);

    window.invoke_right_tab_selected("subtitle".into());
    assert_eq!(window.get_right_tab(), "subtitle");
    window.invoke_right_tab_selected("text".into());

    let before_font = sync(&ctl.borrow());
    let bebas = "font_dPgqNaXGEhj4b6lELZorieZO";
    let anon = "font_45IBO7bq9UtOspMEWBuXOsbg";
    window.invoke_font_picked(bebas.into());
    assert_eq!(window.get_text_font_family(), "Bebas Neue");
    let after_bebas = sync(&ctl.borrow());
    window.invoke_font_picked(anon.into());
    assert_eq!(window.get_text_font_family(), "Anonymous Pro");
    let after_anon = sync(&ctl.borrow());
    assert_ne!(before_font, after_bebas, "font selector changes frame A");
    assert_ne!(after_bebas, after_anon, "font selector changes frame B");

    window.invoke_text_property_number(id.as_str().into(), "fontSize".into(), 180.0);
    assert_eq!(window.get_text_font_size(), 180.0);
    assert_ne!(
        after_anon,
        sync(&ctl.borrow()),
        "font size changes the rendered frame"
    );
    window.invoke_text_property_number(id.as_str().into(), "fontSize".into(), 80.0);

    window.invoke_text_property_string(id.as_str().into(), "color".into(), "#0000ff".into());
    assert_eq!(window.get_text_color(), "#0000ff");
    assert_ne!(
        after_anon,
        sync(&ctl.borrow()),
        "color changes the rendered frame"
    );

    window.invoke_text_transform(id.as_str().into(), "x".into(), 120.0);
    assert_eq!(window.get_text_x(), 120.0);
    assert_ne!(
        after_anon,
        sync(&ctl.borrow()),
        "position changes the rendered frame"
    );

    window.invoke_text_animation_picked("slideLeft".into());
    assert_eq!(window.get_text_animation_name(), "slideLeft");
    let anim_start = checksum(&frame_bytes(&ctl.borrow().store.project, 0.0));
    let anim_mid = checksum(&frame_bytes(&ctl.borrow().store.project, 80.0));
    let anim_end = checksum(&frame_bytes(&ctl.borrow().store.project, 400.0));
    assert_ne!(
        anim_start, anim_mid,
        "gallery animation must change over time"
    );
    assert_ne!(anim_mid, anim_end, "gallery animation must settle");
    window.invoke_text_animation_picked("".into());
    assert_eq!(window.get_text_animation_name(), "");

    let caption = "native caption";
    window.invoke_caption_add(caption.into());
    let cap_id = window.get_text_target_id().to_string();
    assert_eq!(window.get_text_target_type(), "Caption");
    assert_eq!(window.get_right_tab(), "subtitle");
    assert_eq!(window.get_text_content(), caption);

    let cap_plain = sync(&ctl.borrow());
    ctl.borrow_mut().store.dispatch(set_playhead(500.0));
    window.invoke_right_tab_selected("subtitle".into());
    let before_template = checksum(&frame_bytes(&ctl.borrow().store.project, 500.0));
    window.invoke_caption_template_picked("black-punch".into());
    assert_ne!(
        before_template,
        sync(&ctl.borrow()),
        "caption template reaches pixels"
    );
    assert!(window.get_caption_templates().iter().count() > 0);
    assert_eq!(window.get_text_target_id(), cap_id.clone());
    assert!(cap_plain != 0);
}
