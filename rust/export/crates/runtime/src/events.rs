//! Transport-independent export events.
//!
//! Replaces the WS `broadcast<ExportProgress> / broadcast<ExportLog> /
//! mpsc<String> / broadcast<String>` channel bundle (`server.rs`, `session.rs`).
//! The pipeline reports through [`EventSink`]; each host implements it once:
//! Tauri emits IPC events, tests record, the dev CLI prints.

/// Pipeline stage for progress reporting. Mirrors the production stage order
/// in `job.rs::run_export_pipeline`; transport envelopes must not add stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Queued,
    Preflighting,
    Preparing,
    Decoding,
    Rendering,
    Readback,
    Encoding,
    Muxing,
    Finalizing,
}

/// One progress report. `percent` is 0.0..=100.0 in the same scale the WS
/// pipeline used (10 + 70 * frame/total across Rendering).
#[derive(Debug, Clone)]
pub struct Progress {
    pub job_id: String,
    pub stage: Stage,
    pub percent: f64,
    pub frame_index: u64,
    pub total_frames: u64,
    pub message: String,
}

/// One log line. Kept stage-tagged so Tauri can forward to its log panel
/// without parsing free text.
#[derive(Debug, Clone)]
pub struct LogRecord {
    pub job_id: String,
    pub frame: Option<u64>,
    pub stage: &'static str,
    pub level: Level,
    pub message: String,
}

/// Log severity. Deliberately mirrors the old `LogLevel` variants so existing
/// message call-sites port mechanically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warning,
    Error,
}

/// Terminal outcome. Exactly one is delivered per job (see `service.rs`).
#[derive(Debug, Clone)]
pub enum Outcome {
    Completed(Completed),
    Failed(Failed),
    Cancelled { job_id: String },
}

/// Successful export result. Note: filesystem path only — no `download_url`.
/// Native hosts copy/move to the user destination themselves.
#[derive(Debug, Clone)]
pub struct Completed {
    pub job_id: String,
    pub output_path: String,
    pub duration_ms: u64,
    pub frame_count: u64,
}

/// Terminal failure.
#[derive(Debug, Clone)]
pub struct Failed {
    pub job_id: String,
    pub error_code: &'static str,
    pub message: String,
    pub recoverable: bool,
}

/// Host-side event receiver. Object-safe so the pipeline takes
/// `&dyn EventSink` without generic plumbing.
pub trait EventSink: Send + Sync {
    fn on_progress(&self, progress: Progress);
    fn on_log(&self, record: LogRecord);
    fn on_outcome(&self, outcome: Outcome);
}

/// No-op sink for contexts that only need the final `Result`
/// (parity tests, benchmarks).
#[derive(Debug, Default)]
pub struct NullSink;

impl EventSink for NullSink {
    fn on_progress(&self, _progress: Progress) {}
    fn on_log(&self, _record: LogRecord) {}
    fn on_outcome(&self, _outcome: Outcome) {}
}

/// Recording sink for tests: progress counts, last outcome, cancel-race
/// assertions (exactly-one-terminal verification).
#[derive(Debug, Default)]
pub struct RecordingSink {
    pub progress_events: parking_lot::Mutex<Vec<Progress>>,
    pub outcomes: parking_lot::Mutex<Vec<Outcome>>,
}

impl RecordingSink {
    pub fn outcome_count(&self) -> usize {
        self.outcomes.lock().len()
    }
}

impl EventSink for RecordingSink {
    fn on_progress(&self, progress: Progress) {
        self.progress_events.lock().push(progress);
    }
    fn on_log(&self, _record: LogRecord) {}
    fn on_outcome(&self, outcome: Outcome) {
        self.outcomes.lock().push(outcome);
    }
}
