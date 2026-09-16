//! The forensic recorder: a generic, thread-safe, opt-in stage recorder.
//!
//! Production stages call `record_json` / `record_rgba` behind a cheap
//! `if forensic().enabled()` guard, so the normal export pipeline is untouched
//! when forensic mode is off. All heavy lifting (validation, hashing, RGBA
//! comparison, PNG/JSON/HTML output) lives here, not in the renderer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde_json::Value;

use crate::compare::{alpha_stats, diff_rgba, RgbaDiff};
use crate::config::{ForensicConfig, RgbaPair};
use crate::hash;
use crate::validators::{
    validate_canonical, validate_renderer_input, validate_rendernode, validate_rgba, Severity,
    ValidationIssue, ValidationReport,
};

/// Classifies a pipeline stage so the right validator runs and the report can
/// group results meaningfully. Generic by design — reusable for any future
/// renderer stage (effects, masks, grading, transitions, compositing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageKind {
    Canonical,
    RenderNode,
    RendererInput,
    CpuRaster,
    GpuUpload,
    GpuReadback,
    Transform,
    Composite,
    FinalFrame,
    Reference,
    GlyphMetrics,
}

impl StageKind {
    pub fn label(self) -> &'static str {
        match self {
            StageKind::Canonical => "Canonical",
            StageKind::RenderNode => "RenderNode",
            StageKind::RendererInput => "Renderer Input",
            StageKind::CpuRaster => "CPU Raster",
            StageKind::GpuUpload => "GPU Upload",
            StageKind::GpuReadback => "GPU Readback",
            StageKind::Transform => "Transform",
            StageKind::Composite => "Composite",
            StageKind::FinalFrame => "Final Frame",
            StageKind::Reference => "Reference",
            StageKind::GlyphMetrics => "Glyph Metrics",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
    Pass,
    Fail,
    Skipped,
}

#[derive(Debug, Clone)]
pub struct RgbaBuffer {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// A single captured stage output (frame-scoped).
#[derive(Debug, Clone)]
pub struct StageRecord {
    pub order: u64,
    pub stage: &'static str,
    pub kind: StageKind,
    pub frame: u64,
    pub instance: String,
    pub status: StageStatus,
    pub issues: Vec<ValidationIssue>,
    pub hash: Option<String>,
    pub json: Option<Value>,
    pub rgba: Option<RgbaBuffer>,
    pub glyph_metrics: Option<Value>,
}

/// Files written for a single stage record (relative to the output dir).
#[derive(Debug, Clone, Default)]
pub struct StageFiles {
    pub json: Option<String>,
    pub rgba: Option<String>,
    pub png: Option<String>,
}

/// Result of one configured RGBA pair comparison.
#[derive(Debug, Clone)]
pub struct PairResult {
    pub pair: RgbaPair,
    pub frame: Option<u64>,
    pub diff: Option<RgbaDiff>,
    pub passed: bool,
    pub skipped: bool,
}

/// The first stage where output diverges — the report's headline.
#[derive(Debug, Clone)]
pub struct Divergence {
    pub stage: String,
    pub frame: u64,
    pub instance: String,
    pub reason: String,
    pub expected: Option<String>,
    pub actual: Option<String>,
}

pub struct ForensicRecorder {
    config: ForensicConfig,
    records: Mutex<Vec<StageRecord>>,
    order: AtomicU64,
}

impl ForensicRecorder {
    pub fn new(config: ForensicConfig) -> Self {
        Self {
            config,
            records: Mutex::new(Vec::new()),
            order: AtomicU64::new(0),
        }
    }

    pub fn enabled(&self) -> bool {
        self.config.enabled
    }

    pub fn level(&self) -> u8 {
        self.config.level
    }

    pub fn should_capture(&self, frame: u64) -> bool {
        self.config.should_capture(frame)
    }

    pub fn config(&self) -> &ForensicConfig {
        &self.config
    }

    fn next_order(&self) -> u64 {
        self.order.fetch_add(1, Ordering::Relaxed)
    }

    fn validate_for(kind: StageKind, json: Option<&Value>) -> ValidationReport {
        match (kind, json) {
            (StageKind::Canonical, Some(v)) => validate_canonical(v),
            (StageKind::RenderNode, Some(v)) => validate_rendernode(v),
            (StageKind::RendererInput, Some(v)) => validate_renderer_input(v),
            _ => ValidationReport::default(),
        }
    }

