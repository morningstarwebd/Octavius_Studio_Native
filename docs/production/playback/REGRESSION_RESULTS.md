# Regression Results

| Suite | Command | Result | Status |
|---|---|---|---|
| Protocol contract tests | `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol --lib` | 39 passed, 0 failed | PASS (includes 8 new concurrency/staleness/boundedness/overhead tests) |
| Decoder contract tests | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder --lib` | 69 passed, 0 failed | PASS |
| Protocol + decoder compile | `cargo check -p ner-protocol -p ner-decoder` | passed; 1 pre-existing dead-code warning in `gstreamer_provider.rs:742` | PASS |
| Desktop shell compile | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` with `backend-whisper` temporarily disabled (re-run after generation-key and snapshot changes) | passed; 2 pre-existing `private_interfaces` warnings | PASS (feature-gated; manifest and lock restored) |
| Shell lib tests | `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib preview_pipeline` | blocked: `STATUS_STACK_BUFFER_OVERRUN` in `ner-runtime` (also with 1 job) | BLOCKED — environment |
| Runtime playback workflows | real UI capture | not executed | NOT_STARTED |

## Behavior-preservation checks performed by inspection

- `delivery.rs` `decide()` call and all decision branches unmodified; only decision label/age copied into telemetry.
- `ring.rs` generation fence (`:445-459`) and revision fence (`:474-491`) unmodified; `received_at` still stamped from one `Instant` shared with `ring_publish_at`.
- `take_for` (`gstreamer_provider.rs:225-279`) untouched except a post-`push` measurement call.
- No new dependencies; no unbounded telemetry (fixed 256 / 120 / 120 slots).

These checks are not a substitute for the blocked shell tests; they are recorded as inspection evidence only.
