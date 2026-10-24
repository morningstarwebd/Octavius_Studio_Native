use std::time::Duration;
use crate::ai::credentials::AiGatewayState;
use crate::ai::providers::resolve_endpoint;
use crate::ai::security::redact_secrets;
use super::types::{LlmRequest, LlmResponse, LlmUsage};
use super::http::{categorize, chat_body, error_message, http_client, send_with_retry, validate_request};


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