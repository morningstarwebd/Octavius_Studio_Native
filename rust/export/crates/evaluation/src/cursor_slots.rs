//! The conflict-based decoder-cursor allocator.
//!
//! WHY THIS EXISTS
//! ---------------
//! A decoder that keeps a *cursor* (a persistent ffmpeg child, a seekable
//! handle) can only serve ONE source position at a time. Two clips of the
//! SAME file that are live at the same instant and need DIFFERENT source
//! positions must therefore not share one cursor: each fetch moves the
//! cursor, and the other clip then reads the wrong source timestamp. That is
//! not a slow frame — it is the wrong picture, which the preview contract
//! forbids outright.
//!
//! So a source needs a number of cursors, and the number is a function of
//! CONFLICT, not of clip count:
//!
//! * two clips that can never be live together may share one cursor — the
//!   cursor is cheap and reopening it costs a process spawn;
//! * two clips whose display ranges overlap must not share one;
//! * two clips joined by a TRANSITION must not share one, even when their
//!   display ranges only touch: a transition keeps both clips live across the
//!   overlap window, and sharing one cursor there is exactly the ping-pong
//!   that starves the outgoing clip.
//!
//! This module is the ONE place that decides that. It is deliberately
//! expressed over NEUTRAL inputs ([`CursorCandidate`]) rather than over a
//! project model, because the desktop shell and the export runtime carry
//! DIFFERENT project models (`octavius_core::model::Project` and
//! `ner_protocol::snapshot::ExportSnapshot`) and a rule that has to be
//! written twice is a rule that will drift.
//!
//! WHAT IT DOES NOT DO
//! -------------------
//! It does not open, close, or lease decoders. It answers one question:
//! "given these clips, which ones may share a cursor?" The runtime that owns
//! the decoders turns the answer into physical cursors and routes each
//! clip's [`provider_key`](crate::types::provider_key_for) to one.

use std::collections::{BTreeMap, HashSet};

use crate::types::provider_key_for;

/// One clip's claim on a source's decoder cursor.
///
/// The caller decides which clips need a provider at all (an audio clip or a
/// procedural clip never consumes one); this type only carries what the
/// CONFLICT rule needs.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorCandidate {
    /// The source reference, verbatim (`details.src`). Two candidates with
    /// different sources never share a cursor.
    pub src: String,
    /// The clip's stable id. Names the cursor's provider key.
    pub clip_id: String,
    /// The clip's timeline window `[display_from, display_to)`.
    pub display_from: f64,
    pub display_to: f64,
}

impl CursorCandidate {
    pub fn new(
        src: impl Into<String>,
        clip_id: impl Into<String>,
        display_from: f64,
        display_to: f64,
    ) -> Self {
        Self {
            src: src.into(),
            clip_id: clip_id.into(),
            display_from,
            display_to,
        }
    }

    /// The provider-map key naming this clip's cursor.
    pub fn provider_key(&self) -> String {
        provider_key_for(&self.src, &self.clip_id)
    }
}

/// One physical cursor's worth of assignment.
///
/// A slot may answer for SEVERAL clips (the non-conflicting case): the
/// renderer resolves each clip's own `provider_key`, and the runtime routes
/// those keys to this one cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorSlot {
    /// The source this slot's cursor is opened from.
    pub src: String,
    /// The slot's index within its source. Deterministic: the same project
    /// always yields the same indices, so cursors are reused rather than
    /// reopened.
    pub index: usize,
    /// The opaque cursor id. Never a filesystem path — the cursor is opened
    /// from `src`, never from this.
    pub token: String,
    /// The provider key of every clip this cursor answers for.
    pub keys: Vec<String>,
    /// The ids of those clips, in the same order as `keys`.
    pub clip_ids: Vec<String>,
    /// The first slot of a source also answers the plain-`src` key, so
    /// lookups that predate the key migration keep resolving.
    pub primary: bool,
}

/// The opaque cursor id for a slot.
///
/// `\u{2}` cannot occur in a file path, so a token can never collide with a
/// bare-`src` alias, and the bare `src` of one file can never be mistaken
/// for the token of another.
pub fn cursor_token(src: &str, index: usize) -> String {
    format!("{src}\u{2}{index}")
}

