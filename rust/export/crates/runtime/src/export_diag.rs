use ner_evaluation::feature_registry::{clip_feature_coverage, Coverage};
use ner_evaluation::types::{
    ClipType, EvaluatedClip, EvaluatedFrame, EvaluatedTypography, WordLayout,
};
use ner_preflight::capability::CapabilityReport;
use ner_protocol::messages::*;
use ner_protocol::snapshot::ExportSnapshot;
use ner_render_graph::types::{EffectOp, RenderGraph, RenderNode};
use ner_snapshot::ProjectState;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tokio::sync::broadcast;

// â”€â”€ Gate â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn diag_enabled() -> bool {
    std::env::var("EXPORT_DIAG")
        .map(|v| v == "1")
        .unwrap_or(false)
        || DIAGONOSTIC_PER_JOB.load(std::sync::atomic::Ordering::SeqCst)
}

static DIAGONOSTIC_PER_JOB: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Enable per-job diagnostic mode (called when ExportSubmit has diagnostic=true).
pub fn set_diagnostic_per_job(enabled: bool) {
    DIAGONOSTIC_PER_JOB.store(enabled, std::sync::atomic::Ordering::SeqCst);
}

// â”€â”€ Diagnostic State â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub struct ExportDiagnosticState {
    pub first_failure_stage: Option<String>,
    pub first_failure_frame: Option<u64>,
    pub first_failure_node: Option<String>,
    pub first_failure_checksum: Option<u32>,
    pub first_failure_reason: String,
    pub stage_results: Vec<StageResult>,
    pub first_frame_checksum: Option<u32>,
    pub last_frame_checksum: Option<u32>,
    pub aborted: bool,
}

pub struct StageResult {
    pub name: String,
    pub status: StageStatus,
    pub detail: Option<String>,
}

#[derive(PartialEq)]
pub enum StageStatus {
    Pass,
    Fail,
    NotRun,
}

impl ExportDiagnosticState {
    pub fn new() -> Self {
        Self {
            first_failure_stage: None,
            first_failure_frame: None,
            first_failure_node: None,
            first_failure_checksum: None,
            first_failure_reason: String::new(),
            stage_results: Vec::new(),
            first_frame_checksum: None,
            last_frame_checksum: None,
            aborted: false,
        }
    }

    pub fn has_failure(&self) -> bool {
        self.first_failure_stage.is_some()
    }

    pub fn record_failure(
        &mut self,
        stage: &str,
        frame: Option<u64>,
        node: Option<&str>,
        checksum: Option<u32>,
        reason: &str,
    ) {
        if self.first_failure_stage.is_none() {
            self.first_failure_stage = Some(stage.to_string());
            self.first_failure_frame = frame;
            self.first_failure_node = node.map(|s| s.to_string());
            self.first_failure_checksum = checksum;
            self.first_failure_reason = reason.to_string();
        }
    }

    pub fn push_stage(&mut self, name: &str, status: StageStatus, detail: Option<String>) {
        self.stage_results.push(StageResult {
            name: name.to_string(),
            status,
            detail,
        });
    }
}

impl Default for ExportDiagnosticState {
    fn default() -> Self {
        Self::new()
    }
}

// â”€â”€ Checksum Utilities â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn full_checksum(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for &byte in data.iter() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

pub fn average_rgba(data: &[u8]) -> (u8, u8, u8, u8) {
    if data.is_empty() {
        return (0, 0, 0, 0);
    }
    let mut r: u64 = 0;
    let mut g: u64 = 0;
    let mut b: u64 = 0;
    let mut a: u64 = 0;
    let pixels = data.len() / 4;
    for chunk in data.chunks_exact(4) {
        r += chunk[0] as u64;
        g += chunk[1] as u64;
        b += chunk[2] as u64;
        a += chunk[3] as u64;
    }
    (
        (r / pixels as u64) as u8,
        (g / pixels as u64) as u8,
        (b / pixels as u64) as u8,
        (a / pixels as u64) as u8,
    )
}

// â”€â”€ Throttle Helper â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn should_log_frame(frame_idx: u64) -> bool {
    frame_idx == 0 || frame_idx % 15 == 0
}

// â”€â”€ Log Sender (job.rs provides the channel) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

static LOG_TX: once_cell::sync::OnceCell<broadcast::Sender<ExportLog>> =
    once_cell::sync::OnceCell::new();
static JOB_ID: once_cell::sync::OnceCell<String> = once_cell::sync::OnceCell::new();

pub fn init_diag(tx: broadcast::Sender<ExportLog>, job_id: String) {
    LOG_TX.set(tx).ok();
    JOB_ID.set(job_id).ok();
}

async fn send(msg: &str) {
    if let (Some(tx), Some(jid)) = (LOG_TX.get(), JOB_ID.get()) {
        let log = ExportLog {
            job_id: jid.clone(),
            timestamp: chrono_now(),
            frame: None,
            stage: "export_diag".to_string(),
            level: LogLevel::Info,
            message: msg.to_string(),
        };
        let _ = tx.send(log);
    }
    tracing::info!("{}", msg);
}

async fn send_frame(frame: u64, msg: &str) {
    if let (Some(tx), Some(jid)) = (LOG_TX.get(), JOB_ID.get()) {
        let log = ExportLog {
            job_id: jid.clone(),
            timestamp: chrono_now(),
            frame: Some(frame),
            stage: "export_diag".to_string(),
            level: LogLevel::Info,
            message: msg.to_string(),
        };
        let _ = tx.send(log);
    }
    tracing::info!("{}", msg);
}

fn chrono_now() -> String {
    use std::time::SystemTime;
    let d = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}Z", d.as_secs(), d.subsec_millis())
}

// â”€â”€ Stage 1: Export Session â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_export_session(
    job_id: &str,
    snapshot: &ExportSnapshot,
    settings: &ExportSettings,
    backend: &str,
    backend_reason: &str,
    output_path: &str,
) {
    if !diag_enabled() {
        return;
    }

    let msg = format!(
        "================ EXPORT START ================\n\
         Job ID: {}\n\
         Project ID: {}\n\
         Backend Selected: {}\n\
         Reason: {}\n\
         Resolution: {}x{}\n\
         FPS: {}\n\
         Duration: {:.2}ms\n\
         Frame Count: {}\n\
         Output: {}\n\
         ==============================================",
        job_id,
        snapshot.id,
        backend,
        backend_reason,
        settings.width,
        settings.height,
        settings.fps,
        snapshot.duration_ms,
        snapshot.total_frames,
        output_path,
    );
    send(&msg).await;
}

// â”€â”€ Stage 2: Snapshot Summary â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_snapshot_summary(
    _job_id: &str,
    snapshot: &ExportSnapshot,
    _project: &ProjectState,
) {
    if !diag_enabled() {
        return;
    }

    let video_clips: Vec<_> = snapshot
        .clips
        .iter()
        .filter(|c| c.clip_type == "video" || c.clip_type == "image")
        .collect();
    let audio_clips: Vec<_> = snapshot
        .clips
        .iter()
        .filter(|c| c.clip_type == "audio")
        .collect();
    let transition_count = snapshot.transitions.len();
    let font_count = snapshot.fonts.len();

    let mut msg = format!(
        "========== SNAPSHOT SUMMARY ==========\n\
         Tracks: {}\n\
         Video Clips: {}\n\
         Audio Clips: {}\n\
         Total Transitions: {}\n\
         Keyframe Tracks: {}\n\
         Fonts: {}\n\
         Resolution: {}x{} @ {}fps\n",
        snapshot.tracks.len(),
        video_clips.len(),
        audio_clips.len(),
        transition_count,
        snapshot.keyframes_by_clip.len(),
        font_count,
        snapshot.width,
        snapshot.height,
        snapshot.fps,
    );

    msg.push_str("\nVideo Clips:\n");
    for clip in &video_clips {
        let effects: Vec<&str> = clip
            .applied_effects
            .iter()
            .filter(|e| e.enabled)
            .map(|e| e.kind.as_str())
            .collect();
        msg.push_str(&format!(
            "  - {} ({}) track={} display=[{:.0}..{:.0}] trim=[{:.0}..{:.0}]\n",
            clip.id,
            clip.clip_type,
            clip.track_id,
            clip.display.from,
            clip.display.to,
            clip.trim.from,
            clip.trim.to,
        ));
        if effects.is_empty() {
            msg.push_str("    Effects: none\n");
        } else {
            msg.push_str(&format!("    Effects: {}\n", effects.join(", ")));
        }
    }

    msg.push_str("\nTransitions:\n");
    for trans in &snapshot.transitions {
        msg.push_str(&format!(
            "  - {}: {} â†’ {} duration={:.0}ms alignment={}\n",
            trans.kind,
            trans.outgoing_clip_id,
            trans.incoming_clip_id.as_deref().unwrap_or("?"),
            trans.duration_ms,
            trans.alignment,
        ));
    }

    msg.push_str("======================================");
    send(&msg).await;
}

