//! Domain module: system.rs

use crate::*;
use super::super::*;

// ---------------------------------------------------------------------------

/// Liveness check. No engine involvement. Also marks the startup probe's
/// `IpcReady` stage: a answered ping proves process ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ window ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ WebView ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ IPC.
#[tauri::command]
pub(crate) fn octavius_ping() -> String {
    startup_probe::mark_global(startup_probe::Stage::IpcReady);
    "octavius-ok".to_string()
}

/// Versions so the manual test can confirm which engine is wired.
#[tauri::command]
pub(crate) fn octavius_versions() -> Versions {
    Versions {
        shell: env!("CARGO_PKG_VERSION").to_string(),
        protocol: ner_protocol::PROTOCOL_VERSION.to_string(),
        profile: native_build_profile(),
    }
}

/// Runtime status shaped like `use-native-runtime.ts` `RuntimeState` so a
/// future one-line UI opt-in can reuse it. Currently informational: connected +
/// protocol "1.0" (same compat rule as the web detector).
#[tauri::command]
pub(crate) fn octavius_runtime_status() -> RuntimeStatus {
    RuntimeStatus {
        connection: "connected".to_string(),
        compatibility: if ner_protocol::PROTOCOL_VERSION == "1.0" {
            "compatible".to_string()
        } else {
            "incompatible".to_string()
        },
        runtime_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: ner_protocol::PROTOCOL_VERSION.to_string(),
    }
}

/// The WHOLE-SYSTEM telemetry, kept separate from the application report.
///
/// Application counters cannot see the rest of the machine. "Is VS Code
/// stealing the CPU?" is a system question, so it gets system telemetry:
/// total/available RAM, commit, this process's own usage, the heaviest
/// processes by working set, and the GPU's VRAM.
#[tauri::command]
pub(crate) async fn octavius_system_telemetry() -> Result<serde_json::Value, String> {
    serde_json::to_value(preview_perf::capture_system_telemetry())
        .map_err(|e| format!("cannot serialise the system telemetry: {e}"))
}

/// (33_333ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Âµs at 30fps).
///
/// It also carries `preview.achieved_fps_milli` (what the renderer actually
/// produced, over a rolling window) and the raster-vs-delivered pixel counts
/// (`render.raster.pixels` vs `render.output.pixels`) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the two numbers that
/// turn "the preview is only 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360, why is it slow" into a measurement.
///
/// The gauges are what separate "renderer is slow" from "renderer is parked":
/// `transport.playing = 0` with `content.duration_ms = 0` means the native
/// store holds no timeline (pressing Play then insta-pauses at the boundary),
/// while `playing = 1` with a stalled `scheduler.desired_frame` means the
/// clock stopped publishing.
#[tauri::command]
pub(crate) fn octavius_perf_snapshot(state: State<'_, AppState>) -> std::collections::HashMap<String, u64> {
    /// Saturating float-millis ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ u64 for the gauge map (negative clamps to 0,
    /// huge values saturate instead of wrapping).
    fn millis_rounded(ms: f64) -> u64 {
        ms.max(0.0).round() as u64
    }
    let transport = state.playback.lock().transport;
    let preview = *state.preview.lock();
    let gauges: [(&str, u64); 11] = [
        ("transport.playing", u64::from(transport.playing)),
        ("transport.sequence", transport.sequence),
        (
            "transport.playhead_ms",
            millis_rounded(transport.playhead_ms),
        ),
        (
            "transport.anchor_playhead_ms",
            millis_rounded(transport.anchor_playhead_ms),
        ),
        (
            "content.duration_ms",
            millis_rounded(content_upper_ms(state.inner())),
        ),
        ("preview.enabled", u64::from(preview.enabled)),
        ("preview.width", u64::from(preview.width)),
        ("preview.height", u64::from(preview.height)),
        (
            "scheduler.desired_frame",
            state.preview_scheduler.desired_index().unwrap_or(u64::MAX),
        ),
        // Rolling achieved rate. Read here (not derived from a monotonic
        // counter) so it reflects the window that just elapsed.
        (
            "preview.achieved_fps_milli",
            state.perf.achieved_fps_milli(),
        ),
        // The frame budget the renderer is pacing against, so a verdict needs
        // no arithmetic at the call site.
        (
            "preview.frame_budget_us",
            preview_pipeline::frame_deadline(select_fps(&state.store.lock().project)).as_micros()
                as u64,
        ),
    ];
    state
        .perf
        .last_us
        .lock()
        .iter()
        .map(|(k, v)| ((*k).to_string(), *v))
        .chain(
            state
                .perf
                .counts
                .lock()
                .iter()
                .map(|(k, v)| ((*k).to_string(), *v)),
        )
        .chain(state.perf.percentile_samples())
        .chain(decode_stall_totals(&state))
        .chain(gauges.iter().map(|(k, v)| ((*k).to_string(), *v)))
        .chain(
            [
                ("ring.published", state.preview_delivery.published_count()),
                ("ring.dropped", state.preview_delivery.dropped_count()),
                ("ring.ready", state.preview_delivery.ready_len() as u64),
            ]
            .iter()
            .map(|(k, v)| ((*k).to_string(), *v)),
        )
        // Diagnostic execution-chain counters. Numeric only, so the existing
        // `HashMap<String, u64>` IPC contract is unchanged. Non-numeric fields
        // (worker state name, last error, bounded event history) come from
        // `octavius_preview_diag`.
        .chain(
            preview_diag::diag()
                .numeric()
                .into_iter()
                .map(|(k, v)| (k, v)),
        )
        .collect()
}

