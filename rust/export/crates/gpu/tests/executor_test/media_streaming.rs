use super::helpers::*;
use ner_gpu::RenderGraphExecutor;
use ner_render_graph::types::*;
use std::collections::HashMap;

// -- Live non-blocking Media contract ----------------------------------

// A provider stalled for a full half-second: its blocking fetch sleeps
// 500 ms, its peek misses immediately. The GPU Media node in live mode
// must use the same non-blocking contract as the CPU renderer: peek or
// hold, never wait on the decoder.
struct StalledProvider {
    blocking_calls: std::sync::Mutex<usize>,
}

impl ner_decoder::FrameProvider for StalledProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        *self.blocking_calls.lock().unwrap() += 1;
        std::thread::sleep(std::time::Duration::from_millis(500));
        Ok(ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data: vec![255u8; 4 * 4 * 4],
            pts_ms: time_ms,
            synthetic: false,
        })
    }
    fn try_get_frame(&self, _time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        None
    }
}

fn stalled_media_graph(w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "media".into(),
                src: "stalled.mp4".into(),
                provider_key: "stalled.mp4".into(),
                local_time_ms: 1000.0,
                width: w as f32,
                height: h as f32,

                temporal_blend: None,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("media"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_live_media_node_never_waits_on_a_stalled_decoder() {
    // Task-2 acceptance for the GPU leg: with `live_nonblocking` set, a
    // 500 ms decoder stall must cost the Media node nothing — it holds
    // (blank texture, no last good yet) and records the underrun instead
    // of parking the render thread on FFmpeg.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    executor.set_live_tick(7);
    let provider = std::sync::Arc::new(StalledProvider {
        blocking_calls: std::sync::Mutex::new(0),
    });
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert(
        "stalled.mp4".to_string(),
        provider.clone() as std::sync::Arc<dyn ner_decoder::FrameProvider>,
    );
    let graph = stalled_media_graph(4, 4);
    let started = std::time::Instant::now();
    let pixels = executor.execute(&graph, &providers, 3, 0).unwrap();
    let elapsed = started.elapsed();
    // The DETERMINISTIC assertion of the contract comes first: the live path
    // must never issue the BLOCKING fetch. The provider's blocking
    // `get_frame` sleeps 500 ms and counts its calls, so this is the
    // property itself — "the live media node does not wait on the decoder".
    assert_eq!(
        *provider.blocking_calls.lock().unwrap(),
        0,
        "live mode must never issue the blocking fetch",
    );
    // The wall-clock bound is a HANG guard, not the contract.
    //
    // It used to be 500 ms — the length of the stall the live path must not
    // absorb — and it FAILED intermittently under `cargo test --workspace -j 2`,
    // because two test binaries share the GPU adapter: the second binary's
    // work is in the queue when this one reads back, and the readback waits
    // for it. That is contention, not a blocked decoder, and it is not
    // reproducible at `-j 1` (the authoritative gate: the whole export
    // workspace is green serially).
    //
    // A generous bound keeps the guard ("this must not hang") without making
    // it a measurement of the machine's load. The strict assertion is the
    // one above.
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "live GPU Media node must not hang waiting on the decoder: took {elapsed:?}",
    );
    assert_eq!(
        executor.take_live_underruns(),
        1,
        "the miss must be recorded as an underrun",
    );
    assert_eq!(
        pixels.len(),
        4 * 4 * 4,
        "a held (blank) frame still has full output dimensions",
    );
}

/// Two Media nodes that share one `src` — the transition shape (outgoing tail +
/// incoming head on the same file). Both feed a transition node so both are
/// evaluated, and both request DISTINCT source times.
fn shared_source_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "out-media".into(),
                src: "shared.mp4".into(),
                provider_key: "shared.mp4".into(),
                local_time_ms: 8867.0,
                width: w as f32,
                height: h as f32,

                temporal_blend: None,
            },
            RenderNode::Media {
                node_id: "in-media".into(),
                src: "shared.mp4".into(),
                provider_key: "shared.mp4".into(),
                local_time_ms: 0.0,
                width: w as f32,
                height: h as f32,

                temporal_blend: None,
            },
            RenderNode::Transition {
                node_id: "add-dissolve".into(),
                input_a: Port::new("out-media"),
                input_b: Port::new("in-media"),
                progress,
                kind: "ocx-additive-dissolve".into(),
                params: HashMap::new(),
            
                dest_rect_a: None,
                dest_rect_b: None,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("add-dissolve"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

/// Regression for the shared-`src` misattribution: when two transition nodes
/// share one provider key, a failure must be attributed to the Media node that
/// actually missed — not collapsed to a single `src`. `node_id` is the decisive
/// key; both records must survive with their own requested time.
#[tokio::test]
async fn test_shared_source_transition_attributes_each_miss_to_its_own_node() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let provider = std::sync::Arc::new(StalledProvider {
        blocking_calls: std::sync::Mutex::new(0),
    });
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert(
        "shared.mp4".to_string(),
        provider.clone() as std::sync::Arc<dyn ner_decoder::FrameProvider>,
    );
    let graph = shared_source_transition_graph(0.5, 4, 4);
    let _ = executor.execute(&graph, &providers, 5, 0).unwrap();
    // A live miss is an UNDERRUN, not a decode failure (see
    // `test_shared_single_cursor_starves_the_outgoing_input`): no fetch
    // failure is recorded for either node. What must still hold is that the
    // two misses are counted SEPARATELY — one per transition node — so the
    // underrun telemetry cannot collapse them into one.
    let failures = executor.take_fetch_failures();
    assert!(
        failures.is_empty(),
        "a live miss is an UNDERRUN, not a decode failure — no fetch failure may be \
         recorded, got {failures:?}",
    );
    assert_eq!(
        executor.live_underruns, 2,
        "both same-src transition nodes must miss separately, got {} underrun(s)",
        executor.live_underruns,
    );
}

// -- Phase 3C: deterministic compositor-input proof --------------------

/// A provider that always serves one solid colour at the requested time,
/// recording every request. Distinct instances stand in for two VISIBLY
/// DISTINCT camera sources, so "did both media nodes reach the compositor?"
/// is answered by pixels, not by evaluator metadata.
struct ColorProvider {
    color: [u8; 4],
    served: std::sync::Mutex<Vec<f64>>,
}

impl ColorProvider {
    fn new(color: [u8; 4]) -> Self {
        Self {
            color,
            served: std::sync::Mutex::new(Vec::new()),
        }
    }
    fn frame(&self, time_ms: f64) -> ner_decoder::VideoFrame {
        let mut data = vec![0u8; 4 * 4 * 4];
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&self.color);
        }
        ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data,
            pts_ms: time_ms,
            synthetic: false,
        }
    }
}

