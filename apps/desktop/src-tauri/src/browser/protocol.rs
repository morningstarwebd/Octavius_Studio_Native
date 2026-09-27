use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum WorkerRequest {
    Hello {
        protocol_version: String,
        worker_version: String,
    },
    SessionOpen {
        request_id: String,
        session_id: String,
        surface_id: String,
        profile_id: String,
        cdp_url: String,
        download_path: String,
    },
    SessionClose {
        request_id: String,
        session_id: String,
    },
    SessionStatus {
        request_id: String,
        session_id: String,
    },
    PageNavigate {
        request_id: String,
        session_id: String,
        url: String,
    },
    PageObserve {
        request_id: String,
        session_id: String,
    },
    InputClick {
        request_id: String,
        session_id: String,
        element_id: String,
    },
    InputType {
        request_id: String,
        session_id: String,
        element_id: String,
        text: String,
    },
    InputPress {
        request_id: String,
        session_id: String,
        key: String,
    },
    InputScroll {
        request_id: String,
        session_id: String,
        delta_x: f64,
        delta_y: f64,
    },
    SessionTakeControl {
        request_id: String,
        session_id: String,
    },
    SessionResume {
        request_id: String,
        session_id: String,
    },
    SessionPause {
        request_id: String,
        session_id: String,
    },
    DownloadRequest {
        request_id: String,
        session_id: String,
        page_state_id: String,
        element_id: String,
        filename: String,
    },
    DownloadStatus {
        request_id: String,
        session_id: String,
        download_id: String,
    },
    TabCreate {
        request_id: String,
        session_id: String,
        url: Option<String>,
    },
    TabSwitch {
        request_id: String,
        session_id: String,
        tab_id: String,
    },
    TabClose {
        request_id: String,
        session_id: String,
        tab_id: String,
    },
    TabList {
        request_id: String,
        session_id: String,
    },
}
