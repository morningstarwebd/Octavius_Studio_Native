//! Native export — in-process, streaming, SAME engine as preview.
//!
//! ```text
//! Rust Evaluation → Rust Renderer → FFmpeg Encoder → Muxer → Output File
//! ```
//!
//! No localhost server, no HTTP, no WebSocket, no browser, no JavaScript.
//! The frame loop below mirrors `crates/runtime/src/job.rs` exactly
//! (same providers, same backend analysis, same font store, same
//! EvaluationEngine + RenderPipeline, same AudioMixer) so preview and
//! export cannot drift (Rule D).

use octavius_core::model::EditorProject;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportPreset {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub video_codec: String,
    pub audio_codec: String,
    pub quality: String,
    pub container: String,
    /// `-threads 1` on x264: repeated exports produce identical bytes.
    #[serde(default)]
    pub deterministic: bool,
}

impl ExportPreset {
    pub fn h264_1080p() -> Self {
        Self {
            name: "H.264 1080p".to_string(),
            width: 1920,
            height: 1080,
            fps: 30.0,
            video_codec: "h264".to_string(),
            audio_codec: "aac".to_string(),
            quality: "high".to_string(),
            container: "mp4".to_string(),
            deterministic: false,
        }
    }
    pub fn h264_720p() -> Self {
        Self {
            name: "H.264 720p".to_string(),
            width: 1280,
            height: 720,
            fps: 30.0,
            video_codec: "h264".to_string(),
            audio_codec: "aac".to_string(),
            quality: "high".to_string(),
            container: "mp4".to_string(),
            deterministic: false,
        }
    }
    pub fn prores_4444() -> Self {
        Self {
            name: "ProRes 4444".to_string(),
            width: 1920,
            height: 1080,
            fps: 30.0,
            video_codec: "prores".to_string(),
            audio_codec: "pcm".to_string(),
            quality: "ultra".to_string(),
            container: "mov".to_string(),
            deterministic: false,
        }
    }
    /// Small deterministic preset used by the parity/determinism harnesses.
    pub fn test_deterministic(width: u32, height: u32, fps: f64) -> Self {
        Self {
            name: "Test (deterministic)".to_string(),
            width,
            height,
            fps,
            video_codec: "h264".to_string(),
            audio_codec: "aac".to_string(),
            quality: "medium".to_string(),
            container: "mp4".to_string(),
            deterministic: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportJob {
    pub id: String,
    pub preset: ExportPreset,
    pub output_path: PathBuf,
    pub project: EditorProject,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportProgress {
    pub job_id: String,
    pub stage: String,
    pub percent: f32,
    pub frame_index: Option<u64>,
    pub total_frames: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ExportResult {
    pub output_path: PathBuf,
    pub frames: u64,
    pub duration_ms: f64,
    pub backend: String,
}

/// Shared resources the export and preview need — one place, same types.
pub struct ExportRuntimeConfig {
    pub assets_dir: PathBuf,
    pub font_cache_dir: PathBuf,
}

pub struct ExportManager {
    cancel: Arc<AtomicBool>,
}

impl ExportManager {
    pub fn new() -> Self {
        Self { cancel: Arc::new(AtomicBool::new(false)) }
    }

    /// Construct with a caller-owned cancellation flag (render-queue workers
    /// keep the flag so the UI can cancel an in-flight export).
    pub fn with_cancel(cancel: Arc<AtomicBool>) -> Self {
        Self { cancel }
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    fn reset_cancel(&self) {
        self.cancel.store(false, Ordering::SeqCst);
    }

    /// Run export synchronously (call from a worker thread — the render queue
    /// does this for the UI). Progress is streamed via `on_progress`.
    pub fn run<F>(
        &self,
        job: ExportJob,
        cfg: &ExportRuntimeConfig,
        mut on_progress: F,
    ) -> anyhow::Result<ExportResult>
    where
        F: FnMut(&ExportProgress),
    {
        self.reset_cancel();
        let started = std::time::Instant::now();
        let cancelled = || self.cancel.load(Ordering::SeqCst);

        let mut report = |stage: &str, pct: f32, frame: Option<u64>, total: Option<u64>, msg: &str| {
            on_progress(&ExportProgress {
                job_id: job.id.clone(),
                stage: stage.to_string(),
                percent: pct,
                frame_index: frame,
                total_frames: total,
                message: msg.to_string(),
            });
        };

        if cancelled() {
            anyhow::bail!("cancelled");
        }
        report("preparing", 0.0, None, None, "Preparing project");

        // Engine-facing snapshot (asset:// → runtime://), version-validated.
        let snapshot = crate::snapshot_bridge::engine_snapshot(&job.project);

        report("preflight", 3.0, None, None, "Preflight validation");
        // The same validation the WS export runs: snapshot must be structurally
        // valid (this also rejects unknown clip types — never silent drops).
        let report_validation = ner_snapshot::validate::validate_snapshot(&snapshot);
        if !report_validation.valid {
            anyhow::bail!(
                "project failed validation: {}",
                report_validation
                    .structural_errors
                    .iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }

        let fps = if job.preset.fps > 0.0 { job.preset.fps } else { 30.0 };
        let duration_ms = snapshot.duration_ms.max(0.0);
        let total_frames =
            ((duration_ms / 1000.0) * fps).ceil().max(1.0) as u64;

        let project_state = ner_snapshot::process_snapshot(snapshot.clone())?;

        // ── tokio runtime for async provider init (same as export job) ──
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;

        report("decoding", 8.0, None, Some(total_frames), "Opening media");
        let mut asset_store = ner_decoder::AssetStore::new(cfg.assets_dir.clone());
        asset_store.preload_paths(&snapshot);
        let mut providers = std::collections::HashMap::new();
        for clip in &project_state.clips {
            if matches!(clip.clip_type, ner_snapshot::ClipType::Audio) {
                continue;
            }
            if let Some(src) = clip.details.get("src").and_then(|v| v.as_str()) {
                if src.is_empty() || providers.contains_key(src) {
                    continue;
                }
                match rt.block_on(asset_store.get_provider(src)) {
                    Ok(p) => {
                        providers.insert(src.to_string(), p);
                    }
                    Err(e) => {
                        tracing::warn!("[EXPORT] provider failed for {src}: {e}");
                    }
                }
            }
        }

        // Fonts — shared builder, same cache dir as preview (Rule D parity).
        let used = ner_renderer::fonts::used_families_for(&project_state.clips);
        let font_store = Arc::new(ner_renderer::fonts::build_font_store(
            &project_state.fonts,
            &used,
            &cfg.font_cache_dir,
        ));

        // Backend selection — identical analyzer to the WS export.
        let gpu_registry = ner_preflight::CapabilityRegistry::gpu_supported();
        let cpu_registry = ner_preflight::CapabilityRegistry::cpu_supported();
        let cap_report =
            ner_preflight::analyze_project_requirements(&snapshot, &gpu_registry, &cpu_registry);
        let prefer = match cap_report.preferred_backend() {
            Some("cpu") => Some(ner_renderer::Backend::Cpu),
            _ => None,
        };

        report("rendering", 12.0, Some(0), Some(total_frames), "Rendering timeline");
        let mut pipeline = rt
            .block_on(ner_renderer::RenderPipeline::with_backend(
                job.preset.width,
                job.preset.height,
                prefer,
            ))
            .with_font_store(font_store.clone());
        let backend = if pipeline.has_gpu() { "GPU" } else { "CPU" }.to_string();

        // Audio — the same mixer the WS export calls.
        report("audio", 14.0, None, None, "Mixing audio");
        let mixer = ner_audio::AudioMixer::new(48000, 2);
        let audio = mixer
            .render_audio(&snapshot, &cfg.assets_dir)
            .map(|m| (m.samples, m.sample_rate, m.channels))
            .unwrap_or_else(|e| {
                tracing::warn!("[EXPORT] audio mix failed: {e} — silent export");
                (Vec::new(), 48000u32, 2u16)
            });

        if cancelled() {
            anyhow::bail!("cancelled");
        }

        // ── Streaming encode: evaluation → renderer → ffmpeg ────────────
        let muxer = ner_muxer::Mp4Muxer::new(job.preset.width, job.preset.height, fps as u32);
        let mut stream = if job.preset.video_codec == "prores" {
            // ProRes goes through the in-memory path (bake use-case is short);
            // frames are held only when the codec is prores.
            None
        } else {
            Some(muxer.begin_stream(Some((&audio.0, audio.1, audio.2)), &job.output_path.to_string_lossy(), job.preset.deterministic)?)
        };

        let eval = ner_evaluation::EvaluationEngine::new();
        let mut frames_written: u64 = 0;
        let mut prores_frames: Vec<ner_encoder::EncodedChunk> = Vec::new();

        for frame_idx in 0..total_frames {
            if frame_idx % 10 == 0 && cancelled() {
                if let Some(s) = stream.take() {
                    s.abort();
                }
                anyhow::bail!("cancelled");
            }
            // SAME shared frame implementation as the preview path (Rule D).
            let rendered_rgba = match octavius_playback::engine::evaluate_and_render(
                &project_state,
                &mut pipeline,
                &providers,
                &font_store,
                &eval,
                fps,
                job.preset.width,
                job.preset.height,
                frame_idx,
            ) {
                Ok(rgba) => rgba,
                Err(e) => {
                    if let Some(s) = stream.take() {
                        s.abort();
                    }
                    anyhow::bail!("render failed on frame {frame_idx}: {e}");
                }
            };
            let rw = job.preset.width;
            let rh = job.preset.height;
            match stream.as_mut() {
                Some(s) => {
                    if let Err(e) = s.write_frame(&rendered_rgba) {
                        let s = stream.take().unwrap();
                        s.abort();
                        anyhow::bail!("encode failed on frame {frame_idx}: {e}");
                    }
                }
                None => {
                    prores_frames.push(ner_encoder::EncodedChunk {
                        rgba: rendered_rgba,
                        width: rw,
                        height: rh,
                        pts: frame_idx,
                    });
                }
            }
            frames_written += 1;

            if frame_idx % 5 == 0 || frame_idx == total_frames - 1 {
                let pct = 15.0 + (frame_idx as f32 / total_frames as f32) * 80.0;
                report(
                    "rendering",
                    pct,
                    Some(frame_idx),
                    Some(total_frames),
                    &format!("Frame {frame_idx}/{total_frames} ({backend})"),
                );
            }
        }

        report("finalizing", 96.0, Some(total_frames), Some(total_frames), "Finalizing container");
        let output = match stream {
            Some(s) => s.finish()?,
            None => {
                if job.preset.video_codec == "prores" {
                    muxer.mux_prores(&prores_frames, &job.output_path.to_string_lossy(), None)?;
                    job.output_path.clone()
                } else {
                    muxer.mux(
                        &prores_frames,
                        if audio.0.is_empty() { None } else { Some(&audio.0) },
                        audio.1,
                        audio.2,
                        &job.output_path.to_string_lossy(),
                        None,
                    )?;
                    job.output_path.clone()
                }
            }
        };

        let result = ExportResult {
            output_path: output,
            frames: frames_written,
            duration_ms,
            backend,
        };
        report(
            "completed",
            100.0,
            Some(total_frames),
            Some(total_frames),
            &format!("Exported {} frames in {:.1}s", result.frames, started.elapsed().as_secs_f64()),
        );
        Ok(result)
    }
}

impl Default for ExportManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Verify a produced file with `ffprobe` (used by tests and the UI success
/// path — a real-media validation, not a size check).
pub fn probe_output(path: &Path) -> anyhow::Result<(f64, f64, u32, u32, bool)> {
    let ffprobe = ner_muxer::find_ffprobe()?;
    let out = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()?;
    anyhow::ensure!(out.status.success(), "ffprobe failed on {}", path.display());
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let duration: f64 = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = 0f64;
    let mut has_audio = false;
    if let Some(streams) = json["streams"].as_array() {
        for s in streams {
            match s["codec_type"].as_str() {
                Some("video") => {
                    width = s["width"].as_u64().unwrap_or(0) as u32;
                    height = s["height"].as_u64().unwrap_or(0) as u32;
                    fps = s["avg_frame_rate"]
                        .as_str()
                        .and_then(|r| {
                            let (n, d) = r.split_once('/')?;
                            let n: f64 = n.parse().ok()?;
                            let d: f64 = d.parse().ok()?;
                            if d > 0.0 { Some(n / d) } else { None }
                        })
                        .unwrap_or(30.0);
                }
                Some("audio") => has_audio = true,
                _ => {}
            }
        }
    }
    anyhow::ensure!(width > 0 && height > 0, "no video stream in output");
    Ok((duration, fps, width, height, has_audio))
}
