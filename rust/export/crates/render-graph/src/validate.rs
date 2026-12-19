use std::collections::{HashMap, HashSet};

use crate::types::*;

#[derive(Debug)]
pub enum RenderGraphValidationError {
    FormatContractMismatch { format: WorkingFormat, alpha: AlphaMode, color: ColorSpace },
    OutputNodeNotFound(String),
    PortTargetsMissingNode {
        port_node_id: String,
        target_id: String,
    },
    CycleDetected,
    NegativeDimension {
        node_id: String,
        dimension: String,
        value: f64,
    },
    NanValue {
        node_id: String,
        field: String,
    },
    EmptyLayers {
        node_id: String,
    },
    DuplicateNodeId(String),
    /// Phase D4 invariant: a `RenderNode::Text` must carry the exact
    /// IR-derived `EvaluatedTypography` its source clip produced — no
    /// re-synthesis, projection or field edit between Evaluator and renderer.
    RendererInputDrift {
        node_id: String,
        clip_id: String,
        drifted_fields: Vec<String>,
        missing_source_clip: bool,
    },
}

impl std::fmt::Display for RenderGraphValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderGraphValidationError::FormatContractMismatch { format, alpha, color } => write!(f, "graph {:?} requires {:?} alpha and {:?} colour, got {:?} and {:?}", format, format.alpha_mode(), format.color_space(), alpha, color),
            RenderGraphValidationError::OutputNodeNotFound(id) => {
                write!(f, "Output node '{}' not found in node list", id)
            }
            RenderGraphValidationError::PortTargetsMissingNode {
                port_node_id,
                target_id,
            } => {
                write!(
                    f,
                    "Port '{}' references missing node '{}'",
                    port_node_id, target_id
                )
            }
            RenderGraphValidationError::CycleDetected => {
                write!(f, "RenderGraph contains a cycle")
            }
            RenderGraphValidationError::NegativeDimension {
                node_id,
                dimension,
                value,
            } => {
                write!(
                    f,
                    "Node '{}' has negative {}: {}",
                    node_id, dimension, value
                )
            }
            RenderGraphValidationError::NanValue { node_id, field } => {
                write!(f, "Node '{}' has NaN in field '{}'", node_id, field)
            }
            RenderGraphValidationError::EmptyLayers { node_id } => {
                write!(f, "Composite node '{}' has no layers", node_id)
            }
            RenderGraphValidationError::DuplicateNodeId(id) => {
                write!(f, "Duplicate node ID '{}'", id)
            }
            RenderGraphValidationError::RendererInputDrift {
                node_id,
                clip_id,
                drifted_fields,
                missing_source_clip,
            } => {
                if *missing_source_clip {
                    write!(
                        f,
                        "Text node '{}' has no matching source clip '{}'",
                        node_id, clip_id
                    )
                } else {
                    write!(
                        f,
                        "Text node '{}' drifted from source clip '{}': {:?}",
                        node_id, clip_id, drifted_fields
                    )
                }
            }
        }
    }
}

impl std::error::Error for RenderGraphValidationError {}

