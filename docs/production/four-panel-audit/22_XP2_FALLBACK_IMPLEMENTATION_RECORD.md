# 22 — XP-2 / B6 Fallback implementation record

Status: **IMPLEMENTED — FALLBACK VERIFIED — DRIVER DEFECT UNRESOLVED.** No commit
was made.

## 1. Original defect and historical evidence

- Intel DXVA (D3D11) H.264 teardown crashes the process: `0xC0000005` in
  `igd12dxva64.dll`, reproduced by multiple independent sessions (documents 05, 07,
  09, 10, 12, 14; prior-session record 20).
- Decoder selection is GStreamer's default `decodebin` autoplug rank. On this
  machine `d3d11h264dec` ranks 257 (primary+1) vs `avdec_h264` 256, so the Intel
  hardware decoder is selected by default.
- Session 20 implemented a bounded wait for the pipeline to reach GStreamer
  `NULL` before drop. The hardware diagnostic still crashed at deterministic
  `NULL` (refuting the drop-race hypothesis); the fault is inside the driver
  teardown itself. No debugger exists on this machine, so no faulting stack was
  ever captured.

## 2. Revalidation against current source (this session)

- Baseline: HEAD `ecfa5ad0a`, clean tree at inspection, 2 pre-existing stashes,
  one other-contributor worktree (`p0-4-recovery-spec`, untouched), no shell or
  cargo processes running.
- `GstWindow::close()` (the session-20 NULL wait) is present; selection is still
  `decodebin` autoplug with per-pipeline logging of the selected elements
  (`gstreamer_provider.rs:984-1004`); shell startup goes through
  `gstreamer_runtime::configure_and_init` then `AppState` setup in `app.rs`;
  clean shutdown previously had **no** application-level exit hook (only
  `CloseRequested` surface detach).
- No rank policy and no crash marker existed anywhere.

## 3. Root-cause assessment

The crash is inside Intel's DXVA driver during decoder teardown. It is
process-fatal (`0xC0000005`): no in-process catch, retry or reordering can
contain it (reordering was tested and refuted in session 20). It cannot be
fixed in this repository. The only repository-level protection is to **not
enter the risky path again after it has killed a session** — i.e. a
crash-marker demotion applied before any pipeline exists.

## 4. Policy alternatives considered

| Option | Assessment |
|---|---|
| A. Crash marker only | Detects abnormal termination but without a selection mechanism nothing changes at startup. |
| B. Explicit software fallback only | `GST_PLUGIN_FEATURE_RANK` works but requires manual environment surgery by the user on every affected machine; does not self-heal. |
| **C. Marker + rank demotion (chosen)** | Marker survives process death (plain file write survives a crash, not power loss — sufficient here); demotion is applied via the GStreamer registry (`gst_plugin_feature_set_rank`) before the first pipeline, so `decodebin` selects `avdec_h264`. Smallest reliable design; no new subsystem. |

## 5. Final policy (chosen and implemented)

State machine:

```text
startup:
  resolve OCTAVIUS_HW_DECODE + marker presence
    force-sw            -> SoftwareFallback (marker untouched)
    force-hw            -> Allowed (marker ignored; session re-arms it)
    auto + marker       -> SoftwareFallback (demote hw decoders to rank NONE)
    auto, no marker     -> Allowed
  if Allowed: arm marker (<app-data>/octavius/hw-decode-session.marker)
  if SoftwareFallback: apply rank demotion before any pipeline is built

clean shutdown (RunEvent::Exit):
  if this session armed the marker -> clear it (crash-free session)
  if this session was demoted      -> KEEP the marker (no retry loop)

abnormal termination (incl. driver crash):
  marker survives -> next launch demotes
```

Operator controls:
- `OCTAVIUS_HW_DECODE=force-sw` — always software decoding.
- `OCTAVIUS_HW_DECODE=force-hw` — explicit requalification for that session
  (a clean exit then clears the marker fully; a crash re-arms the demotion).
- Deleting the marker file by hand while the app is closed has the same
  effect as `force-hw` for the next launch. Documented here as the manual
  reset.
