use ner_protocol::messages::{ExportLog, LogLevel};
use tokio::sync::broadcast;

// â”€â”€ Gate â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn diag_enabled() -> bool {
    std::env::var("EXPORT_DIAG")
        .map(|v| v == "1")
        .unwrap_or(false)
        || DIAGONOSTIC_PER_JOB.load(std::sync::atomic::Ordering::SeqCst)
}

static DIAGONOSTIC_PER_JOB: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Enable per-job diagnostic mode (called when ExportSubmit has diagnostic=true).
pub fn set_diagnostic_per_job(enabled: bool) {
    DIAGONOSTIC_PER_JOB.store(enabled, std::sync::atomic::Ordering::SeqCst);
}

// â”€â”€ Diagnostic State â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub struct ExportDiagnosticState {
    pub first_failure_stage: Option<String>,
    pub first_failure_frame: Option<u64>,
    pub first_failure_node: Option<String>,
    pub first_failure_checksum: Option<u32>,
    pub first_failure_reason: String,
    pub stage_results: Vec<StageResult>,
    pub first_frame_checksum: Option<u32>,
    pub last_frame_checksum: Option<u32>,
    pub aborted: bool,
}

pub struct StageResult {
    pub name: String,
    pub status: StageStatus,
    pub detail: Option<String>,
}

#[derive(PartialEq)]
pub enum StageStatus {
    Pass,
    Fail,
    NotRun,
}

impl ExportDiagnosticState {
    pub fn new() -> Self {
        Self {
            first_failure_stage: None,
            first_failure_frame: None,
            first_failure_node: None,
            first_failure_checksum: None,
            first_failure_reason: String::new(),
            stage_results: Vec::new(),
            first_frame_checksum: None,
            last_frame_checksum: None,
            aborted: false,
        }
    }

    pub fn has_failure(&self) -> bool {
        self.first_failure_stage.is_some()
    }

    pub fn record_failure(
        &mut self,
        stage: &str,
        frame: Option<u64>,
        node: Option<&str>,
        checksum: Option<u32>,
        reason: &str,
    ) {
        if self.first_failure_stage.is_none() {
            self.first_failure_stage = Some(stage.to_string());
            self.first_failure_frame = frame;
            self.first_failure_node = node.map(|s| s.to_string());
            self.first_failure_checksum = checksum;
            self.first_failure_reason = reason.to_string();
        }
    }

    pub fn push_stage(&mut self, name: &str, status: StageStatus, detail: Option<String>) {
        self.stage_results.push(StageResult {
            name: name.to_string(),
            status,
            detail,
        });
    }
}

impl Default for ExportDiagnosticState {
    fn default() -> Self {
        Self::new()
    }
}

// â”€â”€ Checksum Utilities â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn full_checksum(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for &byte in data.iter() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

pub fn average_rgba(data: &[u8]) -> (u8, u8, u8, u8) {
    if data.is_empty() {
        return (0, 0, 0, 0);
    }
    let mut r: u64 = 0;
    let mut g: u64 = 0;
    let mut b: u64 = 0;
    let mut a: u64 = 0;
    let pixels = data.len() / 4;
    for chunk in data.chunks_exact(4) {
        r += chunk[0] as u64;
        g += chunk[1] as u64;
        b += chunk[2] as u64;
        a += chunk[3] as u64;
    }
    (
        (r / pixels as u64) as u8,
        (g / pixels as u64) as u8,
        (b / pixels as u64) as u8,
        (a / pixels as u64) as u8,
    )
}

// â”€â”€ Throttle Helper â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

pub fn should_log_frame(frame_idx: u64) -> bool {
    frame_idx == 0 || frame_idx % 15 == 0
}

// â”€â”€ Log Sender (job.rs provides the channel) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

static LOG_TX: once_cell::sync::OnceCell<broadcast::Sender<ExportLog>> =
    once_cell::sync::OnceCell::new();
static JOB_ID: once_cell::sync::OnceCell<String> = once_cell::sync::OnceCell::new();

pub fn init_diag(tx: broadcast::Sender<ExportLog>, job_id: String) {
    LOG_TX.set(tx).ok();
    JOB_ID.set(job_id).ok();
}

pub async fn send(msg: &str) {
    if let (Some(tx), Some(jid)) = (LOG_TX.get(), JOB_ID.get()) {
        let log = ExportLog {
            job_id: jid.clone(),
            timestamp: chrono_now(),
            frame: None,
            stage: "export_diag".to_string(),
            level: LogLevel::Info,
            message: msg.to_string(),
        };
        let _ = tx.send(log);
    }
    tracing::info!("{}", msg);
}

pub async fn send_frame(frame: u64, msg: &str) {
    if let (Some(tx), Some(jid)) = (LOG_TX.get(), JOB_ID.get()) {
        let log = ExportLog {
            job_id: jid.clone(),
            timestamp: chrono_now(),
            frame: Some(frame),
            stage: "export_diag".to_string(),
            level: LogLevel::Info,
            message: msg.to_string(),
        };
        let _ = tx.send(log);
    }
    tracing::info!("{}", msg);
}

pub fn chrono_now() -> String {
    use std::time::SystemTime;
    let d = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}Z", d.as_secs(), d.subsec_millis())
}