    /// Record a JSON-only stage (canonical, rendernode, renderer input, ...).
    pub fn record_json(
        &self,
        stage: &'static str,
        kind: StageKind,
        frame: u64,
        instance: &str,
        json: Value,
    ) {
        if !self.enabled() {
            return;
        }
        let report = Self::validate_for(kind, Some(&json));
        let status = if report.pass() {
            StageStatus::Pass
        } else {
            StageStatus::Fail
        };
        self.records.lock().unwrap().push(StageRecord {
            order: self.next_order(),
            stage,
            kind,
            frame,
            instance: instance.to_string(),
            status,
            issues: report.issues,
            hash: Some(hash::json_hash(&json)),
            json: Some(json),
            rgba: None,
            glyph_metrics: None,
        });
    }

    /// Record an RGBA stage (CPU raster, GPU upload/readback, final frame, ...).
    ///
    /// `meta` is an optional JSON payload describing the buffer (e.g. the
    /// renderer input). Raw bytes are kept only at level ≥ 2; at level 1 only
    /// the hash is retained. PNGs are materialized at report time (level ≥ 3).
    pub fn record_rgba(
        &self,
        stage: &'static str,
        kind: StageKind,
        frame: u64,
        instance: &str,
        bytes: &[u8],
        width: u32,
        height: u32,
        meta: Option<Value>,
    ) {
        if !self.enabled() {
            return;
        }
        let report = validate_rgba(bytes, width, height);
        let status = if report.pass() {
            StageStatus::Pass
        } else {
            StageStatus::Fail
        };
        let rgba = if self.level() >= 2 {
            Some(RgbaBuffer {
                width,
                height,
                bytes: bytes.to_vec(),
            })
        } else {
            None
        };
        // F3: attach deterministic alpha statistics to every RGBA stage so the
        // report answers "did it paint anything, and where" without a PNG diff.
        let meta = {
            let mut obj = meta.unwrap_or_else(|| serde_json::json!({}));
            if let Some(stats) = alpha_stats(bytes, width, height) {
                obj["alpha_stats"] = serde_json::json!({
                    "total_pixels": stats.total_pixels,
                    "nonzero_alpha_pixels": stats.nonzero_alpha_pixels,
                    "opaque_pixels": stats.opaque_pixels,
                    "partial_alpha_pixels": stats.partial_alpha_pixels,
                    "coverage": stats.coverage,
                    "bbox": stats.bbox,
                });
            }
            obj
        };
        self.records.lock().unwrap().push(StageRecord {
            order: self.next_order(),
            stage,
            kind,
            frame,
            instance: instance.to_string(),
            status,
            issues: report.issues,
            hash: Some(hash::rgba_hash(bytes)),
            json: Some(meta),
            rgba,
            glyph_metrics: None,
        });
    }

    /// Record full per-glyph metrics (level ≥ 4 only).
    pub fn record_glyph_metrics(&self, frame: u64, instance: &str, metrics: Value) {
        if !self.enabled() || self.level() < 4 {
            return;
        }
        self.records.lock().unwrap().push(StageRecord {
            order: self.next_order(),
            stage: "glyph_metrics",
            kind: StageKind::GlyphMetrics,
            frame,
            instance: instance.to_string(),
            status: StageStatus::Pass,
            issues: Vec::new(),
            hash: Some(hash::json_hash(&metrics)),
            json: None,
            rgba: None,
            glyph_metrics: Some(metrics),
        });
    }

    pub fn records(&self) -> Vec<StageRecord> {
        self.records.lock().unwrap().clone()
    }

    pub fn clear(&self) {
        self.records.lock().unwrap().clear();
    }

    /// Run every configured RGBA pair comparison over the captured records.
    pub fn compare_pairs(&self) -> Vec<PairResult> {
        let records = self.records.lock().unwrap();
        let mut results: Vec<PairResult> = Vec::new();
        for pair in &self.config.pairs {
            let a_records: Vec<&StageRecord> = records
                .iter()
                .filter(|r| r.stage == pair.stage_a && r.rgba.is_some())
                .collect();
            let b_records: Vec<&StageRecord> = records
                .iter()
                .filter(|r| r.stage == pair.stage_b && r.rgba.is_some())
                .collect();
            if a_records.is_empty() || b_records.is_empty() {
                results.push(PairResult {
                    pair: pair.clone(),
                    frame: None,
                    diff: None,
                    passed: true,
                    skipped: true,
                });
                continue;
            }
            for a in &a_records {
                for b in &b_records {
                    if a.frame != b.frame {
                        continue;
                    }
                    let instance_ok =
                        a.instance == b.instance || a.instance.is_empty() || b.instance.is_empty();
                    if !instance_ok {
                        continue;
                    }
                    let a_buf = a.rgba.as_ref().unwrap();
                    let b_buf = b.rgba.as_ref().unwrap();
                    if a_buf.width != b_buf.width || a_buf.height != b_buf.height {
                        continue;
                    }
                    if let Some(diff) =
                        diff_rgba(&a_buf.bytes, &b_buf.bytes, a_buf.width, a_buf.height)
                    {
                        results.push(PairResult {
                            pair: pair.clone(),
                            frame: Some(a.frame),
                            diff: Some(diff.clone()),
                            passed: diff.passed(pair.tolerance),
                            skipped: false,
                        });
                        break;
                    }
                }
            }
        }
        results
    }

