//! The bake worker: queue → isolated snapshot → render → encode →
//! validate → commit → publish status.
//!
//! # Cancellation contract
//!
//! The worker checks the JOB's own cancel flag AND the service stop flag
//! at every frame boundary. A cancelled chunk deletes its temp file — a
//! half-written segment can never be committed, never be picked up by a
//! later pass, never be mistaken for a validated one.
//!
//! # Commit-only-if-current
//!
//! The chunk's expected key was computed at enqueue time. Just before
//! commit, the projection is recomputed from a FRESH snapshot read; if the
//! key moved (an edit landed mid-bake), the artifact is discarded and the
//! status flips to `stale` — terminal, never green, never blocking.
//!
//! # Profile mismatch
//!
//! A queued chunk carries the profile hash it was keyed under. If the
//! service's profile has moved (tier change), the queued chunk is stale by
//! definition — the pixels the new profile would produce are NOT the
//! pixels the chunk promises.
//!
//! # Interactive priority
//!
//! The bake is a background preparation task, never a competing one: while
//! the transport is playing (or a play preroll is armed) it makes no
//! progress at all, so it can never push the live render over its frame
//! budget and degrade the very preview it exists to smooth.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::Manager;

use octavius_preview_cache::codec::PreviewCodecPolicy;
use octavius_preview_cache::encoder::{probe_segment, PreviewSegmentEncoder};
use octavius_preview_cache::key::{expected_segment_key, PreviewSegmentKey};
use octavius_preview_cache::manifest::{
    PersistedArtifactStatus, PreviewSegmentManifest, PreviewSegmentState, SegmentProvenance,
};
use octavius_preview_cache::queue::{PreviewJob, PreviewJobState};
use octavius_preview_cache::store::now_unix_ms;
use octavius_preview_cache::time::time_of_frame;
use octavius_preview_cache::RENDERER_BUILD_ID;

use octavius_playback::scene::PreviewRenderContext;

use crate::AppState;

use super::isolate::{isolate_chunk, projection_for, IsolatedChunk};
use super::service::{PreviewRenderShared, RenderContext};
use super::status::{cancelled_wire, SegmentStatusDto};

/// The bake-worker loop.
pub fn run(shared: Arc<PreviewRenderShared>) {
    while !shared.stop.load(Ordering::Acquire) {
        // Wake on demand (job enqueued / enable / stop), or every 250 ms.
        // The wait consumes the flag, so a busy render is never doubled.
        shared.gate.wait_for_work(std::time::Duration::from_millis(250));

        if shared.stop.load(Ordering::Acquire) {
            break;
        }

        // INTERACTIVE PRIORITY: while the transport is playing (or a play
        // preroll is armed), the bake makes no progress — the live render
        // owns the machine, and a bake that competes with it only degrades
        // the preview it exists to smooth. Check BEFORE taking a chunk so
        // work remains safely queued. The 250 ms gate wait is the
        // re-check interval; queued jobs resume on pause.
        let app_state = shared.app.state::<AppState>();
        if is_interactive(&app_state) {
            continue;
        }

        let Some((job, chunk)) = shared.queue.take_next() else {
            if shared.queue.pending_chunks() == 0 {
                shared.status.set_active_job(None);
            }
            continue;
        };

        // TEMP DIAGNOSTIC: chunk clock for the bake lifecycle trace.
        let diag_t0 = std::time::Instant::now();
        shared.status.set_active_job(Some(job.id.clone()));
        tracing::info!(
            target: "preview_render",
            job = %job.id,
            start_frame = chunk.frames.start_inclusive,
            end_frame = chunk.frames.end_exclusive,
            "bake chunk picked up",
        );

        if !shared.enabled.load(Ordering::Acquire) || job.is_cancelled() {
            let _ = shared.queue.set_state(&job.id, PreviewJobState::Cancelled);
            continue;
        }

        // Re-check immediately before expensive work: if playback became active
        // between the initial check and queue extraction, requeue and yield.
        if is_interactive(&app_state) {
            shared.queue.requeue_front(&job.id, chunk);
            continue;
        }

        // The bake uses the CURRENT profile; the reader worker normally
        // maintains it, but do not fail the chunk when this worker is the
        // first to run after an enable.
        if shared.render_context().is_none() {
            let _ = super::service::sync_context(&shared, &app_state);
        }

        let shared_for_panic = shared.clone();
        let chunk_for_panic = chunk.clone();
        let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            bake_chunk(&shared, &app_state, &job, &chunk)
        })) {
            Ok(outcome) => outcome,
            Err(panic_err) => {
                let msg = if let Some(s) = panic_err.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = panic_err.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "bake worker panic".to_string()
                };
                tracing::error!(target: "preview_render", error = %msg, "bake chunk panicked");
                failure_outcome(&shared_for_panic, &chunk_for_panic, "worker_panic", &msg, chunk_for_panic.frames.len().max(0) as u64)
            }
        };

        let remaining = shared.queue.remaining_chunks(&job.id);
        let job_state = match &outcome {
            BakeOutcome::Committed => {
                if remaining == 0 {
                    PreviewJobState::Ready
                } else {
                    PreviewJobState::Rendering {
                        completed_frames: 0,
                        total_frames: 0,
                    }
                }
            }
            BakeOutcome::Cancelled => PreviewJobState::Cancelled,
            BakeOutcome::Stale => PreviewJobState::Stale,
            BakeOutcome::Failed(failure) => PreviewJobState::Failed {
                code: failure.code.clone(),
                message: failure.message.clone(),
            },
        };
        let _ = shared.queue.set_state(&job.id, job_state);

        // TEMP DIAGNOSTIC: terminal outcome + duration per bake chunk.
        let outcome_name = match &outcome {
            BakeOutcome::Committed => "committed",
            BakeOutcome::Cancelled => "cancelled",
            BakeOutcome::Stale => "stale",
            BakeOutcome::Failed(_) => "failed",
        };
        tracing::info!(
            target: "preview_render",
            subsystem = "bake_diag",
            job = %job.id,
            start_frame = chunk.frames.start_inclusive,
            end_frame = chunk.frames.end_exclusive,
            outcome = outcome_name,
            elapsed_us = diag_t0.elapsed().as_micros() as u64,
            remaining,
            "[DIAG] bake.chunk"
        );

        if shared.queue.pending_chunks() == 0 {
            shared.status.set_active_job(None);
        }
    }
}

