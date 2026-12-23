//! The preview render job queue.
//!
//! ONE queue serves every producer: the explicit "Render In-to-Out"
//! command, a future automatic render-ahead, and the misses the playback
//! path discovers. Several queues with different semantics would drift.
//!
//! The queue owns NO pixel work. It owns scheduling, cancellation, progress
//! and the job lifecycle.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::key::PreviewSegmentKey;
use crate::manifest::PreviewSegmentState;
use crate::time::FrameRange;

/// The state of a render job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewJobState {
    /// Accepted; nothing has started yet.
    Queued,
    /// The immutable snapshot is being captured.
    Snapshotting,
    /// The chunk plan is being built.
    Planning,
    /// Frames are being rendered.
    Rendering {
        completed_frames: u64,
        total_frames: u64,
    },
    /// Frames are being encoded.
    Encoding {
        completed_frames: u64,
        total_frames: u64,
    },
    /// The artifact is being validated.
    Validating,
    /// The artifact is being published.
    Committing,
    /// Every chunk committed.
    Ready,
    /// The job was cancelled.
    Cancelled,
    /// The job was superseded by a newer project state.
    Stale,
    /// The job failed.
    Failed {
        /// A typed failure code.
        code: String,
        /// A human-readable message.
        message: String,
    },
}

impl PreviewJobState {
    /// True when the job will not change again.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Ready | Self::Cancelled | Self::Stale | Self::Failed { .. }
        )
    }
}

/// The priority of a job. Lower numbers run first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreviewJobPriority {
    /// The user explicitly asked for this range. Always first.
    UserRequested,
    /// The playhead is inside this chunk and it is not cached.
    PlayheadMiss,
    /// Speculative work ahead of the playhead.
    RenderAhead,
    /// Background completion.
    Background,
}

/// One chunk of work.
#[derive(Debug, Clone)]
pub struct ChunkJob {
    /// The sequence the chunk belongs to.
    pub sequence_id: String,
    /// The chunk's frame range.
    pub frames: FrameRange,
    /// The content key the chunk must satisfy.
    pub key: PreviewSegmentKey,
    /// The project revision captured when the job was created.
    pub snapshot_revision: u64,
}

/// A render job.
#[derive(Debug, Clone)]
pub struct PreviewJob {
    /// The job id.
    pub id: String,
    /// The sequence the job belongs to.
    pub sequence_id: String,
    /// The accepted range.
    pub range: FrameRange,
    /// The priority.
    pub priority: PreviewJobPriority,
    /// The chunks that must be rendered.
    pub chunks: Vec<ChunkJob>,
    /// The state.
    pub state: PreviewJobState,
    /// The cancellation flag.
    pub cancel: Arc<AtomicBool>,
}

impl PreviewJob {
    /// Ask the job to stop at the next frame boundary.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    /// True when the job has been asked to stop.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}

/// The shared queue.
#[derive(Debug, Default)]
pub struct PreviewRenderQueue {
    inner: Mutex<QueueInner>,
    next_job_number: AtomicU64,
}

#[derive(Debug, Default)]
struct QueueInner {
    jobs: VecDeque<PreviewJob>,
    /// Chunks already queued, so a duplicate request deduplicates.
    queued_chunks: std::collections::HashSet<(String, FrameRange)>,
}

/// How many TERMINAL job records are retained for post-completion queries.
///
/// Retention rationale (Increment 2F.1, source-inventoried): no production
/// consumer queries terminal queue state. The UI reads the published
/// chunk-status table and the active job id; `octavius_preview_render_cancel`
/// ignores the per-id result; `state()` has no shell callsite; `jobs()` is
/// used only to enumerate ids for cancel-all. The history therefore exists
/// so a just-finished job stays queryable for diagnostics/tests (and any
/// future polling) without letting one record per user action accumulate for
/// the whole session. It is deliberately small and is a policy constant,
/// not a measured optimum: with no consumer, any positive cap is defensive.
pub const MAX_TERMINAL_JOB_HISTORY: usize = 16;

impl QueueInner {
    /// Drop the oldest terminal records beyond [`MAX_TERMINAL_JOB_HISTORY`].
    /// Queued, running or otherwise non-terminal jobs are never removed.
    fn prune_terminal_history(&mut self) {
        let mut terminal_seen = 0usize;
        let mut doomed = Vec::new();
        // Newest first, so `doomed` is in descending index order and the
        // removals cannot shift an index that is still to be removed.
        for (index, job) in self.jobs.iter().enumerate().rev() {
            if job.state.is_terminal() {
                terminal_seen += 1;
                if terminal_seen > MAX_TERMINAL_JOB_HISTORY {
                    doomed.push(index);
                }
            }
        }
        for index in doomed {
            self.jobs.remove(index);
        }
    }
}

impl PreviewRenderQueue {
    /// An empty queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// A fresh job id.
    pub fn next_job_id(&self, prefix: &str) -> String {
        let number = self.next_job_number.fetch_add(1, Ordering::Relaxed);
        format!("{prefix}-{number}")
    }

