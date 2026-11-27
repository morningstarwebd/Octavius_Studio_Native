//! Domain module: export.rs

use crate::*;

/// Resolves the ONLY location an export worker may write to.
///
/// The caller's path is deliberately ignored: the final destination is chosen
/// by the user in `octavius_export_save`'s native dialog and copied afterwards.
/// Keeping this as a pure function makes the "renderer cannot choose a write
/// location" invariant testable without starting a render.
pub(crate) fn export_work_output(_caller_output_path: &str, job_id: &str) -> std::path::PathBuf {
    ner_runtime::NativeDirs::standard().output_for(job_id)
}

/// Resolve a finished export artifact from a job id. The renderer supplies an
/// identifier, never a path; Rust derives the artifact location from its own
/// work root. `ExportJob.output` is deliberately not trusted here.
pub(crate) fn export_artifact_for_job(
    state: &AppState,
    job_id: &str,
) -> Result<std::path::PathBuf, String> {
    let job = state
        .export
        .lock()
        .manager
        .get(job_id)
        .cloned()
        .ok_or_else(|| format!("unknown export job: {job_id}"))?;
    if job.status != octavius_app::export_manager::ExportStatus::Done {
        return Err(format!(
            "export job {job_id} is not complete (status: {:?})",
            job.status
        ));
    }
    let artifact = export_work_output("", job_id);
    Ok(artifact)
}

