//! Runtime proof of the XP-2/B6 software-decoder fallback.
//!
//! The pure plan is unit-tested in `decoder_policy.rs`; this test applies the
//! policy to the real registry and checks the ranks the bundled runtime
//! actually exposes. It skips when the GStreamer runtime is unavailable.

use gstreamer::prelude::*;
use ner_decoder::{apply_decoder_safety, HwDecodeDecision};

/// Hardware H.264 decoder factories observed in the bundled runtime on
/// 2026-12-20 (device-specific DXVA variants, NVDEC, QSV). Any that is present
/// must be demoted by the fallback.
const KNOWN_HARDWARE: &[&str] = &[
    "d3d12h264device1dec",
    "d3d11h264device1dec",
    "d3d12h264dec",
    "d3d11h264dec",
    "nvh264dec",
    "qsvh264dec",
    "mfh264dec",
    "dxvah264dec",
];

#[test]
fn software_fallback_demotes_every_hardware_h264_factory() {
    if gstreamer::init().is_err() {
        eprintln!("GStreamer runtime unavailable; skipping");
        return;
    }
    if gstreamer::ElementFactory::find("avdec_h264").is_none() {
        eprintln!("no software H.264 decoder registered; skipping");
        return;
    }

    apply_decoder_safety(&HwDecodeDecision::SoftwareFallback {
        reason: "integration test".into(),
    })
    .expect("software fallback must be enforceable when avdec_h264 exists");

    for name in KNOWN_HARDWARE {
        if let Some(factory) = gstreamer::ElementFactory::find(name) {
            assert_eq!(
                factory.rank(),
                gstreamer::Rank::NONE,
                "{name} must be demoted under software fallback (klass {})",
                factory.klass()
            );
        }
    }
    // The software decoder must remain selectable, or decodebin has nothing.
    let software = gstreamer::ElementFactory::find("avdec_h264").unwrap();
    assert_ne!(software.rank(), gstreamer::Rank::NONE);
}
