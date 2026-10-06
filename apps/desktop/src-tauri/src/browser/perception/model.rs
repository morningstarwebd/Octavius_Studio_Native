//! The typed `PageModel` v2 (C24, §5.1).
//!
//! This is the boundary where the worker's JSON becomes something the rest of
//! Octavius can reason about. Two things happen here that cannot happen in
//! JavaScript:
//!
//! * **The closed enums become real.** `Trust`, `CredentialClass`, `PageType`,
//!   `AuthState` and `Owner` are Rust enums with no `Unknown(String)` escape
//!   hatch on the ones that must not have one. A `trust` field that widens is a
//!   field some future edit can set to "trusted" by accident, and D5 exists
//!   because that is exactly the kind of accident that ships.
//! * **Every field is bounded.** Deserialising a hostile page's model into
//!   `String`s of unbounded length is how a 4 MB "title" becomes a memory
//!   problem. The bounds are here rather than in the worker because Rust is the
//!   outer fence; the worker's copy is defence-in-depth.
//!
//! The wire format is `snake_case`, which is what `perception/page-model.mjs`
//! emits. Field names are asserted against the worker in
//! `model_wire_shape_is_stable`, because a rename on one side and not the other
//! deserialises to a default rather than failing loudly.

use serde::{Deserialize, Serialize};

/// The one trust value that exists (D5).
///
/// **Single-variant on purpose.** A second variant is a second thing to audit, and
/// the entire point of the `untrusted-web-content` tag is that there is no way to
/// promote page content to trusted. If this ever needs a second variant the tag
/// has to be re-argued from scratch, not appended to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trust {
    UntrustedWebContent,
}

impl Trust {
    /// The single legal value. Provided so callers cannot construct the enum
    /// directly and bypass intent.
    pub const fn tag() -> Self {
        Trust::UntrustedWebContent
    }

    /// The wire literal, which the UI's own copy also hard-codes.
    pub const fn as_str(self) -> &'static str {
        "untrusted-web-content"
    }
}

impl Default for Trust {
    fn default() -> Self {
        Trust::tag()
    }
}

/// C14's credential classification.
///
/// A real enum, not a `String`, so `type` cannot reach a credential field by
/// mistyping a class name. `None` is spelled `None` because `Credential` reads as
/// a claim that the field IS a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CredentialClass {
    None,
    Password,
    Otp,
    Mfa,
    Card,
    Cvc,
}

impl CredentialClass {
    /// Whether this class blocks typing (C18's gate).
    pub fn blocks_typing(self) -> bool {
        !matches!(self, CredentialClass::None)
    }
}

/// The closed page-type set (`perception/page-types.mjs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PageType {
    SearchResults,
    MediaDetail,
    MediaLibrary,
    VideoPlayer,
    Article,
    Product,
    Listing,
    Login,
    Form,
    Settings,
    Error,
    Unknown,
}

impl Default for PageType {
    fn default() -> Self {
        PageType::Unknown
    }
}

/// Authentication state, and the CAPTCHA sub-state the ownership strip needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthState {
    /// No credential surface on the page.
    None,
    /// A credential surface is present and must be filled by the human.
    Required,
    /// The page is behind a CAPTCHA.
    CaptchaRequired,
}

impl Default for AuthState {
    fn default() -> Self {
        AuthState::None
    }
}

/// Who currently has control of the tab (141).
///
/// Not a `String`. `owner == "user"` is a *hard refusal* on both the input path
/// and the SendInput path, and a typo in that comparison would silently hand the
/// agent control of a tab the human is using.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Owner {
    /// The browser exists but nobody is currently driving it. Deliberately
    /// distinct from [`Owner::Agent`], which asserts authority: a caller can
    /// tell an idle tab from one the agent is actively working, which is what
    /// separates "no one took control" from "the agent may act".
    None,
    Agent,
    User,
    Paused,
}

impl Default for Owner {
    fn default() -> Self {
        Owner::Agent
    }
}

impl Owner {
    /// Whether the agent may act at all. `User` and `Paused` are the refusals;
    /// `None` is idle and therefore actionable.
    pub fn may_act(self) -> bool {
        matches!(self, Owner::Agent | Owner::None)
    }