impl ner_decoder::FrameProvider for ColorProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        self.served.lock().unwrap().push(time_ms);
        Ok(self.frame(time_ms))
    }
    fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        self.served.lock().unwrap().push(time_ms);
        Some(self.frame(time_ms))
    }
}

/// A provider with ONE decoder position — the deterministic stand-in for the
/// shared `StreamingVideoProvider` cursor. The live peek (`try_get_frame`)
/// serves only requests within `tol_ms` of the single parked position and
/// MISSES otherwise, exactly like the real non-consuming peek; the blocking
/// path repositions, so only the live contract is modelled.
struct SingleCursorProvider {
    position_ms: std::sync::Mutex<f64>,
    color: [u8; 4],
    tol_ms: f64,
}

impl SingleCursorProvider {
    fn new(position_ms: f64, color: [u8; 4]) -> Self {
        Self {
            position_ms: std::sync::Mutex::new(position_ms),
            color,
            tol_ms: 16.0,
        }
    }
    fn frame(&self, time_ms: f64) -> ner_decoder::VideoFrame {
        let mut data = vec![0u8; 4 * 4 * 4];
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&self.color);
        }
        ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data,
            pts_ms: time_ms,
            synthetic: false,
        }
    }
}

impl ner_decoder::FrameProvider for SingleCursorProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        *self.position_ms.lock().unwrap() = time_ms;
        Ok(self.frame(time_ms))
    }
    fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        let pos = *self.position_ms.lock().unwrap();
        if (time_ms - pos).abs() <= self.tol_ms {
            Some(self.frame(time_ms))
        } else {
            None
        }
    }
}

