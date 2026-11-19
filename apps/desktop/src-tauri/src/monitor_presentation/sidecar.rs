//! Bounded native sidecar: (context_id, sequence) -> CompositionIdentity.
//! Registered atomically with publication identity assignment; acknowledged
//! by the frontend only after a successful GPU upload (v13 §5a).

use super::identity::CompositionIdentity;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const SIDECAR_CAPACITY: usize = 12;
pub const SIDECAR_TTL: Duration = Duration::from_secs(3);
const ACK_HISTORY_CAP: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AckOutcome { Removed, Duplicate, Unknown, Expired }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SidecarCounters {
    pub registered: u64,
    pub removed_acknowledged: u64,
    pub removed_expired: u64,
    pub evicted: u64,
    pub missing_entry: u64,
    pub ack_duplicate: u64,
    pub ack_unknown: u64,
    pub frame_rejected: u64,
}

struct Entry { context_id: u64, sequence: u64, identity: CompositionIdentity, at: Instant }

/// ONE mutex for entries + ack history + counters: no cross-lock ordering and
/// no `try_lock` that could silently drop duplicate-ack history.
#[derive(Default)]
struct Inner {
    entries: VecDeque<Entry>,
    acked: VecDeque<(u64, u64)>,
    counters: SidecarCounters,
}

#[derive(Default)]
pub struct PresentationSidecar {
    inner: Mutex<Inner>,
}

impl PresentationSidecar {
    /// Register before the frame can be published. Bounded eviction is
    /// oldest-first and separately counted.
    pub fn register(&self, context_id: u64, sequence: u64, identity: CompositionIdentity) {
        let mut s = self.inner.lock();
        if s.entries.len() >= SIDECAR_CAPACITY && s.entries.pop_front().is_some() {
            s.counters.evicted += 1;
        }
        s.entries.push_back(Entry { context_id, sequence, identity, at: Instant::now() });
        s.counters.registered += 1;
    }

    /// Missing entry fails closed and is separately counted.
    pub fn lookup(&self, context_id: u64, sequence: u64) -> Option<CompositionIdentity> {
        let mut s = self.inner.lock();
        let found = s.entries.iter()
            .find(|e| e.context_id == context_id && e.sequence == sequence)
            .map(|e| e.identity.clone());
        if found.is_none() { s.counters.missing_entry += 1; }
        found
    }

    /// Acknowledge the exact (context_id, sequence) pair after successful
    /// upload. Unknown/duplicate/expired outcomes are harmless and separate.
    pub fn acknowledge(&self, context_id: u64, sequence: u64) -> AckOutcome {
        let key = (context_id, sequence);
        let mut s = self.inner.lock();
        if s.acked.contains(&key) {
            s.counters.ack_duplicate += 1;
            return AckOutcome::Duplicate;
        }
        let Some(pos) = s.entries.iter().position(|e| e.context_id == context_id && e.sequence == sequence) else {
            s.counters.ack_unknown += 1;
            return AckOutcome::Unknown;
        };
        let expired = s.entries[pos].at.elapsed() > SIDECAR_TTL;
        s.entries.remove(pos);
        if s.acked.len() == ACK_HISTORY_CAP { s.acked.pop_front(); }
        s.acked.push_back(key);
        if expired {
            s.counters.removed_expired += 1;
            AckOutcome::Expired
        } else {
            s.counters.removed_acknowledged += 1;
            AckOutcome::Removed
        }
    }

    pub fn expire(&self, now: Instant) -> u64 {
        let mut s = self.inner.lock();
        let before = s.entries.len();
        s.entries.retain(|e| now.duration_since(e.at) <= SIDECAR_TTL);
        let removed = (before - s.entries.len()) as u64;
        s.counters.removed_expired += removed;
        removed
    }

    pub fn note_frame_rejected(&self) { self.inner.lock().counters.frame_rejected += 1; }
    pub fn counters(&self) -> SidecarCounters { self.inner.lock().counters }
    pub fn depth(&self) -> usize { self.inner.lock().entries.len() }
}
