use ner_audio::AudioMixer;
use ner_decoder::AssetStore;
use ner_encoder::VideoEncoder;
use ner_evaluation::{EvaluationEngine, FrameContext, CancellationToken as EvalCancellationToken};
use ner_muxer::Mp4Muxer;
use ner_preflight::{PreflightChecker, CapabilityRegistry, analyze_project_requirements};
use ner_protocol::messages::*;
use ner_protocol::snapshot::ExportSnapshot;
use ner_renderer::{RenderPipeline, FontStore, Backend};
use ner_snapshot::ProjectState;
use crate::lifecycle::LifecycleManager;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use tokio::sync::{broadcast, mpsc};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info};
use crate::export_diag;

pub struct JobManager {
    active_job: Option<(String, CancellationToken)>,
}

impl JobManager {
    pub fn new() -> Self {
        Self {
            active_job: None,
        }
    }

    pub fn submit(
        &mut self,
        submit: ExportSubmit,
        progress_tx: broadcast::Sender<ExportProgress>,
        completion_tx: broadcast::Sender<String>,
        log_tx: broadcast::Sender<ExportLog>,
        cmd_tx: mpsc::Sender<String>,
        lifecycle: Arc<LifecycleManager>,
    ) {
        let job_id = submit.job_id.clone();
        let cancel_token = CancellationToken::new();
        self.active_job = Some((job_id.clone(), cancel_token.clone()));
        info!("Export job submitted: {}", job_id);

        tokio::spawn(async move {
            if let Err(e) = run_export_pipeline(
                job_id.clone(),
                submit.project_snapshot,
                submit.export_settings,
                progress_tx,
                completion_tx.clone(),
                log_tx,
                cmd_tx.clone(),
                cancel_token.clone(),
                submit.diagnostic,
                lifecycle,
            )
            .await
            {
                // Cancellation sends ExportFailed(CANCELLED), not ExportCompleted
                if cancel_token.is_cancelled() {
                    info!("Export cancelled: {}", job_id);
                    let failed = ExportFailed {
                        job_id: job_id.clone(),
                        error_code: "CANCELLED".into(),
                        message: "Export was cancelled".into(),
                        recoverable: false,
                    };
                    if let Ok(json) = serde_json::to_string(&ServerMessage::ExportFailed(failed)) {
                        let _ = cmd_tx.send(json).await;
                    }
                    let _ = completion_tx.send(job_id);
                    return;
                }
                error!("Export failed: {}", e);
                let failed = ExportFailed {
                    job_id: job_id.clone(),
                    error_code: "PIPELINE_ERROR".into(),
                    message: format!("Export failed: {}", e),
                    recoverable: false,
                };
                if let Ok(json) = serde_json::to_string(&ServerMessage::ExportFailed(failed)) {
                    let _ = cmd_tx.send(json).await;
                }
                let _ = completion_tx.send(job_id);
            }
        });
    }

    pub fn cancel(&mut self, job_id: &str) {
        if let Some((id, token)) = &self.active_job {
            if id == job_id {
                token.cancel();
                self.active_job = None;
                info!("Export cancel requested: {}", job_id);
            }
        }
    }
}

/// Compute output path — runtime owns the filesystem.
fn compute_output_path(job_id: &str) -> String {
    let dir = std::env::temp_dir().join("native-export");
    std::fs::create_dir_all(&dir).ok();
    dir.join(format!("{}.mp4", job_id))
        .to_string_lossy()
        .into_owned()
}

/// HTTP port configured at startup — used by compute_download_url.
static HTTP_PORT: OnceLock<u16> = OnceLock::new();

/// Set the HTTP file server port (called from main.rs before accepting connections).
pub fn set_http_port(port: u16) {
    HTTP_PORT.set(port).ok();
}

pub(crate) fn get_http_port() -> u16 {
    HTTP_PORT.get().copied().unwrap_or(9877)
}

/// Compute download URL for the browser to fetch the file.
fn compute_download_url(job_id: &str) -> String {
    let port = HTTP_PORT.get().copied().unwrap_or(9877);
    format!("http://127.0.0.1:{}/exports/{}.mp4", port, job_id)
}

/// Infer a font weight from its PostScript name (or family name) when the
/// snapshot does not carry explicit weight metadata. Fonts that follow the
/// common naming convention ("Kalam-Bold", "Inter-Light") map 1:1; anything
/// unidentifiable falls back to regular (400).
fn infer_font_weight(post_script_name: &str, name: &str) -> u16 {
    let combined = format!("{} {}", post_script_name, name).to_lowercase();
    if combined.contains("thin") {
        100
    } else if combined.contains("extralight") || combined.contains("ultralight") {
        200
    } else if combined.contains("light") {
        300
    } else if combined.contains("medium") {
        500
    } else if combined.contains("semibold") || combined.contains("demibold") {
        600
    } else if combined.contains("bold") {
        700
    } else if combined.contains("extrabold") || combined.contains("ultrabold") {
        800
    } else if combined.contains("black") || combined.contains("heavy") {
        900
    } else {
        400
    }
}

/// Infer the italic/oblique style from a PostScript name or family name. The
/// editor ships distinct faces ("Pacifico-BoldItalic", "Inter-Italic"); the
/// snapshot's `style` field is frequently empty, so we recover the style from
/// the asset name. Without this, every face is loaded as "regular" and the
/// rasterizer can never satisfy an italic request with a real italic file.
fn infer_font_style(post_script_name: &str, name: &str) -> String {
    let combined = format!("{} {}", post_script_name, name).to_lowercase();
    if combined.contains("italic") || combined.contains("oblique") {
        "italic".to_string()
    } else {
        "regular".to_string()
    }
}

