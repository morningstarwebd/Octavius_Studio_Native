//! Categorical outcomes for a browser step.
//!
//! The rule this module exists to enforce:
//!
//! ```text
//! an empty result must never mean "nothing is there"
//! ```
//!
//! An empty element list is equally consistent with "the DOM was truncated",
//! "auth intervened", "the page changed underneath us", or "perception failed".
//! An agent that cannot tell those apart will confidently report that a page
//! has no download buttons when in fact it never saw the page.
//!
//! So every step returns an [`Outcome`], and absence is always attributed to a
//! specific cause. Agent X never has to infer intent from a list.

use crate::browser::perception::model::{AuthState, Owner, PageModel};

/// Why an observation cannot be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Incomplete {
    /// `DOM.getDocument` delivered fewer children than it declared. The single
    /// most dangerous case: it looks like a small page and silently breaks
    /// correlation.
    DomTruncated,
    /// The AX tree parsed to nothing.
    AxEmpty,
    /// Every node was dropped by the perception budget.
    BudgetTruncated,
    /// The page is served from a frame we cannot see into.
    FrameUnavailable,
    /// Perception ran before the document committed.
    NotCommitted,
}

/// The result of one observe / act / verify step.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The step completed and was verified.
    Ok,
    /// Perception ran but its input was incomplete. Nothing may be concluded
    /// about the page from this observation.
    ObservationIncomplete(Incomplete),
    /// The page is waiting on the human: credentials, CAPTCHA, or a consent
    /// decision. The browser stays exactly where it is.
    AuthRequired,
    /// The page was perceived completely and the target genuinely is not there.
    TargetNotFound,
    /// The target exists but cannot be chosen without a human decision.
    TargetAmbiguous { candidates: usize },
    /// The element is real but has no usable position right now - off screen, or
    /// no box model. Distinct from `TargetNotFound`: it exists.
    GeometryUnavailable,
    /// Navigation was requested and did not happen.
    NavigationFailed,
    /// The input command itself was refused.
    ActuationRejected { reason: String },
    /// The input was dispatched. **Not** a claim that it worked.
    ActuationCompleted,
    /// The action was dispatched and the expected state change did not happen.
    ///
    /// This is the outcome that matters most. A CDP call returning success is
    /// not evidence of effect: a `rawKeyDown` Enter is accepted, sets the input
    /// value correctly, and submits nothing.
    VerificationFailed {
        expected: &'static str,
        observed: String,
    },
    /// A human currently owns the browser.
    OwnershipHuman,
}

impl Outcome {
    /// May the agent treat this observation as a description of the page?
    pub fn is_trustworthy(&self) -> bool {
        !matches!(self, Outcome::ObservationIncomplete(_))
    }

    /// Did an intended state change actually occur?
    pub fn is_verified(&self) -> bool {
        matches!(self, Outcome::Ok)
    }

    /// Should the agent stop and wait for a human?
    pub fn needs_human(&self) -> bool {
        matches!(
            self,
            Outcome::AuthRequired | Outcome::OwnershipHuman | Outcome::TargetAmbiguous { .. }
        )
    }

    /// A short stable token, suitable for logs and for the agent's own
    /// reasoning. Never an empty string, never a bare `[]`.
    pub fn token(&self) -> &'static str {
        match self {
            Outcome::Ok => "OK",
            Outcome::ObservationIncomplete(Incomplete::DomTruncated) => "OBSERVATION_INCOMPLETE",
            Outcome::ObservationIncomplete(Incomplete::AxEmpty) => "OBSERVATION_INCOMPLETE",
            Outcome::ObservationIncomplete(Incomplete::BudgetTruncated) => "OBSERVATION_INCOMPLETE",
            Outcome::ObservationIncomplete(Incomplete::FrameUnavailable) => "OBSERVATION_INCOMPLETE",
            Outcome::ObservationIncomplete(Incomplete::NotCommitted) => "OBSERVATION_INCOMPLETE",
            Outcome::AuthRequired => "AUTH_REQUIRED",
            Outcome::TargetNotFound => "TARGET_NOT_FOUND",
            Outcome::TargetAmbiguous { .. } => "TARGET_AMBIGUOUS",
            Outcome::GeometryUnavailable => "GEOMETRY_UNAVAILABLE",
            Outcome::NavigationFailed => "NAVIGATION_FAILED",
            Outcome::ActuationRejected { .. } => "ACTUATION_REJECTED",
            Outcome::ActuationCompleted => "ACTUATION_COMPLETED",
            Outcome::VerificationFailed { .. } => "VERIFICATION_FAILED",
            Outcome::OwnershipHuman => "OWNERSHIP_HUMAN",
        }
    }

    /// The specific incompleteness, if that is the problem.
    pub fn incompleteness(&self) -> Option<Incomplete> {
        match self {
            Outcome::ObservationIncomplete(reason) => Some(*reason),
            _ => None,
        }
    }
}