// â”€â”€ Stage 3: Asset Validation â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_asset_validation(
    _job_id: &str,
    snapshot: &ExportSnapshot,
    providers: &HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>>,
) {
    if !diag_enabled() {
        return;
    }

    let mut msg = "========== ASSET VALIDATION ==========\n".to_string();
    let mut video_count = 0u32;
    let mut audio_count = 0u32;
    let mut fail_count = 0u32;
    let mut total_count = 0u32;
    let mut failed_entries = Vec::new();

    msg.push_str("Video/Image Assets:\n");
    for clip in &snapshot.clips {
        if clip.clip_type == "audio" {
            continue;
        }
        total_count += 1;
        if clip.clip_type == "video" || clip.clip_type == "image" {
            video_count += 1;
        }
        let src = clip
            .details
            .get("src")
            .and_then(|v| v.as_str())
            .unwrap_or("(no src)");

        if providers.contains_key(src) {
            msg.push_str(&format!("  {} â†’ {}\n    âœ“ registered\n", clip.id, src));
        } else {
            msg.push_str(&format!(
                "  {} â†’ {}\n    âœ— provider not found\n",
                clip.id, src
            ));
            fail_count += 1;
            failed_entries.push(format!("  {} â†’ {} âœ— provider not found", clip.id, src));
        }
    }

    msg.push_str("\nAudio Assets:\n");
    for clip in &snapshot.clips {
        if clip.clip_type != "audio" {
            continue;
        }
        total_count += 1;
        audio_count += 1;
        let src = clip
            .details
            .get("src")
            .and_then(|v| v.as_str())
            .unwrap_or("(no src)");
        msg.push_str(&format!("  {} â†’ {}\n    âœ“ counted\n", clip.id, src));
    }

    if failed_entries.is_empty() {
        msg.push_str("\nFailed:\n  none\n");
    } else {
        msg.push_str("\nFailed:\n");
        for entry in &failed_entries {
            msg.push_str(&format!("{}\n", entry));
        }
    }

    msg.push_str(&format!(
        "\nTotal: {} assets ({} video, {} audio) â€” {}\n",
        total_count,
        video_count,
        audio_count,
        if fail_count == 0 {
            "all decoded".to_string()
        } else {
            format!("{} FAILED", fail_count)
        },
    ));
    msg.push_str("=======================================");
    send(&msg).await;
}

// â”€â”€ Stage 4: Capability Report â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_capability_report(
    _job_id: &str,
    report: &CapabilityReport,
    selected_backend: &str,
) {
    if !diag_enabled() {
        return;
    }

    let mut msg = "========== CAPABILITY REPORT ==========\n".to_string();
    msg.push_str(&format!("GPU Supported: {}\n", report.gpu_supported));
    msg.push_str(&format!("CPU Supported: {}\n\n", report.cpu_supported));

    if !report.requirements.is_empty() {
        msg.push_str("Requirements:\n");
        for (cap, source) in &report.requirements {
            let source_desc = match source {
                ner_preflight::capability::FeatureSource::Clip { clip_id } => clip_id.clone(),
                ner_preflight::capability::FeatureSource::Transition { transition_id } => {
                    transition_id.clone()
                }
                ner_preflight::capability::FeatureSource::Project => "project".to_string(),
            };
            let is_gpu_supported = report
                .gpu_unsupported
                .iter()
                .any(|u| u.feature.family() == cap.family() && u.feature.name() == cap.name());
            let marker = if is_gpu_supported {
                "âœ—"
            } else {
                "âœ“"
            };
            msg.push_str(&format!(
                "  {} {}({}) â€” {}\n",
                marker,
                cap.family(),
                cap.name(),
                source_desc
            ));
        }
    }

    if !report.gpu_unsupported.is_empty() {
        msg.push_str("\nUnsupported (GPU):\n");
        for u in &report.gpu_unsupported {
            msg.push_str(&format!(
                "  âœ— {}({})\n",
                u.feature.family(),
                u.feature.name()
            ));
        }
    }

    msg.push_str(&format!("\nBackend Selected: {}\n", selected_backend));
    msg.push_str("======================================");
    send(&msg).await;
}

// ── Stage 4b: Text Feature Coverage ────────────────────────────────────────

pub async fn log_text_feature_coverage(_job_id: &str, project: &ProjectState) {
    if !diag_enabled() {
        return;
    }

    let mut msg = "========== TEXT FEATURE COVERAGE ==========\n".to_string();
    let mut any_report = false;

    for clip in &project.clips {
        let is_text = matches!(
            clip.clip_type,
            ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption
        );
        if !is_text {
            continue;
        }

        let coverage = clip_feature_coverage(clip);
        let resolved = coverage
            .iter()
            .filter(|(_, c)| *c == Coverage::Resolved)
            .count();
        let defaulted = coverage
            .iter()
            .filter(|(_, c)| *c == Coverage::Defaulted)
            .count();
        let unsupported: Vec<&str> = coverage
            .iter()
            .filter_map(|(k, c)| {
                if *c == Coverage::Unsupported {
                    Some(k.as_str())
                } else {
                    None
                }
            })
            .collect();

        msg.push_str(&format!(
            "clip {} ({}): resolved={} defaulted={} unsupported={}\n",
            clip.id,
            match clip.clip_type {
                ner_snapshot::ClipType::Text => "text",
                ner_snapshot::ClipType::Caption => "caption",
                _ => "other",
            },
            resolved,
            defaulted,
            unsupported.len()
        ));
        if !unsupported.is_empty() {
            msg.push_str(&format!("  unsupported keys: {}\n", unsupported.join(", ")));
        }
        // Phase 2 — canonical TextRenderIR contract. This is the authoritative
        // parity signal: it reports whether the editor emitted every required
        // property explicitly (no inference/defaulting). A [FAIL] here means the
        // snapshot itself is incomplete and native would otherwise guess.
        msg.push_str(&ner_evaluation::text_render_ir::contract_report(clip));
        any_report = true;
    }

    if !any_report {
        msg.push_str("No text/caption clips found.\n");
    }
    msg.push_str("===========================================");
    send(&msg).await;
}

// ── Stage 5: ProjectState ──────────────────────────────────────────────────

pub async fn log_project_state(_job_id: &str, project: &ProjectState) {
    if !diag_enabled() {
        return;
    }

    let mut msg = "========== PROJECT STATE ==========\n".to_string();
    msg.push_str(&format!("Video Nodes: {}\n\n", project.clips.len()));

    for clip in &project.clips {
        let effects: Vec<&str> = clip.effects.iter().map(|e| e.kind.as_str()).collect();
        msg.push_str(&format!("Clip {} [{:?}]\n", clip.id, clip.clip_type));
        if effects.is_empty() {
            msg.push_str("  Effects: none\n");
        } else {
            msg.push_str(&format!("  Effects: {}\n", effects.join(", ")));
        }
        if clip.details.contains_key("cropTop") {
            msg.push_str("  Crop: yes\n");
        } else {
            msg.push_str("  Crop: none\n");
        }
    }

    msg.push_str(&format!("\nTransitions: {}\n", project.transitions.len()));
    for trans in &project.transitions {
        msg.push_str(&format!(
            "  {}: {} â†’ {} ({:.0}ms)\n",
            trans.kind,
            trans.outgoing_clip_id,
            trans.incoming_clip_id.as_deref().unwrap_or("?"),
            trans.duration_ms,
        ));
    }

    let adjustment_count = project
        .clips
        .iter()
        .filter(|c| c.clip_type == ner_snapshot::ClipType::Adjustment)
        .count();
    let text_count = project
        .clips
        .iter()
        .filter(|c| {
            matches!(
                c.clip_type,
                ner_snapshot::ClipType::Text | ner_snapshot::ClipType::Caption
            )
        })
        .count();
    let caption_count = project
        .clips
        .iter()
        .filter(|c| c.clip_type == ner_snapshot::ClipType::Caption)
        .count();
    let colormatte_count = project
        .clips
        .iter()
        .filter(|c| c.clip_type == ner_snapshot::ClipType::ColorMatte)
        .count();

    msg.push_str(&format!(
        "\nAdjustment Layers: {}\nText Layers: {}\nCaption Layers: {}\nColor Mattes: {}\n",
        adjustment_count, text_count, caption_count, colormatte_count,
    ));
    msg.push_str("==================================");
    send(&msg).await;
}

