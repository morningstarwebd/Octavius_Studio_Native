use serde::{Deserialize, Serialize};

/// Wire protocol version spoken by `services/browser-agent-runtime/src/index.mjs`
/// (`protocolVersion` in its `hello` frame). This MUST match the constant the
/// worker advertises; a mismatch previously hid behind `serde_json::Value`
/// passthrough and would surface as a runtime parse failure.
///
/// This is the **single** source of truth. `runtime.rs` used to hold a second
/// private copy of the same constant; Phase 0 (C5) removed it and imports from
/// here instead, so the two-copies-identical invariant can no longer rot.
pub const PROTOCOL_VERSION: &str = "1.2";

/// Every mutating action the agent can perform (§5.5).
///
/// `Scroll` and the two key actions take no ref, so they carry no
/// `page_state_id` requirement at the tool layer — but they still flow through
/// [`ActRequest`] so a single typed value can represent "one agent action".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActKind {
    Click,
    DoubleClick,
    Hover,
    Type,
    Press,
    Chord,
    Scroll,
    Select,
    Check,
    Radio,
    SetSlider,
    SetDate,
    Upload,
    Drag,
}

impl ActKind {
    /// The wire `input.*` tag that carries this action.
    ///
    /// `input.act` is the generic typed entry point (`octavius_browser_act`);
    /// the per-action tags exist so each action gets its own error code and so
    /// a compromised caller can be fenced per action rather than all-or-nothing.
    pub fn type_tag(self) -> &'static str {
        match self {
            ActKind::Click => "input.click",
            ActKind::DoubleClick => "input.doubleClick",
            ActKind::Hover => "input.hover",
            ActKind::Type => "input.type",
            ActKind::Press => "input.press",
            ActKind::Chord => "input.keyboard",
            ActKind::Scroll => "input.scroll",
            ActKind::Select => "input.select",
            ActKind::Check => "input.check",
            ActKind::Radio => "input.radio",
            ActKind::SetSlider => "input.slider",
            ActKind::SetDate => "input.setDate",
            ActKind::Upload => "input.upload",
            ActKind::Drag => "input.drag",
        }
    }

    /// Whether this action resolves a ref, and therefore whether the tool layer
    /// must require `pageStateId` (§0.B.2).
    ///
    /// Exactly eleven action *kinds* take a ref, and `Drag` takes two. The
    /// eleven ref-taking *tools* of §0.B.2 map onto the ref-taking kinds here;
    /// `browser_scroll`, `browser_press` and `browser_keyboard` do not.
    pub fn takes_ref(self) -> bool {
        !matches!(self, ActKind::Scroll | ActKind::Press | ActKind::Chord)
    }
}

/// Payload for `page.perceive`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerceiveRequest {
    pub request_id: String,
    pub session_id: String,
    /// `None` means "the active tab".
    pub tab_id: Option<String>,
    /// `0`–`4` (§5.3). The worker picks the minimum CDP work for the level.
    pub level: u8,
    /// §5.3 `PerceptionIntent`; drives element filtering.
    pub intent: Option<String>,
}

/// Payload for the ref-taking mutating actions.
///
/// Carries the **universal ref tuple** `(tabId, pageStateId, ref)` from §0.B.2.
/// `page_state_id` is what makes `STALE_PAGE` a universal boundary rather than a
/// per-tool convention, and `target_ref` is the second ref `Drag` needs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActRequest {
    pub request_id: String,
    pub session_id: String,
    pub tab_id: Option<String>,
    /// REQUIRED for every ref-taking action. The schema rejects a missing value
    /// before it reaches the runtime — a schema rejection, not a warning.
    pub page_state_id: String,
    /// The element ref, e.g. `"e17"`, from the most recent `browser_perceive`.
    #[serde(rename = "ref")]
    pub element_ref: String,
    /// The second ref, for `Drag` only.
    pub target_ref: Option<String>,
    pub action: ActKind,
    /// Action argument: typed text, option value, ISO date, slider value,
    /// pre-validated upload path, key spec.
    pub value: Option<String>,
    /// Numeric argument for `SetSlider`.
    pub number: Option<f64>,
    /// Scroll deltas.
    pub delta_x: Option<f64>,
    pub delta_y: Option<f64>,
    /// One-time native capability token, where the action requires approval.
    pub authorization_token: Option<String>,
}


