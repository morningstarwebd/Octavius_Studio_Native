//! Translate capture telemetry into the evaluator's domain point for the
//! native motion generator. Unknown interaction strings are not clicks.

use ner_evaluation::recordly::{CursorInteraction, TelemetryPoint};

use crate::recording::types::CursorSample;

pub fn to_telemetry(samples: &[CursorSample]) -> Vec<TelemetryPoint> {
    samples
        .iter()
        .map(|sample| TelemetryPoint {
            time_ms: sample.time_ms,
            cx: sample.cx,
            cy: sample.cy,
            pressure: None,
            interaction: sample.interaction.as_deref().and_then(CursorInteraction::parse),
            cursor_type: None,
        })
        .collect()
}