/// Promote a staged artifact to a user-chosen destination.
///
/// Staging lives in `%TEMP%` and the destination can be on any filesystem, so
/// a direct copy is not atomic. Copy into a sibling temp in the destination's
/// own directory, then rename within that directory — atomic on the same
/// filesystem. Any failure removes the sibling temp and leaves the previous
/// destination file intact.
pub(crate) fn promote_export_file(
    source: &std::path::Path,
    destination: &std::path::Path,
) -> Result<(), String> {
    if !source.is_file() {
        return Err(format!("export artifact not found: {}", source.display()));
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "destination has no parent directory".to_string())?;
    if !parent.is_dir() {
        return Err(format!("destination parent is not a directory: {}", parent.display()));
    }
    let temp = octavius_format::temp_path(destination);
    std::fs::copy(source, &temp).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("could not stage export to {}: {e}", temp.display())
    })?;
    std::fs::rename(&temp, destination).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("could not promote export to {}: {e}", destination.display())
    })?;
    Ok(())
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn renderer_paths_cannot_choose_the_export_write_location() {
        let expected = ner_runtime::NativeDirs::standard().output_for("job-1");
        for hostile in [
            "C:\\Windows\\System32\\evil.mp4",
            "\\\\server\\share\\evil.mp4",
            "..\\..\\evil.mp4",
            "",
        ] {
            let actual = export_work_output(hostile, "job-1");
            assert_eq!(actual, expected, "hostile path {hostile} changed the output");
            assert!(!actual.to_string_lossy().contains("evil"));
        }
    }

    #[test]
    fn job_id_is_the_only_input_that_selects_the_output_file() {
        let a = export_work_output("ignored", "job-a");
        let b = export_work_output("ignored", "job-b");
        assert_ne!(a, b);
        assert_eq!(a.file_name(), Some(std::ffi::OsStr::new("job-a.mp4")));
    }

    #[test]
    fn artifact_resolution_requires_a_completed_job_and_ignores_recorded_path() {
        let state = AppState::new();
        assert!(export_artifact_for_job(&state, "does-not-exist").is_err());
        let id = state.export.lock().manager.submit("test-job");
        let err = export_artifact_for_job(&state, &id).unwrap_err();
        assert!(err.contains("not complete"), "{err}");

        // Even after finish records a renderer-supplied path, resolution must
        // use the Rust-owned work root.
        state
            .export
            .lock()
            .manager
            .finish(&id, "C:\\evil\\renderer-chosen.mp4");
        let artifact = export_artifact_for_job(&state, &id).expect("completed job");
        assert_eq!(artifact, export_work_output("", &id));
        assert!(!artifact.to_string_lossy().contains("evil"));
    }

    #[test]
    fn promotion_replaces_existing_destination_and_removes_sibling_temp() {
        let root = std::env::temp_dir().join(format!("octavius-export-promote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp root");
        let source = root.join("staged.mp4");
        std::fs::write(&source, b"new-video").expect("staged artifact");
        let destination = root.join("final.mp4");
        std::fs::write(&destination, b"old-video").expect("existing destination");

        promote_export_file(&source, &destination).expect("promotion");
        assert_eq!(std::fs::read(&destination).expect("final file"), b"new-video");
        let leftovers: Vec<_> = std::fs::read_dir(&root)
            .expect("read dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "no sibling temp may remain");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn failed_promotion_leaves_no_partial_destination_or_temp() {
        let root = std::env::temp_dir().join(format!("octavius-export-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp root");
        let source = root.join("staged.mp4");
        std::fs::write(&source, b"video").expect("staged artifact");
        let missing_parent = root.join("no-such-dir").join("final.mp4");
        assert!(promote_export_file(&source, &missing_parent).is_err());
        assert!(!missing_parent.exists(), "no partial destination");
        let leftovers: Vec<_> = std::fs::read_dir(&root)
            .expect("read dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "failed promotion must clean up temp");
        let _ = std::fs::remove_dir_all(&root);
    }
}

// ---------------------------------------------------------------------------
// Direct native export ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 12, with the Phase 13 JobManager queue.
//
// Renders the project straight from the engine (`Project ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ render_monitor ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢
// ner-encoder ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ ner-muxer`) into an MP4, bypassing the web export path
// entirely. Export is long-running, so it runs on a background worker and
// reports `octavius://export-progress` / `octavius://export-done`; the UI never
// blocks.
//
// The queue itself is NOT new: `octavius_app::export_manager` already owns the
// `ExportJob`/`ExportStatus` wire shape the render-queue panel renders
// (cycle-21 N13). Phase 13 only adds the queue *behaviour* there
// (submit/start/progress/cancel/finish), so the shell holds the engine's
// `ExportManager` rather than inventing a second job type.
// ---------------------------------------------------------------------------

/// Shell-side execution parameters for one queued job. `ExportJob` stays the
/// UI's row shape (name/status/progress/range); how and where to render is not
/// the panel's business, so it lives here, keyed by job id.
#[derive(Debug, Clone)]
pub struct ExportRequest {
    pub output_path: String,
    pub asset_dir: PathBuf,
    /// Explicit work-area range; `None` means use the project's in/out marks.
    pub range_in_ms: Option<f64>,
    pub range_out_ms: Option<f64>,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    /// The output format the user asked for. Resolved at the command boundary
    /// and validated there, so by the time a request is queued the pairing is
    /// known legal and the worker cannot fail on it.
    pub codec: ner_protocol::messages::VideoCodec,
    pub container: ner_protocol::messages::Container,
    pub audio_codec: ner_protocol::messages::AudioCodec,
    pub quality: ner_protocol::messages::Quality,
    pub project_override: Option<octavius_core::model::Project>,
    /// The canonical config from the export workspace. When present it is
    /// authoritative; the flat fields above remain for legacy callers.
    pub config: Option<ner_protocol::export_config::ExportConfiguration>,
}

/// The export queue: engine-owned job state + shell-owned render params, under
/// one lock so they can never drift apart.
#[derive(Debug, Default)]
pub struct ExportQueue {
    pub manager: ExportManager,
    pub requests: HashMap<String, ExportRequest>,
    /// Live pipeline cancellation tokens, so cancel works even when the job is
    /// stuck between progress callbacks (e.g. in the audio mix).
    pub cancel_tokens: HashMap<String, tokio_util::sync::CancellationToken>,
}

/// Emitted on `octavius://export-progress` as frames are encoded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportProgress {
    pub job_id: String,
    pub name: String,
    pub progress_0_1: f64,
    /// Pipeline stage (`preflighting`, `preparing`, `decoding`, `rendering`,
    /// `readback`, `encoding`, `muxing`, `finalizing`). Added for the Tauri
    /// IPC adapter so the UI can map stages without a WS `JobState` enum.
    #[serde(default)]
    pub stage: String,
    /// Frames completed (manager units). Lets the IPC adapter report the
    /// same frame counts the WS `ExportProgress` carried.
    #[serde(default)]
    pub done_frames: u32,
    /// Total frames for this job.
    #[serde(default)]
    pub total_frames: u32,
    /// Stage detail from the pipeline, or a watchdog heartbeat while a long
    /// non-frame stage (probe / audio mix / validation) is running.
    #[serde(default)]
    pub message: String,
}

/// Emitted on `octavius://export-done` when a job finishes, fails, or is
/// cancelled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDone {
    pub job_id: String,
    pub name: String,
    pub ok: bool,
    pub cancelled: bool,
    pub output: String,
    pub error: Option<String>,
}

/// Snake-case stage names for `ExportProgress.stage`, matching the WS
/// `JobState` vocabulary the UI mapper already understands.
fn stage_name(stage: ner_runtime::Stage) -> &'static str {
    match stage {
        ner_runtime::Stage::Queued => "queued",
        ner_runtime::Stage::Preflighting => "preflighting",
        ner_runtime::Stage::Preparing => "preparing",
        ner_runtime::Stage::Decoding => "decoding",
        ner_runtime::Stage::Rendering => "rendering",
        ner_runtime::Stage::Readback => "readback",
        ner_runtime::Stage::Encoding => "encoding",
        ner_runtime::Stage::Muxing => "muxing",
        ner_runtime::Stage::Finalizing => "finalizing",
    }
}

