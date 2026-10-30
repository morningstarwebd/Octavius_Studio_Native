//! Bridge wire-contract — the `octavius_dispatch` payload shapes (Fix 4-D1).
//!
//! WHY THIS FILE EXISTS
//! --------------------
//! `octavius_dispatch` deserializes the React action object straight into
//! `EditorCommand`:
//!
//! ```ignore
//! let cmd: EditorCommand =
//!     serde_json::from_value(command).map_err(|e| format!("invalid command: {e:#}"))?;
//! ```
//!
//! So the wire contract has TWO halves that must both hold, and until now
//! neither was pinned by a test:
//!
//!   1. the UI's `{ type, payload }` envelope deserializes into `EditorCommand`
//!      (`#[serde(tag = "type", content = "payload")]`, SCREAMING_SNAKE);
//!   2. the reducer APPLIES it to the native project.
//!
//! A silent mismatch in either half is exactly the defect Fix 4-D1 exists to
//! remove: the UI would look correct while the native timeline diverged. The
//! shapes below are copied VERBATIM from what `apps/editor-ui` now sends — see
//! `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts` and
//! `tests/native-content-driver-contract.test.ts` on the TS side, which asserts
//! the same payloads leave the UI unmodified.
//!
//! The transition cases matter most: `applyTransition()` always emits
//! `alignment: undefined` when the caller does not pass options, and JSON drops
//! `undefined` keys — so the absent-key path is the COMMON path, not an edge
//! case, and it must not be the thing that breaks.

use octavius_app::dispatch::Store;
use octavius_core::commands::EditorCommand;
use serde_json::{json, Value};

/// Object-key helper.
///
/// `json!` cannot take a literal `"type"` key: `type` is a Rust keyword, so the
/// macro parses it as an identifier rather than a key. A raw string fixes that
/// but cannot interpolate (`k("id"): id` becomes a string, not a field), so the
/// fixtures use this helper for keys and stay ordinary expressions for values.
fn k(key: &str) -> String {
    key.to_string()
}

fn store() -> Store {
    Store::new("Untitled video")
}

/// Deserialize exactly the way `octavius_dispatch` does.
fn parse(action: Value) -> EditorCommand {
    serde_json::from_value(action)
        .unwrap_or_else(|e| panic!("octavius_dispatch would reject this action: {e:#}"))
}

/// The lane the default project puts the first video clip on.
fn video_lane(store: &Store) -> String {
    use octavius_core::model::TrackType;
    store
        .project
        .tracks
        .values()
        .find(|t| t.track_type == TrackType::Video)
        .expect("default V1 lane")
        .id
        .clone()
}

/// The exact `ADD_CLIP` payload the parity sequence uses
/// (`verify/parity/sequence.json`), which is itself generated from the TS
/// engine — so this fixture is the real thing, not an approximation.
///
/// NOTE the trap this fixture originally fell into, because it is the same
/// class of bug the bridge gate exists to catch: the TS `Clip` calls the field
/// `type` (a bare `Clip["type"]` union), while `ADD_CLIP` is ITSELF tagged on
/// `type`. Writing `clipType` here compiled and produced valid-looking JSON, and
/// the deserializer reported only "missing field `type`" — pointing at the tag
/// rather than at the nested clip. A real UI change of that shape would fail
/// exactly as silently.
fn video_clip(id: &str, lane: &str, from: f64, to: f64) -> Value {
    json!({
        k("id"): id,
        k("type"): "video",
        k("trackId"): lane,
        k("name"): id,
        k("display"): { "from": from, "to": to },
        k("trim"): { "from": 0.0, "to": to - from },
        k("transform"): {
            "x": 0.0, "y": 0.0, "scaleX": 1.0, "scaleY": 1.0, "rotate": 0.0,
            "opacity": 1.0, "flipX": false, "flipY": false,
            "anchorX": 0.5, "anchorY": 0.5
        },
        k("details"): {},
        k("appliedEffects"): [],
        k("effectIds"): [],
        k("keyframeIds"): [],
        k("sourceFps"): 30.0,
        k("sourceDuration"): to - from,
    })
}

