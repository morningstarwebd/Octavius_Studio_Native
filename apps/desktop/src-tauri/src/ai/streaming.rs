//! OpenAI-compatible SSE parsing → normalized [`GatewayEvent`]s.
//!
//! The gateway forwards *raw deltas*; the JS `RustGatewayLanguageModel`
//! adapter owns AI-SDK stream-part translation (SDK types live there).
//! No secret material is ever parsed out of here — deltas are still passed
//! through [`crate::ai::security::redact_secrets`] as defense in depth.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GatewayEvent {
    TextDelta {
        delta: String,
    },
    /// Reasoning/thinking deltas. These are NOT appended to the visible answer —
    /// they are forwarded so the UI can show live thinking AND so the gateway's
    /// token watchdog sees real progress. Reasoning-first models (R1/ling/…)
    /// otherwise emit nothing for minutes, which looked like a total hang.
    Reasoning {
        delta: String,
    },
    ToolCallDelta {
        index: u32,
        id: Option<String>,
        name: Option<String>,
        arguments: String,
    },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
    },
    Error {
        message: String,
        /// Stable `AI_*` code (e.g. `AI_RATELIMIT`, `AI_PROVIDER`). Always
        /// set by the gateway; defaults for forward-compat reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        /// Provider HTTP status when the fault came from an HTTP response.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
        /// Server `Retry-After` (seconds) when the provider sent one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_after_secs: Option<u64>,
    },
    Done {
        finish_reason: String,
    },
}

/// Structured error constructor: code travels alongside the message so the
/// UI renders `category` instead of regex-sniffing prose. Use
/// [`fault_event`] when HTTP status / retry metadata is known.
pub fn error_event(code: &str, message: String) -> GatewayEvent {
    GatewayEvent::Error {
        message,
        code: Some(code.to_owned()),
        status: None,
        retry_after_secs: None,
    }
}

/// Full-fidelity error constructor for faults with HTTP context.
pub fn fault_event(
    code: &str,
    message: String,
    status: Option<u16>,
    retry_after_secs: Option<u64>,
) -> GatewayEvent {
    GatewayEvent::Error {
        message,
        code: Some(code.to_owned()),
        status,
        retry_after_secs,
    }
}

/// Feed raw SSE bytes; returns complete `data:` payloads (without the prefix).
/// Handles `\n\n` / `\r\n\r\n` framing, `:comment` lines, multi-line `data:`,
/// and buffers partial frames across calls.
pub fn split_sse_frames(buffer: &mut String, bytes: &[u8]) -> Vec<String> {
    buffer.push_str(&String::from_utf8_lossy(bytes));
    let normalized = buffer.replace("\r\n", "\n");
    // Split into lines, keeping track of where the last COMPLETE event
    // (terminated by a blank line) ends. A trailing partial event stays buffered.
    let mut frames: Vec<String> = Vec::new();
    let mut data_lines: Vec<String> = Vec::new();
    let mut consumed_through = 0usize; // byte offset in `normalized`
    let mut offset = 0usize;
    for piece in normalized.split_inclusive('\n') {
        let line = piece.strip_suffix('\n').unwrap_or(piece);
        offset += piece.len();
        if line.is_empty() {
            if !data_lines.is_empty() {
                frames.push(data_lines.join("\n"));
                data_lines.clear();
            }
            consumed_through = offset;
        } else if let Some(payload) = line.strip_prefix("data:") {
            data_lines.push(payload.trim_start().to_owned());
        }
        // `:comment` and `event:` lines are intentionally ignored.
    }
    buffer.clear();
    buffer.push_str(&normalized[consumed_through..]);
    frames
}

