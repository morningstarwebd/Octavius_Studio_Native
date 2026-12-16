# EXECUTION ORDER 01 — CLOSURE ADDENDUM

**Supersedes:** risk items 1 and the CI-gate gap recorded in `EXECUTION_01_COMPLETION_REPORT.md` §§6–8.
**Batch under review:** `0ce17d349fd7cfddb7dd56130178859d8ad7d155` — Transit DAW removal, cpal fork retained.
**Scope:** close the three items the review left open before the Craft dependency batch. No product code was changed in this follow-up; the only repository additions are a CI gate, its workflow, and this evidence.

## Closure status

| Review item | Status | Evidence |
|---|---|---|
| Full `octavius-playback` suite after the change | **CLOSED on this host** (partitioned, not single-process) | 253/253 unique tests covered; 244 pass / 8 pre-existing fail / 1 ignored / 0 new |
| CI gates for the EO01 invariants | **CLOSED** (implemented + locally validated; GitHub run not yet observed) | `scripts/ci/vendored-deps-gate.mjs` + `.github/workflows/engine-workspace-gate.yml` |
| Editor unaffected / end-to-end editor playback session | **NOT CLOSED** — environmental blocker | `smoke_startup` reaches `event-loop-enter`, then stalls inside Tauri/WebView2 window creation; no full interactive playback session possible |

---

## 1. Full `octavius-playback` verification after the removal

A single-process run of the whole 253-test suite still cannot complete on this 8 GB host: three attempts aborted with `memory allocation of 8294400 bytes failed` / exit `0xc0000409`, and a serial attempt was impractically slow (`engine_playback_test_after_full_attempts.md`, `engine_playback_test_after_serial_partial.log`). **This is a host-memory limitation, not a test result.**

The suite was therefore verified by running the already-built test binary (`D:\octavius-tauri-target\debug\deps\octavius_playback-efcf582ed6925675.exe`) in disjoint module partitions. The earlier audio-device subset (94 tests) plus 12 filtered partitions cover every one of the 253 baseline test names exactly once (union checked against the baseline name list).

- Aggregate: **244 passed, 8 failed, 1 ignored, 0 new failures** (`baseline/playback_after_partitioned_summary.txt`).
- The 8 failures are a strict subset of the 10 pre-existing baseline failures: 4 in `audio_session`, 3 in `scene`, 1 in `transition_chain`.
- The 2 baseline failures not reproduced after the change were both in `export_chain` (`export_project_to_mp4_smoke_runs_through`, `export_with_progress_reports_monotonic_frame_counts`) — they passed in the serial rerun. `export_chain` had to be run with `--test-threads=1` because 4 threads reproduced the host OOM; serial: 8/8 pass in 56.60 s.
- Partition artifacts: `baseline/playback_partition_*.log`, `baseline/playback_partition_summary.txt`, `baseline/playback_partition_remaining.txt`, `baseline/playback_after_partitioned_summary.txt`.

This establishes post-change parity of the complete playback test suite on this host. It does **not** establish a long-duration interactive playback session (see §3).

## 2. CI gate implementation

**New file `scripts/ci/vendored-deps-gate.mjs`** (Node ESM, zero dependencies) pins the EO01 invariants statically:

- engine workspace members contain no `transit-*` / `craft-docpath` entry;
- engine and shell `[patch.crates-io] cpal` paths are `../vendor/cpal` and `../../../rust/vendor/cpal`;
- shell manifest has no retired dependency lines and still enables `octavius-playback` feature `audio-device`;
- `rust/vendor/cpal/Cargo.toml` is `cpal` 0.16.0 and all 89 files hash to the pinned canonical tree digest (`68c8340e83662d78eb13e20f83eb152148dfc080f2de58a99a0f7ff5aa0d8108`);
- both lockfiles resolve no retired packages and still lock `cpal` 0.16.0;
- `octavius-playback` keeps optional `cpal` and `audio-device = ["cpal"]`;
- the four retained attribution/licence records exist and `TRANSIT-ATTRIBUTION.md` still matches `attribution-baseline.json`.

**Validation (re-run at closure):**
- `node scripts/ci/vendored-deps-gate.mjs --self-test` → **PASS, 9/9** fixture scenarios (including tampered fork bytes, extra fork file, retired workspace member/dependency/lock entry, moved patch path, tampered attribution, removed `audio-device`).
- `node scripts/ci/vendored-deps-gate.mjs` → **PASS, 13/13 checks**, exit 0.

