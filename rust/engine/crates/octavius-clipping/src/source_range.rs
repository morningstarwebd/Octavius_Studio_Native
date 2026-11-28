//! One source-range invariant for every authoritative boundary.
//!
//! This module does not redefine time conversion: it reuses the Phase 1
//! primitives `timebase::range_inside_window`, `timebase::SourceMapping` and
//! `render::validate_ranges`. It only turns them into a single, deterministic
//! gate that analysis, the render boundary and import can all consult.

use crate::elimination::{EliminationEvidence, EliminationReason, EliminationStage};
use crate::render::validate_ranges;
use crate::timebase::{range_inside_window, SourceMapping};
use crate::types::{ClippingError, ClipCandidate, RankEvidence, Result};

/// The specific invariant a source interval violated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRangeFault {
    NonFinite,
    NegativeStart,
    EmptyInterval,
    ExceedsMediaDuration,
    OutsideVisibleWindow,
}

/// Valid source intervals must be well formed, inside media duration, inside
/// the visible window and a valid render interval. `None` means "unbounded"
/// (used by the legacy pure generator, never by a production job).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceRangeGate {
    media_duration_ms: Option<i64>,
    visible_from_ms: i64,
    visible_to_ms: i64,
}

impl SourceRangeGate {
    /// Full media duration, no trimmed window. Used by `run()` without a mapping.
    pub fn from_media(media_duration_s: f64) -> Result<Self> {
        if !media_duration_s.is_finite() || media_duration_s <= 0.0 {
            return Err(ClippingError::InvalidInput(format!(
                "source media duration must be finite and positive, got {media_duration_s}"
            )));
        }
        let duration_ms = (media_duration_s * 1000.0).round() as i64;
        Ok(Self {
            media_duration_ms: Some(duration_ms),
            visible_from_ms: 0,
            visible_to_ms: duration_ms,
        })
    }

    /// Derive the gate from the Phase 1 typed mapping: full media plus the
    /// timeline clip's visible source window.
    #[must_use]
    pub fn from_mapping(mapping: SourceMapping) -> Self {
        let duration_ms = (mapping.audio_duration_seconds() * 1000.0).round() as i64;
        Self {
            media_duration_ms: Some(duration_ms),
            visible_from_ms: mapping.visible_from_ms(),
            visible_to_ms: mapping.visible_to_ms(),
        }
    }

    /// Import-time gate: the current project trim window. Media duration is
    /// unknown here; the window was already validated against it by Phase 1.
    pub fn for_window(from_ms: i64, to_ms: i64) -> Result<Self> {
        if to_ms <= from_ms {
            return Err(ClippingError::InvalidInput(format!(
                "invalid source window {from_ms}..{to_ms} ms"
            )));
        }
        Ok(Self {
            media_duration_ms: None,
            visible_from_ms: from_ms,
            visible_to_ms: to_ms,
        })
    }

    /// Legacy generator: reject only structurally invalid intervals.
    #[must_use]
    pub fn unbounded() -> Self {
        Self {
            media_duration_ms: None,
            visible_from_ms: 0,
            // `range_inside_window` adds a 1 ms tolerance; leave room so the
            // legacy unbounded gate cannot overflow.
            visible_to_ms: i64::MAX - 1,
        }
    }

    #[must_use]
    pub fn media_duration_s(&self) -> Option<f64> {
        self.media_duration_ms.map(|ms| ms as f64 / 1000.0)
    }

    #[must_use]
    pub fn visible_window_ms(&self) -> (i64, i64) {
        (self.visible_from_ms, self.visible_to_ms)
    }

    /// First violated invariant, in a fixed order. Deterministic by design.
    #[must_use]
    pub fn interval_fault(&self, start_s: f64, end_s: f64) -> Option<SourceRangeFault> {
        if !start_s.is_finite() || !end_s.is_finite() {
            return Some(SourceRangeFault::NonFinite);
        }
        if start_s < 0.0 {
            return Some(SourceRangeFault::NegativeStart);
        }
        if end_s <= start_s {
            return Some(SourceRangeFault::EmptyInterval);
        }
        let start_ms = (start_s * 1000.0).round() as i64;
        let end_ms = (end_s * 1000.0).round() as i64;
        if let Some(duration) = self.media_duration_ms {
            if !range_inside_window(0, duration, start_ms, end_ms) {
                return Some(SourceRangeFault::ExceedsMediaDuration);
            }
        }
        if !range_inside_window(self.visible_from_ms, self.visible_to_ms, start_ms, end_ms) {
            return Some(SourceRangeFault::OutsideVisibleWindow);
        }
        None
    }