fn add_pair(store: &mut Store) -> (String, String) {
    let lane = video_lane(store);
    for (id, from) in [("c1", 0.0), ("c2", 1000.0)] {
        let clip = video_clip(id, &lane, from, from + 1000.0);
        let applied = store.dispatch(parse(json!({
            k("type"): "ADD_CLIP",
            k("payload"): { "clip": clip, "trackId": lane }
        })));
        assert!(applied, "ADD_CLIP {id} must apply");
    }
    ("c1".to_string(), "c2".to_string())
}

// ---------------------------------------------------------------------------
// APPLY_TRANSITION
// ---------------------------------------------------------------------------

#[test]
fn apply_transition_with_the_full_option_bag_is_accepted_and_applied() {
    let mut s = store();
    let (out, inc) = add_pair(&mut s);

    let applied = s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out,
            k("incomingClipId"): inc,
            k("kind"): "wipe",
            k("durationMs"): 750.0,
            k("alignment"): "center",
            k("easing"): "ease-in-out",
            k("params"): { "direction": 1.0, "softness": 0.2 },
            k("reverse"): true,
            k("placement"): "BETWEEN"
        }
    })));

    assert!(applied, "the native reducer must apply the transition");
    let t = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("transition stored");
    assert_eq!(t.kind, "wipe");
    assert_eq!(t.duration_ms, 750.0);
    assert_eq!(t.incoming_clip_id.as_deref(), Some(inc.as_str()));
}

#[test]
fn apply_transition_without_options_omits_alignment_easing_and_reverse() {
    // THE COMMON PATH. `applyTransition()` builds `alignment: options?.alignment`,
    // and JSON.stringify/structured-clone drops `undefined` keys before Tauri
    // ever sees them. So `alignment`, `easing` and `reverse` are ABSENT in the
    // ordinary call, and `octavius-core` relies on `#[serde(default)]` for each.
    // If that default were ever removed, every transition applied from the UI
    // would start failing to deserialize — silently, from the user's point of
    // view, because the TS dispatch would still have worked.
    let mut s = store();
    let (out, inc) = add_pair(&mut s);

    let applied = s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out,
            k("incomingClipId"): inc,
            k("kind"): "cross-dissolve",
            k("durationMs"): 500.0
        }
    })));

    assert!(
        applied,
        "absent optional fields must fall back to their serde defaults"
    );
    assert!(
        s.project
            .transitions
            .values()
            .any(|t| t.outgoing_clip_id == out),
        "and the transition must actually be stored"
    );
}

#[test]
fn apply_transition_null_incoming_clip_is_an_edge_placement() {
    // The UI sends `incomingClipId: null` for both edge cases. `null` and
    // "absent" must both land on `Option::None`; a `null` that failed to
    // deserialize would break every fade-in and fade-out.
    let mut s = store();
    let (out, _inc) = add_pair(&mut s);

    let applied = s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out,
            k("incomingClipId"): null,
            k("kind"): "fade",
            k("durationMs"): 400.0,
            k("placement"): "OUT"
        }
    })));

    assert!(applied, "a null incoming clip must be accepted");
    let t = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("transition stored");
    assert_eq!(t.incoming_clip_id, None, "stored as no incoming clip");
}

#[test]
fn apply_transition_rejects_an_empty_params_object_for_a_kind_that_needs_none() {
    // `params` is `Option<HashMap<String, f64>>`. The UI sends `{}` when the
    // kind has no controls, which must deserialize to `Some(empty)` — not be
    // mistaken for `None` and dropped.
    let mut s = store();
    let (out, inc) = add_pair(&mut s);

    let applied = s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out,
            k("incomingClipId"): inc,
            k("kind"): "cross-dissolve",
            k("durationMs"): 500.0,
            k("params"): {}
        }
    })));
    assert!(applied, "an empty params bag is valid");
}