/// Two Media nodes (outgoing tail, incoming head) feeding an additive dissolve.
/// `src_a`/`src_b` let a caller choose distinct sources (two cursors) or the
/// SAME source (one shared cursor — the defect shape).
fn media_dissolve_graph(src_a: &str, src_b: &str, progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "out-media".into(),
                src: src_a.into(),
                provider_key: src_a.into(),
                local_time_ms: 8867.0,
                width: w as f32,
                height: h as f32,

                temporal_blend: None,
            },
            RenderNode::Media {
                node_id: "in-media".into(),
                src: src_b.into(),
                provider_key: src_b.into(),
                local_time_ms: 0.0,
                width: w as f32,
                height: h as f32,

                temporal_blend: None,
            },
            RenderNode::Transition {
                node_id: "add-dissolve".into(),
                input_a: Port::new("out-media"),
                input_b: Port::new("in-media"),
                progress,
                kind: "ocx-additive-dissolve".into(),
                params: HashMap::new(),
            
                dest_rect_a: None,
                dest_rect_b: None,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("add-dissolve"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

fn sample_rgba(pixels: &[u8]) -> [u8; 4] {
    [pixels[0], pixels[1], pixels[2], pixels[3]]
}

/// Compositor correctness with two DISTINCT media inputs: at 0/25/50/75/100%
/// the additive dissolve must put red (A) at full and ramp blue (B) with
/// progress. Proves the compositor consumes BOTH media textures AND applies the
/// intended blend — not merely that the graph executed.
#[tokio::test]
async fn test_additive_dissolve_media_inputs_blend_matches_formula_at_all_progresses() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let red = std::sync::Arc::new(ColorProvider::new([255, 0, 0, 255]));
    let blue = std::sync::Arc::new(ColorProvider::new([0, 0, 255, 255]));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("red.mp4".to_string(), red.clone() as _);
    providers.insert("blue.mp4".to_string(), blue.clone() as _);

    let mut blues = Vec::new();
    for p in [0.0_f64, 0.25, 0.5, 0.75, 1.0] {
        let graph = media_dissolve_graph("red.mp4", "blue.mp4", p, 4, 4);
        let pixels = executor.execute(&graph, &providers, 5, 0).unwrap();
        let px = sample_rgba(&pixels);
        assert_eq!(px[0], 255, "progress={p}: red (A) must stay full");
        assert_eq!(px[1], 0, "progress={p}: no green in either input");
        blues.push(px[2]);
    }
    // Both media nodes were actually fetched, at their own requested times.
    assert!(red.served.lock().unwrap().contains(&8867.0));
    assert!(blue.served.lock().unwrap().contains(&0.0));
    // Blue ramps with progress and is present at both extremes correctly.
    assert!(
        blues[0] <= 8,
        "progress=0: no blue contribution, got {}",
        blues[0]
    );
    assert!(
        blues[4] >= 200,
        "progress=1: blue fully in, got {}",
        blues[4]
    );
    for w in blues.windows(2) {
        assert!(
            w[0] <= w[1],
            "blue must be monotonic in progress, got {blues:?}",
        );
    }
    assert!(
        blues[4] > blues[0],
        "the output must CHANGE across the transition, got {blues:?}",
    );
}

/// The shared-cursor defect, proven at the compositor boundary. ONE provider is
/// parked at the incoming head; the outgoing tail then cannot be served by the
/// live peek, so the compositor receives only ONE valid input. The red channel
/// (outgoing) is absent from the output — the transition is not composited from
/// the intended pair, no matter what the evaluator reported.
///
/// THE MISS IS AN UNDERRUN, NOT A DECODE FAILURE.
///
/// The retired contract counted a live miss as a `DecodeFailed` fetch failure.
/// That was wrong: there is no evidence the source is broken — the decoder
/// simply has not produced that frame yet. A live miss is now counted as an
/// UNDERRUN (`live_underruns`), the held frame is replayed when there is one,
/// and NO hard decode failure is recorded. The worker's underrun gate holds
/// the last complete frame while the playback clock keeps moving.
///
/// So this test asserts the NEW contract: no fetch failure is recorded, the
/// underrun counter moves, and the starved side's channel is still absent
/// from the output.
#[tokio::test]
async fn test_shared_single_cursor_starves_the_outgoing_input() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let cursor = std::sync::Arc::new(SingleCursorProvider::new(0.0, [0, 0, 255, 255]));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("shared.mp4".to_string(), cursor.clone() as _);

    let graph = media_dissolve_graph("shared.mp4", "shared.mp4", 0.5, 4, 4);
    let pixels = executor.execute(&graph, &providers, 5, 0).unwrap();
    let px = sample_rgba(&pixels);

    let failures = executor.take_fetch_failures();
    assert!(
        failures.is_empty(),
        "a live miss is an UNDERRUN, not a decode failure — no fetch failure may be \
         recorded, got {failures:?}",
    );
    assert_eq!(
        executor.live_underruns, 1,
        "exactly the un-parked side must be counted as an underrun",
    );
    assert_eq!(
        px[0], 0,
        "outgoing red never reached the compositor — one input was starved",
    );
    assert!(
        px[2] > 0,
        "the parked incoming side still composites, got {px:?}",
    );
}

