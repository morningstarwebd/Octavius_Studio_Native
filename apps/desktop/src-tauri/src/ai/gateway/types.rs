use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::ai::streaming::GatewayEvent;

#[derive(Debug, Deserialize, Clone)]
pub struct LlmRequest {
    pub provider_id: String,
    pub model: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub messages: Vec<serde_json::Value>,
    #[serde(default)]
    pub tools: Option<serde_json::Value>,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub temperature: Option<f32>,
    /// OpenAI-shaped `tool_choice`, forwarded verbatim (P0-4: clarification
    /// resume must force the intended tool at the provider, not just ask).
    #[serde(default)]
    pub tool_choice: Option<serde_json::Value>,
    /// Caller-generated id so `octavius_ai_cancel` works mid-stream.
    #[serde(default)]
    pub stream_id: Option<String>,
    /// Correlation: run/request/generation from the AgentRun lifecycle.
    /// Trace-only (never auth, never content) so one request can be followed
    /// UI → gateway → provider → SSE → tools → final. All optional.
    #[serde(default)]
    pub run_id: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(default)]
    pub generation: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmResponse {
    pub message: serde_json::Value,
    pub usage: Option<LlmUsage>,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTest {
    pub ok: bool,
    pub category: String,
    pub message: Option<String>,
    pub rate_limited: bool,
    /// Provider HTTP status when the verdict came from an HTTP response.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// Server `Retry-After` (seconds) when the provider sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
}

/// Diagnostics for provider debugging.
///
/// Two tiers:
/// * `ai_debug_enabled` (`OCTAVIUS_AI_DEBUG=1`) prints the full outbound body
///   and every raw SSE chunk — for when we need to diff against a client that
///   works.
/// * The always-on line below is ONE line per stream (start / first event /
///   outcome). A stalled agent is otherwise completely invisible, and a silent
///   "Thinking…" is the single hardest bug class to diagnose from the outside.
///   Bounded, redacted, and cheap.
///
/// Both tiers now land in a real file (see [`crate::ai::trace`]); they used to
/// go to `println!` only, which a console-less Windows GUI process discards.
pub(crate) fn ai_debug_enabled() -> bool {
    std::env::var("OCTAVIUS_AI_DEBUG")
        .map(|v| v == "1")
        .unwrap_or(false)
}

/// Re-exported so call sites keep their existing short names.

pub(crate) enum PreStreamOutcome {
    Ready(reqwest::Response),
    TerminalEvent(StreamFault),
    Reject(String),
}

/// Structured pre-flight fault: stable code, redacted message, and the HTTP
/// context (`status`, server `Retry-After`) the UI countdown needs.
#[derive(Debug, Clone)]
pub(crate) struct StreamFault {
    pub(crate) code: String,
    pub(crate) message: String,
    pub(crate) status: Option<u16>,
    pub(crate) retry_after_secs: Option<u64>,
}

impl StreamFault {
    pub(crate) fn new(
        code: &str,
        message: String,
        status: Option<u16>,
        retry_after_secs: Option<u64>,
    ) -> Self {
        StreamFault {
            code: code.to_owned(),
            message,
            status,
            retry_after_secs,
        }
    }
    pub(crate) fn retry_marker() -> Self {
        StreamFault {
            code: RETRY_MARKER.to_owned(),
            message: String::new(),
            status: None,
            retry_after_secs: None,
        }
    }
    pub(crate) fn is_retry_marker(&self) -> bool {
        self.code == RETRY_MARKER
    }
    pub(crate) fn event(&self) -> GatewayEvent {
        crate::ai::streaming::fault_event(
            &self.code,
            self.message.clone(),
            self.status,
            self.retry_after_secs,
        )
    }
}

/// Internal marker: the attempt failed retryably AND the backoff sleep
/// completed — the outer loop must rebuild the request and resend.
pub(crate) const RETRY_MARKER: &str = "__RETRY__";

/// P0-B: two-turn agent-path probe report. Every step is independently set so
/// the UI can show exactly which half of the agent loop failed.
#[derive(Debug, Clone, Serialize)]
pub struct ProbeSteps {
    pub stream: bool,
    pub tool_call: bool,
    pub tool_exec: bool,
    pub round_trip: bool,
    pub final_text: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeReport {
    pub ok: bool,
    pub steps: ProbeSteps,
    pub latency_ms: u64,
    pub error_code: Option<String>,
    pub error_step: Option<String>,
    /// Full redacted provider message (not just the code) so the UI can show
    /// what actually failed instead of resynthesizing generic copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
}
