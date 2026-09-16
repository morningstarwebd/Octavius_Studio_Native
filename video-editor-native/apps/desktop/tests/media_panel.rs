//! N12 headless panel proof: Project/Media panel → real file on disk →
//! `octavius_app::media_ops::import_media_file` (real `ffprobe` probe) →
//! `AddMediaAsset` → reducer → Slint `media-assets` model → search filter →
//! undo.
//!
//! The audit's N12 finding was that the media registry had **no
//! user-reachable entry point at all**: the panel was a label-only
//! placeholder, so an import could not be performed from the UI even though
//! the state layer existed. This test drives the *panel's own callbacks* —
//! `media-import-path-changed` then `media-import` — rather than calling the
//! Rust helper directly, so it fails if the wiring is broken anywhere along
//! `Slint callback → binding → store → projection → Slint model`.
//!
//! One `#[test]` (headless Slint windows are thread-pinned, and the testing
//! backend is process-global via `Once`).

use octavius_app::app_state::AppState;
use octavius_desktop::{
    apply_media_panel, bind_media_panel, MainWindow, MediaUi, TimelineController,
};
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

/// Write a minimal, *valid* RIFF/WAVE file of exactly `ms` milliseconds.
///
/// PCM 16-bit mono at 8 kHz, so the byte rate is 16000 B/s and the duration is
/// exact. A WAV is used instead of a PNG here because it needs no CRC, no
/// zlib stream and no decoder work: `ffprobe` reads the duration straight from
/// the header, which is what makes it a trustworthy *probe* assertion. (The
/// PNG fixture that proves image dimensions lives in
/// `octavius_app::media_ops`'s unit tests.)
fn write_wav(path: &std::path::Path, ms: u32) {
    let sample_rate: u32 = 8_000;
    let channels: u16 = 1;
    let bits: u16 = 16;
    let block_align = channels * bits / 8; // 2
    let byte_rate = sample_rate * block_align as u32; // 16000
    let data_len = byte_rate * ms / 1000;
    let samples = data_len / block_align as u32;

    let mut out: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // format = PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..samples {
        // A quiet square wave, so the payload is real audio and not silence
        // that some tool could short-circuit on.
        let v: i16 = if (i / 40) % 2 == 0 { 6_000 } else { -6_000 };
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn project_panel_imports_a_real_file_into_the_media_library() {
    backend();

    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));

    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("media")));
    let mui: Rc<RefCell<MediaUi>> = Rc::new(RefCell::new(MediaUi::new()));

    apply_media_panel(&window, &ctl.borrow(), &mui.borrow());
    bind_media_panel(&window, &app, &ctl, &mui);

    // ── Cold open: the library is empty and the status line is silent ──
    assert_eq!(window.get_media_assets().iter().count(), 0);
    assert_eq!(window.get_media_status(), slint::SharedString::from(""));

    // ── A real file on disk ──
    let dir = std::env::temp_dir().join(format!("octavius_media_panel_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clip_path = dir.join("boom.wav");
    write_wav(&clip_path, 500);

    // ── Import an empty path first: reported, never silent, nothing written ──
    window.invoke_media_import();
    assert_eq!(
        window.get_media_status(),
        slint::SharedString::from("Enter a media file path to import")
    );
    assert_eq!(window.get_media_assets().iter().count(), 0);
    assert_eq!(ctl.borrow().store.project.media_assets.len(), 0);

    // ── Import through the panel's own path field + Import button ──
    window.invoke_media_import_path_changed(clip_path.to_string_lossy().as_ref().into());
    assert_eq!(
        window.get_media_import_path(),
        slint::SharedString::from(clip_path.to_string_lossy().as_ref())
    );
    window.invoke_media_import();

    // The asset is in the document …
    assert_eq!(ctl.borrow().store.project.media_assets.len(), 1);
    // NOTE: the borrow is scoped deliberately. `let x = &ctl.borrow()...`
    // would have its temporary *extended to the end of the enclosing block*
    // (Rust temporary lifetime extension), holding the RefCell borrow and
    // making the panel's own `borrow_mut()` panic — which is exactly what
    // happened the first time this test ran.
    let (stored_name, stored_kind, stored_duration) = {
        let guard = ctl.borrow();
        let a = &guard.store.project.media_assets[0];
        (a.name.clone(), a.kind.clone(), a.duration)
    };
    assert_eq!(stored_name, "boom.wav");
    assert_eq!(stored_kind, "audio");
    // … and it was created by a *real* probe: the duration is the 500 ms the
    // fixture actually contains, not a placeholder.
    let dur = stored_duration.expect("probe recorded a duration");
    assert!(
        (dur - 500.0).abs() < 25.0,
        "probe duration {dur}ms should be ~500ms"
    );

    // The panel shows it: one row, kind/name/duration projected.
    let rows = window.get_media_assets();
    assert_eq!(rows.iter().count(), 1);
    let row = rows.iter().next().unwrap();
    assert_eq!(row.kind, slint::SharedString::from("audio"));
    assert_eq!(row.name, slint::SharedString::from("boom.wav"));
    assert_eq!(row.duration, slint::SharedString::from("0.5s"));
    assert_eq!(row.dimensions, slint::SharedString::from(""));
    assert!(row.path.ends_with("boom.wav"));
    assert!(window.get_media_status().to_string().starts_with("Imported boom.wav"));

    // ── A second import lists newest-first (TS reducer inserts at index 0) ──
    let img_path = dir.join("still.wav");
    write_wav(&img_path, 1000);
    window.invoke_media_import_path_changed(img_path.to_string_lossy().as_ref().into());
    window.invoke_media_import();
    let rows = window.get_media_assets();
    assert_eq!(rows.iter().count(), 2);
    assert_eq!(
        rows.row_data(0).unwrap().name,
        slint::SharedString::from("still.wav"),
        "most recent import renders first"
    );
    assert_eq!(
        rows.row_data(1).unwrap().name,
        slint::SharedString::from("boom.wav")
    );

    // ── Search filters on name and on kind (upload-store.ts search box) ──
    window.invoke_media_search_changed("still".into());
    assert_eq!(window.get_media_assets().iter().count(), 1);
    assert_eq!(
        window.get_media_assets().iter().next().unwrap().name,
        slint::SharedString::from("still.wav")
    );
    window.invoke_media_search_changed("AUDIO".into()); // case-insensitive kind
    assert_eq!(window.get_media_assets().iter().count(), 2);
    window.invoke_media_search_changed("nothing-matches".into());
    assert_eq!(window.get_media_assets().iter().count(), 0);
    // The document is untouched by a view-only filter.
    assert_eq!(ctl.borrow().store.project.media_assets.len(), 2);
    window.invoke_media_search_changed("".into());
    assert_eq!(window.get_media_assets().iter().count(), 2);

    // ── A failed import is reported and writes nothing (transactional) ──
    let missing = dir.join("does_not_exist.wav");
    window.invoke_media_import_path_changed(missing.to_string_lossy().as_ref().into());
    window.invoke_media_import();
    assert_eq!(window.get_media_assets().iter().count(), 2);
    assert_eq!(ctl.borrow().store.project.media_assets.len(), 2);
    assert!(
        window.get_media_status().to_string().starts_with("Import failed:"),
        "status should report the failure, got {:?}",
        window.get_media_status()
    );

    // ── Undo walks the imports back (each import pushed one history entry) ──
    assert!(ctl.borrow_mut().store.undo());
    apply_media_panel(&window, &ctl.borrow(), &mui.borrow());
    assert_eq!(window.get_media_assets().iter().count(), 1);
    assert!(ctl.borrow_mut().store.undo());
    apply_media_panel(&window, &ctl.borrow(), &mui.borrow());
    assert_eq!(window.get_media_assets().iter().count(), 0);
    assert_eq!(ctl.borrow().store.project.media_assets.len(), 0);

    // ── Redo restores them ──
    assert!(ctl.borrow_mut().store.redo());
    apply_media_panel(&window, &ctl.borrow(), &mui.borrow());
    assert_eq!(window.get_media_assets().iter().count(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}