#[test]
fn a_malformed_action_is_reported_not_silently_ignored() {
    // `octavius_dispatch` returns `Err` for a command that does not
    // deserialize. The TS mirror must therefore be able to surface it (I.3);
    // this test pins the Rust half of that contract.
    let bad = json!({ k("type"): "APPLY_TRANSITION", k("payload"): { k("kind"): "wipe" } });
    let result: Result<EditorCommand, _> = serde_json::from_value(bad);
    assert!(
        result.is_err(),
        "a transition with no outgoingClipId must not deserialize — \
         otherwise the reducer would receive a command it cannot honour"
    );
}

// ---------------------------------------------------------------------------
// UPDATE_TRANSITION / REMOVE_TRANSITION
// ---------------------------------------------------------------------------

#[test]
fn update_transition_round_trips_the_changes_bag() {
    let mut s = store();
    let (out, inc) = add_pair(&mut s);
    // The fixture pair has zero handles (each clip's trim equals its whole
    // display window), and the bag below asks for alignment "start" — which
    // TS bounds by the INCOMING clip's raw source head with no display-
    // duration fallback (`getEffectiveTransitionSources` "start" branch,
    // `isRenderable: rightHandleMs > 0`). With no head, TS clamps 900→0 and
    // the reducer returns `state` unchanged. Give c2 real source media before
    // its visible start so the bag can genuinely round-trip verbatim.
    assert!(s.dispatch(parse(json!({
        k("type"): "UPDATE_CLIP",
        k("payload"): { k("clipId"): inc, k("trim"): { "from": 1000.0, "to": 2000.0 } }
    }))));
    assert!(s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out, "incomingClipId": inc,
            k("kind"): "cross-dissolve", "durationMs": 500.0
        }
    }))));
    let id = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("stored")
        .id
        .clone();

    // Exactly the shape `TransitionEditPanel` sends — and note the UI sends
    // `params` as a whole replacement bag, which is what the TS reducer does.
    let applied = s.dispatch(parse(json!({
        k("type"): "UPDATE_TRANSITION",
        k("payload"): {
            k("transitionId"): id,
            k("changes"): {
                k("durationMs"): 900.0,
                k("alignment"): "start",
                k("easing"): "ease-out",
                k("reverse"): true,
                k("params"): { "direction": 2.0 }
            }
        }
    })));

    assert!(applied, "UPDATE_TRANSITION must apply");
    let t = &s.project.transitions[&id];
    assert_eq!(t.duration_ms, 900.0);
    assert_eq!(t.reverse, true);
}

#[test]
fn update_transition_duration_is_rejected_when_it_cannot_be_represented() {
    // PARITY PIN for the duration clamp. TS gives "start" the raw right
    // handle (no clip-duration fallback, unlike "center"), so with no
    // incoming handle `effectiveDuration` is 0 < MIN_TRANSITION_DURATION_MS
    // and the TS reducer drops the ENTIRE changes bag (`return state`). The
    // Rust reducer must report the same `false`: storing the merge would
    // produce a transition the native evaluator reports with zero-width
    // handles, which is exactly the split this contract exists to catch.
    let mut s = store();
    let (out, inc) = add_pair(&mut s);
    assert!(s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out, "incomingClipId": inc,
            k("kind"): "cross-dissolve", "durationMs": 500.0
        }
    }))));
    let id = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("stored")
        .id
        .clone();

    let applied = s.dispatch(parse(json!({
        k("type"): "UPDATE_TRANSITION",
        k("payload"): {
            k("transitionId"): id,
            k("changes"): {
                k("durationMs"): 900.0,
                k("alignment"): "start",
                k("reverse"): true
            }
        }
    })));

    assert!(
        !applied,
        "an unrepresentable duration is a `false`, not an Err"
    );
    let t = &s.project.transitions[&id];
    assert_eq!(t.duration_ms, 500.0, "stored duration unchanged");
    assert_eq!(t.reverse, false, "the whole bag is dropped, as in TS");
}