/// Bridge between `ner_runtime`'s transport-independent event sink and the
/// shell's queue + IPC events.
///
/// Terminal settlement stays in the worker below (single owner of
/// exactly-once `export-done`); `on_outcome` is intentionally a no-op so the
/// done event can never double-emit.
struct WorkerSink {
    app: tauri::AppHandle,
    job_id: String,
    job_name: String,
    cancel: tokio_util::sync::CancellationToken,
    watchdog: super::export_watchdog::ExportWatchdog,
}

impl ner_runtime::EventSink for WorkerSink {
    fn on_progress(&self, p: ner_runtime::Progress) {
        // A progress event is the liveness signal for the watchdog. Stages
        // without frame progress (provider probing, audio mix, validation)
        // get heartbeats from the watchdog, so silence means a real stall.
        self.watchdog
            .note_progress(p.frame_index, p.total_frames);
        // Relay shell cancel ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ pipeline token (checked at frame boundaries).
        // `false` from the old bool-callback is now this token.
        let cancelled = {
            let st = self.app.state::<AppState>();
            let q = st.export.lock();
            let c = q.manager.is_cancel_requested(&self.job_id);
            drop(q);
            c
        };
        if cancelled {
            self.cancel.cancel();
        }
        let progress = {
            let st = self.app.state::<AppState>();
            let mut q = st.export.lock();
            q.manager.set_progress(
                &self.job_id,
                p.frame_index.min(u32::MAX as u64) as u32,
                p.total_frames.max(1).min(u32::MAX as u64) as u32,
            );
            q.manager
                .get(&self.job_id)
                .map(|j| j.progress_0_1)
                .unwrap_or(0.0)
        };
        let _ = self.app.emit(
            "octavius://export-progress",
            ExportProgress {
                job_id: self.job_id.clone(),
                name: self.job_name.clone(),
                progress_0_1: progress,
                stage: stage_name(p.stage).to_string(),
                done_frames: p.frame_index.min(u32::MAX as u64) as u32,
                total_frames: p.total_frames.min(u32::MAX as u64) as u32,
                message: p.message,
            },
        );
    }

    fn on_log(&self, record: ner_runtime::LogRecord) {
        // Engine diagnostics stay in the Rust log stream; surface warnings+.
        if matches!(
            record.level,
            ner_runtime::Level::Warning | ner_runtime::Level::Error
        ) {
            eprintln!(
                "[export:{}:{}] {}",
                self.job_id, record.stage, record.message
            );
        }
    }

    fn on_outcome(&self, _outcome: ner_runtime::Outcome) {}
}