/// Validate a RenderGraph before execution.
/// Returns Ok(()) if the graph is valid, or the first error encountered.
pub fn validate(graph: &RenderGraph) -> Result<(), RenderGraphValidationError> {
    if graph.alpha_mode != graph.working_format.alpha_mode()
        || graph.color_space != graph.working_format.color_space() {
        return Err(RenderGraphValidationError::FormatContractMismatch {
            format: graph.working_format, alpha: graph.alpha_mode, color: graph.color_space,
        });
    }
    let mut node_ids = HashSet::new();
    let mut id_to_index: HashMap<&str, usize> = HashMap::new();

    // Phase 1: Check for duplicate IDs and collect all IDs
    for (idx, node) in graph.nodes.iter().enumerate() {
        let nid = node.node_id();
        if !node_ids.insert(nid.to_string()) {
            return Err(RenderGraphValidationError::DuplicateNodeId(nid.to_string()));
        }
        id_to_index.insert(nid, idx);
    }

    // Phase 2: Verify output node exists
    if !node_ids.contains(graph.output_node.as_str()) {
        return Err(RenderGraphValidationError::OutputNodeNotFound(
            graph.output_node.clone(),
        ));
    }

    // Phase 3: Verify all port targets exist
    for node in &graph.nodes {
        // Collect all port targets from this node
        let ports: Vec<&str> = match node {
            RenderNode::Transform { input, .. } => vec![&input.node_id],
            RenderNode::Crop { input, .. } => vec![&input.node_id],
            RenderNode::EffectStack { input, .. } => vec![&input.node_id],
            RenderNode::Transition {
                input_a, input_b, ..
            } => vec![&input_a.node_id, &input_b.node_id],
            RenderNode::Composite { layers, .. } => {
                layers.iter().map(|l| l.input.node_id.as_str()).collect()
            }
            RenderNode::Adjustment { input, .. } => vec![&input.node_id],
            RenderNode::MaskNode { input, .. } => vec![&input.node_id],
            RenderNode::GlobalGrading { input, .. } => vec![&input.node_id],
            RenderNode::Output { input, .. } => vec![&input.node_id],
            RenderNode::Media { .. }
            | RenderNode::SolidColor { .. }
            | RenderNode::Shape { .. }
            | RenderNode::Text { .. }
            | RenderNode::Copy { .. } => vec![],
        };

        for target in &ports {
            if !node_ids.contains(*target) && *target != "__composite_accumulator" {
                return Err(RenderGraphValidationError::PortTargetsMissingNode {
                    port_node_id: node.node_id().to_string(),
                    target_id: (*target).to_string(),
                });
            }
        }
    }

    // Phase 4: Check for NaN values in numeric fields
    for node in &graph.nodes {
        check_nan(node)?;
    }

    // Phase 5: Check for non-negative dimensions where expected
    for node in &graph.nodes {
        check_dimensions(node)?;
    }

    // Phase 6: Check for empty composites
    for node in &graph.nodes {
        if let RenderNode::Composite { node_id, layers } = node {
            if layers.is_empty() {
                return Err(RenderGraphValidationError::EmptyLayers {
                    node_id: node_id.clone(),
                });
            }
        }
    }

    // Phase 7: Topological sort to detect cycles
    let sorted = topological_sort(&graph.nodes, &id_to_index)?;
    // Ensure output is last (or at least reachable)
    let output_idx = id_to_index[graph.output_node.as_str()];
    if !sorted.contains(&output_idx) {
        return Err(RenderGraphValidationError::OutputNodeNotFound(
            graph.output_node.clone(),
        ));
    }

    Ok(())
}

fn check_nan(node: &RenderNode) -> Result<(), RenderGraphValidationError> {
    let nid = node.node_id();
    let props: Vec<(&str, f64)> = match node {
        RenderNode::Media {
            local_time_ms,
            width,
            height,
            temporal_blend,
            ..
        } => {
            let mut props = vec![
                ("local_time_ms", *local_time_ms),
                ("width", *width as f64),
                ("height", *height as f64),
            ];
            if let Some(blend) = temporal_blend {
                props.push((
                    "temporal_blend.neighbour_time_ms",
                    blend.neighbour_time_ms,
                ));
                props.push(("temporal_blend.weight", blend.weight as f64));
            }
            props
        }
        RenderNode::SolidColor { .. } | RenderNode::Copy { .. } => vec![],
        RenderNode::Shape {
            border_radius_norm, ..
        } => vec![("border_radius_norm", *border_radius_norm as f64)],
        RenderNode::Transform {
            x,
            y,
            scale_x,
            scale_y,
            rotate,
            anchor_x,
            anchor_y,
            ..
        } => {
            vec![
                ("x", *x),
                ("y", *y),
                ("scale_x", *scale_x),
                ("scale_y", *scale_y),
                ("rotate", *rotate),
                ("anchor_x", *anchor_x),
                ("anchor_y", *anchor_y),
            ]
        }
        RenderNode::Crop {
            top,
            right,
            bottom,
            left,
            ..
        } => {
            vec![
                ("top", *top),
                ("right", *right),
                ("bottom", *bottom),
                ("left", *left),
            ]
        }
        RenderNode::EffectStack { .. } => vec![],
        RenderNode::Transition { progress, .. } => vec![("progress", *progress)],
        RenderNode::Composite { .. } => vec![],
        RenderNode::Adjustment { opacity, .. } => vec![("opacity", *opacity)],
        RenderNode::Text {
            position_x,
            position_y,
            opacity,
            ..
        } => {
            vec![
                ("position_x", *position_x),
                ("position_y", *position_y),
                ("opacity", *opacity),
            ]
        }
        RenderNode::MaskNode { .. } => vec![],
        RenderNode::GlobalGrading { .. } => vec![],
        RenderNode::Output { .. } => vec![],
    };
    for (field, value) in props {
        if value.is_nan() {
            return Err(RenderGraphValidationError::NanValue {
                node_id: nid.to_string(),
                field: field.to_string(),
            });
        }
    }
    Ok(())
}

