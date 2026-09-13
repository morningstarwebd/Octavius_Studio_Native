//! Generic forensic subsystem for the export render pipeline.
//!
//! Opt-in via environment (`EXPORT_FORENSIC=1`, `EXPORT_FORENSIC_LEVEL=1..4`,
//! `EXPORT_FORENSIC_FRAMES=0,5,10,...`, `EXPORT_FORENSIC_DIR`). When disabled
//! the recorder is never initialized, so the hot path cost is a single atomic
//! read per guard. When enabled, every pipeline stage can record JSON / RGBA /
//! FNV-1a hashes behind `if forensic().enabled()`; `write_report()` emits a
//! first-divergence HTML report.
//!
//! The subsystem is deliberately *generic* — it knows nothing about text,
//! captions, media, or effects. Stages are arbitrary names, validators run on
//! `serde_json::Value` / raw RGBA, so the same machinery is reusable for
//! transitions, effects, masks, grading, and any future rendering feature.

pub mod compare;
pub mod config;
pub mod hash;
pub mod property_trace;
pub mod recorder;
pub mod report;
pub mod validators;

pub use config::{default_pairs, ForensicConfig, RgbaPair};
pub use property_trace::{
    TraceStage, TraceStatus,
};
pub use recorder::{
    Divergence, ForensicRecorder, PairResult, RgbaBuffer, StageFiles, StageKind, StageRecord,
    StageStatus,
};
pub use validators::{Severity, ValidationIssue, ValidationReport};

use std::sync::OnceLock;

static RECORDER: OnceLock<Option<ForensicRecorder>> = OnceLock::new();

/// Initialize the process-global recorder from a config. Safe to call multiple
/// times — the first call wins (OnceLock). Call unconditionally at startup;
/// a disabled config stores `None` so `forensic()` returns `None` deterministically.
pub fn init(config: ForensicConfig) {
    let recorder = if config.enabled {
        Some(ForensicRecorder::new(config))
    } else {
        None
    };
    let _ = RECORDER.set(recorder);
}

/// Access the active recorder, if forensic mode is enabled and initialized.
pub fn forensic() -> Option<&'static ForensicRecorder> {
    RECORDER.get().and_then(|r| r.as_ref())
}

/// True when full glyph metrics (level ≥ 4) are requested.
pub fn glyph_level_enabled() -> bool {
    forensic().map(|f| f.level() >= 4).unwrap_or(false)
}

// ─── Glyph metrics collection (level 4) ─────────────────────────────────────
//
// The CPU text rasterizer pushes one entry per glyph into a thread-local buffer
// and flushes once per `render_text` call, so no renderer signatures change and
// there is zero allocation when forensic mode is off.

/// One glyph's raster metrics, captured at the exact pixel position the CPU
/// rasterizer composites it at.
#[derive(Debug, Clone)]
pub struct GlyphMetric {
    pub char_: char,
    pub glyph_id: u16,
    pub advance: f32,
    pub bounds_min_x: f32,
    pub bounds_min_y: f32,
    pub bounds_width: f32,
    pub bounds_height: f32,
    pub x: f64,
    pub y: f64,
    pub ppem: f32,
    /// The horizontal cursor position before this glyph (word.x + accumulated advances).
    pub cursor_x: f64,
    /// The baseline y-position (word.y + off_y).
    pub baseline_y: f64,
}

thread_local! {
    static GLYPH_BUF: std::cell::RefCell<Vec<serde_json::Value>> =
        std::cell::RefCell::new(Vec::new());
}

/// Begin a new glyph-metrics frame (called once per `render_text`).
pub fn begin_glyph_frame() {
    if !glyph_level_enabled() {
        return;
    }
    GLYPH_BUF.with(|b| b.borrow_mut().clear());
}

/// Push one glyph metric (called per glyph inside the raster loop).
pub fn push_glyph(metric: &GlyphMetric) {
    if !glyph_level_enabled() {
        return;
    }
    GLYPH_BUF.with(|b| {
        b.borrow_mut().push(serde_json::json!({
            "char": metric.char_.to_string(),
            "glyphId": metric.glyph_id,
            "advance": metric.advance,
            "boundsMinX": metric.bounds_min_x,
            "boundsMinY": metric.bounds_min_y,
            "boundsW": metric.bounds_width,
            "boundsH": metric.bounds_height,
            "x": metric.x,
            "y": metric.y,
            "ppem": metric.ppem,
            "cursorX": metric.cursor_x,
            "baselineY": metric.baseline_y,
        }))
    });
}

/// Flush the current glyph frame to the recorder (called once per `render_text`).
pub fn flush_glyph_metrics(frame: u64) {
    if !glyph_level_enabled() {
        return;
    }
    let data = GLYPH_BUF.with(|b| std::mem::take(&mut *b.borrow_mut()));
    if data.is_empty() {
        return;
    }
    if let Some(f) = forensic() {
        f.record_glyph_metrics(frame, "", serde_json::json!({ "glyphs": data }));
    }
}