    /// Enqueue a job.
    ///
    /// Chunks that are already queued are dropped, so pressing the command
    /// twice does not encode the same frames twice.
    pub fn enqueue(&self, mut job: PreviewJob) -> EnqueueOutcome {
        let mut inner = self.inner.lock();
        let mut queued = 0usize;
        let mut duplicates = 0usize;

        let mut chunks = Vec::with_capacity(job.chunks.len());
        for chunk in std::mem::take(&mut job.chunks) {
            let identity = (chunk.sequence_id.clone(), chunk.frames);
            if inner.queued_chunks.contains(&identity) {
                duplicates += 1;
                continue;
            }
            inner.queued_chunks.insert(identity);
            queued += 1;
            chunks.push(chunk);
        }

        job.chunks = chunks;
        let total = job.chunks.len();
        let id = job.id.clone();
        inner.jobs.push_back(job);
        inner.prune_terminal_history();
        drop(inner);

        EnqueueOutcome {
            job_id: id,
            queued_chunks: queued,
            duplicate_chunks: duplicates,
            total_chunks: total,
        }
    }
    /// Take the next chunk to render.
    ///
    /// Priority order: the user's explicit request, then the playhead
    /// miss, then render-ahead, then background. Within one priority the
    /// oldest job goes first.
    pub fn take_next(&self) -> Option<(PreviewJob, ChunkJob)> {
        let mut inner = self.inner.lock();
        if inner.jobs.is_empty() {
            return None;
        }
        // Find the highest-priority job that still has chunks. Cancelled
        // or terminal jobs are skipped: their queued chunks never bake.
        let mut best_index = None;
        let mut best_priority = None;
        for (index, job) in inner.jobs.iter().enumerate() {
            if job.chunks.is_empty() || job.is_cancelled() || job.state.is_terminal() {
                continue;
            }
            match best_priority {
                None => {
                    best_priority = Some(job.priority);
                    best_index = Some(index);
                }
                Some(p) if job.priority < p => {
                    best_priority = Some(job.priority);
                    best_index = Some(index);
                }
                _ => {}
            }
        }
        let Some(best_index) = best_index else {
            return None;
        };
        let chunk = inner.jobs[best_index].chunks.remove(0);
        inner
            .queued_chunks
            .remove(&(chunk.sequence_id.clone(), chunk.frames));
        let job = inner.jobs[best_index].clone();
        Some((job, chunk))
    }

    /// The number of remaining unrendered chunks for a job.
    pub fn remaining_chunks(&self, job_id: &str) -> usize {
        self.inner
            .lock()
            .jobs
            .iter()
            .find(|job| job.id == job_id)
            .map(|job| job.chunks.len())
            .unwrap_or(0)
    }

