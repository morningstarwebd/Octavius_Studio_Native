# Latency Policy Tuning — NOT STARTED

Candidates (current values, no changes):

| Parameter | Value | Location |
|---|---|---|
| `PREROLL_MAX_WAIT` | 500 ms | `state/core.rs:25` |
| Rebuild settle | 40 ms | `preview_loop/warmer_and_rebuilder.rs:115` |
| Playback clock tick | 8 ms | `playback_clock.rs:157` |
| EMA weights | 0.875 / 0.125 | `preview_loop/render.rs:1064-1069` |

No value will be changed without Phase 1 evidence and a before/after comparison. No multiple simultaneous changes.