/// Queue a native export. Returns the job id immediately; progress arrives on
/// `octavius://export-progress` and the outcome on `octavius://export-done`.
/// Unlike Phase 12 this never rejects a second export ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it queues it behind the
/// running one. `width`/`height` of 0 use the project canvas; `asset_dir` is
/// where the audio mixer resolves clip `src` (empty = cwd).
#[tauri::command]
pub(crate) fn octavius_export_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    output_path: String,
    asset_dir: String,
    fps: u32,
    width: u32,
    height: u32,
    container: Option<String>,
    codec: Option<String>,
    audio_codec: Option<String>,
    quality: Option<String>,
    range_in_ms: Option<f64>,
    range_out_ms: Option<f64>,
    config: Option<ner_protocol::export_config::ExportConfiguration>,
) -> Result<String, String> {
    queue_native_export(
        app,
        state,
        output_path,
        asset_dir,
        fps,
        width,
        height,
        container,
        codec,
        audio_codec,
        quality,
        None,
        range_in_ms,
        range_out_ms,
        config,
    )
}

pub(crate) fn queue_native_export(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    output_path: String,
    asset_dir: String,
    fps: u32,
    width: u32,
    height: u32,
    container: Option<String>,
    codec: Option<String>,
    audio_codec: Option<String>,
    quality: Option<String>,
    project_override: Option<octavius_core::model::Project>,
    range_in_ms: Option<f64>,
    range_out_ms: Option<f64>,
    config: Option<ner_protocol::export_config::ExportConfiguration>,
) -> Result<String, String> {
    // The export target. Empty, absent or unrecognised means "what we have
    // always done": H.264 in MP4 with AAC. That keeps every existing client,
    // script and test on its current behaviour, and means a newer UI talking to
    // an older shell cannot accidentally change the output format.
    //
    // The names are the serde forms of the wire enums (`snake_case` for
    // `VideoCodec`/`AudioCodec`, `lowercase` for `Container`), so the UI and the
    // Rust rulebook cannot drift apart by spelling.
    let parse_container = |raw: &Option<String>| match raw.as_deref() {
        None | Some("") => Ok(Container::Mp4),
        Some("mp4") => Ok(Container::Mp4),
        Some("mov") => Ok(Container::Mov),
        Some("mxf") => Ok(Container::Mxf),
        Some("mkv") => Ok(Container::Mkv),
        Some("avi") => Ok(Container::Avi),
        Some("webm") => Ok(Container::Webm),
        Some("flv") => Ok(Container::Flv),
        Some("mpegts") => Ok(Container::MpegTs),
        Some("ogg") => Ok(Container::Ogg),
        Some("mpeg2") => Ok(Container::Mpeg2),
        Some("pngsequence") => Ok(Container::PngSequence),
        Some("exrsequence") => Ok(Container::ExrSequence),
        Some("dpxsequence") => Ok(Container::DpxSequence),
        Some("jpegsequence") => Ok(Container::JpegSequence),
        Some("targasequence") => Ok(Container::TargaSequence),
        // An unrecognised name is a client bug, not a format request. Refusing
        // is better than silently exporting MP4 while the user asked for
        // something else and did not notice.
        Some(other) => return Err(format!("unknown export container '{other}'")),
    };
    let parse_codec = |raw: &Option<String>| match raw.as_deref() {
        None | Some("") => Ok(VideoCodec::H264),
        Some("h264") => Ok(VideoCodec::H264),
        Some("h265") => Ok(VideoCodec::H265),
        Some("av1") => Ok(VideoCodec::Av1),
        Some("vp9") => Ok(VideoCodec::Vp9),
        Some("vp8") => Ok(VideoCodec::Vp8),
        Some("prores422") => Ok(VideoCodec::Prores422),
        Some("prores422_lt") => Ok(VideoCodec::Prores422Lt),
        Some("prores422_hq") => Ok(VideoCodec::Prores422Hq),
        Some("prores4444") => Ok(VideoCodec::Prores4444),
        Some("prores4444_xq") => Ok(VideoCodec::Prores4444Xq),
        Some("prores_raw") => Ok(VideoCodec::ProresRaw),
        Some("dnxhd") => Ok(VideoCodec::DnxHd),
        Some("dnxhr") => Ok(VideoCodec::DnxHr),
        Some("dnxhr_lb") => Ok(VideoCodec::DnxHrLb),
        Some("mpeg2") => Ok(VideoCodec::Mpeg2),
        Some("mpeg4") => Ok(VideoCodec::Mpeg4),
        Some("jpeg2000") => Ok(VideoCodec::Jpeg2000),
        Some("cineform") => Ok(VideoCodec::Cineform),
        Some("huffyuv") => Ok(VideoCodec::Huffyuv),
        Some("utvideo") => Ok(VideoCodec::Utvideo),
        Some("uncompressed") => Ok(VideoCodec::Uncompressed),
        Some("png") => Ok(VideoCodec::Png),
        Some("exr") => Ok(VideoCodec::Exr),
        Some("dpx") => Ok(VideoCodec::Dpx),
        Some("jpeg") => Ok(VideoCodec::Jpeg),
        Some("targa") => Ok(VideoCodec::Targa),
        Some(other) => return Err(format!("unknown export codec '{other}'")),
    };
    let parse_audio = |raw: &Option<String>| match raw.as_deref() {
        // `None` means "whatever the container wants", which is resolved in the
        // profile. Distinct from an explicit "no audio".
        None | Some("") => Ok(AudioCodec::Unknown),
        Some("none") => Ok(AudioCodec::None),
        Some("aac") => Ok(AudioCodec::Aac),
        Some("mp3") => Ok(AudioCodec::Mp3),
        Some("pcm") => Ok(AudioCodec::Pcm),
        Some("flac") => Ok(AudioCodec::Flac),
        Some("opus") => Ok(AudioCodec::Opus),
        Some("vorbis") => Ok(AudioCodec::Vorbis),
        Some("ac3") => Ok(AudioCodec::Ac3),
        Some("eac3") => Ok(AudioCodec::Eac3),
        Some("alac") => Ok(AudioCodec::Alac),
        Some(other) => return Err(format!("unknown export audio codec '{other}'")),
    };
    let parse_quality = |raw: &Option<String>| match raw.as_deref() {
        None | Some("") | Some("high") => Ok(Quality::High),
        Some("low") => Ok(Quality::Low),
        Some("medium") => Ok(Quality::Medium),
        Some("ultra") => Ok(Quality::Ultra),
        Some(other) => return Err(format!("unknown export quality '{other}'")),
    };

    let mut chosen_container = parse_container(&container)?;
    let mut chosen_codec = parse_codec(&codec)?;
    let mut chosen_audio = parse_audio(&audio_codec)?;
    let mut chosen_quality = parse_quality(&quality)?;
    let mut effective_fps = fps.max(1);
    let mut effective_width = width;
    let mut effective_height = height;

    // The canonical config, when supplied, is authoritative. Its flat mirror
    // above is rewritten so every downstream consumer agrees with the workspace.
    if let Some(c) = &config {
        c.validate().map_err(|e| e.to_string())?;
        chosen_container = c.container;
        chosen_codec = c.video.codec;
        chosen_audio = if c.audio.enabled {
            c.audio.codec
        } else {
            ner_protocol::messages::AudioCodec::None
        };
        chosen_quality = c.to_settings().quality;
        effective_fps = c.video.frame_rate.round().max(1.0) as u32;
        effective_width = c.video.width;
        effective_height = c.video.height;
    }

    // Honour the configured output destination; an empty one keeps Rust's
    // owned working directory and the UI's save-dialog flow.
    let output_path = if output_path.is_empty() {
        if let Some(c) = &config {
            if c.output.directory.is_empty() {
                output_path
            } else {
                let ext = ner_muxer::MuxProfile::new(
                    chosen_container,
                    chosen_codec,
                    chosen_audio,
                    chosen_quality,
                    ner_protocol::messages::ColorRange::Full,
                )
                .map(|p| p.extension().to_string())
                .unwrap_or_else(|_| "mp4".to_string());
                let stem = if c.output.filename.is_empty() {
                    "export".to_string()
                } else {
                    c.output.filename.clone()
                };
                let file = if stem.contains('.') {
                    stem
                } else {
                    format!("{stem}.{ext}")
                };
                Path::new(&c.output.directory)
                    .join(file)
                    .to_string_lossy()
                    .into_owned()
            }
        } else {
            output_path
        }
    } else {
        output_path
    };

    // Validate the pairing HERE, at the command boundary, so an impossible
    // request is refused before a single frame renders rather than after a
    // ten-minute export fails in ffmpeg.
    ner_muxer::MuxProfile::new(
        chosen_container,
        chosen_codec,
        chosen_audio,
        chosen_quality,
        ner_protocol::messages::ColorRange::Full,
    )
    .map_err(|e| e.to_string())?;

    let name = Path::new(&output_path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "export.mp4".to_string());

    let request = ExportRequest {
        output_path: output_path.clone(),
        asset_dir: if asset_dir.is_empty() {
            std::env::current_dir().unwrap_or_default()
        } else {
            PathBuf::from(&asset_dir)
        },
        range_in_ms,
        range_out_ms,
        fps: effective_fps,
        width: effective_width,
        height: effective_height,
        codec: chosen_codec,
        container: chosen_container,
        audio_codec: chosen_audio,
        quality: chosen_quality,
        project_override,
        config,
    };

    // Submit under one lock, and learn whether a worker is already draining.
    let job_id = {
        let mut q = state.export.lock();
        let id = q.manager.submit_range(&name, range_in_ms, range_out_ms);
        q.manager.set_output(&id, &output_path);
        q.requests.insert(id.clone(), request);
        id
    };
    let needs_worker = !state.export.lock().manager.has_running();

    // One worker at a time drains the FIFO (ExportManager::start_next is
    // single-flight, so even a stray second worker can't run two renders).
    if needs_worker {
        spawn_export_worker(app);
    }
    Ok(job_id)
}

