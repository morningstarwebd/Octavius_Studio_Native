use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use ner_decoder::FrameProvider;
use ner_evaluation::types::EvaluatedFrame;
use ner_render_graph::builder::RenderGraphBuilder;
use ner_render_graph::types::ColorSpace;

use crate::{RenderedFrame, TimelineRenderer};

use ner_forensic::StageKind;

fn diag_enabled() -> bool {
    std::env::var("EXPORT_DIAG")
        .map(|v| v == "1")
        .unwrap_or(false)
}

fn should_log_frame(frame_idx: u64) -> bool {
    frame_idx == 0 || frame_idx % 15 == 0
}

/// Backend selection: GPU (wgpu) when available, CPU (software) fallback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Backend {
    Gpu,
    Cpu,
}

/// RenderPipeline: GPU-first, CPU-fallback render orchestrator.
///
/// At initialization, attempts to create a wgpu device. If successful,
/// future frames render via the GPU. Otherwise the CPU TimelineRenderer
/// is used as a fallback.
///
/// Accepts an optional `Backend` preference. When `prefer_backend` is
/// `Some(Backend::Cpu)` the GPU is never initialized regardless of
/// adapter availability — use this when preflight determines the GPU
/// executor cannot support the required project features.
pub struct RenderPipeline {
    width: u32,
    height: u32,
    gpu: Option<ner_gpu::RenderGraphExecutor>,
    cpu: TimelineRenderer,
    backend: Backend,
    color_space: ColorSpace,
}

impl RenderPipeline {
    /// Create a new pipeline, attempting GPU initialization.
    /// Falls back to CPU if no GPU adapter is available or init fails.
    ///
    /// When `prefer_backend` is `Some(Backend::Cpu)`, the GPU is
    /// unconditionally skipped — use this when preflight has determined
    /// that the GPU executor lacks support for required features.
    pub async fn new(width: u32, height: u32) -> Self {
        Self::with_backend(width, height, None).await
    }

    /// Create a new pipeline with an explicit backend preference.
    ///
    /// * `None` — auto-detect (GPU preferred, CPU fallback on failure).
    /// * `Some(Backend::Gpu)` — require GPU; fail if unavailable.
    /// * `Some(Backend::Cpu)` — skip GPU unconditionally.
    pub async fn with_backend(width: u32, height: u32, prefer_backend: Option<Backend>) -> Self {
        let force_cpu = matches!(prefer_backend, Some(Backend::Cpu));

        if !force_cpu {
            match ner_gpu::GpuDevice::new().await {
                Ok(Some(gpu_device)) => {
                    tracing::info!(
                        "[PIPELINE] GPU initialized: {} ({:?})",
                        gpu_device.adapter_info.name,
                        gpu_device.adapter_info.device_type,
                    );
                    let executor = ner_gpu::RenderGraphExecutor::new(gpu_device);
                    return Self {
                        width,
                        height,
                        gpu: Some(executor),
                        cpu: TimelineRenderer::new(width, height),
                        backend: Backend::Gpu,
                        color_space: ColorSpace::Srgb,
                    };
                }
                Ok(None) => {
                    tracing::info!("[PIPELINE] No GPU adapter — using CPU renderer");
                }
                Err(e) => {
                    tracing::warn!("[PIPELINE] GPU init failed: {:?} — using CPU renderer", e);
                }
            }
        } else {
            tracing::info!("[PIPELINE] Backend forced to CPU by preflight — GPU skipped");
        }

        Self {
            width,
            height,
            gpu: None,
            cpu: TimelineRenderer::new(width, height),
            backend: Backend::Cpu,
            color_space: ColorSpace::Srgb,
        }
    }

    pub fn backend(&self) -> Backend {
        self.backend
    }

    pub fn has_gpu(&self) -> bool {
        self.gpu.is_some()
    }

    pub fn with_font_store(mut self, font_store: std::sync::Arc<crate::FontStore>) -> Self {
        // Recreate TimelineRenderer with the given font store
        self.cpu =
            TimelineRenderer::new(self.width, self.height).with_font_store(font_store.clone());
        // Pass the same font store to the GPU executor for CPU text rasterization
        if let Some(ref mut gpu) = self.gpu {
            gpu.set_font_store(font_store);
        }
        self
    }

