use crate::*;
use std::sync::atomic::Ordering;
use super::types::*;
use super::perf::*;
use super::governor::*;

/// Delivery worker ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â owns presentation selection.
///
/// Takes the newest ready frame from the preview ring and hands it to the
/// configured sink: WebView2 shared buffers on Windows, PNG/base64 only as
/// the compatibility fallback. Decoupling this from the renderer is what
/// stops a busy React main thread from backpressuring the render worker.
pub(crate) fn spawn_delivery_worker(app: tauri::AppHandle) {
    preview_diag::diag().event(
        "worker",
        "delivery-spawned",
        preview_diag::Correlation::default(),
        0,
        Some("preview-delivery-worker".into()),
    );
    std::thread::Builder::new()
        .name("preview-delivery-worker".into())
        .spawn(move || {
            // Same diagnostic-only guard as the render worker: records an
            // unwinding panic, then re-raises it.
            preview_diag::run_guarded(move || {
                delivery_worker_main(app);
                Ok(())
            });
        })
        .expect("delivery worker thread spawn must succeed");
}

pub(crate) fn delivery_worker_main(app: tauri::AppHandle) {
    // The throttle stamp for the PRESENTATION line (one per second).
    let last_present_line_ms = std::sync::Mutex::new(0u64);
    loop {
        let state = app.state::<AppState>();
        let _take_t0 = std::time::Instant::now();
        // Block until the render worker publishes. Zero wakeups while idle:
        // `PreviewRing::publish` wakes exactly one parked taker, and the
        // newest-wins ring means a burst of publications still delivers one
        // frame.
        let (frame, descriptor, coalesced) = state.preview_delivery.take_latest_blocking();
        state.perf.increment_by("render-loop.coalesced", coalesced);
        trace_counter(state.inner(), "render-loop.consumed");
        // Boundary 6/7 discriminator: a DELIVERY worker that stopped taking is a
        // different failure from a producer that stopped publishing. The wait
        // duration makes a wedged consumer visible (unbounded `last_wait_us`
        // alongside a flat `delivery_takes`).
        let _deliv_corr = preview_diag::Correlation {
            frame_index: descriptor.frame_index(),
            transport_sequence: descriptor.sequence(),
            generation: descriptor.generation(),
            revision: descriptor.revision(),
            time_us: descriptor.timestamp_us(),
            at_ms: preview_diag::now_ms(),
        };
        preview_diag::diag()
            .delivery_take(_take_t0.elapsed().as_micros() as u64, _deliv_corr, coalesced);
        let delivered_frame_index = frame.key.frame_index;
        let delivered_time_ms = frame.time_ms;
        tracing::debug!(
            target: "native_preview",
            frame = delivered_frame_index,
            slot = descriptor.slot(),
            ring_sequence = descriptor.ring_sequence(),
            coalesced = coalesced,
            "[NATIVE-PREVIEW][CONSUMER] ring slot taken",
        );
        tracing::debug!(
            target: "native_preview",
            delivered_frame = delivered_frame_index,
            delivered_time_ms = delivered_time_ms,
            control_sequence = descriptor.sequence(),
            ring_sequence = descriptor.ring_sequence(),
            descriptor_timestamp_us = descriptor.timestamp_us(),
            descriptor_width = descriptor.width(),
            descriptor_height = descriptor.height(),
            descriptor_stride = descriptor.stride(),
            descriptor_generation = descriptor.generation(),
            descriptor_revision = descriptor.revision(),
            descriptor_pixel_source = ?descriptor.pixel_source(),
            descriptor_slot = descriptor.slot(),
            has_encoded_png = frame.encoded_png.is_some(),
            "delivery.take",
        );

        // Phase 1: tap a copy for analysis consumers BEFORE the sink
        // consumes the frame. The tap is non-destructive (one memcpy) and
        // carries the same identity the monitor presents, so scopes/AI/vision
        // provably analyse the delivered frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a re-render.
        state.preview_tap.tap(&frame, &descriptor);
        // The sink consumes the frame; the slot is released only after it
        // accepts or copies the pixels, so the renderer can never overwrite
        // a frame presentation is still reading.
        //
        // Phase 0: `delivery.sink` is the transport half of the frame budget.
        // `render.frame.total` says how long the CPU spent producing pixels;
        // without this number the gap between "Rust rendered in X ms" and "the
        // WebView received it" is invisible, and a slow shared-buffer post is
        // indistinguishable from a slow renderer.
        let _sink_t0 = std::time::Instant::now();
        let outcome = state
            .preview_sink
            .lock()
            .present(&app, &state, frame, descriptor);
        trace_perf(state.inner(), "delivery.sink", _sink_t0);
        // Sink half of the latency lead. Single writer (this thread), so a
        // plain read-modify-write EMA is race-free.
        //
        // MEASURED ON PAINTED FRAMES ONLY. A frame that never reached the
        // screen - dropped because the UI thread was congested, or held by
        // the PNG fallback's rate limit - paints no pixel, so its duration is
        // NOT a pipeline delay that pixels experienced.
        //
        // This matters more than it looks. The lead is computed from this
        // EMA (`lead_us = render_ema_us + sink_us + PRESENT_SLACK_US`), and a
        // lead that overshoots asks the renderer for a frame the decoder has
        // not produced yet - which is a GUARANTEED underrun, which collapses
        // the lead, which holds the last frame, which is the stutter this
        // whole chain is meant to avoid. Feeding congestion timeouts into the
        // EMA therefore closed the loop: congestion inflated the lead, the
        // inflated lead caused the underrun, and the underrun froze the
        // picture. Only painted frames may move the lead.
        let painted = matches!(&outcome, Ok(outcome) if outcome.painted());
        if painted {
            let sink_us = _sink_t0.elapsed().as_micros() as u64;
            let prev = state.preview_sink_us_ema.load(Ordering::Relaxed);
            let next = if prev == 0 {
                sink_us
            } else {
                (prev.saturating_mul(7).saturating_add(sink_us)) / 8
            };
            state.preview_sink_us_ema.store(next, Ordering::Relaxed);
        }
        // Release even on sink failure: a dropped frame is recoverable and
        // must never wedge its slot in CONSUMED.
        state.preview_delivery.release(descriptor.slot());
        // A native post is NOT proof of JavaScript receipt. Record both sides
        // separately: `diag.sink_shared_ok` here, `sharedReceived` in the page.
        match &outcome {
            Ok(preview_sink::PreviewSinkOutcome::SharedBuffer(_)) => {}
            Ok(preview_sink::PreviewSinkOutcome::Png(_)) => {
                preview_diag::diag().sink_outcome("png-ok", _deliv_corr, 0, None);
            }
            Ok(preview_sink::PreviewSinkOutcome::Throttled) => {
                preview_diag::diag().sink_outcome("png-throttled", _deliv_corr, 0, None);
            }
            Ok(preview_sink::PreviewSinkOutcome::DroppedCongested) => {
                // The UI thread was busy: the frame was dropped and the
                // shared path was preserved. This is NOT a bridge failure and
                // must never be counted as one.
                preview_diag::diag()
                    .sink_outcome("shared-congested", _deliv_corr, 0, None);
            }
            Err(failed) => {
                // The frame was NOT presented and nothing carried it: either
                // the shared failure could not fall back (a torn frame), or
                // the PNG fallback's own encoder failed. A fallback that
                // DID carry the frame returns `Ok(Png(..))` and is counted
                // there, not here.
                preview_diag::diag().sink_outcome(
                    "shared-err",
                    _deliv_corr,
                    0,
                    Some(format!("{}", failed.error())),
                );
                // The PNG path failed too ONLY when the failure came from the
                // PNG path. A shared failure that could not fall back (a
                // torn frame) never touched the encoder, and saying
                // "png-err" for it would point the reader at the wrong stage.
                if matches!(
                    failed.error(),
                    preview_sink::PreviewSinkError::PngEncodeFailed { .. }
                ) {
                    preview_diag::diag().sink_outcome("png-err", _deliv_corr, 0, None);
                }
            }
        }
        match outcome {
            Ok(preview_sink::PreviewSinkOutcome::SharedBuffer(receipt)) => {
                state.perf.increment("render-loop.shared-posted");
                preview_diag::diag()
                    .sink_outcome("shared-ok", _deliv_corr, receipt.bytes() as i64, None);
                // The PRESENTATION line: which frame reached the screen, and
                // how old it was when it got there. Throttled to one per second
                // for the N14 reason (a per-frame flood saturated the UI
                // thread that must acknowledge the post).
                //
                // THREE DISTINCT QUANTITIES, deliberately kept apart:
                //
                //   age_ms             — FRAME AGE: receipt → presentation for
                //                       THIS frame, measured in one monotonic
                //                       clock domain (both stamps ride on the
                //                       receipt). This is per-frame latency.
                //   present_interval_ms— PRESENTATION INTERVAL: time since the
                //                       previous presented frame. A low
                //                       presentation rate shows up HERE, and
                //                       must never be read as frame latency.
                //   coalesced          — frames superseded before presentation.
                {
                    let now_ms = preview_diag::now_ms();
                    // Frame age: THIS frame's receipt → presentation interval.
                    let age_ms = receipt.age_ms();
                    // Presentation interval: time since the last [PRESENT] line.
                    let present_interval_ms = now_ms.saturating_sub(
                        *last_present_line_ms
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner()),
                    );
                    let due = present_interval_ms >= 1000;
                    if due {
                        *last_present_line_ms
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner()) = now_ms;
                        tracing::info!(
                            target: "native_preview",
                            frame = receipt.frame_index(),
                            transport_seq = receipt.sequence(),
                            age_ms = age_ms,
                            present_interval_ms = present_interval_ms,
                            bytes = receipt.bytes(),
                            coalesced = coalesced,
                            "[NATIVE-PREVIEW][PRESENT] frame presented",
                        );
                    }
                }
                tracing::debug!(
                    target: "native_preview",
                    frame = receipt.frame_index(),
                    slot = descriptor.slot(),
                    ring_sequence = receipt.ring_sequence(),
                    bytes = receipt.bytes(),
                    "[NATIVE-PREVIEW][SINK] sharedbuffer-post",
                );
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = receipt.frame_index(),
                    control_sequence = receipt.sequence(),
                    ring_sequence = receipt.ring_sequence(),
                    width = receipt.width(),
                    height = receipt.height(),
                    bytes = receipt.bytes(),
                    "delivery.shared",
                );
            }
            Ok(preview_sink::PreviewSinkOutcome::Png(receipt)) => {
                state.perf.increment("render-loop.fallback");
                tracing::debug!(
                    target: "native_preview",
                    frame = receipt.frame_index(),
                    slot = descriptor.slot(),
                    png_len = receipt.png_len(),
                    "[NATIVE-PREVIEW][SINK] png-fallback",
                );
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = receipt.frame_index(),
                    png_len = receipt.png_len(),
                    png_hash = receipt.png_hash(),
                    "delivery.fallback",
                );
            }
            Ok(preview_sink::PreviewSinkOutcome::Throttled) => {
                // The PNG fallback is rate-limited (it is a compatibility
                // path, and encoding+base64+IPC per rendered frame is not
                // affordable at render rate). The frame was accepted and its
                // slot released; it simply did not travel.
                state.perf.increment("render-loop.png-throttled");
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    "[NATIVE-PREVIEW][SINK] png-throttled",
                );
            }
            Ok(preview_sink::PreviewSinkOutcome::DroppedCongested) => {
                // The WebView2 UI thread was busy and the shared post timed
                // out. The frame was dropped; the shared path was preserved
                // and the PNG fallback was deliberately NOT used.
                //
                // This is the outcome that proves the failure chain is
                // broken: before the fix this frame paid a PNG encode and,
                // three times over, armed the PNG latch that degraded
                // presentation for the next 30 frames.
                state.perf.increment("render-loop.shared-congested");
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    "[NATIVE-PREVIEW][SINK] shared-congested (frame dropped)",
                );
            }
            Err(failed) => {
                state.perf.increment("render-loop.sink-error");
                tracing::warn!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    slot = descriptor.slot(),
                    error = %failed.error(),
                    "[NATIVE-PREVIEW][SINK] sink_failed",
                );
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    error = %failed.error(),
                    "delivery.sink_failed",
                );
            }
        }
    }
}

