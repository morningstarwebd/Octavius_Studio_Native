# Phase 0 — Independent Verification

## Result

Phase 0 is **implemented and contract-verified**. It is not yet runtime-verified (Phase 1 is blocked). The reviewer's concerns about the shared frame-index timing table were found to be valid; targeted fixes and tests were added.

## Defects found during verification and fixed

| Risk raised | Finding | Fix |
|---|---|---|
| Frame-index reuse / stale metadata | `FrameTimingTable::slot()` reused an existing entry without clearing it, so a superseded render could leak its `readback_complete_at` into a later render of the same index | `begin()` now replaces the whole record on every eval start |
| Epoch isolation | Key was frame index only; a post-seek render of the same index could inherit a pre-seek decode stamp | Key is now `(frame_index, generation)`; `render.rs` passes `tick_generation`, ring passes `control.generation()` |
| Missing entry | `update()` on a missing key silently did nothing; `take()` returned default | Verified by test; public entry points cannot panic |
| Hot-path allocation | Shell `VecDeque` started with no capacity | Now `VecDeque::with_capacity(120)`; no per-frame allocation after warmup |
| Snapshot contract | Phase 1 procedure polls `octavius_preview_perf_snapshot`, but `frame.*` keys were only in `octavius_perf_snapshot` | `octavius_preview_perf_snapshot` now includes a nested `frame_latency_stats` object; existing fields unchanged |

## Tests added (protocol crate, 39 total pass)

`concurrent_frame_publication_and_consumption_is_safe` (3 threads, 2000 iterations each), `frame_index_reuse_does_not_leak_a_prior_readback_stamp`, `generation_change_isolates_stale_epoch_stamps`, `missing_timing_entry_is_a_safe_no_op`, `capacity_exhaustion_wraps_without_growth`, `out_of_order_updates_do_not_corrupt_other_keys`, `sustained_telemetry_does_not_grow_beyond_fixed_slots`, plus the original boundedness/percentile tests.

## Instrumentation overhead (measured, debug build, this machine)

Run with `--nocapture`:

- frame-timing triple (`begin` + `update` + `take`, mutex + `Instant`): **29.967 µs** per triple.
- IPC note (mutex + array write): **0.091 µs**.

The frame-timing triple cost is dominated by the fixed-array linear scan (256 slots) in an unoptimized build; it is ~0.18% of a 16.6 ms frame budget and is not a correctness or capacity concern. It is recorded as measured overhead, not a performance claim about playback. Release-build overhead was not measured.

## Residual limitations (documented, not fixed)

- `decode_complete_at` uses a global last-writer-wins slot shared by all decoders. With two concurrent consumers it can attach the latest decode stamp to a different frame. It is measurement-only; no decision reads it. Phase 1 must interpret `decode_to_eval` as approximate under concurrent decode.
- Still-render frames do not call `note_frame_eval_start`; a collision with a live frame of the same index+generation would yield default stamps. No evidence such a collision occurred in the tested paths.
- `ipc_percentiles()` sorts up to 120 samples; it is called from the 1 Hz snapshot path, not the per-frame path.

## Behavior preservation

`decide()`, ring generation/revision fences, `take_for`, `received_at` age origin, project-scoped resolution and dependency direction are unchanged. Shell compile passes with the feature-gated workaround; full default-feature build remains blocked by environment (see `ENVIRONMENT_RECOVERY.md`).
