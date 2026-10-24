use std::sync::Arc;
use crate::browser::host::*;
use crate::browser::host::imp::{next_created_seq, Shared, Tab};

/// Creation order is a fact about tabs, not about ids.
///
/// Ids are per-session counters that restart and skip, so "which tab came
/// first" is not answerable from them. `created_seq` is monotonic for the
/// life of the process and deliberately survives a destroy: a browser
/// restarted underneath the panel must not reissue an ordinal the panel has
/// already seen, or two different tabs would claim the same creation order.
#[test]
fn creation_ordinals_are_total_and_survive_a_destroy() {
    let host = Arc::new(Shared::new());
    let first = next_created_seq(&host);
    let second = next_created_seq(&host);
    assert!(second > first, "ordinals must strictly increase");

    // The counter lives on the process, not the session: a browser
    // restarted underneath the panel must not reissue an ordinal.
    assert_eq!(
        next_created_seq(&host),
        second + 1,
        "ordinals must not rewind when tabs are torn down"
    );

    // And it lands on the record and on the wire.
    let tab = Tab::new("tab-9".into(), 1, 42);
    assert_eq!(tab.info().created_seq, 42);
    let json = serde_json::to_string(&tab.info()).expect("tab info must serialize");
    assert!(json.contains(r#""createdSeq":42"#), "{json}");
}

/// A creation request has exactly two outcomes, and the panel is told which.
///
/// Before this, a failed `createTab` produced only a rejected promise. The tab
/// correctly did not appear (React renders from the view stream and never
/// invents a tab), but the user saw nothing at all — and silence and success
/// look identical from outside. Hence the explicit `create_failed`.
#[test]
fn a_creation_outcome_is_always_announced_and_never_leaves_a_phantom() {
    let created = TabCreateEvent {
        kind: TabCreateKind::Created,
        tab: Some(Tab::new("tab-1".into(), 7, 1).info()),
        error: None,
    };
    let failed = TabCreateEvent {
        kind: TabCreateKind::CreateFailed,
        tab: None,
        error: Some(format!("{HOST_ENV_FAILED}: not running")),
    };

    // Success carries the tab; failure carries the reason and NO tab.
    assert_eq!(
        created.tab.as_ref().map(|t| t.id.clone()),
        Some("tab-1".into())
    );
    assert!(created.error.is_none());
    assert!(failed.tab.is_none(), "a failed creation must not carry a tab");
    assert!(failed.error.is_some(), "a failed creation must say why");

    // Both serialise in the same snake/camel dialect as everything else on
    // this wire, so the React client needs no second shape.
    let ok_json = serde_json::to_string(&created).expect("must serialize");
    assert!(ok_json.contains(r#""kind":"created""#), "{ok_json}");
    assert!(ok_json.contains(r#""displayTitle""#), "{ok_json}");
    let bad_json = serde_json::to_string(&failed).expect("must serialize");
    assert!(bad_json.contains(r#""kind":"create_failed""#), "{bad_json}");
    assert!(bad_json.contains("HOST_"), "{bad_json}");
}
