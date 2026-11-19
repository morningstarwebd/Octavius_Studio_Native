# Screen Recording — native click→keyframe motion (implementation report)

Date: 2026-11-19. Scope: simplify the recorder, move click→zoom/pan motion
generation into Rust, and link the result to the existing keyframe/VCS system.
Screen recording only — captions and webcam remain out of scope.

## 1. What changed

- **Rust motion generator** (`rust/export/crates/evaluation/src/recordly/motion.rs`,
  tests in `motion/tests.rs`): deterministic click clustering, chained-click
  panning, and sparse canonical `x/y/scaleX/scaleY` keyframes with easing-preset
  refs. Scale values are **percent** (100 = native) to match the canonical
  keyframe contract; pan offsets are pixel values on the resolved output canvas.
- **Capture surface** (`apps/desktop/src-tauri/src/recording/`): `StartRequest`
  carries `motionPreset` + `aspectRatio`; the session stores them; `stop()`
  generates keyframes from its in-memory telemetry and returns them in
  `RecordingResult`. Capabilities now advertise the Rust-owned preset list.
- **Keyframe authority**: generated tracks are written through the existing
  `SET_KEYFRAME_TRACKS` command (atomic native batch via `dispatchEditorCommands`).
  `camera.keyframesDriven = true` suppresses the parallel Recordly camera track
  in both the Rust evaluator and the TS camera mirror, preventing double zoom.
- **UI**: the record dialog is reduced to Source, Microphone, Quality, Format,
  Countdown and Motion. The Recording tab keeps Scene / Motion / Cursor /
  Annotations; Webcam, Captions and the grab-bag Settings tab were removed.
- **Compatibility**: imported recordings without native keyframes still use the
  TS suggestion fallback (`recording-fallback-zoom.ts`). Missing fields default
  to `false`/`native` in both schemas.
- **Window source fix (2026-11-20)**: maximized windows report DWM frame bounds
  larger than the desktop (e.g. 1934×1094 at (8,0) on a 1920×1080 screen), which
  ffmpeg's desktop grab rejects with "Capture area extends outside window area
  … Error opening input files: I/O error". Window sources are now intersected
  with the virtual-screen bounds before they reach the encoder
  (`CaptureRect::intersect_screen` + `windows.rs::virtual_screen`), with a
  regression test. Geometry lives in `recording/frame.rs`.
- **Second-take fix (2026-11-20)**: `start()` cleaned up the previous take but
  left the runtime in `Completed`, so `Begin` was rejected ("cannot apply Begin
  while the recording is completed"). It now resets to `Idle` after cleanup;
  regression test added.
- **True vertical capture (2026-11-20)**: Format now crops the capture rect to
  the chosen aspect before ffmpeg (e.g. 1920×1080 → centered 608×1080 for 9:16),
  instead of only changing the project canvas after ingest. `resolve_source`
  applies the crop at start (and on resume); the resulting MP4, telemetry
  coordinates and canvas now agree.

## 2. Why / architecture rules affected

Native owns motion math and preset definitions; TypeScript only translates the
wire DTO and chooses UI values. All persistent writes go through existing
facade commands, so the candidate/validation/publication path of `octavius-vcs`
is unchanged. No new persistent property ownership: `keyframesByClip` is the
single owner of the generated motion; `details.recordly.camera` owns one boolean that only disables a competing
evaluation path.

## 3. Files

Rust: `recordly/motion.rs`, `recordly/motion/tests.rs`, `recordly/mod.rs`,
`recordly/settings.rs`, `recordly/schema.rs`, `recordly/screen_recording.rs`;
`apps/desktop/.../recording/{types.rs, types/tests.rs, mod.rs, motion_bridge.rs,
platform/windows.rs, session/mod.rs, session/capture.rs, session/diagnostics_text.rs}`.

TS: `bridge/native-recording-client.ts`,
`recordly/model/recording-preferences.ts`, `recordly/ui/{use-recording-dialog.ts,
use-recording-countdown.ts, record-screen-dialog.tsx, recordly-inspector.tsx}`,
`recordly/types.ts`, `recordly/defaults.ts`, `recordly/schema-visual.ts`,
`recordly/camera.ts`, `recordly/adapters/{recording-ingest.ts,
recording-keyframes.ts, recording-rows.ts, recording-fallback-zoom.ts}`.

Tests: `native-recording-contract.test.ts`, `native-recording-keyframes.test.ts`,
`recording-preferences.test.ts`.

## 4. Verification (exact commands and counts)

- `cargo check --manifest-path rust/export/Cargo.toml -p ner-evaluation` — pass.
- `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation recordly::`
  — 29 passed, 0 failed (5 new motion tests).
- `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` — pass
  (pre-existing warnings only).
- `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib recording::`
  — 21 passed, 0 failed. The unscoped multi-target invocation hits a pre-existing
  Cargo E0460 artifact conflict between the shell's bin and test targets; the
  library target (where recording lives) builds and passes. `cargo check --tests`
  also passes; linking the large shell test binary occasionally fails with a
  transient linker OOM on this machine.
- `npm run typecheck` (apps/editor-ui) — pass.
- TS tests: `recording-preferences`, `native-recording-contract`,
  `native-recording-keyframes`, `recordly-schema*` — 62 passed, 0 failed.

## 5. State

Implemented · Unit-tested · Integration-tested (command chain, not a live capture
on a physical display) · Independently audited (see companion audit, findings
remediated before this report).

## 6. Known limitations / deferred

- No live end-to-end capture was performed in this environment (requires ffmpeg
  + a Windows display); the native pipeline is verified to compile and by
  contract tests.
- `session/mod.rs` (435 lines) remains a **grandfathered** line-limit exception
  (427 lines before this work); `diagnostics_text` and telemetry conversion were
  extracted to avoid growing it further. No unrelated legacy refactor attempted.
- Import/diagnostics buttons were removed from the simplified dialog; the
  underlying hooks and file-import adapter remain available but are not wired
  to a control. Re-add them only if product requires them.
- Generated keyframes are `scaleX/scaleY/x/y` only; rotation and per-keyframe
  custom bezier handles are not generated.
- Files are intentionally uncommitted (per standing user instruction); the new
  Rust/TS source files are currently untracked and must be included when a
  commit is authorized.