/// Mirror: park the single cursor at the OUTGOING tail instead. Now the
/// incoming head is the starved side; the underrun is counted and blue is
/// absent from the output.
#[tokio::test]
async fn test_shared_single_cursor_starves_the_incoming_input() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let cursor = std::sync::Arc::new(SingleCursorProvider::new(8867.0, [255, 0, 0, 255]));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("shared.mp4".to_string(), cursor.clone() as _);

    let graph = media_dissolve_graph("shared.mp4", "shared.mp4", 0.5, 4, 4);
    let pixels = executor.execute(&graph, &providers, 5, 0).unwrap();
    let px = sample_rgba(&pixels);

    let failures = executor.take_fetch_failures();
    assert!(
        failures.is_empty(),
        "a live miss is an UNDERRUN, not a decode failure — no fetch failure may be \
         recorded, got {failures:?}",
    );
    assert_eq!(executor.live_underruns, 1, "exactly one side is starved");
    assert!(
        px[2] == 0,
        "incoming blue never reached the compositor, got {px:?}",
    );
    assert_eq!(px[0], 255, "the parked outgoing side still composites");
}

/// The held "last good" media textures must be droppable on a session or
/// device change.
///
/// The hold replays the previous frame when a live fetch misses. That is only
/// correct WITHIN one session and one device: after a project change the
/// held frame is FOREIGN (replaying it would publish the previous project's
/// picture in the new one — the silent wrong picture the contract forbids),
/// and after a device change it is a texture of a dead device.
///
/// The export runtime creates a fresh pipeline (and therefore a fresh
/// executor) per job, so the hold never survives a session boundary there by
/// construction. This test makes the invalidation EXPLICIT rather than
/// incidental.
#[tokio::test]
async fn held_media_is_invalidated_on_a_session_or_device_change() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    assert_eq!(
        executor.held_media_count(),
        0,
        "a fresh executor must hold nothing"
    );
    assert_eq!(executor.held_media_bytes(), 0);

    // Drive a real media node so the executor HOLDS a texture.
    executor.live_nonblocking = true;
    let provider = std::sync::Arc::new(ColorProvider {
        color: [255, 0, 0, 255],
        served: std::sync::Mutex::new(Vec::new()),
    });
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("held.mp4".to_string(), provider.clone() as _);
    let graph = media_dissolve_graph("held.mp4", "other.mp4", 0.5, 4, 4);
    let _ = executor.execute(&graph, &providers, 5, 0).unwrap();

    assert!(
        executor.held_media_count() > 0,
        "the executor must hold the decoded media texture, held {}",
        executor.held_media_count()
    );
    assert!(
        executor.held_media_bytes() > 0,
        "the held bytes must be accounted for"
    );

    // The invalidation drops EVERYTHING: the textures AND the byte total.
    executor.invalidate_held_media();
    assert_eq!(
        executor.held_media_count(),
        0,
        "a session/device change must drop every held texture"
    );
    assert_eq!(
        executor.held_media_bytes(),
        0,
        "the held byte total must return to zero"
    );
}

// -- F6: bounded cold-start first-frame wait ------------------------------

