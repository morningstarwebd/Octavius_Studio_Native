use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use crate::ai::credentials::AiGatewayState;
use crate::ai::providers::resolve_endpoint;
use crate::ai::security::redact_secrets;
use super::types::{ConnectionTest, LlmRequest, PreStreamOutcome, StreamFault};
use super::http::{categorize, chat_body, error_message, http_client, parse_retry_after_secs, retry_decision, send_with_retry, validate_request};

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

