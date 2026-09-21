//! HTML report generation. Hand-written (no template dependency) so the crate
//! stays lean. The report leads with the Pipeline Verdict and the First
//! Divergence so it is actionable immediately.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::config::ForensicConfig;
use crate::recorder::{Divergence, PairResult, StageFiles, StageKind, StageRecord, StageStatus};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn status_css(status: StageStatus) -> &'static str {
    match status {
        StageStatus::Pass => "pass",
        StageStatus::Fail => "fail",
        StageStatus::Skipped => "skipped",
    }
}

/// Extract sorted word indices from a canonical frame JSON.
fn canonical_word_indices(json: &Value) -> Vec<u64> {
    let mut out = Vec::new();
    if let Some(words) = json.get("canonicalWords").and_then(|v| v.as_array()) {
        for w in words {
            if let Some(idx) = w.get("index").and_then(|v| v.as_u64()) {
                out.push(idx);
            }
        }
    }
    out.sort_unstable();
    out
}

/// Extract word indices from every `Text` node in a rendered graph JSON.
fn rendernode_word_indices(json: &Value) -> Vec<u64> {
    let mut out = Vec::new();
    if let Some(nodes) = json.get("nodes").and_then(|v| v.as_array()) {
        for node in nodes {
            if let Some(obj) = node.as_object() {
                if let Some(Value::Object(fields)) = obj.get("Text") {
                    if let Some(words) = fields.get("words").and_then(|v| v.as_array()) {
                        for w in words {
                            if let Some(idx) = w.get("index").and_then(|v| v.as_u64()) {
                                out.push(idx);
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out
}

/// Extract word indices from renderer input (an `EvaluatedTypography`).
fn renderer_input_word_indices(json: &Value) -> Vec<u64> {
    let mut out = Vec::new();
    if let Some(words) = json.get("words").and_then(|v| v.as_array()) {
        for w in words {
            if let Some(idx) = w.get("index").and_then(|v| v.as_u64()) {
                out.push(idx);
            }
        }
    }
    out.sort_unstable();
    out
}

struct WordPreservation {
    frame: u64,
    rendernode_eq_renderer_input: bool,
    canonical_subset_of_renderer_input: bool,
    canonical: Vec<u64>,
    rendernode: Vec<u64>,
    renderer_input: Vec<u64>,
}

fn collect_word_preservation(records: &[StageRecord]) -> Vec<WordPreservation> {
    let mut by_frame: BTreeMap<u64, WordPreservation> = BTreeMap::new();
    for r in records {
        let entry = by_frame.entry(r.frame).or_insert(WordPreservation {
            frame: r.frame,
            rendernode_eq_renderer_input: true,
            canonical_subset_of_renderer_input: true,
            canonical: Vec::new(),
            rendernode: Vec::new(),
            renderer_input: Vec::new(),
        });
        match r.kind {
            StageKind::Canonical => {
                if let Some(json) = &r.json {
                    entry.canonical = canonical_word_indices(json);
                }
            }
            StageKind::RenderNode => {
                if let Some(json) = &r.json {
                    entry.rendernode = rendernode_word_indices(json);
                }
            }
            StageKind::RendererInput => {
                if let Some(json) = &r.json {
                    entry.renderer_input = renderer_input_word_indices(json);
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<WordPreservation> = by_frame.into_values().collect();
    for e in &mut out {
        e.rendernode_eq_renderer_input = e.rendernode == e.renderer_input;
        if !e.canonical.is_empty() {
            e.canonical_subset_of_renderer_input =
                e.canonical.iter().all(|idx| e.renderer_input.contains(idx));
        } else {
            e.canonical_subset_of_renderer_input = true;
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn render_html(
    config: &ForensicConfig,
    records: &[StageRecord],
    pair_results: &[PairResult],
    divergence: Option<&Divergence>,
    file_map: &HashMap<u64, StageFiles>,
) -> String {
    let verdict = if divergence.is_some() { "FAIL" } else { "PASS" };
    let verdict_css = if divergence.is_some() { "fail" } else { "pass" };

    let mut ordered: Vec<&StageRecord> = records.iter().collect();
    ordered.sort_by_key(|r| r.order);

    // ── Stage table rows ──
    let mut stage_rows = String::new();
    for r in &ordered {
        let files = file_map.get(&r.order);
        let mut links = String::new();
        if let Some(f) = files {
            for (label, name) in [
                ("json", f.json.as_deref()),
                ("rgba", f.rgba.as_deref()),
                ("png", f.png.as_deref()),
            ] {
                if let Some(name) = name {
                    links.push_str(&format!(
                        "<a href=\"{}\" class=\"file-link\">{}</a> ",
                        esc(name),
                        label
                    ));
                }
            }
        }
        let issue_text = if r.issues.is_empty() {
            String::new()
        } else {
            let fatal: Vec<String> = r
                .issues
                .iter()
                .filter(|i| i.severity == crate::validators::Severity::Fatal)
                .map(|i| esc(&format!("{}: {}", i.path, i.message)))
                .collect();
            let warns: Vec<String> = r
                .issues
                .iter()
                .filter(|i| i.severity == crate::validators::Severity::Warning)
                .map(|i| esc(&format!("{}: {}", i.path, i.message)))
                .collect();
            let mut s = String::new();
            if !fatal.is_empty() {
                s.push_str(&format!(
                    "<span class=\"fail\">✗ {}</span> ",
                    fatal.join("; ")
                ));
            }
            if !warns.is_empty() {
                s.push_str(&format!(
                    "<span class=\"warn\">△ {}</span> ",
                    warns.join("; ")
                ));
            }
            s
        };
        let glyph_note = r
            .glyph_metrics
            .as_ref()
            .and_then(|g| g.get("glyphs"))
            .and_then(|g| g.as_array())
            .map(|g| format!("{} glyphs", g.len()))
            .unwrap_or_default();

        stage_rows.push_str(&format!(
            "<tr class=\"{}\"><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td>\
             <td><code>{}</code></td><td>{}</td><td><code>{}</code></td><td>{}{}</td><td>{}</td></tr>",
            status_css(r.status),
            r.order,
            esc(r.stage),
            r.kind.label(),
            r.frame,
            esc(&r.instance),
            r.status_label(),
            r.hash.as_deref().map(|h| esc(h)).unwrap_or_default(),
            issue_text,
            glyph_note,
            links,
        ));
    }

    // ── Pair results ──
    let mut pair_rows = String::new();
    for p in pair_results {
        let (status, detail) = if p.skipped {
            (
                "skipped",
                "no matching RGBA records for this frame".to_string(),
            )
        } else if let Some(d) = &p.diff {
            (
                if p.passed { "pass" } else { "fail" },
                format!(
                    "diff fraction <b>{:.4}</b> / tolerance {:.4} · {} px of {} · first divergent pixel ({}, {}) · max delta {}",
                    d.frac, p.pair.tolerance, d.diff_pixels, d.total_pixels, d.first_x, d.first_y, d.max_delta,
                ),
            )
        } else {
            ("skipped", "no compatible buffers".to_string())
        };
        pair_rows.push_str(&format!(
            "<tr class=\"{}\"><td><code>{}</code> ↔ <code>{}</code></td><td>{:?}</td>\
             <td>{}</td><td>{}</td></tr>",
            status,
            esc(p.pair.stage_a),
            esc(p.pair.stage_b),
            p.frame,
            status.to_uppercase(),
            detail,
        ));
    }

    // ── Word preservation ──
    let mut word_rows = String::new();
    for w in collect_word_preservation(records) {
        let rn = if w.rendernode_eq_renderer_input {
            "pass"
        } else {
            "fail"
        };
        let sub = if w.canonical_subset_of_renderer_input {
            "pass"
        } else {
            "fail"
        };
        word_rows.push_str(&format!(
            "<tr><td>{}</td><td>{} / {}</td><td>{} / {}</td>\
             <td class=\"{}\">{}</td><td class=\"{}\">{}</td></tr>",
            w.frame,
            w.rendernode.len(),
            w.renderer_input.len(),
            w.canonical.len(),
            w.renderer_input.len(),
            rn,
            if w.rendernode_eq_renderer_input {
                "OK"
            } else {
                "MISMATCH"
            },
            sub,
            if w.canonical_subset_of_renderer_input {
                "OK"
            } else {
                "MISSING WORDS"
            },
        ));
    }

    // ── First divergence box ──
    let divergence_html = match divergence {
        Some(d) => format!(
            "<div class=\"divergence-box fail\">\
             <h2>First Divergence</h2>\
             <dl>\
             <dt>Stage</dt><dd><code>{}</code></dd>\
             <dt>Frame</dt><dd>{}</dd>\
             <dt>Instance</dt><dd><code>{}</code></dd>\
             <dt>Reason</dt><dd>{}</dd>\
             <dt>Expected</dt><dd><pre>{}</pre></dd>\
             <dt>Actual</dt><dd><pre>{}</pre></dd>\
             </dl></div>",
            esc(&d.stage),
            d.frame,
            esc(&d.instance),
            esc(&d.reason),
            esc(d.expected.as_deref().unwrap_or("(valid)")),
            esc(d.actual.as_deref().unwrap_or("(none)")),
        ),
        None => format!(
            "<div class=\"divergence-box pass\"><h2>First Divergence</h2>\
             <p>None — every captured stage and pixel pair passed.</p></div>"
        ),
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<title>Forensic Pipeline Report</title>
<style>
 body {{ font-family: -apple-system, "Segoe UI", Roboto, sans-serif; margin: 2rem; color: #1a1a1a; background: #fafafa; }}
 h1 {{ border-bottom: 3px solid #333; padding-bottom: .25rem; }}
 h2 {{ margin-top: 2rem; }}
 code {{ background: #eee; padding: 0 .3em; border-radius: 3px; }}
 pre {{ background: #111; color: #eee; padding: .75rem; border-radius: 6px; overflow-x: auto; }}
 table {{ border-collapse: collapse; width: 100%; margin: .75rem 0; font-size: .85rem; }}
 th, td {{ border: 1px solid #ccc; padding: .4rem .6rem; text-align: left; vertical-align: top; }}
 th {{ background: #e8e8e8; }}
 tr.pass td:first-child {{ border-left: 4px solid #2e7d32; }}
 tr.fail td:first-child {{ border-left: 4px solid #c62828; }}
 tr.skipped td:first-child {{ border-left: 4px solid #9e9e9e; }}
 .verdict {{ font-size: 2rem; font-weight: 700; padding: 1rem 1.5rem; border-radius: 8px; display: inline-block; }}
 .verdict.pass {{ background: #e8f5e9; color: #1b5e20; border: 2px solid #2e7d32; }}
 .verdict.fail {{ background: #ffebee; color: #b71c1c; border: 2px solid #c62828; }}
 .divergence-box {{ border-radius: 8px; padding: 1rem 1.5rem; margin: 1rem 0; }}
 .divergence-box.pass {{ background: #e8f5e9; border: 2px solid #2e7d32; }}
 .divergence-box.fail {{ background: #ffebee; border: 2px solid #c62828; }}
 dl dt {{ font-weight: 600; margin-top: .6rem; }}
 dl dd {{ margin-left: 0; }}
 .file-link {{ display: inline-block; background: #1565c0; color: #fff; padding: .15rem .5rem; border-radius: 4px; text-decoration: none; font-size: .75rem; margin-right: .2rem; }}
 .pass {{ color: #1b5e20; }}
 .fail {{ color: #b71c1c; }}
 .warn {{ color: #e65100; }}
 .meta {{ color: #555; font-size: .85rem; }}
</style>
</head>
<body>
<h1>Forensic Pipeline Report</h1>
<p class="meta">level {level} · frames [{frames}] · out <code>{out}</code> · {count} stage records</p>

<h2>Pipeline Verdict</h2>
<div class="verdict {verdict_css}">{verdict}</div>

{divergence_html}

<h2>Stage Outputs</h2>
<table>
<tr><th>#</th><th>Stage</th><th>Kind</th><th>Frame</th><th>Instance</th><th>Status</th><th>Hash (FNV-1a)</th><th>Issues</th><th>Files</th></tr>
{stage_rows}
</table>

<h2>Pixel Pair Diffs</h2>
<table>
<tr><th>Pair</th><th>Frame</th><th>Status</th><th>Detail</th></tr>
{pair_rows}
</table>

<h2>Word Preservation</h2>
<p class="meta">Canonical word indices must be preserved down to the renderer input. RenderNode vs Renderer Input word sets must match exactly.</p>
<table>
<tr><th>Frame</th><th>RenderNode / RendererInput words</th><th>Canonical / RendererInput words</th><th>RenderNode ↔ RendererInput</th><th>Canonical ⊆ RendererInput</th></tr>
{word_rows}
</table>

<p class="meta">Generated by <code>ner-forensic</code>. Primary reference is the canonical JSON chain; browser pixels are only an optional per-run visual check.</p>
</body>
</html>"#,
        level = config.level,
        frames = config
            .frames
            .iter()
            .map(|f| f.to_string())
            .collect::<Vec<_>>()
            .join(","),
        out = esc(&config.out_dir.display().to_string()),
        count = records.len(),
        verdict_css = verdict_css,
        verdict = verdict,
        divergence_html = divergence_html,
        stage_rows = stage_rows,
        pair_rows = pair_rows,
        word_rows = word_rows,
    )
}

impl StageRecord {
    fn status_label(&self) -> &'static str {
        match self.status {
            StageStatus::Pass => "PASS",
            StageStatus::Fail => "FAIL",
            StageStatus::Skipped => "SKIPPED",
        }
    }
}
