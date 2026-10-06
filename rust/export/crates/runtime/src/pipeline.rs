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

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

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
    let mut providers = HashMap::new();
    let (mut provider_ok, mut provider_fail) = (0u32, 0u32);
    for clip in &project.clips {
        if clip.clip_type == ner_snapshot::ClipType::Audio {
            continue;
        }
        if let Some(src) = clip.details.get("src").and_then(|s| s.as_str()) {
            if !providers.contains_key(src) {
                match asset_store.get_provider(src).await {
                    Ok(p) => {
                        providers.insert(src.to_string(), p);
                        provider_ok += 1;
                    }
                    Err(e) => {
                        provider_fail += 1;
                        log(
                            sink,
                            &job_id,
                            None,
                            "assets",
                            Level::Warning,
                            format!("provider failed for {src}: {e}"),
                        );
                    }
                }
            }
        }
    }
    log(
        sink,
        &job_id,
        None,
        "diagnostic",
        Level::Info,
        format!("[VERIFY-2] Providers: {provider_ok} created, {provider_fail} failed"),
    );
    crate::export_diag::log_asset_validation(&job_id, &snapshot, &providers).await;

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
        let time_ms = (frame_idx as f64 / fps as f64) * 1000.0;
        let ctx = FrameContext {
            frame_index: frame_idx,
            time_ms,
            fps: fps as f64,
            width: settings.width,
            height: settings.height,
            cancel_token: EvalCancellationToken::new(),
            measurer: Some(font_store.clone()),
        };
        let evaluated = eval_engine.evaluate(&project, &ctx);
        if crate::export_diag::diag_enabled() && (frame_idx == 0 || frame_idx % 15 == 0) {
            let diag_graph = pipeline.graph_for(&evaluated);
            crate::export_diag::log_typography_property_trace(
                &job_id,
                frame_idx,
                &project,
                &evaluated,
                &diag_graph,
            )
            .await;
        }
        let rendered = pipeline
            .render_frame(&evaluated, &providers)
            .map_err(|source| ExportError::Render {
                frame: frame_idx,
                source,
            })?;
        encoder
            .encode_frame(&rendered.rgba, frame_idx)
            .map_err(|e| ExportError::Render {
                frame: frame_idx,
                source: anyhow::anyhow!("{e}"),
            })?;
    }

    // ── Mux ─────────────────────────────────────────────────────────────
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
    let frames = encoder.take_frames();
    // The profile is resolved from the caller's `ExportSettings`, so the
    // container and codec the user actually asked for are the ones used. The
    // illegal-pairing sentence surfaces as a Mux error naming both sides,
    // rather than an ffmpeg stderr dump at the very end of a long render.
    let muxer = Mp4Muxer::new(settings.width, settings.height, fps)
        .try_with_settings(&settings)
        .map_err(|e| ExportError::Mux(MuxError::Backend(e.to_string())))?;
    tracing::info!("[EXPORT] encoding to {}", muxer.profile().describe());
    muxer
        .mux(
            &frames,
            Some(&mixed_audio.samples),
            mixed_audio.sample_rate,
            mixed_audio.channels,
            &output_str,
            Some(cancel),
        )
        .map_err(|e| ExportError::Mux(MuxError::Backend(e.to_string())))?;

    let output_size = std::fs::metadata(&output_path)
        .map(|m| m.len())
        .unwrap_or(0);
    if output_size <= 1000 {
        return Err(ExportError::Mux(MuxError::MissingOutput(format!(
            "{output_str} (size {output_size})"
        ))));
    }
    log(
        sink,
        &job_id,
        None,
        "diagnostic",
        Level::Info,
        format!(
            "[VERIFY-4-PASS] frames={} size={output_size} path={output_str}",
            frames.len()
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
        frame_count: frames.len() as u64,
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