/// A stream provider whose first frame only becomes peekable after a delay.
/// It reports the real decoder's cold-start signature (`frames_pushed == 0`)
/// until that frame exists. Like every live provider it serves peeks only via
/// the NON-BLOCKING `try_get_frame`; the blocking `get_frame` is counted so a
/// regression that waits on decode is caught deterministically.
struct ColdStartProvider {
    created: std::time::Instant,
    ready_after: std::time::Duration,
    /// Frames another clip of the SAME provider already pushed. Provider
    /// diagnostics sum every window, so this is >0 while THIS clip is cold.
    pushed_at_start: u64,
    peeks: std::sync::Mutex<u64>,
    blocking_calls: std::sync::Mutex<u64>,
}

impl ColdStartProvider {
    fn new(ready_after: std::time::Duration) -> Self {
        Self::with_pushed(ready_after, 0)
    }
    fn with_pushed(ready_after: std::time::Duration, pushed_at_start: u64) -> Self {
        Self {
            created: std::time::Instant::now(),
            ready_after,
            pushed_at_start,
            peeks: std::sync::Mutex::new(0),
            blocking_calls: std::sync::Mutex::new(0),
        }
    }
    fn ready(&self) -> bool {
        self.created.elapsed() >= self.ready_after
    }
    fn frame(&self, time_ms: f64) -> ner_decoder::VideoFrame {
        let mut data = vec![0u8; 4 * 4 * 4];
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&[255, 0, 0, 255]);
        }
        ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data,
            pts_ms: time_ms,
            synthetic: false,
        }
    }
}

impl ner_decoder::FrameProvider for ColdStartProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        *self.blocking_calls.lock().unwrap() += 1;
        Ok(self.frame(time_ms))
    }
    fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        *self.peeks.lock().unwrap() += 1;
        if self.ready() {
            Some(self.frame(time_ms))
        } else {
            None
        }
    }
    fn stream_diagnostics(&self) -> Option<ner_decoder::StreamDiagnostics> {
        let ready = self.ready();
        Some(ner_decoder::StreamDiagnostics {
            frames_pushed: self.pushed_at_start + u64::from(ready),
            buffer_high_watermark: usize::from(ready) + self.pushed_at_start as usize,
            last_miss_reason: if ready {
                String::new()
            } else {
                "buffer-empty".to_string()
            },
            ..Default::default()
        })
    }
}

