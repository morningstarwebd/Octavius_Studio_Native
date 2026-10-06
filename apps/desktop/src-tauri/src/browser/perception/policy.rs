//! The outer fence (C25, §5.2 / §5.4).
//!
//! Every rule the worker also enforces is enforced here first, and the worker's
//! copy is defence in depth. The reason is `runtime.rs:10-12`: the worker's
//! protocol is reachable by anything that can write to its stdin, so a compromised
//! caller must not be able to reach a capability the tool layer never offered.
//!
//! ## The rules, and why each exists
//!
//! | Gate | Why it is here and not only in the worker |
//! |---|---|
//! | level + intent validation | an unknown level must fail *before* any CDP work |
//! | tab existence | an action against a dead tab is a bug, not a browser error |
//! | ownership | `owner == user` is a hard refusal on both input paths (141) |
//! | credential refusal | a `type` action must never reach a credential field (102) |
//! | budget caps | the model is bounded at the boundary that reads it |
//! | keyboard fence | delegated to [`super::chord_policy`] - one implementation |
//! | upload fence | delegated to [`super::upload_policy`] - one implementation |

use super::model::{AuthState, CredentialClass, Owner, PageModel};
use super::super::chord_policy;
use super::super::upload_policy;

/// The levels `perceive` accepts.
///
/// Stops at 3. Correction 6: L4 is Agent X's *reasoning*, not a perception tier,
/// so a request for level 4 is a caller error rather than a deeper scan. The
/// identity-aware diff is free and is emitted whenever a diff base exists.
pub const MAX_PERCEPTION_LEVEL: u8 = 3;

/// The closed intent set, mirroring `perception/index.mjs`.
pub const PERCEPTION_INTENTS: &[&str] =
    &["generic", "search", "media_research", "auth", "navigation"];

/// §5.4: the caps, applied to the model as it crosses the boundary.
pub const MAX_ELEMENTS_EMITTED: usize = 200;
pub const MAX_ENTITIES_EMITTED: usize = 40;

/// Why a request was refused. Never opaque: each carries a message the model can
/// act on, per the D2 recovery convention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    InvalidLevel { got: u8 },
    UnknownIntent { got: String },
    UnknownTab { tab_id: String },
    TabCrashed { tab_id: String },
    /// The human has the tab. Not recoverable by retrying.
    OwnedByUser,
    Paused,
    AuthRequired,
    CaptchaRequired,
    /// §0.B.2: the universal stale boundary.
    StalePage { given: String, current: String },
    CredentialField { class: CredentialClass },
    ChordDenied { code: &'static str, message: String },
    UploadDenied { code: &'static str, message: String },
    NoDiffBase,
}

impl Refusal {
    /// The wire code.
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::InvalidLevel { .. } => "INVALID_REQUEST",
            Refusal::UnknownIntent { .. } => "INVALID_REQUEST",
            Refusal::UnknownTab { .. } => "TAB_NOT_FOUND",
            Refusal::TabCrashed { .. } => "TAB_CRASHED",
            Refusal::OwnedByUser => "OWNED_BY_USER",
            Refusal::Paused => "SESSION_PAUSED",
            Refusal::AuthRequired => "AUTH_REQUIRED",
            Refusal::CaptchaRequired => "CAPTCHA_REQUIRED",
            Refusal::StalePage { .. } => "STALE_PAGE",
            Refusal::CredentialField { .. } => "CREDENTIAL_FIELD_BLOCKED",
            Refusal::ChordDenied { code, .. } => code,
            Refusal::UploadDenied { code, .. } => code,
            Refusal::NoDiffBase => "NO_DIFF_BASE",
        }
    }

    /// A directive, never a diagnostic. Every one of these tells the model what to
    /// do next.
    pub fn message(&self) -> String {
        match self {
            Refusal::InvalidLevel { got } => format!(
                "level must be 0-{} (L4 is Agent X reasoning, not a perception tier), got {got}",
                MAX_PERCEPTION_LEVEL
            ),
            Refusal::UnknownIntent { got } => {
                format!("intent must be one of {}, got {got}", PERCEPTION_INTENTS.join(", "))
            }
            Refusal::UnknownTab { tab_id } => format!("there is no tab {tab_id}"),
            Refusal::TabCrashed { tab_id } => format!("tab {tab_id} has crashed"),
            Refusal::OwnedByUser => {
                "you have control of this tab. Call session_resume to take it back before acting.".to_string()
            }
            Refusal::Paused => "the session is paused. Call session_resume to continue.".to_string(),
            Refusal::AuthRequired => {
                "this page needs a sign-in. Ask the human to sign in, then perceive again.".to_string()
            }
            Refusal::CaptchaRequired => {
                "this page is behind a CAPTCHA. The human has to clear it, then perceive again.".to_string()
            }
            Refusal::StalePage { given, current } => format!(
                "the page changed since this ref was issued ({given} -> {current}). Perceive again and use a fresh ref."
            ),
            Refusal::CredentialField { class } => format!(
                "that field is a {class:?} field. The agent will not type into credential fields; ask the human to fill it in."
            ),
            Refusal::ChordDenied { message, .. } => message.clone(),
            Refusal::UploadDenied { message, .. } => message.clone(),
            Refusal::NoDiffBase => {
                "there is no previous model to compare against, so nothing can be reported as changed.".to_string()
            }
        }
    }
}