/// Classify an observation before anything is concluded from it.
///
/// Order matters: incompleteness and ownership are checked before the page's
/// contents, because neither permits any conclusion about the page at all.
pub fn classify_observation(model: &PageModel, dom_truncated: bool) -> Outcome {
    if model.ownership.owner == Owner::User {
        return Outcome::OwnershipHuman;
    }
    if dom_truncated {
        return Outcome::ObservationIncomplete(Incomplete::DomTruncated);
    }
    if model.page.loading {
        return Outcome::ObservationIncomplete(Incomplete::NotCommitted);
    }
    if model.budget.ax_scanned == 0 {
        return Outcome::ObservationIncomplete(Incomplete::AxEmpty);
    }
    if model.budget.elements_emitted == 0 {
        return Outcome::ObservationIncomplete(Incomplete::BudgetTruncated);
    }
    if model.authentication.state == AuthState::Required
        || model.authentication.state == AuthState::CaptchaRequired
    {
        return Outcome::AuthRequired;
    }
    Outcome::Ok
}

/// Interpret the result of searching the model for a target.
///
/// `matches` is how many candidates the agent's own predicate accepted.
pub fn classify_target(matches: usize, actionable: usize) -> Outcome {
    match matches {
        0 => Outcome::TargetNotFound,
        1 => Outcome::Ok,
        _ if actionable == 1 => Outcome::Ok,
        _ => Outcome::TargetAmbiguous {
            candidates: matches,
        },
    }
}

/// Decide whether a dispatched action achieved its intent.
///
/// `previous` must be the observation captured **before** the action. Comparing
/// a post-action page against itself verifies nothing.
pub fn verify(
    previous: &PageModel,
    current: &PageModel,
    expected: ExpectedChange,
) -> Outcome {
    let changed = match expected {
        ExpectedChange::Navigation => previous.page.url != current.page.url,
        ExpectedChange::AnyChange => compute_diff_present(previous, current),
        ExpectedChange::NavigationOrChange => {
            previous.page.url != current.page.url || compute_diff_present(previous, current)
        }
        // Focusing a control is a real, successful action that legitimately
        // changes nothing a page model records: clicking into a search box on an
        // engine home page navigates nowhere and alters no element. Demanding a
        // navigation there turned a correct click into `VERIFY_FAILED` and made
        // the research coordinator refuse to search a page whose search box it
        // had just found. The click's evidence is the click itself, which the
        // caller already got without error.
        ExpectedChange::FocusOnly => true,
        // Nothing is claimed beyond "the key was delivered". For a dismissal —
        // Escape closing an autocomplete list — that is exactly the truth: the
        // observable page state is *supposed* to be unchanged, so demanding a
        // change would fail the one action whose correct outcome is no visible
        // difference.
        ExpectedChange::NoneExpected => true,
    };
    if changed {
        Outcome::Ok
    } else {
        Outcome::VerificationFailed {
            expected: expected.label(),
            observed: current.page.url.clone(),
        }
    }
}

/// What an action was supposed to achieve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpectedChange {
    Navigation,
    NavigationOrChange,
    AnyChange,
    /// The action is its own evidence: focus a control and expect no page
    /// change. Used by the research ghost-user's click into the search box.
    FocusOnly,
    /// The action is expected to change nothing observable, and its delivery is
    /// the only evidence available. Used to dismiss transient UI — an open
    /// suggestion list — where a page-model diff would be the *wrong* signal,
    /// since the correct outcome is precisely that the model does not change.
    NoneExpected,
}

impl ExpectedChange {
    pub fn label(&self) -> &'static str {
        match self {
            ExpectedChange::Navigation => "navigation",
            ExpectedChange::NavigationOrChange => "navigation-or-change",
            ExpectedChange::AnyChange => "change",
            ExpectedChange::FocusOnly => "focus-only",
            ExpectedChange::NoneExpected => "no-change-expected",
        }
    }
}