fn cold_media_graph(w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "media".into(),
                src: "cold.mp4".into(),
                provider_key: "cold.mp4".into(),
                local_time_ms: 1000.0,
                width: w as f32,
                height: h as f32,

                temporal_blend: None,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("media"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

/// F6 acceptance: a cold miss must NOT block the render worker. The first
/// execute returns at once with the transparent placeholder; once the decoder
/// has produced the frame, the NEXT tick publishes it through the normal
/// (validated) media path. The blocking fetch is never used.
#[tokio::test]
async fn cold_start_does_not_block_and_publishes_on_a_later_tick() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    executor.set_cold_first_frame_wait(std::time::Duration::from_millis(400));
    let provider = std::sync::Arc::new(ColdStartProvider::new(
        std::time::Duration::from_millis(60),
    ));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("cold.mp4".to_string(), provider.clone() as _);
    let graph = cold_media_graph(4, 4);

    let t0 = std::time::Instant::now();
    let first = executor.execute(&graph, &providers, 3, 0).unwrap();
    let first_elapsed = t0.elapsed();
    assert!(
        first_elapsed < std::time::Duration::from_millis(100),
        "the cold miss must return immediately, not occupy the worker: {first_elapsed:?}",
    );
    assert_eq!(
        sample_rgba(&first)[0],
        0,
        "the cold tick is still a transparent placeholder",
    );
    assert_eq!(
        executor.take_live_underruns(),
        1,
        "the cold miss is a live underrun",
    );
    assert_eq!(
        executor.cold_warm_window_count(),
        1,
        "the per-clip warm window opened",
    );

    // The decoder produces its first frame off-loop; the next tick serves it.
    std::thread::sleep(std::time::Duration::from_millis(90));
    let t1 = std::time::Instant::now();
    let second = executor.execute(&graph, &providers, 4, 0).unwrap();
    let second_elapsed = t1.elapsed();
    assert!(
        second_elapsed < std::time::Duration::from_millis(100),
        "the later tick must not block either: {second_elapsed:?}",
    );
    assert_eq!(
        sample_rgba(&second)[0],
        255,
        "the first frame must be published on a later tick",
    );
    assert_eq!(
        executor.take_live_underruns(),
        0,
        "a served frame is not an underrun",
    );
    assert_eq!(
        *provider.blocking_calls.lock().unwrap(),
        0,
        "the live path never uses the blocking fetch",
    );
}

/// F6 acceptance: a decoder that never produces a frame must leave the worker
/// free on EVERY tick. The classification window is one per clip; after it
/// expires the miss is a normal underrun, still non-blocking.
#[tokio::test]
async fn cold_start_window_expires_without_blocking_the_worker() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    executor.set_cold_first_frame_wait(std::time::Duration::from_millis(150));
    // Effectively never ready: an hour.
    let provider = std::sync::Arc::new(ColdStartProvider::new(
        std::time::Duration::from_secs(3600),
    ));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("cold.mp4".to_string(), provider.clone() as _);
    let graph = cold_media_graph(4, 4);

    let t0 = std::time::Instant::now();
    let first = executor.execute(&graph, &providers, 3, 0).unwrap();
    let first_elapsed = t0.elapsed();
    assert!(
        first_elapsed < std::time::Duration::from_millis(100),
        "the cold miss must not occupy the worker for the budget: {first_elapsed:?}",
    );
    assert_eq!(
        sample_rgba(&first)[0],
        0,
        "a cold miss degrades to the transparent placeholder",
    );
    assert_eq!(
        executor.take_live_underruns(),
        1,
        "the cold miss is a live underrun, not a decode failure",
    );
    assert_eq!(executor.cold_warm_window_count(), 1, "one window opened");

    // Past the budget: still immediate, still an underrun, still one window.
    std::thread::sleep(std::time::Duration::from_millis(220));
    let t1 = std::time::Instant::now();
    let _ = executor.execute(&graph, &providers, 4, 0).unwrap();
    let second_elapsed = t1.elapsed();
    assert!(
        second_elapsed < std::time::Duration::from_millis(100),
        "an expired warm window must not hang the tick: {second_elapsed:?}",
    );
    assert_eq!(
        executor.take_live_underruns(),
        1,
        "the expired window resumes normal underrun handling",
    );
    assert_eq!(
        executor.cold_warm_window_count(),
        1,
        "the warm window is once per clip, not per tick",
    );
}

/// Limitation 1: `StreamDiagnostics::frames_pushed` is a SUM over every live
/// window of a provider, not a per-clip signal. A clip whose provider has
/// already served ANOTHER clip is still cold on its own cursor. The warm
/// decision must therefore use per-clip executor state, not that sum.
/// The first assertion FAILS on the provider-global gate (no window opens).
#[tokio::test]
async fn cold_clip_on_an_already_warm_shared_provider_is_still_classified_cold() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    executor.set_cold_first_frame_wait(std::time::Duration::from_millis(400));
    // The shared provider has already pushed 30 frames for another clip, but
    // THIS clip's first frame is still 60 ms away.
    let provider = std::sync::Arc::new(ColdStartProvider::with_pushed(
        std::time::Duration::from_millis(60),
        30,
    ));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("cold.mp4".to_string(), provider.clone() as _);
    let graph = cold_media_graph(4, 4);

    let first = executor.execute(&graph, &providers, 3, 0).unwrap();
    assert_eq!(
        executor.cold_warm_window_count(),
        1,
        "a cold clip on an already-warm shared provider must still be classified cold",
    );
    assert_eq!(
        sample_rgba(&first)[0],
        0,
        "the cold tick is a transparent placeholder",
    );

    std::thread::sleep(std::time::Duration::from_millis(90));
    let second = executor.execute(&graph, &providers, 4, 0).unwrap();
    assert_eq!(
        sample_rgba(&second)[0],
        255,
        "the cold clip's first frame must be published on a later tick",
    );
    assert_eq!(
        *provider.blocking_calls.lock().unwrap(),
        0,
        "the live path never uses the blocking fetch",
    );
}
