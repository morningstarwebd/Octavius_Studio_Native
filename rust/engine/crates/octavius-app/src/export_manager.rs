//! Export manager — binds UI to the FROZEN export pipeline (N13).
//!
//! TS sources: `native-export-setup-modal.tsx`, `render-queue-panel.tsx`,
//! `download-progress-modal.tsx`, `render/native-export-adapter.ts`.
//! This file owns queue/progress state only. Execution stays in
//! `ner-encoder/ner-muxer/ner-snapshot` (plan §4: bind only, no re-architect).
//!
//! Phase 13 adds the actual QUEUE on top of the state that was already here:
//! `ExportJob` stays the wire shape the render-queue panel renders, and
//! [`ExportManager`] owns submit/start/progress/cancel/finish over a FIFO of
//! those jobs. Nothing here renders or encodes — the caller (shell) drains
//! [`ExportManager::start_next`] and runs the frozen pipeline per job.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExportStatus {
    #[default]
    Idle,
    Queued,
    Running,
    Done,
    Failed,
    /// User asked to stop. Distinct from `Failed` so the queue panel can show
    /// "cancelled" instead of an error the user should investigate.
    Cancelled,
}

impl ExportStatus {
    /// Terminal states: no further transitions, safe to clear from the panel.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            ExportStatus::Done | ExportStatus::Failed | ExportStatus::Cancelled
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJob {
    pub id: String,
    pub name: String,
    pub status: ExportStatus,
    pub progress_0_1: f64,
    pub range_in_ms: Option<f64>,
    pub range_out_ms: Option<f64>,
    /// Output path, set when the job is submitted (the worker renders here).
    pub output: Option<String>,
    /// Failure detail. `None` unless `status == Failed`.
    pub error: Option<String>,
}

impl ExportJob {
    pub fn new(name: &str) -> Self {
        Self::with_range(name, None, None)
    }

    pub fn with_range(name: &str, range_in_ms: Option<f64>, range_out_ms: Option<f64>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            status: ExportStatus::Queued,
            progress_0_1: 0.0,
            range_in_ms,
            range_out_ms,
            output: None,
            error: None,
        }
    }
}

/// FIFO export queue. Plain data only — no threads, no I/O — so it lives
/// happily inside Tauri managed state (`Send + Sync`) and stays unit-testable
/// without a device, a UI, or ffmpeg.
#[derive(Debug, Clone, Default)]
pub struct ExportManager {
    jobs: Vec<ExportJob>,
    /// Jobs the user asked to cancel while they were `Running`. Kept separate
    /// from `status` so a running worker can observe the request and shut down
    /// cleanly (finish the current frame, delete temp files) before the job is
    /// flipped to `Cancelled`.
    cancel_requested: HashSet<String>,
}