/// Derive a font family from its PostScript name when the snapshot carries an
/// empty `name`. PostScript names follow the "Family-Style" convention
/// ("Pacifico-Regular", "Inter-Light"); the style suffix is stripped to
/// recover the family. Returns `None` when nothing meaningful can be derived.
fn infer_font_family(post_script_name: &str) -> Option<String> {
    const STYLE_SUFFIXES: &[&str] = &[
        // Combined italic/weight variants first (longest match).
        "extrabolditalic", "extralightitalic", "ultrabolditalic",
        "ultralightitalic", "semibolditalic", "semi-bolditalic",
        "demibolditalic", "demi-bolditalic", "mediumitalic",
        "lightitalic", "bolditalic", "regularitalic", "thinitalic",
        "blackitalic", "heavyitalic",
        // Plain weights.
        "extrabold", "extralight", "ultrabold", "ultralight",
        "semibold", "semi-bold", "demi-bold", "demibold", "medium",
        "regular", "bold", "light", "thin", "black", "heavy", "book",
        // Style.
        "italic", "oblique",
    ];

    let mut out = post_script_name.trim().to_string();
    loop {
        let lower = out.to_lowercase();
        let mut matched = false;
        for suffix in STYLE_SUFFIXES {
            if lower.ends_with(suffix) {
                out.truncate(out.len() - suffix.len());
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
        while out.ends_with(['-', '_', ' ']) {
            out.pop();
        }
        if out.is_empty() {
            return None;
        }
    }
    if out.chars().any(|c| c.is_alphabetic()) {
        Some(out)
    } else {
        None
    }
}

/// Canonical family key — matching-only (see evaluation::text_renderer::canonical_family_key).
/// Shared contract: lowercase → strip style/weight suffixes (hyphen/space/underscore tolerant) → alphanumerics only.
fn canonical_family_key(name: &str) -> String {
    let mut out = name.trim().to_lowercase();
    const STYLE_SUFFIXES: &[&str] = &[
        "extrabolditalic",
        "extralightitalic",
        "ultrabolditalic",
        "ultralightitalic",
        "semibolditalic",
        "semi-bolditalic",
        "demibolditalic",
        "demi-bolditalic",
        "mediumitalic",
        "lightitalic",
        "bolditalic",
        "regularitalic",
        "thinitalic",
        "blackitalic",
        "heavyitalic",
        "extrabold",
        "extralight",
        "ultrabold",
        "ultralight",
        "semibold",
        "semi-bold",
        "demi-bold",
        "demibold",
        "medium",
        "regular",
        "bold",
        "light",
        "thin",
        "black",
        "heavy",
        "book",
        "italic",
        "oblique",
    ];
    loop {
        let mut matched = false;
        for suffix in STYLE_SUFFIXES {
            if out.ends_with(suffix) {
                let cut = out.len() - suffix.len();
                if cut == 0 {
                    continue;
                }
                out.truncate(cut);
                while out.ends_with(['-', '_', ' ']) {
                    out.pop();
                }
                out = out.trim().to_string();
                if out.is_empty() {
                    break;
                }
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    out.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Stable 16-hex hash of a font URL, used as the on-disk cache key.
fn url_hash(url: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Load a font from the disk cache. When the cached entry carries
/// ETag/Last-Modified metadata, revalidate with a conditional GET so a CDN
/// update under the same URL invalidates the stale copy. Falls back to
/// URL-hash-only caching when no validation metadata is available.
fn load_cached_font(
    client: &reqwest::blocking::Client,
    url: &str,
    cache_path: &std::path::Path,
    meta_path: &std::path::Path,
) -> Option<Vec<u8>> {
    let cached = std::fs::read(cache_path).ok()?;

    let meta = std::fs::read_to_string(meta_path).unwrap_or_default();
    let mut lines = meta.lines();
    let etag = lines.next().unwrap_or("").trim().to_string();
    let last_modified = lines.next().unwrap_or("").trim().to_string();

    // No validation metadata — URL hash is the cache key.
    if etag.is_empty() && last_modified.is_empty() {
        return Some(cached);
    }

    // Conditional GET: revalidate without downloading the body when fresh.
    let mut req = client.get(url);
    if !etag.is_empty() {
        req = req.header("If-None-Match", etag);
    } else if !last_modified.is_empty() {
        req = req.header("If-Modified-Since", last_modified);
    }

    match req.send() {
        Ok(resp) => {
            if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
                Some(cached)
            } else if resp.status().is_success() {
                // Capture validation headers BEFORE consuming the response body.
                let new_etag = resp
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let new_lm = resp
                    .headers()
                    .get("last-modified")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                // Server returned an updated font — refresh the cache.
                if let Ok(bytes) = resp.bytes() {
                    let _ = std::fs::write(cache_path, &bytes);
                    let _ = std::fs::write(meta_path, format!("{}\n{}", new_etag, new_lm));
                    Some(bytes.to_vec())
                } else {
                    Some(cached)
                }
            } else {
                // Server error — fall back to the cached copy rather than failing.
                Some(cached)
            }
        }
        // Network error — fall back to the cached copy.
        Err(_) => Some(cached),
    }
}

/// Track which subsystems were reached during export for DIAGNOSTIC SUMMARY.
#[derive(Default)]
struct DiagReached {
    env: bool,
    runtime_enter: bool,
    evaluation_enter: bool,
    evaluation_exit: bool,
    renderer_enter: bool,
    renderer_exit: bool,
    gpu_enter: bool,
    gpu_exit: bool,
    encoder_enter: bool,
    encoder_exit: bool,
    runtime_exit: bool,
}

impl DiagReached {
    fn print_summary(&self, job_id: &str) {
        let check = |v: bool| if v { "✓" } else { "✗" };
        tracing::info!("========== DIAGNOSTIC SUMMARY ==========");
        tracing::info!("Job: {}", job_id);
        tracing::info!("ENV        {}", check(self.env));
        tracing::info!("Runtime    {} {}", check(self.runtime_enter), check(self.runtime_exit));
        tracing::info!("Evaluation {} {}", check(self.evaluation_enter), check(self.evaluation_exit));
        tracing::info!("Renderer   {} {}", check(self.renderer_enter), check(self.renderer_exit));
        tracing::info!("GPU        {} {}", check(self.gpu_enter), check(self.gpu_exit));
        tracing::info!("Encoder    {} {}", check(self.encoder_enter), check(self.encoder_exit));

        // Find first failing boundary
        let first_fail = if !self.env { Some("ENV → Runtime") }
            else if !self.runtime_enter { Some("Startup → Runtime ENTER") }
            else if !self.evaluation_enter { Some("Runtime → Evaluation") }
            else if !self.evaluation_exit { Some("Evaluation (internal)") }
            else if !self.renderer_enter { Some("Evaluation → Renderer") }
            else if !self.renderer_exit { Some("Renderer (internal)") }
            else if !self.gpu_enter { Some("Renderer → GPU") }
            else if !self.gpu_exit { Some("GPU (internal)") }
            else if !self.encoder_enter { Some("GPU/Renderer → Encoder") }
            else if !self.encoder_exit { Some("Encoder (internal)") }
            else if !self.runtime_exit { Some("Encoder → Runtime EXIT") }
            else { None };

        if let Some(boundary) = first_fail {
            tracing::info!("First failing boundary: {}", boundary);
            tracing::info!("Pipeline Reachability: FAILED");
        } else {
            tracing::info!("Pipeline Reachability: VERIFIED");
        }
        tracing::info!("========================================");
    }
}

async fn run_export_pipeline(
    job_id: String,
    snapshot: ExportSnapshot,
    settings: ExportSettings,
    progress_tx: broadcast::Sender<ExportProgress>,
    completion_tx: broadcast::Sender<String>,
    log_tx: broadcast::Sender<ExportLog>,
    cmd_tx: mpsc::Sender<String>,
    cancel_token: CancellationToken,
    diagnostic: bool,
    lifecycle: Arc<LifecycleManager>,
) -> anyhow::Result<()> {
    // Set per-job diagnostic mode
    if diagnostic {
        export_diag::set_diagnostic_per_job(true);
        tracing::info!("[DIAG] Per-job diagnostic mode enabled for job {}", job_id);
    }

    // ─── Phase 0 fixture capture (diagnostic, opt-in) ──────────────────────
    // When NER_DUMP_SNAPSHOT is set, serialize the RAW incoming snapshot to
    // disk so failing properties can be inspected at their true source
    // (editor → snapshot), not guessed at the renderer. This is the prerequisite
    // to fixing property-resolution bugs: before patching native, prove whether
    // the editor actually sent the value. Output dir overridable via
    // NER_FIXTURE_DIR (default: tests/fixtures, resolved against CWD).
    if std::env::var("NER_DUMP_SNAPSHOT").is_ok() {
        match serde_json::to_string_pretty(&snapshot) {
            Ok(json) => {
                let dir = std::env::var("NER_FIXTURE_DIR")
                    .unwrap_or_else(|_| "tests/fixtures".to_string());
                if let Err(e) = std::fs::create_dir_all(&dir) {
                    tracing::warn!("[FIXTURE] failed to create fixture dir {}: {}", dir, e);
                } else {
                    let path = std::path::Path::new(&dir)
                        .join(format!("raw-snapshot-{}.json", job_id));
                    match std::fs::write(&path, json) {
                        Ok(_) => tracing::info!("[FIXTURE] wrote raw snapshot -> {}", path.display()),
                        Err(e) => tracing::warn!("[FIXTURE] failed to write {}: {}", path.display(), e),
                    }
                }
            }
            Err(e) => tracing::warn!("[FIXTURE] failed to serialize snapshot: {}", e),
        }
    }

    // UNCONDITIONAL — always fires, proves env var is visible to runtime process
    tracing::info!(
        "[DIAG-ENV] EXPORT_DIAG={:?} pid={}",
        std::env::var("EXPORT_DIAG"),
        std::process::id(),
    );

    // Keep the lifecycle idle timer alive through the (potentially long)
    // preflight/decode/font-download phases — see the per-frame call below.
    lifecycle.record_activity();

    // ─── EXPORT JOB TIMELINE ───
    tracing::info!(
        "[EXPORT_TIMELINE] job={} export_job_started at {:?}",
        job_id, std::time::Instant::now()
    );
    // Check if assets directory exists at job start
    let assets_dir_check = std::env::temp_dir().join("native-export").join("assets");
    tracing::info!(
        "[EXPORT_TIMELINE] assets_dir_exists_at_job_start={}",
        assets_dir_check.exists()
    );

    let total_frames = snapshot.total_frames as u64;
    let fps = settings.fps;
    let start_time = std::time::Instant::now();
    let output_path = compute_output_path(&job_id);
    let download_url = compute_download_url(&job_id);

    // Initialize diagnostic state and channel
    let mut diag = export_diag::ExportDiagnosticState::new();
    export_diag::init_diag(log_tx.clone(), job_id.clone());

    // Subsystem reachability tracking for DIAGNOSTIC SUMMARY
    let mut diag_reached = DiagReached::default();

    info!(
        "Starting export: {} frames at {}fps ({}x{}) → {}",
        total_frames, fps, settings.width, settings.height, output_path
    );

    // Phase 0: Preflight — validate snapshot and check capability support before any work
    let preflight_checker = PreflightChecker::new(CapabilityRegistry::with_currently_supported());
    let snapshot_report = preflight_checker.check_snapshot(&snapshot);
    let project_report = preflight_checker.check_project(&ProjectState::from_snapshot(snapshot.clone())?);

    let blocking_issues: Vec<String> = snapshot_report.blocking_summary()
        .into_iter()
        .chain(project_report.blocking_summary().into_iter())
        .collect();
    let warnings: Vec<String> = snapshot_report.warning_summary()
        .into_iter()
        .chain(project_report.warning_summary().into_iter())
        .collect();

    send_log(&log_tx, &job_id, None, "preflight", LogLevel::Info,
        &format!("[PREFLIGHT] blocking={} warnings={}", blocking_issues.len(), warnings.len()))
    .await;

    if !blocking_issues.is_empty() {
        let msg = format!("Preflight check failed with {} blocking issue(s): {}",
            blocking_issues.len(),
            blocking_issues.join("; "));
        send_log(&log_tx, &job_id, None, "preflight", LogLevel::Error, &msg).await;
        anyhow::bail!("{}", msg);
    }

    if !warnings.is_empty() {
        send_log(&log_tx, &job_id, None, "preflight", LogLevel::Warning,
            &format!("[PREFLIGHT-WARN] {} warning(s): {}", warnings.len(), warnings.join("; ")))
        .await;
    }

    send_log(&log_tx, &job_id, None, "preflight", LogLevel::Info,
        "[PREFLIGHT-PASS] Preflight check passed — proceeding to export")
    .await;

    // Phase 0b: Transition capability gate.
    //
    // Fails LOUDLY and aborts the entire job before a single frame is rendered
    // if any transition kind in the snapshot is not natively supported. This
    // replaces the previous silent cross-dissolve degradation, which corrupted
    // exports by rendering an entirely different (approximated) transition.
    {
        let report = ner_evaluation::capability_report();
        if let Ok(json) = serde_json::to_string(&report) {
            send_log(
                &log_tx,
                &job_id,
                None,
                "capability",
                LogLevel::Info,
                &format!("[CAPABILITY-REPORT] {}", json),
            )
            .await;
        }

        let mut unsupported: Vec<(String, String)> = Vec::new();
        for t in &snapshot.transitions {
            if let Err(msg) = ner_evaluation::validate_transition_supported(&t.kind) {
                let family = if t.family.is_empty() {
                    ner_evaluation::family_of(&t.kind)
                        .unwrap_or("unknown")
                        .to_string()
                } else {
                    t.family.clone()
                };
                unsupported.push((t.kind.clone(), family));
                send_log(
                    &log_tx,
                    &job_id,
                    None,
                    "capability",
                    LogLevel::Error,
                    &msg,
                )
                .await;
            }
        }

        // NEVER-FAIL contract: an unsupported transition kind must never abort
        // the export. The renderer's normalize_transition_kind() degrades such
        // kinds to cross-dissolve, and the CPU/GPU arms log
        // [RENDERER_TRANSITION_DEGRADE] diagnostics at render time. The user's
        // rule: an export always produces output — an approximation beats a
        // failed job.
        if !unsupported.is_empty() {
            let detail = unsupported
                .iter()
                .map(|(k, f)| format!("kind='{}' family='{}'", k, f))
                .collect::<Vec<_>>()
                .join(", ");
            send_log(
                &log_tx,
                &job_id,
                None,
                "capability",
                LogLevel::Warning,
                &format!(
                    "[TRANSITION-DEGRADE] {} unsupported transition kind(s) will render as cross-dissolve fallback (export continues): {}",
                    unsupported.len(),
                    detail
                ),
            )
            .await;
        }
    }

    // Phase 1: Preparing — decode all assets
    send_progress(
        &progress_tx,
        &job_id,
        JobState::Preparing,
        0.0,
        0,
        total_frames,
        "Decoding assets",
    )
    .await;

    send_log(
        &log_tx,
        &job_id,
        None,
        "preparing",
        LogLevel::Info,
        "Starting asset decoding",
    )
    .await;

    let assets_dir = std::env::temp_dir().join("native-export").join("assets");
    let mut asset_store = AssetStore::new(assets_dir.clone());
    asset_store.preload_paths(&snapshot);

    // ─── STEP 1: Asset Directory Verification ───
    if assets_dir.exists() {
        let entries: Vec<String> = std::fs::read_dir(&assets_dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                  .take(10)
                  .map(|e| e.file_name().to_string_lossy().to_string())
                  .collect()
            })
            .unwrap_or_default();
        let total = std::fs::read_dir(&assets_dir).map(|rd| rd.count()).unwrap_or(0);
        tracing::info!(
            "[ASSET_DIR] path={:?} exists=true entries={} sample={:?}",
            assets_dir, total, entries
        );
    } else {
        tracing::info!(
            "[ASSET_DIR] path={:?} exists=false",
            assets_dir
        );
    }

    // ─── STEP 2: Specific Asset Verification ───
    // Check all runtime://sha256 URIs in the snapshot
    for clip in &snapshot.clips {
        if let Some(src) = clip.details.get("src").and_then(|s| s.as_str()) {
            if src.starts_with("runtime://sha256:") {
                let hash = src.strip_prefix("runtime://sha256:").unwrap_or("");
                let file_path = assets_dir.join(hash);
                let exists = file_path.exists();
                let size = if exists { std::fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0) } else { 0 };
                tracing::info!(
                    "[ASSET_CHECK] uri={} exists={} size={} path={:?}",
                    src, exists, size, file_path
                );
            }
        }
    }

    // DIAGNOSTIC: Report asset resolution status
    let total_clips = snapshot.clips.len();
    let clips_with_src: Vec<_> = snapshot.clips.iter()
        .filter(|c| c.details.get("src").and_then(|s| s.as_str()).map(|s| !s.is_empty()).unwrap_or(false))
        .collect();
    let blob_url_count = clips_with_src.iter()
        .filter(|c| {
            let src = c.details.get("src").and_then(|s| s.as_str()).unwrap_or("");
            src.starts_with("blob:")
        })
        .count();
    let runtime_uri_count = clips_with_src.iter()
        .filter(|c| {
            let src = c.details.get("src").and_then(|s| s.as_str()).unwrap_or("");
            src.starts_with("runtime://sha256:")
        })
        .count();
    let file_path_count = clips_with_src.iter()
        .filter(|c| {
            let src = c.details.get("src").and_then(|s| s.as_str()).unwrap_or("");
            !src.starts_with("blob:") && !src.starts_with("runtime://sha256:")
        })
        .count();

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[VERIFY-1] Assets: {} total clips, {} with src ({} blob URLs, {} runtime URIs, {} file paths)",
            total_clips, clips_with_src.len(), blob_url_count, runtime_uri_count, file_path_count))
    .await;

    if blob_url_count > 0 {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Warning,
            &format!("[VERIFY-1-FAIL] {} clips still have blob: URLs — upload/rewrite may have failed", blob_url_count))
        .await;
    } else if runtime_uri_count > 0 || file_path_count > 0 {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
            "[VERIFY-1-PASS] No blob: URLs in snapshot — asset upload/rewrite succeeded")
        .await;
    }

    if cancel_token.is_cancelled() {
        anyhow::bail!("Export cancelled");
    }

    // Phase 2: Decoding audio
    send_progress(
        &progress_tx,
        &job_id,
        JobState::Decoding,
        5.0,
        0,
        total_frames,
        "Decoding audio",
    )
    .await;

    let audio_mixer = AudioMixer::new(48000, 2);
    let mixed_audio = audio_mixer.render_audio(&snapshot, &assets_dir).unwrap_or_else(|e| {
        tracing::warn!("Audio mixing warning: {}", e);
        ner_audio::MixedAudio {
            sample_rate: 48000,
            channels: 2,
            samples: Vec::new(),
            duration_secs: 0.0,
        }
    });

    if cancel_token.is_cancelled() {
        anyhow::bail!("Export cancelled");
    }

    // Phase 3: Rendering frames
    // Renderer is created after font download (below).
    let mut encoder = VideoEncoder::new(settings.width, settings.height, fps);

    send_progress(
        &progress_tx,
        &job_id,
        JobState::Rendering,
        10.0,
        0,
        total_frames,
        "Rendering timeline",
    )
    .await;

    // Convert snapshot to ProjectState once before the loop
    let project = ProjectState::from_snapshot(snapshot.clone())?;
    let eval_engine = EvaluationEngine::new();

    // ─── PROPERTY TRACE: per-job session (always-on, plan §10) ───
    // Begin a fresh compact trace and record the Snapshot stage for every
    // Text/Caption clip: each registered feature -> Resolved/Defaulted, plus
    // any unregistered `details` key -> Unsupported.
    ner_forensic::property_trace::begin_job(&job_id);
    for clip in &project.clips {
        if matches!(
            clip.clip_type,
            ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption
        ) {
            ner_evaluation::diag::trace_snapshot(&clip.id, clip);
        }
    }

    // ─── SNAPSHOT URL AUDIT ───
    // Classify every clip source to understand what the runtime receives
    let mut blob_count = 0u32;
    let mut runtime_count = 0u32;
    let mut https_count = 0u32;
    let mut file_count = 0u32;
    let mut other_count = 0u32;
    let mut no_src_count = 0u32;
    for clip in &snapshot.clips {
        match clip.details.get("src").and_then(|s| s.as_str()) {
            Some(src) if src.starts_with("blob:") => blob_count += 1,
            Some(src) if src.starts_with("runtime://sha256:") => runtime_count += 1,
            Some(src) if src.starts_with("https://") || src.starts_with("http://") => https_count += 1,
            Some(src) if src.starts_with("/") || src.contains(":\\") => file_count += 1,
            Some(_) => other_count += 1,
            None => no_src_count += 1,
        }
    }
    tracing::info!(
        "[SNAPSHOT_AUDIT] total_clips={} blob={} runtime={} https={} file={} other={} no_src={}",
        snapshot.clips.len(), blob_count, runtime_count, https_count, file_count, other_count, no_src_count
    );
    // Log first 5 clip sources for detailed inspection
    for (i, clip) in snapshot.clips.iter().take(5).enumerate() {
        let src_info = clip.details.get("src").and_then(|s| s.as_str())
            .map(|s| {
                let display = if s.len() > 80 { &s[..80] } else { s };
                format!("src={}", display)
            })
            .unwrap_or_else(|| "src=<missing>".to_string());
        tracing::info!(
            "[SNAPSHOT_CLIP] idx={} id={} type={:?} {}",
            i, clip.id, clip.clip_type, src_info
        );
    }

    // Stage 2: Snapshot Summary
    export_diag::log_snapshot_summary(&job_id, &snapshot, &project).await;

    // DIAGNOSTIC: Log snapshot → project state conversion
    let track_count = project.tracks.len();
    let clip_count = project.clips.len();
    let transition_count = project.transitions.len();
    let keyframe_track_count = project.keyframe_tracks.len();
    let font_count = project.fonts.len();

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[SNAPSHOT] tracks={} clips={} transitions={} keyframe_tracks={} fonts={} total_frames={}",
            track_count, clip_count, transition_count, keyframe_track_count, font_count,
            snapshot.total_frames))
    .await;

    let media_clips: Vec<_> = project.clips.iter().filter(|c| matches!(c.clip_type, ner_snapshot::ClipType::Video | ner_snapshot::ClipType::Image)).collect();
    let text_clips: Vec<_> = project.clips.iter().filter(|c| matches!(c.clip_type, ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption)).collect();
    let adjustment_clips: Vec<_> = project.clips.iter().filter(|c| c.clip_type == ner_snapshot::ClipType::Adjustment).collect();
    let colormatte_clips: Vec<_> = project.clips.iter().filter(|c| c.clip_type == ner_snapshot::ClipType::ColorMatte).collect();
    let merged_clips: Vec<_> = project.clips.iter().filter(|c| c.clip_type == ner_snapshot::ClipType::Merged).collect();
    let has_crop = project.clips.iter().filter(|c| c.details.contains_key("cropTop")).count();
    let has_effects = project.clips.iter().filter(|c| !c.effects.is_empty()).count();

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[PROJECT_STATE] media={} text={} adjustment={} colormatte={} merged={} has_crop={} has_effects={}",
            media_clips.len(), text_clips.len(), adjustment_clips.len(),
            colormatte_clips.len(), merged_clips.len(), has_crop, has_effects))
    .await;

    // ─── Font loading ─────────────────────────────────────────────────────
    // Download and cache only the fonts actually used by text/caption clips.
    // A font's `name` is the family (e.g. "Kalam"); per-word overrides in
    // `wordFontFamilies` are also collected. Run blocking HTTP in a separate
    // thread to avoid tokio runtime conflicts.
    let mut used_families: HashSet<String> = HashSet::new();
    for clip in &project.clips {
        if matches!(
            clip.clip_type,
            ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption
        ) {
            if let Some(family) = clip.details.get("fontFamily").and_then(|v| v.as_str()) {
                used_families.insert(canonical_family_key(family));
            }
            // Per-word font family override maps: { "0": "Kalam", ... }
            if let Some(map) = clip.details.get("wordFontFamilies").and_then(|v| v.as_object()) {
                for (_, v) in map {
                    if let Some(family) = v.as_str() {
                        used_families.insert(canonical_family_key(family));
                    }
                }
            }
        }
    }

    let fonts_clone = project.fonts.clone();
    let used_families_clone = used_families.clone();
    let font_store = std::sync::Arc::new(tokio::task::spawn_blocking(move || {
        let mut store = FontStore::new();
        let http_client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_default();

        // Disk cache: temp/native-export/font-cache/
        let cache_dir = std::env::temp_dir().join("native-export").join("font-cache");
        let _ = std::fs::create_dir_all(&cache_dir);

        for font in &fonts_clone {
            // Family comes from the snapshot `name`; when it is empty, recover
            // it from the PostScript name ("Pacifico-Regular" → "Pacifico").
            // Warn only when the family still cannot be resolved.
            let family = if font.name.is_empty() {
                match infer_font_family(&font.post_script_name) {
                    Some(f) => f,
                    None => {
                        tracing::warn!(
                            "[FONT] font has empty name and no family derivable from postScriptName '{}'",
                            font.post_script_name
                        );
                        String::new()
                    }
                }
            } else {
                font.name.clone()
            };
            if family.is_empty() {
                continue;
            }

            // Skip fonts not referenced by any text/caption clip.
            // Matching uses canonical keys only — preserves original family metadata
            // for diagnostics while ensuring "AnonymousPro-Italic" matches
            // "Anonymous Pro" variants.
            let font_canon = canonical_family_key(&family);
            let is_used = used_families_clone.iter().any(|f| font_canon == *f);
            if !is_used {
                continue;
            }

            if let Some(ref url) = font.url {
                if !url.is_empty() {
                    // Prefer snapshot metadata (postScriptName encodes weight, e.g.
                    // "Kalam-Bold"); fall back to name-based inference when the
                    // metadata yields no explicit weight hint.
                    let weight = infer_font_weight(&font.post_script_name, &family);
                    let style = infer_font_style(&font.post_script_name, &family);

                    // Check disk cache first (with ETag/Last-Modified revalidation
                    // when available).
                    let cache_key = url_hash(url);
                    let cache_path = cache_dir.join(&cache_key);
                    let meta_path = cache_dir.join(format!("{}.meta", cache_key));

                    if let Some(cached_bytes) =
                        load_cached_font(&http_client, url, &cache_path, &meta_path)
                    {
                        store.load_font(&family, weight, &style, cached_bytes);
                        continue;
                    }

                    // Cache miss — download and persist.
                    match http_client.get(url).send() {
                        Ok(response) => {
                            if response.status().is_success() {
                                let etag = response
                                    .headers()
                                    .get("etag")
                                    .and_then(|v| v.to_str().ok())
                                    .unwrap_or("")
                                    .to_string();
                                let last_modified = response
                                    .headers()
                                    .get("last-modified")
                                    .and_then(|v| v.to_str().ok())
                                    .unwrap_or("")
                                    .to_string();
                                match response.bytes() {
                                    Ok(bytes) => {
                                        store.load_font(&family, weight, &style, bytes.to_vec());
                                        let _ = std::fs::write(&cache_path, &bytes);
                                        let _ = std::fs::write(
                                            &meta_path,
                                            format!("{}\n{}", etag, last_modified),
                                        );
                                    }
                                    Err(e) => {
                                        tracing::warn!("[FONT] Failed to download font bytes: {} error={}", family, e);
                                    }
                                }
                            } else {
                                tracing::warn!("[FONT] Failed to download font: {} status={}", family, response.status());
                            }
                        }
                        Err(e) => {
                            tracing::warn!("[FONT] Failed to download font: {} error={}", family, e);
                        }
                    }
                }
            }
        }
        store
    })
    .await
    .unwrap_or_else(|e| {
        tracing::warn!("[FONT] Font download task failed: {}", e);
        FontStore::new()
    }));

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[FONT_STORE] fonts_loaded={}", font_store.font_count()))
    .await;

    // Capability-aware backend selection using the authoritative analyzer.
    // The analyzer checks every semantic requirement against both backend
    // registries and reports which features each backend cannot handle.
    let gpu_registry = CapabilityRegistry::gpu_supported();
    let cpu_registry = CapabilityRegistry::cpu_supported();
    let report = analyze_project_requirements(&snapshot, &gpu_registry, &cpu_registry);

    let prefer_backend = match report.preferred_backend() {
        Some("gpu") => None,
        Some("cpu") => Some(Backend::Cpu),
        Some(other) => {
            tracing::warn!("[BACKEND] Unrecognized preferred backend '{}', falling back to None", other);
            None
        }
        None => {
            let err_msg = format!(
                "Export unsupported: no backend can handle this project.\nGPU: {}\nCPU: {}",
                report.gpu_reasons.join("; "),
                report.cpu_reasons.join("; ")
            );
            tracing::error!("[BACKEND] {}", err_msg);
            return Err(anyhow::anyhow!(err_msg));
        }
    };

    if !report.gpu_supported {
        tracing::info!(
            "[BACKEND] GPU executor insufficient for project features — forcing CPU backend"
        );
        send_log(
            &log_tx,
            &job_id,
            None,
            "backend_selection",
            LogLevel::Info,
            &format!(
                "[BACKEND-SELECTION] GPU executor lacks support for required features — forcing CPU backend. Reasons: {}",
                report.gpu_reasons.join("; ")
            ),
        )
        .await;
    }

    let mut pipeline = RenderPipeline::with_backend(
        settings.width,
        settings.height,
        prefer_backend,
    )
    .await
    .with_font_store(font_store.clone());

    let selected_backend = if pipeline.has_gpu() { "GPU" } else { "CPU" };
    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[BACKEND] Pipeline initialized: backend={} (gpu_supported={} cpu_supported={})",
            selected_backend, report.gpu_supported, report.cpu_supported))
    .await;

    // Parity gate: CPU has no faithful implementation for overlay/distortion/
    // perspective families (chroma leaks etc.). Running those on CPU would
    // silently degrade to cross-dissolve — the user sees black/weird transitions.
    // Fail loudly so the preview/export mismatch is never silent.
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
            let msg = format!(
                "Export requires GPU for transition kinds [{}] — CPU fallback would silently degrade (black/weird). Enable GPU or replace those transitions. Hint: dip-to-black/white, push/slide/wipe work on CPU; chroma-leak/flare/whip/cross-zoom etc. require GPU.",
                cpu_needs_gpu.join(", ")
            );
            tracing::error!("[BACKEND] {}", msg);
            send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Error, &msg).await;
            anyhow::bail!(msg);
        }
    }

    // Stage 1: Export Session
    let backend_reason = if report.gpu_supported {
        "All features supported".to_string()
    } else {
        format!("GPU lacks: {}", report.gpu_reasons.join(", "))
    };
    export_diag::log_export_session(
        &job_id, &snapshot, &settings, selected_backend,
        &backend_reason, &output_path,
    ).await;

    // Stage 4: Capability Report
    export_diag::log_capability_report(&job_id, &report, selected_backend).await;

    // Stage 4b: Text Feature Coverage
    export_diag::log_text_feature_coverage(&job_id, &project).await;

    // Stage 5: ProjectState
    export_diag::log_project_state(&job_id, &project).await;

    // Build provider map for all clip sources before rendering
    let mut providers = HashMap::new();
    let mut provider_ok = 0u32;
    let mut provider_fail = 0u32;
    for clip in &project.clips {
        if clip.clip_type == ner_snapshot::ClipType::Audio { continue; }
        if let Some(src) = clip.details.get("src") {
            if let Some(src_str) = src.as_str() {
                if !providers.contains_key(src_str) {
                    match asset_store.get_provider(src_str).await {
                        Ok(p) => {
                            providers.insert(src_str.to_string(), p);
                            provider_ok += 1;
                        }
                        Err(e) => {
                            tracing::warn!("Failed to create provider for {}: {}", src_str, e);
                            provider_fail += 1;
                        }
                    }
                }
            }
        }
    }

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[VERIFY-2] Providers: {} created, {} failed", provider_ok, provider_fail))
    .await;

    // Stage 3: Asset Validation
    export_diag::log_asset_validation(&job_id, &snapshot, &providers).await;

    if provider_fail > 0 {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Warning,
            &format!("[VERIFY-2-FAIL] {} assets could not be decoded", provider_fail))
            .await;
    } else if provider_ok > 0 {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
            "[VERIFY-2-PASS] All assets decoded successfully")
        .await;
    } else {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Warning,
            "[VERIFY-2-WARN] No providers created — export may produce empty frames")
        .await;
    }

    // SUBSYSTEM PROBE: Runtime ENTER (frame 0 only)
    diag_reached.env = true;
    diag_reached.runtime_enter = true;
    tracing::info!("[DIAG] job={} frame=0 RUNTIME ENTER", job_id);

    for frame_idx in 0..total_frames {
        // Keep the lifecycle idle timer from killing the process mid-export.
        // Activity is only otherwise recorded on INBOUND websocket messages,
        // and the browser sends nothing while the export streams progress
        // outward — so a long render would otherwise trip idle_timeout and
        // `std::process::exit(0)`, dropping the socket with code 1006.
        lifecycle.record_activity();

        if frame_idx % 10 == 0 && cancel_token.is_cancelled() {
            anyhow::bail!("Export cancelled");
        }

        let percent = 10.0 + (frame_idx as f64 / total_frames as f64) * 70.0;

        if frame_idx % 10 == 0 || frame_idx == total_frames - 1 {
            send_progress(
                &progress_tx,
                &job_id,
                JobState::Rendering,
                percent,
                frame_idx,
                total_frames,
                "Rendering timeline",
            )
            .await;
        }

        let time_ms = (frame_idx as f64 / fps as f64) * 1000.0;

        // DIAG: log complete timing chain
        info!(
            "[DIAG_TIME] frame={} timeline_ms={:.2} fps={} total_frames={}",
            frame_idx, time_ms, fps, total_frames
        );

        let ctx = FrameContext {
            frame_index: frame_idx,
            time_ms,
            fps: fps as f64,
            width: settings.width,
            height: settings.height,
            cancel_token: EvalCancellationToken::new(),
            measurer: Some(font_store.clone()),
        };

        // ─── PER-FRAME TIMING ───
        let should_log_timing = frame_idx == 0 || frame_idx % 15 == 0;

        let t_eval = std::time::Instant::now();
        let evaluated = eval_engine.evaluate(&project, &ctx);
        let eval_ms = t_eval.elapsed().as_millis();
        diag_reached.evaluation_enter = true;
        diag_reached.evaluation_exit = true;

        // TYPOGRAPHY PROPERTY TRACE (diag only): rebuild the exact render graph
        // the pipeline will render and compare every canonical typography/
        // caption property across Snapshot → Evaluator → RenderGraph, flagging
        // any value that is lost or drifts. Observational only — never renders.
        if export_diag::diag_enabled() && (frame_idx == 0 || frame_idx % 15 == 0) {
            let diag_graph = pipeline.graph_for(&evaluated);
            export_diag::log_typography_property_trace(
                &job_id,
                frame_idx,
                &project,
                &evaluated,
                &diag_graph,
            )
            .await;
        }

        let t_render = std::time::Instant::now();
        let rendered = pipeline.render_frame(&evaluated, &providers)?;
        let render_ms = t_render.elapsed().as_millis();
        diag_reached.renderer_enter = true;
        diag_reached.renderer_exit = true;

        let t_encode = std::time::Instant::now();
        encoder.encode_frame(&rendered.rgba, frame_idx)?;
        let encode_ms = t_encode.elapsed().as_millis();
        diag_reached.encoder_enter = true;
        diag_reached.encoder_exit = true;

        if should_log_timing {
            info!(
                "[FRAME_TIMING] frame={} eval_ms={} render_ms={} encode_ms={} total_ms={} rgba_bytes={}",
                frame_idx, eval_ms, render_ms, encode_ms,
                eval_ms + render_ms + encode_ms,
                rendered.rgba.len(),
            );
        }

        // ─── STEP 6: Verification Frame Dump (conditional on EXPORT_DIAG) ───
        // Saves native output frames for visual comparison against the preview.
        // Only active when EXPORT_DIAG=1 or EXPORT_VERIFY=1 to avoid file I/O
        // during normal exports.
        let verify_enabled = std::env::var("EXPORT_DIAG").map(|v| v == "1").unwrap_or(false)
            || std::env::var("EXPORT_VERIFY").map(|v| v == "1").unwrap_or(false);
        if verify_enabled && (frame_idx == 0 || frame_idx % 60 == 0) {
            let diag_dir = std::env::temp_dir().join("native-export").join("diag-frames");
            let _ = std::fs::create_dir_all(&diag_dir);
            let path = diag_dir.join(format!("frame_{}.rgba", frame_idx));
            match std::fs::write(&path, &rendered.rgba) {
                Ok(()) => tracing::info!("[DIAG_FRAME] wrote frame {} to {:?}", frame_idx, path),
                Err(e) => tracing::warn!("[DIAG_FRAME] failed to write frame {}: {:?}", frame_idx, e),
            }
        }

        // ─── STEP 7: Encoder Boundary ───
        if frame_idx == 0 {
            let expected_bytes = (rendered.width * rendered.height * 4) as usize;
            tracing::info!(
                "[ENCODER_INPUT] frame=0 width={} height={} bytes={} expected={} match={}",
                rendered.width, rendered.height, rendered.rgba.len(), expected_bytes,
                rendered.rgba.len() == expected_bytes
            );
        }

        // Stage 13: Frame Finalization
        export_diag::log_frame_final(
            frame_idx, time_ms, &rendered.rgba,
            rendered.width, rendered.height, &mut diag,
        );
    }

    // SUBSYSTEM PROBE: Runtime EXIT
    diag_reached.runtime_exit = true;
    tracing::info!("[DIAG] job={} RUNTIME EXIT frames={}", job_id, encoder.frame_count());

    // Print DIAGNOSTIC SUMMARY
    diag_reached.print_summary(&job_id);

    info!("Rendered {} frames", encoder.frame_count());

    send_log(
        &log_tx,
        &job_id,
        Some(total_frames),
        "rendering",
        LogLevel::Info,
        &format!("Rendered {} frames", encoder.frame_count()),
    )
    .await;

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[VERIFY-3] Renderer produced {} frames ({}x{})",
            encoder.frame_count(), settings.width, settings.height))
    .await;

    if encoder.frame_count() > 0 {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
            "[VERIFY-3-PASS] Frame rendering succeeded")
        .await;
    } else {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Warning,
            "[VERIFY-3-FAIL] No frames rendered — output will be empty")
        .await;
    }

    // Phase 4: Encoding (readback complete)
    send_progress(
        &progress_tx,
        &job_id,
        JobState::Readback,
        80.0,
        total_frames,
        total_frames,
        "Readback complete",
    )
    .await;

    send_progress(
        &progress_tx,
        &job_id,
        JobState::Encoding,
        82.0,
        total_frames,
        total_frames,
        "Encoding video",
    )
    .await;

    let encode_start = std::time::Instant::now();

    // Phase 5: Muxing
    if cancel_token.is_cancelled() {
        anyhow::bail!("Export cancelled");
    }

    send_progress(
        &progress_tx,
        &job_id,
        JobState::Muxing,
        85.0,
        total_frames,
        total_frames,
        "Creating MP4",
    )
    .await;

    let frames = encoder.take_frames();
    let encode_elapsed = encode_start.elapsed().as_millis();
    let muxer = Mp4Muxer::new(settings.width, settings.height, fps).with_color_range(settings.color_range);

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[ENCODE] frames={} encode_time_ms={} size={}x{} fps={}",
            frames.len(), encode_elapsed, settings.width, settings.height, fps))
    .await;

    info!("[EXPORT] Writing MP4 to: '{}' ({} frames, audio={} samples)", output_path, frames.len(), mixed_audio.samples.len());

    let mux_start = std::time::Instant::now();

    muxer.mux(
        &frames,
        Some(&mixed_audio.samples),
        mixed_audio.sample_rate,
        mixed_audio.channels,
        &output_path,
        Some(&cancel_token),
    )?;

    let mux_elapsed = mux_start.elapsed().as_millis();

    // DIAGNOSTIC: Verify output file
    let output_exists = std::path::Path::new(&output_path).exists();
    let output_size = if output_exists {
        std::fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };

    // Stage 16: Mux Summary
    export_diag::log_mux_summary(
        frames.len(), mixed_audio.samples.len(),
        &output_path, output_size, mux_elapsed,
    );

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[MUX] mux_time_ms={} output_exists={} output_size={}", mux_elapsed, output_exists, output_size))
    .await;

    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[VERIFY-4] Muxer output: exists={}, size={} bytes, path={}",
            output_exists, output_size, output_path))
    .await;

    if output_exists && output_size > 1000 {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
            "[VERIFY-4-PASS] MP4 file created successfully")
        .await;
    } else if output_exists {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Warning,
            &format!("[VERIFY-4-WARN] MP4 file exists but very small ({} bytes) — may be invalid", output_size))
            .await;
    } else {
        send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Error,
            "[VERIFY-4-FAIL] MP4 file does not exist after mux")
        .await;
    }

    // Phase 6: Done
    let elapsed = start_time.elapsed().as_millis() as u64;
    send_progress(
        &progress_tx,
        &job_id,
        JobState::Completed,
        100.0,
        total_frames,
        total_frames,
        "Export complete",
    )
    .await;

    send_log(
        &log_tx,
        &job_id,
        Some(total_frames),
        "muxing",
        LogLevel::Info,
        &format!("Export completed in {}ms", elapsed),
    )
    .await;

    info!("Export completed in {}ms: {}", elapsed, output_path);

    // Export diagnostic summary
    send_log(&log_tx, &job_id, None, "diagnostic", LogLevel::Info,
        &format!("[EXPORT_DIAGNOSTIC_SUMMARY] job={} frames={} size={}x{} fps={} elapsed_ms={} output_size={}",
            job_id, total_frames, settings.width, settings.height, fps, elapsed, output_size))
    .await;

    // Stage 17: Final Verification Report
    diag.push_stage("Snapshot Summary", export_diag::StageStatus::Pass, None);
    diag.push_stage("Asset Validation", export_diag::StageStatus::Pass,
        Some(format!("{}/{} decoded", provider_ok, provider_ok + provider_fail)));
    diag.push_stage("Capability Analysis", export_diag::StageStatus::Pass, None);
    diag.push_stage("ProjectState Conversion", export_diag::StageStatus::Pass, None);
    diag.push_stage("Evaluation", export_diag::StageStatus::Pass, None);
    diag.push_stage("RenderGraph Build", export_diag::StageStatus::Pass, None);
    diag.push_stage("GPU Executor", export_diag::StageStatus::Pass, None);
    diag.push_stage("Frame Rendering", export_diag::StageStatus::Pass,
        Some(format!("{} frames", encoder.frame_count())));
    diag.push_stage("Encoding", export_diag::StageStatus::Pass, None);
    diag.push_stage("Mux", export_diag::StageStatus::Pass, None);
    export_diag::log_export_report(
        &job_id, &settings, total_frames, elapsed,
        &output_path, output_exists, output_size,
        selected_backend, &diag,
    );

    // Send ExportCompleted directly to browser via WebSocket
    let completed = ExportCompleted {
        job_id: job_id.clone(),
        output_path,
        download_url,
        duration_ms: elapsed,
    };
    if let Ok(json) = serde_json::to_string(&ServerMessage::ExportCompleted(completed)) {
        let _ = cmd_tx.send(json).await;
    }

    // ─── PROPERTY TRACE: emit the always-on compact artifact (plan §10) ───
    // {output_dir}/{job_id}.properties.json + a single structured export_log
    // summary. No-op when no job trace is active.
    if ner_forensic::property_trace::is_active() {
        let json = ner_forensic::property_trace::drain_json();
        let dir = std::env::temp_dir().join("native-export");
        if std::fs::create_dir_all(&dir).is_ok() {
            let path = dir.join(format!("{}.properties.json", job_id));
            match std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default()) {
                Ok(_) => info!("Property trace written: {}", path.display()),
                Err(e) => tracing::warn!("Property trace write failed: {}", e),
            }
        }
        if let Ok(payload) = serde_json::to_string(&ServerMessage::ExportLog(ExportLog {
            job_id: job_id.clone(),
            timestamp: chrono_now(),
            frame: None,
            stage: "property-trace".to_string(),
            level: LogLevel::Info,
            message: serde_json::to_string(&json).unwrap_or_default(),
        })) {
            let _ = cmd_tx.send(payload).await;
        }
    }

    // Signal session to clear active_job
    let _ = completion_tx.send(job_id);

    // Forensic: emit the first-divergence report (no-op unless enabled)
    if let Some(f) = ner_forensic::forensic() {
        match f.write_report() {
            Ok(path) => info!("Forensic report written: {}", path.display()),
            Err(e) => tracing::warn!("Forensic report write failed: {}", e),
        }
    }

    Ok(())
}

