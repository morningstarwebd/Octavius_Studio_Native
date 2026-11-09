#![allow(non_snake_case)]

//! Relationship-preserving transition retargeting for atomic structural
//! edits: split / merge / unmerge / clear-all.
//!
//! Contract (user decision 2026-11-09): a transition survives when its
//! semantic boundaries still exist after the operation. Its endpoints are
//! re-pointed (transition id, kind, placement, handles, params and all other
//! properties preserved); it is deleted only when an endpoint's boundary
//! genuinely disappeared. An ambiguous mapping rejects the whole candidate
//! operation instead of guessing.
//!
//! Boundary resolution (placement decides which clip edge an endpoint
//! anchors):
//!   - placement In  -> the endpoint's clip ENTRANCE (IN = entrance)
//!   - placement Out -> the endpoint's clip EXIT (OUT = exit)
//!   - placement Between, incoming -> the incoming clip's ENTRANCE
//!   - placement Between, outgoing -> the outgoing clip's EXIT
//!
//! Operations supply an `endpoint_of(clip_id, role)` map:
//!   Some(new_id) -> boundary persists under a replacement clip
//!   None         -> boundary genuinely lost (delete the transition)
//!   absent id    -> not part of the operation (identity)

use crate::model::{Project, TransitionPlacement};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TransitionRole {
    Entrance,
    Exit,
}

