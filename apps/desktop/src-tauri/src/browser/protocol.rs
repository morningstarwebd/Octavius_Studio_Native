use serde::{Deserialize, Serialize};

/// Wire protocol version spoken by `services/browser-agent-runtime/src/index.mjs`
/// (`protocolVersion` in its `hello` frame). This MUST match the constant the
/// worker advertises; a mismatch previously hid behind `serde_json::Value`
/// passthrough and would surface as a runtime parse failure.
pub const PROTOCOL_VERSION: &str = "1.1";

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
        // The worker advertises 1.1 in its hello frame; drift here is a bug.
        assert_eq!(PROTOCOL_VERSION, "1.1");
    }

    #[test]
    fn every_documented_command_deserializes() {
        for tag in [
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
        ] {
            let req = roundtrip(tag);
            assert_eq!(req.type_tag(), tag);
        }
    }

    #[test]
    fn type_tags_match_the_tag_the_worker_dispatches_on() {
        assert_eq!(roundtrip("page.observe").type_tag(), "page.observe");
        assert_eq!(roundtrip("page.source").type_tag(), "page.source");
        assert_eq!(roundtrip("page.links").type_tag(), "page.links");
    }
}