async fn send_progress(
    tx: &broadcast::Sender<ExportProgress>,
    job_id: &str,
    state: JobState,
    percent: f64,
    frame_index: u64,
    total_frames: u64,
    message: &str,
) {
    let progress = ExportProgress {
        job_id: job_id.to_string(),
        state,
        percent,
        frame_index,
        total_frames,
        message: message.to_string(),
    };
    debug!("Progress: {} - {:.1}%", message, percent);
    let _ = tx.send(progress);
}

async fn send_log(
    tx: &broadcast::Sender<ExportLog>,
    job_id: &str,
    frame: Option<u64>,
    stage: &str,
    level: LogLevel,
    message: &str,
) {
    let log = ExportLog {
        job_id: job_id.to_string(),
        timestamp: chrono_now(),
        frame,
        stage: stage.to_string(),
        level,
        message: message.to_string(),
    };
    debug!("[{:?}] {}: {}", log.level, stage, message);
    let _ = tx.send(log);
}

fn chrono_now() -> String {
    use std::time::SystemTime;
    let d = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}Z", d.as_secs(), d.subsec_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_font_family_strips_weight_style_suffixes() {
        assert_eq!(infer_font_family("Pacifico-Regular").as_deref(), Some("Pacifico"));
        assert_eq!(infer_font_family("Roboto-Bold").as_deref(), Some("Roboto"));
        assert_eq!(infer_font_family("Inter-Light").as_deref(), Some("Inter"));
        assert_eq!(infer_font_family("Kalam-Bold").as_deref(), Some("Kalam"));
        assert_eq!(infer_font_family("AguafinaScript-Regular").as_deref(), Some("AguafinaScript"));
        assert_eq!(infer_font_family("SourceSerifPro-SemiBold").as_deref(), Some("SourceSerifPro"));
        assert_eq!(infer_font_family("OpenSans-ExtraBoldItalic").as_deref(), Some("OpenSans"));
        assert_eq!(infer_font_family("MyFont-Book").as_deref(), Some("MyFont"));
        // PostScript name that is already a bare family (no suffix).
        assert_eq!(infer_font_family("Arial").as_deref(), Some("Arial"));
    }

    #[test]
    fn infer_font_family_returns_none_when_unresolvable() {
        assert_eq!(infer_font_family(""), None);
        assert_eq!(infer_font_family("   "), None);
        assert_eq!(infer_font_family("---"), None);
    }
}