/// TRUE while the interactive playback path owns the machine: the
/// transport is playing or a play preroll is armed. The bake defers to
/// interactive playback unconditionally — it is a background preparation
/// task, never a competing one.
fn is_interactive(app_state: &AppState) -> bool {
    app_state.playback.lock().transport.playing
        || app_state.playback_preroll.lock().is_some()
}

/// The terminal outcomes of one chunk.
pub enum BakeOutcome {
    /// The chunk committed and is green.
    Committed,
    /// The user (or shutdown) cancelled it; no artifact is left.
    Cancelled,
    /// The content key moved before commit; the work is dropped, the
    /// artifact deleted, and the status is stale.
    Stale,
    /// A typed failure with a UI-reportable code.
    Failed(Failure),
}

/// A typed bake failure.
pub struct Failure {
    pub code: String,
    pub message: String,
}

/// Bake ONE chunk, end to end.
fn bake_chunk(
    shared: &Arc<PreviewRenderShared>,
    app_state: &AppState,
    job: &PreviewJob,
    chunk: &octavius_preview_cache::queue::ChunkJob,
) -> BakeOutcome {
    let total: u64 = chunk.frames.len().max(0) as u64;

    // ---------- 1. The profile the chunk was keyed under must be current.
    let Some(context) = shared.render_context() else {
        return failure_outcome(shared, chunk, "no_profile", "the render profile has not been built yet", 0);
    };
    if context.profile.profile_hash() != chunk.key.profile_hash {
        // The tier or codec policy changed since the job was queued.
        tracing::warn!(
            target: "preview_render",
            start_frame = chunk.frames.start_inclusive,
            end_frame = chunk.frames.end_exclusive,
            queued_profile = %chunk.key.profile_hash,
            current_profile = %context.profile.profile_hash(),
            "bake chunk stale: profile moved since enqueue",
        );
        publish(
            shared,
            chunk.frames,
            chunk.key.short_hash(),
            "stale",
            0,
            total,
            None,
        );
        return BakeOutcome::Stale;
    }

    // ---------- 2. Status: rendering (coalesced by the broadcaster).
    publish(
        shared,
        chunk.frames,
        chunk.key.short_hash(),
        "rendering",
        0,
        total,
        None,
    );

    // ---------- 3. Capture the isolated inputs ONCE per chunk.
    let Some(snapshot) = app_state.preview_snapshot.current() else {
        return failure_outcome(shared, chunk, "no_snapshot", "no render snapshot is available", 0);
    };
    let Some(isolated) = isolate_chunk(&snapshot, &job.cancel) else {
        return BakeOutcome::Cancelled;
    };

    // ---------- 4. The expected key from the CAPTURED state.
    let assets_base = app_state.assets_base.lock().clone();
    let projection =
        match projection_for(&isolated.state, chunk.frames, isolated.state.fps, &assets_base) {
            Ok(p) => p,
            Err(error) => {
                return failure_outcome(shared, chunk, "projection_failed", &error, total);
            }
        };
    let key =
        match expected_segment_key(&chunk.sequence_id, &projection, &context.profile, RENDERER_BUILD_ID) {
            Ok(k) => k,
            Err(error) => {
                return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
            }
        };
    if key.dependency_hash != chunk.key.dependency_hash {
        // The queue's key no longer matches the captured state: an edit
        // landed between enqueue and pickup. STALE, terminal.
        tracing::warn!(
            target: "preview_render",
            start_frame = chunk.frames.start_inclusive,
            end_frame = chunk.frames.end_exclusive,
            "bake chunk stale: dependency hash moved since enqueue",
        );
        publish(
            shared,
            chunk.frames,
            chunk.key.short_hash(),
            "stale",
            total,
            total,
            None,
        );
        return BakeOutcome::Stale;
    }

    // ---------- 5. Fast path: a validated artifact for this key exists.
    if let Some(existing) = shared.store.lookup(&key) {
        if existing.status == PersistedArtifactStatus::Ready {
            let provenance = SegmentProvenance::from_manifest(&existing, chunk.snapshot_revision);
            publish_ready(shared, chunk, &key);
            shared.store.note_access(&key);
            let _ = provenance;
            return BakeOutcome::Committed;
        }
    }

    // ---------- 6. Render + encode.
    let temp = shared.store.temp_path(&job.id, chunk.frames);
    let mut encoder = match PreviewSegmentEncoder::open(
        Path::new(shared.ffmpeg.as_str()),
        &temp,
        context.profile.width,
        context.profile.height,
        context.profile.fps,
        &PreviewCodecPolicy::default(),
    ) {
        Ok(e) => e,
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
        }
    };

    // Bake policy: GPU only when the live path already warmed the shared
    // device (the paused-preview constructor's `Shared` policy). A bake
    // must never pay a cold wgpu acquisition.
    let mut ctx =
        PreviewRenderContext::new_paused_preview(app_state.shared_gpu_device.clone());
    // The bake ends in the encoder: it needs CPU pixels, never a
    // zero-readback GPU texture frame (empty `rgba`). Same rule as the
    // still path (`state/render.rs`): a request that ends in an encoder
    // must enable readback or every warm-GPU bake fails its first frame.
    ctx.set_readback_enabled(true);
    // Baked segments are preview pixels too: they resolve matte masks through
    // the shell's staged provider, so a cached segment can never disagree with
    // what the live path (or export) renders for the same frame.
    ctx.set_matte_provider(app_state.preview_matte_provider());

    let encode = render_and_encode(shared, &context, &isolated, chunk, &key, total, &mut encoder, &mut ctx, app_state);
    match encode {
        Ok(()) => {}
        Err(reason) => {
            // Drop the encoder (ffmpeg child killed) and the temp file.
            encoder.abort();
            let _ = std::fs::remove_file(&temp);
            match &reason {
                LoopBreak::Cancelled => {
                    tracing::warn!(
                        target: "preview_render",
                        start_frame = chunk.frames.start_inclusive,
                        end_frame = chunk.frames.end_exclusive,
                        "bake chunk cancelled during encode",
                    );
                    publish(
                        shared,
                        chunk.frames,
                        key.short_hash(),
                        cancelled_wire(),
                        0,
                        total,
                        None,
                    );
                    return BakeOutcome::Cancelled;
                }
                LoopBreak::Failed { code, message } => {
                    return failure_outcome(shared, chunk, code, message, total);
                }
            }
        }
    }

    // ---------- 7. Finalize the write.
    let temp_final = match encoder.finish() {
        Ok(path) => path,
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
        }
    };

    // ---------- 8. Validate BEFORE commit.
    let probe = match probe_segment(Path::new(shared.ffprobe.as_str()), &temp_final) {
        Ok(p) => p,
        Err(error) => {
            let _ = std::fs::remove_file(&temp_final);
            return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
        }
    };
    if let Err(error) = probe.validate(
        context.profile.width,
        context.profile.height,
        total,
        PreviewCodecPolicy::default().expected_pix_fmt(),
    ) {
        let _ = std::fs::remove_file(&temp_final);
        return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
    }

    // ---------- 9. COMMIT-ONLY-IF-CURRENT.
    if let Some(fresh) = app_state.preview_snapshot.current() {
        let fresh_key = projection_for(&fresh.state, chunk.frames, fresh.state.fps, &assets_base)
            .ok()
            .and_then(|projection| {
                expected_segment_key(&chunk.sequence_id, &projection, &context.profile, RENDERER_BUILD_ID)
                    .ok()
            });
        if fresh_key
            .map(|k| k.dependency_hash != key.dependency_hash)
            .unwrap_or(true)
        {
            // A projection failure post-bake copies the stale semantics:
            // we cannot prove the chunk is current, so we do NOT commit.
            tracing::warn!(
                target: "preview_render",
                start_frame = chunk.frames.start_inclusive,
                end_frame = chunk.frames.end_exclusive,
                "bake chunk stale: dependency hash moved during bake",
            );
            let _ = std::fs::remove_file(&temp_final);
            publish(shared, chunk.frames, key.short_hash(), "stale", total, total, None);
            return BakeOutcome::Stale;
        }
    }
    if job.is_cancelled() {
        let _ = std::fs::remove_file(&temp_final);
        publish(
            shared,
            chunk.frames,
            key.short_hash(),
            cancelled_wire(),
            total,
            total,
            None,
        );
        return BakeOutcome::Cancelled;
    }

    // ---------- 10. Commit.
    let byte_length = std::fs::metadata(&temp_final).map(|m| m.len()).unwrap_or(0);
    let content_sha256 = match octavius_preview_cache::store::sha256_of_file(&temp_final) {
        Ok(digest) => digest,
        Err(error) => {
            let _ = std::fs::remove_file(&temp_final);
            return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
        }
    };
    let manifest = PreviewSegmentManifest {
        key: key.clone(),
        artifact_relative_path: String::new(),
        codec_id: PreviewCodecPolicy::default().codec_id().into(),
        width: context.profile.width,
        height: context.profile.height,
        fps: context.profile.fps,
        chunk_start_frame: chunk.frames.start_inclusive,
        chunk_end_frame_exclusive: chunk.frames.end_exclusive,
        expected_frame_count: total,
        encoded_frame_count: total,
        byte_length,
        content_sha256,
        renderer_build_id: RENDERER_BUILD_ID.into(),
        // The bake-time evaluation-INPUT digest: the projection bytes the
        // chunk was keyed against. Diagnostic; real drift protection is
        // the commit-only-if-current gate above.
        evaluated_scene_digest: key.dependency_hash.clone(),
        committed_at_unix_ms: now_unix_ms(),
        status: PersistedArtifactStatus::Ready,
    };
    let published = match shared.store.commit(&temp_final, manifest, key.clone()) {
        Ok(published) => published,
        Err(error) => {
            let _ = std::fs::remove_file(&temp_final);
            return failure_outcome(shared, chunk, error.code(), &error.to_string(), total);
        }
    };

    // ---------- 11. Terminal status: READY (bypasses the throttle).
    let _provenance = SegmentProvenance::from_manifest(&published, chunk.snapshot_revision);
    publish_ready(shared, chunk, &key);
    shared.store.note_access(&key);
    // Invalidate table identity so the reader pass rebuilds and picks up the committed chunk.
    shared.table_identity.lock().0 = u64::MAX;
    shared.gate.wake();
    BakeOutcome::Committed
}