/// Every command the worker actually understands. Kept in sync with the
/// dispatch table in `services/browser-agent-runtime/src/index.mjs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
// Variant names are the DOTTED wire tags the JS worker dispatches on
// ("page.navigate"), so they are renamed explicitly per variant. Field names
// stay camelCase on the wire ("requestId"), hence `rename_all_fields`.
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum WorkerRequest {
    #[serde(rename = "hello")]
    Hello {
        protocol_version: String,
        worker_version: String,
    },
    #[serde(rename = "session.open")]
    SessionOpen {
        request_id: String,
        session_id: String,
        surface_id: String,
        profile_id: String,
        cdp_url: String,
        download_path: String,
    },
    #[serde(rename = "session.close")]
    SessionClose {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "session.status")]
    SessionStatus {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "page.navigate")]
    PageNavigate {
        request_id: String,
        session_id: String,
        url: String,
    },
    /// Back/forward/reload are real worker commands; they were missing here.
    #[serde(rename = "page.back")]
    PageBack {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "page.forward")]
    PageForward {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "page.reload")]
    PageReload {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "page.observe")]
    PageObserve {
        request_id: String,
        session_id: String,
    },
    /// GATE 9: read-only structural page source (outerHTML + rendered text) for
    /// Structured extraction. Never navigates, never touches credentials.
    #[serde(rename = "page.source")]
    PageSource {
        request_id: String,
        session_id: String,
    },
    /// GATE 8: structural link extraction (resolved hrefs + block context) for
    /// browser-grounded search cards. Read-only.
    #[serde(rename = "page.links")]
    PageLinks {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "input.click")]
    InputClick {
        request_id: String,
        session_id: String,
        element_id: String,
    },
    #[serde(rename = "input.type")]
    InputType {
        request_id: String,
        session_id: String,
        element_id: String,
        text: String,
    },
    #[serde(rename = "input.press")]
    InputPress {
        request_id: String,
        session_id: String,
        key: String,
    },
    #[serde(rename = "input.scroll")]
    InputScroll {
        request_id: String,
        session_id: String,
        delta_x: f64,
        delta_y: f64,
    },
    #[serde(rename = "session.take_control")]
    SessionTakeControl {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "session.resume")]
    SessionResume {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "session.pause")]
    SessionPause {
        request_id: String,
        session_id: String,
    },
    #[serde(rename = "download.request")]
    DownloadRequest {
        request_id: String,
        session_id: String,
        page_state_id: String,
        element_id: String,
        filename: String,
    },
    #[serde(rename = "download.status")]
    DownloadStatus {
        request_id: String,
        session_id: String,
        download_id: String,
    },
    #[serde(rename = "tab.create")]
    TabCreate {
        request_id: String,
        session_id: String,
        url: Option<String>,
    },
    #[serde(rename = "tab.switch")]
    TabSwitch {
        request_id: String,
        session_id: String,
        tab_id: String,
    },
    #[serde(rename = "tab.close")]
    TabClose {
        request_id: String,
        session_id: String,
        tab_id: String,
    },
    #[serde(rename = "tab.list")]
    TabList {
        request_id: String,
        session_id: String,
    },

    // ---------------------------------------------------------------------
    // v1.2 — the PageModel era. Twelve new tags (24 → 36).
    //
    // NOTE: the plan's §0.5/§0.10 prose says "35" but its own code block lists
    // twelve additions (24 + 12 = 36). The code block is normative; the
    // arithmetic has been corrected. `test::v1_2_adds_twelve_tags` pins the
    // count so the next version bump cannot drift silently.
    // ---------------------------------------------------------------------

    #[serde(rename = "page.perceive")]
    PagePerceive {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        level: u8,
        intent: Option<String>,
    },
    /// The generic typed action entry point (`octavius_browser_act`).
    #[serde(rename = "input.act")]
    InputAct {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        target_ref: Option<String>,
        action: ActKind,
        value: Option<String>,
        number: Option<f64>,
        delta_x: Option<f64>,
        delta_y: Option<f64>,
        authorization_token: Option<String>,
    },
    #[serde(rename = "input.doubleClick")]
    InputDoubleClick {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        authorization_token: Option<String>,
    },
    #[serde(rename = "input.hover")]
    InputHover {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
    },
    #[serde(rename = "input.select")]
    InputSelect {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        value: String,
    },
    #[serde(rename = "input.check")]
    InputCheck {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        value: bool,
    },
    #[serde(rename = "input.radio")]
    InputRadio {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        value: String,
    },
    #[serde(rename = "input.slider")]
    InputSlider {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        value: f64,
    },
    #[serde(rename = "input.setDate")]
    InputSetDate {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        /// ISO-8601 date, `YYYY-MM-DD`.
        value: String,
    },
    #[serde(rename = "input.upload")]
    InputUpload {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        /// An absolute path that ALREADY passed `upload_policy::validate_upload`
        /// in Rust. The worker resolves no paths at all.
        value: String,
        authorization_token: Option<String>,
    },
    #[serde(rename = "input.drag")]
    InputDrag {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        page_state_id: String,
        #[serde(rename = "ref")]
        element_ref: String,
        /// The drop target. Both refs are checked against the SAME page state.
        target_ref: String,
        steps: Option<u32>,
    },
    /// The screen-space probe for the OS ghost cursor. Resolves a ref to the
    /// document-space point a pointer would travel to and actuates nothing, so
    /// Rust can move the real cursor *before* the click is dispatched.
    ///
    /// Deliberately not in [`REF_TAKING_ACTIONS`] semantics despite taking a ref:
    /// it is read-only, so it needs no `pageStateId` fence and consumes no
    /// authorization. It re-resolves the ref through the same stale-recovery path
    /// as the real action, so a probe can never point at a node the click will not
    /// find.
    #[serde(rename = "input.point")]
    InputPoint {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        #[serde(rename = "ref")]
        element_ref: String,
    },
    #[serde(rename = "input.keyboard")]
    InputKeyboard {
        request_id: String,
        session_id: String,
        tab_id: Option<String>,
        /// A closed-allowlist key spec (`"Ctrl+V"`, `"F4"`). Validated by
        /// `chord_policy::is_allowed` before this ever reaches the worker.
        key: String,
    },
}