/// Validate a `perceive` request, before any browser work happens.
pub fn validate_perception(level: u8, intent: Option<&str>) -> Result<(), Refusal> {
    if level > MAX_PERCEPTION_LEVEL {
        return Err(Refusal::InvalidLevel { got: level });
    }
    if let Some(intent) = intent {
        if !PERCEPTION_INTENTS.contains(&intent) {
            return Err(Refusal::UnknownIntent { got: intent.to_string() });
        }
    }
    Ok(())
}

/// Whether the agent may act on this tab at all.
///
/// `owner == user` is a **hard refusal**, not a retryable condition: the human is
/// mid-gesture and a synthetic click landing now would corrupt whatever they were
/// doing. §5.7 makes the cursor fallback automatic; it is not automatic here.
pub fn check_ownership(model: &PageModel) -> Result<(), Refusal> {
    match model.ownership.owner {
        // Idle is actionable: nobody is driving, so the agent may.
        Owner::None | Owner::Agent => Ok(()),
        Owner::User => Err(Refusal::OwnedByUser),
        Owner::Paused => Err(Refusal::Paused),
    }
}

/// Whether a blocking authentication wall stands between the agent and the page.
pub fn check_authentication(model: &PageModel) -> Result<(), Refusal> {
    match model.authentication.state {
        AuthState::None => Ok(()),
        AuthState::Required => Err(Refusal::AuthRequired),
        AuthState::CaptchaRequired => Err(Refusal::CaptchaRequired),
    }
}

/// §0.B.2: the universal stale boundary.
pub fn check_page_state(model: &PageModel, given: &str) -> Result<(), Refusal> {
    if given == model.page.state_id {
        Ok(())
    } else {
        Err(Refusal::StalePage { given: given.to_string(), current: model.page.state_id.clone() })
    }
}

/// Whether a `type` action may proceed against this element (102).
pub fn check_credential(element_credential: CredentialClass) -> Result<(), Refusal> {
    if element_credential.blocks_typing() {
        Err(Refusal::CredentialField { class: element_credential })
    } else {
        Ok(())
    }
}

/// The keyboard fence, delegated so there is exactly one implementation.
///
/// `chord_policy::denial_reason` returns a coded string, so the code is split off
/// here. Delegating rather than re-checking the lists is the point: two
/// hand-maintained allowlists drift, and the worker-side mirror test only catches
/// drift in one direction.
pub fn check_key_spec(spec: &str) -> Result<(), Refusal> {
    chord_policy::denial_reason(spec).map_or(Ok(()), |reason| {
        // `"CHORD_DENIED_BROWSER_CHROME: Ctrl+T is ..."` -> (code, message).
        let (code, detail) = reason
            .split_once(':')
            .map(|(code, detail)| (code.trim(), detail.trim()))
            .unwrap_or(("KEY_NOT_ALLOWLISTED", reason.as_str()));
        Err(Refusal::ChordDenied { code: leak_chord_code(code), message: detail.to_string() })
    })
}