/// The frame-loop break reasons.
///
/// The bake loop reports cancellation as a TERMINAL outcome: the cancelled
/// wire state publishes, the temp file is deleted, and the job state moves
/// on. Errors carry a typed code the UI can anchor to the panel.
enum LoopBreak {
    Cancelled,
    Failed {
        code: String,
        message: String,
    },
}

/// Render every frame and feed the encoder. `Ok(())` = full coverage.
fn render_and_encode(
    shared: &Arc<PreviewRenderShared>,
    context: &Arc<RenderContext>,
    isolated: &IsolatedChunk,
    chunk: &octavius_preview_cache::queue::ChunkJob,
    key: &PreviewSegmentKey,
    total: u64,
    encoder: &mut PreviewSegmentEncoder,
    ctx: &mut PreviewRenderContext,
    app_state: &AppState,
) -> Result<(), LoopBreak> {
    let fps = isolated.state.fps;
    let mut frames_done: u64 = 0;
    loop {
        // Per-frame progress publish; the broadcaster coalesces to ~8 Hz.
        publish(
            shared,
            chunk.frames,
            key.short_hash(),
            "rendering",
            frames_done,
            total,
            None,
        );

        if isolated.is_cancelled()
            || shared.stop.load(Ordering::Acquire)
            || !shared.enabled.load(Ordering::Acquire)
        {
            return Err(LoopBreak::Cancelled);
        }

        // INTERACTIVE PRIORITY, mid-chunk: a chunk can take seconds; if
        // the user hits Play (or a preroll arms) mid-bake, sleep BETWEEN
        // frames instead of competing for the shared GPU device and the
        // decoders. The open encoder child simply waits for input — a
        // stretched wall clock does not change the artifact bytes, and no
        // partial work is discarded.
        while is_interactive(app_state)
            && !shared.stop.load(Ordering::Acquire)
            && shared.enabled.load(Ordering::Acquire)
            && !isolated.is_cancelled()
        {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let frame_index = chunk.frames.start_inclusive + frames_done as i64;
        let time_ms = time_of_frame(frame_index, fps);
        let (rendered_rgba, rendered_w, rendered_h) =
            match ctx.render_preview_cancellable_with_state(
                &isolated.state,
                fps,
                time_ms,
                context.profile.width,
                context.profile.height,
                &isolated.providers,
                &isolated.font_store,
                &isolated.cancel,
                1.0,
            ) {
                Ok(Some((rendered, _timings))) => (rendered.rgba, rendered.width, rendered.height),
                Ok(None) => return Err(LoopBreak::Cancelled),
                Err(error) => {
                    return Err(LoopBreak::Failed {
                        code: "render_failed".into(),
                        message: format!(
                            "frame {frame_index} of chunk {}: {error}",
                            chunk.frames.start_inclusive
                        ),
                    });
                }
            };
        if rendered_w != context.profile.width || rendered_h != context.profile.height {
            return Err(LoopBreak::Failed {
                code: "dimension_mismatch".into(),
                message: format!(
                    "the renderer produced {rendered_w}x{rendered_h} for a {}x{} profile",
                    context.profile.width, context.profile.height
                ),
            });
        }
        let expected_rgba = (rendered_w as usize)
            .checked_mul(rendered_h as usize)
            .and_then(|pixels| pixels.checked_mul(4));
        if expected_rgba != Some(rendered_rgba.len()) {
            return Err(LoopBreak::Failed {
                code: "frame_size_mismatch".into(),
                message: format!(
                    "frame {frame_index} carries {} RGBA bytes for {rendered_w}x{rendered_h} (zero-readback GPU frame?)",
                    rendered_rgba.len()
                ),
            });
        }
        if let Err(error) = encoder.write_frame(&rendered_rgba) {
            return Err(LoopBreak::Failed {
                code: error.code().to_string(),
                message: error.to_string(),
            });
        }

        frames_done += 1;
        if frames_done >= total {
            return Ok(());
        }
    }
}

/// Publish a terminal READY status and hand back the outcome.
fn publish_ready(
    shared: &Arc<PreviewRenderShared>,
    chunk: &octavius_preview_cache::queue::ChunkJob,
    key: &PreviewSegmentKey,
) {
    publish(
        shared,
        chunk.frames,
        key.short_hash(),
        "ready",
        chunk.frames.len().max(0) as u64,
        chunk.frames.len().max(0) as u64,
        None,
    );
}

/// Publish then return a failure outcome.
fn failure_outcome(
    shared: &Arc<PreviewRenderShared>,
    chunk: &octavius_preview_cache::queue::ChunkJob,
    code: &str,
    message: &str,
    total: u64,
) -> BakeOutcome {
    tracing::error!(
        target: "preview_render",
        code = %code,
        message = %message,
        start_frame = chunk.frames.start_inclusive,
        end_frame = chunk.frames.end_exclusive,
        "bake chunk failed",
    );
    publish(
        shared,
        chunk.frames,
        chunk.key.short_hash(),
        "failed",
        0,
        total,
        Some((code.to_string(), message.to_string())),
    );
    BakeOutcome::Failed(Failure {
        code: code.to_string(),
        message: message.to_string(),
    })
}

/// Push one chunk status into the coalescing broadcaster.
fn publish(
    shared: &Arc<PreviewRenderShared>,
    frames: octavius_preview_cache::time::FrameRange,
    key_hash: &str,
    state: &str,
    completed: u64,
    total: u64,
    failure: Option<(String, String)>,
) {
    let dto = SegmentStatusDto {
        start_frame: frames.start_inclusive,
        end_frame_exclusive: frames.end_exclusive,
        state: state.to_string(),
        expected_key_hash: key_hash.to_string(),
        completed_frames: completed,
        total_frames: total,
        failure_code: failure.as_ref().map(|(code, _)| code.clone()),
        failure_message: failure.map(|(_, message)| message),
    };
    shared.status.publish([(frames, dto)]);
}

/// Silence the unused-import warning for the terminal-state enum the
/// worker treats only through the wire strings.
#[allow(dead_code)]
fn _state_reference() {
    let _ = PreviewSegmentState::Ready.is_servable();
}
