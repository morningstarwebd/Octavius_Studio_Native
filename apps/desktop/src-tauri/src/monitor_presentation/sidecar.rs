//! Bounded native sidecar: current presentation domain + wire sequence.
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
pub enum AckOutcome { Removed, Duplicate, Unknown, Expired, Stale }

/// The existing attachment context and render epochs are the native domain
/// fence. Profile changes advance the render generation at their source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationDomain {
    pub context_id: u64,
    pub generation: u64,
    pub revision: u64,
}

impl PresentationDomain {
    fn of(identity: &CompositionIdentity) -> Self {
        Self { context_id: identity.context_id, generation: identity.generation, revision: identity.revision }
    }
}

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
    pub invalidated: u64,
    pub ack_stale: u64,
    pub register_rejected: u64,
}

struct Entry { context_id: u64, sequence: u64, identity: CompositionIdentity, at: Instant }

/// ONE mutex for entries + ack history + counters: no cross-lock ordering and
/// no `try_lock` that could silently drop duplicate-ack history.
#[derive(Default)]
struct Inner {
    entries: VecDeque<Entry>,
    acked: VecDeque<(u64, u64)>,
    invalidated: VecDeque<(u64, u64)>,
    domain: Option<PresentationDomain>,
    closed: bool,
    last_ack_sequence: Option<u64>,
    counters: SidecarCounters,
}

#[derive(Default)]
pub struct PresentationSidecar {
    inner: Mutex<Inner>,
}

impl PresentationSidecar {
    /// A generation, revision, seek, profile or attachment transition drains
    /// the old queue immediately, before another frame can be published.
    pub fn fence(&self, domain: PresentationDomain) {
        let mut s = self.inner.lock();
        if s.domain == Some(domain) && !s.closed { return; }
        invalidate_entries(&mut s);
        s.domain = Some(domain);
        s.closed = false;
        s.last_ack_sequence = None;
    }

    pub fn detach(&self) {
        let mut s = self.inner.lock();
        invalidate_entries(&mut s);
        s.closed = true;
        s.last_ack_sequence = None;
    }

    /// Cancellation of a still request retires only its queued web frames;
    /// live playback entries in the same domain remain eligible.
    pub fn invalidate_kind(&self, kind: u32) {
        let mut s = self.inner.lock();
        let mut kept = VecDeque::with_capacity(s.entries.len());
        while let Some(entry) = s.entries.pop_front() {
            if entry.identity.kind == kind {
                remember_invalidated(&mut s, entry.context_id, entry.sequence);
            } else {
                kept.push_back(entry);
            }
        }
        s.entries = kept;
    }

    pub fn is_current(&self, domain: PresentationDomain) -> bool {
        let s = self.inner.lock();
        !s.closed && s.domain == Some(domain)
    }

    /// The wire sequence registered for this exact presentation content.
    ///
    /// The sequence is allocated once by the send path and registered with the
    /// sidecar atomically. A caller holding the PRE-send composition (which
    /// necessarily has no sequence yet) uses this to name the exact
    /// transmitted frame, so monitor state and acknowledgement agree with the
    /// ORPV header instead of a placeholder. Only current-domain entries are
    /// resolved; retired or closed domains return `None`.
    pub fn sequence_for(&self, composition: &CompositionIdentity) -> Option<u64> {
        let s = self.inner.lock();
        if s.closed {
            return None;
        }
        let domain = s.domain?;
        let mut best: Option<u64> = None;
        for entry in &s.entries {
            if PresentationDomain::of(&entry.identity) != domain {
                continue;
            }
            if !entry.identity.same_presentation_content(composition) {
                continue;
            }
            best = Some(match best {
                Some(current) if !sequence_after(entry.sequence, current) => current,
                _ => entry.sequence,
            });
        }
        best
    }

    /// Register before the frame can be published. Bounded eviction is
    /// oldest-first and separately counted.
    pub fn register(&self, context_id: u64, sequence: u64, mut identity: CompositionIdentity) -> bool {
        let mut s = self.inner.lock();
        identity.sequence = sequence; // The stream-assigned sequence is authoritative.
        let domain = PresentationDomain::of(&identity);
        if context_id != identity.context_id || s.closed {
            s.counters.register_rejected += 1;
            return false;
        }
        // Isolated sidecar callers may establish their first domain here.
        // Production lifecycle transitions fence explicitly at their source.
        match s.domain {
            None => s.domain = Some(domain),
            Some(current) if current != domain => {
                if current.context_id != domain.context_id
                    || domain.generation < current.generation
                    || (domain.generation == current.generation && domain.revision <= current.revision)
                {
                    s.counters.register_rejected += 1;
                    return false;
                }
                invalidate_entries(&mut s);
                s.domain = Some(domain);
                s.last_ack_sequence = None;
            }
            _ => {}
        }
        if s.entries.iter().any(|e| e.context_id == context_id && e.sequence == sequence) {
            s.counters.register_rejected += 1;
            return false;
        }
        if s.entries.len() >= SIDECAR_CAPACITY && s.entries.pop_front().is_some() {
            s.counters.evicted += 1;
        }
        s.entries.push_back(Entry { context_id, sequence, identity, at: Instant::now() });
        s.counters.registered += 1;
        true
    }

    /// Missing entry fails closed and is separately counted.
    pub fn lookup(&self, context_id: u64, sequence: u64) -> Option<CompositionIdentity> {
        let mut s = self.inner.lock();
        let found = s.entries.iter()
            .find(|e| !s.closed && Some(PresentationDomain::of(&e.identity)) == s.domain
                && e.context_id == context_id && e.sequence == sequence)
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
        if s.closed || s.invalidated.contains(&key) {
            s.counters.ack_stale += 1;
            return AckOutcome::Stale;
        }
        let Some(pos) = s.entries.iter().position(|e| e.context_id == context_id && e.sequence == sequence) else {
            s.counters.ack_unknown += 1;
            return AckOutcome::Unknown;
        };
        if Some(PresentationDomain::of(&s.entries[pos].identity)) != s.domain
            || s.last_ack_sequence.is_some_and(|last| !sequence_after(sequence, last))
        {
            s.entries.remove(pos);
            // Remember the retirement so a repeated ack reports Stale
            // instead of looking never-registered (Unknown).
            remember_invalidated(&mut s, context_id, sequence);
            s.counters.ack_stale += 1;
            return AckOutcome::Stale;
        }
        let expired = s.entries[pos].at.elapsed() > SIDECAR_TTL;
        s.entries.remove(pos);
        if !expired { s.last_ack_sequence = Some(sequence); }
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
    pub fn note_stale_ack(&self) -> AckOutcome {
        self.inner.lock().counters.ack_stale += 1;
        AckOutcome::Stale
    }
    pub fn counters(&self) -> SidecarCounters { self.inner.lock().counters }
    pub fn depth(&self) -> usize { self.inner.lock().entries.len() }
}

fn sequence_after(candidate: u64, previous: u64) -> bool {
    let distance = candidate.wrapping_sub(previous);
    distance != 0 && distance < (1_u64 << 63)
}

fn invalidate_entries(s: &mut Inner) {
    while let Some(entry) = s.entries.pop_front() {
        remember_invalidated(s, entry.context_id, entry.sequence);
    }
}

fn remember_invalidated(s: &mut Inner, context_id: u64, sequence: u64) {
    if s.invalidated.len() == ACK_HISTORY_CAP { s.invalidated.pop_front(); }
    s.invalidated.push_back((context_id, sequence));
    s.counters.invalidated += 1;
}