    /// A candidate is accepted only when all three ranges pass every check.
    #[must_use]
    pub fn candidate_is_valid(&self, clip: &ClipCandidate) -> bool {
        validate_ranges(clip).is_ok()
            && clip
                .ranges()
                .iter()
                .all(|(start, end)| self.interval_fault(*start, *end).is_none())
    }

    /// Map a fault to the typed elimination reason used by Slice 2's contract.
    #[must_use]
    pub fn reason_for(
        &self,
        fault: SourceRangeFault,
        start_s: f64,
        end_s: f64,
    ) -> EliminationReason {
        let media_duration_s = self.media_duration_s();
        match fault {
            SourceRangeFault::NonFinite => EliminationReason::SourceRangeNonFinite {
                start_s,
                end_s,
            },
            SourceRangeFault::NegativeStart => EliminationReason::SourceRangeNegative {
                start_s,
                end_s,
            },
            SourceRangeFault::EmptyInterval => EliminationReason::SourceRangeEmpty {
                start_s,
                end_s,
            },
            SourceRangeFault::ExceedsMediaDuration => EliminationReason::SourceRangeExceedsMedia {
                start_s,
                end_s,
                media_duration_s: media_duration_s.unwrap_or(f64::NAN),
            },
            SourceRangeFault::OutsideVisibleWindow => EliminationReason::SourceRangeNotVisible {
                hook_start_s: start_s,
                ending_end_s: end_s,
            },
        }
    }
}

/// Apply the gate at the engine's accepted-set boundary. Ranking evidence is
/// filtered in lockstep so it stays index-aligned with `ranked`.
pub fn filter_accepted_candidates(
    gate: &SourceRangeGate,
    ranked: &mut Vec<ClipCandidate>,
    ranking_evidence: &mut Vec<RankEvidence>,
    eliminations: &mut Vec<EliminationEvidence>,
) {
    let mut accepted = Vec::with_capacity(ranked.len());
    let mut accepted_evidence = Vec::with_capacity(ranking_evidence.len());
    for (clip, evidence) in ranked.iter().zip(ranking_evidence.iter()) {
        if gate.candidate_is_valid(clip) {
            accepted.push(clip.clone());
            accepted_evidence.push(evidence.clone());
        } else {
            for (start, end) in clip.ranges() {
                if let Some(fault) = gate.interval_fault(start, end) {
                    eliminations.push(EliminationEvidence::new(
                        clip.id.clone(),
                        EliminationStage::SourceRangeValidation,
                        gate.reason_for(fault, start, end),
                    ));
                }
            }
        }
    }
    *ranked = accepted;
    *ranking_evidence = accepted_evidence;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_edges_are_accepted() {
        let gate = SourceRangeGate::from_media(60.0).unwrap();
        assert_eq!(gate.interval_fault(0.0, 60.0), None);
        assert_eq!(gate.interval_fault(10.0, 40.0), None);
    }

    #[test]
    fn malformed_and_out_of_duration_intervals_fail() {
        let gate = SourceRangeGate::from_media(60.0).unwrap();
        assert_eq!(gate.interval_fault(f64::NAN, 5.0), Some(SourceRangeFault::NonFinite));
        assert_eq!(gate.interval_fault(-1.0, 5.0), Some(SourceRangeFault::NegativeStart));
        assert_eq!(gate.interval_fault(5.0, 5.0), Some(SourceRangeFault::EmptyInterval));
        assert_eq!(gate.interval_fault(59.0, 61.0), Some(SourceRangeFault::ExceedsMediaDuration));
    }

    #[test]
    fn visible_window_and_fault_order_are_deterministic() {
        let gate = SourceRangeGate::for_window(10_000, 40_000).unwrap();
        assert_eq!(gate.visible_window_ms(), (10_000, 40_000));
        assert_eq!(gate.interval_fault(9.0, 20.0), Some(SourceRangeFault::OutsideVisibleWindow));
        assert_eq!(gate.interval_fault(20.0, 41.0), Some(SourceRangeFault::OutsideVisibleWindow));
        // Well-formedness wins over window membership.
        assert_eq!(gate.interval_fault(-1.0, 9.0), Some(SourceRangeFault::NegativeStart));
    }
}