fn check_dimensions(node: &RenderNode) -> Result<(), RenderGraphValidationError> {
    let nid = node.node_id();
    match node {
        RenderNode::Media { width, height, .. } => {
            if *width < 0.0 {
                return Err(RenderGraphValidationError::NegativeDimension {
                    node_id: nid.to_string(),
                    dimension: "width".to_string(),
                    value: *width as f64,
                });
            }
            if *height < 0.0 {
                return Err(RenderGraphValidationError::NegativeDimension {
                    node_id: nid.to_string(),
                    dimension: "height".to_string(),
                    value: *height as f64,
                });
            }
        }
        RenderNode::SolidColor { width, height, .. } => {
            if *width < 0.0 {
                return Err(RenderGraphValidationError::NegativeDimension {
                    node_id: nid.to_string(),
                    dimension: "width".to_string(),
                    value: *width as f64,
                });
            }
            if *height < 0.0 {
                return Err(RenderGraphValidationError::NegativeDimension {
                    node_id: nid.to_string(),
                    dimension: "height".to_string(),
                    value: *height as f64,
                });
            }
        }
        RenderNode::Shape {
            width,
            height,
            border_radius_norm,
            ..
        } => {
            if *width < 0.0 {
                return Err(RenderGraphValidationError::NegativeDimension {
                    node_id: nid.to_string(),
                    dimension: "width".to_string(),
                    value: *width as f64,
                });
            }
            if *height < 0.0 {
                return Err(RenderGraphValidationError::NegativeDimension {
                    node_id: nid.to_string(),
                    dimension: "height".to_string(),
                    value: *height as f64,
                });
            }
            if !(0.0..=1.0).contains(border_radius_norm) {
                return Err(RenderGraphValidationError::NanValue {
                    node_id: nid.to_string(),
                    field: "border_radius_norm".to_string(),
                });
            }
        }
        _ => {}
    }
    Ok(())
}

/// Phase D4 invariant: every `RenderNode::Text` must carry the EXACT
/// IR-derived `EvaluatedTypography` its source clip produced. The node's
/// `clip_id` points back at the source clip; any field that differs means
/// something re-synthesised, projected or edited typography between the
/// Evaluator and the renderer — which is forbidden (single render contract).
///
/// `source` is the `EvaluatedFrame` the graph was built from. Missing source
/// clip/typography is reported too (it means the node no longer corresponds
/// to an evaluated clip). Returns the first drift found; Ok(()) when all text
/// nodes match their source verbatim.
pub fn validate_renderer_input(
    nodes: &[RenderNode],
    source: &ner_evaluation::types::EvaluatedFrame,
) -> Result<(), RenderGraphValidationError> {
    for node in nodes {
        if let RenderNode::Text {
            node_id,
            clip_id,
            typography,
            ..
        } = node
        {
            let src = source
                .clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
                .and_then(|c| c.typography.as_ref());
            match src {
                Some(src_typo) => {
                    let diff = ner_evaluation::diag::typography_field_diff(src_typo, typography);
                    if !diff.is_empty() {
                        return Err(RenderGraphValidationError::RendererInputDrift {
                            node_id: node_id.clone(),
                            clip_id: clip_id.clone(),
                            drifted_fields: diff
                                .iter()
                                .map(|(k, a, b)| format!("{}: source={} renderer={}", k, a, b))
                                .collect(),
                            missing_source_clip: false,
                        });
                    }
                }
                None => {
                    return Err(RenderGraphValidationError::RendererInputDrift {
                        node_id: node_id.clone(),
                        clip_id: clip_id.clone(),
                        drifted_fields: vec![],
                        missing_source_clip: true,
                    });
                }
            }
        }
    }
    Ok(())
}

fn topological_sort(
    nodes: &[RenderNode],
    id_to_index: &HashMap<&str, usize>,
) -> Result<Vec<usize>, RenderGraphValidationError> {
    let n = nodes.len();
    let mut in_degree = vec![0u32; n];
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];

    // Build adjacency list based on port references
    for (idx, node) in nodes.iter().enumerate() {
        let targets: Vec<&str> = match node {
            RenderNode::Transform { input, .. } => vec![&input.node_id],
            RenderNode::Crop { input, .. } => vec![&input.node_id],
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
            // Skip placeholder targets (like __composite_accumulator)
            if *target == "__composite_accumulator" {
                continue;
            }
            if let Some(&target_idx) = id_to_index.get(target) {
                // Edge: target → idx (target must execute before idx)
                adj[target_idx].push(idx);
                in_degree[idx] += 1;
            }
        }
    }

    // Kahn's algorithm
    let mut queue: Vec<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
    let mut sorted = Vec::with_capacity(n);

    while let Some(idx) = queue.pop() {
        sorted.push(idx);
        for &next in &adj[idx] {
            in_degree[next] -= 1;
            if in_degree[next] == 0 {
                queue.push(next);
            }
        }
    }

    if sorted.len() != n {
        return Err(RenderGraphValidationError::CycleDetected);
    }

    Ok(sorted)
}
