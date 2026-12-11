# PRG-02 — Golden-Workflow Qualification (Import → Play → Export)

| Field | Value |
|---|---|
| Scope | One reproducible golden slice in the packaged (debug-built) shell; GStreamer tooling restore as controlled prerequisite; failures recorded, defects distinguished from environment blockers; no unrelated source modifications |
| Date | 2026-12-11 |
| Report created | 2026-12-11 17:09:18 +05:30 (IST) |
| Status | **Partial qualification achieved · One real production defect found and fixed · Export step not completed (env failure) · Overall workflow NOT qualified** |
| Next step | Awaiting review. PRG-03/PRG-04 not started. |

## 1. Tooling restore (prerequisite) — premise correction

GStreamer was **present all along** at the repo-configured SDK path
(`.cargo/config.toml:5`): `C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64`
(GStreamer **1.28.9**, `gst-launch-1.0` verified, all runtime DLLs present).
Earlier "absent machine-wide" conclusions conflated the wiped
`%TEMP%\octavius-tools` dir with the SDK install. Restore consisted solely
of invocation-local environment (no installs, no persistent changes):
GStreamer `bin` prepended to `PATH` for test/app processes, plus the
existing invocation-local `LIBCLANG_PATH` Python-clang workaround for
compilation. Every suite below executed under that PATH.

## 2. Previously compiled-only suites — now executed

| Suite | Result |
|---|---|
| EA-01 queued-export snapshot (`--lib ea01`) | **2 failed → fixed (§3) → 3/3 pass** |
| EA-02 fractional window (`export_window_preserves_fractional_rates_ea02`) | 1/1 pass (after §3 fix; would have failed before) |
| F-03 `publish_monotonic_*` | 2/2 pass |
| F-11 planner (`preview_scheduler`) | 6/6 pass |
| Preroll boundary (`paused_clock_*`) | 2/2 pass |
| F-12 policy (`source_decode_policy`) | 5/5 pass (incl. new AV1 test) |
| HW demotion (`hw_demotion` + `effective_hwaccel`) | 3/3 pass |
| Stall classification (`detect_stream_stall`) | 1/1 pass |

This discharges the compiled-only evidence debt for these items. It does
not by itself qualify runtime behavior (unit/integration level).

## 3. Real defect found by qualification (fixed, narrow)

**`resolve_export_window` returned millisecond-scale values as frame
indices** (`apps/desktop/src-tauri/src/commands/export.rs:454-458`):
µs timestamps were divided by `1000 * den` instead of `1_000_000 * den`,
inflating every frame index/count by exactly 1000× (e.g. marks
1000–3000 ms @30 fps → `(30000, 90000, 60000)` instead of `(30, 90, 60)`).
The production caller writes these into `snapshot.start_frame/end_frame/
total_frames` (`export.rs:989-991`), so queued exports on the EA-01/EA-02
code would have rendered a wildly wrong window. The EA-01/EA-02 tests
(written correctly in those tasks) caught it on first execution — they had
never run due to the DLL blocker. **Fix:** divisor `1000 → 1_000_000` in
`frame_floor`/`frame_ceil` + derivation comment (2 hunks, one file; the
file's larger HEAD diff is the prior uncommitted EA-01/EA-02 work).
Post-fix: EA-01 3/3, EA-02 window 1/1 pass on rebuilt binary.

## 4. Golden workflow in the actual application (CDP-driven)

Setup: fresh debug shell build (`cargo build -p octavius-tauri-shell`,
1m31s incremental), Next dev server for the debug `devUrl`, launch with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`,
driven via CDP `Runtime.evaluate` → `__TAURI_INTERNALS__.invoke`
(same surface the UI uses). Fresh-launch sequencing matters: a shell
launched before the dev server exists lands on a chrome-error page whose
origin Tauri ACL rejects (`Origin header is not a valid URL`) and invokes
hang — recovered by relaunching against the live dev server.

| Step | Result | Class |
|---|---|---|
| App launch, UI mount (editor chrome, canvas present, `Octavius Studio` title) | ✓ | **A** |
| IPC responsive; preview stream attached (`octavius_preview_stream_status → true`); perf snapshot (254 keys) | ✓ | **A** |
| Import media (`octavius_import_media`, 720p H.264 probe mp4) → managed stored copy + probe metadata (1280×720, 10 fps, 1000 ms, content hash) | ✓ full `ImportResult` | **A** |
| Play: arm (`playing:false` return) → promotion polled live: `playing:true` at 534 ms poll, playhead advancing | ✓ preroll promotes on current build | **A** |
| Pause: `playing:false`, playhead frozen at 39 ms, sequence advanced | ✓ | **A** |
| Export: `octavius_export_start` queued, job id returned | ✓ queued | B (completion unverified, below) |
| Export completion / artifact | ✗ **not observed**: status poll (`octavius_export_status`, no-arg → `Vec<ExportJob>`) broken by dev-server death (below); output file **absent** at check | D for this run |
| Timeline placement/edit steps | Not driven: clip placement requires reconstructed `octavius_dispatch` EditorCommand payloads; not attempted rather than fabricated | D |

## 5. Environment failure encountered (not an app defect claim)

The Next.js **dev server OOM-restarted repeatedly** during the session
(webpack heap-limit `FATAL ERROR`, dev-stable supervisor restarts ×3):
frontend reloads lost Tauri callback ids (`Couldn't find callback id…`),
browser logs show 60 s `octavius_render_frame`/`octavius_dispatch`
timeouts from the reload chaos, and the final page ended as chrome-error
after the supervisor shut the server down. The Rust shell stayed alive
and responsive to direct invokes whenever a valid-origin page existed.
Consequence: sustained CDP qualification in **dev mode** is unstable;
the remaining workflow (export completion, timeline edits) needs a
production-frontend build (PRG-04 territory) for a clean run. This is
recorded as an environment blocker for PRG-02 completion, distinct from
product defects — except that it also means export completion on an
*empty timeline* (no clip was placed) was never a meaningful pass/fail
signal even before the crash.

## 6. Qualification update

- **Upgraded to A (this build, this session):** app launch + UI mount,
  IPC responsiveness, preview-stream attachment, media import,
  preroll promotion, pause.
- **Remaining B:** everything else previously B (now with executed-unit
  backing per §2, still not app-runtime).
- **Export window math:** source-fixed (§3) — note this **reopens nothing**
  in EA-01/EA-02 dispositions; it corrects their implementation under
  their own tests' expectations.
- **Overall workflow:** still **not qualified** (export completion,
  timeline editing steps, scrub/seek under load, A/V output integrity).

## 7. Files changed by PRG-02

| File | Change |
|---|---|
| `apps/desktop/src-tauri/src/commands/export.rs` | Frame-window divisor `1000 → 1_000_000` (floor+ceil) + derivation comment (§3). Only production change |
| (temp, outside repo) | CDP probe scripts + generated fixtures under `%TEMP%\opencode\` |

No other source modifications. Shell rebuilt; dev server and shell
processes started for the session were shut down after.

## 8. Residuals / next

- Re-run golden slice on a **production frontend build** to complete
  export step and drive timeline placement/edit/scrub steps (needs
  dispatch-payload reconstruction or UI-level automation).
- Dev-mode Next webpack heap OOM is a developer-workflow risk worth its
  own look (memory settings), separate from product runtime.
- EA-01/EA-02 reports' "compiled-not-executed" caveats are superseded by
  §2 for the suites listed; master addendum below records the correction.

**Status: partial qualification · 1 production defect fixed · not
runtime-qualified overall · not release-qualified.**