fn compute_diff_present(previous: &PageModel, current: &PageModel) -> bool {
    use std::collections::HashSet;
    let before: HashSet<&str> = previous.interactive.iter().map(|e| e.r#ref.as_str()).collect();
    let after: HashSet<&str> = current.interactive.iter().map(|e| e.r#ref.as_str()).collect();
    before != after
        || previous.page.url != current.page.url
        || previous.relevant_text != current.relevant_text
        || previous.page.page_type != current.page.page_type
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::cdp::observe::{observe, RawObservation};
    use crate::browser::perception::model::Owner;

    const DOM: &str = r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
        "childNodeCount":1,"children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"BODY",
        "childNodeCount":1,"children":[{"nodeId":3,"backendNodeId":3,"nodeType":1,"nodeName":"BUTTON"}]}]}}"##;

    const AX: &str = r##"{"nodes":[
        {"nodeId":"1","role":{"type":"role","value":"RootWebArea"}},
        {"nodeId":"2","role":{"type":"role","value":"button"},"name":{"value":"Download"},
         "backendDOMNodeId":3}]}"##;

    fn model(ax: &str, owner: Owner) -> crate::browser::perception::model::PageModel {
        let raw = RawObservation {
            ax_tree: ax.to_string(),
            dom_document: DOM.to_string(),
            url: "https://site.com/".to_string(),
            owner,
            ..RawObservation::minimal(ax, DOM, "https://site.com/")
        };
        observe(&raw).expect("observes").model
    }

    #[test]
    fn a_complete_observation_is_ok() {
        let m = model(AX, Owner::Agent);
        assert_eq!(classify_observation(&m, false), Outcome::Ok);
        assert!(Outcome::Ok.is_trustworthy());
        assert!(Outcome::Ok.is_verified());
    }

    /// The failure that motivates this module: a truncated DOM looks like a
    /// page with nothing on it.
    #[test]
    fn a_truncated_dom_is_never_reported_as_an_empty_page() {
        let m = model(AX, Owner::Agent);
        let outcome = classify_observation(&m, true);
        assert_eq!(
            outcome,
            Outcome::ObservationIncomplete(Incomplete::DomTruncated)
        );
        assert!(!outcome.is_trustworthy());
        assert_eq!(outcome.token(), "OBSERVATION_INCOMPLETE");
    }

    #[test]
    fn ownership_short_circuits_everything() {
        let m = model(AX, Owner::User);
        assert_eq!(classify_observation(&m, false), Outcome::OwnershipHuman);
        assert!(Outcome::OwnershipHuman.needs_human());
    }

    #[test]
    fn a_loading_page_is_not_yet_committed() {
        let mut m = model(AX, Owner::Agent);
        m.page.loading = true;
        assert_eq!(
            classify_observation(&m, false),
            Outcome::ObservationIncomplete(Incomplete::NotCommitted)
        );
    }

    #[test]
    fn an_empty_ax_tree_is_incomplete_not_an_empty_page() {
        let m = model(r#"{"nodes":[]}"#, Owner::Agent);
        assert_eq!(
            classify_observation(&m, false),
            Outcome::ObservationIncomplete(Incomplete::AxEmpty)
        );
    }

    #[test]
    fn a_page_where_nothing_is_actionable_is_incomplete() {
        // A page that parsed but exposed no affordances is far more likely to be
        // a perception failure than a genuinely control-free page.
        let m = model(
            r##"{"nodes":[{"nodeId":"1","role":{"type":"role","value":"StaticText"},"name":{"value":"hello"}}]}"##,
            Owner::Agent,
        );
        assert_eq!(
            classify_observation(&m, false),
            Outcome::ObservationIncomplete(Incomplete::BudgetTruncated)
        );
    }

    #[test]
    fn auth_is_reported_before_any_conclusion() {
        let mut m = model(AX, Owner::Agent);
        m.authentication.state = AuthState::CaptchaRequired;
        assert_eq!(classify_observation(&m, false), Outcome::AuthRequired);
        assert!(Outcome::AuthRequired.needs_human());
    }

    #[test]
    fn no_outcome_shares_a_bare_empty_token() {
        let outcomes = [
            Outcome::Ok,
            Outcome::ObservationIncomplete(Incomplete::AxEmpty),
            Outcome::AuthRequired,
            Outcome::TargetNotFound,
            Outcome::TargetAmbiguous { candidates: 3 },
            Outcome::GeometryUnavailable,
            Outcome::NavigationFailed,
            Outcome::ActuationRejected { reason: "x".into() },
            Outcome::ActuationCompleted,
            Outcome::VerificationFailed { expected: "navigation", observed: "x".into() },
            Outcome::OwnershipHuman,
        ];
        let mut tokens: Vec<&str> = outcomes.iter().map(|o| o.token()).collect();
        tokens.sort_unstable();
        let count = tokens.len();
        tokens.dedup();
        assert_eq!(count, tokens.len(), "every outcome needs its own token");
        assert!(tokens.iter().all(|t| !t.is_empty()));
    }

    /// Incompleteness variants deliberately share a token, because an agent
    /// handles them identically: re-observe. What it must still be able to do is
    /// tell the *causes* apart for logging and for deciding whether to retry.
    #[test]
    fn incompleteness_variants_share_a_token_but_not_a_cause() {
        let variants = [
            Incomplete::DomTruncated,
            Incomplete::AxEmpty,
            Incomplete::BudgetTruncated,
            Incomplete::FrameUnavailable,
            Incomplete::NotCommitted,
        ];
        let mut seen: Vec<Incomplete> = Vec::new();
        for reason in variants {
            let outcome = Outcome::ObservationIncomplete(reason);
            assert_eq!(outcome.token(), "OBSERVATION_INCOMPLETE");
            assert!(!outcome.is_trustworthy());
            assert_eq!(outcome.incompleteness(), Some(reason));
            assert!(!seen.contains(&reason));
            seen.push(reason);
        }
        assert_eq!(seen.len(), 5, "each cause must remain individually visible");
    }

    /// `ACTUATION_COMPLETED` must never read as success. The distinction between
    /// "the command was accepted" and "the page changed" is the whole point.
    #[test]
    fn a_completed_actuation_is_not_a_verified_outcome() {
        assert!(!Outcome::ActuationCompleted.is_verified());
        assert_ne!(Outcome::ActuationCompleted.token(), Outcome::Ok.token());
    }

    // ---- target selection ----------------------------------------------

    #[test]
    fn zero_candidates_is_target_not_found() {
        assert_eq!(classify_target(0, 0), Outcome::TargetNotFound);
    }

    #[test]
    fn one_candidate_is_unambiguous() {
        assert_eq!(classify_target(1, 1), Outcome::Ok);
    }

    #[test]
    fn several_candidates_with_one_actionable_is_still_usable() {
        assert_eq!(classify_target(4, 1), Outcome::Ok);
    }

    /// Ten `Download` buttons must not be silently resolved to the first.
    #[test]
    fn several_actionable_candidates_are_ambiguous() {
        let outcome = classify_target(10, 10);
        assert_eq!(outcome, Outcome::TargetAmbiguous { candidates: 10 });
        assert!(outcome.needs_human());
        assert_eq!(outcome.token(), "TARGET_AMBIGUOUS");
    }

    // ---- verification ---------------------------------------------------

    #[test]
    fn a_real_navigation_verifies() {
        let mut before = model(AX, Owner::Agent);
        before.page.url = "https://site.com/search".to_string();
        let mut after = before.clone();
        after.page.url = "https://site.com/results".to_string();
        assert_eq!(
            verify(&before, &after, ExpectedChange::Navigation),
            Outcome::Ok
        );
    }

    /// The `rawKeyDown` case: input accepted, nothing happened.
    #[test]
    fn a_dispatched_action_that_changed_nothing_fails_verification() {
        let before = model(AX, Owner::Agent);
        let after = model(AX, Owner::Agent);
        let outcome = verify(&before, &after, ExpectedChange::Navigation);
        assert!(matches!(outcome, Outcome::VerificationFailed { .. }));
        assert!(!outcome.is_verified());
        assert_eq!(outcome.token(), "VERIFICATION_FAILED");
    }

    #[test]
    fn text_change_alone_counts_as_change() {
        let before = model(AX, Owner::Agent);
        let mut after = before.clone();
        after.relevant_text = "Results".to_string();
        assert_eq!(
            verify(&before, &after, ExpectedChange::AnyChange),
            Outcome::Ok
        );
    }

    #[test]
    fn element_set_change_counts_as_change() {
        let before = model(AX, Owner::Agent);
        let mut after = before.clone();
        after.interactive.clear();
        assert_eq!(
            verify(&before, &after, ExpectedChange::AnyChange),
            Outcome::Ok
        );
    }
}