// â”€â”€ Stage 6: Evaluation Summary â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_evaluation_frame(
    frame_idx: u64,
    time_ms: f64,
    clips: &[ner_evaluation::types::EvaluatedClip],
    _transitions: &[ner_protocol::snapshot::ExportTransition],
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let visible: Vec<_> = clips.iter().filter(|c| c.visible).collect();
    let mut msg = format!(
        "Frame {} ({:.2}ms)\n  Active Clips: {}\n\n",
        frame_idx,
        time_ms,
        visible.len()
    );

    for clip in &visible {
        let effects: Vec<&str> = clip.effects.iter().map(|e| e.kind.as_str()).collect();
        msg.push_str(&format!(
            "  {} [{}] track={} z={}\n    visible: {}\n    opacity: {:.2}\n    transition_opacity: {:.2}\n",
            clip.clip_id,
            match clip.clip_type {
                ner_evaluation::types::ClipType::Video => "Video",
                ner_evaluation::types::ClipType::Image => "Image",
                ner_evaluation::types::ClipType::Text => "Text",
                ner_evaluation::types::ClipType::Caption => "Caption",
                ner_evaluation::types::ClipType::Audio => "Audio",
                ner_evaluation::types::ClipType::Adjustment => "Adjustment",
                ner_evaluation::types::ClipType::ColorMatte => "ColorMatte",
                ner_evaluation::types::ClipType::Merged => "Merged",
                ner_evaluation::types::ClipType::Shape => "Shape",
                ner_evaluation::types::ClipType::MotionGraphic => "MotionGraphic",
                ner_evaluation::types::ClipType::Illustration => "Illustration",
                ner_evaluation::types::ClipType::Overlay => "Overlay",
            },
            clip.track_type, clip.z_index,
            clip.visible, clip.compositing.opacity, clip.transition_opacity,
        ));
        if effects.is_empty() {
            msg.push_str("    effects: none\n");
        } else {
            msg.push_str(&format!("    effects: [{}]\n", effects.join(", ")));
        }
        if let Some(ref kind) = clip.transition_kind {
            msg.push_str(&format!(
                "    transition: {} progress={:.2}\n",
                kind, clip.transition_progress,
            ));
        }
    }

    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 7: RenderGraph Dump â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_render_graph(frame_idx: u64, graph: &RenderGraph, sorted_order: &[&str]) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let node_map: HashMap<&str, &RenderNode> =
        graph.nodes.iter().map(|n| (n.node_id(), n)).collect();

    let mut msg = format!(
        "========== RENDER GRAPH ==========\nFrame {}\nNodes ({}) | Execution Order ({}):\n\n",
        frame_idx,
        graph.nodes.len(),
        sorted_order.len(),
    );

    for (idx, &node_id) in sorted_order.iter().enumerate() {
        if let Some(node) = node_map.get(node_id) {
            let (kind, details) = match node {
                RenderNode::Media {
                    src, width, height, ..
                } => (
                    "Media",
                    format!("src: {}\n    size: {}x{}", src, width, height),
                ),
                RenderNode::Copy { .. } => ("Copy", String::new()),
                RenderNode::SolidColor {
                    color,
                    width,
                    height,
                    ..
                } => (
                    "SolidColor",
                    format!("color: {:?}\n    size: {}x{}", color, width, height),
                ),
                RenderNode::Shape {
                    color,
                    border_radius_norm,
                    width,
                    height,
                    ..
                } => (
                    "Shape",
                    format!(
                        "color: {:?}\n    size: {}x{}\n    radius: {:.2}",
                        color, width, height, border_radius_norm
                    ),
                ),
                RenderNode::Transform {
                    x,
                    y,
                    scale_x,
                    scale_y,
                    ..
                } => (
                    "Transform",
                    format!("pos: ({}, {}) scale: ({}, {})", x, y, scale_x, scale_y),
                ),
                RenderNode::Crop {
                    top,
                    right,
                    bottom,
                    left,
                    ..
                } => (
                    "Crop",
                    format!("t={} r={} b={} l={}", top, right, bottom, left),
                ),
                RenderNode::EffectStack { effects, .. } => {
                    let names: Vec<&str> = effects.iter().map(|e| e.kind.as_str()).collect();
                    ("EffectStack", format!("effects: [{}]", names.join(", ")))
                }
                RenderNode::Transition { kind, progress, .. } => (
                    "Transition",
                    format!("kind: {}\n    progress: {:.2}", kind, progress),
                ),
                RenderNode::Composite { layers, .. } => {
                    ("Composite", format!("layers: {}", layers.len()))
                }
                RenderNode::Adjustment { effects, .. } => {
                    let names: Vec<&str> = effects.iter().map(|e| e.kind.as_str()).collect();
                    ("Adjustment", format!("effects: [{}]", names.join(", ")))
                }
                RenderNode::MaskNode { masks, .. } => {
                    ("MaskNode", format!("masks: {}", masks.len()))
                }
                RenderNode::GlobalGrading { .. } => {
                    ("GlobalGrading", "post-composite grading".to_string())
                }
                RenderNode::Output { .. } => ("Output", "FINAL".to_string()),
                RenderNode::Text { typography, .. } => {
                    ("Text", format!("words: {}", typography.words.len()))
                }
            };

            // Compute depends_on by finding which nodes feed into this one
            let depends = match node {
                RenderNode::Media { .. }
                | RenderNode::SolidColor { .. }
                | RenderNode::Shape { .. }
                | RenderNode::Text { .. } => "none".to_string(),
                RenderNode::Copy { input, .. } => input.node_id.clone(),
                RenderNode::Transform { input, .. } => input.node_id.clone(),
                RenderNode::Crop { input, .. } => input.node_id.clone(),
                RenderNode::EffectStack { input, .. } => input.node_id.clone(),
                RenderNode::Transition {
                    input_a, input_b, ..
                } => {
                    format!("{}, {}", input_a.node_id, input_b.node_id)
                }
                RenderNode::Composite { layers, .. } => layers
                    .iter()
                    .map(|l| l.input.node_id.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                RenderNode::Adjustment { input, .. } => input.node_id.clone(),
                RenderNode::MaskNode { input, .. } => input.node_id.clone(),
                RenderNode::GlobalGrading { input, .. } => input.node_id.clone(),
                RenderNode::Output { input, .. } => input.node_id.clone(),
            };

            msg.push_str(&format!(
                "#{} {} [{}]\n    depends_on: {}\n    {}\n\n",
                idx, node_id, kind, depends, details,
            ));
        }
    }

    let flow = sorted_order.join(" â†’ ");
    msg.push_str(&format!("Execution Flow: {}\n", flow));
    msg.push_str("==================================");
    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 8: GPU Node â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_gpu_node(
    frame_idx: u64,
    time_ms: f64,
    node: &RenderNode,
    exec_index: usize,
    result: &str,
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let (kind, node_id, extra) = match node {
        RenderNode::Media { node_id, src, .. } => {
            ("Media", node_id.as_str(), format!("src: {}", src))
        }
        RenderNode::Copy { node_id, .. } => ("Copy", node_id.as_str(), String::new()),
        RenderNode::SolidColor { node_id, .. } => ("SolidColor", node_id.as_str(), String::new()),
        RenderNode::Shape { node_id, .. } => ("Shape", node_id.as_str(), String::new()),
        RenderNode::Transform { node_id, .. } => ("Transform", node_id.as_str(), String::new()),
        RenderNode::Crop { node_id, .. } => ("Crop", node_id.as_str(), String::new()),
        RenderNode::EffectStack {
            node_id, effects, ..
        } => {
            let names: Vec<&str> = effects.iter().map(|e| e.kind.as_str()).collect();
            (
                "EffectStack",
                node_id.as_str(),
                format!("Effects: [{}]", names.join(", ")),
            )
        }
        RenderNode::Transition {
            node_id,
            kind,
            progress,
            ..
        } => (
            "Transition",
            node_id.as_str(),
            format!("Kind: {}\n  Progress: {:.2}", kind, progress),
        ),
        RenderNode::Composite {
            node_id, layers, ..
        } => (
            "Composite",
            node_id.as_str(),
            format!("layers: {}", layers.len()),
        ),
        RenderNode::Adjustment {
            node_id, effects, ..
        } => {
            let names: Vec<&str> = effects.iter().map(|e| e.kind.as_str()).collect();
            (
                "Adjustment",
                node_id.as_str(),
                format!("Effects: [{}]", names.join(", ")),
            )
        }
        RenderNode::MaskNode { node_id, masks, .. } => (
            "MaskNode",
            node_id.as_str(),
            format!("masks: {}", masks.len()),
        ),
        RenderNode::GlobalGrading { node_id, .. } => (
            "GlobalGrading",
            node_id.as_str(),
            "post-composite grading".to_string(),
        ),
        RenderNode::Output { node_id, .. } => ("Output", node_id.as_str(), "FINAL".to_string()),
        RenderNode::Text {
            node_id,
            typography,
            ..
        } => (
            "Text",
            node_id.as_str(),
            format!("words: {}", typography.words.len()),
        ),
    };

    let msg = format!(
        "[GPU] #{} {} ({}) frame={} time={:.0}ms\n  {}\n  Status: {}",
        exec_index, kind, node_id, frame_idx, time_ms, extra, result,
    );
    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 9: Uniform Dump â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_effect_uniforms(
    frame_idx: u64,
    time_ms: f64,
    node_id: &str,
    effect: &EffectOp,
    params: &[f32],
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let mut msg = format!(
        "[GPU] Uniforms: frame={} time={:.0}ms node={} effect={}\n",
        frame_idx, time_ms, node_id, effect.kind,
    );
    for (i, &p) in params.iter().enumerate().take(12) {
        msg.push_str(&format!("  p{}: {:.4}\n", i, p));
    }
    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 10: Texture Validation â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_texture_stats(
    frame_idx: u64,
    label: &str,
    node_id: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let checksum = full_checksum(rgba);
    let (ar, ag, ab, aa) = average_rgba(rgba);
    let msg = format!(
        "[GPU] Texture: frame={} node={}\n  Checkpoint: {}\n  Resolution: {}x{}\n  Checksum: 0x{:06X}\n  Average RGB: ({}, {}, {})\n  Average Alpha: {}\n  Total Bytes: {}",
        frame_idx, node_id, label, width, height, checksum, ar, ag, ab, aa, rgba.len(),
    );
    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 11: Transition Validation â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_transition_stats(
    frame_idx: u64,
    time_ms: f64,
    node_id: &str,
    kind: &str,
    progress: f64,
    tex_a_size: (u32, u32),
    tex_b_size: (u32, u32),
    output_size: (u32, u32),
    result: &str,
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let msg = format!(
        "[GPU] Transition: frame={} time={:.0}ms node={}\n  Kind: {}\n  Progress: {:.2}\n  Input A: {}x{}\n  Input B: {}x{}\n  Output: {}x{}\n  Status: {}",
        frame_idx, time_ms, node_id, kind, progress,
        tex_a_size.0, tex_a_size.1,
        tex_b_size.0, tex_b_size.1,
        output_size.0, output_size.1,
        result,
    );
    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 12: Effect Chain Step â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub async fn log_effect_chain_step(
    frame_idx: u64,
    time_ms: f64,
    node_id: &str,
    effect_idx: usize,
    effect: &EffectOp,
    input_size: (u32, u32),
    output_size: (u32, u32),
    checksum: u32,
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let fail_marker = if checksum == 0 { " â† FAIL" } else { "" };
    let msg = format!(
        "[GPU] Effect Chain: frame={} time={:.0}ms node={}\n  [{}] {:<15} {}x{} â†’ {}x{}  checksum=0x{:06X}{}",
        frame_idx, time_ms, node_id,
        effect_idx, effect.kind,
        input_size.0, input_size.1,
        output_size.0, output_size.1,
        checksum, fail_marker,
    );
    send_frame(frame_idx, &msg).await;
}

// â”€â”€ Stage 13: Frame Finalization â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn log_frame_final(
    frame_idx: u64,
    time_ms: f64,
    rgba: &[u8],
    width: u32,
    height: u32,
    diag: &mut ExportDiagnosticState,
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }

    let checksum = full_checksum(rgba);
    let (ar, ag, ab, aa) = average_rgba(rgba);

    if diag.first_frame_checksum.is_none() {
        diag.first_frame_checksum = Some(checksum);
    }
    diag.last_frame_checksum = Some(checksum);

    let msg = format!(
        "Frame {} time={:.0}ms Final RGBA\n  Resolution: {}x{}\n  RGBA Bytes: {}\n  Checksum: 0x{:06X}\n  Average RGB: ({}, {}, {})\n  Average Alpha: {}",
        frame_idx, time_ms, width, height, rgba.len(), checksum, ar, ag, ab, aa,
    );
    // Use tracing directly since this is sync
    tracing::info!("{}", msg);
}

// â”€â”€ Stage 14: Encoder â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn log_encoder_frame(frame_idx: u64, pts: u64, width: u32, height: u32) {
    if !diag_enabled() {
        return;
    }

    tracing::info!(
        "[ENCODER] Frame {} stored\n  Resolution: {}x{}\n  PTS: {}ms\n  Status: OK",
        frame_idx,
        width,
        height,
        pts,
    );
}

// â”€â”€ Stage 15: Audio â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn log_audio_mix(
    track_count: usize,
    sample_rate: u32,
    channels: u16,
    total_samples: usize,
    duration_secs: f64,
) {
    if !diag_enabled() {
        return;
    }

    tracing::info!(
        "[AUDIO] Mixing Complete\n  Audio Tracks: {}\n  Sample Rate: {} Hz\n  Channels: {}\n  Total Samples: {}\n  Duration: {:.2}s",
        track_count, sample_rate, channels, total_samples, duration_secs,
    );
}

// â”€â”€ Stage 16: Mux â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn log_mux_summary(
    video_frames: usize,
    audio_samples: usize,
    output_path: &str,
    output_size: u64,
    mux_time_ms: u128,
) {
    if !diag_enabled() {
        return;
    }

    tracing::info!(
        "[MUX] Muxing Complete\n  Video Frames: {}\n  Audio Samples: {}\n  Output: {}\n  Output Size: {} bytes\n  Mux Time: {}ms\n  Status: OK",
        video_frames, audio_samples, output_path, output_size, mux_time_ms,
    );
}