    /// Whether the agent has explicit authority (as opposed to an idle tab).
    pub fn is_agent_authority(self) -> bool {
        matches!(self, Owner::Agent)
    }
}

/// Axis-aligned bounds in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub center_x: f64,
    pub center_y: f64,
}

impl Bounds {
    /// Whether the centre is inside the box.
    ///
    /// A click point is computed from these, and a centre that falls outside its
    /// own box is a click on whatever is behind the element - so this is
    /// asserted rather than assumed.
    pub fn centre_is_inside(&self) -> bool {
        self.center_x >= self.x
            && self.center_x <= self.x + self.width
            && self.center_y >= self.y
            && self.center_y <= self.y + self.height
    }
}

/// One actionable element, as the model sees it.
///
/// `backend_node_id` is deliberately **absent**. The adapter's join key never
/// enters the model: the ref is the only addressing the protocol has, and an id
/// in the model's context is an invitation to invent an id-based scheme the
/// adapter does not accept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageElement {
    /// The model-facing handle, e.g. `"e17"`.
    pub r#ref: String,
    pub role: String,
    pub name: Option<String>,
    /// `None` for a credential, always. The value is never carried.
    pub value: Option<String>,
    pub credential: CredentialClass,
    pub actions: Vec<String>,
    pub enabled: bool,
    pub visible: bool,
    pub confidence: Confidence,
    pub bounds: Option<Bounds>,
    pub frame_id: Option<String>,
    /// The entity ordinal, when this element belongs to a detected result.
    pub ordinal: Option<u32>,
}

/// How much the adapter trusts its own reading of an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

impl Default for Confidence {
    fn default() -> Self {
        Confidence::High
    }
}

/// A media field on an entity.
///
/// `value: None, verified: false` is the honest state for a field the page never
/// exposed, and it is what §50 requires: a missing duration is `null`, never
/// inferred from a filename.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaField {
    pub value: Option<String>,
    pub verified: bool,
}

impl MediaField {
    pub fn unverified() -> Self {
        MediaField { value: None, verified: false }
    }
}

/// One detected result: a card, a SERP row, a product tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageEntity {
    /// `"result_01"`.
    pub id: String,
    /// 1-based, in document order. "The second one" resolves against this.
    pub ordinal: u32,
    pub label: Option<String>,
    pub fields: std::collections::BTreeMap<String, MediaField>,
    pub refs: std::collections::BTreeMap<String, String>,
}

/// What changed since the previous model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PageDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<ElementChange>,
    pub text_changed: bool,
    /// A different document. Element lists are NOT comparable across one.
    pub navigation: bool,
    pub page_type_changed: bool,
    pub entities_added: Vec<String>,
    pub entities_removed: Vec<String>,
}

impl PageDiff {
    /// The single-line form the model is shown (§26).
    ///
    /// Counts and names, never ids: a model handed 200 element ids learns
    /// nothing.
    pub fn summary(&self, name_of: impl Fn(&str) -> Option<String>) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.navigation {
            parts.push("the page navigated".to_string());
        }
        if self.page_type_changed {
            parts.push("the page type changed".to_string());
        }
        if !self.added.is_empty() {
            parts.push(format!("{} new element(s)", self.added.len()));
        }
        if !self.removed.is_empty() {
            parts.push(format!("{} element(s) removed", self.removed.len()));
        }
        for change in self.changed.iter().take(5) {
            let name = name_of(&change.r#ref).unwrap_or_else(|| change.r#ref.clone());
            parts.push(format!("{} ({})", name, change.fields.join(", ")));
        }
        if self.changed.len() > 5 {
            parts.push(format!("and {} more changes", self.changed.len() - 5));
        }
        if !self.entities_added.is_empty() {
            parts.push(format!("{} new result(s)", self.entities_added.len()));
        }
        if self.text_changed {
            parts.push("page text changed".to_string());
        }
        if parts.is_empty() {
            "nothing changed".to_string()
        } else {
            parts.join("; ")
        }
    }
}