/// Drain the export queue. Claims jobs one at a time; exits when the queue is
/// empty, so a worker thread is only alive while there is work to do.
fn spawn_export_worker(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        // Claim the next job and take its render params under one lock.
        let next = {
            let st = app.state::<AppState>();
            let mut q = st.export.lock();
            match q.manager.start_next() {
                Some(id) => {
                    let job = q.manager.get(&id).cloned();
                    let req = q.requests.get(&id).cloned();
                    // The project is snapshotted now, or uses historical snapshot if provided:
                    // an isolated historical export never mutates the active store.
                    let project = req
                        .as_ref()
                        .and_then(|r| r.project_override.clone())
                        .unwrap_or_else(|| st.store.lock().project.clone());
                    job.zip(req).map(|(job, req)| (job, req, project))
                }
                None => None,
            }
        };
        let Some((job, req, project)) = next else {
            break;
        };

        let job_id = job.id.clone();
        let job_name = job.name.clone();
        // The renderer never chooses where bytes are written. Every job renders
        // to the Rust-owned work root (`%TEMP%/native-export/{job_id}.mp4`);
        // `octavius_export_save` then copies it to a user-chosen destination
        // through the native save dialog. A renderer-supplied path can only
        // influence the suggested file name, never the write location.
        let output = export_work_output(&req.output_path, &job_id)
            .to_string_lossy()
            .into_owned();

        // Canonical pipeline inputs. `state` is the render source of truth
        // (full transitions via the scene bridge ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the audio-snapshot writer
        // drops them); the audio snapshot feeds the mixer + preflight audit.
        // fps/dims are unified here so `snapshot.total_frames` matches the
        // rendered frame count.
        let fps = req.fps.max(1);
        let mut state = octavius_playback::scene::project_to_state(&project);
        let mut snapshot = octavius_playback::audio_export::project_to_audio_snapshot(&project);
        let width = if req.width > 0 {
            req.width
        } else {
            state.width
        };
        let height = if req.height > 0 {
            req.height
        } else {
            state.height
        };
        // G-A: honor mark-in/mark-out exactly like the WS snapshot builder
        // (editor-ui snapshot.ts:64-68): the window defaults to
        // [0, natural end from clips] and the frame range is derived from the
        // unified fps. The runtime loop offsets evaluation time by
        // `start_frame` and the audio mix is sliced to the same window, so the
        // exported duration is the marked range, not the full project.
        let natural_end_ms = project
            .clips
            .values()
            .map(|c| c.display.to)
            .fold(0.0, f64::max)
            .round();
        let window_end_ms = if natural_end_ms > 0.0 {
            natural_end_ms
        } else {
            state.duration_ms
        };
        // An explicit work-area range from the caller wins over the project's
        // stored marks; both are clamped below so a stale mark cannot expand it.
        let start_ms = job.range_in_ms.or(project.ui.mark_in).unwrap_or(0.0);
        let end_ms = job
            .range_out_ms
            .or(project.ui.mark_out)
            .unwrap_or(window_end_ms);
        let start_ms = start_ms.max(0.0).min(window_end_ms);
        let end_ms = end_ms.max(start_ms).min(window_end_ms);
        let start_frame = ((start_ms / 1000.0) * f64::from(fps))
            .floor()
            .max(0.0)
            .min(f64::from(u32::MAX)) as u32;
        let end_frame = (((end_ms / 1000.0) * f64::from(fps))
            .ceil()
            .max(0.0)
            .min(f64::from(u32::MAX)) as u32)
        .max(start_frame);
        let total = end_frame.saturating_sub(start_frame).max(1);
        snapshot.fps = f64::from(fps);
        snapshot.start_frame = start_frame;
        snapshot.end_frame = end_frame;
        snapshot.total_frames = total;
        snapshot.width = width;
        snapshot.height = height;
        state.fps = f64::from(fps);
        let settings = ner_protocol::messages::ExportSettings {
            width,
            height,
            fps,
            // The format the user chose at the command boundary, not a
            // hardcoded H.264/MP4. This is the line that makes the choice real.
            codec: req.codec,
            container: req.container,
            audio: req.audio_codec,
            quality: req.quality,
            color_range: ner_protocol::messages::ColorRange::Full,
        };
        // Browser rotoscope mattes are staged as files before submission.
        // Build the provider from the SAME project snapshot this job claimed;
        // the pipeline validates every referenced set before rendering and
        // fails the job when staging is missing or incomplete.
        let matte_provider = {
            let st = app.state::<AppState>();
            let base = st.assets_base.lock().clone();
            crate::commands::mattes::provider_for_project(&base, &project)
        };
        let cancel = tokio_util::sync::CancellationToken::new();
        {
            let st = app.state::<AppState>();
            let mut q = st.export.lock();
            q.cancel_tokens.insert(job_id.clone(), cancel.clone());
        }
        let watchdog = super::export_watchdog::ExportWatchdog::new();
        watchdog.spawn(
            app.clone(),
            job_id.clone(),
            job_name.clone(),
            output.clone(),
            cancel.clone(),
        );
        let sink = WorkerSink {
            app: app.clone(),
            job_id: job_id.clone(),
            job_name: job_name.clone(),
            cancel: cancel.clone(),
            watchdog: watchdog.clone(),
        };
        // The worker thread owns the queue; the pipeline owns execution.
        // `block_on` enters Tauri's runtime without blocking IPC handling.
        let summary = match matte_provider {
            Ok(matte_provider) => {
                let input = ner_runtime::PipelineInput {
                    job_id: job_id.clone(),
                    snapshot,
                    state,
                    settings,
                    config: req.config.clone(),
                    assets_dir: req.asset_dir.clone(),
                    output_path: PathBuf::from(&output),
                    diagnostic: false,
                    matte_provider,
                };
                tauri::async_runtime::block_on(ner_runtime::run_export_job(
                    input, &sink, &cancel,
                ))
            }
            Err(message) => Err(ner_runtime::ExportError::MissingMatteStaging(message)),
        };

        // Settle the job and emit exactly one terminal event.
        let st = app.state::<AppState>();
        let mut q = st.export.lock();
        let cancelled = q.manager.is_cancel_requested(&job_id);
        q.requests.remove(&job_id);
        q.cancel_tokens.remove(&job_id);
        let done = match summary {
            Ok(s) => {
                let path = s.output_path.to_string_lossy().to_string();
                q.manager.finish(&job_id, &path);
                ExportDone {
                    output: path,
                    ok: true,
                    cancelled: false,
                    error: None,
                    job_id: job_id.clone(),
                    name: job_name.clone(),
                }
            }
            Err(err) => {
                let msg = format!("{err:#}");
                // Never remove the final path here. The pipeline renders and
                // validates into a job-unique temp and only promotes it after
                // it passes (with a backup-swap that restores the previous
                // file on failure). Deleting `output` on an error/cancel
                // destroys the last good export the user still had.
                if cancelled {
                    q.manager.cancel(&job_id);
                } else {
                    q.manager.fail(&job_id, &msg);
                }
                ExportDone {
                    output: output.clone(),
                    ok: false,
                    cancelled,
                    error: Some(msg),
                    job_id: job_id.clone(),
                    name: job_name.clone(),
                }
            }
        };
        drop(q);
        // The watchdog may already have declared this job stalled and emitted
        // the terminal event. Claim the same flag here so a late worker result
        // can never produce a second `export-done`.
        if !watchdog
            .done_emitted
            .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            let _ = app.emit("octavius://export-done", done);
        }
    });
}

