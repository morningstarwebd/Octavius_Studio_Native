//! Rust AI Gateway: the ONLY LLM network boundary.
//!
//! Agent X (ToolLoopAgent + `RustGatewayLanguageModel`) talks to these Tauri
//! commands. The gateway attaches the vault credential, validates the
//! request, streams provider SSE as [`crate::ai::streaming::GatewayEvent`]s
//! over a Tauri [`Channel`], redacts every error, and enforces cancellation.
//!
//! What the gateway NEVER does: plan, reason, pick tools, interpret results,
//! or return secrets. It is transport + policy, not an agent.

use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;

use crate::ai::credentials::{AiGatewayState, AiStatus};
use crate::ai::providers::{capabilities_for, resolve_endpoint, ResolvedEndpoint};
use crate::ai::security::{redact_secrets, MAX_BODY_BYTES};
use crate::ai::streaming::{split_sse_frames, sse_payload_to_events, GatewayEvent};
use zeroize::Zeroizing;

/// Headers a caller may add. Auth/identity framing is always gateway-owned.
fn extra_headers_allowed(name: &str) -> bool {
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "authorization" | "proxy-authorization" | "cookie" | "host" | "content-length"
    )
}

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
pub(crate) use crate::ai::trace::{ai_debug_log, ai_trace};

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("Octavius-AIGateway/1.0")
        .build()
        .map_err(|error| redact_secrets(&error.to_string()))
}

fn validate_request(request: &LlmRequest) -> Result<(), String> {
    if request.model.trim().is_empty() {
        return Err("AI_MODEL_REQUIRED".into());
    }
    if request.messages.is_empty() {
        return Err("AI_MESSAGES_REQUIRED".into());
    }
    // GATE 7: the 8 MiB bound covers the WHOLE provider request. The old
    // guard measured `messages` only, so a 161-tool payload sailed through;
    // tools_bytes is now first-class in both the check and the error.
    let messages_bytes = serde_json::to_string(&request.messages)
        .map(|body| body.len())
        .unwrap_or(usize::MAX);
    let tools_bytes = request
        .tools
        .as_ref()
        .and_then(|tools| serde_json::to_string(tools).ok())
        .map(|body| body.len())
        .unwrap_or(0);
    let request_bytes = messages_bytes.saturating_add(tools_bytes);
    if request_bytes > MAX_BODY_BYTES {
        return Err(format!(
            "AI_REQUEST_TOO_LARGE: request_bytes={request_bytes} (messages_bytes={messages_bytes} tools_bytes={tools_bytes}) exceeds {MAX_BODY_BYTES}"
        ));
    }
    if let Some(headers) = &request.headers {
        if headers.keys().any(|name| !extra_headers_allowed(name)) {
            return Err("AI_HEADER_BLOCKED".into());
        }
    }
    Ok(())
}

fn chat_body(request: &LlmRequest, stream: bool) -> serde_json::Value {
    let mut body = serde_json::json!({
        "model": request.model,
        "messages": request.messages,
        "stream": stream,
    });
    if let Some(tools) = &request.tools {
        body["tools"] = tools.clone();
    }
    if let Some(max_tokens) = request.max_tokens {
        body["max_tokens"] = max_tokens.into();
    }
    if let Some(temperature) = request.temperature {
        body["temperature"] = temperature.into();
    }
    // GATE 7: `stream_options.include_usage` is capability-gated. Usage
    // tracking is optional; provider compatibility is not — unverified
    // surfaces must not receive OpenAI-specific fields.
    if stream && capabilities_for(&request.provider_id).stream_usage {
        body["stream_options"] = serde_json::json!({ "include_usage": true });
    }
    body
}

fn categorize(status: u16, _message: &str) -> (bool, String, bool) {
    match status {
        401 | 403 => (false, "auth".into(), false),
        404 => (false, "model".into(), false),
        429 | 502 | 503 | 529 => (true, "ratelimit".into(), true),
        _ => (false, "provider".into(), false),
    }
}

fn error_message(status: u16, body: &str) -> String {
    let short = body.trim().chars().take(200).collect::<String>();
    let parsed: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let detail = parsed
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
        .unwrap_or(&short);
    redact_secrets(&format!("Provider error (HTTP {status}): {detail}"))
}