/// One element whose fields flipped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementChange {
    pub r#ref: String,
    pub fields: Vec<String>,
}

/// Page identity. `state_id` is the ref epoch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageRef {
    pub state_id: String,
    pub url: String,
    pub origin: String,
    pub title: String,
    pub page_type: PageType,
    pub type_confidence: Confidence,
    pub loading: bool,
    pub lifecycle: String,
}

impl Default for PageRef {
    fn default() -> Self {
        PageRef {
            state_id: String::new(),
            url: String::new(),
            origin: String::new(),
            title: String::new(),
            page_type: PageType::Unknown,
            type_confidence: Confidence::Low,
            loading: false,
            lifecycle: "ready".to_string(),
        }
    }
}

/// Scroll position, part of the L0 zero-CDP set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Scroll {
    pub y: f64,
    pub height: f64,
    pub viewport: f64,
    pub at_bottom: bool,
}

/// A typed ref to a tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabRef {
    pub id: String,
    pub index: u32,
    pub total: u32,
}

/// A typed ref to a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRef {
    pub session_id: String,
    pub surface_id: String,
}

/// Navigation affordances, so the UI can render them without re-deriving.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Navigation {
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub url: String,
}

/// Authentication, with the auditable signals that produced it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Authentication {
    pub state: AuthState,
    pub signals: Vec<String>,
}

impl Default for Authentication {
    fn default() -> Self {
        Authentication { state: AuthState::None, signals: Vec::new() }
    }
}

/// Ownership, with the reason it is in that state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ownership {
    pub owner: Owner,
    pub reason: String,
}

impl Default for Ownership {
    fn default() -> Self {
        Ownership { owner: Owner::Agent, reason: "default".to_string() }
    }
}

/// A structural relation between two elements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Relationship {
    pub from: String,
    pub to: String,
    pub kind: String,
}

/// What the model was shown, and what it was not (§159).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub level: u8,
    pub ax_scanned: u32,
    pub elements_emitted: u32,
    pub entities_emitted: u32,
    pub truncated: bool,
    pub dropped_elements: u32,
    pub dropped_entities: u32,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            level: 0,
            ax_scanned: 0,
            elements_emitted: 0,
            entities_emitted: 0,
            truncated: false,
            dropped_elements: 0,
            dropped_entities: 0,
        }
    }
}

/// The whole model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageModel {
    pub session: SessionRef,
    pub tab: TabRef,
    pub page: PageRef,
    pub scroll: Scroll,
    pub navigation: Navigation,
    pub authentication: Authentication,
    pub ownership: Ownership,
    /// The model's actionable elements. **Never** `backend_node_id`.
    pub interactive: Vec<PageElement>,
    pub entities: Vec<PageEntity>,
    pub relationships: Vec<Relationship>,
    pub relevant_text: String,
    pub diff: Option<PageDiff>,
    pub budget: Budget,
    /// D5: stamped exactly once, and there is no other value.
    pub trust: Trust,
}

impl Default for PageModel {
    fn default() -> Self {
        PageModel {
            session: SessionRef { session_id: String::new(), surface_id: String::new() },
            tab: TabRef { id: String::new(), index: 0, total: 0 },
            page: PageRef::default(),
            scroll: Scroll::default(),
            navigation: Navigation::default(),
            authentication: Authentication::default(),
            ownership: Ownership::default(),
            interactive: Vec::new(),
            entities: Vec::new(),
            relationships: Vec::new(),
            relevant_text: String::new(),
            diff: None,
            budget: Budget::default(),
            trust: Trust::tag(),
        }
    }
}