/// Capabilities of the actual pinned FFmpeg build. The workspace uses this to
/// filter containers, codecs, audio, quality scales and hardware encoders —
/// nothing here is a hardcoded menu.
#[tauri::command]
pub(crate) fn octavius_export_capabilities(
) -> Result<ner_muxer::capabilities::CapabilitiesSnapshot, String> {
    ner_muxer::capabilities::snapshot().map_err(|e| e.to_string())
}

/// Ask a queued or running export to stop. A queued job never starts; a running
/// one stops at the next frame boundary.
#[tauri::command]
pub(crate) fn octavius_export_cancel(state: State<'_, AppState>, job_id: String) -> bool {
    let (accepted, token) = {
        let mut q = state.export.lock();
        let accepted = q.manager.request_cancel(&job_id);
        (accepted, q.cancel_tokens.get(&job_id).cloned())
    };
    // Cancel the pipeline directly: a job stuck in the audio mix or mux wait
    // produces no progress callback, so flag-only cancellation never reached it.
    if let Some(token) = token {
        token.cancel();
    }
    accepted
}

/// All export jobs, oldest first (render-queue panel rows).
#[tauri::command]
pub(crate) fn octavius_export_status(state: State<'_, AppState>) -> Vec<ExportJob> {
    state.export.lock().manager.jobs().to_vec()
}

