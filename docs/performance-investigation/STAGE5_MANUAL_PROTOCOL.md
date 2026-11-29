# Stage 5 — Manual desktop validation protocol

This protocol is for a **real Tauri desktop run**. No GUI automation harness and no Playwright are involved: a human drives the editor while telemetry is exported from the running app. All code paths referenced here already exist; this document only standardises how they are used.

## 0. What is measured and what is only scoped

| Metric | Source | Status |
|---|---|---|
| Process RAM / GPU memory | `octavius_system_telemetry`, `octavius_resource_telemetry_export` | Measured (OS/VRAM), clearly separated from the tracked-subsystem budget |
| Tracked subsystem bytes + tier | `global_resources` in `octavius_resource_telemetry_export` | Measured; 768 MiB is a tracked-budget ceiling, **not** a process-RAM cap |
| UI frame time p50/p95/p99 | `stage5Telemetry` rAF collector | Measured in the real WebView |
| Render queue depth / timing / frame age | `render_scheduler` in `octavius_resource_telemetry_summary/export` | Measured; frame age is production→publication, not request latency |
| Obsolete frames discarded | `render_scheduler.completed_obsolete_discarded` | Measured from the real stale/superseded paths |
| Audio underruns | `octavius_audio_session_stats` | Measured |
| Native command latency (queue + execution) | `stage5Telemetry` recording in `native-content-driver` | Measured for routed commands |
| Correlation anchor | `octavius_clock_anchor` + TS `performance.now()` | Measured; use it to align Rust `perf::now_ms()` with the WebView timeline |
| Stale frame presentation | `octavius_preview_diag` counters/events | Measured where the counter exists; no separate UI-visible stale counter |
| GPU driver queue depth/time | — | **Unavailable** in this build; do not report an estimate |

## 1. Setup

1. Build and launch the **packaged desktop app** (`pnpm --dir apps/editor-ui build:tauri` then run the produced binary). Do not use `next dev` in a browser: the collectors require the Tauri host.
2. Open DevTools on the editor window and confirm `window.__stage5Telemetry` exists.
3. Before every scenario run:
   ```js
   await window.__stage5Telemetry.captureClockAnchor();
   await window.__TAURI_INTERNALS__.invoke("octavius_resource_telemetry_start");
   ```
4. Keep the same clip/project for baseline and candidate runs. Recommended: the 11-minute 1080p60 clip used in the allocation audit, with at least one audio-bearing video clip.

## 2. Baseline capture

Run the identical five scenarios against the **pre-change build** (previous packaged binary or a clean worktree). Save each export with a `baseline-` prefix. Do not compare against subjective impressions.

## 3. Workload scenarios

| ID | Scenario | Reproducible steps | Duration |
|---|---|---|---|
| A | Six simultaneous controls during playback | Load project, press Play. Open six effect/audio controls (exposure, contrast, saturation, two audio params, one clip volume). Move all six continuously for the full window. | 3 min |
| B | Rapid scrub + analysis + meters | Pause. Open audio analysis, meter panel and per-track meters. Drag the playhead rapidly back and forth, including across clip boundaries. | 3 min |
| C | Full audio preparation + undo/redo/hydration | Play once to force full audio preparation. Then repeat: change a clip trim, Undo, Redo, paste, open/paste project. Audio must restart without underruns. | 20 cycles |
| D | Keyframe/Bezier editing during playback | Press Play. Open the curve editor. Continuously add/move keyframes and drag Bezier handles on at least two clips. | 5 min |
| E | Sustained mixed workload | Combine A–D: playback, several sliders, periodic scrubs, periodic keyframe edits, audio meters open. | 10 min |

## 4. Telemetry export (run at the END of each scenario)

```js
const report = await window.__stage5Telemetry.collectNativeTelemetry();
console.log(JSON.stringify(report, null, 2));
// Save the printed JSON as: <scenario>-<baseline|candidate>-<timestamp>.json
await window.__TAURI_INTERNALS__.invoke("octavius_resource_telemetry_stop");
```

The collector calls, in one pass: `octavius_resource_telemetry_summary`, `octavius_resource_telemetry_export`, `octavius_preview_diag`, `octavius_perf_snapshot`, `octavius_audio_session_stats`, `octavius_system_telemetry`.

Additional disk artifacts:
- Resource reports: `<app_data_dir>/resource-reports/resource-<perf-ms>.json` (path returned by `octavius_resource_telemetry_export`).
- Preview perf export: `octavius_preview_perf_export` writes `octavius-preview-perf-<generated_at_ms>.json`.
- Startup/panic log: `octavius-startup-<pid>.log` (contains panic payload + location, no stack trace).

## 5. Pass/fail gates (proposed — confirm against baseline)

| Gate | Pass condition |
|---|---|
| Stability | No crash, no freeze > 2 s, no allocation-failure abort in the run |
| UI frame time | p95 <= 33 ms and p99 <= 50 ms during A, B, D, E |
| Render queue | `render_scheduler.active_count <= 1`, `pending_count <= 8` throughout |
| Frame age | p95 of `frame_age_at_publish_us` <= 100 ms while playing |
| Obsolete work | `completed_obsolete_discarded` grows under edits; no growing `pending_count` after workload stops |
| Audio | `underruns == 0` during playback; audio continues after undo/redo/hydration |
| Tracked memory | `global_resources.subsystems.total_bytes < hard_ceiling_bytes (768 MiB)`; tier returns to Normal after idle |
| Recovery | After 60 s idle, tracked bytes return to within 10% of the pre-scenario value; UI p95 returns to baseline |
| Stale frames | `render-loop.stale-at-delivery` does not grow after the workload stops |

Any failure should be recorded with the exact scenario, timestamp and telemetry file — not silently attributed to WebView, the duplicate reducer, or the browser subsystem without evidence.

## 6. Recovery checks after each scenario

1. Stop all interaction, leave the project open and playing for 30 s.
2. Export telemetry again; compare tracked subsystem bytes and the pressure tier to the pre-scenario sample.
3. Confirm audio continuity (no underruns, no silence after undo/redo).
4. Confirm the preview canvas still shows the newest frame identity (generation/revision/sequence from the ORPV header).

## 7. Results template

| Metric | Baseline | Candidate | Unit | Source | Measured? | Notes |
|---|---|---|---|---|---|---|
| UI frame p50 / p95 / p99 |  |  | ms | stage5Telemetry | yes/no |  |
| Command queue p95 / exec p95 |  |  | ms | stage5Telemetry | yes/no |  |
| Render queue depth (max) |  |  | jobs | render_scheduler | yes/no |  |
| Render execution p95 |  |  | us | render_scheduler | yes/no |  |
| Frame age p95 |  |  | us | render_scheduler | yes/no |  |
| Obsolete frames discarded |  |  | count | render_scheduler | yes/no |  |
| Audio underruns |  |  | count | audio_session_stats | yes/no |  |
| Tracked subsystem bytes (peak) |  |  | MiB | global_resources | yes/no |  |
| Process RAM (peak) |  |  | MiB | system_telemetry | yes/no |  |
| GPU VRAM (peak) |  |  | MiB | system_telemetry | yes/no |  |
| GPU driver queue depth | — | — | — | unavailable | no | not instrumented |
| Stale-at-delivery events |  |  | count | preview_diag | yes/no |  |
| Crash / freeze / stale frame |  |  | — | logs + observation | yes/no |  |

Use `unavailable` rather than `0` or an estimate for any metric that was not actually collected.