    /// A job's remaining queued chunks (cloned). Used by the service to
    /// publish terminal cancelled status for chunks that never started.
    pub fn job_chunks(&self, job_id: &str) -> Vec<ChunkJob> {
        self.inner
            .lock()
            .jobs
            .iter()
            .find(|job| job.id == job_id)
            .map(|job| job.chunks.clone())
            .unwrap_or_default()
    }

    /// Return a chunk to the front of its job (e.g. if the worker yielded to playback).
    pub fn requeue_front(&self, job_id: &str, chunk: ChunkJob) {
        let mut inner = self.inner.lock();
        let Some(index) = inner.jobs.iter().position(|job| job.id == job_id) else {
            return;
        };
        inner
            .queued_chunks
            .insert((chunk.sequence_id.clone(), chunk.frames));
        inner.jobs[index].chunks.insert(0, chunk);
    }

    /// Update a job's state.
    pub fn set_state(&self, job_id: &str, state: PreviewJobState) {
        let mut inner = self.inner.lock();
        let Some(index) = inner.jobs.iter().position(|job| job.id == job_id) else {
            return;
        };
        inner.jobs[index].state = state.clone();
        if state.is_terminal() {
            let identities: Vec<(String, FrameRange)> = inner.jobs[index]
                .chunks
                .iter()
                .map(|chunk| (chunk.sequence_id.clone(), chunk.frames))
                .collect();
            for identity in identities {
                inner.queued_chunks.remove(&identity);
            }
            inner.prune_terminal_history();
        }
    }

    /// Cancel a job.
    pub fn cancel(&self, job_id: &str) -> bool {
        let mut inner = self.inner.lock();
        let Some(index) = inner.jobs.iter().position(|job| job.id == job_id) else {
            return false;
        };
        inner.jobs[index].cancel();
        inner.jobs[index].state = PreviewJobState::Cancelled;
        let identities: Vec<(String, FrameRange)> = inner.jobs[index]
            .chunks
            .iter()
            .map(|chunk| (chunk.sequence_id.clone(), chunk.frames))
            .collect();
        for identity in identities {
            inner.queued_chunks.remove(&identity);
        }
        inner.prune_terminal_history();
        true
    }

    /// Cancel every job that touches `sequence_id`.
    pub fn cancel_sequence(&self, sequence_id: &str) -> usize {
        let mut inner = self.inner.lock();
        let mut cancelled = 0usize;
        let mut identities: Vec<(String, FrameRange)> = Vec::new();
        for job in inner.jobs.iter_mut() {
            if job.sequence_id == sequence_id && !job.state.is_terminal() {
                job.cancel();
                job.state = PreviewJobState::Cancelled;
                cancelled += 1;
                for chunk in &job.chunks {
                    identities.push((chunk.sequence_id.clone(), chunk.frames));
                }
            }
        }
        for identity in identities {
            inner.queued_chunks.remove(&identity);
        }
        inner.prune_terminal_history();
        cancelled
    }

    /// The state of a job.
    ///
    /// `None` means the id is unknown OR its terminal record has been
    /// released by the bounded history (see [`MAX_TERMINAL_JOB_HISTORY`]).
    /// Callers must treat both alike: the job is finished, and the
    /// published status table - not this queue - is the surface of record.
    pub fn state(&self, job_id: &str) -> Option<PreviewJobState> {
        self.inner
            .lock()
            .jobs
            .iter()
            .find(|job| job.id == job_id)
            .map(|job| job.state.clone())
    }

    /// Every job's id and state.
    pub fn jobs(&self) -> Vec<(String, PreviewJobState)> {
        self.inner
            .lock()
            .jobs
            .iter()
            .map(|job| (job.id.clone(), job.state.clone()))
            .collect()
    }

    /// The number of queued chunks.
    pub fn pending_chunks(&self) -> usize {
        self.inner.lock().queued_chunks.len()
    }
}

/// What an enqueue did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnqueueOutcome {
    pub job_id: String,
    pub queued_chunks: usize,
    pub duplicate_chunks: usize,
    pub total_chunks: usize,
}