/// Drop finished/failed/cancelled rows from the queue panel.
#[tauri::command]
pub(crate) fn octavius_export_clear(state: State<'_, AppState>) {
    state.export.lock().manager.clear_finished();
}

/// Copy a finished export to a location the user picks.
///
/// The pipeline writes to Rust-owned storage (`%TEMP%/native-export/…`), which
/// the webview cannot fetch: the asset protocol answers 403 for any path
/// outside its configured scope, and widening that scope to the whole temp
/// directory would expose every transient file. A native save dialog is the
/// honest boundary — the user chooses the destination, Rust does the copy, and
/// the UI never has to load the temp file at all.
///
/// `Ok(None)` means the dialog was cancelled; nothing is written.
#[tauri::command]
pub(crate) fn octavius_export_save(
    state: State<'_, AppState>,
    job_id: String,
    suggested_name: String,
) -> Result<Option<String>, String> {
    // The renderer supplies only a job id. Rust resolves the artifact inside
    // its own work root; a renderer-chosen path cannot redirect the source.
    let source = export_artifact_for_job(&state, &job_id)?;
    if !source.is_file() {
        return Err(format!("export artifact not found: {}", source.display()));
    }
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_ascii_lowercase();
    let file_name = if suggested_name.trim().is_empty() {
        format!("export.{extension}")
    } else {
        suggested_name
    };
    let Some(destination) = rfd::FileDialog::new()
        .set_title("Save exported video")
        .set_file_name(&file_name)
        .add_filter("Video", &[extension.as_str()])
        .save_file()
    else {
        return Ok(None);
    };
    promote_export_file(&source, &destination)?;
    Ok(Some(destination.display().to_string()))
}