/// P0-D: status-aware retry policy. Returns the sleep before the next
/// attempt, or `None` when the failure must surface immediately.
///
/// Rules (locked):
/// * `semantic_started == true` (any tool/text/reasoning delta already
///   emitted) → NEVER retry: re-issuing could execute an editor tool twice.
/// * 429 → honor `Retry-After` (capped), else 1s/2s backoff, ≤2 retries.
/// * 502/503/529 + network/timeout (`status == None`) → 1 retry after 1s.
/// * 400/401/403/404/everything else → NEVER retry.
/// * `attempt` counts completed attempts starting at 0.
fn retry_decision(
    status: Option<u16>,
    semantic_started: bool,
    attempt: u32,
    retry_after_secs: Option<u64>,
) -> Option<Duration> {
    const MAX_SLEEP: u64 = 60;
    if semantic_started {
        return None;
    }
    match status {
        Some(429) if attempt < 2 => {
            let secs = retry_after_secs
                .unwrap_or_else(|| if attempt == 0 { 1 } else { 2 })
                .min(MAX_SLEEP);
            Some(Duration::from_secs(secs))
        }
        Some(502) | Some(503) | Some(529) if attempt < 1 => {
            Some(Duration::from_secs(1))
        }
        None if attempt < 1 => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Parse a `Retry-After` header value. Seconds only — HTTP dates fall back
/// to the policy backoff rather than being misread as a huge delay.
fn parse_retry_after_secs(header: Option<&str>) -> Option<u64> {
    header?.trim().parse::<u64>().ok()
}

/// Cancel-cooperative sleep for backoff waits: ticks so `octavius_ai_cancel`
/// (or a dropped probe) interrupts the wait instead of pinning the command.
/// Returns true when cancelled.
async fn sleep_or_cancelled(duration: Duration, cancel: &Arc<AtomicBool>) -> bool {
    let mut waited = Duration::ZERO;
    while waited < duration {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        let tick = std::cmp::min(Duration::from_millis(200), duration - waited);
        tokio::time::sleep(tick).await;
        waited += tick;
    }
    cancel.load(Ordering::Relaxed)
}

/// POST/GET with status-aware retry for NON-streaming calls. Transport
/// errors propagate redacted after the policy gives up (unchanged behavior);
/// HTTP responses — including terminal non-2xx — are ALWAYS returned so the
/// caller categorizes exactly as before. Non-streaming calls have no stream
/// by definition, so `semantic_started` is always false here.
async fn send_with_retry(
    mut build: impl FnMut() -> reqwest::RequestBuilder,
    scope: &str,
) -> Result<reqwest::Response, String> {
    let mut attempt: u32 = 0;
    loop {
        match build().send().await {
            Ok(response) => {
                let status_code = response.status();
                if status_code.is_success() {
                    return Ok(response);
                }
                let status = status_code.as_u16();
                let retry_after = response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|s| parse_retry_after_secs(Some(s)));
                match retry_decision(Some(status), false, attempt, retry_after) {
                    Some(sleep) => {
                        ai_trace(
                            "retry-scheduled",
                            format!(
                                "scope={scope} attempt={attempt} status={status} sleep_ms={}",
                                sleep.as_millis()
                            ),
                        );
                        tokio::time::sleep(sleep).await;
                        attempt += 1;
                    }
                    None => return Ok(response),
                }
            }
            Err(error) => match retry_decision(None, false, attempt, None) {
                Some(sleep) => {
                    ai_trace(
                        "retry-scheduled",
                        format!(
                            "scope={scope} attempt={attempt} status=transport sleep_ms={}",
                            sleep.as_millis()
                        ),
                    );
                    tokio::time::sleep(sleep).await;
                    attempt += 1;
                }
                None => return Err(redact_secrets(&error.to_string())),
            },
        }
    }
}

/// Outcome of the stream pre-flight (everything before the first SSE byte).
/// The helper has NO sink access, so retries are structurally confined to
/// pre-content failures: by the time the caller emits anything, this has
/// already returned `Ready`. Terminal faults carry code + HTTP context so the
/// UI renders `category` instead of regex-sniffing prose.
enum PreStreamOutcome {
    Ready(reqwest::Response),
    TerminalEvent(StreamFault),
    Reject(String),
}

/// Structured pre-flight fault: stable code, redacted message, and the HTTP
/// context (`status`, server `Retry-After`) the UI countdown needs.
#[derive(Debug, Clone)]
struct StreamFault {
    code: String,
    message: String,
    status: Option<u16>,
    retry_after_secs: Option<u64>,
}

impl StreamFault {
    fn new(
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
    fn retry_marker() -> Self {
        StreamFault {
            code: RETRY_MARKER.to_owned(),
            message: String::new(),
            status: None,
            retry_after_secs: None,
        }
    }
    fn is_retry_marker(&self) -> bool {
        self.code == RETRY_MARKER
    }
    fn event(&self) -> GatewayEvent {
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
const RETRY_MARKER: &str = "__RETRY__";

/// Stream pre-flight with status-aware retry: send, bounded first-byte wait,
/// and status check. Cancel-cooperative throughout; the 60s first-byte
/// budget stays TOTAL (not per attempt) to match previous behavior. Timeouts
/// consult the timeout policy once; 429/502/503/529 consult theirs; anything
/// already answered with an error event before returns terminal immediately.
async fn post_pre_stream(
    client: &reqwest::Client,
    endpoint: &ResolvedEndpoint,
    body: &serde_json::Value,
    headers: Option<&HashMap<String, String>>,
    secret: &Zeroizing<String>,
    cancel: &Arc<AtomicBool>,
    first_byte_at: &Instant,
) -> PreStreamOutcome {
    // Retry with a cancel-cooperative backoff. Returns the marker on success
    // (caller: `continue` the attempt loop), or a terminal outcome.
    async fn backoff(
        scope: &str,
        status: &str,
        attempt: &mut u32,
        sleep: Duration,
        cancel: &Arc<AtomicBool>,
    ) -> PreStreamOutcome {
        ai_trace(
            "retry-scheduled",
            format!(
                "scope={scope} attempt={attempt} status={status} sleep_ms={}",
                sleep.as_millis()
            ),
        );
        if sleep_or_cancelled(sleep, cancel).await {
            PreStreamOutcome::TerminalEvent(StreamFault::new(
                "AI_CANCELLED",
                "ACTION_CANCELLED".into(),
                None,
                None,
            ))
        } else {
            *attempt += 1;
            PreStreamOutcome::TerminalEvent(StreamFault::retry_marker())
        }
    }
    let mut attempt: u32 = 0;
    loop {
        let mut http = client
            .post(&endpoint.chat_url)
            .bearer_auth(secret.as_str())
            .json(body);
        if let Some(headers) = headers {
            for (name, value) in headers {
                http = http.header(name.as_str(), value.as_str());
            }
        }
        // First-byte wait is bounded (free-tier queues stall here, before any
        // headers — the idle watchdog below cannot cover this window) and
        // cooperative with cancel: `send()` itself is not interruptible, so
        // poll it in short ticks and check the cancel flag between ticks.
        let mut send_fut = Box::pin(http.send());
        let send_outcome = loop {
            if cancel.load(Ordering::Relaxed) {
                break PreStreamOutcome::TerminalEvent(StreamFault::new(
                    "AI_CANCELLED",
                    "ACTION_CANCELLED".into(),
                    None,
                    None,
                ));
            }
            if first_byte_at.elapsed() > Duration::from_secs(60) {
                break match retry_decision(None, false, attempt, None) {
                    Some(sleep) => {
                        backoff("stream", "first-byte-timeout", &mut attempt, sleep, cancel)
                            .await
                    }
                    None => PreStreamOutcome::TerminalEvent(StreamFault::new(
                        "AI_TIMEOUT",
                        "ACTION_TIMEOUT".into(),
                        None,
                        None,
                    )),
                };
            }
            match tokio::time::timeout(Duration::from_millis(200), &mut send_fut).await {
                Ok(Ok(response)) => break PreStreamOutcome::Ready(response),
                Ok(Err(error)) => {
                    break match retry_decision(None, false, attempt, None) {
                        Some(sleep) => {
                            backoff("stream", "transport", &mut attempt, sleep, cancel).await
                        }
                        None => {
                            PreStreamOutcome::Reject(redact_secrets(&error.to_string()))
                        }
                    }
                }
                Err(_) => continue,
            }
        };
        match send_outcome {
            PreStreamOutcome::Ready(response) => {
                let status = response.status();
                if status.is_success() {
                    return PreStreamOutcome::Ready(response);
                }
                let retry_after = response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|s| parse_retry_after_secs(Some(s)));
                let body = response.text().await.unwrap_or_default();
                match retry_decision(Some(status.as_u16()), false, attempt, retry_after) {
                    Some(sleep) => {
                        match backoff(
                            "stream",
                            &status.as_u16().to_string(),
                            &mut attempt,
                            sleep,
                            cancel,
                        )
                        .await
                        {
                            PreStreamOutcome::TerminalEvent(fault)
                                if fault.is_retry_marker() =>
                            {
                                continue
                            }
                            other => return other,
                        }
                    }
                    None => {
                        let status_u16 = status.as_u16();
                        let (_, category, _) = categorize(status_u16, &body);
                        ai_debug_log(
                            "response-error",
                            &format!("status={status_u16} body={body}"),
                        );
                        return PreStreamOutcome::TerminalEvent(StreamFault::new(
                            &format!("AI_{}", category.to_uppercase()),
                            error_message(status_u16, &body),
                            Some(status_u16),
                            retry_after,
                        ));
                    }
                }
            }
            PreStreamOutcome::TerminalEvent(fault) if fault.is_retry_marker() => continue,
            other => return other,
        }
    }
}

/// Shell-surface split (bridge-wiring gate §1): the `#[tauri::command]`
/// entry points for these eight endpoints live in `crate::lib` (the gate
/// requires every registered command to be DEFINED in `lib.rs`), and take
/// `State<AppState>` — the one managed state — re-rooting to `&state.ai`.
/// These are the single implementation: they take `&AiGatewayState`
/// directly and are never registered themselves.
pub fn octavius_ai_status(gateway: &AiGatewayState) -> AiStatus {
    gateway.vault.lock().status()
}

pub fn octavius_ai_configure(
    gateway: &AiGatewayState,
    provider_id: String,
    model: String,
    api_key: String,
    persist: bool,
) -> Result<AiStatus, String> {
    // Provider must be known before a secret is accepted.
    resolve_endpoint(&provider_id, None)?;
    gateway
        .vault
        .lock()
        .configure(provider_id, model, api_key, persist)
}

/// P0-C: promote an already-stored provider credential into the active
/// session slot (provider switch without retyping the key). Unknown
/// providers are rejected before the vault is consulted; a known provider
/// with no stored credential yields `AI_PROVIDER_CREDENTIAL_REQUIRED`.
pub fn octavius_ai_activate_provider(
    gateway: &AiGatewayState,
    provider_id: String,
    model: String,
) -> Result<AiStatus, String> {
    // Provider must be known before activation is attempted.
    resolve_endpoint(&provider_id, None)?;
    gateway
        .vault
        .lock()
        .activate_provider(provider_id, model)
}

pub fn octavius_ai_clear(gateway: &AiGatewayState, wipe_vault: bool) -> Result<bool, String> {
    // Best-effort OS-entry cleanup for the active provider.
    let provider = gateway.vault.lock().status().provider;
    let session_cleared = gateway.vault.lock().clear(false)?;
    if wipe_vault {
        if let Some(provider) = provider {
            let account = format!("llm/{provider}");
            let _ = crate::ai::credentials::CredentialStore::delete_persisted(&account);
        }
        // A wipe removes the boot-restore marker too, or `status()` would
        // keep reporting a credential that no longer exists.
        let _ = crate::ai::credentials::CredentialStore::delete_persisted(
            crate::ai::credentials::LLM_ACTIVE_META,
        );
        return Ok(true);
    }
    Ok(session_cleared)
}

pub async fn octavius_ai_generate(
    gateway: &AiGatewayState,
    request: LlmRequest,
) -> Result<LlmResponse, String> {
    validate_request(&request)?;
    let endpoint = resolve_endpoint(&request.provider_id, request.base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&request.provider_id)?;
    let client = http_client()?;
    let body = chat_body(&request, false);
    // P0-D: status-aware retry (429/502/503/529/transport). Terminal
    // responses — including non-2xx — come back for the unchanged
    // categorization below.
    let response = send_with_retry(
        || {
            let mut http = client
                .post(&endpoint.chat_url)
                .bearer_auth(secret.as_str())
                .json(&body)
                .timeout(Duration::from_secs(120));
            if let Some(headers) = &request.headers {
                for (name, value) in headers {
                    http = http.header(name.as_str(), value.as_str());
                }
            }
            http
        },
        "generate",
    )
    .await?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| redact_secrets(&error.to_string()))?;
    if !status.is_success() {
        let (ok, category, _) = categorize(status.as_u16(), &body);
        let _ = ok;
        return Err(format!(
            "AI_{}: {}",
            category.to_uppercase(),
            error_message(status.as_u16(), &body)
        ));
    }
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| "AI_RESPONSE_PARSE_ERROR".to_string())?;
    let choice = value
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .cloned()
        .unwrap_or_default();
    Ok(LlmResponse {
        message: choice.get("message").cloned().unwrap_or_default(),
        usage: value.get("usage").map(|usage| LlmUsage {
            input_tokens: usage
                .get("prompt_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            output_tokens: usage
                .get("completion_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        }),
        finish_reason: choice
            .get("finish_reason")
            .and_then(|r| r.as_str())
            .map(str::to_owned),
    })
}

pub async fn octavius_ai_stream(
    gateway: &AiGatewayState,
    request: LlmRequest,
    on_event: Channel<GatewayEvent>,
) -> Result<String, String> {
    validate_request(&request)?;
    let endpoint = resolve_endpoint(&request.provider_id, request.base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&request.provider_id)?;
    let stream_id = request
        .stream_id
        .clone()
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let cancel = Arc::new(AtomicBool::new(false));
    // Consume a parked pre-registration cancel: a Stop that arrived while the
    // invoke was still queued must take effect instead of being lost.
    if gateway.pending_cancels.lock().remove(&stream_id).is_some() {
        cancel.store(true, Ordering::Relaxed);
    }
    gateway
        .streams
        .lock()
        .insert(stream_id.clone(), cancel.clone());

    let mut send = |event: GatewayEvent| {
        let _ = on_event.send(event);
    };
    // `send` is a closure over `on_event`; keep the borrow usable below.
    let send = &mut send;

    let outcome = stream_into_sink(&request, &endpoint, &secret, &cancel, &stream_id, send).await;
    gateway.streams.lock().remove(&stream_id);
    outcome?;
    Ok(stream_id)
}

/// Per-stream outcome counters, shared by the Channel path and the probe.
// Dead today by construction: the Channel path discards them after the
// always-on `stream-end` trace. GATE 7 (telemetry) will read them.
#[allow(dead_code)]
struct StreamStats {
    event_total: u64,
    saw_first: bool,
    terminal_sent: bool,
    unmapped_frames: u64,
}

/// Core provider-stream loop with a caller-supplied sink: the Tauri Channel
/// path forwards to the webview, the readiness probe collects into a `Vec`.
/// Error tracing and the always-on `stream-end` line live here so both paths
/// emit identical diagnostics. This is a pure move of the former inline
/// `run` block — no transport logic was changed.
async fn stream_into_sink(
    request: &LlmRequest,
    endpoint: &ResolvedEndpoint,
    secret: &Zeroizing<String>,
    cancel: &Arc<AtomicBool>,
    stream_id: &str,
    sink: &mut (dyn FnMut(GatewayEvent) + Send),
) -> Result<StreamStats, String> {
    let mut emit = |event: GatewayEvent| {
        if let GatewayEvent::Error { message, .. } = &event {
            ai_trace("stream-error", message.clone());
        }
        sink(event);
    };
    // `emit` wraps the caller sink; keep the borrow usable below.
    let send = &mut emit;

    let run = async {
        let client = http_client()?;
        let body = chat_body(&request, true);
        ai_debug_log(
            "request",
            &format!(
                "url={} model={} msgs={} tools={} stream={}",
                endpoint.chat_url,
                request.model,
                request.messages.len(),
                request
                    .tools
                    .as_ref()
                    .and_then(|t| t.get("__count__"))
                    .and_then(|c| c.as_u64())
                    .unwrap_or(if request.tools.is_some() { 1 } else { 0 }),
                true
            ),
        );
        if ai_debug_enabled() {
            // Full body (redacted) so we can diff our request against a client
            // that works.
            ai_debug_log("request-body", &body.to_string());
        }
        let tool_count = request
            .tools
            .as_ref()
            .and_then(|t| t.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        // GATE 7: per-request telemetry. Byte sizes expose oversized
        // provider requests (e.g. full tool surfaces) at a glance.
        let msgs_bytes = serde_json::to_string(&request.messages)
            .map(|body| body.len())
            .unwrap_or(0);
        let tools_bytes = request
            .tools
            .as_ref()
            .and_then(|tools| serde_json::to_string(tools).ok())
            .map(|body| body.len())
            .unwrap_or(0);
        let caps = capabilities_for(&request.provider_id);
        ai_trace(
            "stream-start",
            format!(
                "run={} req={} gen={} provider={} model={} msgs={} tools={} msgs_bytes={} tools_bytes={} req_bytes={} stream_usage={} stream_id={}",
                request.run_id.as_deref().unwrap_or("-"),
                request.request_id.as_deref().unwrap_or("-"),
                request
                    .generation
                    .map(|g| g.to_string())
                    .unwrap_or_else(|| "-".to_owned()),
                request.provider_id,
                request.model,
                request.messages.len(),
                tool_count,
                msgs_bytes,
                tools_bytes,
                msgs_bytes.saturating_add(tools_bytes),
                caps.stream_usage,
                stream_id
            ),
        );
        // P0-D: pre-flight (send + bounded first-byte wait + status) with
        // status-aware retry. The helper has no sink access, so retries are
        // structurally confined to pre-content failures — by the time any
        // event below is emitted, no re-issue can happen.
        let first_byte_at = Instant::now();
        let response = match post_pre_stream(
            &client,
            endpoint,
            &body,
            request.headers.as_ref(),
            secret,
            cancel,
            &first_byte_at,
        )
        .await
        {
            PreStreamOutcome::Ready(response) => {
                ai_trace(
                    "pre-stream-ready",
                    format!(
                        "run={} status={} wait_ms={}",
                        request.run_id.as_deref().unwrap_or("-"),
                        response.status().as_u16(),
                        first_byte_at.elapsed().as_millis()
                    ),
                );
                response
            }
            PreStreamOutcome::TerminalEvent(fault) => {
                ai_trace(
                    "pre-stream-terminal",
                    format!(
                        "run={} code={} status={:?} wait_ms={} msg={}",
                        request.run_id.as_deref().unwrap_or("-"),
                        fault.code,
                        fault.status,
                        first_byte_at.elapsed().as_millis(),
                        fault.message
                    ),
                );
                send(fault.event());
                return Ok(StreamStats {
                    event_total: 0,
                    saw_first: false,
                    terminal_sent: false,
                    unmapped_frames: 0,
                });
            }
            PreStreamOutcome::Reject(error) => {
                ai_trace(
                    "pre-stream-reject",
                    format!(
                        "run={} wait_ms={} err={error}",
                        request.run_id.as_deref().unwrap_or("-"),
                        first_byte_at.elapsed().as_millis()
                    ),
                );
                return Err(error);
            }
        };
        ai_debug_log("response-ok", &format!("status={}", response.status().as_u16()));
        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        let mut last_bytes = Instant::now();
        let mut last_token = Instant::now();
        let mut event_total: u64 = 0;
        let mut saw_first = false;
        // Frames the parser produced NOTHING from. Always counted (not only
        // in debug): a run that ends with events>0 but unmapped>0 and no
        // content is a parse-shape gap, not a provider stall — and that
        // distinction decides whether the fix is here or in AI settings.
        let mut unmapped_frames: u64 = 0;
        // Token + per-kind event accounting. `stream-end` previously reported
        // only a total, which cannot distinguish "answered in 40 tokens" from
        // "reasoned for 12k tokens and emitted no answer" — the exact
        // distinction the empty-response guard needs to explain itself.
        let mut usage_input: u64 = 0;
        let mut usage_output: u64 = 0;
        let mut n_text: u64 = 0;
        let mut n_reasoning: u64 = 0;
        let mut n_tool: u64 = 0;
        let mut n_usage: u64 = 0;
        // Set when a terminal event is emitted so the OUTER loop stops too.
        // Previously only the inner `for` broke, so after a finish_reason frame
        // the loop went straight back to `stream.next().await` and could block
        // on a socket the provider never closed.
        let mut terminal_sent = false;
        loop {
            if cancel.load(Ordering::Relaxed) {
                send(crate::ai::streaming::error_event(
                    "AI_CANCELLED",
                    "ACTION_CANCELLED".into(),
                ));
                break;
            }
            // Idle watchdog: a hung provider must not pin the task forever.
            // Two clocks — raw bytes (TCP alive) and tokens (real progress):
            // keep-alive comments must not defeat the timeout.
            if last_bytes.elapsed() > Duration::from_secs(120)
                || last_token.elapsed() > Duration::from_secs(120)
            {
                ai_trace(
                    "stream-idle-timeout",
                    format!(
                        "run={} since_bytes_ms={} since_token_ms={} events={event_total} \
                         text={n_text} reasoning={n_reasoning} tool_calls={n_tool} \
                         tok_in={usage_input} tok_out={usage_output}",
                        request.run_id.as_deref().unwrap_or("-"),
                        last_bytes.elapsed().as_millis(),
                        last_token.elapsed().as_millis(),
                    ),
                );
                send(crate::ai::streaming::error_event(
                    "AI_TIMEOUT",
                    "ACTION_TIMEOUT".into(),
                ));
                break;
            }
            // The watchdog above can only be evaluated BETWEEN chunks, so the
            // wait itself is bounded. Without this, a slow-but-open connection
            // blocked here forever and the 120s timeout never ran.
            let next = match tokio::time::timeout(Duration::from_secs(15), stream.next()).await {
                Ok(next) => next,
                Err(_) => {
                    // A 15s gap with no chunk at all. Distinct from the 120s
                    // idle watchdog above: this is the socket going silent
                    // mid-request, which is what a rate-limited/queued free
                    // tier looks like from this side.
                    ai_trace(
                        "stream-chunk-timeout",
                        format!(
                            "run={} waited_ms={} events={event_total} text={n_text} \
                             reasoning={n_reasoning} tool_calls={n_tool} \
                             tok_in={usage_input} tok_out={usage_output}",
                            request.run_id.as_deref().unwrap_or("-"),
                            15_000,
                        ),
                    );
                    send(crate::ai::streaming::error_event(
                        "AI_TIMEOUT",
                        "ACTION_TIMEOUT".into(),
                    ));
                    break;
                }
            };
            match next {
                Some(Ok(bytes)) => {
                    last_bytes = Instant::now();
                    if ai_debug_enabled() {
                        ai_debug_log("sse-chunk", &String::from_utf8_lossy(&bytes));
                    }
                    for frame in split_sse_frames(&mut buffer, &bytes) {
                        let events = sse_payload_to_events(&frame);
                        if !events.is_empty() {
                            last_token = Instant::now();
                        } else if !frame.trim().is_empty() {
                            unmapped_frames += 1;
                        }
                        if ai_debug_enabled() && events.is_empty() && !frame.trim().is_empty() {
                            // A frame we parsed but produced NOTHING from is
                            // exactly the silent-stall case.
                            ai_debug_log("sse-unmapped", &frame);
                        }
                        for event in events {
                            // A provider can frame a terminal event and then keep
                            // sending (an explicit finish_reason frame followed by
                            // a usage tail). The first terminal wins; everything
                            // after it is dropped so a single stream can never
                            // report two outcomes.
                            if terminal_sent {
                                break;
                            }
                            let terminal = matches!(event, GatewayEvent::Error { .. })
                                || matches!(event, GatewayEvent::Done { .. });
                            if !saw_first {
                                saw_first = true;
                                ai_trace(
                                    "stream-first-event",
                                    format!(
                                        "kind={} t_ms={}",
                                        match &event {
                                            GatewayEvent::TextDelta { .. } => "text",
                                            GatewayEvent::Reasoning { .. } => "reasoning",
                                            GatewayEvent::ToolCallDelta { .. } => "tool_call",
                                            GatewayEvent::Usage { .. } => "usage",
                                            GatewayEvent::Error { .. } => "error",
                                            GatewayEvent::Done { .. } => "done",
                                        },
                                        first_byte_at.elapsed().as_millis()
                                    ),
                                );
                            }
                            event_total += 1;
                            let kind = match &event {
                                GatewayEvent::TextDelta { .. } => {
                                    n_text += 1;
                                    "text"
                                }
                                GatewayEvent::Reasoning { .. } => {
                                    n_reasoning += 1;
                                    "reasoning"
                                }
                                GatewayEvent::ToolCallDelta { .. } => {
                                    n_tool += 1;
                                    "tool_call"
                                }
                                GatewayEvent::Usage { input_tokens, output_tokens } => {
                                    n_usage += 1;
                                    usage_input = *input_tokens as u64;
                                    usage_output = *output_tokens as u64;
                                    "usage"
                                }
                                GatewayEvent::Error { .. } => "error",
                                GatewayEvent::Done { .. } => "done",
                            };
                            send(event);
                            if terminal {
                                terminal_sent = true;
                                ai_trace(
                                    "stream-terminal",
                                    format!(
                                        // run/req/gen included: without them two
                                        // concurrent streams (a run plus a probe,
                                        // or the vision drain) emit byte-identical
                                        // lines and an interleaved log cannot be read.
                                        "run={} req={} gen={} kind={kind} event_no={event_total}",
                                        request.run_id.as_deref().unwrap_or("-"),
                                        request.request_id.as_deref().unwrap_or("-"),
                                        request.generation.map(|g| g.to_string()).unwrap_or_else(|| "-".into()),
                                    ),
                                );
                                break;
                            }
                        }
                    }
                    // Stop reading once the provider has finished: the socket may
                    // stay open indefinitely and blocking on it would hold the
                    // command (and the JS stream) open for no reason.
                    if terminal_sent {
                        break;
                    }
                }
                Some(Err(error)) => {
                    send(crate::ai::streaming::error_event(
                        "AI_PROVIDER",
                        redact_secrets(&error.to_string()),
                    ));
                    break;
                }
                None => {
                    // Clean close with no explicit finish (bare `[DONE]`,
                    // usage-only tail): terminate the JS stream explicitly so
                    // it never hangs open waiting for a `finish` part.
                    event_total += 1;
                    send(GatewayEvent::Done {
                        finish_reason: "stop".into(),
                    });
                    ai_trace(
                        "stream-terminal",
                        format!("kind=done(event_count) event_no={event_total}"),
                    );
                    break;
                }
            }
        }
        // One line per stream, always on: a stall is otherwise invisible from
        // outside, and "0 events" vs "N events" is the single most useful
        // signal for telling a queue apart from a parse failure.
        //
        // `outcome` is the first thing to read when a run "hangs": it names
        // which loop branch ended the stream, so `idle-timeout` vs `chunk-
        // timeout` vs `cancelled` vs a clean `terminal` needs no other line.
        let outcome = if terminal_sent {
            "terminal"
        } else if cancel.load(Ordering::Relaxed) {
            "cancelled"
        } else if event_total == 0 {
            "no-events"
        } else if unmapped_frames > 0 && n_text == 0 && n_tool == 0 {
            "unmapped-only"
        } else {
            "socket-closed"
        };
        ai_trace(
            "stream-end",
            format!(
                "run={} req={} gen={} outcome={} events={} text={n_text} reasoning={n_reasoning} \
                 tool_calls={n_tool} usage_frames={n_usage} tok_in={usage_input} tok_out={usage_output} \
                 elapsed_ms={} saw_first={} terminal_sent={} unmapped={unmapped_frames}",
                request.run_id.as_deref().unwrap_or("-"),
                request.request_id.as_deref().unwrap_or("-"),
                request.generation.map(|g| g.to_string()).unwrap_or_else(|| "-".into()),
                outcome,
                event_total,
                first_byte_at.elapsed().as_millis(),
                saw_first,
                terminal_sent,
            ),
        );
        Ok(StreamStats {
            event_total,
            saw_first,
            terminal_sent,
            unmapped_frames,
        })
    };

    run.await
}

pub fn octavius_ai_cancel(gateway: &AiGatewayState, stream_id: String) -> Result<bool, String> {
    if stream_id.trim().is_empty() {
        return Ok(false);
    }
    match gateway.streams.lock().get(&stream_id) {
        Some(flag) => {
            flag.store(true, Ordering::Relaxed);
            Ok(true)
        }
        // Stream hasn't registered yet (invoke still queued): park the cancel
        // so stream start consumes it instead of losing it. Prune stale
        // entries so unknown ids can't grow the map.
        None => {
            let now = std::time::Instant::now();
            let mut pending = gateway.pending_cancels.lock();
            pending.retain(|_, at| now.duration_since(*at) < crate::ai::credentials::PENDING_CANCEL_TTL);
            pending.insert(stream_id, now);
            // `true`: the cancellation is recorded and WILL take effect —
            // callers must not treat "stream unknown yet" as "cancel lost".
            Ok(true)
        }
    }
}

pub async fn octavius_ai_discover(
    gateway: &AiGatewayState,
    provider_id: String,
    base_url: Option<String>,
) -> Result<Vec<String>, String> {
    let endpoint = resolve_endpoint(&provider_id, base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&provider_id)?;
    let client = http_client()?;
    // P0-D: status-aware retry (429/502/503/529/transport). Terminal
    // responses come back for the unchanged handling below.
    let response = send_with_retry(
        || {
            client
                .get(&endpoint.models_url)
                .bearer_auth(secret.as_str())
                .timeout(Duration::from_secs(30))
        },
        "discover",
    )
    .await?;
    let status = response.status();
    if status.as_u16() == 404 || status.as_u16() == 405 {
        return Ok(Vec::new());
    }
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let (_, category, _) = categorize(status.as_u16(), &body);
        return Err(format!(
            "AI_{}: {}",
            category.to_uppercase(),
            error_message(status.as_u16(), &body)
        ));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|error| redact_secrets(&error.to_string()))?;
    let models = value
        .get("data")
        .and_then(|data| data.as_array())
        .map(|data| {
            data.iter()
                .filter_map(|m| m.get("id")?.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Ok(models)
}

pub async fn octavius_ai_test(
    gateway: &AiGatewayState,
    provider_id: String,
    base_url: Option<String>,
    model: String,
) -> Result<ConnectionTest, String> {
    if model.trim().is_empty() {
        return Err("AI_MODEL_REQUIRED".into());
    }
    let request = LlmRequest {
        provider_id,
        model,
        base_url,
        messages: vec![
            serde_json::json!({"role": "user", "content": "Reply with the single word OK."}),
        ],
        tools: None,
        headers: None,
        max_tokens: Some(5),
        temperature: None,
        stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    };
    validate_request(&request)?;
    let endpoint = resolve_endpoint(&request.provider_id, request.base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&request.provider_id)?;
    let client = http_client()?;
    let body = chat_body(&request, false);
    // P0-D: status-aware retry. A transport failure that survives the policy
    // keeps today's exact network verdict (not an invoke rejection), so the
    // UI's rate-limit/auth/model buckets are unchanged.
    let response = match send_with_retry(
        || {
            client
                .post(&endpoint.chat_url)
                .bearer_auth(secret.as_str())
                .json(&body)
                .timeout(Duration::from_secs(30))
        },
        "test",
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            return Ok(ConnectionTest {
                ok: false,
                category: "network".into(),
                message: Some(redact_secrets(&error)),
                rate_limited: false,
                status: None,
                retry_after_secs: None,
            });
        }
    };
    let status = response.status();
    if status.is_success() {
        return Ok(ConnectionTest {
            ok: true,
            category: "ok".into(),
            message: None,
            rate_limited: false,
            status: Some(status.as_u16()),
            retry_after_secs: None,
        });
    }
    let retry_after_secs = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|s| parse_retry_after_secs(Some(s)));
    let status_u16 = status.as_u16();
    let body = response.text().await.unwrap_or_default();
    let (ok, category, rate_limited) = categorize(status_u16, &body);
    Ok(ConnectionTest {
        ok,
        category,
        message: Some(error_message(status_u16, &body)),
        rate_limited,
        status: Some(status_u16),
        retry_after_secs,
    })
}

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

fn empty_steps() -> ProbeSteps {
    ProbeSteps {
        stream: false,
        tool_call: false,
        tool_exec: false,
        round_trip: false,
        final_text: false,
    }
}

/// The single tool the probe offers. Deliberately trivial and
/// side-effect-free: executed by pure local code below, never routed to
/// editor stores, media importers, or the browser runtime.
fn ping_tool_schema() -> serde_json::Value {
    serde_json::json!([{
        "type": "function",
        "function": {
            "name": "ping_tool",
            "description": "Probe tool. Always call it exactly once with {\"v\": 1}.",
            "parameters": {
                "type": "object",
                "properties": { "v": { "type": "number" } },
                "required": ["v"],
            },
        },
    }])
}

/// Scan turn-1 events for a `ping_tool` call. Arguments may arrive split
/// across deltas; they are concatenated per tool index. Returns
/// `(call_id, arguments_json)` once a terminal `done(tool_calls)` confirms a
/// complete tool-call turn. Any other terminal state is a contract mismatch.
fn find_ping_call(events: &[GatewayEvent]) -> Option<(String, String)> {
    let mut args_by_index: HashMap<u32, String> = HashMap::new();
    let mut meta_by_index: HashMap<u32, (Option<String>, Option<String>)> = HashMap::new();
    let mut done_tool_calls = false;
    for event in events {
        match event {
            GatewayEvent::ToolCallDelta {
                index,
                id,
                name,
                arguments,
            } => {
                args_by_index
                    .entry(*index)
                    .or_default()
                    .push_str(arguments);
                meta_by_index
                    .entry(*index)
                    .or_insert_with(|| (id.clone(), name.clone()));
            }
            GatewayEvent::Done { finish_reason } => {
                if finish_reason == "tool_calls" {
                    done_tool_calls = true;
                }
            }
            _ => {}
        }
    }
    if !done_tool_calls {
        return None;
    }
    let mut indexes: Vec<u32> = meta_by_index.keys().copied().collect();
    indexes.sort_unstable();
    for index in indexes {
        let (id, name) = meta_by_index.get(&index).cloned().unwrap_or((None, None));
        if name.as_deref() == Some("ping_tool") {
            let args = args_by_index.get(&index).cloned().unwrap_or_default();
            let call_id = id
                .filter(|id| !id.trim().is_empty())
                .unwrap_or_else(|| format!("probe-call-{index}"));
            return Some((call_id, args));
        }
    }
    None
}

/// Execute the probe ping. Pure function: parses the echoed arguments and
/// returns the result payload. Touches no gateway state, no editor, no media,
/// no browser — the "tool execution" step without any side effect.
fn execute_ping(args_json: &str) -> Result<serde_json::Value, String> {
    let args: serde_json::Value =
        serde_json::from_str(args_json).map_err(|_| {
            "AI_TOOL_MISMATCH: probe ping_tool arguments were not valid JSON".to_string()
        })?;
    let v = args.get("v").and_then(|v| v.as_f64()).unwrap_or(1.0);
    Ok(serde_json::json!({ "v": v, "pong": true }))
}

/// Turn-2 message history: original instruction, the assistant's tool call
/// (with the OBSERVED call id, so the provider can link the result), and the
/// locally executed tool result.
fn turn2_messages(
    call_id: &str,
    args_json: &str,
    result: &serde_json::Value,
) -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({"role": "user", "content": "Call ping_tool once with {\"v\": 1}."}),
        serde_json::json!({
            "role": "assistant",
            "content": null,
            "tool_calls": [{
                "id": call_id,
                "type": "function",
                "function": { "name": "ping_tool", "arguments": args_json },
            }],
        }),
        serde_json::json!({
            "role": "tool",
            "tool_call_id": call_id,
            "content": result.to_string(),
        }),
    ]
}

/// Extract the `AI_*` code prefix from a gateway error message
/// (`"AI_RATELIMIT: …"` → `"AI_RATELIMIT"`).
fn error_code_of(message: &str) -> String {
    message
        .split(':')
        .next()
        .unwrap_or("AI_PROVIDER")
        .trim()
        .to_string()
}

fn first_transport_error(events: &[GatewayEvent]) -> Option<StreamFault> {
    events.iter().find_map(|event| match event {
        GatewayEvent::Error {
            message,
            code,
            status,
            retry_after_secs,
        } => Some(StreamFault::new(
            &code.clone().unwrap_or_else(|| error_code_of(message)),
            message.clone(),
            *status,
            *retry_after_secs,
        )),
        _ => None,
    })
}

/// P0-B: two-turn agent readiness probe. Turn 1 streams a one-tool request
/// and expects a `ping_tool` call; the ping is executed by pure local code
/// (no editor side effects); turn 2 streams the tool result back and expects
/// final assistant text. A passing report proves the Agent X inference path
/// (streaming + tool-call emission + tool-result round-trip), not just
/// provider reachability. Transport failures (`Err`) propagate as invoke
/// rejections, exactly like `octavius_ai_test`'s vault errors; provider-side
/// failures are reported per-step in the `Ok` report.
pub async fn octavius_ai_stream_probe(
    gateway: &AiGatewayState,
    provider_id: String,
    base_url: Option<String>,
    model: String,
) -> Result<ProbeReport, String> {
    let started = Instant::now();
    let latency_ms = || started.elapsed().as_millis() as u64;
    let fail = |steps: ProbeSteps, step: &str, fault: StreamFault| ProbeReport {
        ok: false,
        steps,
        latency_ms: latency_ms(),
        error_code: Some(fault.code),
        error_step: Some(step.to_string()),
        error_message: Some(fault.message),
        status: fault.status,
        retry_after_secs: fault.retry_after_secs,
    };
    let fail_code = |steps: ProbeSteps, step: &str, code: &str| {
        fail(
            steps,
            step,
            StreamFault::new(code, code.to_owned(), None, None),
        )
    };
    if model.trim().is_empty() {
        return Err("AI_MODEL_REQUIRED".into());
    }
    let endpoint = resolve_endpoint(&provider_id, base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&provider_id)?;
    let cancel = Arc::new(AtomicBool::new(false));

    // TURN 1: one-tool streaming request → expect ping_tool + done(tool_calls).
    let steps = empty_steps();
    let turn1 = LlmRequest {
        provider_id: provider_id.clone(),
        model: model.clone(),
        base_url: base_url.clone(),
        messages: vec![
            serde_json::json!({"role": "user", "content": "Call ping_tool once with {\"v\": 1}."}),
        ],
        tools: Some(ping_tool_schema()),
        headers: None,
        max_tokens: Some(128),
        temperature: Some(0.0),
        stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    };
    validate_request(&turn1)?;
    let sid1 = uuid::Uuid::new_v4().to_string();
    // The probe is TWO full provider round-trips executed inside the webview's
    // `prepareStep`, before the user's own request is even sent — and nothing
    // on the JS side bounds it. It is therefore the most likely place for a
    // query to sit in "Thinking…" with zero output. These lines are what make
    // that measurable instead of a guess.
    ai_trace(
        "probe-start",
        format!(
            "provider={provider_id} model={model} base={} turn1_tools=1 max_tokens=128 temp=0.0",
            base_url.as_deref().unwrap_or("(preset default)")
        ),
    );
    let turn1_at = Instant::now();
    let mut events1 = Vec::new();
    stream_into_sink(&turn1, &endpoint, &secret, &cancel, &sid1, &mut |event| {
        events1.push(event);
    })
    .await?;
    ai_trace(
        "probe-turn1-end",
        format!(
            "elapsed_ms={} events={}",
            turn1_at.elapsed().as_millis(),
            events1.len()
        ),
    );
    if let Some(fault) = first_transport_error(&events1) {
        ai_trace(
            "probe-turn1-transport-error",
            format!("code={} status={:?} msg={}", fault.code, fault.status, fault.message),
        );
        return Ok(fail(steps, "stream", fault));
    }
    let mut steps = steps;
    steps.stream = true;
    let (call_id, args) = match find_ping_call(&events1) {
        Some(call) => call,
        None => {
            // Streamed fine but never emitted the tool call: the model has no
            // function-calling ability. This verdict IS cached by the caller.
            ai_trace(
                "probe-turn1-no-tool-call",
                "the provider streamed but produced no tool call; model is tool-less",
            );
            return Ok(fail_code(steps, "tool_call", "AI_EMPTY_RESPONSE"));
        }
    };
    steps.tool_call = true;

    // TOOL EXEC: pure local ping — no gateway/editor/browser/media access.
    let result = match execute_ping(&args) {
        Ok(result) => result,
        Err(code) => return Ok(fail_code(steps, "tool_exec", &code)),
    };
    steps.tool_exec = true;

    // TURN 2: tool result back → expect final assistant text + done.
    let turn2 = LlmRequest {
        provider_id: provider_id.clone(),
        model: model.clone(),
        base_url: base_url.clone(),
        messages: turn2_messages(&call_id, &args, &result),
        tools: None,
        headers: None,
        max_tokens: Some(64),
        temperature: Some(0.0),
        stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    };
    validate_request(&turn2)?;
    let sid2 = uuid::Uuid::new_v4().to_string();
    let turn2_at = Instant::now();
    let mut events2 = Vec::new();
    stream_into_sink(&turn2, &endpoint, &secret, &cancel, &sid2, &mut |event| {
        events2.push(event);
    })
    .await?;
    ai_trace(
        "probe-turn2-end",
        format!(
            "elapsed_ms={} events={} total_ms={}",
            turn2_at.elapsed().as_millis(),
            events2.len(),
            latency_ms()
        ),
    );
    if let Some(fault) = first_transport_error(&events2) {
        return Ok(fail(steps, "round_trip", fault));
    }
    steps.round_trip = true;
    let saw_text = events2.iter().any(|event| match event {
        GatewayEvent::TextDelta { delta } => !delta.trim().is_empty(),
        _ => false,
    });
    if !saw_text {
        return Ok(fail_code(steps, "final_text", "AI_EMPTY_RESPONSE"));
    }
    steps.final_text = true;
    ai_trace(
        "probe-end",
        format!(
            "ok=true total_ms={} (this cost the user's first visible token)",
            latency_ms()
        ),
    );
    Ok(ProbeReport {
        ok: true,
        steps,
        latency_ms: latency_ms(),
        error_code: None,
        error_step: None,
        error_message: None,
        status: None,
        retry_after_secs: None,
    })
}

/// Test-only: mutex type must be constructible without Tauri.
#[allow(dead_code)]
fn _state_is_default() {
    let _ = Mutex::new(HashMap::<String, Arc<AtomicBool>>::new());
}

#[cfg(test)]
mod probe_tests {
    use super::*;

    fn ping_delta(index: u32, id: Option<&str>, name: Option<&str>, args: &str) -> GatewayEvent {
        GatewayEvent::ToolCallDelta {
            index,
            id: id.map(str::to_owned),
            name: name.map(str::to_owned),
            arguments: args.to_string(),
        }
    }

    #[test]
    fn split_ping_args_assemble_and_require_done_tool_calls() {
        let events = vec![
            ping_delta(0, Some("call_9"), Some("ping_tool"), "{\"v\":"),
            ping_delta(0, None, None, "1}"),
            GatewayEvent::Usage {
                input_tokens: 40,
                output_tokens: 5,
            },
            GatewayEvent::Done {
                finish_reason: "tool_calls".into(),
            },
        ];
        assert_eq!(
            find_ping_call(&events),
            Some(("call_9".to_string(), "{\"v\":1}".to_string()))
        );
    }

    #[test]
    fn missing_call_or_wrong_terminal_is_a_mismatch() {
        // Tool call but terminal reason is stop: provider broke the contract.
        let events = vec![
            ping_delta(0, Some("c1"), Some("ping_tool"), "{}"),
            GatewayEvent::Done {
                finish_reason: "stop".into(),
            },
        ];
        assert_eq!(find_ping_call(&events), None);
        // Right terminal but a different tool: not our ping.
        let events = vec![
            ping_delta(0, Some("c2"), Some("other_tool"), "{}"),
            GatewayEvent::Done {
                finish_reason: "tool_calls".into(),
            },
        ];
        assert_eq!(find_ping_call(&events), None);
        // No events at all.
        assert_eq!(find_ping_call(&[]), None);
    }

    #[test]
    fn missing_id_is_synthesized_deterministically() {
        let events = vec![
            ping_delta(2, None, Some("ping_tool"), "{\"v\":1}"),
            GatewayEvent::Done {
                finish_reason: "tool_calls".into(),
            },
        ];
        assert_eq!(
            find_ping_call(&events),
            Some(("probe-call-2".to_string(), "{\"v\":1}".to_string()))
        );
    }

    #[test]
    fn ping_exec_echoes_v_with_pong_and_rejects_non_json() {
        let ok = execute_ping("{\"v\": 1}").expect("valid args");
        assert_eq!(ok.get("pong"), Some(&serde_json::Value::Bool(true)));
        assert!(execute_ping("not-json").is_err());
    }

    #[test]
    fn turn2_links_result_to_observed_call_id() {
        let result = serde_json::json!({ "v": 1.0, "pong": true });
        let messages = turn2_messages("call_9", "{\"v\":1}", &result);
        assert_eq!(messages.len(), 3);
        let assistant = &messages[1];
        assert_eq!(
            assistant
                .get("tool_calls")
                .and_then(|calls| calls.as_array())
                .and_then(|calls| calls.first())
                .and_then(|call| call.get("id"))
                .and_then(|id| id.as_str()),
            Some("call_9")
        );
        assert_eq!(
            messages[2].get("tool_call_id").and_then(|id| id.as_str()),
            Some("call_9")
        );
    }

    #[test]
    fn error_code_prefix_is_extracted() {
        assert_eq!(error_code_of("AI_RATELIMIT: slow down"), "AI_RATELIMIT");
        assert_eq!(error_code_of("ACTION_TIMEOUT"), "ACTION_TIMEOUT");
    }

    #[test]
    fn first_transport_error_carries_code_status_and_retry() {
        let events = vec![crate::ai::streaming::fault_event(
            "AI_RATELIMIT",
            "Provider error (HTTP 429): slow down".into(),
            Some(429),
            Some(38),
        )];
        let fault = first_transport_error(&events).expect("fault");
        assert_eq!(fault.code, "AI_RATELIMIT");
        assert_eq!(fault.status, Some(429));
        assert_eq!(fault.retry_after_secs, Some(38));
        assert!(fault.message.contains("429"));
        // Serialized event keeps all three fields for the UI contract.
        let value = serde_json::to_value(fault.event()).expect("json");
        assert_eq!(value.get("type").and_then(|t| t.as_str()), Some("error"));
        assert_eq!(value.get("code").and_then(|c| c.as_str()), Some("AI_RATELIMIT"));
        assert_eq!(value.get("status").and_then(|s| s.as_u64()), Some(429));
        assert_eq!(
            value.get("retry_after_secs").and_then(|r| r.as_u64()),
            Some(38)
        );
    }

    #[test]
    fn first_transport_error_falls_back_to_message_prefix() {
        let events = vec![GatewayEvent::Error {
            message: "AI_AUTH: bad key".into(),
            code: None,
            status: None,
            retry_after_secs: None,
        }];
        let fault = first_transport_error(&events).expect("fault");
        assert_eq!(fault.code, "AI_AUTH");
        assert_eq!(fault.status, None);
    }

    #[test]
    fn pre_registration_cancel_is_parked_then_consumed() {
        use std::sync::Arc;
        use std::sync::atomic::AtomicBool;
        let gateway = AiGatewayState::default();
        // Cancel before any stream exists: parked (true = WILL take effect).
        assert_eq!(
            octavius_ai_cancel(&gateway, "stream-1".to_string()),
            Ok(true)
        );
        assert!(gateway.pending_cancels.lock().contains_key("stream-1"));
        // Stream start consumes the parked cancel.
        let cancel = Arc::new(AtomicBool::new(false));
        if gateway
            .pending_cancels
            .lock()
            .remove("stream-1")
            .is_some()
        {
            cancel.store(true, Ordering::Relaxed);
        }
        assert!(cancel.load(Ordering::Relaxed));
        assert!(!gateway.pending_cancels.lock().contains_key("stream-1"));
        // Empty id never parks.
        assert_eq!(octavius_ai_cancel(&gateway, "  ".to_string()), Ok(false));
        assert!(gateway.pending_cancels.lock().is_empty());
    }
}

#[cfg(test)]
mod retry_tests {
    use super::*;

    #[test]
    fn retry_after_header_parses_seconds_only() {
        assert_eq!(parse_retry_after_secs(Some("120")), Some(120));
        assert_eq!(parse_retry_after_secs(Some("  5 ")), Some(5));
        assert_eq!(parse_retry_after_secs(Some("0")), Some(0));
        assert_eq!(parse_retry_after_secs(None), None);
        // HTTP dates and garbage fall back to backoff, never a huge sleep.
        assert_eq!(parse_retry_after_secs(Some("Wed, 21 Oct 2015 07:28:00 GMT")), None);
        assert_eq!(parse_retry_after_secs(Some("soon")), None);
    }

    #[test]
    fn rate_limit_retries_twice_then_gives_up() {
        assert_eq!(
            retry_decision(Some(429), false, 0, None),
            Some(Duration::from_secs(1))
        );
        assert_eq!(
            retry_decision(Some(429), false, 1, None),
            Some(Duration::from_secs(2))
        );
        assert_eq!(retry_decision(Some(429), false, 2, None), None);
    }

    #[test]
    fn rate_limit_honors_retry_after_with_a_cap() {
        assert_eq!(
            retry_decision(Some(429), false, 0, Some(30)),
            Some(Duration::from_secs(30))
        );
        // A hostile 1-hour Retry-After must not pin the command.
        assert_eq!(
            retry_decision(Some(429), false, 0, Some(3600)),
            Some(Duration::from_secs(60))
        );
    }

    #[test]
    fn gateway_errors_and_network_get_one_retry() {
        for status in [Some(502), Some(503), Some(529), None] {
            assert_eq!(
                retry_decision(status, false, 0, None),
                Some(Duration::from_secs(1)),
                "status={status:?} should retry once"
            );
            assert_eq!(retry_decision(status, false, 1, None), None);
        }
    }

    #[test]
    fn client_errors_never_retry() {
        for status in [Some(400), Some(401), Some(403), Some(404), Some(500)] {
            assert_eq!(retry_decision(status, false, 0, None), None);
        }
    }

    #[test]
    fn post_stream_timeout_never_retries() {
        // The stream-safe rule: once ANY semantic content flowed, re-issuing
        // could execute an editor tool twice. Even a 429 must surface.
        for status in [Some(429), Some(503), None] {
            assert_eq!(retry_decision(status, true, 0, None), None);
        }
    }
}

#[cfg(test)]
mod request_size_tests {
    use super::*;

    fn request_with_tools(tools_json: &str) -> LlmRequest {
        LlmRequest {
            provider_id: "openai".into(),
            model: "gpt-x".into(),
            base_url: None,
            messages: vec![serde_json::json!({"role": "user", "content": "hi"})],
            tools: Some(serde_json::from_str(tools_json).unwrap()),
            headers: None,
            max_tokens: None,
            temperature: None,
            stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    }
    }

    #[test]
    fn stream_options_follow_provider_capabilities() {
        let base = LlmRequest {
            provider_id: "openai".into(),
            model: "gpt-x".into(),
            base_url: None,
            messages: vec![],
            tools: None,
            headers: None,
            max_tokens: None,
            temperature: None,
            stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    };
        // Non-streaming bodies never carry stream_options.
        assert!(chat_body(&base, false).get("stream_options").is_none());
        // Verified OpenAI-compatible surfaces may request usage on streams…
        assert!(chat_body(&base, true).get("stream_options").is_some());
        // …while unverified ones omit it: usage is optional, compatibility
        // is not. Same body shape otherwise.
        for provider in ["ollama", "anthropic", "google", "custom", "nope"] {
            let request = LlmRequest {
                provider_id: provider.into(),
                ..base.clone()
            };
            // `..base.clone()` needs Clone on LlmRequest — see derive below.
            let body = chat_body(&request, true);
            assert!(
                body.get("stream_options").is_none(),
                "{provider} must not receive stream_options"
            );
            assert_eq!(body.get("stream"), Some(&serde_json::Value::Bool(true)));
        }
    }

    #[test]
    fn oversized_tool_payloads_are_rejected_with_byte_breakdown() {
        // ~9 MiB of tools with a tiny message: the old messages-only guard
        // would have let this through to the provider.
        let big_arg = "x".repeat(9 * 1024 * 1024);
        let request = LlmRequest {
            provider_id: "openai".into(),
            model: "gpt-x".into(),
            base_url: None,
            messages: vec![serde_json::json!({"role": "user", "content": "hi"})],
            tools: Some(serde_json::json!([{
                "type": "function",
                "function": {
                    "name": "big_tool",
                    "parameters": { "blob": big_arg },
                },
            }])),
            headers: None,
            max_tokens: None,
            temperature: None,
            stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    };
        let err = validate_request(&request).unwrap_err();
        assert!(err.starts_with("AI_REQUEST_TOO_LARGE"), "{err}");
        assert!(err.contains("tools_bytes="), "{err}");
        assert!(err.contains("messages_bytes="), "{err}");
    }

    #[test]
    fn normal_requests_pass_with_tools() {
        let request = request_with_tools(
            r#"[{"type":"function","function":{"name":"ping_tool","parameters":{"type":"object"}}}]"#,
        );
        assert!(validate_request(&request).is_ok());
    }

    #[test]
    fn empty_model_or_messages_still_rejected() {
        let mut request = request_with_tools("[]");
        request.model = "  ".into();
        assert_eq!(
            validate_request(&request).unwrap_err(),
            "AI_MODEL_REQUIRED"
        );
        request.model = "gpt-x".into();
        request.messages = vec![];
        assert_eq!(
            validate_request(&request).unwrap_err(),
            "AI_MESSAGES_REQUIRED"
        );
    }
}
