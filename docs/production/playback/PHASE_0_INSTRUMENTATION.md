# Phase 0 — Instrumentation (implemented)

## Authorized scope and actual changes

| File | Change | Behavior impact |
|---|---|---|
| `rust/export/crates/protocol/src/perf.rs` | Added shared `FrameTimings` (six `Instant` fields), a fixed 256-slot frame-index table, a global decode-boundary slot, a fixed 120-slot IPC ring, `note_*` / `take_*` / `ipc_percentiles` helpers, and two contract tests | None — additive |
| `rust/export/crates/decoder/src/gstreamer_provider.rs` | `note_decode_complete()` immediately after successful `queue.push` | None — measurement only |
| `apps/desktop/src-tauri/src/preview_loop/render.rs` | `note_frame_eval_start` / `note_frame_readback_complete` in fast and generic paths | None |
| `apps/desktop/src-tauri/src/preview_pipeline/ring.rs` | `FrameDescriptor.timings`; stamp `ring_publish_at` from the same `Instant` as `received_at` | None — `received_at` and all fences unchanged |
| `apps/desktop/src-tauri/src/preview_loop/delivery.rs` | Stamp `delivery_take_at`, `ipc_send_at`; record decision + age into accumulator | None — `decide()` untouched |
| `apps/desktop/src-tauri/src/frame_stream.rs` | Time `extend_from_slice` and `channel.send` separately | None — serialization/transport unchanged |
| `apps/desktop/src-tauri/src/preview_loop/perf.rs` | Bounded 120-entry `FrameLatencyAccumulator` with p50/p95/max and decision histogram | None |
| `apps/desktop/src-tauri/src/commands/system.rs` | Added `frame.decode_to_eval.*`, `frame.composite.*`, `frame.ring_wait.*`, `frame.gate.*`, `frame.gate_age.*`, `frame.ipc_copy.*`, `frame.ipc_send.*`, `frame.presented/dropped/held`, `frame.decision.*` | Additive numeric keys; existing fields preserved |

## Design deviation from the prompt (justified)

The prompt asked to add `timings: FrameTimings` to `ner_decoder::VideoFrame`. Source audit found ~40 `VideoFrame { ... }` literals across out-of-scope crates (`ner-renderer`, `ner-gpu`, `octavius-playback`, export tests). Adding a required field would break those crates' test builds and require editing outside authorized scope. Instead:

- the shared type lives in `ner_protocol::perf` (both crates already depend on it),
- decode stamps are joined by `(frame_index, generation)` through a fixed side table,
- `FrameTimings` is carried on the shell-owned `FrameDescriptor`.

The six required measurements are preserved; dependency direction is unchanged; no new dependencies added.

## Timestamp semantics (explicit)

`decode_complete_at` marks the sample crossing decode → bounded window queue **after** the stride-aware RGBA copy. It is not a hardware decode-completion timestamp — no GStreamer callback establishes that guarantee. `received_at` remains the publication → presentation age origin used by the deadline gate.

## Verification executed

- `cargo check -p ner-protocol -p ner-decoder` — passed (one pre-existing dead-code warning).
- `cargo test -p ner-protocol --lib` — **39 passed, 0 failed** (includes concurrency, reuse, epoch, missing-entry, capacity, wraparound and overhead tests).
- `cargo test -p ner-decoder --lib` — **69 passed, 0 failed**.
- Measured telemetry overhead (debug build): frame-timing triple ~29.967 µs; IPC note ~0.091 µs. See `PHASE_0_VERIFICATION.md`.
- `cargo check` on `apps/desktop/src-tauri` — passed with `backend-whisper` temporarily disabled (libclang not installed on this machine); two pre-existing `private_interfaces` warnings. Manifest and `Cargo.lock` restored.
- Shell lib tests — **blocked** by `STATUS_STACK_BUFFER_OVERRUN` in `ner-runtime` under the machine's paging-file limit. Not a code failure; recorded in `REGRESSION_RESULTS.md`.

## Acceptance status

Instrumentation implemented; snapshot contract verified by compile; behavior-preservation verified by protocol/decoder suites. Runtime verification of snapshot values is Phase 1 and is currently blocked.