pub(crate) fn endpoint_role(placement: TransitionPlacement, is_incoming: bool) -> TransitionRole {
    match (placement, is_incoming) {
        (TransitionPlacement::In, _) => TransitionRole::Entrance,
        (TransitionPlacement::Out, _) => TransitionRole::Exit,
        (TransitionPlacement::Between, true) => TransitionRole::Entrance,
        (TransitionPlacement::Between, false) => TransitionRole::Exit,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum EndpointMap {
    /// Clip not part of the operation; endpoint unchanged.
    Identity,
    /// Boundary persists under a (possibly new) clip id.
    Retarget(String),
    /// The anchored boundary genuinely disappeared.
    Lost,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum TransitionAction {
    Keep,
    Delete { id: String },
    Retarget { id: String, outgoing_clip_id: String, incoming_clip_id: Option<String> },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum TransitionRetargetError {
    /// Re-mapping produced a self-reference; the candidate must be rejected.
    Ambiguous { transition_id: String },
}

/// Resolve the fate of every transition in `project` for the operation
/// described by `endpoint_of`. Pure read; planning is done BEFORE any mutation
/// so a failed candidate leaves the project bit-for-bit untouched.
pub(crate) fn plan_transition_actions(
    project: &Project,
    mut endpoint_of: impl FnMut(&str, TransitionRole) -> EndpointMap,
) -> Result<Vec<TransitionAction>, TransitionRetargetError> {
    let mut out = Vec::with_capacity(project.transitions.len());
    for t in project.transitions.values() {
        let out_map = endpoint_of(&t.outgoing_clip_id, endpoint_role(t.placement, false));
        let in_map = t
            .incoming_clip_id
            .as_deref()
            .map(|id| endpoint_of(id, endpoint_role(t.placement, true)));
        let lost = out_map == EndpointMap::Lost || in_map.as_ref() == Some(&EndpointMap::Lost);
        if lost {
            out.push(TransitionAction::Delete { id: t.id.clone() });
            continue;
        }
        let in_unchanged = in_map
            .as_ref()
            .map(|m| *m == EndpointMap::Identity)
            .unwrap_or(true);
        if out_map == EndpointMap::Identity && in_unchanged {
            out.push(TransitionAction::Keep);
            continue;
        }
        let resolve = |m: EndpointMap, orig: &Option<String>| match m {
            EndpointMap::Retarget(id) => Some(id),
            EndpointMap::Identity | EndpointMap::Lost => orig.clone(),
        };
        let out_id = resolve(out_map, &Some(t.outgoing_clip_id.clone()))
            .expect("endpoint_of returned Lost after the lost check");
        let in_id = resolve(in_map.unwrap_or(EndpointMap::Identity), &t.incoming_clip_id);
        if in_id.as_deref() == Some(out_id.as_str()) {
            return Err(TransitionRetargetError::Ambiguous { transition_id: t.id.clone() });
        }
        out.push(TransitionAction::Retarget { id: t.id.clone(), outgoing_clip_id: out_id, incoming_clip_id: in_id });
    }
    Ok(out)
}

/// Apply a previously validated plan. Must be called AFTER planning succeeds
/// and as part of the same candidate-project mutation.
pub(crate) fn apply_transition_actions(project: &mut Project, actions: Vec<TransitionAction>) {
    for a in actions {
        match a {
            TransitionAction::Keep => {}
            TransitionAction::Delete { id } => {
                project.transitions.remove(&id);
            }
            TransitionAction::Retarget { id, outgoing_clip_id, incoming_clip_id } => {
                if let Some(t) = project.transitions.get_mut(&id) {
                    t.outgoing_clip_id = outgoing_clip_id;
                    t.incoming_clip_id = incoming_clip_id;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, Transition, TransitionHandles};
    use std::collections::HashMap;

    fn project() -> Project { crate::model::create_empty_project("retarget_test") }

    fn transition(id: &str, placement: TransitionPlacement, outgoing: &str, incoming: Option<&str>) -> Transition {
        Transition {
            id: id.to_string(),
            kind: "crossfade".to_string(),
            outgoing_clip_id: outgoing.to_string(),
            incoming_clip_id: incoming.map(str::to_string),
            placement,
            duration_ms: 250.0,
            alignment: crate::model::TransitionAlignment::Center,
            easing: crate::model::TransitionEasing::Linear,
            params: HashMap::new(),
            reverse: false,
            handles: TransitionHandles { left_available_ms: 10_000.0, right_available_ms: 10_000.0, warning: false },
        }
    }

    fn with_transition(p: &mut Project, t: Transition) { p.transitions.insert(t.id.clone(), t); }

    #[test]
    fn ambiguous_mapping_is_rejected_without_touching_the_project() {
        let mut p = project();
        with_transition(&mut p, transition("tr", TransitionPlacement::Between, "a", Some("b")));
        // Force a broken closure: every endpoint maps to the same new id.
        let err = plan_transition_actions(&p, |_id, _role| EndpointMap::Retarget("same".to_string()))
            .unwrap_err();
        assert_eq!(err, TransitionRetargetError::Ambiguous { transition_id: "tr".to_string() });
        assert_eq!(p.transitions["tr"].outgoing_clip_id, "a");
        assert_eq!(p.transitions["tr"].incoming_clip_id.as_deref(), Some("b"));
    }

    #[test]
    fn lost_endpoint_cascades_the_transition_and_keeps_others() {
        let mut p = project();
        with_transition(&mut p, transition("tr1", TransitionPlacement::Between, "a", Some("b")));
        with_transition(&mut p, transition("tr2", TransitionPlacement::In, "z", None));
        let plan = plan_transition_actions(&p, |id, _role| {
            if id == "a" { EndpointMap::Lost } else { EndpointMap::Identity }
        })
        .unwrap();
        apply_transition_actions(&mut p, plan);
        assert!(!p.transitions.contains_key("tr1"), "endpoint lost -> transition must cascade-delete atomically");
        assert!(p.transitions.contains_key("tr2"), "unrelated transition must survive");
    }

    #[test]
    fn untouched_transition_survives_byte_for_byte() {
        let mut p = project();
        with_transition(&mut p, transition("tr", TransitionPlacement::Between, "a", Some("b")));
        let before = p.transitions.get("tr").unwrap().clone();
        let plan = plan_transition_actions(&p, |_id, _role| EndpointMap::Identity).unwrap();
        apply_transition_actions(&mut p, plan);
        assert_eq!(&before, p.transitions.get("tr").unwrap());
    }
}
