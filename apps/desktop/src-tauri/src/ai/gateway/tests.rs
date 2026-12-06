use super::*;
use super::http::*;
use super::probe::*;
use crate::ai::credentials::AiGatewayState;
use crate::ai::streaming::GatewayEvent;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use parking_lot::Mutex;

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
        tool_choice: None,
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
        tool_choice: None,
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
    fn tool_choice_is_forwarded_to_provider_body() {
        // P0-4: clarification resume must force the intended tool at the
        // provider. Absent by default; forwarded verbatim when present.
        let mut request = request_with_tools("[]");
        assert!(chat_body(&request, true).get("tool_choice").is_none());
        request.tool_choice = Some(serde_json::json!({
            "type": "function",
            "function": { "name": "remove_silence" },
        }));
        let body = chat_body(&request, true);
        assert_eq!(
            body.get("tool_choice"),
            Some(&serde_json::json!({
                "type": "function",
                "function": { "name": "remove_silence" },
            }))
        );
    }

    #[test]
    fn categorize_only_429_is_ratelimit() {
        // P2-14: 502/503/529 are provider outages, never "rate limited" —
        // the frontend must not show a cooldown for an upstream failure.
        assert_eq!(categorize(429, "").1, "ratelimit");
        for status in [502u16, 503, 529] {
            let (retryable, category, _) = categorize(status, "");
            assert_eq!(category, "provider", "status {status} must not be ratelimit");
            assert!(retryable, "status {status} stays retryable");
        }
        assert_eq!(categorize(401, "").1, "auth");
        assert_eq!(categorize(404, "").1, "model");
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
        tool_choice: None,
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

