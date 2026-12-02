# Environment Recovery — Evidence and Required Operator Actions

## Blocker 1 — libclang for `whisper-rs-sys` / bindgen

Evidence:

- `LIBCLANG_PATH = C:\Users\jishu\AppData\Local\Temp\octavius-tools\libclang\libclang-18.1.1.data\platlib\clang\native`
- `Test-Path $env:LIBCLANG_PATH` → **False** (the directory does not exist).
- Recursive search for `*.dll` under `octavius-tools\libclang` → no results.
- Searches of `C:\` and `D:\` for `libclang.dll` / `clang.dll` → no results.
- `whisper-rs-sys` build panics: *"Unable to find libclang … set the LIBCLANG_PATH environment variable"*.
- Rust toolchain: rustc/cargo 1.97.1. `bindgen` in use: 0.71.1.

Diagnosis: the environment variable is stale — it points at a Python `libclang` wheel layout that is not installed. This is an environment configuration issue, not a repository defect.

Required operator action (NOT executed — installation requires authorization):

1. Install a compatible libclang, e.g. `python -m pip install libclang==18.1.1`.
2. Locate the DLL: `<site-packages>\clang\native\libclang.dll`.
3. Set `LIBCLANG_PATH` to that directory in the build environment.
4. Verify with a full default-feature `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml`.

Prohibited workarounds (per execution contract): do not permanently disable `backend-whisper`, do not edit `Cargo.toml`/`Cargo.lock` to bypass the dependency, do not claim a feature-gated check is a full build. All verification builds used a temporary manifest patch; manifest and lock were restored and verified clean.

## Blocker 2 — Windows memory / `STATUS_STACK_BUFFER_OVERRUN`

Evidence:

- Physical RAM: 8029 MB total, **0 MB free** at measurement.
- Virtual: 20317 MB total, **0 MB free**.
- Pagefile `C:\pagefile.sys`: 12288 MB allocated, 1980 MB in use, peak 3378 MB.
- Largest consumers include multiple VS Code and Brave processes and three `opencode` processes (commit 546–924 MB each), plus Memory Compression at ~937 MB working set.
- `cargo check` of `octavius-tauri-shell` (same crate set) **passes**.
- `cargo test --lib preview_pipeline` fails while compiling `ner-runtime` with exit code `0xc0000409` (`STATUS_STACK_BUFFER_OVERRUN`), with default jobs **and** with `CARGO_BUILD_JOBS=1`.

Diagnosis: the same crates compile in check mode; the failure appears only while building the test harness/codegen under a machine with zero free physical and virtual memory. This is consistent with resource exhaustion, not a demonstrated stack defect. No stack-size change was made without evidence.

Required operator action:

1. Close unrelated memory-heavy applications (VS Code windows, Brave tabs, idle `opencode` sessions).
2. Confirm available physical/virtual memory is non-trivial.
3. Retry the shell test build **once** with `CARGO_BUILD_JOBS=1`.
4. If it still fails, capture the full compiler invocation and process exit status for stack-defect analysis; do not repeat identical builds.

## Blocker 3 — Runtime capture

Prebuilt `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` exists (140 MB) but predates Phase 0 instrumentation and cannot be used for Phase 1. There is no authorized GUI capture harness in this environment; Playwright is prohibited by the execution contract. Operator-driven capture procedure is documented in `PHASE_1_BASELINE.md`.
