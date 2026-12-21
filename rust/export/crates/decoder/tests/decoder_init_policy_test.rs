//! The `OCTAVIUS_HW_DECODE=force-sw` override must take effect at GStreamer
//! init, not only in the Tauri app: every process that builds pipelines
//! (tests, workers, tools) shares the same driver crash risk.
//!
//! One test in its own binary so the process-global environment change cannot
//! race another test's GStreamer initialization.

use gstreamer::prelude::*;

#[test]
fn force_sw_environment_is_honored_at_gstreamer_init() {
    std::env::set_var("OCTAVIUS_HW_DECODE", "force-sw");
    if ner_decoder::gstreamer_init().is_err() {
        eprintln!("GStreamer runtime unavailable; skipping");
        return;
    }
    // Every hardware H.264 factory the bundled runtime exposes must be
    // demoted by the time init returns.
    for name in [
        "d3d12h264device1dec",
        "d3d11h264device1dec",
        "d3d12h264dec",
        "d3d11h264dec",
        "nvh264dec",
        "qsvh264dec",
    ] {
        if let Some(factory) = gstreamer::ElementFactory::find(name) {
            assert_eq!(
                factory.rank(),
                gstreamer::Rank::NONE,
                "{name} must be demoted by gstreamer_init under force-sw"
            );
        }
    }
    if let Some(software) = gstreamer::ElementFactory::find("avdec_h264") {
        assert_ne!(software.rank(), gstreamer::Rank::NONE);
    }
    std::env::remove_var("OCTAVIUS_HW_DECODE");
}