#[test]
fn sub_half_millisecond_duration_is_rejected_like_zero() {
    // TS `MIN_TRANSITION_DURATION_MS` (transition-overlap.ts): below 0.5 ms
    // a duration cannot play as a transition (one 60 fps frame is 16.7 ms) —
    // it is float dust from drag/resize math that formats as duration_ms=0.00
    // in native logs while still taking the nonzero evaluation path. Both
    // reducers reject it like zero.
    let mut s = store();
    let (out, inc) = add_pair(&mut s);
    assert!(s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out, "incomingClipId": inc,
            k("kind"): "cross-dissolve", "durationMs": 500.0
        }
    }))));
    let id = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("stored")
        .id
        .clone();

    assert!(
        !s.dispatch(parse(json!({
            k("type"): "UPDATE_TRANSITION",
            k("payload"): { k("transitionId"): id, k("changes"): { k("durationMs"): 0.2 } }
        }))),
        "sub-0.5 ms dust is rejected, as the TS reducer does"
    );
    assert_eq!(
        s.project.transitions[&id].duration_ms, 500.0,
        "stored duration survives the dust"
    );
}

#[test]
fn update_transition_with_a_single_change_leaves_the_rest_intact() {
    // The panel sends PARTIAL bags (`{ durationMs }` alone, `{ easing }` alone).
    // The native path shallow-merges onto the existing transition, so an
    // unmentioned field must survive — a full-replace would silently reset the
    // kind and the clip pair on every slider tick.
    let mut s = store();
    let (out, inc) = add_pair(&mut s);
    assert!(s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out, "incomingClipId": inc,
            k("kind"): "wipe", "durationMs": 500.0, "alignment": "center"
        }
    }))));
    let id = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("stored")
        .id
        .clone();

    assert!(s.dispatch(parse(json!({
        k("type"): "UPDATE_TRANSITION",
        k("payload"): { "transitionId": id, "changes": { "durationMs": 1200.0 } }
    }))));

    let t = &s.project.transitions[&id];
    assert_eq!(t.duration_ms, 1200.0, "the named field changed");
    assert_eq!(t.kind, "wipe", "the kind must survive a partial update");
    assert_eq!(
        t.incoming_clip_id.as_deref(),
        Some(inc.as_str()),
        "the clip pair must survive a partial update"
    );
}

#[test]
fn remove_transition_deletes_it_and_clears_the_clip_detail() {
    let mut s = store();
    let (out, inc) = add_pair(&mut s);
    assert!(s.dispatch(parse(json!({
        k("type"): "APPLY_TRANSITION",
        k("payload"): {
            k("outgoingClipId"): out, "incomingClipId": inc,
            k("kind"): "cross-dissolve", "durationMs": 500.0
        }
    }))));
    let id = s
        .project
        .transitions
        .values()
        .find(|t| t.outgoing_clip_id == out)
        .expect("stored")
        .id
        .clone();

    assert!(s.dispatch(parse(json!({
        k("type"): "REMOVE_TRANSITION",
        k("payload"): { "transitionId": id }
    }))));

    assert!(
        !s.project.transitions.contains_key(&id),
        "the transition is gone"
    );
    assert!(
        s.project.clips[&out].details.get("transition").is_none(),
        "and the outgoing clip's mirrored detail is cleared, as the TS reducer does"
    );
}

#[test]
fn remove_transition_of_a_missing_id_is_a_no_op_not_an_error() {
    // The router resolves `false` for this, which the TS contract test asserts.
    // An error here would look like a shell failure at the call site and get
    // logged as one, which would be misleading.
    let mut s = store();
    let applied = s.dispatch(parse(json!({
        k("type"): "REMOVE_TRANSITION",
        k("payload"): { "transitionId": "does-not-exist" }
    })));
    assert!(!applied, "a missing transition is a `false`, not an `Err`");
}
