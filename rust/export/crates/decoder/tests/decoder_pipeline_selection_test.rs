//! Pipeline-selection proof for the software-decoder fallback.
//!
//! Registry ranks are not sufficient evidence: `decodebin` must actually plug
//! a trusted software decoder when the policy is `force-sw`. This test builds
//! the real decode pipeline from the committed media fixture, lets it preroll,
//! and inspects the elements that were selected. It also asserts that every
//! H.264 decoder factory in the registry is accounted for by the observable
//! `DecoderPolicyResult` (trusted software or demoted), classified
//! independently from sink pad capabilities and decoder metadata.
//!
//! One test in its own binary so the process-global environment change cannot
//! race another test's GStreamer initialization.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gstreamer::prelude::*;
use ner_decoder::decoder_policy::{klass_is_hardware, SOFTWARE_H264_DECODERS};
use ner_decoder::{apply_decoder_safety, HwDecodeDecision};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../verify/parity/media/clip.mp4")
}

/// Independent classification (does not call the policy's private predicate):
/// a video decoder whose sink template accepts H.264 but not raw video.
fn registry_h264_decoders() -> Vec<(String, String)> {
    let registry = gstreamer::Registry::get();
    let h264: gstreamer::Caps = gstreamer::Caps::builder("video/x-h264").build();
    let raw: gstreamer::Caps = gstreamer::Caps::builder("video/x-raw").build();
    registry
        .features(gstreamer::ElementFactory::static_type())
        .into_iter()
        .filter_map(|feature| feature.downcast::<gstreamer::ElementFactory>().ok())
        .filter(|factory| {
            factory
                .klass()
                .split('/')
                .any(|part| part.trim().eq_ignore_ascii_case("Decoder"))
        })
        .filter(|factory| {
            factory.static_pad_templates().iter().any(|template| {
                template.direction() == gstreamer::PadDirection::Sink
                    && template.caps().can_intersect(&h264)
                    && !template.caps().can_intersect(&raw)
            })
        })
        .map(|factory| (factory.name().to_string(), factory.klass().to_string()))
        .collect()
}

#[test]
fn force_sw_selects_a_software_decoder_in_a_real_pipeline() {
    std::env::set_var("OCTAVIUS_HW_DECODE", "force-sw");
    if ner_decoder::gstreamer_init().is_err() {
        eprintln!("GStreamer runtime unavailable; skipping");
        return;
    }
    let path = fixture();
    assert!(path.is_file(), "media fixture missing: {}", path.display());

    // 1. Every registered H.264 decoder factory is classified: it is either a
    //    permitted software decoder or explicitly demoted.
    let enforced = apply_decoder_safety(&HwDecodeDecision::SoftwareFallback {
        reason: "pipeline selection test".into(),
    })
    .expect("force-sw must be enforceable with the bundled runtime");
    let discovered = registry_h264_decoders();
    assert!(!discovered.is_empty(), "the bundled runtime must expose H.264 decoders");
    for (name, klass) in &discovered {
        assert!(
            enforced.demoted_factories.iter().any(|n| n == name)
                || enforced.permitted_software_factories.iter().any(|n| n == name),
            "{name} ({klass}) is neither trusted software nor demoted"
        );
        if SOFTWARE_H264_DECODERS.contains(&name.as_str()) {
            assert!(
                !enforced.demoted_factories.iter().any(|n| n == name),
                "trusted software decoder {name} must not be demoted"
            );
        } else {
            assert!(
                enforced.demoted_factories.iter().any(|n| n == name),
                "non-allowlisted H.264 decoder {name} must be demoted"
            );
        }
    }

    // 2. The ACTUAL constructed pipeline selects a trusted software decoder.
    let pipeline = gstreamer::Pipeline::new();
    let filesrc = gstreamer::ElementFactory::make("filesrc")
        .property("location", path.to_string_lossy().as_ref())
        .build()
        .expect("filesrc");
    let decodebin = gstreamer::ElementFactory::make("decodebin").build().expect("decodebin");
    let video_sink = gstreamer::ElementFactory::make("fakesink")
        .property("sync", false)
        .property("async", false)
        .build()
        .expect("video fakesink");
    let audio_sink = gstreamer::ElementFactory::make("fakesink")
        .property("sync", false)
        .property("async", false)
        .build()
        .expect("audio fakesink");
    pipeline
        .add_many(&[&filesrc, &decodebin, &video_sink, &audio_sink])
        .expect("add elements");
    filesrc.link(&decodebin).expect("filesrc -> decodebin");
    let video_pad = video_sink.static_pad("sink").expect("video sink pad");
    let audio_pad = audio_sink.static_pad("sink").expect("audio sink pad");
    decodebin.connect_pad_added(move |_, pad| {
        let caps = pad.query_caps(None).to_string().to_ascii_lowercase();
        if caps.contains("video/") {
            let _ = pad.link(&video_pad);
        } else if caps.contains("audio/") {
            let _ = pad.link(&audio_pad);
        }
    });

    pipeline.set_state(gstreamer::State::Paused).expect("set PAUSED");
    let deadline = Instant::now() + Duration::from_secs(20);
    while pipeline.current_state() != gstreamer::State::Paused && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let reached = pipeline.current_state();

    let selected: Vec<(String, String)> = pipeline
        .iterate_recurse()
        .into_iter()
        .filter_map(|item| item.ok())
        .filter_map(|element| element.factory())
        .filter(|factory| factory.klass().contains("Decoder"))
        .map(|factory| (factory.name().to_string(), factory.klass().to_string()))
        .collect();
    let _ = pipeline.set_state(gstreamer::State::Null);

    assert_eq!(reached, gstreamer::State::Paused, "pipeline did not preroll");
    assert!(!selected.is_empty(), "no decoder element was plugged");
    for (name, klass) in &selected {
        assert!(
            !klass_is_hardware(klass),
            "hardware decoder {name} ({klass}) was selected under force-sw"
        );
    }
    assert!(
        selected
            .iter()
            .any(|(name, _)| SOFTWARE_H264_DECODERS.contains(&name.as_str())),
        "no trusted software H.264 decoder was selected; plugged: {selected:?}"
    );
    std::env::remove_var("OCTAVIUS_HW_DECODE");
}
