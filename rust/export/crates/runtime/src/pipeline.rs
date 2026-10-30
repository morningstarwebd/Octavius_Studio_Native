//! Canonical in-process export pipeline.
//!
//! Transport-independent port of the production `job.rs::run_export_pipeline`
//! stages. All WS/HTTP concerns are gone: no channels, no `download_url`, no
//! service registration, no idle lifecycle. Progress and logs flow through
//! [`EventSink`](crate::events::EventSink); cancellation through
//! [`CancellationToken`]. Diagnostic (`export_diag`) and forensic
//! (`property_trace`) hooks are retained — they proved necessary for export
//! correctness work.
//!
//! Policy note (unified, deliberate): unsupported transitions DEGRADE with a
//! loud warning and continue, matching the production runtime. The
//! `octavius-playback::export_chain` hard-`bail!` behavior differs and must be
//! retired, not copied — one policy, one pipeline.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The provider map is built by `crate::provider_map`; the flat `HashMap`
/// import is only needed by the tests below.
#[cfg(test)]
use std::collections::HashMap;

use ner_audio::AudioMixer;
use ner_decoder::AssetStore;
use ner_encoder::VideoEncoder;
use ner_evaluation::{CancellationToken as EvalCancellationToken, EvaluationEngine, FrameContext};
use ner_muxer::Mp4Muxer;
use ner_preflight::{analyze_project_requirements, CapabilityRegistry, PreflightChecker};
use ner_protocol::messages::ExportSettings;
use ner_protocol::snapshot::ExportSnapshot;
use ner_renderer::FontStore;
use ner_renderer::{Backend, RenderPipeline};
use ner_snapshot::ProjectState;
use tokio_util::sync::CancellationToken;

use crate::error::{ExportError, MuxError};
use crate::events::{EventSink, Level, LogRecord, Progress, Stage};

/// Everything the pipeline needs. The snapshot is the audio/preflight-audit
/// source; `state` is the render source of truth (Tauri builds it via
/// `scene::project_to_state`, which preserves transitions the audio-snapshot
/// writer drops — see `audio_export.rs:247`).
pub struct PipelineInput {
    pub job_id: String,
    pub snapshot: ExportSnapshot,
    pub state: ProjectState,
    pub settings: ExportSettings,
    pub assets_dir: PathBuf,
    pub output_path: PathBuf,
    pub diagnostic: bool,
}

/// Successful run summary. Paths only — no URLs.
#[derive(Debug)]
pub struct PipelineSummary {
    pub output_path: PathBuf,
    pub frame_count: u64,
    pub duration_ms: u64,
}

fn log(
    sink: &dyn EventSink,
    job_id: &str,
    frame: Option<u64>,
    stage: &'static str,
    level: Level,
    message: String,
) {
    sink.on_log(LogRecord {
        job_id: job_id.to_string(),
        frame,
        stage,
        level,
        message,
    });
}

fn progress(
    sink: &dyn EventSink,
    job_id: &str,
    stage: Stage,
    percent: f64,
    frame_index: u64,
    total_frames: u64,
    message: &str,
) {
    sink.on_progress(Progress {
        job_id: job_id.to_string(),
        stage,
        percent,
        frame_index,
        total_frames,
        message: message.to_string(),
    });
}

/// G-A: evaluation time of output frame `frame_idx`. Output frame 0 IS
/// timeline frame `start_frame`, so the window OFFSETS evaluation time
/// (`(start_frame + frame_idx) / fps`) rather than counting from 0.
pub fn frame_time_ms(start_frame: u64, frame_idx: u64, fps: u32) -> f64 {
    ((start_frame + frame_idx) as f64 / f64::from(fps.max(1))) * 1000.0
}

/// G-A helper: slice an interleaved mix to the export window
/// `[start_frame, end_frame)` at `fps`. A window that starts at frame 0 is a
/// no-op so the mixer's tail-padded output (contract §16) is preserved
/// verbatim; only an offset window (mark-in > 0) is trimmed, and then both
/// ends are trimmed so the muxed audio matches the video exactly — no
/// pre-mark content at the head, no post-mark-out content at the tail.
pub fn slice_audio_to_window(
    mixed: ner_audio::MixedAudio,
    start_frame: u64,
    end_frame: u64,
    fps: u32,
) -> ner_audio::MixedAudio {
    if start_frame == 0 {
        return mixed;
    }
    let fps = f64::from(fps.max(1));
    let channels = usize::from(mixed.channels.max(1));
    let rate = f64::from(mixed.sample_rate.max(1));
    let start_idx = ((start_frame as f64 / fps) * rate) as usize * channels;
    let end_ms = (end_frame.max(start_frame) as f64 / fps) * 1000.0;
    let end_idx = ((end_ms / 1000.0) * rate) as usize * channels;
    let len = mixed.samples.len();
    let start_idx = start_idx.min(len);
    let end_idx = end_idx.clamp(start_idx, len);
    let samples = mixed.samples[start_idx..end_idx].to_vec();
    let duration_secs = if mixed.sample_rate > 0 {
        samples.len() as f64 / channels as f64 / f64::from(mixed.sample_rate)
    } else {
        0.0
    };
    ner_audio::MixedAudio {
        sample_rate: mixed.sample_rate,
        channels: mixed.channels,
        samples,
        duration_secs,
    }
}