// â”€â”€ Stage 17: Final Verification Report â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn log_export_report(
    job_id: &str,
    settings: &ExportSettings,
    total_frames: u64,
    elapsed_ms: u64,
    output_path: &str,
    output_exists: bool,
    output_size: u64,
    selected_backend: &str,
    diag: &ExportDiagnosticState,
) {
    if !diag_enabled() {
        return;
    }

    let mut msg = format!(
        "================ EXPORT REPORT ================\n\
         Job ID: {}\n\
         Backend: {}\n\
         Resolution: {}x{} @ {}fps\n\
         Duration: {}ms ({} frames)\n\
         Elapsed: {}ms\n\n",
        job_id,
        selected_backend,
        settings.width,
        settings.height,
        settings.fps,
        (total_frames as f64 / settings.fps as f64 * 1000.0) as u64,
        total_frames,
        elapsed_ms,
    );

    for result in &diag.stage_results {
        let status_str = match result.status {
            StageStatus::Pass => {
                if let Some(ref detail) = result.detail {
                    format!("PASS ({})", detail)
                } else {
                    "PASS".to_string()
                }
            }
            StageStatus::Fail => {
                if diag.first_failure_stage.as_deref() == Some(&result.name) {
                    format!("FAIL â† FIRST FAILURE")
                } else {
                    "FAIL".to_string()
                }
            }
            StageStatus::NotRun => "NOT RUN".to_string(),
        };
        msg.push_str(&format!(
            "{:<30} {}\n",
            format!("{}:", result.name),
            status_str
        ));
    }

    msg.push_str(&format!(
        "\nOutput File:\n  Path: {}\n  Exists: {}\n  Size: {} bytes\n",
        output_path, output_exists, output_size
    ));

    if let Some(first) = diag.first_frame_checksum {
        msg.push_str(&format!("  First Frame Checksum: 0x{:06X}\n", first));
    }
    if let Some(last) = diag.last_frame_checksum {
        msg.push_str(&format!("  Last Frame Checksum: 0x{:06X}\n", last));
    }

    if diag.has_failure() {
        msg.push_str("\nFirst Failure:\n");
        msg.push_str(&format!(
            "  Stage: {}\n",
            diag.first_failure_stage.as_deref().unwrap_or("?")
        ));
        if let Some(frame) = diag.first_failure_frame {
            msg.push_str(&format!("  Frame: {}\n", frame));
        }
        if let Some(ref node) = diag.first_failure_node {
            msg.push_str(&format!("  Node: {}\n", node));
        }
        if let Some(checksum) = diag.first_failure_checksum {
            msg.push_str(&format!("  Checksum: 0x{:06X}\n", checksum));
        }
        msg.push_str(&format!("  Reason: {}\n", diag.first_failure_reason));
    }

    msg.push_str("===============================================");
    tracing::info!("{}", msg);
}