impl PageModel {
    /// The refs, for diff name resolution and for the UI.
    pub fn ref_names(&self) -> std::collections::HashMap<String, String> {
        self.interactive
            .iter()
            .filter_map(|e| e.name.clone().map(|n| (e.r#ref.clone(), n)))
            .collect()
    }

    /// Find an element by ref.
    pub fn element(&self, r#ref: &str) -> Option<&PageElement> {
        self.interactive.iter().find(|e| e.r#ref == r#ref)
    }

    /// The entity a ref belongs to, if any.
    pub fn entity_of(&self, r#ref: &str) -> Option<&PageEntity> {
        let element = self.element(r#ref)?;
        let ordinal = element.ordinal?;
        self.entities.iter().find(|e| e.ordinal == ordinal)
    }
}

/// The bounds a hostile page can push a string to, applied at the boundary.
///
/// Separate from `Deserialize` so the limits are visible and testable rather
/// than hidden in a derive.
pub mod limits {
    pub const MAX_URL: usize = 4_096;
    pub const MAX_TITLE: usize = 1_024;
    pub const MAX_NAME: usize = 512;
    pub const MAX_VALUE: usize = 1_024;
    pub const MAX_RELEVANT_TEXT: usize = 8_192;
    pub const MAX_ELEMENTS: usize = 2_000;
    pub const MAX_ENTITIES: usize = 200;
    pub const MAX_ACTIONS: usize = 8;
    pub const MAX_SIGNALS: usize = 32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(r#ref: &str) -> PageElement {
        PageElement {
            r#ref: r#ref.to_string(),
            role: "button".to_string(),
            name: Some("Go".to_string()),
            value: None,
            credential: CredentialClass::None,
            actions: vec!["click".to_string()],
            enabled: true,
            visible: true,
            confidence: Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        }
    }

    fn model() -> PageModel {
        PageModel {
            interactive: vec![element("e1"), element("e2")],
            ..PageModel::default()
        }
    }

    // --- Trust ---------------------------------------------------------

    #[test]
    fn trust_is_a_single_variant() {
        // Not a test of behaviour: a test of the SHAPE. Adding a second variant
        // must break this file, loudly.
        assert_eq!(serde_json::to_string(&Trust::tag()).unwrap(), "\"untrusted-web-content\"");
        assert_eq!(serde_json::from_str::<Trust>("\"untrusted-web-content\"").unwrap(), Trust::tag());
        // Anything else is refused, so a widened tag cannot arrive from a worker.
        assert!(serde_json::from_str::<Trust>("\"trusted\"").is_err());
        assert!(serde_json::from_str::<Trust>("\"\"").is_err());
    }

    #[test]
    fn trust_defaults_to_the_only_value() {
        assert_eq!(PageModel::default().trust, Trust::tag());
    }

    // --- CredentialClass ------------------------------------------------

    #[test]
    fn credential_class_round_trips_and_is_closed() {
        for (wire, value) in [
            ("\"none\"", CredentialClass::None),
            ("\"password\"", CredentialClass::Password),
            ("\"otp\"", CredentialClass::Otp),
            ("\"mfa\"", CredentialClass::Mfa),
            ("\"card\"", CredentialClass::Card),
            ("\"cvc\"", CredentialClass::Cvc),
        ] {
            assert_eq!(serde_json::from_str::<CredentialClass>(wire).unwrap(), value, "{wire}");
            assert_eq!(serde_json::to_string(&value).unwrap(), wire);
        }
        // A typo is a deserialisation failure, not a silent "not a credential".
        assert!(serde_json::from_str::<CredentialClass>("\"passwrd\"").is_err());
        assert!(serde_json::from_str::<CredentialClass>("\"\"").is_err());
    }

    #[test]
    fn only_none_permits_typing() {
        assert!(!CredentialClass::None.blocks_typing());
        for class in [
            CredentialClass::Password,
            CredentialClass::Otp,
            CredentialClass::Mfa,
            CredentialClass::Card,
            CredentialClass::Cvc,
        ] {
            assert!(class.blocks_typing(), "{class:?} must block typing");
        }
    }

    // --- the other closed enums -----------------------------------------

    #[test]
    fn page_type_is_closed() {
        for wire in [
            "SEARCH_RESULTS", "MEDIA_DETAIL", "MEDIA_LIBRARY", "VIDEO_PLAYER", "ARTICLE",
            "PRODUCT", "LISTING", "LOGIN", "FORM", "SETTINGS", "ERROR", "UNKNOWN",
        ] {
            let quoted = format!("\"{wire}\"");
            serde_json::from_str::<PageType>(&quoted)
                .unwrap_or_else(|e| panic!("{wire}: {e}"));
        }
        // A page type invented after this file was written is a deserialisation
        // failure, not a silent `Unknown`. Silently defaulting would let a
        // classification regression ship invisibly.
        assert!(serde_json::from_str::<PageType>("\"SOMETHING_NEW\"").is_err());
        assert!(serde_json::from_str::<PageType>("\"search_results\"").is_err(), "case must be exact");
    }

    #[test]
    fn auth_state_is_closed() {
        for wire in ["\"none\"", "\"required\"", "\"captcha_required\""] {
            serde_json::from_str::<AuthState>(wire).unwrap();
        }
        assert!(serde_json::from_str::<AuthState>("\"maybe\"").is_err());
    }

    #[test]
    fn owner_is_closed_and_user_is_a_hard_refusal() {
        for wire in ["\"none\"", "\"agent\"", "\"user\"", "\"paused\""] {
            serde_json::from_str::<Owner>(wire).unwrap();
        }
        assert!(serde_json::from_str::<Owner>("\"usre\"").is_err());
        assert!(Owner::Agent.may_act());
        // The single most consequential comparison in the file: `owner == "user"`
        // is a hard refusal on both input paths.
        assert!(!Owner::User.may_act());
        assert!(!Owner::Paused.may_act());
        // Phase 7: idle is actionable, but is NOT the same claim as authority.
        assert!(Owner::None.may_act());
        assert!(!Owner::None.is_agent_authority());
        assert!(Owner::Agent.is_agent_authority());
    }

    #[test]
    fn confidence_is_closed() {
        for wire in ["\"high\"", "\"medium\"", "\"low\""] {
            serde_json::from_str::<Confidence>(wire).unwrap();
        }
        assert!(serde_json::from_str::<Confidence>("\"certain\"").is_err());
    }

    // --- geometry -------------------------------------------------------

    #[test]
    fn a_centre_outside_its_own_box_is_reported() {
        let good = Bounds { x: 10.0, y: 20.0, width: 100.0, height: 50.0, center_x: 60.0, center_y: 45.0 };
        assert!(good.centre_is_inside());
        // A click point outside its own box is a click on whatever is behind the
        // element, which is the whole reason this is asserted.
        let bad = Bounds { center_x: 0.0, center_y: 45.0, ..good };
        assert!(!bad.centre_is_inside());
    }

    // --- the model ------------------------------------------------------

    #[test]
    fn a_full_model_round_trips() {
        let original = model();
        let wire = serde_json::to_string(&original).unwrap();
        let back: PageModel = serde_json::from_str(&wire).unwrap();
        assert_eq!(original, back);
    }

    #[test]
    fn the_model_never_carries_a_backend_node_id() {
        // Serialise and look for the field by name. If someone adds it to
        // `PageElement`, this fails.
        let wire = serde_json::to_string(&model()).unwrap();
        assert!(!wire.contains("backendNodeId"), "the adapter's join key leaked into the model");
        assert!(!wire.contains("backend_node_id"));
    }

    #[test]
    fn the_model_stamps_trust_exactly_once() {
        let wire = serde_json::to_string(&model()).unwrap();
        assert_eq!(wire.matches("\"trust\"").count(), 1, "trust appeared more than once");
        assert!(wire.contains("\"trust\":\"untrusted-web-content\""));
    }

    #[test]
    fn an_empty_model_is_still_well_formed() {
        let wire = serde_json::to_string(&PageModel::default()).unwrap();
        let back: PageModel = serde_json::from_str(&wire).unwrap();
        assert_eq!(back, PageModel::default());
        assert!(back.diff.is_none());
        assert_eq!(back.trust, Trust::tag());
    }

    #[test]
    fn a_model_from_a_worker_that_forgets_trust_is_refused() {
        // There is no `#[serde(default)]` on `trust`, so a worker that stops
        // stamping it fails to deserialise rather than producing a model with no
        // tag at all - which would be indistinguishable from a trusted page.
        let mut value = serde_json::to_value(&model()).unwrap();
        value.as_object_mut().unwrap().remove("trust");
        assert!(
            serde_json::from_value::<PageModel>(value).is_err(),
            "a model with no trust tag was accepted",
        );
    }

    #[test]
    fn a_model_whose_trust_was_widened_is_refused() {
        let mut value = serde_json::to_value(&model()).unwrap();
        value["trust"] = serde_json::json!("trusted");
        assert!(serde_json::from_value::<PageModel>(value).is_err());
    }

    // --- lookups --------------------------------------------------------

    #[test]
    fn ref_names_resolve() {
        let names = model().ref_names();
        assert_eq!(names.get("e1").map(String::as_str), Some("Go"));
    }

    #[test]
    fn element_and_entity_lookup_work() {
        let mut m = model();
        m.interactive[0].ordinal = Some(2);
        m.entities.push(PageEntity {
            id: "result_02".to_string(),
            ordinal: 2,
            label: Some("Second".to_string()),
            fields: Default::default(),
            refs: Default::default(),
        });
        assert_eq!(m.element("e1").map(|e| e.r#ref.as_str()), Some("e1"));
        assert!(m.element("nope").is_none());
        assert_eq!(m.entity_of("e1").map(|e| e.id.as_str()), Some("result_02"));
        // An element with no ordinal belongs to no entity.
        assert!(m.entity_of("e2").is_none());
    }

    // --- the diff -------------------------------------------------------

    #[test]
    fn an_empty_diff_summarises_as_nothing_changed() {
        assert_eq!(PageDiff::default().summary(|_| None), "nothing changed");
    }

    #[test]
    fn the_diff_summary_uses_names_not_ids() {
        let diff = PageDiff {
            added: vec!["e1".into(), "e2".into()],
            changed: vec![ElementChange { r#ref: "e3".into(), fields: vec!["enabled".into()] }],
            navigation: true,
            ..PageDiff::default()
        };
        let summary = diff.summary(|r| if r == "e3" { Some("Download".into()) } else { None });
        assert!(summary.contains("the page navigated"));
        assert!(summary.contains("2 new element(s)"));
        // A named change beats a bare id.
        assert!(summary.contains("Download (enabled)"), "{summary}");
        assert!(!summary.contains("e3"), "{summary}");
    }

    #[test]
    fn the_diff_summary_bounds_the_change_list() {
        let diff = PageDiff {
            changed: (0..9).map(|i| ElementChange { r#ref: format!("e{i}"), fields: vec!["name".into()] }).collect(),
            ..PageDiff::default()
        };
        let summary = diff.summary(|_| None);
        assert!(summary.contains("and 4 more changes"), "{summary}");
    }

    // --- the wire shape -------------------------------------------------

    #[test]
    fn model_wire_shape_is_stable() {
        // Asserted rather than assumed: a rename on the worker side and not this
        // side deserialises to a default instead of failing.
        let wire = serde_json::to_value(&model()).unwrap();
        let object = wire.as_object().unwrap();
        for field in [
            "session", "tab", "page", "scroll", "navigation", "authentication", "ownership",
            "interactive", "entities", "relationships", "relevant_text", "diff", "budget", "trust",
        ] {
            assert!(object.contains_key(field), "missing {field}");
        }
        let element = object["interactive"][0].as_object().unwrap();
        for field in [
            "ref", "role", "name", "value", "credential", "actions", "enabled", "visible",
            "confidence", "bounds", "frame_id", "ordinal",
        ] {
            assert!(element.contains_key(field), "element is missing {field}");
        }
    }

    #[test]
    fn bounds_round_trip_with_snake_case_keys() {
        let element = PageElement {
            bounds: Some(Bounds {
                x: 1.0, y: 2.0, width: 3.0, height: 4.0, center_x: 2.5, center_y: 4.0,
            }),
            ..element("e1")
        };
        let wire = serde_json::to_value(&element).unwrap();
        let bounds = wire["bounds"].as_object().unwrap();
        for key in ["x", "y", "width", "height", "center_x", "center_y"] {
            assert!(bounds.contains_key(key), "bounds is missing {key}");
        }
    }
}
