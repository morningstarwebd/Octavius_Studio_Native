//! Backend-selection and cancellation contract of `RenderPipeline`.
//!
//! These are the guarantees the native preview's GPU integration rests on:
//!
//! 1. `render_frame_cancellable` returns `Ok(None)` for a superseded request,
//!    so an older render can never hand pixels back after a newer one took
//!    over (frame ordering across seeks).
//! 2. The backend reported per frame is the backend that RENDERED, not the
//!    one that was initialized — `path=gpu` has to be evidence.
//! 3. `set_size` reseats geometry without touching the (expensive) device, so
//!    the preview can change raster size per frame without re-initializing.
//!
//! Every test here forces `Backend::Cpu` where a GPU is not the subject, so
//! they run identically on machines with and without an adapter.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ner_decoder::{FrameProvider, VideoFrame};
use ner_evaluation::types::{
    BlendMode, ClipType, EvaluatedClip, EvaluatedCompositing, EvaluatedFrame, EvaluatedTransform,
    MediaRef,
};
use ner_renderer::{Backend, FrameFetchFailureReason, RenderPipeline};

fn cpu_pipeline(width: u32, height: u32) -> RenderPipeline {
    RenderPipeline::with_backend_blocking(width, height, Some(Backend::Cpu))
}

#[test]
fn forced_cpu_policy_never_initializes_a_gpu() {
    let pipeline = cpu_pipeline(64, 64);
    assert_eq!(pipeline.backend(), Backend::Cpu);
    assert!(!pipeline.has_gpu(), "preflight CPU must not build a device");
    assert_eq!(pipeline.last_backend(), Backend::Cpu);
}

#[test]
fn unflagged_request_renders_and_reports_the_backend_that_produced_it() {
    let mut pipeline = cpu_pipeline(64, 36);
    let cancel = Arc::new(AtomicBool::new(false));
    let (frame, timings, backend) = pipeline
        .render_frame_cancellable(&EvaluatedFrame::default(), &HashMap::new(), &cancel)
        .expect("render")
        .expect("unflagged request must produce a frame");

    assert_eq!((frame.width, frame.height), (64, 36));
    assert_eq!(frame.rgba.len(), 64 * 36 * 4);
    assert_eq!(backend, Backend::Cpu, "forced-CPU reports CPU");
    assert_eq!(pipeline.last_backend(), backend);
    // Clip coverage feeds the preview's black-frame signal: an empty frame is
    // evaluated=0 / visible=0, never a phantom "rendered" count.
    assert_eq!(timings.evaluated_clips, 0);
    assert_eq!(timings.visible_clips, 0);
    assert_eq!(timings.rendered_clips, 0);
}

#[test]
fn cancelled_request_returns_no_frame() {
    let mut pipeline = cpu_pipeline(64, 36);
    let cancel = Arc::new(AtomicBool::new(true));
    let outcome = pipeline
        .render_frame_cancellable(&EvaluatedFrame::default(), &HashMap::new(), &cancel)
        .expect("cancellation is not an error");
    assert!(
        outcome.is_none(),
        "a request cancelled before it starts must yield no frame"
    );
}

/// The stale-frame contract: a render that completes, then observes its flag
/// set, must drop its pixels. This is the boundary that stops an older render
/// publishing over a newer one after a seek.
#[test]
fn frame_completed_then_superseded_is_dropped() {
    let mut pipeline = cpu_pipeline(32, 32);
    let cancel = Arc::new(AtomicBool::new(false));

    let first = pipeline
        .render_frame_cancellable(&EvaluatedFrame::default(), &HashMap::new(), &cancel)
        .expect("render")
        .expect("first, unflagged render must produce a frame");
    assert_eq!((first.0.width, first.0.height), (32, 32));

    // Supersede: the generation that owned this flag has been replaced.
    cancel.store(true, Ordering::Release);
    let stale = pipeline
        .render_frame_cancellable(&EvaluatedFrame::default(), &HashMap::new(), &cancel)
        .expect("cancellation is not an error");
    assert!(
        stale.is_none(),
        "a superseded render must drop its pixels instead of returning them"
    );
}

/// Raster size changes (preview quality governor, monitor resize) must reseat
/// geometry in place: same pipeline object, new output size, device untouched.
#[test]
fn set_size_reseats_geometry_without_rebuilding_the_pipeline() {
    let mut pipeline = cpu_pipeline(64, 64);
    let cancel = Arc::new(AtomicBool::new(false));

    let before = pipeline
        .render_frame_cancellable(&EvaluatedFrame::default(), &HashMap::new(), &cancel)
        .expect("render")
        .expect("frame");
    assert_eq!((before.0.width, before.0.height), (64, 64));

    pipeline.set_size(32, 24);
    assert_eq!(pipeline.size(), (32, 24));
    assert_eq!(
        pipeline.backend(),
        Backend::Cpu,
        "reseating must not change backend selection"
    );

    let after = pipeline
        .render_frame_cancellable(&EvaluatedFrame::default(), &HashMap::new(), &cancel)
        .expect("render")
        .expect("frame");
    assert_eq!((after.0.width, after.0.height), (32, 24));
    assert_eq!(after.0.rgba.len(), 32 * 24 * 4);

    // A no-op resize is a no-op.
    pipeline.set_size(32, 24);
    assert_eq!(pipeline.size(), (32, 24));
}