/// `chord_policy.rs` owns the code strings; this only keeps the lifetime honest.
fn leak_chord_code(code: &str) -> &'static str {
    match code {
        "CHORD_DENIED_BROWSER_CHROME" => "CHORD_DENIED_BROWSER_CHROME",
        // Anything unrecognised is reported as "not allowlisted", which is the
        // conservative direction: it does not claim a browser-chrome exemption it
        // cannot justify.
        _ => "KEY_NOT_ALLOWLISTED",
    }
}

/// The outbound upload fence, delegated for the same reason.
///
/// `upload_policy::validate_upload` needs a containment **root** as well as the
/// path, because containment is what it actually checks - an extension allowlist
/// alone would accept `C:/Users/x/.ssh/id_rsa` if the user happened to name it
/// `photo.png`.
///
/// It returns a coded string rather than a typed error, so the code is split off
/// here. That keeps ONE implementation of the policy: a second copy in this
/// module would be a second thing to get wrong, which is the whole reason for
/// delegation.
pub fn check_upload(root: &std::path::Path, path: &std::path::Path) -> Result<(), Refusal> {
    upload_policy::validate_upload(root, path).map(|_| ()).map_err(|reason| {
        // `"UPLOAD_PATH_REJECTED: <detail>"` -> (code, detail).
        let (code, detail) = reason
            .split_once(':')
            .map(|(code, detail)| (code.trim(), detail.trim()))
            .unwrap_or(("UPLOAD_PATH_REJECTED", reason.as_str()));
        Refusal::UploadDenied {
            code: leak_code(code),
            message: format!("{code}: {detail}"),
        }
    })
}

/// The upload policy returns a `&'static str` code; this keeps the lifetime
/// honest without inventing a second code table.
fn leak_code(code: &str) -> &'static str {
    // The set is closed by `upload_policy.rs`; anything unexpected is reported
    // under the generic upload code rather than passed through unvalidated.
    const KNOWN: &[&str] = &[
        "UPLOAD_PATH_REJECTED",
        "UPLOAD_EXTENSION_DENIED",
        "UPLOAD_TOO_LARGE",
        "UPLOAD_EMPTY",
        "UPLOAD_CONTENT_MISMATCH",
        "UPLOAD_OUTSIDE_ROOT",
    ];
    for candidate in KNOWN {
        if *candidate == code {
            return candidate;
        }
    }
    "UPLOAD_PATH_REJECTED"
}

/// Clamp a model to the §5.4 caps, reporting what was dropped.
///
/// Truncation is returned, not just performed: §159 requires the model to know
/// what it did not see.
pub fn apply_budget(model: &mut PageModel) -> (usize, usize) {
    let mut dropped_elements = 0;
    let mut dropped_entities = 0;
    if model.interactive.len() > MAX_ELEMENTS_EMITTED {
        dropped_elements = model.interactive.len() - MAX_ELEMENTS_EMITTED;
        model.interactive.truncate(MAX_ELEMENTS_EMITTED);
        model.budget.truncated = true;
    }
    if model.entities.len() > MAX_ENTITIES_EMITTED {
        dropped_entities = model.entities.len() - MAX_ENTITIES_EMITTED;
        model.entities.truncate(MAX_ENTITIES_EMITTED);
        model.budget.truncated = true;
    }
    // Reported separately: the D3 fix in `page-model.mjs` was these two counters
    // reading the same number, so the model was told it had dropped N entities
    // when it had dropped N elements.
    model.budget.dropped_elements += dropped_elements as u32;
    model.budget.dropped_entities += dropped_entities as u32;
    (dropped_elements, dropped_entities)
}

