# Native Runtime Recovery & IPC Stabilization — 2026-11-27

Milestone result: **build recovered; native IPC healthy on the fresh executable.
Native health exit gate 5/7 verified; 2 blocked by the test environment.**

No features, menus, tests or expectations were changed. The seven-failure
baseline (`docs/BASELINE_TEST_FAILURES.md`) and the original E2E report
(`docs/DESKTOP_E2E_VERIFICATION.md`) are unchanged and remain historical
evidence. No E2E readiness is claimed from source inspection.

## Stage A — Working tree preserved

| Item | Value |
|---|---|
| HEAD | `d385868470ac18b81ef3370031ceb7f56824c8ac` |
| Branch | `GPUI_conversion` |
| Working tree | 800 status entries: 132 modified, 593 deleted, 71 untracked; 0 stash entries |
| Git operations performed | `status`, `rev-parse`, `remote -v` only |
| Destructive operations | **None** — no pull, reset, checkout, clean, stash, force or commit |

All pre-existing user work is intact.

## 1. Original build failure and root cause

Observed failure from the E2E gate:

```
error: failed to run custom build command for `whisper-rs-sys v0.13.1`
thread 'main' panicked at bindgen-0.71.1/lib.rs:604:27:
  Unable to find libclang: "couldn't find any valid shared libraries matching:
  ['clang.dll', 'libclang.dll'] ... set LIBCLANG_PATH ... (invalid: [])"
```

Dependency versions from `apps/desktop/src-tauri/Cargo.lock`:

| Crate | Version | Role |
|---|---|---|
| `whisper-rs` | 0.14.4 | caption engine dependency (`octavius-captions`, feature `backend-whisper`) |
| `whisper-rs-sys` | 0.13.1 | native whisper.cpp bindings; its build script runs bindgen |
| `bindgen` | 0.71.1 | generates Rust FFI from C headers; requires libclang at build time |
| `clang-sys` | 1.9.1 | dynamic loader for libclang |

**Root cause (established):** `LIBCLANG_PATH` was already set in the environment
to `C:\Users\jishu\AppData\Local\Temp\octavius-tools\libclang\libclang-18.1.1.data\
platlib\clang\native`, but that directory **did not exist**. No `libclang.dll` or
`clang.dll` was present anywhere on the host. The variable's version hint (18.1.1)
was followed.

## 2. LLVM/libclang environment configuration

- Available installers: `winget` (LLVM 18 series not offered; only 22.x/23.x),
  `choco`, `pip`.
- Selected the exact matching official `libclang` wheel from PyPI:
  `libclang==18.1.1` (`libclang-18.1.1-py2.py3-none-win_amd64.whl`, 26.4 MB).
- Extracted and placed its genuine `libclang.dll` (80.1 MB) at the path the
  existing `LIBCLANG_PATH` already names:
  `...\octavius-tools\libclang\libclang-18.1.1.data\platlib\clang\native\libclang.dll`.
- No source dependency was disabled, removed, replaced or downgraded; no build
  error was suppressed. Environment configuration is per-shell, not a system-wide
  change.

Verification that bindgen can load it: `cargo check` then `cargo build`.

## 3. Fresh build result and executable identity

| Item | Value |
|---|---|
| `cargo check` | `Finished dev profile` — `LASTEXITCODE=0`, 0 errors (3 pre-existing warnings) |
| `cargo build --bin octavius-tauri-shell` | `Finished dev profile in 4m 07s` — `LASTEXITCODE=0` |
| Build command | `CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR=D:\octavius-tauri-target cargo build --manifest-path apps\desktop\src-tauri\Cargo.toml --bin octavius-tauri-shell` |
| Executable | `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` |
| Timestamp | 2026-11-27 14:46:30 (previous stale build: 02:50:33) |
| Size | 141,237,248 bytes |
| SHA-256 | `6EA911E47620BD32731AE581C821446E0EBE3B876A00915A9D04A256889AB49B` |
| Freshness check | 0 source files under `apps/desktop/src-tauri/src` are newer than the executable |
| Logs | `native-recovery-cargo-check.log`, `native-recovery-cargo-build.log` |

## Stage C — Native IPC investigation

### Startup probe (fresh executable, stderr)

```
stage=handler-registered t_ms=79
stage=event-loop-enter t_ms=82
stage=setup-enter t_ms=2119
stage=workers-spawned t_ms=20518
stage=window-shown t_ms=20538
stage=ipc-ready t_ms=24043
```

Native runtime initializes and reports IPC readiness at ~24 s. There is no hang
or deadlock: setup, GPU warm-up and window creation all complete.

### Callback lifecycle errors — source of "Couldn't find callback id"

`bridge/native-invoke.ts:16-21` documents the mechanism: Tauri's `core.js` logs
that message when the frontend reloads while Rust is running an async operation;
the JS callback id dies and the `invoke()` promise never settles.

- Stale run: the shell was launched immediately after Next.js reported
  `Ready in 1907ms`; the page itself then compiled for **35.2 s**, with repeated
  `GET /` reloads and multiple callback-id errors, followed by 60 s timeouts.
- Fresh run: the dev server was warmed with an explicit `GET /` request
  (`HTTP 200 in 24.1s`, `GET / 200 in 22.0s`) **before** launching the shell.
  Callback-id error count: **0**. Timeout count: **0**. Subsequent requests
  were `GET / 200` in 38–454 ms with no further recompilation, confirming the
  page stayed loaded while native operations were in flight.

**Established for these runs:** the callback errors and resulting unsettled
promises were triggered by frontend reloads during in-flight native calls, due
to launching against an uncompiled dev server. Warming the server removes the
symptom. This does not prove it was the only contributing factor; the stale
binary may also have contributed, but the fresh build used the same procedure
with a warm server and showed no errors.

