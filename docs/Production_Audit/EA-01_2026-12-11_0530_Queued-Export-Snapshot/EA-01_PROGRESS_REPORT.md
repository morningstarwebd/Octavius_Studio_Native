# EA-01 Progress Report — Queued Export Project-State Inconsistency

| Field | Value |
|---|---|
| Implementation | EA-01 (from `docs/Production_Audit/Audit_01.md`) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 05:30:49 +05:30 (IST) |
| Implementation edits completed | 2026-12-11 05:09–05:10 IST (file mtimes: `export.rs` 05:09:57, `worker_clock_tests.rs` 05:10:05, `tauri-export-adapter.ts` 05:10:05) |
| Session | Single agent session (Muse Ember), interrupted once by a server restart and resumed |
| Status | **Implemented · Compiled · Tests compiled but NOT executed (missing GStreamer runtime DLLs) · Not runtime-qualified** |
| Next step | Awaiting human review of this EA-01 output before EA-02 is authorized. EA-02 **not** started. |

> Exact session start time was not recorded; times below are taken from file timestamps
> and command outcomes, not reconstructed.

## 1. Defect (as confirmed in Audit_01)

The UI calculates the export range and stages mattes before submission
(`use-download-state.ts`). The native worker subsequently cloned the **live**
project when it claimed the queued job (`export.rs`, old claim block:
`unwrap_or_else(|| st.store.lock().project.clone())`). It then derived the
export window (explicit range → live `project.ui.mark_in/mark_out` fallback,
clamped to live natural end) and the matte provider
(`provider_for_project(&project)`) from that live clone. Any edit made while
a job waited in the FIFO queue therefore silently changed the rendered
contents, range and matte references away from the revision used to stage
mattes and compute the range.

## 2. Root cause

Two different project revisions were in play for one job:

- **Submission revision** — TS snapshot range + staged matte files (immutable,
  published before submission).
- **Claim revision** — Rust worker re-read the live store at claim time and
  used it for contents, marks/range derivation, and matte references.

## 3. Fix implemented

Submission now freezes one immutable project revision; claim, window
resolution, scene/audio snapshot construction, and matte-provider
construction all derive from that same object. No live-store read remains on
the claim path.

- `queue_native_export` calls new `freeze_submission_project(&state, project_override)`
  at submission: an explicit override (historical-version export) is used
  as-is; otherwise the store project is cloned **at submit time**.
- `ExportRequest.project_override: Option<Project>` replaced by
  `submitted_project: Project` (non-optional — the worker cannot fall back
  to the live project).
- Worker claims via new `claim_next_export(&mut ExportQueue)`, returning
  `(job, request, req.submitted_project.clone())`.
- Worker window logic extracted verbatim into
  `resolve_export_window(project, range_in, range_out, fps, fallback_duration)`,
  always called with the frozen snapshot.
- Queue behaviour, single-flight `start_next`, cancellation tokens, progress
  events, watchdog, exactly-once settlement unchanged.

## 4. Exact changes

`git diff --stat`: 3 files, 261 insertions, 53 deletions.

| File | Change |
|---|---|
| `apps/desktop/src-tauri/src/commands/export.rs` | `submitted_project` field replacing `project_override`; new helpers `freeze_submission_project`, `resolve_export_window`, `claim_next_export`; freeze at submission in `queue_native_export`; worker claim + window use frozen snapshot; 3 EA-01 regression tests in `path_tests` |
| `apps/desktop/src-tauri/src/tests/worker_clock_tests.rs` (lines 275–277) | `ExportRequest` initializer updated to the new field (`create_empty_project("queue-test")`) |
| `apps/editor-ui/src/features/editor/render/tauri-export-adapter.ts` (lines 16–19) | Comment-only: removed stale "snapshots the live Store project at claim time" description |

No TS behaviour change (`use-download-state.ts` untouched). No unrelated
refactoring. No full production build run.

## 5. Tests added (all in `export.rs` `path_tests`)

1. `queued_export_uses_submitted_snapshot_after_live_edit_ea01`
   Submit → mutate live marks (1000–3000 ms → 5000–9000 ms), clip name, and
   matte version (2 → 9) → claim → assert claimed contents, marks
   (1000/3000), matte version (`collect_matte_versions` = `set-1@2`) are the
   submitted revision, and window resolves to `(30, 90, 60)` frames @30fps —
   not `(150, 270, …)` from the live-edited marks.