impl ExportManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a job. Returns its id.
    pub fn submit(&mut self, name: &str) -> String {
        self.push(ExportJob::new(name))
    }

    /// Queue a job over an explicit in/out range (work-area export).
    pub fn submit_range(
        &mut self,
        name: &str,
        range_in_ms: Option<f64>,
        range_out_ms: Option<f64>,
    ) -> String {
        self.push(ExportJob::with_range(name, range_in_ms, range_out_ms))
    }

    fn push(&mut self, job: ExportJob) -> String {
        let id = job.id.clone();
        self.jobs.push(job);
        id
    }

    /// Claim the next `Queued` job as `Running` (FIFO). The worker loop calls
    /// this until it returns `None`.
    pub fn start_next(&mut self) -> Option<String> {
        // Single-flight: never run two renders at once. They would fight over
        // CPU/GPU and both get slower, and the frozen pipeline has no shared
        // scheduler to arbitrate. Making this structural (not a shell-side
        // check) means even two worker threads can't run exports in parallel.
        if self.has_running() {
            return None;
        }
        let job = self
            .jobs
            .iter_mut()
            .find(|j| j.status == ExportStatus::Queued)?;
        job.status = ExportStatus::Running;
        job.progress_0_1 = 0.0;
        Some(job.id.clone())
    }

    /// Where the job will write. Set at submit time so the panel can show the
    /// destination before the render starts.
    pub fn set_output(&mut self, id: &str, output: &str) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        job.output = Some(output.to_string());
        true
    }

    pub fn set_progress(&mut self, id: &str, frames_done: u32, total_frames: u32) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        job.progress_0_1 = if total_frames == 0 {
            0.0
        } else {
            (frames_done as f64 / total_frames as f64).clamp(0.0, 1.0)
        };
        true
    }

    /// Ask a queued or running job to stop. A queued job is cancelled on the
    /// spot (it never starts); a running job is flagged and the worker flips it
    /// to `Cancelled` when it unwinds.
    pub fn request_cancel(&mut self, id: &str) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        if job.status.is_terminal() {
            return false;
        }
        if job.status == ExportStatus::Running {
            self.cancel_requested.insert(id.to_string());
        } else {
            job.status = ExportStatus::Cancelled;
        }
        true
    }

    /// Worker poll: has this job been asked to stop?
    pub fn is_cancel_requested(&self, id: &str) -> bool {
        self.cancel_requested.contains(id)
    }

    pub fn finish(&mut self, id: &str, output: &str) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        // Once terminal, a late result must not rewrite history: a cancelled
        // job is cancelled even if its last encoded frame happened to land.
        if job.status.is_terminal() {
            self.cancel_requested.remove(id);
            return false;
        }
        job.status = ExportStatus::Done;
        job.progress_0_1 = 1.0;
        job.output = Some(output.to_string());
        job.error = None;
        self.cancel_requested.remove(id);
        true
    }

    pub fn fail(&mut self, id: &str, error: &str) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        if job.status.is_terminal() {
            self.cancel_requested.remove(id);
            return false;
        }
        job.status = ExportStatus::Failed;
        job.error = Some(error.to_string());
        self.cancel_requested.remove(id);
        true
    }

    /// Worker acknowledgement of a cancel request.
    pub fn cancel(&mut self, id: &str) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        job.status = ExportStatus::Cancelled;
        self.cancel_requested.remove(id);
        true
    }

    pub fn get(&self, id: &str) -> Option<&ExportJob> {
        self.jobs.iter().find(|j| j.id == id)
    }

    pub fn jobs(&self) -> &[ExportJob] {
        &self.jobs
    }

    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    pub fn has_running(&self) -> bool {
        self.jobs
            .iter()
            .any(|j| j.status == ExportStatus::Running)
    }

    pub fn pending(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.status == ExportStatus::Queued)
            .count()
    }

    /// Drop finished/failed/cancelled rows (queue-panel "clear" action).
    pub fn clear_finished(&mut self) {
        self.jobs.retain(|j| !j.status.is_terminal());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submit_queues_a_job_with_a_unique_id() {
        let mut m = ExportManager::new();
        let a = m.submit("a.mp4");
        let b = m.submit("b.mp4");
        assert_ne!(a, b, "job ids must be unique");
        assert_eq!(2, m.len());
        assert_eq!(2, m.pending());
        assert!(!m.has_running());
    }

    #[test]
    fn set_output_records_the_destination_before_the_render_starts() {
        let mut m = ExportManager::new();
        let id = m.submit("a");
        assert!(m.get(&id).unwrap().output.is_none());
        assert!(m.set_output(&id, "/out/a.mp4"));
        assert_eq!(Some("/out/a.mp4".to_string()), m.get(&id).unwrap().output);
        assert!(!m.set_output("nope", "/x"), "unknown id is rejected");
    }

    #[test]
    fn start_next_claims_queued_jobs_in_fifo_order() {
        let mut m = ExportManager::new();
        let a = m.submit("a");
        let b = m.submit("b");
        assert_eq!(Some(a.clone()), m.start_next());
        assert!(m.has_running());
        assert_eq!(1, m.pending());
        // A second claim only happens once the first job is terminal.
        assert_eq!(None, m.start_next(), "one worker => one running job");
        m.finish(&a, "/tmp/a.mp4");
        assert_eq!(Some(b), m.start_next());
    }

    #[test]
    fn progress_is_normalised_and_clamped() {
        let mut m = ExportManager::new();
        let id = m.submit("a");
        m.start_next();
        m.set_progress(&id, 0, 100);
        assert_eq!(0.0, m.get(&id).unwrap().progress_0_1);
        m.set_progress(&id, 25, 100);
        assert_eq!(0.25, m.get(&id).unwrap().progress_0_1);
        m.set_progress(&id, 900, 100);
        assert_eq!(1.0, m.get(&id).unwrap().progress_0_1, "clamped to 1.0");
        m.set_progress(&id, 10, 0);
        assert_eq!(0.0, m.get(&id).unwrap().progress_0_1, "no div by zero");
    }

    #[test]
    fn finish_records_output_and_fail_records_error() {
        let mut m = ExportManager::new();
        let ok = m.submit("ok");
        let bad = m.submit("bad");
        m.finish(&ok, "/out/ok.mp4");
        assert_eq!(ExportStatus::Done, m.get(&ok).unwrap().status);
        assert_eq!(Some("/out/ok.mp4".to_string()), m.get(&ok).unwrap().output);
        assert_eq!(1.0, m.get(&ok).unwrap().progress_0_1);

        m.fail(&bad, "ffmpeg not found");
        assert_eq!(ExportStatus::Failed, m.get(&bad).unwrap().status);
        assert_eq!(
            Some("ffmpeg not found".to_string()),
            m.get(&bad).unwrap().error
        );
    }

    #[test]
    fn cancelling_a_queued_job_stops_it_before_it_starts() {
        let mut m = ExportManager::new();
        let id = m.submit("a");
        assert!(m.request_cancel(&id));
        assert_eq!(ExportStatus::Cancelled, m.get(&id).unwrap().status);
        assert_eq!(
            None,
            m.start_next(),
            "a cancelled job must never start running"
        );
    }

    #[test]
    fn cancelling_a_running_job_flags_it_until_the_worker_acks() {
        let mut m = ExportManager::new();
        let id = m.submit("a");
        m.start_next();
        assert!(m.request_cancel(&id));
        // Still Running: the worker owns the transition so it can clean up.
        assert_eq!(ExportStatus::Running, m.get(&id).unwrap().status);
        assert!(m.is_cancel_requested(&id));
        m.cancel(&id);
        assert_eq!(ExportStatus::Cancelled, m.get(&id).unwrap().status);
        assert!(!m.is_cancel_requested(&id), "flag cleared on ack");
    }

    #[test]
    fn terminal_jobs_are_immutable_and_clearable() {
        let mut m = ExportManager::new();
        let a = m.submit("a");
        let b = m.submit("b");
        m.finish(&a, "/out/a.mp4");
        assert!(!m.request_cancel(&a), "cannot cancel a finished job");
        assert!(!m.fail(&a, "too late"), "cannot fail a finished job");
        assert!(ExportStatus::Done.is_terminal());
        assert!(ExportStatus::Cancelled.is_terminal());
        assert!(!ExportStatus::Queued.is_terminal());

        m.clear_finished();
        assert_eq!(1, m.len());
        assert_eq!(b, m.jobs()[0].id, "only the pending job survives");
    }

    #[test]
    fn unknown_ids_are_rejected_without_panicking() {
        let mut m = ExportManager::new();
        assert!(!m.set_progress("nope", 1, 2));
        assert!(!m.request_cancel("nope"));
        assert!(!m.finish("nope", "/x"));
        assert!(!m.fail("nope", "x"));
        assert!(!m.cancel("nope"));
        assert!(m.get("nope").is_none());
        assert!(!m.is_cancel_requested("nope"));
    }

    #[test]
    fn manager_is_send_sync_for_tauri_managed_state() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ExportManager>();
        assert_send_sync::<ExportJob>();
        assert_send_sync::<ExportStatus>();
    }
}
