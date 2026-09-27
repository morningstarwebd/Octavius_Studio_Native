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
use crate::ai::providers::resolve_endpoint;
use crate::ai::security::{redact_secrets, MAX_BODY_BYTES};
use crate::ai::streaming::{split_sse_frames, sse_payload_to_events, GatewayEvent};

/// Headers a caller may add. Auth/identity framing is always gateway-owned.
fn extra_headers_allowed(name: &str) -> bool {
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "authorization" | "proxy-authorization" | "cookie" | "host" | "content-length"
    )
}

#[derive(Debug, Deserialize)]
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
fn ai_debug_enabled() -> bool {
    std::env::var("OCTAVIUS_AI_DEBUG")
        .map(|v| v == "1")
        .unwrap_or(false)
}

fn ai_trace(event: &str, detail: String) {
    println!("[ai] {event}: {detail}");
}

fn ai_debug_log(label: &str, body: &str) {
    if !ai_debug_enabled() {
        return;
    }
    let head: String = body.chars().take(600).collect();
    println!("[ai-debug] {label}: {}", redact_secrets(&head));
}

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
    let size = serde_json::to_string(&request.messages)
        .map(|body| body.len())
        .unwrap_or(usize::MAX);
    if size > MAX_BODY_BYTES {
        return Err("AI_REQUEST_TOO_LARGE".into());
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
    if stream {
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
    let mut http = client
        .post(&endpoint.chat_url)
        .bearer_auth(secret.as_str())
        .json(&chat_body(&request, false))
        .timeout(Duration::from_secs(120));
    if let Some(headers) = &request.headers {
        for (name, value) in headers {
            http = http.header(name.as_str(), value.as_str());
        }
    }
    let response = http
        .send()
        .await
        .map_err(|error| redact_secrets(&error.to_string()))?;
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
    gateway
        .streams
        .lock()
        .insert(stream_id.clone(), cancel.clone());

    let mut send = |event: GatewayEvent| {
        if let GatewayEvent::Error { message } = &event {
            ai_trace("stream-error", message.clone());
        }
        let _ = on_event.send(event);
    };
    // `send` is a closure over `on_event`; keep the borrow usable below.
    let send = &mut send;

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
        ai_trace(
            "stream-start",
            format!(
                "model={} msgs={} tools={} stream_id={}",
                request.model,
                request.messages.len(),
                tool_count,
                stream_id
            ),
        );
        let mut http = client
            .post(&endpoint.chat_url)
            .bearer_auth(secret.as_str())
            .json(&body);
        if let Some(headers) = &request.headers {
            for (name, value) in headers {
                http = http.header(name.as_str(), value.as_str());
            }
        }
        // First-byte wait is bounded (free-tier queues stall here, before any
        // headers — the idle watchdog below cannot cover this window) and
        // cooperative with cancel: `send()` itself is not interruptible, so
        // poll it in short ticks and check the cancel flag between ticks.
        let mut send_fut = Box::pin(http.send());
        let first_byte_at = Instant::now();
        let response = loop {
            if cancel.load(Ordering::Relaxed) {
                send(GatewayEvent::Error {
                    message: "ACTION_CANCELLED".into(),
                });
                return Ok::<(), String>(());
            }
            if first_byte_at.elapsed() > Duration::from_secs(60) {
                send(GatewayEvent::Error {
                    message: "ACTION_TIMEOUT".into(),
                });
                return Ok::<(), String>(());
            }
            match tokio::time::timeout(Duration::from_millis(200), &mut send_fut).await {
                Ok(response) => {
                    break response.map_err(|error| redact_secrets(&error.to_string()))?
                }
                Err(_) => continue,
            }
        };
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let (_, category, _) = categorize(status.as_u16(), &body);
            ai_debug_log(
                "response-error",
                &format!("status={} body={}", status.as_u16(), body),
            );
            send(GatewayEvent::Error {
                message: format!(
                    "AI_{}: {}",
                    category.to_uppercase(),
                    error_message(status.as_u16(), &body)
                ),
            });
            return Ok::<(), String>(());
        }
        ai_debug_log("response-ok", &format!("status={}", status.as_u16()));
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
        // Set when a terminal event is emitted so the OUTER loop stops too.
        // Previously only the inner `for` broke, so after a finish_reason frame
        // the loop went straight back to `stream.next().await` and could block
        // on a socket the provider never closed.
        let mut terminal_sent = false;
        loop {
            if cancel.load(Ordering::Relaxed) {
                send(GatewayEvent::Error {
                    message: "ACTION_CANCELLED".into(),
                });
                break;
            }
            // Idle watchdog: a hung provider must not pin the task forever.
            // Two clocks — raw bytes (TCP alive) and tokens (real progress):
            // keep-alive comments must not defeat the timeout.
            if last_bytes.elapsed() > Duration::from_secs(120)
                || last_token.elapsed() > Duration::from_secs(120)
            {
                send(GatewayEvent::Error {
                    message: "ACTION_TIMEOUT".into(),
                });
                break;
            }
            // The watchdog above can only be evaluated BETWEEN chunks, so the
            // wait itself is bounded. Without this, a slow-but-open connection
            // blocked here forever and the 120s timeout never ran.
            let next = match tokio::time::timeout(Duration::from_secs(15), stream.next()).await {
                Ok(next) => next,
                Err(_) => {
                    send(GatewayEvent::Error {
                        message: "ACTION_TIMEOUT".into(),
                    });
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
                                GatewayEvent::TextDelta { .. } => "text",
                                GatewayEvent::Reasoning { .. } => "reasoning",
                                GatewayEvent::ToolCallDelta { .. } => "tool_call",
                                GatewayEvent::Usage { .. } => "usage",
                                GatewayEvent::Error { .. } => "error",
                                GatewayEvent::Done { .. } => "done",
                            };
                            send(event);
                            if terminal {
                                terminal_sent = true;
                                ai_trace(
                                    "stream-terminal",
                                    format!("kind={kind} event_no={event_total}"),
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
                    send(GatewayEvent::Error {
                        message: redact_secrets(&error.to_string()),
                    });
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
        ai_trace(
            "stream-end",
            format!(
                "events={} elapsed_ms={} saw_first={} terminal_sent={} unmapped={}",
                event_total,
                first_byte_at.elapsed().as_millis(),
                saw_first,
                terminal_sent,
                unmapped_frames
            ),
        );
        Ok::<(), String>(())
    };

    let outcome = run.await;
    gateway.streams.lock().remove(&stream_id);
    outcome?;
    Ok(stream_id)
}

pub fn octavius_ai_cancel(gateway: &AiGatewayState, stream_id: String) -> Result<bool, String> {
    match gateway.streams.lock().get(&stream_id) {
        Some(flag) => {
            flag.store(true, Ordering::Relaxed);
            Ok(true)
        }
        None => Ok(false),
    }
}

pub async fn octavius_ai_discover(
    gateway: &AiGatewayState,
    provider_id: String,
    base_url: Option<String>,
) -> Result<Vec<String>, String> {
    let endpoint = resolve_endpoint(&provider_id, base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&provider_id)?;
    let response = http_client()?
        .get(&endpoint.models_url)
        .bearer_auth(secret.as_str())
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|error| redact_secrets(&error.to_string()))?;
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
    };
    validate_request(&request)?;
    let endpoint = resolve_endpoint(&request.provider_id, request.base_url.as_deref())?;
    let secret = gateway.vault.lock().secret_for(&request.provider_id)?;
    let response = http_client()?
        .post(&endpoint.chat_url)
        .bearer_auth(secret.as_str())
        .json(&chat_body(&request, false))
        .timeout(Duration::from_secs(30))
        .send()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(_) => {
            return Ok(ConnectionTest {
                ok: false,
                category: "network".into(),
                message: Some("AI request failed — check network and provider status.".into()),
                rate_limited: false,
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
        });
    }
    let body = response.text().await.unwrap_or_default();
    let (ok, category, rate_limited) = categorize(status.as_u16(), &body);
    Ok(ConnectionTest {
        ok,
        category,
        message: Some(error_message(status.as_u16(), &body)),
        rate_limited,
    })
}

/// Test-only: mutex type must be constructible without Tauri.
#[allow(dead_code)]
fn _state_is_default() {
    let _ = Mutex::new(HashMap::<String, Arc<AtomicBool>>::new());
}