    /// Build the exact RenderGraph this pipeline would render for an evaluated
    /// frame, using the pipeline's configured canvas geometry. Diagnostic-only:
    /// never rendered, so the CPU/GPU path and the executor are untouched.
    pub fn graph_for(&self, evaluated: &EvaluatedFrame) -> ner_render_graph::types::RenderGraph {
        RenderGraphBuilder::build(
            evaluated,
            self.width,
            self.height,
            [0.0, 0.0, 0.0, 1.0], // black background
            self.color_space,
        )
    }

    /// Render a single evaluated frame.
    ///
    /// GPU path: builds a RenderGraph → executes via wgpu → reads back RGBA bytes.
    /// CPU fallback: renders via TimelineRenderer (existing software path).
    pub fn render_frame(
        &mut self,
        evaluated: &EvaluatedFrame,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
    ) -> Result<RenderedFrame> {
        let frame_idx = evaluated.frame_index;
        let log_timing = frame_idx == 0 || frame_idx % 15 == 0;

        // SUBSYSTEM PROBE: Renderer ENTER (frame 0 only)
        if frame_idx == 0 {
            tracing::info!("[DIAG] frame=0 RENDERER ENTER");
        }

        let mut result: Option<RenderedFrame> = None;

        // Forensic: canonical + renderer input stages — serialized canonical
        // word projections and the exact EvaluatedTypography handed to the
        // rasterizers, per text/caption clip.
        if let Some(f) = ner_forensic::forensic() {
            if f.should_capture(evaluated.frame_index) {
                for clip in evaluated.clips.iter().filter(|c| c.typography.is_some()) {
                    if let Some(typo) = &clip.typography {
                        if let Some(canonical_words) = &typo.canonical_words {
                            if let Ok(json) = serde_json::to_value(serde_json::json!({
                                "clipId": clip.clip_id,
                                "canonicalWords": canonical_words,
                            })) {
                                f.record_json(
                                    "canonical",
                                    StageKind::Canonical,
                                    evaluated.frame_index,
                                    &clip.clip_id,
                                    json,
                                );
                            }
                        }
                        if let Ok(json) = serde_json::to_value(typo) {
                            f.record_json(
                                "renderer_input",
                                StageKind::RendererInput,
                                evaluated.frame_index,
                                &clip.clip_id,
                                json,
                            );
                        }
                    }
                }
            }
        }

        if let Some(ref mut gpu) = self.gpu {
            // GPU path
            let t_graph = std::time::Instant::now();
            // Scene background from the evaluator ([u8;4] sRGB bytes); falls
            // back to opaque black for legacy frames without one. The executor
            // seeds its composite accumulator with this color.
            let bg = evaluated.background_color.unwrap_or([0, 0, 0, 255]);
            let graph_background: [f32; 4] = [
                bg[0] as f32 / 255.0,
                bg[1] as f32 / 255.0,
                bg[2] as f32 / 255.0,
                bg[3] as f32 / 255.0,
            ];
            let graph = RenderGraphBuilder::build(
                evaluated,
                self.width,
                self.height,
                graph_background,
                self.color_space,
            );
            let graph_build_ms = t_graph.elapsed().as_millis();
            {
                let kinds: Vec<&str> = graph
                    .nodes
                    .iter()
                    .map(|n| match n {
                        ner_render_graph::types::RenderNode::SolidColor { .. } => "SolidColor",
                        ner_render_graph::types::RenderNode::Transform { .. } => "Transform",
                        ner_render_graph::types::RenderNode::Composite { .. } => "Composite",
                        ner_render_graph::types::RenderNode::EffectStack { .. } => "EffectStack",
                        ner_render_graph::types::RenderNode::Output { .. } => "Output",
                        _ => "Other",
                    })
                    .collect();
                tracing::info!(
                    "[GRAPH_BUILT] nodes={:?} output={}",
                    kinds,
                    graph.output_node
                );
            }

            // Forensic: RenderNode stage (serialized RenderGraph)
            if let Some(f) = ner_forensic::forensic() {
                if f.should_capture(evaluated.frame_index) {
                    if let Ok(json) = serde_json::to_value(&graph) {
                        f.record_json(
                            "rendernode",
                            StageKind::RenderNode,
                            evaluated.frame_index,
                            "",
                            json,
                        );
                    }
                }
            }

            // Stage 7: RenderGraph Dump (diag)
            if diag_enabled() && should_log_frame(evaluated.frame_index) {
                use ner_render_graph::types::RenderNode;
                let node_map: HashMap<&str, &RenderNode> =
                    graph.nodes.iter().map(|n| (n.node_id(), n)).collect();

                // Topological order for display
                let mut in_degree: HashMap<&str, u32> = HashMap::new();
                let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
                for node in &graph.nodes {
                    let nid = node.node_id();
                    in_degree.entry(nid).or_insert(0);
                    adj.entry(nid).or_default();
                }
                for node in &graph.nodes {
                    let nid = node.node_id();
                    let targets: Vec<&str> = match node {
                        RenderNode::Transform { input, .. } => vec![&input.node_id],
                        RenderNode::Crop { input, .. } => vec![&input.node_id],
                        RenderNode::Copy { input, .. } => vec![&input.node_id],
                        RenderNode::EffectStack { input, .. } => vec![&input.node_id],
                        RenderNode::Transition {
                            input_a, input_b, ..
                        } => vec![&input_a.node_id, &input_b.node_id],
                        RenderNode::Composite { layers, .. } => {
                            layers.iter().map(|l| l.input.node_id.as_str()).collect()
                        }
                        RenderNode::Adjustment { input, .. } => vec![&input.node_id],
                        RenderNode::MaskNode { input, .. } => vec![&input.node_id],
                        RenderNode::Output { input, .. } => vec![&input.node_id],
                        _ => vec![],
                    };
                    for target in &targets {
                        if let Some(edges) = adj.get_mut(target) {
                            edges.push(nid);
                            *in_degree.entry(nid).or_insert(0) += 1;
                        }
                    }
                }
                let mut queue: Vec<&str> = in_degree
                    .iter()
                    .filter(|(_, &deg)| deg == 0)
                    .map(|(&id, _)| id)
                    .collect();
                let mut sorted = Vec::new();
                let mut visited = std::collections::HashSet::new();
                while let Some(id) = queue.pop() {
                    if !visited.insert(id) {
                        continue;
                    }
                    sorted.push(id);
                    if let Some(neighbors) = adj.get(id) {
                        for &next in neighbors {
                            if let Some(deg) = in_degree.get_mut(next) {
                                *deg -= 1;
                                if *deg == 0 {
                                    queue.push(next);
                                }
                            }
                        }
                    }
                }

                let mut msg = format!(
                    "========== RENDER GRAPH ==========\nFrame {}\nNodes ({}) | Execution Order ({}):\n\n",
                    evaluated.frame_index, graph.nodes.len(), sorted.len(),
                );
                for (idx, &node_id) in sorted.iter().enumerate() {
                    if let Some(node) = node_map.get(node_id) {
                        let kind = match node {
                            RenderNode::Media { .. } => "Media",
                            RenderNode::Copy { .. } => "Copy",
                            RenderNode::SolidColor { .. } => "SolidColor",
                            RenderNode::Shape { .. } => "Shape",
                            RenderNode::Transform { .. } => "Transform",
                            RenderNode::Crop { .. } => "Crop",
                            RenderNode::EffectStack { .. } => "EffectStack",
                            RenderNode::Transition { .. } => "Transition",
                            RenderNode::Composite { .. } => "Composite",
                            RenderNode::Adjustment { .. } => "Adjustment",
                            RenderNode::MaskNode { .. } => "MaskNode",
                            RenderNode::GlobalGrading { .. } => "GlobalGrading",
                            RenderNode::Output { .. } => "Output",
                            RenderNode::Text { .. } => "Text",
                        };
                        msg.push_str(&format!("#{} {} [{}]\n", idx, node_id, kind));
                    }
                }
                msg.push_str(&format!("Execution Flow: {}\n", sorted.join(" → ")));
                msg.push_str("==================================");
                tracing::info!("{}", msg);
            }

            // Log diagnostic info for first frame
            if evaluated.frame_index == 0 {
                tracing::info!(
                    "[PIPELINE] GPU render: frame=0 nodes={} layers={}",
                    graph.nodes.len(),
                    graph
                        .nodes
                        .iter()
                        .filter(|n| matches!(
                            n,
                            ner_render_graph::types::RenderNode::Composite { .. }
                        ))
                        .count(),
                );
            }

            let t_render = std::time::Instant::now();
            match gpu.execute(&graph, providers, evaluated.frame_index, 0) {
                Ok(rgba) => {
                    let render_ms = t_render.elapsed().as_millis();
                    if log_timing {
                        tracing::info!(
                            "[PIPELINE_TIMING] frame={} graph_build_ms={} gpu_execute_ms={} backend=GPU",
                            frame_idx, graph_build_ms, render_ms,
                        );
                    }
                    if evaluated.frame_index == 0 {
                        tracing::info!(
                            "[PIPELINE] GPU render OK: frame=0 size={}x{} rgba_bytes={}",
                            self.width,
                            self.height,
                            rgba.len()
                        );
                        tracing::info!("[DIAG] frame=0 RENDERER EXIT backend=GPU");
                    }
                    result = Some(RenderedFrame {
                        width: self.width,
                        height: self.height,
                        rgba,
                    });
                }
                Err(e) => {
                    tracing::warn!(
                        "[PIPELINE] GPU render failed for frame {}: {:?} — falling back to CPU",
                        evaluated.frame_index,
                        e
                    );
                    // Fall through to CPU
                }
            }
        }

        // Forensic: GPU readback + CPU reference (cross-backend parity) + final frame
        if let Some(frame) = &result {
            if let Some(f) = ner_forensic::forensic() {
                if f.should_capture(evaluated.frame_index) {
                    f.record_rgba(
                        "gpu_readback",
                        StageKind::GpuReadback,
                        evaluated.frame_index,
                        "",
                        &frame.rgba,
                        frame.width,
                        frame.height,
                        None,
                    );
                    // CPU reference render of the same evaluated frame
                    if let Ok(cpu_ref) = self.cpu.render_frame(evaluated, providers) {
                        f.record_rgba(
                            "cpu_reference",
                            StageKind::Reference,
                            evaluated.frame_index,
                            "",
                            &cpu_ref.rgba,
                            cpu_ref.width,
                            cpu_ref.height,
                            None,
                        );
                    }
                }
            }
            let rendered = result.take().unwrap();
            if let Some(f) = ner_forensic::forensic() {
                if f.should_capture(evaluated.frame_index) {
                    f.record_rgba(
                        "final_frame",
                        StageKind::FinalFrame,
                        evaluated.frame_index,
                        "",
                        &rendered.rgba,
                        rendered.width,
                        rendered.height,
                        None,
                    );
                }
            }
            return Ok(rendered);
        }

        // CPU fallback
        let t_cpu = std::time::Instant::now();
        let result = self.cpu.render_frame(evaluated, providers);
        if log_timing {
            tracing::info!(
                "[PIPELINE_TIMING] frame={} backend=CPU render_ms={}",
                frame_idx,
                t_cpu.elapsed().as_millis(),
            );
        }
        if evaluated.frame_index == 0 {
            tracing::info!("[DIAG] frame=0 RENDERER EXIT backend=CPU");
        }
        if let Some(f) = ner_forensic::forensic() {
            if f.should_capture(evaluated.frame_index) {
                if let Ok(frame) = &result {
                    f.record_rgba(
                        "final_frame",
                        StageKind::FinalFrame,
                        evaluated.frame_index,
                        "",
                        &frame.rgba,
                        frame.width,
                        frame.height,
                        None,
                    );
                }
            }
        }
        result
    }
}
