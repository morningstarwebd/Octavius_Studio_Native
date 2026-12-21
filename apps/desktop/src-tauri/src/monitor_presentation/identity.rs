//! Phase 5 composition identity and two-layer matching (v13 §5a).
//!
//! A published frame is a COMPOSITION, not one provider. ORPV v2 carries only
//! context/generation/revision/sequence/timestamp/frame_index on the wire, so
//! structure and per-dependency source positions live in the bounded sidecar
//! keyed by (context_id, sequence). Project-timeline `timestamp_us` is NEVER
//! used for matching; ORPV `frame_index` is composition-level ordering only.

/// Layer 1 structure entry: one visible media dependency of a composition.
/// Trims are integer microseconds so exact equality is deterministic (a f64
/// millisecond trim would make "exact structure equality" approximate).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositionStructureEntry {
    pub clip_id: String,
    pub provider_key: String,
    pub trim_from_us: i64,
    pub trim_to_us: i64,
    pub source_mapping_id: String,
}

/// Layer 2: SOURCE-frame identity of one dependency. `frame_index = -1` when
/// no genuine source frame id exists (VFR / raw PTS unavailable); then the
/// dependency is matched by bounded `source_media_us` tolerance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependencyPosition {
    pub structure_index: usize,
    pub source_media_us: i64,
    pub frame_index: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvaluatedFramePosition {
    pub per_dependency: Vec<DependencyPosition>,
}

/// Identity of a published composition (expected and candidate use the SAME
/// shape). `frame_index` is composition-level; dependency indices are separate.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositionIdentity {
    pub kind: u32,
    pub context_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub frame_index: u64,
    pub timestamp_us: i64,
    pub sequence: u64,
    pub structure: Vec<CompositionStructureEntry>,
    pub frame_position: EvaluatedFramePosition,
}

impl CompositionIdentity {
    /// True when two identities name the same presentation apart from the
    /// wire `sequence`, which is allocated once at send time.
    ///
    /// The delivery path builds its composition BEFORE the send (it cannot
    /// know the sequence yet); the sidecar is registered during the send with
    /// the exact wire sequence. This predicate is what lets the monitor state
    /// be reconciled to the transmitted identity instead of storing a
    /// sequence-less placeholder that acknowledgement can never confirm.
    pub fn same_presentation_content(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.context_id == other.context_id
            && self.generation == other.generation
            && self.revision == other.revision
            && self.frame_index == other.frame_index
            && self.timestamp_us == other.timestamp_us
    }
}

/// Expected presentation identity for both Live and PausedStill requests.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositionRequestIdentity {
    pub kind: u32,
    pub context_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub structure: Vec<CompositionStructureEntry>,
    pub requested_positions: EvaluatedFramePosition,
    /// Scheduling/deadlines ONLY — never a matching condition.
    pub requested_project_timeline_us: i64,
    /// Ordering only — never a matching condition.
    pub sequence_at_decision: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PreviewFrameRequestIdentity {
    Still { acquisition_id: u64, expected: CompositionRequestIdentity },
    Live(CompositionRequestIdentity),
}

impl PreviewFrameRequestIdentity {
    pub fn composition(&self) -> &CompositionRequestIdentity {
        match self {
            PreviewFrameRequestIdentity::Still { expected, .. } => expected,
            PreviewFrameRequestIdentity::Live(c) => c,
        }
    }
}

/// Bounded source-position tolerance from the frame duration and measured
/// jitter. Only applied to Layer 2 and only after Layer 1 matched exactly.
pub fn source_position_tolerance_us(fps: f64, jitter_us: i64) -> i64 {
    let frame_us = if fps.is_finite() && fps > 0.0 {
        (1_000_000.0 / fps).round() as i64
    } else {
        40_000
    };
    (frame_us / 2).saturating_add(jitter_us.max(0)).clamp(1_000, 200_000)
}

/// Layer 1: exact equality of context, epoch and the FULL structure set.
/// A candidate from a newer revision is NOT accepted (`==`, never `>=`).
pub fn structure_matches(expected: &CompositionRequestIdentity, candidate: &CompositionIdentity) -> bool {
    expected.kind == candidate.kind
        && expected.context_id == candidate.context_id
        && expected.generation == candidate.generation
        && expected.revision == candidate.revision
        && expected.structure == candidate.structure
}

/// Layer 2: for EVERY structure entry, the matching per-dependency position
/// must compare equal (genuine source frame index) or within bounded source
/// media tolerance. Any missing/unmapped dependency fails closed.
pub fn dependency_positions_match(
    expected: &CompositionRequestIdentity,
    candidate: &CompositionIdentity,
    tolerance_us: i64,
) -> bool {
    if expected.requested_positions.per_dependency.len() != candidate.frame_position.per_dependency.len() {
        return false;
    }
    if expected.requested_positions.per_dependency.len() != expected.structure.len() {
        return false;
    }
    for index in 0..expected.structure.len() {
        let want = expected.requested_positions.per_dependency.iter()
            .find(|p| p.structure_index == index);
        let got = candidate.frame_position.per_dependency.iter()
            .find(|p| p.structure_index == index);
        let (Some(want), Some(got)) = (want, got) else { return false };
        let ok = if want.frame_index < 0 {
            // Expected dependency has NO genuine source frame id (VFR). The
            // candidate must not claim one either (domain separation: copying
            // the ORPV composition frame_index is forbidden); match by bounded
            // source-media position only.
            got.frame_index < 0
                && want.source_media_us.saturating_sub(got.source_media_us).abs() <= tolerance_us
        } else if got.frame_index < 0 {
            // Candidate lost a genuine source-frame identity: fail closed.
            false
        } else {
            want.frame_index == got.frame_index
        };
        if !ok {
            return false;
        }
    }
    true
}

/// Full two-layer match. Returns false when the sidecar has no entry (fails
/// closed) — callers must consult the sidecar before calling this.
pub fn composition_matches(
    expected: &CompositionRequestIdentity,
    candidate: &CompositionIdentity,
    tolerance_us: i64,
) -> bool {
    structure_matches(expected, candidate)
        && dependency_positions_match(expected, candidate, tolerance_us)
}

/// True when a displayed composition's STRUCTURE belongs to the expected
/// composition. Independent of per-frame source validity.
pub fn asset_valid(displayed_structure: &[CompositionStructureEntry], expected: &CompositionRequestIdentity) -> bool {
    displayed_structure == expected.structure.as_slice()
}