- Unrecognised values behave as `auto`.

Failure modes: corrupt/unreadable marker still counts as present (fail
closed); marker write failure is logged and leaves the session unarmed (no
false demotion later); missing `avdec_h264` after demotion is logged as a
warning (selection may fall to another decoder — reported, not hidden);
`mfh264dec`/`dxvah264dec` absent on this machine are debug-logged only.

Demotion cannot corrupt project state: it only changes GStreamer factory
ranks at startup, before any project exists in the process.

## 6. Implementation changes

| File | Change |
|---|---|
| `rust/export/crates/decoder/src/decoder_policy.rs` (new, 242 lines) | Policy resolution (pure), marker arm/clear/presence, registry rank demotion (`apply`), unit tests. |
| `rust/export/crates/decoder/src/lib.rs` | Exports `decoder_policy` as `resolve_decoder_safety`, `apply_decoder_safety`, `arm_decoder_marker_if_eligible`, `clear_decoder_marker`, `decoder_marker_path`, `HwDecodeDecision`. |
| `apps/desktop/src-tauri/src/app.rs` | Setup: resolve policy after GStreamer init, apply demotion, arm marker, store summary in AppState. `builder.run` → `build` + `app.run` with a `RunEvent::Exit` hook that clears the marker only for armed sessions. |
| `apps/desktop/src-tauri/src/state/core.rs` | AppState: `decoder_policy`, `hw_decode_armed`, `decoder_marker_path` + init. |
| `rust/export/crates/decoder/tests/gstreamer_provider_test.rs` | New test `software_fallback_demotion_selects_the_software_decoder`: real registry ranks demoted, real pipeline decodes a frame, ranks restored. |

No TypeScript changes. No mailbox, persistence-authority, or timeline changes.

## 7. Regression tests and executed commands

| Check | Result |
|---|---|
| `cargo test -p ner-decoder --lib decoder_policy` | **6 passed** (resolution matrix incl. overrides and unrecognised values; marker lifecycle; corrupt marker fails closed) |
| `cargo test -p ner-decoder --lib` (full) | **111 passed, 0 failed, 2 ignored** |
| GStreamer provider integration (software-forced env, serial) | **11 passed, 0 failed, 1 ignored** (incl. the new demotion test; the hardware diagnostic stays `#[ignore]`d) |
| Demotion test standalone (default ranks, `--nocapture`) | passed; ranks NONE verified; `XP2_TIMING open_ms=3668 first_frame_ms=5649` |
| `cargo check` / `cargo build` shell | exit 0 |
| `cargo test -p octavius-tauri-shell --lib` (full) | **1295 passed, 2 failed, 1 ignored** — see §9 classification |

## 8. Runtime verification (rebuilt shell, this session)

Rebuilt `octavius-tauri-shell.exe` (2026-12-08). Five launched sessions,
marker at `%APPDATA%\studio.octavius.editor\octavius\hw-decode-session.marker`:

| # | Setup | Observed |
|---|---|---|
| 1 | clean start | `hardware-decoding eligible (no crash marker (mode=auto))`, `armed=true`; marker written with session PID |
| — | hard-kill (simulated driver crash) | marker survives |
| 2 | relaunch | `d3d11h264dec`/`d3d12h264dec` demoted to rank NONE; `software-decoder fallback active (prior abnormal termination …)`, `armed=false` |
| 3 | `OCTAVIUS_HW_DECODE=force-hw` | eligible via override despite marker; re-armed |
| 3-exit | WM_CLOSE (genuine OS close) | app exits; log `crash marker cleared on clean shutdown`; marker file gone |
| 4 | normal relaunch | eligible again; WM_CLOSE clears again |
| 5 | marker seeded by hand | demoted at startup; WM_CLOSE clean exit; **marker kept** (no retry loop) |