/// Backend selection API: `None`/`Some(Cpu)`/`Some(Gpu)` produce the three
/// documented outcomes without panicking, on a machine with or without an
/// adapter.
#[test]
fn backend_selection_is_explicit_and_observable() {
    let auto = RenderPipeline::with_backend_blocking(16, 16, None);
    // Whatever the machine does, the selection must be reportable and the
    // rendered-frame backend must agree with what `has_gpu` promises.
    match auto.backend() {
        Backend::Gpu => assert!(auto.has_gpu(), "Gpu selection implies a live device"),
        Backend::Cpu => assert!(!auto.has_gpu(), "Cpu selection implies no device"),
    }

    let forced = RenderPipeline::with_backend_blocking(16, 16, Some(Backend::Gpu));
    // `Some(Gpu)` requests GPU; if the machine cannot provide one the pipeline
    // falls back and says so — it must never claim Gpu without a device.
    if forced.backend() == Backend::Gpu {
        assert!(forced.has_gpu());
    } else {
        assert!(!forced.has_gpu());
    }
}

/// A provider that fails every fetch: the corrupt/unreadable-media case the
/// still fail-loudly verdict exists for.
struct FailingProvider;

impl FrameProvider for FailingProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }

    fn get_frame(&self, time_ms: f64) -> anyhow::Result<VideoFrame> {
        Err(anyhow::anyhow!("no frame at {time_ms}"))
    }
}

/// One visible video clip evaluated at `local_ms`, carrying no effects: the
/// smallest frame on which a primary-fetch failure can be observed.
fn failing_frame(clip_id: &str, src: &str, local_ms: f64) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        clips: vec![EvaluatedClip {
            clip_id: clip_id.to_string(),
            clip_type: ClipType::Video,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 4.0,
                height: 4.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: Vec::new(),
            crop: None,
            typography: None,
            media: Some(MediaRef {
                src: src.to_string(),
                provider_key: src.to_string(),
                local_time_ms: local_ms,
                width: 4.0,
                height: 4.0,
                frame_blend: 0.0,
                time_interpolation: Default::default(),
                speed_changed: false,
                source_reversed: false,
                trim_from_ms: 0.0,
                trim_to_ms: 0.0,
            }),
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            shape: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: Vec::new(),
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
            recordly: None,
        }],
        frame_index: 7,
        time_ms: local_ms,
        background_color: Some([0, 0, 0, 255]),
    }
}

/// The CPU fallback's failure record must surface through the pipeline with
/// the owning clip attached: this is the verdict the paused-still path
/// drains to fail loudly instead of publishing degraded pixels as valid.
#[test]
fn pipeline_surfaces_cpu_fetch_failures_with_clip_identity() {
    let mut pipeline = cpu_pipeline(4, 4);
    let cancel = Arc::new(AtomicBool::new(false));
    let src = "test://dead.mp4";
    let frame = failing_frame("clip-fail", src, 1000.0);
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(src.to_string(), Arc::new(FailingProvider));

    let (rendered, _, backend) = pipeline
        .render_frame_cancellable(&frame, &providers, &cancel)
        .expect("a failed fetch must not fail the render itself")
        .expect("unflagged request must produce a frame");
    assert_eq!(backend, Backend::Cpu);
    assert_eq!((rendered.width, rendered.height), (4, 4));

    let failures = pipeline.take_fetch_failures();
    assert_eq!(
        failures.len(),
        1,
        "exactly one primary failure, {failures:?}"
    );
    assert_eq!(failures[0].clip_id, "clip-fail");
    assert_eq!(failures[0].src, src);
    assert_eq!(failures[0].reason, FrameFetchFailureReason::DecodeError);
    assert!(
        pipeline.take_fetch_failures().is_empty(),
        "draining must clear the record"
    );
}

/// The same failure contract on WHATEVER backend the machine selects: with an
/// adapter the GPU executor holds last-good/blank and must still report the
/// fetch; without one the CPU fallback reports it. Either way the still
/// verdict sees one identified failure — never silent degraded pixels.
#[test]
fn fetch_failures_surface_on_any_backend_with_the_same_contract() {
    let mut pipeline = RenderPipeline::with_backend_blocking(4, 4, None);
    let cancel = Arc::new(AtomicBool::new(false));
    let src = "test://dead.mp4";
    let frame = failing_frame("clip-fail", src, 1000.0);
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(src.to_string(), Arc::new(FailingProvider));

    let (_, _, backend) = pipeline
        .render_frame_cancellable(&frame, &providers, &cancel)
        .expect("render")
        .expect("frame");
    let failures = pipeline.take_fetch_failures();
    assert!(
        !failures.is_empty(),
        "a failed fetch must be reported on {backend:?}, never swallowed"
    );
    assert!(
        failures
            .iter()
            .all(|failure| failure.clip_id == "clip-fail" && failure.src == src),
        "every record carries timeline identity, {failures:?}"
    );
    assert!(
        failures
            .iter()
            .all(|failure| failure.reason == FrameFetchFailureReason::DecodeError),
        "a present-but-failing provider is a decode error, {failures:?}"
    );

    // Same pipeline, now with no provider at all: missing media is
    // `NoProvider` under the identical identity contract.
    let rendered = pipeline
        .render_frame_cancellable(&frame, &HashMap::new(), &cancel)
        .expect("render")
        .expect("frame");
    assert_eq!((rendered.0.width, rendered.0.height), (4, 4));
    let missing = pipeline.take_fetch_failures();
    assert_eq!(missing.len(), 1, "exactly one failure, {missing:?}");
    assert_eq!(missing[0].clip_id, "clip-fail");
    assert_eq!(missing[0].reason, FrameFetchFailureReason::NoProvider);
}
