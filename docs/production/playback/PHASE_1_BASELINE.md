# Phase 1 — Baseline Measurement (NOT STARTED / BLOCKED)

**No measurements have been collected. No estimated or fabricated numbers appear in this document.**

## Test media verified (ffprobe, not playback)

`C:\Users\jishu\Downloads\vd6s.net The Real 4K HDR 60FPS Dolby Vision (4K Video ULTRA HD)_1080p60 HDR.mp4`

| Property | Value |
|---|---|
| Container size | 429,404,151 bytes (409.5 MB) |
| Codec | AV1 |
| Resolution | 1920×1080 |
| Frame rate | 60000/1001 ≈ 59.94 fps |
| Frames | 39,729 |
| Duration | 662.88 s |

This matches the plan's "400 MB, 60 FPS MP4". Note the codec is AV1, not H.264; record this in every comparison.

## Instrumented commands (verified in source)

- `octavius_preview_perf_snapshot` (`commands/preview.rs:683`) — returns the performance report plus the new nested `frame_latency_stats` object.
- `octavius_perf_snapshot` (`commands/system.rs`) — returns flat numeric keys including `frame.decode_to_eval.*`, `frame.composite.*`, `frame.ring_wait.*`, `frame.gate.*`, `frame.gate_age.*`, `frame.ipc_copy.*`, `frame.ipc_send.*`, `frame.presented/dropped/held`, `frame.decision.*`.
- `octavius_preview_perf_export` (`commands/preview.rs:692`) — writes a JSON report to `<app_data>/perf-reports/`; use one file per run.
- `octavius_resource_telemetry_start/stop/summary/export` (`commands/system.rs`) — memory/CPU/GPU telemetry.

## Operator capture procedure (to execute after environment recovery)

1. Install libclang per `ENVIRONMENT_RECOVERY.md`; free memory; build the full default-feature shell.
2. Launch `octavius-tauri-shell.exe` from the newly built target directory.
3. Open a project; import the verified MP4; place the clip on the timeline.
4. Start `octavius_resource_telemetry_start`.
5. Start playback; record 30 seconds of the real UI with a native screen recorder (OBS/ffmpeg gdigrab).
6. Poll `octavius_preview_perf_snapshot` at 1 Hz (30 samples) and save each response; also poll `octavius_perf_snapshot` for the flat `frame.*` keys.
7. Call `octavius_preview_perf_export` with a unique file name at the end.
8. Stop telemetry and export its summary.
9. Correlate the recording with: `frame.decision.*` histogram, composite/ring/gate/IPC p50/p95/p99, presented/dropped/held, max A/V drift, peak memory.
10. Identify the dominant branch: composition/readback, ring wait, deadline rejection, `!matches_expected`, missing expected composition, IPC, decoder starvation, or A/V reconciliation.

Invoke via the WebView2 DevTools console using the Tauri bridge (`window.__TAURI_INTERNALS__.invoke("octavius_preview_perf_snapshot")`), or via an operator script that drives the same bridge. No Playwright.

## Blockers

See `ENVIRONMENT_RECOVERY.md`: libclang missing (stale env var), zero free memory during test builds, and no native GUI capture harness in this session. Until resolved, Phase 2–6 stay unauthorized.