// â”€â”€ Stage 18: Typography/Caption Property Trace â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// OBSERVATIONAL ONLY. This compares every canonical property â€” automatically
// enumerated from the serialized `EvaluatedTypography` / `TypographyStyle` /
// `WordLayout` types â€” across the Snapshot â†’ Evaluator â†’ RenderGraph stages and
// flags where a value is lost or drifts. No pipeline stage is ever modified to
// make these diagnostics pass.

/// Flatten raw snapshot `clip.details` into normalized property rows, plus the
/// clip's own transform (which participates in the divergence trace: the text
/// box placement is defined by `transform` + `details.width/height`). Raw keys
/// are camelCase (e.g. `fontWeight`, `strokeWidth`); they are normalized to
/// snake_case so they line up with the canonical serialized evaluation types.
fn snapshot_typography_rows(clip: &ner_snapshot::Clip) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![
        (
            "meta.clip_type".to_string(),
            format!("{:?}", clip.clip_type),
        ),
        ("meta.clip_id".to_string(), clip.id.clone()),
    ];
    let t = &clip.transform;
    out.extend([
        ("transform.x".into(), fmt_num(t.x)),
        ("transform.y".into(), fmt_num(t.y)),
        ("transform.scale_x".into(), fmt_num(t.scale_x)),
        ("transform.scale_y".into(), fmt_num(t.scale_y)),
        ("transform.rotate".into(), fmt_num(t.rotate)),
        ("transform.opacity".into(), fmt_num(t.opacity)),
        ("transform.flip_x".into(), t.flip_x.to_string()),
        ("transform.flip_y".into(), t.flip_y.to_string()),
        ("transform.anchor_x".into(), fmt_num(t.anchor_x)),
        ("transform.anchor_y".into(), fmt_num(t.anchor_y)),
    ]);
    let value = serde_json::Value::Object(
        clip.details
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let mut raw = Vec::new();
    ner_evaluation::diag::flatten_json(&value, "", &mut raw);
    out.extend(
        raw.into_iter()
            .map(|(k, v)| (ner_evaluation::diag::normalize_path(&k), v)),
    );
    out
}

fn fmt_num(v: f64) -> String {
    format!("{:.4}", v)
}

/// Stable signature for matching a `RenderNode::Text` back to its evaluated
/// clip (node ids are synthetic; word text sequences are not).
fn word_signature(words: &[WordLayout]) -> String {
    words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join("\u{0}")
}

/// Normalize a value for comparison. Treats stage-absent (`â€”`), JSON `null`,
/// and empty strings as a single "absent" marker (the evaluator represents
/// unset optional floats like `letterSpacing` as NaN â†’ `null`), and parses
/// numeric strings so an integer JSON `56` and an `f64` `56.0` compare equal.
fn compare_key(v: &str) -> String {
    match v {
        "â€”" | "null" | "" => "âˆ…".to_string(),
        _ => v
            .parse::<f64>()
            .map(|f| f.to_string())
            .unwrap_or_else(|_| v.to_string()),
    }
}

enum TraceFlag {
    Clean,
    /// Present only in the raw snapshot `details` with no canonical
    /// counterpart in the evaluated/graph namespace â€” informational (the raw
    /// shape uses `words[].word`, parallel `wordColors` maps, hex colors, etc.).
    RawOnly,
    /// A real loss or drift within the canonical pipeline (Evaluator or later).
    Problem(String),
}

/// Classify a single property across the pipeline stages.
/// Problems are only raised for the canonical pipeline: a loss or change with
/// the RuntimeSnapshot stage as the last present stage is raw-details-only
/// noise.
fn classify_property(stages: &[(&str, &str)]) -> TraceFlag {
    let present: Vec<(usize, &str, &str)> = stages
        .iter()
        .enumerate()
        .filter(|(_, (_, v))| compare_key(v) != "âˆ…")
        .map(|(i, (name, v))| (i, *name, *v))
        .collect();
    if present.is_empty() {
        return TraceFlag::Clean;
    }
    if present.len() == 1 && present[0].0 == 0 {
        return TraceFlag::RawOnly;
    }
    let baseline = present[0];
    for &(_, name, val) in &present[1..] {
        if compare_key(val) != compare_key(baseline.2) {
            return TraceFlag::Problem(format!(
                "VALUE CHANGED IN {} (was '{}', now '{}')",
                name, baseline.2, val
            ));
        }
    }
    let last = present.last().unwrap();
    if last.0 < stages.len() - 1 {
        return TraceFlag::Problem(format!("LOST IN {}", stages[last.0 + 1].0));
    }
    TraceFlag::Clean
}

/// Bounding box of the ACTIVE words (what the renderer actually draws).
fn word_block_bbox(words: &[WordLayout]) -> Option<(f64, f64, f64, f64)> {
    let active: Vec<&WordLayout> = words.iter().filter(|w| w.is_active).collect();
    if active.is_empty() {
        return None;
    }
    Some(active.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(x0, y0, x1, y1), w| {
            (
                x0.min(w.x - w.width * 0.5),
                y0.min(w.y - w.height * 0.5),
                x1.max(w.x + w.width * 0.5),
                y1.max(w.y + w.height * 0.5),
            )
        },
    ))
}

fn fmt1(v: f64) -> String {
    if v.is_nan() {
        "n/a".to_string()
    } else {
        format!("{:.1}", v)
    }
}

/// RuntimeSnapshot stage geometry: the runtime's parsed transform. Under the
/// v4 transform contract transform.x/y IS the media box's TOP-LEFT on the
/// canvas; the browser/editor already stores top-left coordinates and the
/// native-export-adapter passes them through unchanged.
fn snapshot_geometry_line(clip: &ner_snapshot::Clip, canvas_w: f64, canvas_h: f64) -> String {
    let t = &clip.transform;
    let box_w = clip
        .details
        .get("width")
        .and_then(|v| v.as_f64())
        .unwrap_or(canvas_w);
    let box_h = clip
        .details
        .get("height")
        .and_then(|v| v.as_f64())
        .unwrap_or(canvas_h);
    let left = t.x;
    let top = t.y;
    let cx = left + box_w * 0.5;
    let cy = top + box_h * 0.5;
    let px = left + box_w * t.anchor_x;
    let py = top + box_h * t.anchor_y;
    format!(
        "space=CanvasAbsolute rawTransform=(x={},y={}) \
         box=({},{},{},{}) boxW={} boxH={} center=({},{}) pivot=({},{})",
        fmt1(t.x),
        fmt1(t.y),
        fmt1(left),
        fmt1(top),
        fmt1(left + box_w),
        fmt1(top + box_h),
        fmt1(box_w),
        fmt1(box_h),
        fmt1(cx),
        fmt1(cy),
        fmt1(px),
        fmt1(py),
    )
}

/// Evaluator stage geometry: word block in canvas space (full-canvas layout),
/// plus the evaluated clip transform (which text rendering currently ignores).
fn evaluator_geometry_line(clip: &EvaluatedClip, typo: &EvaluatedTypography) -> String {
    let t = &clip.transform;
    let bbox = word_block_bbox(&typo.words);
    let (bl, bt, br, bb) = bbox.unwrap_or((f64::NAN, f64::NAN, f64::NAN, f64::NAN));
    let (cx, cy) = ((bl + br) * 0.5, (bt + bb) * 0.5);
    let px = t.x + t.width * t.anchor_x;
    let py = t.y + t.height * t.anchor_y;
    format!(
        "space=CanvasAbsolute wordsBBox=({},{},{},{}) center=({},{}) \
         clipTransform=(x={},y={},scaleX={},scaleY={},rot={},anchor=({},{}),boxW={},boxH={}) \
         implicitPivot=(x+boxW*anchorX={},y+boxH*anchorY={})",
        fmt1(bl),
        fmt1(bt),
        fmt1(br),
        fmt1(bb),
        fmt1(cx),
        fmt1(cy),
        fmt1(t.x),
        fmt1(t.y),
        fmt1(t.scale_x),
        fmt1(t.scale_y),
        fmt1(t.rotate),
        fmt1(t.anchor_x),
        fmt1(t.anchor_y),
        fmt1(t.width),
        fmt1(t.height),
        fmt1(px),
        fmt1(py),
    )
}