No timeouts were increased; `DEFAULT_INVOKE_TIMEOUT_MS` remains 60,000 ms.

### Native command registration and naming

Command names used by the frontend match the Rust-side handlers observed in the
fresh shell's tracing output. In particular, `[NATIVE-PREVIEW][DISPATCH] ...
via=dispatch` shows `octavius_dispatch` reaching the native reducer and
incrementing the authoritative revision (`rev=1->1`, then `rev=1->2`). No
name-mismatch or serialization error appears in either log.

## Stage D — Native health verification

Observation window: 20 s after launching the fresh executable against the warm
dev server. Exact per-call millisecond latency is **not instrumented** in the
shipping code; values below are either measured from native trace timestamps or
bounded by the observation window. Nothing is reported as precise when it is not.

| Command | Invoked | Completed | State persisted | Result / latency evidence |
|---|---|---|---|---|
| `octavius_ping` | Yes — boot ping from `native-event-bridge.ts:125` | Yes — no timeout/rejection logged | N/A (liveness) | PASS. Bounded <24 s (ipc-ready at 24,043 ms); exact ms unavailable. |
| `octavius_project_hydrate` | Yes — boot hydrate from `native-persistence-client.ts:110` | Yes — no error; editor rendered a hydrated empty project | Observed hydrate, no user mutation tested | PASS. Bounded <24 s. |
| `octavius_assets_init` | Yes — boot asset init | Yes — `[STORAGE] Canonical assets_base initialized to AppData` at 09:18:41.367 | Native asset base initialized | PASS. Bounded <24 s; native log line at ~2.1 s after process entry. |
| `octavius_dispatch` | Yes — `SET_SELECTION`, `SET_FONTS` | Yes — both logged `applied` | **Yes** — `rev=1->1` then `rev=1->2` in the native store | PASS. Trace timestamps 09:19:03.592 and 09:19:03.846. |
| `octavius_undo_redo_state` | Yes — boot history seed + revision mirror | Yes — no error (stale run logged `native-revision-mirror history refresh failed`) | Not mutated by a user action | PASS. Bounded <24 s. |
| `octavius_render_frame` | Yes — `req=1 reason=revision` | Yes — `done frame=#0 total=67.7ms ... path=gpu png=4KB` | Read-only frame output | PASS. **Measured 67.7 ms end-to-end.** |

Error counts in the fresh dev log over the whole window:
`timed out: 0`, `Couldn't find callback: 0`, `native .* failed: 0`,
`scrub failed: 0`, `media reconciliation failed: 0`.

The stale executable, by contrast, logged 60 s timeouts for `octavius_ping`,
`octavius_project_hydrate`, `octavius_undo_redo_state`, `octavius_dispatch`,
`octavius_assets_init` and `octavius_render_frame`.

**Native health exit gate: 5/7 verified.** The two unverified items are exact
per-command latencies for liveness/history calls and a user-driven persistence
mutation; both are blocked by the input limitation below, not by a native error.

### Test-environment limitation

This session cannot reliably deliver mouse/keyboard input to the Tauri window:
`WindowFromPoint` reports the invisible `WindowsTerminal` harness overlay at
every attempted coordinate, even after minimizing it and the other windows.
Consequently no user-driven state mutation (Add Track, workspace save, media
selection) could be performed. This is a verification limitation, not evidence
of a product defect.

## Stage E — Media import investigation (partial)

Not reached as an interactive test: media selection requires GUI input, which is
blocked above. Source-level findings only:

- The stuck labels are produced by `features/browser-agent/host-state.ts:141-157`
  — `readiness: "starting"` → "Starting the browser…", `readiness: "visible"` →
  "Waiting for the page to respond…". They are browser-agent readiness states,
  not import progress states.
- In the stale run the browser eventually produced a Chrome-for-Testing window
  and a native Open dialog, but selecting a real media path left the Media panel
  empty. In the fresh run, no "Starting the browser…" label appeared at boot.
- No conclusion is drawn about whether the earlier import stall was an
  independent browser bug or a downstream symptom of the dead IPC channel.
  Nothing was changed in the import path.

## Remaining blockers

1. GUI input capture in this harness prevents user-driven mutation tests and a
   repeat of the 30-case checklist.
2. Per-command millisecond latency for ping/hydrate/assets_init/undo_redo_state
   is not instrumented; only bounded windows are reported.
3. A real persistence round-trip (mutate → save → restart → reload) is unverified.
4. Media import registration is unverified on the fresh build.
5. The original 30-case report must be repeated with a new build identity; the
   old result remains historical.

## Root causes established vs hypotheses

| Finding | Classification |
|---|---|
| Build failure: `LIBCLANG_PATH` pointed at a nonexistent directory; no libclang on host | **Established** (log + filesystem + successful rebuild) |
| Callback-id errors caused by frontend reloads during in-flight invokes | **Established for the observed runs** (source comment + stale 35.2 s compile vs warm 22.0 s run: 0 errors) |
| Fresh executable has no native IPC timeouts | **Established** (zero error lines, successful dispatch and 67.7 ms render trace) |
| Stale binary's protocol/source mismatch contributed to the timeouts | **Hypothesis** — not separable from the reload effect in these runs |
| Media import hang was solely caused by dead IPC | **Hypothesis** — not tested after recovery |

## Recommended next milestone

Repeat **Desktop E2E Verification** on the fresh executable (SHA-256 above) in an
environment where GUI input can be delivered — either an interactive operator run
or a host without the terminal overlay. Warm the Next.js dev server completely
before launching the shell. Retain the original E2E report as historical
evidence and produce a new report with the fresh build identity. Only after that
should baseline reliability failures #2/#3/#5/#7 be triaged.

**STOP. No unrelated remediation or feature work was started.**