2. `queued_export_without_edits_renders_submission_revision_ea01`
   Normal path: no edits between submit and claim; explicit submitted range
   0–1000 ms wins over marks → `(0, 30, 30)`.
3. `historical_override_is_frozen_as_the_submitted_snapshot_ea01`
   Explicit override beats the live project at freeze (matte v7 retained).

## 6. Attempt log

| # | Attempt | Result |
|---|---|---|
| 1 | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets` | **Failed (environment):** `whisper-rs-sys` build script — libclang not found. Machine `LIBCLANG_PATH` pointed at a wiped temp dir (`%TEMP%\octavius-tools\libclang\...`). Pre-existing environment decay, unrelated to the change. |
| 2 | Locate a usable `libclang.dll` | Stale temp dir confirmed gone. Found `libclang.dll` in the Python clang package: `C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native`. |
| 3 | `cargo check --all-targets` with corrected `LIBCLANG_PATH` (invocation-local) | Interrupted by agent server restart — no result. |
| 4 | Resume: verified edits intact (`git diff --stat`, 3 files), reran `cargo check --all-targets` | **Pass — exit 0** ("Finished dev profile"; pre-existing warnings only, including 419 in the lib-test target). |
| 5 | `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml ea01` | Test binary compiled, then **failed to start**: `STATUS_DLL_NOT_FOUND (0xc0000135)`. |
| 6 | Identify missing runtime DLL | PE import scan of the test exe shows static imports of GStreamer runtime (`gstreamer-1.0-0.dll`, `gstapp-1.0-0.dll`, `gstbase-1.0-0.dll`, `gstvideo-1.0-0.dll`, `glib-2.0-0.dll`, `gio-2.0-0.dll`, `gobject-2.0-0.dll`). Searched `C:\`, `D:\`, MSYS2 (`C:\msys64`), Program Files, `C:\tools`, `%TEMP%\octavius-tools` — **GStreamer runtime is absent machine-wide** (the prior tools dir was wiped, same decay as libclang). No dumpbin available. |
| 7 | Final diff review (`git diff` inspected hunk-by-hunk) | Clean: submission freeze, claim helper with no live fallback, window helper semantics identical to prior inline code, no unrelated hunks. Pre-existing claim-edge behaviour preserved (job with missing request still claims `Running` then exits loop — unchanged). |

**Total attempts: 7** (1 failed check, 1 environment hunt, 1 interrupted check,
1 successful check, 1 blocked test run, 1 DLL hunt, 1 diff review).

## 7. Verification results — honest status

- `cargo check --all-targets` (shell crate): **PASS, exit 0** — includes
  compiling test code.
- `cargo test … ea01`: **NOT EXECUTED** — binary cannot start without the
  GStreamer runtime DLLs. The 3 EA-01 tests are compiled, not run. No pass
  is claimed.
- No runtime export qualification is claimed from unit tests.
- Frontend: comment-only change; no frontend tests run.

## 8. Known limitations (recorded, not fixed — out of EA-01 scope)

- The freeze captures the Rust store at IPC submission. The TS snapshot and
  staged mattes are prepared just before submission from the TS store;
  agreement between the two stores at that instant still relies on the
  existing bridge sync. Edits during the brief staging transfer itself are
  outside the queued-wait window closed by this fix.
- `export.rs` was already ~857 lines before this change (pre-existing excess
  over the 400-line guideline); additions are the helpers plus tests. No
  extraction performed, per minimal-scope instruction.
- To actually execute the EA-01 tests, restore the GStreamer runtime
  (e.g. re-provision the tools dir or install GStreamer MSVC runtime and put
  its `bin` on PATH), then rerun: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml ea01`.

## 9. State summary (eight-state rule)

Implemented · Unit-tested: **compiled only, execution blocked by missing
GStreamer runtime** · Contract-tested: no · Integration-tested: no ·
E2E-tested: no · Independently audited: no (diff self-reviewed) ·
Deferred: test execution pending GStreamer runtime ·
Not implemented: nothing from the EA-01 brief is knowingly omitted.

**Stopping here. EA-02 has not been started and will not be until this
EA-01 output is reviewed and authorized.**