/// Run the full export. Returns the summary; the caller (`service.rs`)
/// delivers the exactly-once terminal [`Outcome`](crate::events::Outcome).
pub async fn run_export_job(
    input: PipelineInput,
    sink: &dyn EventSink,
    cancel: &CancellationToken,
) -> Result<PipelineSummary, ExportError> {
    let PipelineInput {
        job_id,
        snapshot,
        state: project,
        settings,
        assets_dir,
        output_path,
        diagnostic,
    } = input;

    if diagnostic {
        crate::export_diag::set_diagnostic_per_job(true);
    }
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(ExportError::Io)?;
    }

    let total_frames = snapshot.total_frames as u64;
    let fps = settings.fps.max(1);
    // G-A: `start_frame` is the first frame of the requested export window
    // (mark-in). Frame 0 of the output file IS this timeline frame, so every
    // evaluation below must run at absolute timeline time, offset by it.
    let start_frame = u64::from(snapshot.start_frame);
    let start = Instant::now();
    let output_str = output_path.to_string_lossy().into_owned();

    tracing::info!(
        "Starting export: {} frames at {}fps ({}x{}) -> {}",
        total_frames,
        fps,
        settings.width,
        settings.height,
        output_str
    );

    // ── Phase 0: preflight ──────────────────────────────────────────────
    progress(
        sink,
        &job_id,
        Stage::Preflighting,
        1.0,
        0,
        total_frames,
        "Preflight checks",
    );
    let checker = PreflightChecker::new(CapabilityRegistry::with_currently_supported());
    let snapshot_report = checker.check_snapshot(&snapshot);
    let project_report = checker.check_project(&project);
    let blocking: Vec<String> = snapshot_report
        .blocking_summary()
        .into_iter()
        .chain(project_report.blocking_summary())
        .collect();
    let warnings: Vec<String> = snapshot_report
        .warning_summary()
        .into_iter()
        .chain(project_report.warning_summary())
        .collect();
    log(
        sink,
        &job_id,
        None,
        "preflight",
        Level::Info,
        format!(
            "[PREFLIGHT] blocking={} warnings={}",
            blocking.len(),
            warnings.len()
        ),
    );
    if !blocking.is_empty() {
        return Err(ExportError::PreflightBlocked(blocking.join("; ")));
    }
    for w in &warnings {
        log(sink, &job_id, None, "preflight", Level::Warning, w.clone());
    }

    // ── Phase 0b: transition policy — DEGRADE + loud warn, never silent ──
    for t in &project.transitions {
        if let Err(msg) = ner_evaluation::validate_transition_supported(&t.kind) {
            log(
                sink,
                &job_id,
                None,
                "capability",
                Level::Warning,
                format!(
                    "[TRANSITION-DEGRADE] id={} kind={} unsupported: {}. Continuing with fallback.",
                    t.id, t.kind, msg
                ),
            );
        }
    }

    // ── Phase 1: asset preload ──────────────────────────────────────────
    progress(
        sink,
        &job_id,
        Stage::Preparing,
        3.0,
        0,
        total_frames,
        "Preparing assets",
    );
    let mut asset_store = AssetStore::new(assets_dir.clone());
    asset_store.preload_paths(&snapshot);
    audit_snapshot_sources(sink, &job_id, &snapshot);

    if cancel.is_cancelled() {
        return Err(ExportError::Cancelled);
    }

    // ── Phase 2: audio (snapshot is the audio source) ───────────────────
    progress(
        sink,
        &job_id,
        Stage::Decoding,
        5.0,
        0,
        total_frames,
        "Decoding audio",
    );
    let mixed_audio = AudioMixer::new(48000, 2)
        .render_audio(&snapshot, &assets_dir)
        .unwrap_or_else(|e| {
            log(
                sink,
                &job_id,
                None,
                "audio",
                Level::Warning,
                format!("mix warning: {e}"),
            );
            ner_audio::MixedAudio {
                sample_rate: 48000,
                channels: 2,
                samples: Vec::new(),
                duration_secs: 0.0,
            }
        });
    // G-A: the mixer places clips at ABSOLUTE timeline times
    // (`clip.display.from / 1000`), so a marked window starting at
    // `start_frame` would otherwise mux audio that begins at timeline 0 —
    // pre-mark content leaking in and a duration longer than the video.
    // Slice the interleaved mix to exactly the rendered window. The no-mark
    // case (start_frame == 0) is passed through untouched so the mixer's
    // contract §16 reverb tail keeps its current end-of-mix placement.
    let mixed_audio =
        slice_audio_to_window(mixed_audio, start_frame, u64::from(snapshot.end_frame), fps);
    if cancel.is_cancelled() {
        return Err(ExportError::Cancelled);
    }

    // ── Phase 3 setup: eval engine, forensic session, fonts ─────────────
    progress(
        sink,
        &job_id,
        Stage::Rendering,
        10.0,
        0,
        total_frames,
        "Rendering timeline",
    );
    let mut encoder = VideoEncoder::new(settings.width, settings.height, fps);
    let eval_engine = EvaluationEngine::new();

    ner_forensic::property_trace::begin_job(&job_id);
    for clip in &project.clips {
        if matches!(
            clip.clip_type,
            ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption
        ) {
            ner_evaluation::diag::trace_snapshot(&clip.id, clip);
        }
    }
    log(
        sink, &job_id, None, "diagnostic", Level::Info,
        format!(
            "[SNAPSHOT] tracks={} clips={} transitions={} keyframe_tracks={} fonts={} total_frames={}",
            project.tracks.len(), project.clips.len(), project.transitions.len(),
            project.keyframe_tracks.len(), project.fonts.len(), snapshot.total_frames,
        ),
    );

    let used_families = ner_renderer::fonts::used_families_for(&project.clips);
    let fonts_clone = project.fonts.clone();
    let font_store = Arc::new(
        tokio::task::spawn_blocking(move || {
            let cache_dir = std::env::temp_dir()
                .join("native-export")
                .join("font-cache");
            ner_renderer::fonts::build_font_store(&fonts_clone, &used_families, &cache_dir)
        })
        .await
        .unwrap_or_else(|e| {
            tracing::warn!("[FONT] font task failed: {e}");
            FontStore::new()
        }),
    );
    log(
        sink,
        &job_id,
        None,
        "diagnostic",
        Level::Info,
        format!("[FONT_STORE] fonts_loaded={}", font_store.font_count()),
    );

    // ── Backend selection (authoritative analyzer) ──────────────────────
    let gpu_registry = CapabilityRegistry::gpu_supported();
    let cpu_registry = CapabilityRegistry::cpu_supported();
    let report = analyze_project_requirements(&snapshot, &gpu_registry, &cpu_registry);
    let prefer_backend = match report.preferred_backend() {
        Some("gpu") => None,
        Some("cpu") if report.gpu_gaps_are_per_frame_cpu_transitions() => {
            log(
                sink,
                &job_id,
                None,
                "backend",
                Level::Info,
                format!(
                    "[BACKEND] adopted transitions have no GPU shader — hybrid: GPU session, \
                     CPU frames only inside the transition windows. Gaps: {}",
                    report.gpu_reasons.join("; ")
                ),
            );
            None
        }
        Some("cpu") => Some(Backend::Cpu),
        Some(other) => {
            log(
                sink,
                &job_id,
                None,
                "backend",
                Level::Warning,
                format!("[BACKEND] unknown preferred '{other}', falling back to auto"),
            );
            None
        }
        None => {
            return Err(ExportError::UnsupportedBackend(format!(
                "GPU: {}; CPU: {}",
                report.gpu_reasons.join("; "),
                report.cpu_reasons.join("; ")
            )));
        }
    };
    let mut pipeline =
        RenderPipeline::with_backend(settings.width, settings.height, prefer_backend)
            .await
            .with_font_store(font_store.clone());
    if !pipeline.has_gpu() {
        let cpu_needs_gpu: Vec<String> = project
            .transitions
            .iter()
            .filter(|t| {
                !ner_evaluation::types::CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&t.kind.as_str())
                    && ner_evaluation::types::is_rendered_transition_kind(&t.kind)
            })
            .map(|t| format!("{} ({})", t.kind, t.id))
            .collect();
        if !cpu_needs_gpu.is_empty() {
            return Err(ExportError::GpuRequired(cpu_needs_gpu.join(", ")));
        }
    }

    let backend_reason = if report.gpu_supported {
        "All features supported".to_string()
    } else {
        format!("GPU lacks: {}", report.gpu_reasons.join(", "))
    };
    crate::export_diag::log_export_session(
        &job_id,
        &snapshot,
        &settings,
        if pipeline.has_gpu() { "GPU" } else { "CPU" },
        &backend_reason,
        &output_str,
    )
    .await;
    crate::export_diag::log_capability_report(
        &job_id,
        &report,
        if pipeline.has_gpu() { "GPU" } else { "CPU" },
    )
    .await;
    crate::export_diag::log_text_feature_coverage(&job_id, &project).await;
    crate::export_diag::log_project_state(&job_id, &project).await;

    // ── Providers (populated — never the empty-map shortcut) ────────────
    //
    // Keyed by each CLIP's provider key, not by the file: the renderer
    // resolves the clip's own decoder cursor first, and two clips of one file
    // that CONFLICT (overlapping, or joined by a transition) get independent
    // cursors. See `provider_map` for why sharing one cursor there is the
    // wrong-picture failure mode.
    let provider_build = crate::provider_map::build_provider_map(&mut asset_store, &project).await;
    let providers = provider_build.providers;
    let provider_ok = provider_build.cursors_opened as u32;
    let provider_fail = provider_build.failed.len() as u32;
    let failed_sources: Vec<String> = provider_build
        .failed
        .iter()
        .map(|(src, reason)| {
            log(
                sink,
                &job_id,
                None,
                "assets",
                Level::Warning,
                format!("provider failed for {src}: {reason}"),
            );
            src.clone()
        })
        .collect();
    log(
        sink,
        &job_id,
        None,
        "diagnostic",
        Level::Info,
        format!(
            "[VERIFY-2] Providers: {provider_ok} cursor(s) created, {provider_fail} source(s) failed"
        ),
    );
    crate::export_diag::log_asset_validation(&job_id, &snapshot, &providers).await;

    // ── Phase 1b: missing footage blocks, never exports silently ─────────
    // A failed provider renders its clips transparent. Failing LOUD here —
    // naming every unresolvable in-range source — is the only honest outcome:
    // the alternative is a "successful" file missing the user's footage.
    // Out-of-range clips cannot appear in this export, so their sources are
    // reported as warnings above but do not block.
    if !failed_sources.is_empty() {
        let export_ms = (total_frames as f64 / fps as f64) * 1000.0;
        let mut blocking: Vec<String> = failed_sources
            .into_iter()
            .filter(|src| {
                project.clips.iter().any(|c| {
                    c.details
                        .get("src")
                        .and_then(|s| s.as_str())
                        .is_some_and(|s| s == src)
                        && c.display.from < export_ms
                        && c.display.to > 0.0
                })
            })
            .collect();
        blocking.sort();
        blocking.dedup();
        if !blocking.is_empty() {
            return Err(ExportError::Asset(
                crate::error::AssetError::MissingSources(blocking),
            ));
        }
    }

    // ── Encoder setup ───────────────────────────────────────────────────
    // Resolved from the caller's `ExportSettings`, so the container and codec
    // the user actually asked for are the ones used. The illegal-pairing
    // sentence surfaces as a Mux error naming both sides BEFORE the first
    // frame renders.
    let muxer = Mp4Muxer::new(settings.width, settings.height, fps)
        .try_with_settings(&settings)
        .map_err(|e| ExportError::Mux(MuxError::Backend(e.to_string())))?;
    tracing::info!("[EXPORT] encoding to {}", muxer.profile().describe());

    // ── Write target: TEMP, validated, then promoted ────────────────────
    // The final path is never written directly: a crash, cancel or corrupt
    // mux must not leave a half-file where the user expects a movie, and
    // must never destroy a previous good output.
    let work_path = crate::validate::temp_output_path(&output_path, &job_id);
    let work_str = work_path.to_string_lossy().into_owned();

    // A container streams rendered frames straight into ffmpeg (constant
    // memory, encode overlaps render). A picture sequence is a run of files
    // chosen from all frames, so it keeps the buffered path below.
    let stream_encode = !muxer.is_sequence();
    let mut stream: Option<ner_muxer::StreamHandle> = if stream_encode {
        Some(
            muxer
                .begin_stream(
                    Some((
                        &mixed_audio.samples,
                        mixed_audio.sample_rate,
                        mixed_audio.channels,
                    )),
                    &work_str,
                    false,
                )
                .map_err(|e| ExportError::Mux(MuxError::Backend(e.to_string())))?,
        )
    } else {
        None
    };

    // ── Frame loop: evaluate → render → encode ──────────────────────────
    for frame_idx in 0..total_frames {
        if frame_idx % 10 == 0 && cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        if frame_idx % 10 == 0 || frame_idx == total_frames.saturating_sub(1) {
            let percent = 10.0 + (frame_idx as f64 / total_frames.max(1) as f64) * 70.0;
            progress(
                sink,
                &job_id,
                Stage::Rendering,
                percent,
                frame_idx,
                total_frames,
                "Rendering timeline",
            );
        }
        // G-A: evaluation is absolute-timeline-time based (clip_eval derives
        // the source seek from `ctx.time_ms - display.from`), so the window
        // must offset evaluation time — not just shorten the loop. Without
        // this, markIn=5s produced a file of the right LENGTH holding the
        // FIRST 5s of the timeline instead of the marked range.
        let time_ms = frame_time_ms(start_frame, frame_idx, fps);
        let ctx = FrameContext {
            frame_index: frame_idx,
            time_ms,
            fps: fps as f64,
            width: settings.width,
            height: settings.height,
            cancellation: EvalCancellationToken::new(),
            measurer: Some(font_store.clone()),
        };
        let evaluated = eval_engine.evaluate(&project, &ctx);
        if crate::export_diag::diag_enabled() && (frame_idx == 0 || frame_idx % 15 == 0) {
            if let Ok(diag_graph) = pipeline.graph_for(&evaluated) {
                crate::export_diag::log_typography_property_trace(
                    &job_id,
                    frame_idx,
                    &project,
                    &evaluated,
                    &diag_graph,
                )
                .await;
            }
        }
        let rendered = pipeline
            .render_frame(&evaluated, &providers)
            .map_err(|source| ExportError::Render {
                frame: frame_idx,
                source,
            })?;
        let written = match stream.as_mut() {
            Some(handle) => handle
                .write_frame(&rendered.rgba)
                .map_err(|e| format!("{e:#}")),
            None => encoder
                .encode_frame(&rendered.rgba, frame_idx)
                .map_err(|e| format!("{e}")),
        };
        written.map_err(|message| ExportError::Render {
            frame: frame_idx,
            source: anyhow::anyhow!("{message}"),
        })?;
    }

    // ── Finish encode ───────────────────────────────────────────────────
    progress(
        sink,
        &job_id,
        Stage::Readback,
        80.0,
        total_frames,
        total_frames,
        "Reading back frames",
    );
    progress(
        sink,
        &job_id,
        Stage::Encoding,
        82.0,
        total_frames,
        total_frames,
        "Encoding video",
    );
    if cancel.is_cancelled() {
        // StreamHandle's Drop kills the encoder child and removes its temp.
        return Err(ExportError::Cancelled);
    }
    progress(
        sink,
        &job_id,
        Stage::Muxing,
        85.0,
        total_frames,
        total_frames,
        "Creating MP4",
    );
    let mux_result = match stream.take() {
        Some(handle) => handle
            .finish()
            .map(|_| ())
            .map_err(|e| ExportError::Mux(MuxError::Backend(format!("{e:#}")))),
        None => {
            let frames = encoder.take_frames();
            muxer
                .mux(
                    &frames,
                    Some(&mixed_audio.samples),
                    mixed_audio.sample_rate,
                    mixed_audio.channels,
                    &work_str,
                    Some(cancel),
                )
                .map_err(|e| ExportError::Mux(MuxError::Backend(e.to_string())))
        }
    };
    // Any error below removes the temp file and leaves the destination
    // untouched.
    if let Err(e) = mux_result {
        crate::validate::discard_temp(&work_path);
        return Err(e);
    }
    if cancel.is_cancelled() {
        crate::validate::discard_temp(&work_path);
        return Err(ExportError::Cancelled);
    }

    let output_size = std::fs::metadata(&work_path).map(|m| m.len()).unwrap_or(0);
    if output_size <= 1000 {
        crate::validate::discard_temp(&work_path);
        return Err(ExportError::Mux(MuxError::MissingOutput(format!(
            "{work_str} (size {output_size})"
        ))));
    }
    // Reopen with the native decoding stack and prove picture + sound before
    // the file is allowed to become the job's output.
    let total_ms = (total_frames as f64 / fps as f64) * 1000.0;
    crate::validate::validate_export_output(
        &work_path,
        &crate::validate::ExportExpectation {
            width: settings.width,
            height: settings.height,
            fps,
            total_ms,
            expect_audio: !mixed_audio.samples.is_empty(),
        },
    )
    .await?;
    crate::validate::promote_output(&work_path, &output_path)?;

    log(
        sink,
        &job_id,
        None,
        "diagnostic",
        Level::Info,
        format!(
            "[VERIFY-4-PASS] frames={total_frames} size={output_size} path={output_str}"
        ),
    );
    progress(
        sink,
        &job_id,
        Stage::Finalizing,
        100.0,
        total_frames,
        total_frames,
        "Export complete",
    );

    if let Some(rec) = ner_forensic::forensic() {
        let _ = rec.write_report();
    }

    Ok(PipelineSummary {
        output_path,
        frame_count: total_frames,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

/// Classify every clip source so a `blob:` leak (webview-only, unresolvable
/// natively) is visible immediately instead of rendering black frames.
fn audit_snapshot_sources(sink: &dyn EventSink, job_id: &str, snapshot: &ExportSnapshot) {
    let (mut blob, mut runtime, mut remote, mut file, mut other, mut no_src) =
        (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    for clip in &snapshot.clips {
        match clip.details.get("src").and_then(|s| s.as_str()) {
            Some(src) if src.starts_with("blob:") => blob += 1,
            Some(src) if src.starts_with("runtime://sha256:") => runtime += 1,
            Some(src) if src.starts_with("https://") || src.starts_with("http://") => remote += 1,
            Some(src) if src.starts_with('/') || src.contains(":\\") => file += 1,
            Some(_) => other += 1,
            None => no_src += 1,
        }
    }
    let level = if blob > 0 {
        Level::Warning
    } else {
        Level::Info
    };
    log(
        sink, job_id, None, "assets", level,
        format!("[SNAPSHOT_AUDIT] clips={} blob={blob} runtime={runtime} remote={remote} file={file} other={other} no_src={no_src}",
            snapshot.clips.len()),
    );
}

/// Resolve an assets dir for hosts that do not manage their own.
pub fn default_assets_dir() -> PathBuf {
    std::env::temp_dir().join("native-export").join("assets")
}

/// Best-effort cleanup of a cancelled/failed job's partial output.
pub fn discard_partial_output(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ner_decoder::FrameProvider;
    use ner_protocol::messages::{
        AudioCodec, ColorRange, Container, ExportSettings, Quality, VideoCodec,
    };
    use ner_protocol::snapshot::{
        ExportClip, ExportSnapshot, ExportTrack, TimeRange, Transform, SNAPSHOT_VERSION,
    };
    use ner_snapshot::ProjectState;

    /// Identity transform, spelled out. `Transform::default()` is scale-0 /
    /// opacity-0 (Rust `Default` for f64, NOT the serde `default_scale` /
    /// `default_opacity` used on deserialization) — a clip built with it is
    /// invisible and exports black for reasons that look exactly like a
    /// provider defect.
    fn identity_transform() -> Transform {
        Transform {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            opacity: 1.0,
            flip_x: false,
            flip_y: false,
            anchor_x: 0.5,
            anchor_y: 0.5,
        }
    }

    fn tiny_settings(w: u32, h: u32, fps: u32) -> ExportSettings {
        ExportSettings {
            width: w,
            height: h,
            fps,
            codec: VideoCodec::H264,
            container: Container::Mp4,
            quality: Quality::Low,
            color_range: ColorRange::Full,
            audio: AudioCodec::Unknown,
        }
    }

    fn video_track() -> ExportTrack {
        ExportTrack {
            id: "v1".into(),
            track_type: "video".into(),
            group: String::new(),
            name: "V1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["c1".into()],
        }
    }

    fn audio_track() -> ExportTrack {
        ExportTrack {
            id: "a1t".into(),
            track_type: "audio".into(),
            group: String::new(),
            name: "A1".into(),
            order: 1,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["a1".into()],
        }
    }

    fn clip_with_src(
        id: &str,
        kind: &str,
        track: &str,
        src: &str,
        extra: &[(&str, &str)],
        from: f64,
        to: f64,
    ) -> ExportClip {
        let mut details = HashMap::new();
        details.insert(
            "src".to_string(),
            serde_json::Value::String(src.to_string()),
        );
        for (k, v) in extra {
            details.insert(
                (*k).to_string(),
                serde_json::Value::String((*v).to_string()),
            );
        }
        ExportClip {
            id: id.into(),
            clip_type: kind.into(),
            track_id: track.into(),
            name: id.into(),
            display: TimeRange { from, to },
            trim: TimeRange {
                from: 0.0,
                to: to - from,
            },
            transform: identity_transform(),
            details,
            applied_effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        }
    }

    fn snapshot_with_clips(
        clips: Vec<ExportClip>,
        tracks: Vec<ExportTrack>,
        total_frames: u32,
        duration_ms: f64,
        w: u32,
        h: u32,
    ) -> ExportSnapshot {
        ExportSnapshot {
            version: SNAPSHOT_VERSION,
            evaluator_version: 2,
            scene_revision: 1,
            id: "stage4".into(),
            name: "stage4".into(),
            fps: 30.0,
            width: w,
            height: h,
            duration_ms,
            start_frame: 0,
            end_frame: total_frames,
            total_frames,
            background: Default::default(),
            tracks,
            clips,
            transitions: vec![],
            keyframes_by_clip: Default::default(),
            fonts: vec![],
            global_grading: Default::default(),
        }
    }

    fn require_ffmpeg() -> String {
        ner_decoder::find_ffmpeg().unwrap_or_else(|_| {
            panic!(
                "ffmpeg is required to verify the export path end to end. \
                 A machine without ffmpeg cannot mux or validate, so a pass \
                 here would be a false green for an untested path."
            )
        })
    }

    /// STAGE 4A: an in-range source no provider can open must FAIL the job
    /// naming the source — never export transparent frames as success.
    /// Fails at the provider stage, before any frame renders (no ffmpeg needed).
    #[tokio::test]
    async fn missing_media_source_blocks_export_with_its_name() {
        let dir = std::env::temp_dir().join("ner-stage4-missing");
        std::fs::create_dir_all(&dir).unwrap();
        let snapshot = snapshot_with_clips(
            vec![clip_with_src(
                "c1",
                "video",
                "v1",
                "gone.mp4",
                &[],
                0.0,
                1000.0,
            )],
            vec![video_track()],
            2,
            66.7,
            64,
            36,
        );
        let state = ProjectState::from_snapshot(snapshot.clone()).expect("convert");
        let out = dir.join("missing-out.mp4");
        let _ = std::fs::remove_file(&out);
        let input = PipelineInput {
            job_id: "stage4-missing".into(),
            snapshot,
            state,
            settings: tiny_settings(64, 36, 30),
            assets_dir: dir.clone(),
            output_path: out.clone(),
            diagnostic: false,
        };
        let err = run_export_job(input, &crate::events::NullSink, &CancellationToken::new())
            .await
            .expect_err("unresolvable in-range source must block export");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("gone.mp4"),
            "error must name the missing source: {msg}"
        );
        assert!(
            !out.exists(),
            "a blocked export must not leave any output behind"
        );
    }

    /// STAGE 4A (negative control): an UNRESOLVABLE source entirely outside
    /// the exported range warns but does not block — it cannot appear in the
    /// output, so failing on it would hold usable exports hostage.
    #[tokio::test]
    async fn out_of_range_missing_source_does_not_block() {
        require_ffmpeg();
        let dir = std::env::temp_dir().join("ner-stage4-oor");
        std::fs::create_dir_all(&dir).unwrap();
        // Colormatte covers the whole export; the broken clip sits far outside it.
        let mut snapshot = snapshot_with_clips(
            vec![clip_with_src(
                "c1",
                "video",
                "v1",
                "gone.mp4",
                &[],
                5000.0,
                6000.0,
            )],
            vec![video_track()],
            2,
            66.7,
            64,
            36,
        );
        // Colormatte clip carrying the visible range.
        let mut details = HashMap::new();
        details.insert(
            "color".to_string(),
            serde_json::Value::String("#ff8000".to_string()),
        );
        snapshot.clips.push(ExportClip {
            id: "bg".into(),
            clip_type: "colormatte".into(),
            track_id: "v1".into(),
            name: "bg".into(),
            display: TimeRange {
                from: 0.0,
                to: 66.7,
            },
            trim: TimeRange {
                from: 0.0,
                to: 66.7,
            },
            transform: identity_transform(),
            details,
            applied_effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        });
        let state = ProjectState::from_snapshot(snapshot.clone()).expect("convert");
        let out = dir.join("oor-out.mp4");
        let _ = std::fs::remove_file(&out);
        let input = PipelineInput {
            job_id: "stage4-oor".into(),
            snapshot,
            state,
            settings: tiny_settings(64, 36, 30),
            assets_dir: dir.clone(),
            output_path: out.clone(),
            diagnostic: false,
        };
        run_export_job(input, &crate::events::NullSink, &CancellationToken::new())
            .await
            .expect("out-of-range missing source must not block");
        assert!(out.is_file(), "export must complete");
        let _ = std::fs::remove_file(&out);
    }

    fn generate_av_fixtures(dir: &Path) -> (PathBuf, PathBuf) {
        let ffmpeg = require_ffmpeg();
        let video = dir.join("stage4-video.mp4");
        let audio = dir.join("stage4-audio.wav");
        for (args, out) in [
            (
                vec![
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc=size=64x64:rate=30:duration=1",
                    "-c:v",
                    "mpeg4",
                    "-pix_fmt",
                    "yuv420p",
                ],
                &video,
            ),
            (
                vec![
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=1",
                    "-ar",
                    "44100",
                    "-ac",
                    "2",
                    "-c:a",
                    "pcm_s16le",
                ],
                &audio,
            ),
        ] {
            let status = std::process::Command::new(&ffmpeg)
                .args(&args)
                .arg(out)
                .status()
                .unwrap_or_else(|e| panic!("run ffmpeg for {}: {e}", out.display()));
            assert!(
                status.success(),
                "fixture generation failed for {}",
                out.display()
            );
        }
        (video, audio)
    }

    fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
        assert_eq!(a.len(), b.len());
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| x.abs_diff(*y) as u64)
            .sum::<u64>() as f64
            / a.len() as f64
    }

    fn mean_luma(rgba: &[u8]) -> f64 {
        assert!(!rgba.is_empty());
        rgba.chunks_exact(4)
            .map(|p| (p[0] as u64 + p[1] as u64 + p[2] as u64) / 3)
            .sum::<u64>() as f64
            / (rgba.len() / 4) as f64
    }

    /// STAGE 4 end to end: real video + real audio through the production
    /// pipeline must yield a validated file whose pixels match the source at
    /// the same timestamp — the direct regression test for provider-less
    /// (black/silent) exports reported as success.
    #[tokio::test]
    async fn media_export_contains_the_source_picture_and_sound() {
        let dir = std::env::temp_dir().join("ner-stage4-media");
        std::fs::create_dir_all(&dir).unwrap();
        let (video_src, audio_src) = generate_av_fixtures(&dir);
        let snapshot = snapshot_with_clips(
            vec![
                clip_with_src(
                    "c1",
                    "video",
                    "v1",
                    &video_src.to_string_lossy(),
                    &[],
                    0.0,
                    1000.0,
                ),
                clip_with_src(
                    "a1",
                    "audio",
                    "a1t",
                    &audio_src.to_string_lossy(),
                    &[],
                    0.0,
                    1000.0,
                ),
            ],
            vec![video_track(), audio_track()],
            30,
            1000.0,
            64,
            64,
        );
        let state = ProjectState::from_snapshot(snapshot.clone()).expect("convert");
        let out = dir.join("media-out.mp4");
        let _ = std::fs::remove_file(&out);
        let input = PipelineInput {
            job_id: "stage4-media".into(),
            snapshot,
            state,
            settings: tiny_settings(64, 64, 30),
            assets_dir: dir.clone(),
            output_path: out.clone(),
            diagnostic: false,
        };
        let summary = run_export_job(input, &crate::events::NullSink, &CancellationToken::new())
            .await
            .expect("media export must succeed");
        assert_eq!(summary.output_path, out);
        assert!(out.is_file(), "validated output must be promoted");
        // No temp siblings left behind.
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".part-"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files must not linger: {leftovers:?}"
        );

        // Exported pixels at t must match the SOURCE pixels at the same t:
        // re-encode is lossy, so bounded — not exact — but a provider-less
        // (black) export diverges by ~100 and fails loudly here.
        let t_ms = 500.0;
        let src_frame = ner_decoder::VideoProvider::open_blocking(&video_src)
            .expect("open fixture")
            .get_frame(t_ms)
            .expect("fixture frame")
            .data;
        let out_frame = ner_decoder::VideoProvider::open_blocking(&out)
            .expect("reopen export")
            .get_frame(t_ms)
            .expect("export frame")
            .data;
        let diff = mean_abs_diff(&src_frame, &out_frame);
        let luma = mean_luma(&out_frame);
        assert!(
            luma > 20.0,
            "exported frame must carry picture, not black (luma {luma:.1})"
        );
        assert!(
            diff < 40.0,
            "exported frame must match the source at the same timestamp (mean diff {diff:.1})"
        );

        // Sound: the mixed sine must have survived into the container.
        // Decoded through the general ffmpeg path: symphonia returns empty
        // data for this AAC-in-MP4 shape (pre-existing decoder gap, covered
        // by the container-level `has_audio` validation above — not papering
        // over it here with a decoder that cannot read it).
        let audio = ner_decoder::decode_audio_via_ffmpeg(&out).expect("decode export audio");
        let peak = audio.data.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
        assert!(
            peak > 0.05,
            "exported file must contain audible audio (peak {peak})"
        );
        let _ = std::fs::remove_file(&out);
    }

    /// STAGE 4B: a file that fails validation never replaces a previous good
    /// output — the temp is removed, the destination bytes are untouched.
    #[test]
    fn failed_validation_preserves_the_previous_output() {
        let dir = std::env::temp_dir().join("ner-stage4-preserve");
        std::fs::create_dir_all(&dir).unwrap();
        let final_path = dir.join("keep.mp4");
        std::fs::write(&final_path, b"previous-good-output").unwrap();
        let temp = dir.join("keep.mp4.part-x.tmp.mp4");
        std::fs::write(&temp, b"garbage").unwrap();

        let exp = crate::validate::ExportExpectation {
            width: 64,
            height: 64,
            fps: 30,
            total_ms: 1000.0,
            expect_audio: false,
        };
        // validate_export_output is async: drive it without a runtime dep.
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(crate::validate::validate_export_output(&temp, &exp));
        assert!(result.is_err(), "garbage must not validate");
        assert!(!temp.exists(), "failed temp must be removed");
        assert_eq!(
            std::fs::read(&final_path).unwrap(),
            b"previous-good-output",
            "previous output must be byte-identical"
        );
        let _ = std::fs::remove_file(&final_path);
    }

    /// Temp paths are unique per job, siblings of the final path (same
    /// filesystem → atomic rename), and never equal to it.
    #[test]
    fn temp_paths_are_job_unique_siblings() {
        let final_path = PathBuf::from("/tmp/exports/film.mp4");
        let a = crate::validate::temp_output_path(&final_path, "job-a");
        let b = crate::validate::temp_output_path(&final_path, "job-b");
        assert_ne!(a, b);
        assert_ne!(a, final_path);
        assert_eq!(a.parent(), final_path.parent());
    }

    /// G-A: output frame 0 IS timeline frame `start_frame`. A mark-in of 5s
    /// at 30fps must evaluate its first output frame at 5000ms (not 0ms) and
    /// its last output frame at `start + total − 1` frames.
    #[test]
    fn frame_time_offsets_evaluation_into_the_marked_window() {
        let start_frame = 150; // markIn 5s @30fps
        let total_frames = 60; // 2s window
        assert_eq!(frame_time_ms(start_frame, 0, 30), 5000.0);
        assert!(
            (frame_time_ms(start_frame, total_frames - 1, 30) - 6966.666666666667).abs() < 1e-4
        );
        // No marks: window starts at frame 0 — unchanged legacy behavior.
        assert_eq!(frame_time_ms(0, 0, 30), 0.0);
        assert!((frame_time_ms(0, 29, 30) - 966.6666666666666).abs() < 1e-4);
    }

    /// G-A: an offset window trims BOTH ends of the interleaved mix — no
    /// pre-mark content at the head, no post-mark-out content at the tail.
    fn window_mix(sample_rate: u32, channels: u16, count: usize) -> ner_audio::MixedAudio {
        ner_audio::MixedAudio {
            sample_rate,
            channels,
            samples: (0..count).map(|i| i as f32).collect(),
            duration_secs: count as f64 / f64::from(sample_rate.max(1)),
        }
    }

    #[test]
    fn audio_window_slice_trims_both_ends() {
        // 100 Hz mono, fps 10 → 10 samples per frame, 100 samples of timeline.
        let mixed = window_mix(100, 1, 100);
        let sliced = slice_audio_to_window(mixed, 2, 8, 10);
        assert_eq!(sliced.samples.len(), 60, "frames [2,8) = 6 frames of audio");
        assert_eq!(
            sliced.samples[0], 20.0,
            "head must start at timeline frame 2"
        );
        assert_eq!(sliced.samples[59], 79.0, "tail must end inside frame 8");
        assert_eq!(sliced.duration_secs, 0.6);
    }

    #[test]
    fn audio_window_slice_is_noop_without_mark_in() {
        let mixed = window_mix(100, 1, 100);
        let untouched = slice_audio_to_window(mixed, 0, 10, 10);
        assert_eq!(
            untouched.samples.len(),
            100,
            "tail-padded mix preserved verbatim"
        );
        assert_eq!(untouched.samples[0], 0.0);
    }

    #[test]
    fn audio_window_slice_clamps_to_the_actual_mix() {
        // Window starts past the mixed content → empty audio, no panic.
        let sliced = slice_audio_to_window(window_mix(100, 1, 100), 50, 60, 10);
        assert!(sliced.samples.is_empty());
        assert_eq!(sliced.duration_secs, 0.0);
    }
}
