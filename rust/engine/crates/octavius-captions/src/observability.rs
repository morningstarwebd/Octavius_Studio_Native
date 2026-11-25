//! Typed observability. Logging is best effort and never fails the pipeline.

use std::time::Instant;
#[cfg(feature = "jsonl-logs")]
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::types::PipelineMetrics;

#[derive(Clone, Debug, Serialize)]
pub struct ChunkLog {
    pub index: usize,
    pub lang: String,
    pub raw: String,
    pub refined: String,
    pub final_text: String,
    pub score: f64,
}

pub struct PipelineLogger {
    filename: String,
    chunks: Vec<ChunkLog>,
    started: Option<Instant>,
    ended: Option<Instant>,
    error: Option<String>,
}

impl PipelineLogger {
    pub fn new(filename: impl Into<String>) -> Self {
        Self { filename: filename.into(), chunks: Vec::new(), started: None, ended: None, error: None }
    }

    pub fn start_run(&mut self) { self.started = Some(Instant::now()); }

    pub fn end_run(&mut self, error: Option<String>) {
        self.ended = Some(Instant::now());
        self.error = error;
        self.write_jsonl_best_effort();
    }

    pub fn log_chunk(&mut self, log: ChunkLog) { self.chunks.push(log); }

    pub fn summary(&self) -> PipelineMetrics {
        let scores: Vec<f64> = self.chunks.iter().map(|c| c.score).collect();
        let accepted = self.chunks.iter().filter(|c| !c.final_text.is_empty()).count();
        let avg = if scores.is_empty() {
            0.0
        } else {
            (scores.iter().sum::<f64>() / scores.len() as f64 * 1000.0).round() / 1000.0
        };
        let duration = match (self.started, self.ended) {
            (Some(a), Some(b)) => (b.duration_since(a).as_secs_f64() * 100.0).round() / 100.0,
            _ => 0.0,
        };
        PipelineMetrics {
            total_chunks: self.chunks.len(),
            accepted,
            rejected: self.chunks.len() - accepted,
            avg_score: avg,
            duration_s: duration,
            error: self.error.clone(),
        }
    }

    #[cfg(feature = "jsonl-logs")]
    fn write_jsonl_best_effort(&self) {
        let dir = std::env::temp_dir().join("octavius-captions-logs");
        if std::fs::create_dir_all(&dir).is_err() { return; }
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs()).unwrap_or_default();
        let path = dir.join(format!("{}_{}.jsonl", self.filename, stamp));
        let lines: Vec<String> = self.chunks.iter().map(|c| {
            serde_json::to_string(c).unwrap_or_default()
        }).collect();
        let _ = std::fs::write(path, lines.join("\n"));
    }

    #[cfg(not(feature = "jsonl-logs"))]
    fn write_jsonl_best_effort(&self) {}
}

/// Aggregate metrics summary (source `PipelineMetrics.summary`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetricsSummary {
    pub total_chunks: usize,
    pub llm_accepted: usize,
    pub llm_rejected: usize,
    pub align_scores: Vec<f64>,
    pub retry_counts: Vec<usize>,
    pub flagged_chunks: Vec<usize>,
}

impl MetricsSummary {
    pub fn add_chunk(&mut self, accepted: bool, align_avg: Option<f64>, retries: usize, flagged: bool) {
        self.total_chunks += 1;
        if accepted { self.llm_accepted += 1; } else { self.llm_rejected += 1; }
        if let Some(s) = align_avg { self.align_scores.push(s); }
        self.retry_counts.push(retries);
        if flagged { self.flagged_chunks.push(self.total_chunks - 1); }
    }

    pub fn summary(&self) -> serde_json::Value {
        let mean = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
        let retry_mean = if self.retry_counts.is_empty() {
            0.0
        } else {
            self.retry_counts.iter().sum::<usize>() as f64 / self.retry_counts.len() as f64
        };
        serde_json::json!({
            "total_chunks": self.total_chunks,
            "llm_acceptance_rate": if self.total_chunks == 0 { 0.0 } else { self.llm_accepted as f64 / self.total_chunks as f64 },
            "avg_alignment_score": mean(&self.align_scores),
            "avg_retry_rate": retry_mean,
            "flagged_count": self.flagged_chunks.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log() -> ChunkLog {
        ChunkLog { index: 0, lang: "english".into(), raw: "a".into(), refined: "a".into(), final_text: "a".into(), score: 0.9 }
    }

    #[test]
    fn t139_summary_counts() {
        let mut l = PipelineLogger::new("x");
        l.start_run();
        l.log_chunk(log());
        l.log_chunk(ChunkLog { score: 0.5, final_text: String::new(), ..log() });
        l.end_run(None);
        let s = l.summary();
        assert_eq!(s.total_chunks, 2);
        assert_eq!(s.accepted, 1);
        assert_eq!(s.rejected, 1);
    }

    #[test]
    fn t140_summary_rounded() {
        let mut l = PipelineLogger::new("x");
        l.start_run();
        l.log_chunk(ChunkLog { score: 0.12345, ..log() });
        l.end_run(None);
        let s = l.summary();
        assert_eq!(s.avg_score, 0.123);
        assert!(s.duration_s >= 0.0);
    }

    #[test]
    fn t141_summary_error_field() {
        let mut l = PipelineLogger::new("x");
        l.start_run();
        l.end_run(Some("boom".into()));
        assert_eq!(l.summary().error.as_deref(), Some("boom"));
    }

    #[test]
    fn t142_jsonl_write_best_effort() {
        let mut l = PipelineLogger::new("x");
        l.start_run();
        l.log_chunk(log());
        l.end_run(None);
        assert_eq!(l.summary().total_chunks, 1);
    }

    #[test]
    fn t143_metrics_summary_div_by_zero() {
        let m = MetricsSummary::default();
        let s = m.summary();
        assert_eq!(s["llm_acceptance_rate"], 0.0);
        assert_eq!(s["avg_alignment_score"], 0.0);
        assert_eq!(s["avg_retry_rate"], 0.0);
        assert_eq!(s["flagged_count"], 0);
    }
}
