use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;
use crate::ai::providers::{capabilities_for, ResolvedEndpoint};
use crate::ai::security::{redact_secrets, MAX_BODY_BYTES};
use super::types::{LlmRequest, PreStreamOutcome, StreamFault};

/// Headers a caller may add. Auth/identity framing is always gateway-owned.
fn extra_headers_allowed(name: &str) -> bool {
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "authorization" | "proxy-authorization" | "cookie" | "host" | "content-length"
    )
}


pub(crate) use crate::ai::trace::{ai_debug_log, ai_trace};

pub(crate) fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("Octavius-AIGateway/1.0")
        .build()
        .map_err(|error| redact_secrets(&error.to_string()))
}

pub(crate) fn validate_request(request: &LlmRequest) -> Result<(), String> {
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

pub(crate) fn chat_body(request: &LlmRequest, stream: bool) -> serde_json::Value {
    let mut body = serde_json::json!({
        "model": request.model,
        "messages": request.messages,
        "stream": stream,
    });
    if let Some(tools) = &request.tools {
        body["tools"] = tools.clone();
    }
    if let Some(tool_choice) = &request.tool_choice {
        body["tool_choice"] = tool_choice.clone();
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

pub(crate) fn categorize(status: u16, _message: &str) -> (bool, String, bool) {
    match status {
        401 | 403 => (false, "auth".into(), false),
        404 => (false, "model".into(), false),
        429 => (true, "ratelimit".into(), true),
        // P2-14: a provider outage (502/503/529) is NOT a rate limit — the
        // frontend contract forbids presenting it as a cooldown retry.
        // Still retryable (retry_decision governs the actual policy).
        502 | 503 | 529 => (true, "provider".into(), true),
        _ => (false, "provider".into(), false),
    }
}

pub(crate) fn error_message(status: u16, body: &str) -> String {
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
pub(crate) fn retry_decision(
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
pub(crate) fn parse_retry_after_secs(header: Option<&str>) -> Option<u64> {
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
pub(crate) async fn send_with_retry(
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



/// Stream pre-flight with status-aware retry: send, bounded first-byte wait,
/// and status check. Cancel-cooperative throughout; the 60s first-byte
/// budget stays TOTAL (not per attempt) to match previous behavior. Timeouts
/// consult the timeout policy once; 429/502/503/529 consult theirs; anything
/// already answered with an error event before returns terminal immediately.
pub(crate) async fn post_pre_stream(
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

