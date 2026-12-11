# Timeline Stress Benchmark — UAT-001 (honest scope)

## What was actually built and measured
- **Baseline timeline (real instances)**: clip663 (V2+A2, split at 27 s → 2 instances) + vd6s (V1, video-only placement, 1 instance) + Adjustment Layer (5 s) + Color Matte (5 s) + Caption on S1 + 3 duplicate copies of clip663 (1) stacked on V3/V4 (overlapping, same position). Distinct sources: 2 video (clip663, vd6s) + 2 generated (adjustment, matte); audio clips: clip663 A2 only (vd6s audio never landed — crash DEF-UAT-01).
- **Levels reached**: L2-equivalent instance count (~8 video instances incl. duplicates/segments, 1 audio instance, 4 video tracks V1–V4 + S1). L3–L5 (25–50 video, 12–20 audio) were **not** reached: drag-drop of additional long media crashes the app (DEF-UAT-01), blocking workload construction via the primary placement path.
- **Operations at load**: context-add, drag-drop ×4 (1 crash ea. on long media), split, delete, undo/redo, duplicate ×3, zoom in/out ×12, scrolls, seeks, 10 s+ playback, Save As, full export.

## Measurements (raw in Evidence/Measurements via screenshots + process samples)
| Metric | Value | Method / limitation |
|---|---|---|
| Duplicate (menu) latency | <1 s dispatch ×3 (visual confirm) | Wall-clock around UIA invokes; n=3 |
| Zoom round-trip | responses <1 s visual | No reliable per-op telemetry; screenshot-verified |
| Playback advance (testsrc timeline) | 5:26 playhead over ~5½ min wall incl. automation stalls ≈ realtime | Pause-screenshot timecodes; frame-drop % NOT measurable (no telemetry exposed) |
| Memory (stress sample) | Main WS 180.1 MB; WebView2 child 122.3 MB → tree ≈302 MB (+ GPU process unmeasured) | Get-Process/CIM at B84; earlier main-only 159 MB during export |
| CPU | Main-process cumulative 861 s by export end; ~0.8 s/5 s idle-buffering | Cumulative CPU is not % utilization; sampling interval limited |
| Crashes under load | 2 (both on drag-drop, not at steady-state load) | WER events retained |

## Conclusion
UI-operation stability at light real-media load: demonstrated (no crash during playback/export/duplication). **High-density media-performance qualification: NOT ESTABLISHED** — the workload targets (40–50 video / 12–20 audio instances, sustained playback with frame telemetry) were not reached, primarily because the drag-drop placement path crashes on long media. Do not cite prior report's 123 MB / "47 operations" as media-workload proof.