/// RenderGraph stage geometry: the text node placement rect (canvas space).
fn graph_geometry_line(position_x: f64, position_y: f64, bounds: (f64, f64, f64, f64)) -> String {
    let (bl, bt, br, bb) = bounds;
    let (cx, cy) = ((bl + br) * 0.5, (bt + bb) * 0.5);
    format!(
        "space=CanvasAbsolute position=(x={},y={}) bounds=({},{},{},{}) dest=(x={},y={},w={},h={}) center=({},{})",
        fmt1(position_x), fmt1(position_y), fmt1(bl), fmt1(bt), fmt1(br), fmt1(bb),
        fmt1(bl), fmt1(bt), fmt1(br - bl), fmt1(bb - bt), fmt1(cx), fmt1(cy),
    )
}

/// Build the property-trace report without side effects (testable directly).
/// Pure function of the pipeline state: `project` (RuntimeSnapshot, i.e. the
/// snapshot as parsed by the runtime after the browser's native-export-adapter
/// conversion), `evaluated` (Evaluator output), `graph` (RenderGraph).
/// NOTE: the "RuntimeSnapshot" stage is the POST-ADAPTER parse; transform.x/y
/// is the media box TOP-LEFT on the canvas (v4 contract — the adapter passes
/// the browser's top-left coordinates through unchanged).
fn typography_trace_message(
    frame_idx: u64,
    project: &ProjectState,
    evaluated: &EvaluatedFrame,
    graph: &RenderGraph,
) -> String {
    // Collect RenderGraph text nodes keyed by word signature. The Executor
    // receives exactly this `RenderNode::Text`, so any loss between the graph
    // and the executor would appear here as an identical absence.
    let mut text_nodes: Vec<(
        String,
        &ner_evaluation::types::EvaluatedTypography,
        f64,
        f64,
        (f64, f64, f64, f64),
    )> = Vec::new();
    for node in &graph.nodes {
        if let RenderNode::Text {
            typography,
            position_x,
            position_y,
            bounds,
            ..
        } = node
        {
            text_nodes.push((
                word_signature(&typography.words),
                typography,
                *position_x,
                *position_y,
                *bounds,
            ));
        }
    }

    let mut msg = format!(
        "========== TYPOGRAPHY PROPERTY TRACE ==========\nFrame {}\nPer canonical property: value at RuntimeSnapshot / Evaluator / RenderGraph. 'â€”' = absent at that stage.\nNOTE: RuntimeSnapshot = the snapshot as parsed by the runtime AFTER native-export-adapter; transform.x/y is the media box TOP-LEFT on the canvas (v4 contract), passed through unchanged from the browser export JSON.\n",
        frame_idx,
    );

    for clip in &evaluated.clips {
        let (clip_type, typo) = match (&clip.clip_type, &clip.typography) {
            (ClipType::Text, Some(t)) => ("Text", t),
            (ClipType::Caption, Some(t)) => ("Caption", t),
            _ => continue,
        };

        let snap_clip = project.clips.iter().find(|c| c.id == clip.clip_id);
        let snapshot_map: BTreeMap<String, String> = snap_clip
            .map(|c| snapshot_typography_rows(c))
            .unwrap_or_default()
            .into_iter()
            .collect();

        let eval_map =
            ner_evaluation::diag::rows_to_map(&ner_evaluation::diag::typography_rows(typo));

        let sig = word_signature(&typo.words);
        let graph_entry = text_nodes.iter().find(|(s, _, _, _, _)| *s == sig);
        let graph_map: BTreeMap<String, String> = graph_entry
            .map(|(_, typo, px, py, bounds)| {
                let mut m = ner_evaluation::diag::rows_to_map(
                    &ner_evaluation::diag::text_node_rows_full(typo),
                );
                m.insert("graph.position_x".to_string(), format!("{:.1}", px));
                m.insert("graph.position_y".to_string(), format!("{:.1}", py));
                m.insert("graph.bounds_left".to_string(), format!("{:.1}", bounds.0));
                m.insert("graph.bounds_top".to_string(), format!("{:.1}", bounds.1));
                m.insert("graph.bounds_right".to_string(), format!("{:.1}", bounds.2));
                m.insert(
                    "graph.bounds_bottom".to_string(),
                    format!("{:.1}", bounds.3),
                );
                m
            })
            .unwrap_or_default();

        let mut keys: BTreeSet<String> = BTreeSet::new();
        for m in [&snapshot_map, &eval_map, &graph_map] {
            keys.extend(m.keys().cloned());
        }

        msg.push_str(&format!(
            "\n--- {} clip {} ({} words) ---\n",
            clip_type,
            clip.clip_id,
            typo.words.len(),
        ));

        // GEOMETRY: coordinate space + origin/center/pivot/bbox per stage, so
        // no one has to infer which convention each stage uses.
        msg.push_str("  [GEOMETRY]\n");
        match snap_clip {
            Some(c) => msg.push_str(&format!(
                "    RuntimeSnapshot {}\n",
                snapshot_geometry_line(c, project.width as f64, project.height as f64),
            )),
            None => msg.push_str("    RuntimeSnapshot (no matching snapshot clip)\n"),
        }
        msg.push_str(&format!(
            "    Evaluator   {}\n",
            evaluator_geometry_line(clip, typo)
        ));
        match graph_entry {
            Some((_, _, px, py, bounds)) => msg.push_str(&format!(
                "    RenderGraph {}\n",
                graph_geometry_line(*px, *py, *bounds),
            )),
            None => msg.push_str("    RenderGraph (no matching text node)\n"),
        }

        let mut problems = 0usize;
        for key in keys {
            let snap = snapshot_map
                .get(&key)
                .cloned()
                .unwrap_or_else(|| "â€”".to_string());
            let eval_v = eval_map
                .get(&key)
                .cloned()
                .unwrap_or_else(|| "â€”".to_string());
            let graph_v = graph_map
                .get(&key)
                .cloned()
                .unwrap_or_else(|| "â€”".to_string());
            let stage_refs = [
                ("RuntimeSnapshot", snap.as_str()),
                ("Evaluator", eval_v.as_str()),
                ("RenderGraph", graph_v.as_str()),
            ];
            let flag = classify_property(&stage_refs);
            let (problems_inc, marker) = match &flag {
                TraceFlag::Clean => (0, String::new()),
                TraceFlag::RawOnly => (
                    0,
                    " (raw snapshot key, no canonical counterpart)".to_string(),
                ),
                TraceFlag::Problem(p) => (1, format!("âŒ {}", p)),
            };
            problems += problems_inc;
            msg.push_str(&format!(
                "  {}: RuntimeSnapshot={} Evaluator={} RenderGraph={} {}\n",
                key, snap, eval_v, graph_v, marker,
            ));
        }
        msg.push_str(&format!("  -> {} property problem(s)\n", problems));

        // CONSUMPTION AUDIT: does each property reach pixels through the full
        // chain Snapshot>Eval>Graph>RendererInput>Raster>GPUTransform?  Built
        // from the same canonical TextRenderIR + EvaluatedTypography the
        // renderer consumes, so it proves end-to-end consumption, not just
        // propagation (see text_render_ir::consumption_matrix).
        if let Some(c) = snap_clip {
            let ir = ner_evaluation::text_render_ir::build_text_render_ir(c);
            let rows = ner_evaluation::text_render_ir::consumption_matrix(
                &ir,
                typo,
                &ir.transform,
                &clip.transform,
            );
            msg.push_str("\n  [CONSUMPTION AUDIT] Snapshot>Eval>Graph>RendererInput>Raster>GPUTransform (Consumed?)\n");
            msg.push_str(&ner_evaluation::text_render_ir::format_consumption_matrix(
                &clip.clip_id,
                &rows,
            ));
        }
    }

    msg.push_str("===============================================");
    msg
}

/// Emit the typography/caption property trace for one frame (Phase 3).
/// OBSERVATIONAL ONLY â€” never renders, never mutates pipeline state.
pub async fn log_typography_property_trace(
    _job_id: &str,
    frame_idx: u64,
    project: &ProjectState,
    evaluated: &EvaluatedFrame,
    graph: &RenderGraph,
) {
    if !diag_enabled() {
        return;
    }
    let msg = typography_trace_message(frame_idx, project, evaluated, graph);
    send_frame(frame_idx, &msg).await;
}