/// Order-independent key for a pair of clip ids.
fn sorted_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

/// Whether two clips on one source must never share a decoder cursor.
///
/// * Their display ranges overlap — they can be live at the same instant.
/// * A transition joins them — the transition keeps both clips live across
///   the overlap window even when their display ranges only touch.
pub fn clips_conflict(
    a: &CursorCandidate,
    b: &CursorCandidate,
    transition_pairs: &HashSet<(String, String)>,
) -> bool {
    let display_overlap = a.display_from < b.display_to && b.display_from < a.display_to;
    display_overlap || transition_pairs.contains(&sorted_pair(&a.clip_id, &b.clip_id))
}

/// Decide how many physical decoder cursors each source needs.
///
/// Conflict groups are coloured greedily in a deterministic order
/// (`display_from`, then `clip_id`), so an unchanged project always yields
/// the same slots and cursors are reused rather than reopened.
///
/// Candidates are grouped by `src` first: two clips of DIFFERENT files never
/// contend for a cursor, however much their timelines overlap.
pub fn allocate_cursor_slots(
    candidates: &[CursorCandidate],
    transition_pairs: &[(String, String)],
) -> Vec<CursorSlot> {
    let pairs: HashSet<(String, String)> = transition_pairs
        .iter()
        .map(|(a, b)| sorted_pair(a, b))
        .collect();

    let mut by_src: BTreeMap<String, Vec<&CursorCandidate>> = BTreeMap::new();
    for candidate in candidates {
        if candidate.src.trim().is_empty() || candidate.clip_id.is_empty() {
            // A clip with no source (or no id) consumes no cursor. It is not
            // an error: a procedural clip has no media to decode.
            continue;
        }
        by_src
            .entry(candidate.src.clone())
            .or_default()
            .push(candidate);
    }

    let mut slots = Vec::new();
    for (src, mut clips) in by_src {
        clips.sort_by(|a, b| {
            a.display_from
                .partial_cmp(&b.display_from)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.clip_id.cmp(&b.clip_id))
        });

        // Greedy colouring: place each clip on the first cursor whose existing
        // occupants it does not conflict with, else start a new cursor.
        let mut groups: Vec<Vec<&CursorCandidate>> = Vec::new();
        for clip in clips {
            match groups.iter_mut().find(|group| {
                group
                    .iter()
                    .all(|other| !clips_conflict(clip, other, &pairs))
            }) {
                Some(group) => group.push(clip),
                None => groups.push(vec![clip]),
            }
        }

        for (index, group) in groups.into_iter().enumerate() {
            slots.push(CursorSlot {
                token: cursor_token(&src, index),
                keys: group.iter().map(|c| c.provider_key()).collect(),
                clip_ids: group.iter().map(|c| c.clip_id.clone()).collect(),
                primary: index == 0,
                src: src.clone(),
                index,
            });
        }
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, src: &str, from: f64, to: f64) -> CursorCandidate {
        CursorCandidate::new(src, id, from, to)
    }

    #[test]
    fn clips_that_are_never_live_together_share_one_cursor() {
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 1000.0),
                candidate("b", "shared.mp4", 2000.0, 3000.0),
            ],
            &[],
        );
        assert_eq!(slots.len(), 1, "one cursor is enough");
        assert_eq!(slots[0].keys.len(), 2, "both clips route to it");
        assert!(slots[0].primary, "the only cursor is the source's primary");
    }

    #[test]
    fn overlapping_clips_never_share_a_cursor() {
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 2000.0),
                candidate("b", "shared.mp4", 1000.0, 3000.0),
            ],
            &[],
        );
        assert_eq!(slots.len(), 2, "overlapping clips need independent cursors");
        assert!(slots[0].primary);
        assert!(!slots[1].primary, "only one cursor per source is primary");
    }

    #[test]
    fn a_transition_pair_conflicts_even_when_the_ranges_only_touch() {
        // The dissolve shape: the ranges touch, but the transition keeps both
        // clips live across the overlap window.
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 1000.0),
                candidate("b", "shared.mp4", 1000.0, 2000.0),
            ],
            &[("a".to_string(), "b".to_string())],
        );
        assert_eq!(
            slots.len(),
            2,
            "a transition keeps both clips concurrently live"
        );
    }

    #[test]
    fn the_transition_pair_is_order_independent() {
        let forward = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 1000.0),
                candidate("b", "shared.mp4", 1000.0, 2000.0),
            ],
            &[("a".to_string(), "b".to_string())],
        );
        let backward = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 1000.0),
                candidate("b", "shared.mp4", 1000.0, 2000.0),
            ],
            &[("b".to_string(), "a".to_string())],
        );
        assert_eq!(forward.len(), backward.len());
        assert_eq!(forward.len(), 2);
    }

    #[test]
    fn different_sources_never_contend_for_a_cursor() {
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "one.mp4", 0.0, 5000.0),
                candidate("b", "two.mp4", 0.0, 5000.0),
            ],
            &[],
        );
        assert_eq!(slots.len(), 2, "one cursor per source");
        assert_eq!(slots[0].src, "one.mp4");
        assert_eq!(slots[1].src, "two.mp4");
    }

    #[test]
    fn allocation_is_deterministic_for_the_same_project() {
        let candidates = vec![
            candidate("c", "shared.mp4", 2000.0, 3000.0),
            candidate("a", "shared.mp4", 0.0, 2000.0),
            candidate("b", "shared.mp4", 1000.0, 2500.0),
        ];
        let first = allocate_cursor_slots(&candidates, &[]);
        let mut shuffled = candidates.clone();
        shuffled.reverse();
        let second = allocate_cursor_slots(&shuffled, &[]);
        assert_eq!(
            first, second,
            "the same project must always yield the same slots, or cursors are reopened for nothing"
        );
    }

    #[test]
    fn three_mutually_overlapping_clips_need_three_cursors() {
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 3000.0),
                candidate("b", "shared.mp4", 1000.0, 4000.0),
                candidate("c", "shared.mp4", 2000.0, 5000.0),
            ],
            &[],
        );
        assert_eq!(slots.len(), 3, "each pair overlaps");
        for slot in &slots {
            assert_eq!(slot.keys.len(), 1, "no cursor serves two of these");
        }
    }

    #[test]
    fn a_cursor_never_serves_two_conflicting_clips() {
        // The property, checked directly rather than through a count.
        let candidates = vec![
            candidate("a", "shared.mp4", 0.0, 2000.0),
            candidate("b", "shared.mp4", 1000.0, 3000.0),
            candidate("c", "shared.mp4", 5000.0, 6000.0),
        ];
        let slots = allocate_cursor_slots(&candidates, &[]);
        let pairs = HashSet::new();
        for slot in &slots {
            for i in 0..slot.clip_ids.len() {
                for j in (i + 1)..slot.clip_ids.len() {
                    let a = candidates
                        .iter()
                        .find(|c| c.clip_id == slot.clip_ids[i])
                        .expect("candidate exists");
                    let b = candidates
                        .iter()
                        .find(|c| c.clip_id == slot.clip_ids[j])
                        .expect("candidate exists");
                    assert!(
                        !clips_conflict(a, b, &pairs),
                        "slot {:?} served two conflicting clips",
                        slot.token
                    );
                }
            }
        }
    }

    #[test]
    fn a_clip_with_no_source_consumes_no_cursor() {
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 1000.0),
                candidate("s1", "   ", 0.0, 1000.0),
            ],
            &[],
        );
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].clip_ids, vec!["a".to_string()]);
    }

    #[test]
    fn the_token_never_collides_with_a_bare_src_alias() {
        let slots = allocate_cursor_slots(&[candidate("a", "clip.mp4", 0.0, 1000.0)], &[]);
        let token = &slots[0].token;
        assert!(
            !token.contains('\u{1}'),
            "the token separator must differ from the provider-key separator"
        );
        assert!(token.ends_with("\u{2}0"));
    }

    #[test]
    fn every_slot_key_is_the_clips_own_provider_key() {
        let slots = allocate_cursor_slots(
            &[
                candidate("a", "shared.mp4", 0.0, 1000.0),
                candidate("b", "shared.mp4", 2000.0, 3000.0),
            ],
            &[],
        );
        assert_eq!(
            slots[0].keys,
            vec![
                provider_key_for("shared.mp4", "a"),
                provider_key_for("shared.mp4", "b"),
            ]
        );
    }
}
