//! Phase 5B: state-aware presentation decision (v13 §5b/§5c).
//! Deadline is measured against monotonic INTENDED presentation time; project
//! timeline timestamps are never subtracted from a wall clock.

use super::identity::{CompositionIdentity, CompositionRequestIdentity};
use super::state::MonitorPresentation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationDecision { Present, PresentLate, Drop, HoldPrevious, ReportFailure }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeadlineCounters {
    pub deadline_present_late: u64,
    pub deadline_dropped: u64,
    pub held_previous: u64,
    pub first_frame_late_presented: u64,
    pub present_on_time: u64,
    pub report_failure: u64,
}

/// State-aware decision. `matches_expected` is computed by the caller from
/// the full two-layer identity contract — NEVER from state alone, and never
/// from a single matching provider.
#[allow(clippy::too_many_arguments)]
pub fn decide(
    state: &MonitorPresentation,
    expected: Option<&CompositionRequestIdentity>,
    _candidate: &CompositionIdentity,
    age_us: i64,
    deadline_us: i64,
    grace_us: i64,
    audio_master: bool,
    drift_us: i64,
    newer_available: bool,
    coverage_us: i64,
    matches_expected: bool,
) -> PresentationDecision {
    // A failed acquisition reports, retaining pixels where safe.
    if matches!(state, MonitorPresentation::Failed { .. }) {
        return PresentationDecision::ReportFailure;
    }

    let never_presented = matches!(
        state,
        MonitorPresentation::NeverReceived | MonitorPresentation::FirstFramePending { .. }
    );
    let obsolete = matches!(state, MonitorPresentation::Obsolete { .. });

    // The empty-monitor / first-frame rules come BEFORE lateness: a usable
    // first frame is never dropped merely because the monitor is empty. This
    // is the mandatory H1 fix (22 renders / 21 drops / zero publications).
    if never_presented || obsolete {
        if age_us > deadline_us {
            return PresentationDecision::PresentLate;
        }
        return PresentationDecision::Present;
    }

    // An unmatched candidate can never establish current-frame validity.
    if !matches_expected {
        if newer_available {
            return PresentationDecision::Drop;
        }
        return PresentationDecision::HoldPrevious;
    }

    // Expected identity must exist for a matched decision.
    if expected.is_none() {
        return PresentationDecision::HoldPrevious;
    }

    if age_us <= deadline_us {
        return PresentationDecision::Present;
    }

    // Within the grace window: present late when audio continuity or low
    // coverage makes it preferable. Audio-master alone is not blanket
    // permission; drift beyond the grace magnitude is decisive against it.
    if age_us <= grace_us {
        let low_coverage = coverage_us < deadline_us;
        let audio_ok = audio_master && drift_us.abs() <= (grace_us - age_us).max(0);
        if audio_ok || low_coverage {
            return PresentationDecision::PresentLate;
        }
        if newer_available {
            return PresentationDecision::Drop;
        }
        return PresentationDecision::HoldPrevious;
    }

    // Excessively late: drop only when a newer usable frame exists; otherwise
    // hold the previous image (no black screen). Never enqueue late frames.
    if newer_available {
        PresentationDecision::Drop
    } else {
        PresentationDecision::HoldPrevious
    }
}

impl DeadlineCounters {
    pub fn apply(&mut self, decision: PresentationDecision, first_frame: bool) {
        match decision {
            PresentationDecision::Present => self.present_on_time += 1,
            PresentationDecision::PresentLate => {
                self.deadline_present_late += 1;
                if first_frame { self.first_frame_late_presented += 1; }
            }
            PresentationDecision::Drop => self.deadline_dropped += 1,
            PresentationDecision::HoldPrevious => self.held_previous += 1,
            PresentationDecision::ReportFailure => self.report_failure += 1,
        }
    }
}
