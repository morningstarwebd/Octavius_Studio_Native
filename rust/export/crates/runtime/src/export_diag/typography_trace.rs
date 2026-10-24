use std::collections::{BTreeMap, BTreeSet, HashMap};

use ner_evaluation::types::{
    ClipType, EvaluatedClip, EvaluatedFrame, EvaluatedTypography, WordLayout,
};
use ner_render_graph::types::{RenderGraph, RenderNode};
use ner_snapshot::ProjectState;

use super::context::{diag_enabled, send_frame};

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
pub fn typography_trace_message(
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

