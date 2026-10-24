use std::collections::HashMap;
use std::sync::{atomic::AtomicBool, Arc};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use crate::ai::credentials::AiGatewayState;
use crate::ai::providers::{capabilities_for, resolve_endpoint};
use crate::ai::streaming::GatewayEvent;
use crate::ai::trace::ai_trace;
use super::types::{LlmRequest, ProbeReport, ProbeSteps, StreamFault};
use super::http::validate_request;
use super::stream::octavius_ai_stream;
use super::stream_sink::stream_into_sink;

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
pub(crate) fn find_ping_call(events: &[GatewayEvent]) -> Option<(String, String)> {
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
pub(crate) fn execute_ping(args_json: &str) -> Result<serde_json::Value, String> {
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
pub(crate) fn turn2_messages(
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
pub(crate) fn error_code_of(message: &str) -> String {
    message
        .split(':')
        .next()
        .unwrap_or("AI_PROVIDER")
        .trim()
        .to_string()
}

pub(crate) fn first_transport_error(events: &[GatewayEvent]) -> Option<StreamFault> {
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

