use std::collections::{BTreeMap, BTreeSet, HashMap};

use ner_evaluation::types::EvaluatedFrame;
use ner_protocol::messages::*;
use ner_render_graph::types::{EffectOp, RenderGraph, RenderNode};

use super::context::{
    average_rgba, diag_enabled, full_checksum, send, send_frame, should_log_frame, ExportDiagnosticState, StageStatus,
};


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

