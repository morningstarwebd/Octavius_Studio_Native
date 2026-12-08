# 10 — Automated and Manual Test Results

All commands were executed on this machine unless marked otherwise. Exit codes and
counts are copied from the actual output, never projected.

## Editor UI (TypeScript) — full suite

Command: `npm test` in `apps/editor-ui`
(`node --import tsx --test tests/*.test.ts`)
Log: `%TEMP%\opencode\fourpanel_editorui_suite.log`

```
ℹ tests 4154
ℹ suites 128
ℹ pass 4154
ℹ fail 0
ℹ cancelled 0
ℹ skipped 0
ℹ todo 0
ℹ duration_ms 263208.4219
```

Result: **4154 passed, 0 failed** (exit 0). This is the complete editor-ui test
baseline: all 352 top-level test files that `tests/*.test.ts` matches, covering
engine, timeline, history, preview, media, captions, keyframes, audio, native
contracts and persistence guards. No failing test was available to point at a
defect; every defect in this audit comes from code inspection or runtime evidence.

## Rust engine workspace

Command (persistence subset): `cargo test -p octavius-format -p octavius-app --manifest-path rust/engine/Cargo.toml`
Log: `%TEMP%\opencode\fourpanel_rust_persistence_tests.log` (first run),
`%TEMP%\opencode\fourpanel_rust_persistence_tests2.log` (exit-code confirmation)

Result: **317 passed, 1 ignored, 0 failed**, `LASTEXITCODE=0`. Targets: octavius-app
unit tests 275 passed/1 ignored; bridge_wire_contract 11; drop_wire_contract 7;
parity_replay 1; settings_wire_contract 2; transition_visual_guard 2; octavius-format
unit tests 14 (atomic write, recovery); recovery_candidate_security_test 2;
recovery_snapshot_preservation 3; doc-tests 0.
Environment note: the first invocation's pipeline (`| Tee-Object | Select-Object`)
reported exit 1 via PowerShell `NativeCommandError` on cargo stderr. A direct re-run
proved `LASTEXITCODE=0`; this was a shell artifact, not a test failure. Recorded here
so the discrepancy is not mistaken for a defect later.

## Rust decoder integration (prior accepted evidence, not re-run tonight)

The PRA-09 record documents three consecutive green runs of
`gstreamer_provider_test`: 10 passed, 0 failed, 1 ignored (software decode), and the
library suite at 105 passed, 0 failed, 2 ignored. This audit reuses that accepted
evidence; it does not reopen it.

## Manual / runtime application testing

Executed against the live Tauri shell via WebView2 CDP (`window.__TAURI_INTERNALS__.invoke`),
2026-12-08, software-decode session (hardware H.264 decoders demoted by env var for the
test session only). Full step table in `07_CROSS_PANEL_INTEGRATION_AUDIT.md`; harness
scripts and logs in `%TEMP%\opencode\fourpanel\` (`integration1.mjs`, `integration_full.mjs`,
`integration_ops.mjs`, `integration_persist.mjs`, `integration_ops.log`,
`integration_persist.log`).

Result summary:

- Media import: OK (116 ms, probed 2000 ms / 320×240 / 30 fps, managed storage).
- Hydrate edit: OK (revision 5).
- MOVE/TRIM/SPLIT/DELETE/UNDO/REDO through the native dispatch: all OK with correct
  resulting clip ranges, trims and track membership.
- Playback: playhead advanced in real time; stopped correctly at content end.
- Scene evaluation at playhead: OK.
- Hydrate of garbage: correctly rejected, project untouched.
- VCS version save / state: rejected because VCS is disabled in development builds
  (`VCS_ENABLED=false`), so version/recovery runtime flows are BLOCKED BY ENVIRONMENT.

Known runtime limitation reproduced: hardware-decoder session crashed with
`0xC0000005` in `igd12dxva64.dll` (documented pre-existing D3D teardown family);
software-decode session completed the workflow. Not attributed to any change.

Full UI-driven interaction (clicking through the four React panels) was NOT executed;
the workflow above drove the native command surface the UI calls. Anything not
executed is marked NOT VERIFIED, never claimed.
