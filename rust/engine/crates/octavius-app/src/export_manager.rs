//! Export manager — binds UI to the FROZEN export pipeline (N13).
//!
//! TS sources: `native-export-setup-modal.tsx`, `render-queue-panel.tsx`,
//! `download-progress-modal.tsx`, `render/native-export-adapter.ts`.
//! This file owns queue/progress state only. Execution stays in
//! `ner-encoder/ner-muxer/ner-snapshot` (plan §4: bind only, no re-architect).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExportStatus {
    #[default]
    Idle,
    Queued,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJob {
    pub id: String,
    pub name: String,
    pub status: ExportStatus,
    pub progress_0_1: f64,
    pub range_in_ms: Option<f64>,
    pub range_out_ms: Option<f64>,
}

impl ExportJob {
    pub fn new(name: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            status: ExportStatus::Queued,
            progress_0_1: 0.0,
            range_in_ms: None,
            range_out_ms: None,
        }
    }
}
