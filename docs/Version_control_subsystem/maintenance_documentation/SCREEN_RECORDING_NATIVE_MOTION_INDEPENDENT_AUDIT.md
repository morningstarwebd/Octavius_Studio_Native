# Independent audit — native screen-recording motion

Date: 2026-11-19. Auditor did not implement the change; findings were produced
from the actual diff and source, then remediated before acceptance.

## Verification matrix

| Requirement | Code path | Evidence | Result |
|---|---|---|---|
| Rust owns click→zoom/pan generation | `recordly/motion.rs::generate_motion` | 5 unit tests (clustering, chaining, presets, ids, clamping) | PASS |
| Preset/aspect travel from dialog to capture | `use-recording-dialog` → `StartRequest` → `Session` → `RecordingResult` | native contract test + `cargo check` | PASS |
| Generated motion reaches the keyframe system | `recording-ingest.ts` → `SET_KEYFRAME_TRACKS` → native reducer → VCS | `native-recording-keyframes.test.ts` | PASS |
| No double zoom | `keyframesDriven` checked in `screen_recording.rs` and `camera.ts` | source inspection; TS schema fallback `false` | PASS |
| Canonical units | `scaleX/scaleY` percent (100 base), `x/y` px | pinned by Rust + TS tests | PASS (after remediation) |
| Determinism / bounded keys | monotonic time clamp, single id counter, span end capped | unit tests | PASS (after remediation) |
| Atomic ingest intent | `dispatchEditorCommands` native batch, fallback loop in tests | source inspection | PASS |

## Findings and remediation

1. **CRITICAL — scale unit mismatch.** First revision emitted factors
   (`1.8`); canonicalizers multiply by `0.01`, so export would shrink the clip.
   Fixed: presets emit `140/180/240`, base `100`, pan uses factor `value/100`.
   Tests updated to pin percent semantics.
2. **HIGH — new file-length violations.** Countdown logic was extracted to
   `use-recording-countdown.ts`; the new ingest test moved to its own file;
   diagnostics text and telemetry conversion were extracted from the shell.
   Remaining `session/mod.rs` (435) is a documented grandfathered exception.
3. **MEDIUM — keyframe id collisions with ≥6 pan targets.** Replaced the
   per-span index scheme with one monotonic counter shared by all tracks; new
   test covers 10 chained clicks.
4. **MEDIUM — trailing return key could be dropped by time clamping.** Span end
   is now capped at `duration - 1 ms` so the final return-to-100 key fits.
5. **MEDIUM — non-atomic multi-command ingest.** Production now uses the
   facade's ordered native batch (`dispatchEditorCommands`) with rollback.
6. **LOW — TS preview double-zoom guard.** Added `keyframesDriven` to the TS
   camera mirror, not only the Rust evaluator.
7. **LOW — orphaned import/diagnostics UI.** Buttons removed by request; hooks
   and adapters remain but have no UI control. Deferred, not a data-loss path.

## Residual risk

No live display/ffmpeg capture was executed; native correctness beyond compile
and pure-logic tests is unverified. `source: "tracking"` is preserved in the
native/VCS JSON but is intentionally dropped by export canonicalization — do
not claim it exists in exported frames. Untracked source files must be included
in the eventual commit.