Test marker removed afterwards; machine left in the pre-test state (no
marker). Playback/seek under the fallback are covered by the decoder
integration suite (11 tests: multi-consumer independence, seek-resume,
sustained sweep, bounded shutdown) running under forced software decode,
plus the demotion test's real-pipeline frame decode. Shell-side preview
playback was not driven with media this session (startup/policy is the
changed surface; the decode path itself is unchanged and suite-verified).

Note on drivers used during verification: `Browser.close` over CDP orphaned
the WebView2 browser without exiting the Tauri app, and the Tauri window
IPC close is capability-denied from the page; WM_CLOSE to the verified
own-process window was used for genuine clean shutdowns.

## 9. Shell-suite failures — classification (not XP-2-caused)

Full `octavius-tauri-shell --lib` runs: **1295 passed, 2 failed, 1 ignored**,
twice, with the same two failures:

- `media_providers::tests::video_tests::a_native_import_asset_url_reaches_the_rendered_frame`
- `media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache`

Evidence: both pass when run isolated/serial (2 passed). Run as a concurrent
pair, the test process **crashes** (`0xC0000005`). These are pixel-content
assertions over real decodes; under full-suite parallelism they interfere
with each other (shared decode/driver state) — the same DXVA instability
family XP-2 documents. No XP-2 code executes in these tests (policy
application happens only in shell `setup`). Classified: **pre-existing
parallelism instability, environmental**. Recommended follow-up (outside
XP-2): serialize the `media_providers` decode tests or run this suite with
`--test-threads=1` for media tests. Not fixed here (scope).

## 10. Performance and compatibility observations

- Software fallback decode of the 320×240 test clip: provider open 3668 ms
  (cold process, includes first plugin scan), first frame at 5649 ms from
  process/test start. These are cold-start numbers, not steady-state.
- Hardware-path timings were not re-measured this session (the hardware
  diagnostic crashes the process on teardown); no equivalence claim is made.
- CPU utilization and dropped-frame rates under the fallback were not
  reliably measured (no sampling harness in this session); the integration
  suite's playback/seek/sweep tests pass under software decode.
- Demotion is per-machine and self-inflicted-crash-based: a machine whose
  driver never crashes never demotes. An unrelated crash during a session
  where hardware decode was merely *eligible* (not used) would also leave
  the marker — accepted trade-off, documented; `force-hw` is the escape.

## 11. Known limitations and unverified behavior

- The underlying Intel driver crash is **not fixed** and will still occur on
  the first hardware session on an affected machine (by design: detection
  requires one abnormal termination, or an operator `force-sw`).
- Marker survives process crash, not power loss during the write window.
- Demotion lists the four Windows H.264 hardware decoders; non-H.264
  hardware paths (HEVC etc.) are not demoted — `decodebin` may still select
  them. Extending the list is a policy decision for the owner.
- Shell-suite parallelism failures (§9) remain open as a test-stability item.
- No faulting stack exists (no debugger on this machine); root cause beyond
  "inside Intel DXVA teardown" is not established further.

## 12. Rollback procedure

Revert the four source files in §6 (`decoder_policy.rs` new file,
`lib.rs` exports, `app.rs`, `state/core.rs`) and the test addition. The
marker file is inert without the code. No data migration is involved.

## 13. Acceptance verdict

**IMPLEMENTED — FALLBACK VERIFIED — DRIVER DEFECT UNRESOLVED**

- Policy explicit and documented (§5): yes.
- Integrated into the real startup/selection path: yes (setup resolution
  before any pipeline; registry demotion; exit-hook clearing).
- Software fallback works in the rebuilt application: yes (runtime sessions
  2 and 5 demoted; decoder integration suite green under software decode).
- Regression tests cover policy/failure states: yes (6 unit + 1 integration;
  marker lifecycle, overrides, corrupt marker, demoted-not-retried).
- Rust checks pass: decoder crate fully green; shell suite green except the
  two classified pre-existing parallelism failures (§9).
- Diagnostics report selected decoder + demotion reason: startup log line,
  per-demotion log lines, per-pipeline decoder-element log (pre-existing).
- Documentation updated: this record, index, blueprint B6, readiness
  assessment.

XP-1/B5 remains queued with its instrumentation-first requirement.