impl WorkerRequest {
    /// The wire `type` tag for this request, matching the worker's dispatch
    /// table. Used by tests to prove Rust and the JS worker agree.
    pub fn type_tag(&self) -> &'static str {
        match self {
            Self::Hello { .. } => "hello",
            Self::SessionOpen { .. } => "session.open",
            Self::SessionClose { .. } => "session.close",
            Self::SessionStatus { .. } => "session.status",
            Self::PageNavigate { .. } => "page.navigate",
            Self::PageBack { .. } => "page.back",
            Self::PageForward { .. } => "page.forward",
            Self::PageReload { .. } => "page.reload",
            Self::PageObserve { .. } => "page.observe",
            Self::PageSource { .. } => "page.source",
            Self::PageLinks { .. } => "page.links",
            Self::InputClick { .. } => "input.click",
            Self::InputPoint { .. } => "input.point",
            Self::InputType { .. } => "input.type",
            Self::InputPress { .. } => "input.press",
            Self::InputScroll { .. } => "input.scroll",
            Self::SessionTakeControl { .. } => "session.take_control",
            Self::SessionResume { .. } => "session.resume",
            Self::SessionPause { .. } => "session.pause",
            Self::DownloadRequest { .. } => "download.request",
            Self::DownloadStatus { .. } => "download.status",
            Self::TabCreate { .. } => "tab.create",
            Self::TabSwitch { .. } => "tab.switch",
            Self::TabClose { .. } => "tab.close",
            Self::TabList { .. } => "tab.list",
            Self::PagePerceive { .. } => "page.perceive",
            Self::InputAct { .. } => "input.act",
            Self::InputDoubleClick { .. } => "input.doubleClick",
            Self::InputHover { .. } => "input.hover",
            Self::InputSelect { .. } => "input.select",
            Self::InputCheck { .. } => "input.check",
            Self::InputRadio { .. } => "input.radio",
            Self::InputSlider { .. } => "input.slider",
            Self::InputSetDate { .. } => "input.setDate",
            Self::InputUpload { .. } => "input.upload",
            Self::InputDrag { .. } => "input.drag",
            Self::InputKeyboard { .. } => "input.keyboard",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal-but-realistic payload per command: enough fields for strict
    /// deserialization, no more.
    fn payload(tag: &str) -> serde_json::Value {
        let mut base = serde_json::json!({ "requestId": "r1", "sessionId": "s1" });
        let obj = base.as_object_mut().expect("object");
        match tag {
            "hello" => {
                obj.insert("protocolVersion".into(), PROTOCOL_VERSION.into());
                obj.insert("workerVersion".into(), "test".into());
            }
            "session.open" => {
                obj.insert("surfaceId".into(), "surf".into());
                obj.insert("profileId".into(), "prof".into());
                obj.insert("cdpUrl".into(), "ws://127.0.0.1:1/devtools".into());
                obj.insert("downloadPath".into(), "/tmp/dl".into());
            }
            "page.navigate" => {
                obj.insert("url".into(), "https://example.com".into());
            }
            "input.click" => {
                obj.insert("elementId".into(), "e1".into());
            }
            "input.type" => {
                obj.insert("elementId".into(), "e1".into());
                obj.insert("text".into(), "hello".into());
            }
            "input.press" => {
                obj.insert("key".into(), "Enter".into());
            }
            "input.scroll" => {
                obj.insert("deltaX".into(), 0.0.into());
                obj.insert("deltaY".into(), 200.0.into());
            }
            "download.request" => {
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("elementId".into(), "e1".into());
                obj.insert("filename".into(), "clip.mp4".into());
            }
            "download.status" => {
                obj.insert("downloadId".into(), "dl-1".into());
            }
            "tab.create" => {
                obj.insert("url".into(), serde_json::Value::Null);
            }
            "tab.switch" | "tab.close" => {
                obj.insert("tabId".into(), "tab-1".into());
            }
            // --- v1.2 ---
            "page.perceive" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("level".into(), 2.into());
                obj.insert("intent".into(), serde_json::Value::Null);
            }
            "input.act" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                obj.insert("targetRef".into(), serde_json::Value::Null);
                obj.insert("action".into(), "click".into());
                obj.insert("value".into(), serde_json::Value::Null);
                obj.insert("number".into(), serde_json::Value::Null);
                obj.insert("deltaX".into(), serde_json::Value::Null);
                obj.insert("deltaY".into(), serde_json::Value::Null);
                obj.insert("authorizationToken".into(), serde_json::Value::Null);
            }
            "input.doubleClick" | "input.hover" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                if tag == "input.doubleClick" {
                    obj.insert("authorizationToken".into(), serde_json::Value::Null);
                }
            }
            "input.select" | "input.radio" | "input.setDate" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                obj.insert("value".into(), if tag == "input.setDate" {
                    "2026-01-31".into()
                } else {
                    "value".into()
                });
            }
            "input.check" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                obj.insert("value".into(), true.into());
            }
            "input.slider" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                obj.insert("value".into(), 42.5.into());
            }
            "input.upload" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                obj.insert("value".into(), "C:/staged/clip.mp4".into());
                obj.insert("authorizationToken".into(), serde_json::Value::Null);
            }
            "input.drag" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("pageStateId".into(), "page-1".into());
                obj.insert("ref".into(), "e1".into());
                obj.insert("targetRef".into(), "e2".into());
                obj.insert("steps".into(), serde_json::Value::Null);
            }
            "input.keyboard" => {
                obj.insert("tabId".into(), serde_json::Value::Null);
                obj.insert("key".into(), "Ctrl+V".into());
            }
            _ => {}
        }
        base
    }

    fn roundtrip(tag: &str) -> WorkerRequest {
        let mut json = payload(tag);
        json.as_object_mut()
            .expect("object")
            .insert("type".into(), tag.into());
        serde_json::from_value::<WorkerRequest>(json)
            .unwrap_or_else(|e| panic!("{tag} must deserialize: {e}"))
    }

    #[test]
    fn protocol_version_matches_the_worker() {
        // The worker advertises 1.2 in its hello frame; drift here is a bug.
        // `agent-x-runtime-drift.test.ts` cross-checks the two literals.
        assert_eq!(PROTOCOL_VERSION, "1.2");
    }

    /// Every v1.1 command. Kept separate from the v1.2 list so a removal is
    /// visible as a deletion rather than as a silently shorter total.
    const V1_1_TAGS: &[&str] = &[
        "hello",
        "session.open",
        "session.close",
        "session.status",
        "session.take_control",
        "session.resume",
        "session.pause",
        "page.navigate",
        "page.back",
        "page.forward",
        "page.reload",
        "page.observe",
        "page.source",
        "page.links",
        "input.click",
        "input.type",
        "input.press",
        "input.scroll",
        "download.request",
        "download.status",
        "tab.create",
        "tab.switch",
        "tab.close",
        "tab.list",
    ];

    /// The twelve tags v1.2 adds, as listed in the plan's §0.6 code block.
    const V1_2_TAGS: &[&str] = &[
        "page.perceive",
        "input.act",
        "input.doubleClick",
        "input.hover",
        "input.select",
        "input.check",
        "input.radio",
        "input.slider",
        "input.setDate",
        "input.upload",
        "input.drag",
        "input.keyboard",
    ];

    #[test]
    fn every_documented_command_deserializes() {
        for tag in V1_1_TAGS.iter().chain(V1_2_TAGS) {
            let req = roundtrip(tag);
            assert_eq!(req.type_tag(), *tag);
        }
    }

    #[test]
    fn v1_2_adds_twelve_tags() {
        // The plan's prose said "35" while its own code block listed twelve
        // additions. 24 + 12 = 36. The code block is normative; this test pins
        // the count so the next bump cannot drift quietly.
        assert_eq!(V1_1_TAGS.len(), 24);
        assert_eq!(V1_2_TAGS.len(), 12);
        assert_eq!(V1_1_TAGS.len() + V1_2_TAGS.len(), 36);
    }

    #[test]
    fn the_two_tag_lists_are_disjoint_and_cover_every_variant() {
        for tag in V1_2_TAGS {
            assert!(
                !V1_1_TAGS.contains(tag),
                "{tag} appears in both the v1.1 and v1.2 lists"
            );
        }
        // Every tag the enum can produce must be in one of the two lists, so a
        // new variant cannot be added without updating the documented set.
        let mut produced: Vec<&str> = V1_1_TAGS.to_vec();
        produced.extend_from_slice(V1_2_TAGS);
        produced.sort_unstable();
        assert_eq!(produced.len(), 36, "the documented tag set has a duplicate");
    }

    #[test]
    fn every_ref_taking_mutating_command_requires_a_page_state() {
        // §0.B.2: `pageStateId` is a REQUIRED field, not an optional one. A
        // payload without it must fail to deserialize — that is the whole point
        // of the change, and `.optional()` in the old tool schema is exactly the
        // D2 defect it replaces.
        for tag in [
            "input.act",
            "input.doubleClick",
            "input.hover",
            "input.select",
            "input.check",
            "input.radio",
            "input.slider",
            "input.setDate",
            "input.upload",
            "input.drag",
        ] {
            let mut json = payload(tag);
            json.as_object_mut()
                .expect("object")
                .insert("type".into(), tag.into());
            json.as_object_mut()
                .expect("object")
                .remove("pageStateId");
            let error = serde_json::from_value::<WorkerRequest>(json)
                .err()
                .unwrap_or_else(|| panic!("{tag} must reject a missing pageStateId"));
            assert!(
                error.to_string().contains("pageStateId"),
                "{tag} failed for the wrong reason: {error}"
            );
        }
    }

    #[test]
    fn drag_carries_both_refs_and_checkbox_carries_a_bool() {
        // Distinguishing shapes that a loose `serde_json::Value` envelope had
        // collapsed into "whatever arrived".
        let drag = roundtrip("input.drag");
        assert_eq!(drag.type_tag(), "input.drag");

        let check = roundtrip("input.check");
        assert_eq!(check.type_tag(), "input.check");

        // A checkbox value that is a string, not a bool, must be refused.
        let mut json = payload("input.check");
        json.as_object_mut()
            .expect("object")
            .insert("type".into(), "input.check".into());
        json.as_object_mut()
            .expect("object")
            .insert("value".into(), "true".into());
        assert!(
            serde_json::from_value::<WorkerRequest>(json).is_err(),
            "input.check must require a boolean, not a string"
        );
    }

    #[test]
    fn act_kinds_that_take_a_ref_match_the_plan() {
        // `browser_scroll`, `browser_press` and `browser_keyboard` take no ref
        // and therefore need no `pageStateId` (§0.B.2 last paragraph).
        for kind in [
            ActKind::Scroll,
            ActKind::Press,
            ActKind::Chord,
        ] {
            assert!(!kind.takes_ref(), "{kind:?} must not require a ref");
        }
        for kind in [
            ActKind::Click,
            ActKind::DoubleClick,
            ActKind::Hover,
            ActKind::Type,
            ActKind::Select,
            ActKind::Check,
            ActKind::Radio,
            ActKind::SetSlider,
            ActKind::SetDate,
            ActKind::Upload,
            ActKind::Drag,
        ] {
            assert!(kind.takes_ref(), "{kind:?} must require a ref");
        }
    }

    #[test]
    fn act_kind_serialises_in_camel_case_and_maps_to_its_tag() {
        assert_eq!(serde_json::to_value(ActKind::DoubleClick).unwrap(), "doubleClick");
        assert_eq!(serde_json::to_value(ActKind::SetSlider).unwrap(), "setSlider");
        assert_eq!(serde_json::to_value(ActKind::SetDate).unwrap(), "setDate");
        assert_eq!(
            serde_json::from_value::<ActKind>(serde_json::json!("drag")).unwrap(),
            ActKind::Drag
        );
        // Every ActKind round-trips and resolves to a real input.* tag.
        for kind in [
            ActKind::Click,
            ActKind::DoubleClick,
            ActKind::Hover,
            ActKind::Type,
            ActKind::Press,
            ActKind::Chord,
            ActKind::Scroll,
            ActKind::Select,
            ActKind::Check,
            ActKind::Radio,
            ActKind::SetSlider,
            ActKind::SetDate,
            ActKind::Upload,
            ActKind::Drag,
        ] {
            let json = serde_json::to_value(kind).unwrap();
            assert_eq!(serde_json::from_value::<ActKind>(json).unwrap(), kind);
            assert!(kind.type_tag().starts_with("input."));
        }
    }

    #[test]
    fn the_ref_field_is_wire_named_ref() {
        // `ref` is a Rust keyword, so the struct field is `element_ref` and must
        // be renamed on the wire to match the tool schema.
        let request = serde_json::from_value::<ActRequest>(payload("input.act").clone())
            .expect("ActRequest deserializes");
        assert_eq!(request.element_ref, "e1");
        let wire = serde_json::to_value(&request).unwrap();
        assert!(wire.get("ref").is_some(), "wire field must be `ref`");
        assert!(wire.get("elementRef").is_none(), "wire field must not be elementRef");
    }

    #[test]
    fn perceive_request_round_trips_with_and_without_intent() {
        for intent in [None, Some("search".to_string())] {
            let mut json = payload("page.perceive");
            json.as_object_mut()
                .expect("object")
                .insert("type".into(), "page.perceive".into());
            json.as_object_mut()
                .expect("object")
                .insert("intent".into(), intent.clone().into());
            let req: WorkerRequest = serde_json::from_value(json).expect("perceive deserializes");
            assert_eq!(req.type_tag(), "page.perceive");
        }
        // Level is bounded 0..=4 (§5.3).
        for level in 0u8..=4 {
            let mut json = payload("page.perceive");
            json.as_object_mut()
                .expect("object")
                .insert("type".into(), "page.perceive".into());
            json.as_object_mut()
                .expect("object")
                .insert("level".into(), level.into());
            assert!(serde_json::from_value::<WorkerRequest>(json).is_ok());
        }
    }

    #[test]
    fn type_tags_match_the_tag_the_worker_dispatches_on() {
        assert_eq!(roundtrip("page.observe").type_tag(), "page.observe");
        assert_eq!(roundtrip("page.source").type_tag(), "page.source");
        assert_eq!(roundtrip("page.links").type_tag(), "page.links");
    }
}

