use crate::ai::trace::ai_trace;
use super::types::LlmRequest;

#[allow(dead_code)]
#[derive(Debug, Default)]
pub(crate) struct StreamStats {
    pub event_total: u64,
    pub saw_first: bool,
    pub terminal_sent: bool,
    pub unmapped_frames: u64,
}

pub(crate) struct StreamEndContext<'a> {
    pub request: &'a LlmRequest,
    pub event_total: u64,
    pub terminal_sent: bool,
    pub saw_first: bool,
    pub unmapped_frames: u64,
    pub n_text: u64,
    pub n_reasoning: u64,
    pub n_tool: u64,
    pub n_usage: u64,
    pub usage_input: u64,
    pub usage_output: u64,
    pub first_byte_at: std::time::Instant,
    pub cancelled: bool,
}

pub(crate) fn record_stream_completion(ctx: StreamEndContext<'_>) -> StreamStats {
    // One line per stream, always on: a stall is otherwise invisible from
    // outside, and "0 events" vs "N events" is the single most useful
    // signal for telling a queue apart from a parse failure.
    //
    // `outcome` is the first thing to read when a run "hangs": it names
    // which loop branch ended the stream, so `idle-timeout` vs `chunk-
    // timeout` vs `cancelled` vs a clean `terminal` needs no other line.
    let outcome = if ctx.terminal_sent {
        "terminal"
    } else if ctx.cancelled {
        "cancelled"
    } else if ctx.event_total == 0 {
        "no-events"
    } else if ctx.unmapped_frames > 0 && ctx.n_text == 0 && ctx.n_tool == 0 {
        "unmapped-only"
    } else {
        "socket-closed"
    };

    ai_trace(
        "stream-end",
        format!(
            "run={} req={} gen={} outcome={} events={} text={} reasoning={} \
             tool_calls={} usage_frames={} tok_in={} tok_out={} \
             elapsed_ms={} saw_first={} terminal_sent={} unmapped={}",
            ctx.request.run_id.as_deref().unwrap_or("-"),
            ctx.request.request_id.as_deref().unwrap_or("-"),
            ctx.request.generation.map(|g| g.to_string()).unwrap_or_else(|| "-".into()),
            outcome,
            ctx.event_total,
            ctx.n_text,
            ctx.n_reasoning,
            ctx.n_tool,
            ctx.n_usage,
            ctx.usage_input,
            ctx.usage_output,
            ctx.first_byte_at.elapsed().as_millis(),
            ctx.saw_first,
            ctx.terminal_sent,
            ctx.unmapped_frames,
        ),
    );

    StreamStats {
        event_total: ctx.event_total,
        saw_first: ctx.saw_first,
        terminal_sent: ctx.terminal_sent,
        unmapped_frames: ctx.unmapped_frames,
    }
}
