# Metrics dictionary

Every metric has a source and a caveat. Never report a number without both.

| Metric | Unit | Source | Meaning | Caveat |
|---|---|---|---|---|
| `intent_to_ui_ms` | ms | driver timestamps + DOM mutation | user action → visible result | CDP round trip included; report with trace-derived value too |
| `intent_to_native_ack_ms` | ms | native log timestamps | action → native response | only in Tauri lane |
| `time_to_ready_ms` | ms | media panel state | import → usable asset | define "usable" per sub-run and write it down |
| `seek_ms` | ms | in-page performance.now | frame-step/ruler seek cost | 40-seek prior mean 17 ms; GC noise |
| `long_task_ms` | ms | PerformanceObserver longtask | main-thread block >50 ms | prior 998/1014 ms near import/expansion; root cause unknown |
| `js_heap_used_mb` | MB | `Performance.getMetrics` | live JS heap | GC noise; prior session +125 MB is **not** a leak claim |
| `dom_nodes` | count | `Performance.getMetrics.Nodes` | DOM size | baseline prior 4,089 nodes |
| `layout_count` / `recalc_count` | count | CDP metrics | style/layout churn | delta, not absolute |
| `task_duration_ms` | ms | CDP metrics | cumulative main-thread task time | includes instrumentation overhead |
| `clip_count` | count | DOM `.clip` | visible timeline clips | loader drops `adjustment`/`colormatte` (web lane) |
| `track_count` | count | `[data-track-id]` | tracks rendered | no virtualization in source |
| `preview_frame_ms` | ms | presentation trace / native telemetry | frame delivery | native path only; web fallback has no frames |
| `dropped_frames` | count | presentation trace | missed frames | only if trace exposes it; else `not collected` |
| `effect_apply_ms` | ms | driver + native log | effect apply latency | includes bounded 1.5 s transition wait where relevant |
| `caption_render_ms` | ms | trace + store snapshot | 600/900 caption render cost | per-word maps dominate |
| `export_throughput` | fps / MB·s⁻¹ | export log + output file | bounded export speed | label debug/release and duration |
| `project_hash_chain` | SHA-256 | CK0–CK7 snapshots | integrity across edits/crash | change without logged edit = P0 |
| `animation_duration_ms` | ms | `Animation.getTiming()` | WAAPI timing | **never** derive from wall-clock CDP samples |
| `console_error_count` | count | console capture | errors per phase | classify Env vs defect by lane |

## Derived statistics

For every timing metric with n ≥ 5 samples report: n, min, p50, p95, p99, max, mean,
and the raw array path in `07_RAW/`. Do not report mean alone.

## Labels required on every row

`lane` (TAURI / WEBFALLBACK) · `build` (debug/release/web artifact) · `Defender` state ·
`run_id` · `date` · `machine` · `instrumentation on/off`.

## Forbidden

- Converting a CDP round trip into an animation timing claim.
- Calling heap growth a leak without a controlled GC + repeat test.
- Comparing a debug number to a release number without labels.
- Reporting "seamless" or "Premiere-like" without a measured comparator.