#[cfg(test)]
mod typography_trace_tests {
    use super::*;
    use ner_evaluation::types::{
        AnimationKind, BlendMode, Bounds4, BoxShadow, ClipType as EvalClipType, EvaluatedClip,
        EvaluatedCompositing, EvaluatedTransform, EvaluatedTypography, Glow, LayoutResult,
        LineMetric, Point2D, Stroke, TextGradient, WordAnimation, WordBox, LAYOUT_VERSION,
    };
    use ner_protocol::snapshot::{
        Background, Font, GlobalGrading, TimeRange, Transform as SnapshotTransform,
    };
    use ner_render_graph::types::RenderNode;
    use ner_render_graph::{ColorSpace, RenderGraphBuilder};
    use ner_snapshot::{Clip, ClipType as SnapshotClipType, ProjectState, Track};

    /// snake_case segment â†’ camelCase (`font_family` â†’ `fontFamily`).
    fn seg_to_camel(seg: &str) -> String {
        let mut out = String::new();
        for (i, part) in seg.split('_').enumerate() {
            if part.is_empty() {
                continue;
            }
            if i == 0 {
                out.push_str(part);
            } else {
                out.push_str(&part[..1].to_uppercase());
                out.push_str(&part[1..]);
            }
        }
        out
    }

    /// canonical snake_case dotted path â†’ camelCase dotted path, preserving
    /// array indexes (`words[0].animation.kind` â†’ `words[0].animation.kind`).
    fn path_to_camel(path: &str) -> String {
        path.split('.')
            .map(|seg| match seg.find('[') {
                Some(idx) => format!("{}[{}]", seg_to_camel(&seg[..idx]), &seg[idx..]),
                None => seg_to_camel(seg),
            })
            .collect::<Vec<_>>()
            .join(".")
    }

    /// Full canonical caption typography (style extras + per-word overrides +
    /// per-word animation). Shared by the snapshot details, the evaluated
    /// frame, and (via the builder) the render graph.
    fn caption_typo() -> EvaluatedTypography {
        EvaluatedTypography {
            font_family: "Kalam".to_string(),
            font_size: 56.0,
            font_weight: 700.0,
            color: "#ffee00".to_string(),
            text_align: "left".to_string(),
            background_color: Some("#101418".to_string()),
            background_opacity: 0.85,
            border_radius: 6.0,
            padding: 12.0,
            box_shadow: Some(BoxShadow {
                x: 3.0,
                y: 4.0,
                blur: 8.0,
                color: [0, 0, 0, 128],
            }),
            stroke: Some(Stroke {
                width: 2.5,
                color: [255, 0, 0, 255],
            }),
            text_gradient: Some(TextGradient {
                kind: "linear".to_string(),
                angle: 45.0,
                stops: vec![(-1.0, [0, 255, 0, 255]), (1.0, [255, 0, 255, 255])],
            }),
            glow: Some(Glow {
                amount: 0.8,
                radius: 12.0,
                color: [255, 255, 0, 255],
            }),
            letter_spacing: 1.5,
            line_height: 72.0,
            font_style: "normal".to_string(),
            text_transform: "uppercase".to_string(),
            text_decoration: "none".to_string(),
            word_spacing: 2.0,
            word_break: "normal".to_string(),
            writing_mode: "horizontal-tb".to_string(),
            max_width: 1800.0,
            stroke_layers: vec![],
            glow_layers: vec![],
            shadow_layers: vec![],
            glyph_shadow_layers: vec![],
            outline_layers: vec![],
            background_gradient: None,
            words: vec![WordLayout {
                text: "Hello".to_string(),
                x: 100.0,
                y: 880.0,
                width: 140.0,
                height: 64.0,
                is_active: true,
                color: "#ffee00".to_string(),
                opacity: 1.0,
                font_size: 56.0,
                font_weight: 700.0,
                font_family: "Kalam".to_string(),
                background_color: Some("#101418".to_string()),
                background_opacity: 0.85,
                color_override: Some([255, 0, 255, 255]),
                opacity_override: Some(0.5),
                font_size_override: Some(72.0),
                font_weight_override: Some(300.0),
                font_family_override: Some("Inter".to_string()),
                background_color_override: Some("#0000ff".to_string()),
                background_opacity_override: Some(0.25),
                animation: Some(WordAnimation {
                    kind: AnimationKind::Karaoke,
                    delay_ms: 100.0,
                    duration_ms: 500.0,
                    order: 2,
                }),
                anim_opacity: 0.6,
                anim_offset_x: 10.0,
                anim_offset_y: -5.0,
                anim_scale: 1.1,
                anim_rotation: 0.0,
                font_style: "normal".to_string(),
                rotation: 0.0,
                scale: 1.0,
                offset_x: 0.0,
                offset_y: 0.0,
                skew_x_deg: 0.0,
                skew_y_deg: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                blur: 0.0,
                word_box: Some(WordBox {
                    enabled: true,
                    color: [16, 20, 24, 217],
                    opacity: 0.85,
                    padding_x: 12.0,
                    padding_y: 12.0,
                    radius_tl: 6.0,
                    radius_tr: 6.0,
                    radius_bl: 6.0,
                    radius_br: 6.0,
                    blur: 0.0,
                    border: None,
                    shadow: None,
                    gradient: None,
                }),
                underline: false,
                strikethrough: false,
                word_shadow: None,
                word_glow: None,
                word_stroke: None,
                outline: None,
                word_gradient: None,
                decoration_override: None,
                index: 0,
                line_index: 0,
                position_in_line: 0,
                line_word_count: 1,
                start_ms: 0.0,
                end_ms: f64::MAX,
                is_appeared: true,
                is_keyword: false,
                is_power: false,
                text_align: "center".into(),
                anim_blur: 0.0,
            }],
            canonical_words: None,
            dynamic: None,
            layout: LayoutResult {
                version: LAYOUT_VERSION,
                box_width: 140.0,
                box_height: 64.0,
                baseline: 51.2,
                content_bounds: Bounds4 {
                    x0: 100.0,
                    y0: 880.0,
                    x1: 240.0,
                    y1: 944.0,
                },
                pivot: Point2D { x: 170.0, y: 912.0 },
                line_metrics: vec![LineMetric {
                    line_index: 0,
                    height: 64.0,
                    width: 140.0,
                    start_x: 0.0,
                    start_y: 0.0,
                    word_count: 1,
                }],
                line_count: 1,
                word_count: 1,
                word_behavior: "plain".to_string(),
                layout_hash: String::new(),
            },
            caption_group_box: None,
        }
    }

    /// Snapshot `details` derived from the canonical rows so the raw keys
    /// normalize back onto the canonical namespace (healthy-path round trip).
    fn caption_details(typo: &EvaluatedTypography) -> HashMap<String, serde_json::Value> {
        let mut details = HashMap::new();
        for (k, v) in ner_evaluation::diag::typography_rows(typo) {
            details.insert(path_to_camel(&k), serde_json::Value::String(v));
        }
        details
    }