    fn pair_order(&self, stage_a: &str, stage_b: &str) -> u64 {
        let records = self.records.lock().unwrap();
        records
            .iter()
            .filter(|r| r.stage == stage_a || r.stage == stage_b)
            .map(|r| r.order)
            .min()
            .unwrap_or(u64::MAX)
    }

    /// Animation progression contract: if the `canonical` stage was captured on
    /// multiple frames, consecutive frames MUST produce different canonical
    /// hashes. Identical hashes mean the animation time is frozen upstream.
    fn animation_contract_violation(&self) -> Option<Divergence> {
        let records = self.records.lock().unwrap();
        let mut canon: Vec<&StageRecord> = records
            .iter()
            .filter(|r| r.stage == "canonical" && r.hash.is_some())
            .collect();
        canon.sort_by_key(|r| r.frame);
        if canon.len() < 2 {
            return None;
        }
        for pair in canon.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.hash == b.hash {
                return Some(Divergence {
                    stage: "canonical (animation contract)".to_string(),
                    frame: b.frame,
                    instance: String::new(),
                    reason: format!(
                        "ANIMATION_FROZEN: canonical hash unchanged between frame {} and frame {}",
                        a.frame, b.frame
                    ),
                    expected: Some(format!("hash differs from frame {}", a.frame)),
                    actual: Some(format!(
                        "hash {} == frame {} hash",
                        a.hash.as_deref().unwrap_or("?"),
                        a.frame
                    )),
                });
            }
        }
        None
    }

    /// The single earliest divergence across validation failures, pixel-pair
    /// failures, and the animation-frozen contract.
    pub fn first_divergence(&self) -> Option<Divergence> {
        let mut candidates: Vec<(u64, Divergence)> = Vec::new();

        let records = self.records.lock().unwrap();
        for r in records.iter() {
            if r.status == StageStatus::Fail {
                let reason = r
                    .issues
                    .iter()
                    .find(|i| i.severity == Severity::Fatal)
                    .map(|i| format!("{}: {}", i.path, i.message))
                    .unwrap_or_else(|| "stage failed validation".to_string());
                candidates.push((
                    r.order,
                    Divergence {
                        stage: r.stage.to_string(),
                        frame: r.frame,
                        instance: r.instance.clone(),
                        reason: reason.clone(),
                        expected: Some("valid stage output".to_string()),
                        actual: Some(reason),
                    },
                ));
            }
        }
        drop(records);

        for pr in self.compare_pairs() {
            if !pr.skipped && !pr.passed {
                if let (Some(frame), Some(d)) = (pr.frame, pr.diff) {
                    let order = self.pair_order(pr.pair.stage_a, pr.pair.stage_b);
                    candidates.push((
                        order,
                        Divergence {
                            stage: format!("{} ↔ {}", pr.pair.stage_a, pr.pair.stage_b),
                            frame,
                            instance: String::new(),
                            reason: format!(
                                "pixel diff {:.4} exceeds tolerance {:.4} (first divergent pixel at ({}, {}), max per-channel delta {})",
                                d.frac, pr.pair.tolerance, d.first_x, d.first_y, d.max_delta,
                            ),
                            expected: Some(format!("≤ {:.4} differing-pixel fraction", pr.pair.tolerance)),
                            actual: Some(format!("{:.4} ({}/{} px)", d.frac, d.diff_pixels, d.total_pixels)),
                        },
                    ));
                }
            }
        }

        if let Some(v) = self.animation_contract_violation() {
            let order = self.pair_order("canonical", "canonical");
            candidates.push((order, v));
        }

        candidates.sort_by_key(|(o, _)| *o);
        candidates.into_iter().next().map(|(_, d)| d)
    }

    pub fn verdict(&self) -> &'static str {
        if self.first_divergence().is_some() {
            "FAIL"
        } else {
            "PASS"
        }
    }

