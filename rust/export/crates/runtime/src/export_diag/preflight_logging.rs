use std::collections::HashMap;

use ner_evaluation::feature_registry::{clip_feature_coverage, Coverage};
use ner_evaluation::types::ClipType;
use ner_preflight::capability::CapabilityReport;
use ner_protocol::messages::*;
use ner_protocol::snapshot::ExportSnapshot;
use ner_snapshot::ProjectState;

use super::context::{diag_enabled, send};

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
