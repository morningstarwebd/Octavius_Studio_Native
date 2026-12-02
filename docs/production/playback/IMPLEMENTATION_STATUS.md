# Playback Fix — Implementation Status Ledger

Baseline audit (before any change): branch `gstreamer`; working tree had user modification `M .gitignore` and no other tracked changes. That modification was preserved. `Cargo.lock` was temporarily rewritten by Cargo during a feature-gated verification build and was restored to HEAD (verified clean). `Playback_EXP` was not modified.

| Item | Status | Evidence |
|---|---|---|
| Phase 0 — shared `FrameTimings` in `ner_protocol::perf` | IMPLEMENTED / UNIT_TESTED | `rust/export/crates/protocol/src/perf.rs`; 39 protocol tests pass, including 8 new concurrency/staleness/boundedness tests |
| Phase 0 — decoder decode→queue stamp | IMPLEMENTED | `gstreamer_provider.rs` after `queue.push`; documented as queue-boundary, not HW decode completion |
| Phase 0 — render eval/readback stamps | IMPLEMENTED | `preview_loop/render.rs` fast + generic paths |
| Phase 0 — ring descriptor stamp | IMPLEMENTED | `preview_pipeline/ring.rs` `FrameDescriptor.timings`; `received_at` and decision algorithm unchanged |
| Phase 0 — delivery take/decision stamps | IMPLEMENTED | `preview_loop/delivery.rs` |
| Phase 0 — IPC copy/send split | IMPLEMENTED | `frame_stream.rs`; `note_ipc` + `ipc_percentiles` |
| Phase 0 — bounded accumulators | IMPLEMENTED / UNIT_TESTED | 120-frame shell accumulator; 256-slot frame table and 120-slot IPC ring in protocol; boundedness tests added |
| Phase 0 — snapshot exposure | IMPLEMENTED | `commands/system.rs` adds flat `frame.*` keys to `octavius_perf_snapshot`; `commands/preview.rs:683` adds nested `frame_latency_stats` to `octavius_preview_perf_snapshot` |
| Phase 0 — shell compile | CONTRACT-TESTED (feature-gated) | `cargo check` passed with `backend-whisper` temporarily disabled (libclang absent); manifest restored byte-for-byte |
| Phase 0 — independent verification | CONTRACT-TESTED (runtime pending) | `PHASE_0_VERIFICATION.md`; stale-index/epoch defects found and fixed; overhead measured |
| Phase 1 — baseline measurement | NOT_STARTED / BLOCKED | Requires running app + real 60 fps MP4; media verified by ffprobe, capture blocked; see `PHASE_1_BASELINE.md` |
| Phase 2 — measured failure branch fix | NOT_STARTED | Depends on Phase 1 data |
| Phase 3 — fast path / native surface A/B | NOT_STARTED | Depends on Phase 1 data |
| Phase 4 — underrun investigation | NOT_STARTED | Depends on Phase 1 data |
| Phase 5 — media diagnostics | NOT_STARTED | Diagnostics only; project scope preserved |
| Phase 6 — latency tuning | NOT_STARTED | Depends on Phase 1 data |
| Phase 7 — full verification | NOT_STARTED | Requires runtime environment |

No performance improvement is claimed. No optimization has been applied.