    fn caption_project(typo: &EvaluatedTypography) -> ProjectState {
        let clip = Clip {
            id: "caption_1".to_string(),
            name: "caption_1".to_string(),
            clip_type: SnapshotClipType::Caption,
            track_id: "t1".to_string(),
            display: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: SnapshotTransform {
                // Mirrors a real parsed snapshot: serde defaults missing
                // anchorX/anchorY to 0.5 (Rust `Default` would give 0.0).
                anchor_x: 0.5,
                anchor_y: 0.5,
                ..SnapshotTransform::default()
            },
            details: caption_details(typo),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        };
        ProjectState {
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration_ms: 1000.0,
            background: Background {
                bg_type: "solid".to_string(),
                value: "#000000".to_string(),
            },
            tracks: vec![Track {
                id: "t1".to_string(),
                track_type: "caption".to_string(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec!["caption_1".to_string()],
            }],
            clips: vec![clip],
            transitions: vec![],
            keyframe_tracks: HashMap::new(),
            fonts: vec![Font {
                name: "Kalam".to_string(),
                post_script_name: "Kalam".to_string(),
                url: None,
            }],
            global_grading: GlobalGrading::default(),
            total_frames: 30,
        }
    }

    fn caption_frame(typo: &EvaluatedTypography) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 1000.0,
            frame_index: 30,
            clips: vec![EvaluatedClip {
                clip_id: "caption_1".to_string(),
                clip_type: EvalClipType::Caption,
                visible: true,
                z_index: 3000,
                transform: EvaluatedTransform {
                    x: 960.0,
                    y: 900.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    width: 0.0,
                    height: 0.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 0.9,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(typo.clone()),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "caption".to_string(),
                track_order: 1,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    fn build_graph(frame: &EvaluatedFrame) -> ner_render_graph::RenderGraph {
        RenderGraphBuilder::build(frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap()
    }

    /// Mutate the graph's caption text node (simulates a lossy stage) and
    /// return the mutated graph.
    fn drop_word_animation(
        mut graph: ner_render_graph::RenderGraph,
    ) -> ner_render_graph::RenderGraph {
        for node in &mut graph.nodes {
            if let RenderNode::Text { typography, .. } = node {
                for w in typography.words.iter_mut() {
                    w.animation = None;
                }
            }
        }
        graph
    }

    fn drift_word_opacity(
        mut graph: ner_render_graph::RenderGraph,
    ) -> ner_render_graph::RenderGraph {
        for node in &mut graph.nodes {
            if let RenderNode::Text { typography, .. } = node {
                for w in typography.words.iter_mut() {
                    w.opacity = 0.5;
                }
            }
        }
        graph
    }

    #[test]
    fn trace_healthy_caption_has_no_problems() {
        let typo = caption_typo();
        let project = caption_project(&typo);
        let frame = caption_frame(&typo);
        let graph = build_graph(&frame);

        let msg = typography_trace_message(0, &project, &frame, &graph);

        // The caption clip is traced and its canonical properties enumerated.
        assert!(
            msg.contains("caption_1"),
            "trace must cover the caption clip"
        );
        assert!(
            msg.contains("words[0].animation.kind"),
            "word animation must be enumerated"
        );
        assert!(
            msg.contains("box_shadow.x"),
            "style extras must be enumerated"
        );
        assert!(
            msg.contains("color_override"),
            "per-word overrides must be enumerated"
        );
        assert!(
            msg.contains("-> 0 property problem(s)"),
            "healthy caption must have zero problems:\n{}",
            msg
        );
        assert!(
            !msg.contains("âŒ"),
            "no loss/drift flags expected on a healthy caption:\n{}",
            msg
        );
    }

    #[test]
    fn trace_geometry_reports_per_stage_spaces() {
        let typo = caption_typo();
        let project = caption_project(&typo);
        let frame = caption_frame(&typo);
        let graph = build_graph(&frame);

        let msg = typography_trace_message(0, &project, &frame, &graph);

        // The geometry block must exist and carry, per stage: coordinate
        // space + origin/center/pivot/bbox.
        assert!(
            msg.contains("[GEOMETRY]"),
            "geometry block must be emitted:\n{}",
            msg
        );
        assert!(
            msg.contains("RuntimeSnapshot space=CanvasAbsolute"),
            "runtime-snapshot line missing:\n{}",
            msg
        );
        assert!(
            msg.contains("Evaluator   space=CanvasAbsolute"),
            "evaluator line missing:\n{}",
            msg
        );
        assert!(
            msg.contains("RenderGraph space=CanvasAbsolute"),
            "graph line missing:\n{}",
            msg
        );

        // RuntimeSnapshot: default transform (0,0,anchor 0.5) on a 1920x1080
        // canvas, no width/height in details -> box falls back to full canvas.
        // v4 contract: transform.x/y IS the box top-left, so the full-canvas
        // box must land at (0,0) — no half-canvas displacement.
        assert!(
            msg.contains("rawTransform=(x=0.0,y=0.0) box=(0.0,0.0,1920.0,1080.0)"),
            "snapshot must report transform.x/y as the box top-left (v4 contract):\n{}",
            msg,
        );
        assert!(
            msg.contains("center=(960.0,540.0) pivot=(960.0,540.0)"),
            "snapshot center/pivot (default transform, full-canvas box):\n{}",
            msg,
        );

        // Evaluator: word block bbox (word centered at 100,880, 140x64),
        // clip transform never fed into layout.
        assert!(
            msg.contains("wordsBBox=(30.0,848.0,170.0,912.0) center=(100.0,880.0)"),
            "evaluator must report the canvas-space word block bbox:\n{}",
            msg,
        );
        assert!(
            msg.contains("implicitPivot=(x+boxW*anchorX=960.0,y+boxH*anchorY=900.0)"),
            "evaluator must report its implicit pivot:\n{}",
            msg,
        );

        // RenderGraph: node placement rect; position derives from clip.transform.
        assert!(
            msg.contains("position=(x=960.0,y=900.0)") && msg.contains("dest=(x="),
            "graph must report the text node placement rect:\n{}",
            msg,
        );
    }

    #[test]
    fn trace_detects_word_animation_loss() {
        let typo = caption_typo();
        let project = caption_project(&typo);
        let frame = caption_frame(&typo);
        let graph = drop_word_animation(build_graph(&frame));

        let msg = typography_trace_message(0, &project, &frame, &graph);

        assert!(
            msg.contains("âŒ LOST IN RenderGraph") && msg.contains("words[0].animation.kind"),
            "dropping the animation must be flagged as lost at the RenderGraph stage:\n{}",
            msg,
        );
        assert!(
            !msg.contains("-> 0 property problem(s)"),
            "problems must be reported:\n{}",
            msg
        );
    }

    #[test]
    fn trace_detects_value_drift() {
        let typo = caption_typo();
        let project = caption_project(&typo);
        let frame = caption_frame(&typo);
        let graph = drift_word_opacity(build_graph(&frame));

        let msg = typography_trace_message(0, &project, &frame, &graph);

        assert!(
            msg.contains("âŒ VALUE CHANGED IN RenderGraph") && msg.contains("words[0].opacity"),
            "a drifted word opacity must be flagged:\n{}",
            msg,
        );
        assert!(
            !msg.contains("-> 0 property problem(s)"),
            "problems must be reported:\n{}",
            msg
        );
    }

    #[test]
    fn trace_caption_canonical_words_survive_render_graph() {
        // A caption with a resolved canonical word bundle: the bundle must be
        // carried verbatim onto RenderNode::Text and traced present at the
        // RenderGraph stage (no more "LOST IN RenderGraph" for canonical_words).
        let mut typo = caption_typo();
        typo.canonical_words = Some(vec![ner_evaluation::canonical::CanonicalWord::from_input(
            ner_evaluation::canonical::CanonicalWordInput::default(),
        )]);
        let project = caption_project(&typo);
        let frame = caption_frame(&typo);
        let graph = build_graph(&frame);

        let msg = typography_trace_message(0, &project, &frame, &graph);

        // The canonical words are present at every stage — no loss flags.
        assert!(
            msg.contains("canonical_words[0].index") && msg.contains("canonical_words[0].text"),
            "canonical word keys must be enumerated:\n{}",
            msg,
        );
        assert!(
            msg.contains("-> 0 property problem(s)"),
            "healthy caption with canonical words must have zero problems:\n{}",
            msg,
        );
    }

    #[test]
    fn caption_group_box_survives_render_graph() {
        // Boxed caption mode (splitBlocks) with a clip-level container box: the
        // group box must flow from the evaluator onto RenderNode::Text and be
        // drawn by the renderer. This is the Phase 4 -> Phase 5 pipeline fix:
        // the executor previously hardcoded caption_group_box: None, silently
        // dropping the container background from real exports.
        let mut typo = caption_typo();
        typo.layout.word_behavior = "splitBlocks".to_string();
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [0, 128, 255, 255],
            opacity: 1.0,
            padding_x: 20.0,
            padding_y: 10.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        });

        let project = caption_project(&typo);
        let frame = caption_frame(&typo);
        let graph = build_graph(&frame);

        let node_box = graph
            .nodes
            .iter()
            .find_map(|n| match n {
                RenderNode::Text { typography, .. } => typography.caption_group_box.clone(),
                _ => None,
            })
            .expect("caption_group_box must reach RenderNode::Text");
        assert_eq!(
            node_box.color,
            [0, 128, 255, 255],
            "group box color must survive"
        );
        assert_eq!(node_box.padding_x, 20.0, "group box padding must survive");

        // The property trace must enumerate it and must not flag it lost/drifted.
        let msg = typography_trace_message(0, &project, &frame, &graph);
        assert!(
            msg.contains("caption_group_box.enabled"),
            "group box must be enumerated in the trace:\n{}",
            msg
        );
        assert!(
            !msg.contains("LOST IN RenderGraph"),
            "group box must not be flagged lost:\n{}",
            msg
        );
    }
}
