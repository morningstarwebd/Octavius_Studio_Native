use super::*;
use crate::browser::host::*;

#[test]
fn a_health_probe_fails_in_seconds_not_tens_of_seconds() {
    assert!(
        CdpPurpose::Health.timeout_ms() <= 2_000,
        "a readiness probe must not hold the panel for {}ms",
        CdpPurpose::Health.timeout_ms()
    );
    // And it is the shortest tier, strictly.
    for other in [
        CdpPurpose::Actuation,
        CdpPurpose::Navigation,
        CdpPurpose::Perception,
    ] {
        assert!(
            CdpPurpose::Health.timeout_ms() < other.timeout_ms(),
            "health ({}) must be the shortest tier, not equal to {other:?}",
            CdpPurpose::Health.timeout_ms()
        );
    }
}

#[test]
fn the_bulky_reads_are_the_only_tier_that_keeps_the_long_bound() {
    // Perception is genuinely slow — a 600KB AX tree plus an 800KB DOM. The
    // fix must not have truncated it, because a fast wrong answer is worse
    // than a slow right one.
    assert_eq!(CdpPurpose::Perception.timeout_ms(), CDP_TIMEOUT_MS);
    assert!(CdpPurpose::Navigation.timeout_ms() < CDP_TIMEOUT_MS);
    assert!(CdpPurpose::Actuation.timeout_ms() < CDP_TIMEOUT_MS);
}

#[test]
fn purpose_is_inferred_from_the_method_but_a_caller_can_override_it() {
    assert_eq!(
        CdpPurpose::for_method("Accessibility.getFullAXTree"),
        CdpPurpose::Perception
    );
    assert_eq!(
        CdpPurpose::for_method("DOM.getDocument"),
        CdpPurpose::Perception
    );
    assert_eq!(
        CdpPurpose::for_method("Page.navigate"),
        CdpPurpose::Navigation
    );
    // `Runtime.evaluate` is the transport for everything, from a one-line
    // readiness probe to a full media probe. The method cannot say which tier
    // it is — which is exactly why `cdp_for` exists.
    assert_eq!(
        CdpPurpose::for_method("Runtime.evaluate"),
        CdpPurpose::Actuation,
        "the default must be the middle tier; callers that know pass a purpose"
    );
    // And the timeout error must still be recognisable by callers who match
    // on it, or every existing diagnostic breaks.
    assert!(!HOST_CDP_TIMEOUT.is_empty());
}

/// A New Tab lands on the browser home, not on `about:blank`.
#[test]
fn a_new_tab_is_not_blank() {
    // A production run traced `+` creating a controller, storing it, placing it
    // and focusing it, with no navigation at all — a literal about:blank. The
    // trace was accurate and the behaviour was wrong: a blank new tab reads as
    // broken, and it is also unnameable, since a blank page has neither a title
    // nor a hostname for the label to fall back to.
    assert!(
        BROWSER_HOME_URL.starts_with("https://"),
        "the home page must be https, got {BROWSER_HOME_URL}",
    );
    assert!(
        !BROWSER_HOME_URL.contains("about:blank"),
        "the default new tab must not be blank",
    );
}
