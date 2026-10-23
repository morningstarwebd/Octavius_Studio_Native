use super::*;
use crate::browser::host::*;
use crate::browser::host::{advance_readiness, BrowserReadiness as S, ReadinessEvent as E};


/// The whole first open, in order. Skipping a stage is not allowed: a page
/// that answers before it is shown must not mark the browser interactive,
/// or a background tab's probe would declare an invisible browser usable.
#[test]
fn a_first_open_walks_every_stage_in_order() {
    let mut state = S::Closed;
    for (event, expected) in [
        (E::EnsureStarted, S::Starting),
        (E::HostLive, S::HostReady),
        (E::BoundsApplied, S::SurfaceReady),
        (E::Shown, S::Visible),
        (E::PageAnswered, S::Interactive),
    ] {
        state = advance_readiness(state, event);
        assert_eq!(state, expected, "after {event:?}");
    }
}

/// A page answering early must not skip ahead. Interactive requires
/// visibility; this is the rule that stops a background probe from
/// declaring an unshown browser usable.
#[test]
fn a_page_that_answers_before_it_is_shown_changes_nothing() {
    assert_eq!(
        advance_readiness(S::HostReady, E::PageAnswered),
        S::HostReady
    );
    assert_eq!(
        advance_readiness(S::SurfaceReady, E::PageAnswered),
        S::SurfaceReady
    );
    assert_eq!(
        advance_readiness(S::Closed, E::PageAnswered),
        S::Closed
    );
}

/// Hiding is not unreadiness. The previous coupling made a restored panel
/// re-run the starting sequence — "starting…" for a browser that had been
/// interactive seconds earlier — and made hide/show flap the state.
#[test]
fn hiding_never_regresses_the_browser() {
    for stage in [
        S::Closed,
        S::HostReady,
        S::SurfaceReady,
        S::Visible,
        S::Interactive,
    ] {
        assert_eq!(
            advance_readiness(stage, E::Hidden),
            stage,
            "{stage:?} must survive being hidden"
        );
    }
}

/// A creation failure only closes a browser that was still starting. A
/// failure reported against a live browser is evidence about the wrong
/// thing, and must not demote it.
#[test]
fn a_failed_creation_closes_only_a_browser_that_was_starting() {
    assert_eq!(advance_readiness(S::Starting, E::HostFailed), S::Closed);
    assert_eq!(advance_readiness(S::Visible, E::HostFailed), S::Visible);
    assert_eq!(
        advance_readiness(S::Interactive, E::HostFailed),
        S::Interactive
    );
}

/// Destroy always closes, and a new generation always restarts. Nothing
/// cached — bounds included — addresses the next browser.
#[test]
fn destroy_closes_from_anywhere_and_a_new_ensure_restarts() {
    for stage in [
        S::Starting,
        S::HostReady,
        S::SurfaceReady,
        S::Visible,
        S::Interactive,
    ] {
        assert_eq!(advance_readiness(stage, E::Destroyed), S::Closed);
        assert_eq!(
            advance_readiness(S::Closed, E::EnsureStarted),
            S::Starting
        );
    }
    // Serialises in snake_case for the React client, like everything else
    // on this wire.
    let json = serde_json::to_string(&S::Interactive).expect("readiness must serialize");
    assert_eq!(json, r#""interactive""#, "{json}");
}
