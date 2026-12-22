#![allow(non_snake_case)]

use super::*;
use crate::commands::{TrimEdge, TrimRecovery};
use crate::model::{Clip, Project, TimeRange, Transition};
use std::collections::{HashMap, HashSet};

pub(crate) fn compute_trim_edge(
    project: &Project,
    clip_id: &str,
    edge: TrimEdge,
    new_trim: TimeRange,
    ripple: bool,
    recovery: Option<TrimRecovery>,
) -> (
    HashMap<String, Clip>,
    HashMap<String, Transition>,
    Vec<String>,
) {
    let Some(primary) = project.clips.get(clip_id).cloned() else {
        return (HashMap::new(), HashMap::new(), Vec::new());
    };
    let bounds = match recovery {
        Some(TrimRecovery::Full) => hard_bounds_ms(&primary),
        _ => soft_bounds_ms(&primary),
    };
    let anchor_left = matches!(edge, TrimEdge::Right);
    // F-01: `edge` is the DISPLAY edge dragged; the moved SOURCE edge follows
    // direction — reversed playback swaps them (display head = source tail).
    // Display duration derives from the source window through the rate, the
    // inverse of resolve_source_time (source_time.rs). At 1x forward every
    // value below reduces to the previous behaviour.
    let rate = clip_source_rate(&primary);
    let reversed = clip_is_reversed(&primary);
    let edge_left = matches!(edge, TrimEdge::Left);
    let moved_from = edge_left != reversed;
    let min_src = MIN_CLIP_MS * rate;
    let (mut from, mut to) = if moved_from {
        (
            clamp_trim_value_min(
                TimeRange {
                    from: new_trim.from,
                    to: primary.trim.to,
                },
                bounds.0,
                bounds.1,
                min_src,
            )
            .from,
            primary.trim.to,
        )
    } else {
        (
            primary.trim.from,
            clamp_trim_value_min(
                TimeRange {
                    from: primary.trim.from,
                    to: new_trim.to,
                },
                bounds.0,
                bounds.1,
                min_src,
            )
            .to,
        )
    };
    let mut new_duration = ((to - from) / rate).max(MIN_CLIP_MS);
    let new_display = if anchor_left {
        TimeRange {
            from: primary.display.from,
            to: primary.display.from + new_duration,
        }
    } else {
        let max_window = primary.display.to;
        if new_duration > max_window {
            new_duration = max_window.max(MIN_CLIP_MS);
            // Shrink the SOURCE window to fit the display cap, moving the
            // moved edge inward, then re-clamp for bounds/minimum.
            let cap_src = new_duration * rate;
            if moved_from {
                from = to - cap_src;
            } else {
                to = from + cap_src;
            }
            let re = clamp_trim_value_min(
                TimeRange { from, to },
                bounds.0,
                bounds.1,
                min_src,
            );
            from = re.from;
            to = re.to;
            new_duration = (to - from) / rate;
        }
        TimeRange {
            from: primary.display.to - new_duration,
            to: primary.display.to,
        }
    };

    let mut updated = HashMap::new();
    updated.insert(
        primary.id.clone(),
        clone_with_time(&primary, TimeRange { from, to }, new_display),
    );
    let delta = new_display.to - primary.display.to;
    // D20: a head trim keeps the tail anchored, so the tail delta is zero -
    // the linked companion must follow the HEAD delta instead.
    let link_delta = if matches!(edge, TrimEdge::Left) {
        new_display.from - primary.display.from
    } else {
        delta
    };

    if let Some(group) = &primary.link_group_id {
        for (id, other) in &project.clips {
            if id == &primary.id || other.link_group_id.as_deref() != Some(group.as_str()) {
                continue;
            }
            let b = match recovery {
                Some(TrimRecovery::Full) => hard_bounds_ms(other),
                _ => soft_bounds_ms(other),
            };
            // F-01: linked sync goes through EACH partner's own rate/direction.
            // The display delta is shared; the source delta is
            // `link_delta * partner_rate` on the partner's moved source edge.
            let orate = clip_source_rate(other);
            let orev = clip_is_reversed(other);
            let o_moved_from = edge_left != orev;
            let o_min_src = MIN_CLIP_MS * orate;
            let src_delta = link_delta * orate;
            let (mut ofrom, mut oto);
            if o_moved_from {
                ofrom = clamp_trim_value_min(
                    TimeRange {
                        from: other.trim.from + src_delta,
                        to: other.trim.to,
                    },
                    b.0,
                    b.1,
                    o_min_src,
                )
                .from;
                oto = other.trim.to;
            } else {
                oto = clamp_trim_value_min(
                    TimeRange {
                        from: other.trim.from,
                        to: other.trim.to + src_delta,
                    },
                    b.0,
                    b.1,
                    o_min_src,
                )
                .to;
                ofrom = other.trim.from;
            }
            let mut odur = ((oto - ofrom) / orate).max(MIN_CLIP_MS);
            let odisplay = if anchor_left {
                TimeRange {
                    from: other.display.from,
                    to: other.display.from + odur,
                }
            } else {
                let max_w = other.display.to;
                if odur > max_w {
                    odur = max_w.max(MIN_CLIP_MS);
                    let cap_src = odur * orate;
                    if o_moved_from {
                        ofrom = oto - cap_src;
                    } else {
                        oto = ofrom + cap_src;
                    }
                    let re = clamp_trim_value_min(
                        TimeRange {
                            from: ofrom,
                            to: oto,
                        },
                        b.0,
                        b.1,
                        o_min_src,
                    );
                    ofrom = re.from;
                    oto = re.to;
                    odur = (oto - ofrom) / orate;
                }
                TimeRange {
                    from: other.display.to - odur,
                    to: other.display.to,
                }
            };
            updated.insert(
                id.clone(),
                clone_with_time(
                    other,
                    TimeRange {
                        from: ofrom,
                        to: oto,
                    },
                    odisplay,
                ),
            );
        }
    }

    if ripple && delta != 0.0 {
        let anchor = primary.display.to;
        let snapshot: Vec<(String, Clip)> = project
            .clips
            .iter()
            .map(|(id, c)| (id.clone(), c.clone()))
            .collect();
        // D-03: validate the full ripple move set before mutating/returning.
        // If any downstream clip that ripple would shift sits on a locked
        // track, decline the entire ripple trim atomically.
        for (id, other) in &snapshot {
            if updated.contains_key(id) || other.display.from < anchor {
                continue;
            }
            if project
                .tracks
                .get(&other.track_id)
                .is_some_and(|t| t.locked)
            {
                return (HashMap::new(), HashMap::new(), Vec::new());
            }
        }
        for (id, other) in snapshot {
            if updated.contains_key(&id) || other.display.from < anchor {
                continue;
            }
            let duration = other.display.to - other.display.from;
            let display_from = (other.display.from + delta).max(0.0);
            let display_to = display_from + duration;
            updated.insert(
                id,
                clone_with_time(
                    &other,
                    other.trim,
                    TimeRange {
                        from: display_from,
                        to: display_to,
                    },
                ),
            );
        }
    }

    let touched: HashSet<String> = updated.keys().cloned().collect();
    let mut updated_transitions = HashMap::new();
    let mut removed = Vec::new();
    for transition in project.transitions.values() {
        let involves = touched.contains(&transition.outgoing_clip_id)
            || transition
                .incoming_clip_id
                .as_ref()
                .is_some_and(|id| touched.contains(id));
        if !involves {
            continue;
        }
        let outgoing = match updated.get(&transition.outgoing_clip_id) {
            Some(c) => Some(c.clone()),
            None => project.clips.get(&transition.outgoing_clip_id).cloned(),
        };
        let Some(outgoing) = outgoing else { continue };
        let incoming = transition
            .incoming_clip_id
            .as_ref()
            .and_then(|id| match updated.get(id) {
                Some(c) => Some(c.clone()),
                None => project.clips.get(id).cloned(),
            });
        let left = available_outgoing_handle(&outgoing);
        let right = incoming
            .as_ref()
            .map(available_incoming_handle)
            .unwrap_or(0.0);
        let clip_duration = outgoing.display.to - outgoing.display.from;
        let clamped = clamp_transition_duration(
            transition.duration_ms,
            transition.placement,
            transition.alignment,
            left,
            right,
            clip_duration,
        );
        if clamped < MIN_CLIP_MS {
            removed.push(transition.id.clone());
        } else if clamped < transition.duration_ms {
            let mut shrunk = transition.clone();
            shrunk.duration_ms = clamped;
            updated_transitions.insert(shrunk.id.clone(), shrunk);
        }
    }
    (updated, updated_transitions, removed)
}