/// Translate one `data:` payload into gateway events. Returns empty for
/// `[DONE]` and heartbeat noise.
pub fn sse_payload_to_events(payload: &str) -> Vec<GatewayEvent> {
    let trimmed = payload.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        return Vec::new();
    }
    let value: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(value) => value,
        Err(_) => return vec![error_event("AI_PROVIDER", "AI_STREAM_PARSE_ERROR".into())],
    };
    // Provider-level error object: {"error": {"message": ...}}.
    if let Some(message) = value
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
    {
        return vec![error_event(
            "AI_PROVIDER",
            crate::ai::security::redact_secrets(message),
        )];
    }
    let mut events = Vec::new();
    if let Some(choice) = value
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
    {
        // Structure-level dedup: `delta` and `message` are two shapes of the
        // SAME slot. If `delta` exists (non-null object) it wins and `message`
        // is ignored entirely; `message` is only used when `delta` is absent.
        // This is purely structural (presence of the object) — never string
        // matching, never provider sniffing.
        let delta: Option<&serde_json::Value> = match choice.get("delta") {
            Some(v) if v.is_object() => Some(v),
            _ => match choice.get("message") {
                Some(v) if v.is_object() => Some(v),
                _ => None,
            },
        };
        if let Some(delta) = delta {
            // Text: content string XOR content-array text blocks — one wins
            // (string first if non-empty, else array blocks), never both.
            // `content` cannot be both shapes at once; the string branch
            // returns without also scanning the array.
            let mut emitted_string_content = false;
            match delta.get("content") {
                Some(serde_json::Value::String(text)) if !text.is_empty() => {
                    events.push(GatewayEvent::TextDelta {
                        delta: crate::ai::security::redact_secrets(text),
                    });
                    emitted_string_content = true;
                }
                _ => {}
            }
            // Collect content-array blocks once so reasoning and text each
            // consult the same parsed view without double emission.
            let mut array_texts: Vec<&str> = Vec::new();
            let mut array_reasoning_texts: Vec<&str> = Vec::new();
            if !emitted_string_content {
                if let Some(blocks) = delta.get("content").and_then(|c| c.as_array()) {
                    for block in blocks {
                        let text = block
                            .get("text")
                            .and_then(|t| t.as_str())
                            .filter(|s| !s.is_empty());
                        let is_reasoning = block
                            .get("type")
                            .and_then(|t| t.as_str())
                            .is_some_and(|t| t.contains("reasoning") || t.contains("thinking"));
                        match (text, is_reasoning) {
                            (Some(reasoning), true) => array_reasoning_texts.push(reasoning),
                            (Some(answer), false) => array_texts.push(answer),
                            _ => {}
                        }
                    }
                }
            }
            for answer in array_texts {
                events.push(GatewayEvent::TextDelta {
                    delta: crate::ai::security::redact_secrets(answer),
                });
            }
            // Reasoning: EXACTLY ONE event per chunk by structural precedence:
            // reasoning_details[] (non-empty text found) → reasoning_content
            // (non-empty string) → reasoning (non-empty string) → content-array
            // reasoning blocks. First non-empty shape wins; the rest are
            // duplicate echoes of the same token and are dropped.
            let details_text: String = delta
                .get("reasoning_details")
                .and_then(|d| d.as_array())
                .map(|details| {
                    details
                        .iter()
                        .filter_map(|entry| {
                            ["text", "reasoning", "content", "summary"]
                                .into_iter()
                                .find_map(|key| entry.get(key).and_then(|v| v.as_str()))
                                .filter(|s| !s.is_empty())
                        })
                        .collect::<Vec<&str>>()
                        .concat()
                })
                .unwrap_or_default();
            if !details_text.is_empty() {
                events.push(GatewayEvent::Reasoning {
                    delta: crate::ai::security::redact_secrets(&details_text),
                });
            } else if let Some(text) = delta
                .get("reasoning_content")
                .and_then(|c| c.as_str())
                .filter(|s| !s.is_empty())
            {
                events.push(GatewayEvent::Reasoning {
                    delta: crate::ai::security::redact_secrets(text),
                });
            } else if let Some(text) = delta
                .get("reasoning")
                .and_then(|c| c.as_str())
                .filter(|s| !s.is_empty())
            {
                events.push(GatewayEvent::Reasoning {
                    delta: crate::ai::security::redact_secrets(text),
                });
            } else if !array_reasoning_texts.is_empty() {
                let combined = array_reasoning_texts.concat();
                if !combined.is_empty() {
                    events.push(GatewayEvent::Reasoning {
                        delta: crate::ai::security::redact_secrets(&combined),
                    });
                }
            }
            if let Some(calls) = delta.get("tool_calls").and_then(|c| c.as_array()) {
                for call in calls {
                    events.push(GatewayEvent::ToolCallDelta {
                        index: call.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as u32,
                        id: call.get("id").and_then(|i| i.as_str()).map(str::to_owned),
                        name: call
                            .get("function")
                            .and_then(|f| f.get("name"))
                            .and_then(|n| n.as_str())
                            .map(str::to_owned),
                        arguments: call
                            .get("function")
                            .and_then(|f| f.get("arguments"))
                            .and_then(|a| a.as_str())
                            .unwrap_or_default()
                            .to_owned(),
                    });
                }
            }
        }
        if let Some(reason) = choice.get("finish_reason").and_then(|r| r.as_str()) {
            if reason != "null" && !reason.is_empty() {
                // Usage may ride along on the final chunk when the request sets
                // stream_options.include_usage.
                if let Some(usage) = value.get("usage") {
                    let input = usage
                        .get("prompt_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let output = usage
                        .get("completion_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    events.push(GatewayEvent::Usage {
                        input_tokens: input,
                        output_tokens: output,
                    });
                }
                events.push(GatewayEvent::Done {
                    finish_reason: reason.to_owned(),
                });
            }
        }
    } else if let Some(usage) = value.get("usage") {
        // Some providers send usage as a standalone final event.
        let input = usage
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let output = usage
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        events.push(GatewayEvent::Usage {
            input_tokens: input,
            output_tokens: output,
        });
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(chunks: &[String]) -> Vec<GatewayEvent> {
        let mut buffer = String::new();
        let mut events = Vec::new();
        for chunk in chunks {
            for frame in split_sse_frames(&mut buffer, chunk.as_bytes()) {
                events.extend(sse_payload_to_events(&frame));
            }
        }
        events
    }

    fn strs(chunks: &[&str]) -> Vec<String> {
        chunks.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_text_deltas_across_split_chunks() {
        let events = feed(&strs(&[
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hel",
            "lo\"}}]}\n\n",
        ]));
        assert_eq!(
            events,
            vec![GatewayEvent::TextDelta {
                delta: "Hello".into()
            }]
        );
    }

    #[test]
    fn parses_tool_calls_with_split_arguments() {
        let first = serde_json::json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"trim_clip","arguments":"{\"clip\""}}]}}]}).to_string();
        let second = serde_json::json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"Id\":\"abc\"}"}}]}}]}).to_string();
        let third = serde_json::json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":120,"completion_tokens":30}}).to_string();
        let events = feed(&[
            format!("data: {first}\n\n"),
            format!("data: {second}\n\n"),
            format!("data: {third}\n\n"),
            "data: [DONE]\n\n".to_string(),
        ]);
        assert!(events.iter().any(
            |e| matches!(e, GatewayEvent::ToolCallDelta { name: Some(n), .. } if n == "trim_clip")
        ));
        assert!(events.contains(&GatewayEvent::Usage {
            input_tokens: 120,
            output_tokens: 30
        }));
        assert!(events.contains(&GatewayEvent::Done {
            finish_reason: "tool_calls".into()
        }));
    }

    /// `unmapped=1` in `stream-end` is this chunk, not a dropped tool call:
    /// OpenAI-shaped providers open every stream with a role-only preamble
    /// (`delta` carries just `role`, no content/tool calls/finish reason),
    /// which maps to zero gateway events by design. Pinned so a future
    /// `unmapped=1` is read as "preamble seen" unless the count grows.
    #[test]
    fn role_only_preamble_maps_to_no_events() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"role":"assistant"},"finish_reason":null}]}"#,
        );
        assert!(
            events.is_empty(),
            "role-only preamble must stay silent, got: {events:?}"
        );
        // A null finish reason alone is not terminal either.
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{},"finish_reason":null}]}"#,
        );
        assert!(
            events.is_empty(),
            "null finish_reason must not end the stream, got: {events:?}"
        );
    }

    #[test]
    fn maps_provider_errors_and_ignores_heartbeats() {
        let events = feed(&strs(&[
            ": heartbeat\n\n",
            "data: {\"error\":{\"message\":\"quota hit for sk-abcdefghijklmnop1234\"}}\n\n",
        ]));
        assert_eq!(events.len(), 1);
        match &events[0] {
            GatewayEvent::Error { message, .. } => {
                assert!(!message.contains("sk-abcdefghijklmnop1234"))
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn buffers_partial_frames_until_complete() {
        let mut buffer = String::new();
        let first = split_sse_frames(&mut buffer, b"data: {\"choices\":[");
        assert!(first.is_empty());
        assert!(!buffer.is_empty());
        let second = split_sse_frames(&mut buffer, b"{\"delta\":{\"content\":\"x\"}}]}\n\n");
        assert_eq!(second.len(), 1);
    }

    /// Regression lock for the "works in another client, silent here" hang:
    /// reasoning-first models emit `delta.reasoning` (OpenRouter) or
    /// `delta.reasoning_content` before any content. These used to map to
    /// NO events at all, so the UI showed an endless "Thinking…".
    #[test]
    fn reasoning_deltas_become_progress_events() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning":"Weighing the options…"}}]}"#,
        );
        assert_eq!(events.len(), 1);
        match &events[0] {
            GatewayEvent::Reasoning { delta } => assert_eq!(delta, "Weighing the options…"),
            other => panic!("expected reasoning, got {other:?}"),
        }

        // DeepSeek-style key, same treatment.
        let alt =
            sse_payload_to_events(r#"{"choices":[{"delta":{"reasoning_content":"thinking…"}}]}"#);
        assert!(matches!(alt.first(), Some(GatewayEvent::Reasoning { .. })));
    }

    #[test]
    fn reasoning_and_content_can_arrive_in_the_same_frame() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning":"step 1","content":"Answer"},"finish_reason":"stop"}]}"#,
        );
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::Reasoning { .. })));
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::TextDelta { delta } if delta == "Answer")));
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::Done { finish_reason } if finish_reason == "stop")));
    }

    /// OpenRouter streams thinking for newer reasoning models as
    /// `reasoning_details: [{type:"reasoning.text", text:"…"}]` with NO
    /// `reasoning` string. Structure-level dedup combines the entries of one
    /// chunk into EXACTLY ONE reasoning event (concatenated in order) so a
    /// multi-entry chunk never fans out into stutter downstream.
    #[test]
    fn reasoning_details_arrays_become_reasoning_events() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning_details":[{"type":"reasoning.text","text":"Weighing","index":0},{"type":"reasoning.text","text":" options","index":1}]}}]}"#,
        );
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::Reasoning { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, vec!["Weighing options"]);
    }

    /// Some providers stream `content` as an array of blocks. A non-string
    /// shape used to be dropped silently — every text block is now kept, and
    /// reasoning-typed blocks route to reasoning.
    #[test]
    fn content_arrays_become_text_events() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"content":[{"type":"text","text":"Hello"},{"type":"reasoning.text","text":"hmm"}]}}]}"#,
        );
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::TextDelta { delta } if delta == "Hello")));
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::Reasoning { delta } if delta == "hmm")));
    }

    /// Chunks carrying `message` instead of `delta` (single-shot-shaped
    /// streaming frames) must produce the same events as delta chunks.
    #[test]
    fn message_objects_are_read_like_deltas() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"message":{"content":"Hi there"},"finish_reason":"stop"}]}"#,
        );
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::TextDelta { delta } if delta == "Hi there")));
        assert!(events
            .iter()
            .any(|e| matches!(e, GatewayEvent::Done { finish_reason } if finish_reason == "stop")));
    }

    /// (a) A chunk echoing one token in BOTH `delta` and `message` shapes is
    /// one token, not two: `delta` wins structurally, `message` is ignored.
    #[test]
    fn delta_wins_over_message_without_double_counting() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"content":"Hello"},"message":{"content":"Hello"}}]}"#,
        );
        let texts: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::TextDelta { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["Hello"]);
    }

    /// (b) One thinking token echoed as both `reasoning` and
    /// `reasoning_details[]` yields EXACTLY ONE reasoning event
    /// (`reasoning_details` wins by precedence).
    #[test]
    fn reasoning_string_and_details_echo_yields_single_event() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning":"X","reasoning_details":[{"type":"reasoning.text","text":"X"}]}}]}"#,
        );
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::Reasoning { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, vec!["X"]);
    }

    /// (c) Dedup is per-chunk structure only: legitimate repeats across two
    /// chunks ("to" then " to") are preserved as two events.
    #[test]
    fn repeated_text_across_chunks_is_preserved() {
        let first =
            sse_payload_to_events(r#"{"choices":[{"delta":{"content":"to"}}]}"#);
        let second =
            sse_payload_to_events(r#"{"choices":[{"delta":{"content":" to"}}]}"#);
        let mut texts: Vec<String> = Vec::new();
        for e in first.into_iter().chain(second) {
            if let GatewayEvent::TextDelta { delta } = e {
                texts.push(delta);
            }
        }
        assert_eq!(texts, vec!["to".to_string(), " to".to_string()]);
    }

    /// (d) A `reasoning_content`-only chunk yields exactly one reasoning event.
    #[test]
    fn reasoning_content_only_yields_single_event() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning_content":"thinking"}}]}"#,
        );
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::Reasoning { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, vec!["thinking"]);
    }

    /// (e) ALL THREE reasoning shapes echoed in one chunk still collapse to
    /// exactly one reasoning event. Precedence is structural
    /// (details → content → string), never string equality, so even distinct
    /// texts across the three shapes cannot fan out.
    #[test]
    fn all_three_reasoning_shapes_yield_one_event() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning":"A","reasoning_content":"B","reasoning_details":[{"type":"reasoning.text","text":"C"}]}}]}"#,
        );
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::Reasoning { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        // `reasoning_details` wins by precedence, everything else dropped.
        assert_eq!(deltas, vec!["C"]);
        assert_eq!(events.len(), 1, "only the reasoning event may fire");
    }

    /// (f) A reasoning token echoed across BOTH shapes of the same slot
    /// (`delta` and `message`) is one event: `delta` wins structurally.
    #[test]
    fn reasoning_echoed_in_delta_and_message_yields_one_event() {
        let events = sse_payload_to_events(
            r#"{"choices":[{"delta":{"reasoning":"X"},"message":{"reasoning":"X"}}]}"#,
        );
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::Reasoning { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, vec!["X"]);
    }

    /// (g) Dedup is structural and PER-CHUNK ONLY. Byte-identical text in two
    /// separate chunks is two legitimate tokens (streaming models repeat
    /// subwords all the time) and MUST survive. This pins that no
    /// content-history/last-delta dedup ever creeps in.
    #[test]
    fn byte_identical_repeats_across_chunks_are_preserved() {
        let first = sse_payload_to_events(r#"{"choices":[{"delta":{"content":"the"}}]}"#);
        let second = sse_payload_to_events(r#"{"choices":[{"delta":{"content":"the"}}]}"#);
        let mut texts: Vec<String> = Vec::new();
        for e in first.into_iter().chain(second) {
            if let GatewayEvent::TextDelta { delta } = e {
                texts.push(delta);
            }
        }
        assert_eq!(texts, vec!["the".to_string(), "the".to_string()]);
        // And byte-identical REASONING repeats survive too.
        let r1 = sse_payload_to_events(r#"{"choices":[{"delta":{"reasoning":"hmm"}}]}"#);
        let r2 = sse_payload_to_events(r#"{"choices":[{"delta":{"reasoning":"hmm"}}]}"#);
        let mut reasoning: Vec<String> = Vec::new();
        for e in r1.into_iter().chain(r2) {
            if let GatewayEvent::Reasoning { delta } = e {
                reasoning.push(delta);
            }
        }
        assert_eq!(reasoning, vec!["hmm".to_string(), "hmm".to_string()]);
    }

    /// (h) The dedup rules are invisible to a normal stream: a realistic
    /// multi-chunk answer produces exactly its own events, in order, with
    /// nothing merged, dropped, or reordered.
    #[test]
    fn normal_multi_chunk_stream_output_is_unchanged() {
        let events = feed(&[
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\n".to_string(),
            "data: {\"choices\":[{\"delta\":{\"content\":\"lo \"}}]}\n\n".to_string(),
            "data: {\"choices\":[{\"delta\":{\"content\":\"world\"}}]}\n\n".to_string(),
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":7,\"completion_tokens\":3}}\n\n"
                .to_string(),
            "data: [DONE]\n\n".to_string(),
        ]);
        let texts: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                GatewayEvent::TextDelta { delta } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["Hel", "lo ", "world"]);
        // Usage precedes Done on the terminal chunk, then [DONE] adds nothing.
        assert_eq!(
            events,
            vec![
                GatewayEvent::TextDelta {
                    delta: "Hel".into()
                },
                GatewayEvent::TextDelta {
                    delta: "lo ".into()
                },
                GatewayEvent::TextDelta {
                    delta: "world".into()
                },
                GatewayEvent::Usage {
                    input_tokens: 7,
                    output_tokens: 3
                },
                GatewayEvent::Done {
                    finish_reason: "stop".into()
                },
            ]
        );
    }
}