    fn write_png(path: &Path, bytes: &[u8], width: u32, height: u32) -> anyhow::Result<()> {
        image::save_buffer(path, bytes, width, height, image::ColorType::Rgba8)?;
        Ok(())
    }

    /// Persist all captured stage output to `out_dir` and write `report.html`.
    /// Returns the path of the HTML report.
    pub fn write_report(&self) -> anyhow::Result<PathBuf> {
        let dir = &self.config.out_dir;
        std::fs::create_dir_all(dir)?;

        let records = self.records();
        let mut file_map: HashMap<u64, StageFiles> = HashMap::new();

        for record in &records {
            let mut files = StageFiles::default();
            let base = format!("f{:04}_{:04}_{}", record.frame, record.order, record.stage);
            let suffix = if record.instance.is_empty() {
                String::new()
            } else {
                format!("_{}", sanitize(&record.instance))
            };

            if let Some(json) = &record.json {
                let name = format!("{base}{suffix}.json");
                std::fs::write(dir.join(&name), serde_json::to_string_pretty(json)?)?;
                files.json = Some(name);
            }
            if let Some(rgba) = &record.rgba {
                let name = format!("{base}{suffix}.rgba");
                std::fs::write(dir.join(&name), &rgba.bytes)?;
                files.rgba = Some(name);
                if self.level() >= 3 {
                    let png_name = format!("{base}{suffix}.png");
                    if let Err(e) =
                        Self::write_png(&dir.join(&png_name), &rgba.bytes, rgba.width, rgba.height)
                    {
                        tracing::warn!("[FORENSIC] PNG write failed for {}: {e}", png_name);
                    } else {
                        files.png = Some(png_name);
                    }
                }
            }
            if let Some(metrics) = &record.glyph_metrics {
                let name = format!("{base}{suffix}_glyphs.json");
                std::fs::write(dir.join(&name), serde_json::to_string_pretty(metrics)?)?;
                files.json = Some(name);
            }
            file_map.insert(record.order, files);
        }

        let pair_results = self.compare_pairs();
        let divergence = self.first_divergence();
        let summary = build_summary(&self.config, &records, &pair_results, divergence.as_ref());
        std::fs::write(
            dir.join("summary.json"),
            serde_json::to_string_pretty(&summary)?,
        )?;

        let html = crate::report::render_html(
            &self.config,
            &records,
            &pair_results,
            divergence.as_ref(),
            &file_map,
        );
        let report_path = dir.join("report.html");
        std::fs::write(&report_path, html)?;
        tracing::info!(
            "[FORENSIC] report written to {} ({} records, verdict {})",
            report_path.display(),
            records.len(),
            self.verdict(),
        );
        Ok(report_path)
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn build_summary(
    config: &ForensicConfig,
    records: &[StageRecord],
    pair_results: &[PairResult],
    divergence: Option<&Divergence>,
) -> Value {
    serde_json::json!({
        "level": config.level,
        "frames": config.frames.iter().collect::<Vec<_>>(),
        "stageCount": records.len(),
        "verdict": if divergence.is_some() { "FAIL" } else { "PASS" },
        "firstDivergence": divergence.map(|d| serde_json::json!({
            "stage": d.stage,
            "frame": d.frame,
            "instance": d.instance,
            "reason": d.reason,
        })),
        "pairs": pair_results.iter().map(|p| serde_json::json!({
            "a": p.pair.stage_a,
            "b": p.pair.stage_b,
            "tolerance": p.pair.tolerance,
            "frame": p.frame,
            "skipped": p.skipped,
            "passed": p.passed,
            "diffFraction": p.diff.as_ref().map(|d| d.frac),
            "diffPixels": p.diff.as_ref().map(|d| d.diff_pixels),
            "maxDelta": p.diff.as_ref().map(|d| d.max_delta),
        })).collect::<Vec<_>>(),
        "stages": records.iter().map(|r| serde_json::json!({
            "order": r.order,
            "stage": r.stage,
            "kind": r.kind.label(),
            "frame": r.frame,
            "instance": r.instance,
            "status": match r.status {
                StageStatus::Pass => "PASS",
                StageStatus::Fail => "FAIL",
                StageStatus::Skipped => "SKIPPED",
            },
            "hash": r.hash,
            "issues": r.issues.iter().map(|i| serde_json::json!({
                "path": i.path,
                "severity": match i.severity {
                    Severity::Fatal => "fatal",
                    Severity::Warning => "warning",
                },
                "message": i.message,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}