/// The full gate for one mutating action, in the order the checks are cheapest.
pub fn check_action(
    model: &PageModel,
    page_state_id: &str,
) -> Result<(), Refusal> {
    check_ownership(model)?;
    check_authentication(model)?;
    check_page_state(model, page_state_id)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::model::{
        Authentication, Budget, Ownership, PageRef, TabRef,
    };

    fn model() -> PageModel {
        PageModel {
            tab: TabRef { id: "t1".into(), index: 0, total: 1 },
            page: PageRef { state_id: "page-0".into(), ..PageRef::default() },
            ownership: Ownership { owner: Owner::Agent, reason: "test".into() },
            authentication: Authentication::default(),
            ..PageModel::default()
        }
    }

    // --- level and intent -----------------------------------------------

    #[test]
    fn levels_0_to_3_are_accepted_and_4_is_not() {
        for level in 0..=MAX_PERCEPTION_LEVEL {
            assert!(validate_perception(level, None).is_ok(), "level {level}");
        }
        // Correction 6: level 4 is Agent X reasoning, so it is a caller error.
        assert_eq!(validate_perception(4, None), Err(Refusal::InvalidLevel { got: 4 }));
        assert_eq!(validate_perception(255, None), Err(Refusal::InvalidLevel { got: 255 }));
    }

    #[test]
    fn the_level_refusal_explains_why_four_is_not_a_level() {
        let message = Refusal::InvalidLevel { got: 4 }.message();
        assert!(message.contains("Agent X reasoning"), "{message}");
        assert!(message.contains("0-3"), "{message}");
    }

    #[test]
    fn the_intent_set_is_closed() {
        for intent in PERCEPTION_INTENTS {
            assert!(validate_perception(2, Some(intent)).is_ok(), "{intent}");
        }
        assert!(matches!(
            validate_perception(2, Some("vibes")),
            Err(Refusal::UnknownIntent { .. })
        ));
        // An empty intent is not a valid intent; it must be `None` instead.
        assert!(validate_perception(2, Some("")).is_err());
    }

    #[test]
    fn the_intent_refusal_lists_the_legal_values() {
        let message = Refusal::UnknownIntent { got: "vibes".into() }.message();
        for intent in PERCEPTION_INTENTS {
            assert!(message.contains(intent), "{message} is missing {intent}");
        }
    }

    // --- ownership ------------------------------------------------------

    #[test]
    fn user_ownership_is_a_hard_refusal() {
        let mut m = model();
        m.ownership.owner = Owner::User;
        assert_eq!(check_ownership(&m), Err(Refusal::OwnedByUser));
        // ...and it is NOT cleared by retrying, which is the point.
        assert_eq!(check_ownership(&m), Err(Refusal::OwnedByUser));
    }

    #[test]
    fn the_ownership_refusal_tells_the_model_how_to_proceed() {
        assert!(Refusal::OwnedByUser.message().contains("session_resume"));
        assert!(Refusal::Paused.message().contains("session_resume"));
    }

    #[test]
    fn a_paused_session_is_refused() {
        let mut m = model();
        m.ownership.owner = Owner::Paused;
        assert_eq!(check_ownership(&m), Err(Refusal::Paused));
    }

    #[test]
    fn agent_ownership_passes() {
        assert!(check_ownership(&model()).is_ok());
    }

    // --- authentication -------------------------------------------------

    #[test]
    fn a_sign_in_wall_blocks_action_and_names_the_human() {
        let mut m = model();
        m.authentication.state = AuthState::Required;
        assert_eq!(check_authentication(&m), Err(Refusal::AuthRequired));
        assert!(Refusal::AuthRequired.message().contains("human"));
    }

    #[test]
    fn a_captcha_blocks_action_with_its_own_code() {
        let mut m = model();
        m.authentication.state = AuthState::CaptchaRequired;
        let refusal = check_authentication(&m).unwrap_err();
        assert_eq!(refusal.code(), "CAPTCHA_REQUIRED");
        assert!(refusal.message().contains("CAPTCHA"));
    }

    // --- the universal stale boundary -----------------------------------

    #[test]
    fn the_matching_page_state_passes_and_a_mismatch_does_not() {
        let m = model();
        assert!(check_page_state(&m, "page-0").is_ok());
        let refusal = check_page_state(&m, "page-7").unwrap_err();
        assert_eq!(refusal.code(), "STALE_PAGE");
        assert!(refusal.message().contains("page-7") && refusal.message().contains("page-0"));
    }

    #[test]
    fn an_empty_page_state_is_refused_not_assumed_current() {
        // Defaulting an absent page_state_id to "the current one" would silently
        // defeat §0.B.2 for every caller that forgot it.
        assert!(check_page_state(&model(), "").is_err());
    }

    // --- credentials ----------------------------------------------------

    #[test]
    fn every_credential_class_blocks_typing_and_none_does_not() {
        assert!(check_credential(CredentialClass::None).is_ok());
        for class in [
            CredentialClass::Password,
            CredentialClass::Otp,
            CredentialClass::Mfa,
            CredentialClass::Card,
            CredentialClass::Cvc,
        ] {
            let refusal = check_credential(class).unwrap_err();
            assert_eq!(refusal.code(), "CREDENTIAL_FIELD_BLOCKED");
            assert!(refusal.message().contains("human"), "{}", refusal.message());
        }
    }

    // --- delegated fences -----------------------------------------------

    #[test]
    fn the_keyboard_fence_is_delegated_not_reimplemented() {
        assert!(check_key_spec("Enter").is_ok());
        assert!(check_key_spec("Ctrl+V").is_ok());
        assert!(check_key_spec("F4").is_ok());
        // Denied by name, with the browser-chrome code.
        let refusal = check_key_spec("Ctrl+T").unwrap_err();
        assert_eq!(refusal.code(), chord_policy::Denial::BrowserChrome.code());
        // F5 is both a function key and a reload shortcut; the deny-list wins.
        assert!(check_key_spec("F5").is_err());
        // Not allowlisted at all.
        assert_eq!(check_key_spec("Meta+Q").unwrap_err().code(), "KEY_NOT_ALLOWLISTED");
    }

    #[test]
    fn the_upload_fence_is_delegated_not_reimplemented() {
        // A file outside the containment root must be refused here, using the
        // upload policy's own verdict. If the worker's copy of the policy were
        // more permissive, this would be the place that stops it.
        let root = std::env::temp_dir().join("octavius-upload-fence-test");
        let outside = std::env::temp_dir().join("definitely-outside-the-root.png");
        std::fs::create_dir_all(&root).expect("temp root");
        let refusal = check_upload(&root, &outside).unwrap_err();
        assert_eq!(refusal.code(), "UPLOAD_PATH_REJECTED");
        assert!(refusal.message().contains("UPLOAD_PATH_REJECTED"), "{}", refusal.message());
    }

    #[test]
    fn an_unknown_upload_code_falls_back_rather_than_passing_through() {
        // The code is parsed out of a string, so an unrecognised one must not be
        // forwarded verbatim to the model.
        assert_eq!(leak_code("SOMETHING_ELSE"), "UPLOAD_PATH_REJECTED");
        assert_eq!(leak_code("UPLOAD_TOO_LARGE"), "UPLOAD_TOO_LARGE");
    }

    // --- budget ---------------------------------------------------------

    #[test]
    fn the_budget_caps_elements_and_reports_the_drop() {
        let mut m = model();
        m.interactive = (0..500)
            .map(|i| crate::browser::perception::model::PageElement {
                r#ref: format!("e{i}"),
                role: "link".into(),
                name: None,
                value: None,
                credential: CredentialClass::None,
                actions: vec![],
                enabled: true,
                visible: true,
                confidence: crate::browser::perception::model::Confidence::High,
                bounds: None,
                frame_id: None,
                ordinal: None,
            })
            .collect();
        let (dropped_elements, dropped_entities) = apply_budget(&mut m);
        assert_eq!(dropped_elements, 300);
        assert_eq!(m.interactive.len(), MAX_ELEMENTS_EMITTED);
        assert!(m.budget.truncated);
        assert_eq!(m.budget.dropped_elements, 300);
        // The bug this counters: the two counters reading the same number.
        assert_eq!(m.budget.dropped_entities, 0);
        assert_eq!(dropped_entities, 0);
    }

    #[test]
    fn the_element_and_entity_counters_are_independent() {
        let mut m = model();
        m.interactive = (0..300).map(|i| element(&format!("e{i}"))).collect();
        m.entities = (0..60).map(|i| entity(i)).collect();
        let (dropped_elements, dropped_entities) = apply_budget(&mut m);
        assert_eq!(dropped_elements, 100);
        assert_eq!(dropped_entities, 20);
        assert_eq!(m.budget.dropped_elements, 100);
        assert_eq!(m.budget.dropped_entities, 20);
    }

    #[test]
    fn a_model_inside_the_budget_is_untouched() {
        let mut m = model();
        m.interactive = (0..10).map(|i| element(&format!("e{i}"))).collect();
        let (d, e) = apply_budget(&mut m);
        assert_eq!((d, e), (0, 0));
        assert!(!m.budget.truncated);
        assert_eq!(m.interactive.len(), 10);
    }

    // --- the combined gate ----------------------------------------------

    #[test]
    fn the_combined_gate_checks_ownership_before_auth_before_page_state() {
        // The order is the cheapest-first order, and it matters for the message:
        // telling a model "the page changed" when the human actually has the tab
        // sends it off to re-perceive a tab it is not allowed to touch.
        let mut m = model();
        m.ownership.owner = Owner::User;
        m.authentication.state = AuthState::Required;
        assert_eq!(check_action(&m, "page-9"), Err(Refusal::OwnedByUser));
    }

    #[test]
    fn the_combined_gate_passes_a_clean_model() {
        assert!(check_action(&model(), "page-0").is_ok());
    }

    #[test]
    fn refusal_codes_are_distinct_except_the_two_invalid_request_cases() {
        // `InvalidLevel` and `UnknownIntent` deliberately share
        // `INVALID_REQUEST`, because the worker reports both that way and a
        // disagreement between the two fences about a code is worse than one
        // coarse code. They are distinguished by MESSAGE, which is asserted
        // below - and the model reads the message.
        let refusals = [
            Refusal::InvalidLevel { got: 9 },
            Refusal::UnknownIntent { got: "x".into() },
            Refusal::UnknownTab { tab_id: "t9".into() },
            Refusal::TabCrashed { tab_id: "t9".into() },
            Refusal::OwnedByUser,
            Refusal::Paused,
            Refusal::AuthRequired,
            Refusal::CaptchaRequired,
            Refusal::StalePage { given: "a".into(), current: "b".into() },
            Refusal::CredentialField { class: CredentialClass::Password },
            Refusal::ChordDenied { code: "X", message: "m".into() },
            Refusal::UploadDenied { code: "Y", message: "m".into() },
            Refusal::NoDiffBase,
        ];
        let mut codes: Vec<&str> = refusals.iter().map(|r| r.code()).collect();
        let count = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(
            codes.len(),
            count - 1,
            "expected exactly one shared code (INVALID_REQUEST), got {codes:?}"
        );
        for refusal in &refusals {
            assert!(!refusal.message().is_empty(), "{refusal:?} has an empty message");
            assert!(!refusal.code().is_empty());
        }
        // The two that share a code must NOT share a message, or the sharing is
        // pointless.
        assert_ne!(
            Refusal::InvalidLevel { got: 9 }.message(),
            Refusal::UnknownIntent { got: "x".into() }.message(),
        );
    }

    fn element(r#ref: &str) -> crate::browser::perception::model::PageElement {
        crate::browser::perception::model::PageElement {
            r#ref: r#ref.to_string(),
            role: "link".into(),
            name: None,
            value: None,
            credential: CredentialClass::None,
            actions: vec![],
            enabled: true,
            visible: true,
            confidence: crate::browser::perception::model::Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        }
    }

    fn entity(ordinal: u32) -> crate::browser::perception::model::PageEntity {
        crate::browser::perception::model::PageEntity {
            id: format!("result_{ordinal:02}"),
            ordinal,
            label: None,
            fields: Default::default(),
            refs: Default::default(),
        }
    }

    #[test]
    fn a_default_model_needs_a_perceive() {
        let cache = super::super::cache::ModelCache::new();
        assert!(cache.requires_fresh_observation("t1", "page-0"));
        let _ = Budget::default();
    }
}