**New workflow `.github/workflows/engine-workspace-gate.yml`** runs on push and PR with three jobs:
1. `vendored-deps-gate` — runs the gate's self-test and the real gate on Ubuntu with Node 20.
2. `workspace-metadata` — `cargo metadata --locked` on both workspaces, then `cargo tree --locked --workspace` greps for retired package names.
3. `editor-typecheck` — pnpm 10 / Node 22, `pnpm install --frozen-lockfile`, `pnpm typecheck`.

Local equivalents re-run at closure: `cargo metadata --locked` engine **exit 0**, shell **exit 0**; `cargo tree --locked` retired-package matches engine **0**, shell **0**. The workflow has **not** been executed by GitHub Actions and its YAML was not parser-validated locally (no PyYAML installed); its commands were validated individually as above.

## 3. Editor / shell cold-start smoke: attempted, blocked by environment

`cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --test smoke_startup -- --nocapture --test-threads=1` was run with the corrected environment (`LIBCLANG_PATH` pointing at the working `clang\native`, GStreamer/FFmpeg binaries on PATH in Unix form, plugin path/scanner, FFmpeg overrides). Compilation succeeded (`Finished test profile in 5m46s`); the test then failed after 90.93 s:

```
test cold_start_reaches_window_shown ... FAILED
  cold start never reached window-shown within 90s
  last probe stages: handler-registered (t_ms=14), event-loop-enter (t_ms=15)
smoke_startup exit=101
```

Evidence from direct launches of the same real binary (with the same environment):

- a native window with title `Octavius Studio` **is created** (`MainWindowHandle != 0`), and five WebView2 child processes start;
- the shell main thread is effectively idle (15.6 ms CPU over a 3 s window) and the probe never records `setup-enter`;
- no renderer process appears; the stall is inside Tauri 2.11.5 / wry 0.55.1 WebView2 window creation, **before** the application's `setup` closure and therefore before any Octavius product code in that path;
- ruled out by controlled launches: missing GStreamer DLLs on PATH (fixed), missing frontend server (a local HTTP server on `localhost:3000` returned 200, still stalled), corrupted WebView2 profile (fresh profile created, still stalled), WebView2 GPU initialisation (`--disable-gpu`, still stalled), command-sandbox restrictions (unsandboxed launch, still stalled);
- commit `0ce17d34…` changed **no** shell source, config, build script or test: under `apps/desktop/src-tauri` only `Cargo.toml` and `Cargo.lock` changed. The removed crates had zero dependency edges into the shell.

**Conclusion:** the cold-start smoke failure is an environment/WebView2 interaction on this host, not an observed regression from the Transit removal. It is nevertheless a real gap: **a complete interactive end-to-end editor playback session with user media remains unverified**, and must be run on a machine where the shell window reaches `window-shown` (and `ipc-ready`). Artifacts: `baseline/shell_smoke_startup_after.log`, `/tmp/shell_direct2.log` … `/tmp/shell_direct6.log`, probe logs `%TEMP%\octavius-startup-<pid>.log`.

Environment side effect: the app's WebView2 data directory was preserved as `%LOCALAPPDATA%\studio.octavius.editor\EBWebView.bak-20261217-0335`; a fresh `EBWebView` directory was created by the test launches. Nothing was deleted.

## 4. Evidence correction carried into the report

The canonical cpal fork digest in `EXECUTION_01_COMPLETION_REPORT.md` and in `cpal_tree_digest_before/after.txt` was corrected to the portable form (sorted POSIX relative paths, `sha256(rel + NUL + bytes + NUL)`): `68c8340e83662d78eb13e20f83eb152148dfc080f2de58a99a0f7ff5aa0d8108` both at `HEAD~1` (old path) and at `rust/vendor/cpal` after the move. The earlier Windows-separator digest (`5b25af64…`) was OS-specific and is superseded.

## 5. EO01 verdict after closure work

- Transit removal: **accepted and unchanged**; no revert, no repeat audit.
- Playback suite after removal: **verified by partition, 0 new failures**.
- CI gates: **implemented and locally validated**; CI has not yet run them on GitHub.
- Full editor/playback end-to-end session: **outstanding environmental limitation**, explicitly not claimed.
- Next deletion batch (`craft-audio` → `craft-media` → `craft-xml`) **not started**; awaits review of this closure evidence and separate approval.