/// The state a chunk is in, as the queue sees it.
pub fn chunk_state(state: &PreviewSegmentState) -> PreviewSegmentState {
    *state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(sequence: &str, start: i64, end: i64) -> ChunkJob {
        ChunkJob {
            sequence_id: sequence.into(),
            frames: FrameRange::new(start, end),
            key: PreviewSegmentKey {
                schema_version: 1,
                sequence_id: sequence.into(),
                frames: FrameRange::new(start, end),
                dependency_hash: "0".repeat(64),
                profile_hash: "0".repeat(64),
            },
            snapshot_revision: 1,
        }
    }

    fn job(id: &str, priority: PreviewJobPriority, chunks: Vec<ChunkJob>) -> PreviewJob {
        PreviewJob {
            id: id.into(),
            sequence_id: "seq".into(),
            range: FrameRange::new(0, 120),
            priority,
            chunks,
            state: PreviewJobState::Queued,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn a_duplicate_request_deduplicates_its_chunks() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job(
            "a",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        let outcome = queue.enqueue(job(
            "b",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        assert_eq!(outcome.queued_chunks, 0);
        assert_eq!(outcome.duplicate_chunks, 1);
        assert_eq!(queue.pending_chunks(), 1);
    }

    #[test]
    fn the_user_request_priority_wins() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job(
            "bg",
            PreviewJobPriority::Background,
            vec![chunk("seq", 0, 60)],
        ));
        queue.enqueue(job(
            "user",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 60, 120)],
        ));
        let (taken, chunk) = queue.take_next().unwrap();
        assert_eq!(taken.id, "user");
        assert_eq!(chunk.frames, FrameRange::new(60, 120));
    }

    #[test]
    fn a_cancelled_job_releases_its_chunks() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job(
            "a",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        assert!(queue.cancel("a"));
        assert_eq!(queue.pending_chunks(), 0);
        assert_eq!(queue.state("a"), Some(PreviewJobState::Cancelled));
    }

    #[test]
    fn cancelling_an_unknown_job_reports_false() {
        let queue = PreviewRenderQueue::new();
        assert!(!queue.cancel("nope"));
    }

    #[test]
    fn terminal_states_are_terminal() {
        assert!(PreviewJobState::Ready.is_terminal());
        assert!(PreviewJobState::Cancelled.is_terminal());
        assert!(PreviewJobState::Stale.is_terminal());
        assert!(matches!(
            PreviewJobState::Failed {
                code: String::new(),
                message: String::new()
            }
            .is_terminal(),
            true
        ));
        assert!(!PreviewJobState::Queued.is_terminal());
        assert!(!PreviewJobState::Rendering {
            completed_frames: 0,
            total_frames: 1
        }
        .is_terminal());
    }

    #[test]
    fn requeue_front_preserves_chunk_order_and_pending_count() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job(
            "a",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60), chunk("seq", 60, 120)],
        ));
        assert_eq!(queue.pending_chunks(), 2);
        let (job_taken, chunk_taken) = queue.take_next().unwrap();
        assert_eq!(chunk_taken.frames, FrameRange::new(0, 60));
        assert_eq!(queue.pending_chunks(), 1);

        // When yielding to playback, chunk is requeued to the front
        queue.requeue_front(&job_taken.id, chunk_taken);
        assert_eq!(queue.pending_chunks(), 2);

        let (_, chunk_next) = queue.take_next().unwrap();
        assert_eq!(chunk_next.frames, FrameRange::new(0, 60));
    }

    #[test]
    fn take_next_on_empty_and_exhausted_queue_survives_and_accepts_subsequent_job() {
        let queue = PreviewRenderQueue::new();
        // 1. Initial empty queue returns None safely
        assert!(queue.take_next().is_none());

        // 2. Enqueue job with 1 chunk
        queue.enqueue(job(
            "first",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        assert_eq!(queue.pending_chunks(), 1);
        let (first_job, first_chunk) = queue.take_next().expect("first chunk must be returned");
        assert_eq!(first_job.id, "first");
        assert_eq!(first_chunk.frames, FrameRange::new(0, 60));
        assert_eq!(queue.remaining_chunks("first"), 0);

        // 3. Queue now has job with empty chunks: must return None safely without panic!
        assert!(queue.take_next().is_none());

        // 4. Subsequent job enqueued after exhaustion can be picked up normally
        queue.enqueue(job(
            "second",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 60, 120)],
        ));
        assert_eq!(queue.pending_chunks(), 1);
        let (second_job, second_chunk) = queue.take_next().expect("second chunk must be returned");
        assert_eq!(second_job.id, "second");
        assert_eq!(second_chunk.frames, FrameRange::new(60, 120));
        assert_eq!(queue.remaining_chunks("second"), 0);
        assert!(queue.take_next().is_none());
    }

    #[test]
    fn take_next_never_bakes_chunks_of_a_cancelled_job() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job(
            "cancel-me",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60), chunk("seq", 60, 120)],
        ));
        assert!(queue.cancel("cancel-me"));
        // Both queued chunks are dropped without delivery; the cancelled
        // job can never produce artifacts after the cancel.
        assert!(queue.take_next().is_none());
        assert_eq!(queue.pending_chunks(), 0);
        assert_eq!(
            queue.state("cancel-me"),
            Some(PreviewJobState::Cancelled)
        );
    }

    // ─── Increment 2F.1: bounded terminal-job retention ───────────────────

    fn complete(queue: &PreviewRenderQueue, id: &str, state: PreviewJobState) {
        queue.set_state(id, state);
    }

    #[test]
    fn terminal_job_stays_queryable_immediately_after_completion() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job("a", PreviewJobPriority::UserRequested, vec![chunk("seq", 0, 60)]));
        complete(&queue, "a", PreviewJobState::Ready);
        assert_eq!(queue.state("a"), Some(PreviewJobState::Ready));
    }

    #[test]
    fn terminal_history_is_bounded_across_repeated_jobs() {
        let queue = PreviewRenderQueue::new();
        for i in 0..(MAX_TERMINAL_JOB_HISTORY as i64 + 20) {
            let id = format!("job-{i}");
            queue.enqueue(job(&id, PreviewJobPriority::Background, vec![chunk("seq", i, i + 1)]));
            complete(&queue, &id, PreviewJobState::Ready);
        }
        assert!(
            queue.jobs().len() <= MAX_TERMINAL_JOB_HISTORY,
            "terminal records must stay bounded, got {}",
            queue.jobs().len()
        );
        assert_eq!(queue.state("job-0"), None, "oldest terminal record released");
        let newest = format!("job-{}", MAX_TERMINAL_JOB_HISTORY as i64 + 19);
        assert_eq!(queue.state(&newest), Some(PreviewJobState::Ready));
    }

    #[test]
    fn active_and_running_jobs_are_never_pruned() {
        let queue = PreviewRenderQueue::new();
        for i in 0..(MAX_TERMINAL_JOB_HISTORY as i64 + 5) {
            let id = format!("done-{i}");
            queue.enqueue(job(&id, PreviewJobPriority::Background, vec![chunk("seq", i, i + 1)]));
            complete(&queue, &id, PreviewJobState::Ready);
        }
        queue.enqueue(job(
            "active",
            PreviewJobPriority::UserRequested,
            vec![chunk("active", 0, 60)],
        ));
        assert_eq!(queue.state("active"), Some(PreviewJobState::Queued));
        let (taken, _) = queue.take_next().expect("active job still servable");
        assert_eq!(taken.id, "active");
    }

    #[test]
    fn cancelled_and_failed_states_remain_distinguishable_while_retained() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job("c", PreviewJobPriority::Background, vec![chunk("s1", 0, 1)]));
        queue.enqueue(job("f", PreviewJobPriority::Background, vec![chunk("s2", 0, 1)]));
        queue.cancel("c");
        complete(
            &queue,
            "f",
            PreviewJobState::Failed {
                code: "encode".into(),
                message: "boom".into(),
            },
        );
        assert_eq!(queue.state("c"), Some(PreviewJobState::Cancelled));
        assert!(matches!(
            queue.state("f"),
            Some(PreviewJobState::Failed { .. })
        ));
    }

    #[test]
    fn a_pruned_job_id_yields_documented_results() {
        let queue = PreviewRenderQueue::new();
        for i in 0..(MAX_TERMINAL_JOB_HISTORY as i64 + 2) {
            let id = format!("job-{i}");
            queue.enqueue(job(&id, PreviewJobPriority::Background, vec![chunk("seq", i, i + 1)]));
            complete(&queue, &id, PreviewJobState::Ready);
        }
        // Documented meaning of an expired id: unknown/released.
        assert_eq!(queue.state("job-0"), None);
        assert!(!queue.cancel("job-0"));
        assert!(queue.job_chunks("job-0").is_empty());
        assert_eq!(queue.remaining_chunks("job-0"), 0);
    }

    #[test]
    fn job_ids_are_never_reused() {
        let queue = PreviewRenderQueue::new();
        let first = queue.next_job_id("render");
        let second = queue.next_job_id("render");
        assert_ne!(first, second, "a reused id could inherit stale state");
    }

    #[test]
    fn terminal_release_frees_the_chunk_identity_for_re_enqueue() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job("a", PreviewJobPriority::UserRequested, vec![chunk("seq", 0, 60)]));
        complete(&queue, "a", PreviewJobState::Ready);
        // Ready clears queued_chunks exactly like cancel did.
        let outcome = queue.enqueue(job(
            "b",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        assert_eq!(outcome.queued_chunks, 1);
    }

    #[test]
    fn concurrent_producers_keep_history_bounded() {
        let queue = Arc::new(PreviewRenderQueue::new());
        let mut handles = Vec::new();
        for t in 0..4i64 {
            let queue = Arc::clone(&queue);
            handles.push(std::thread::spawn(move || {
                for i in 0..25i64 {
                    let id = queue.next_job_id("t");
                    queue.enqueue(job(
                        &id,
                        PreviewJobPriority::Background,
                        vec![chunk(&format!("s{t}-{i}"), 0, 1)],
                    ));
                    let _ = queue.take_next();
                    queue.set_state(&id, PreviewJobState::Ready);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert!(
            queue.jobs().len() <= MAX_TERMINAL_JOB_HISTORY + 4,
            "history bounded under concurrency, got {}",
            queue.jobs().len()
        );
    }

    #[test]
    fn destruction_releases_retained_queue_state() {
        let queue = Arc::new(PreviewRenderQueue::new());
        let weak = Arc::downgrade(&queue);
        queue.enqueue(job("a", PreviewJobPriority::UserRequested, vec![chunk("seq", 0, 60)]));
        complete(&queue, "a", PreviewJobState::Ready);
        drop(queue);
        assert!(weak.upgrade().is_none(), "queue state released on destruction");
    }

    #[test]
    fn cancelling_frees_the_identity_for_a_superseding_job() {
        let queue = PreviewRenderQueue::new();
        queue.enqueue(job(
            "first",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        // The service reads the queued chunks before cancelling so it can
        // publish their terminal cancelled status.
        assert_eq!(queue.job_chunks("first").len(), 1);
        assert!(queue.cancel("first"));

        // Restarting the same range after cancel must queue (not dedupe
        // against the dead job) and must be the chunk taken next.
        let outcome = queue.enqueue(job(
            "second",
            PreviewJobPriority::UserRequested,
            vec![chunk("seq", 0, 60)],
        ));
        assert_eq!(outcome.queued_chunks, 1);
        assert_eq!(outcome.duplicate_chunks, 0);
        let (taken, taken_chunk) = queue.take_next().unwrap();
        assert_eq!(taken.id, "second");
        assert_eq!(taken_chunk.frames, FrameRange::new(0, 60));
    }
}
