# Gate A — real Tauri IPC boundary closure design

**Status: DESIGN ONLY — awaiting review. No implementation has been performed.**
Scope: P0-2 (path containment) and P0-7 (dialog capability) at the *registered
command* boundary. Existing handler-only tests remain green and are retained.

## 1. Actual command registration paths

- `apps/desktop/src-tauri/src/app.rs:136-401` — one inline
  `builder.invoke_handler(tauri::generate_handler![…])`; completion marked at
  `:402`. `main.rs:4-5` only calls `octavius_tauri_shell::run()`;
  `lib.rs:142-143` re-exports it.
- Relevant registrations:
  - recovery: `octavius_vcs_scan_recovery` `:159`, `octavius_vcs_recover_candidate`
    `:160`, `octavius_vcs_discard_recovery_candidate` `:161`,
    `octavius_vcs_trigger_recovery_snapshot` `:162`;
  - project I/O: `octavius_project_io_begin` `:176`, `octavius_project_save`
    `:177`, `octavius_project_save_current` `:178`, `octavius_project_load` `:179`;
  - export: `octavius_export_start` `:307`, `octavius_export_capabilities` `:308`,
    `octavius_export_status` `:309`, `octavius_export_cancel` `:310`,
    `octavius_export_clear` `:311`, `octavius_export_save` `:312`.
- `export_artifact_for_job` (`export.rs:18`) and `promote_export_file`
  (`export.rs:46`) are `pub(crate)` helpers, **not commands**.
- **Drift risk:** there is no shared builder factory. A test harness must repeat
  the full `generate_handler!` list; if it drifts, the test proves a *different*
  surface. Mitigation: a compile-time test that parses `app.rs` (as
  `verify/bridge-wiring-gate.mjs:84-94` already does) and asserts the tested
  literals are present in the registered set.

## 2. How argument deserialization occurs

- Tauri 2.11.5 (`apps/desktop/src-tauri/Cargo.lock:6713-6717`); shell manifest
  `Cargo.toml:30` enables only `protocol-asset`. No `[dev-dependencies]`, no
  `.cargo/config*`.
- `tauri::test` is gated `#[cfg(any(test, feature = "test"))]`
  (`tauri-2.11.5/src/lib.rs:1098-1100`); feature `test = []` adds no crates
  (`tauri-2.11.5/Cargo.toml:123`). Tauri's own `cfg(test)` is false when compiled
  as our dependency, so downstream must enable the feature.
- `get_ipc_response` (`tauri-2.11.5/src/test/mod.rs:296-313`) calls
  `Webview::on_message` with an `InvokeRequest` and blocks on the response. Real
  flow: invoke-key check (`webview/mod.rs:1746-1762`) → `InvokeMessage::new`
  (`:1779-1785`) → ACL + remote-origin guard (`:1787-1852`) →
  `manager.run_invoke_handler` (`:1907-1912`) → generated `match` on command name
  (`tauri-macros…/command/handler.rs:174-182`) → camelCase key derivation
  (`command/wrapper.rs:505-529`) → `CommandArg::from_command` → serde JSON
  deserialization (`ipc/command.rs:62-105`; missing key errors; `Option` → None
  at `:134-145`) → `State<T>` from managed state (`state.rs:60-70`).
- **This is a genuine IPC boundary** (name lookup, key casing, serde, ACL/origin,
  managed-state injection, JSON response). Existing tests instead call functions
  directly through an `unsafe transmute::<&AppState, State<AppState>>`
  (`src/tests/recovery_ipc_tests.rs:16-25`,
  `src/tests/project_io_capability_tests.rs:13-18`) and bypass all of it.
- No public non-test API exists for invoking a registered command with JSON args:
  `Webview::on_message` is public (`webview/mod.rs:1742`) but a headless
  `Webview` requires `MockRuntime` from `tauri::test`; `InvokeMessage::new` is
  `pub(crate)`; `State` has a private field.

## 3. How commands access application state

- `AppState` at `state/core.rs:43-309`; `project_io_caps` at `:296-298`,
  `current_project_path` `:294-295`, `assets_base` `:104-108`, `vcs_engine`
  `:299-300`, `saved_revision` `:301-302`.
- `AppState::new()` `:321-442` creates the capability registry at `:433`;
  `app.rs:47` constructs, `:53` calls `.manage(state)`, setup reads it at `:67`.
- Command args declare `State<'_, AppState>`; Tauri injects via the managed map
  (`state.rs:60-70`). A mock harness must `.manage(AppState::new())` and override
  `assets_base` / `current_project_path` per test.

## 4. How authorization is enforced

- **P0-2:** `octavius_vcs_discard_recovery_candidate` (`vcs.rs:523-535`) reads
  `state.assets_base`, calls `validate_recovery_candidate`
  (`recovery_paths.rs:17-48`: canonicalize root + candidate, `starts_with(root)`,
  basename `SNAPSHOT_FILE`, direct-child requirement) before `remove_dir_all`.
- **P0-7:** save/load consume a capability *before* any filesystem I/O
  (`project.rs:127-130`, `:179-182`); `save_current` reads only Rust's retained
  path (`project.rs:137-145`); `octavius_export_save` derives the source from a
  job id (`export.rs:874-877`), never from a renderer string.
- **Gap:** none of this is currently reached through name dispatch / serde. A
  direct IPC caller with malformed or wrong-cased keys must be shown to fail
  closed at the boundary.

## 5. Capability tokens: issue, validate, consume

`state/project_io_caps.rs`:
- TTL `5 min` `:15`; operation binding `ProjectIoOperation::{Save,Load}` `:17-39`
  (`from_command` accepts `"save"`, `"open"|"load"`, fails closed otherwise).
- `issue()` `:78-95`: sweeps expired, `Uuid::new_v4()`, returns opaque token +
  basename-only `display`, stores path/operation/expiry.
- `consume()` `:100-118`: **removes first** (single-use; failures invalidate),
  then checks expiry, then operation mismatch. TTL override `set_ttl_for_test`
  `:145-148` is `#[cfg(test)]` — tests must live in the shell lib crate's test
  modules, not external `tests/` files.
- In-module tests `:151-212` cover opacity, single-use, wrong-operation,
  expiry, path-shaped input.

## 6. Native dialogs in the consent flow

- `project.rs:50-70`: `rfd::FileDialog` with project filter, `save_file()` /
  `pick_file()`, `Ok(None)` on cancel, then `validate_save_target` `:75-94` /
  `validate_load_target` `:99-113`, then cap issue.
- `export.rs:888-895`: `rfd` save dialog, `Ok(None)` on cancel, then
  `promote_export_file` `:46-70`.
- `rfd` 0.14.1 has no mock/test backend; the consent moment cannot be injected
  headlessly. Post-dialog validators and promotion are separately unit-tested,
  but that is **not** a dialog cancellation test.

## 7. What can be tested headlessly

With `tauri::test` enabled: command-name dispatch, camelCase/missing/malformed
argument rejection, managed `State` injection, local-vs-remote origin guard,
`octavius_project_io_begin` with an **invalid** operation (fails before any
dialog), `octavius_export_save` with an unknown/non-Done job id (fails before
dialog), all P0-2 containment cases through the registered handler, full
capability lifecycle (valid/mismatch/expired/replay/substitution), and
frontend↔backend name/argument parity when combined with the existing TS
contracts and `verify/bridge-wiring-gate.mjs`.

## 8. What requires an interactive Windows application

- Real `rfd` save/open/cancel consent, invalid selected path from a dialog,
  destination replacement prompts, permission-denied.
- Real WebView2 / `window.__TAURI_INTERNALS__.invoke` / `core.js` serialization
  and real `tauri.conf.json` capabilities (`mock_context` uses an empty ACL).
- Packaged-app frontend-to-backend authorization in situ (overlaps Gate C).

## 9. Proposed test architecture

1. **Manifest decision (requires approval):** add
   `[dev-dependencies] tauri = { version = "2", features = ["test"] }` to
   `apps/desktop/src-tauri/Cargo.toml`. Feature is empty; no new transitive
   crates and normally no lockfile change. Adding `"test"` to the normal
   dependency is rejected because it would expose unstable test APIs in release.
   If this change is not approved, Gate A can only remain PARTIAL — there is no
   alternative headless route.
2. New `src/tests/ipc_boundary_tests.rs` (lib-crate `cfg(test)`, so TTL override
   is available). Build a mock app with `mock_builder()`,
   `.invoke_handler(tauri::generate_handler![…])` repeating the exact `app.rs`
   list, `.manage(AppState::new())`, then create a webview with
   `WebviewWindowBuilder` and send `InvokeRequest { cmd, body:
   InvokeBody::Json(json!({…})), invoke_key: INVOKE_KEY, url: local origin, … }`
   via `Webview::on_message`, collecting the responder synchronously. Prefer a
   small local helper over `get_ipc_response` if a timeout guard is needed
   (`get_ipc_response` blocks forever on a missing responder).
3. Reuse existing PID-scoped temp helpers and `AppState` overrides from
   `recovery_ipc_tests.rs` / `vcs_write_failure_tests.rs`. Keep all ~1183 shell
   tests green.
4. Add a source-parity test asserting every IPC-tested command literal is in
   `app.rs`'s registered set and in the TS client contract.
5. Dialog tests deferred to Gate C / interactive harness; do not simulate
   cancellation in a handler unit test and call it dialog coverage.

## 10. Unavoidable limitations

- `tauri::test` is officially unstable; `MockRuntime` executes tasks inline and
  does not model a real event loop.
- `mock_context` has no real ACL/capabilities and no frontend assets.
- Handler-list duplication is a drift risk unless the parity test is kept.
- Native dialog consent/cancel cannot be proven without an interactive app.
- Wrong invoke key makes `get_ipc_response` hang; tests must supply
  `INVOKE_KEY` and guard blocking calls.
- No claim of WebView2/transport-level verification until Gate C succeeds.

## Gate A acceptance (unchanged from programme)

Registered-command invocation, argument deserialization, boundary authorization,
all P0-2 cases, P0-7 lifecycle cases, frontend-to-backend authorization, and
native-dialog consent/cancellation through an appropriate integration or
packaged-app test. If any is prevented, record the exact limitation and retain
PARTIAL.

---

## 11. Gate A implementation record (2026-11-27)

### Working-tree inventory clarification
`git status --porcelain=v1` reports **one line per entry** (e.g. an untracked
directory collapses to one `?? dir/` line; a file staged then modified again is
one `MM` line). The separate commands counted individual files and double-counted
`MM` entries, so the figures do not add up:
- porcelain lines now 852; staged numstat lines 597; unstaged numstat lines 175;
  untracked paths 182. 597 + 175 + 182 = 954 because `MM` files appear in both
  numstat counts and each untracked directory expands to many paths in
  `git ls-files --others`. The porcelain line count is the unambiguous baseline.
- Concurrent external edits continued during implementation (captions/clipping,
  docs, TS build files, Cargo.lock). None were touched. Cargo.lock was restored
  to the session-start bytes (SHA-256 `7CA31B92…4B5A`, diff 34/0) after every
  cargo invocation.

### Files changed for Gate A
- `apps/desktop/src-tauri/Cargo.toml` — added a `[dev-dependencies]` entry
  `tauri = { version = "2", features = ["test"] }` (+8 lines). Production
  dependency at line 30 remains `tauri = { version = "2", features =
  ["protocol-asset"] }`; no release feature change, no unrelated dependency
  update, no lockfile change retained.
- `apps/desktop/src-tauri/src/app.rs` — extracted the inline `generate_handler!`
  list into a single `octavius_registered_commands!()` macro expanded by both the
  production builder and the test harness. **No command added or removed** (264
  entries). 104 entries that take `AppHandle<Wry>` (including the three
  historical-preview commands) carry `#[cfg(not(test))]` so the same source list
  compiles under `MockRuntime`; production cfg keeps all 264.
- `apps/desktop/src-tauri/src/tests/ipc_boundary_tests.rs` — new, 17 tests.
- `apps/desktop/src-tauri/src/tests/mod.rs` — registers the new module.

### Exact commands and results
- `LIBCLANG_PATH=…\clang\native CARGO_INCREMENTAL=0 RUSTC_BOOTSTRAP=1 RUSTFLAGS="-Zthreads=1 -C debuginfo=0" cargo test --offline --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-run -j 1` → exit 0, binary `octavius_tauri_shell-04df1f8e9db35bd9.exe` (build failures during development were: missing generated macros fixed by `use crate::*`; `AppHandle<Wry>` vs `MockRuntime` fixed by the `cfg(not(test))` exclusions).
- `…exe ipc_boundary_tests` → **17 passed, 0 failed**, exit 0.
- Regressions: `recovery_ipc_tests` 7/7; `project_io_capability_tests` 4/4;
  `export::path_tests` 5/5; `recovery_paths::tests` 7/7; `path_guard::tests` 4/4;
  `vcs_write_failure_tests` 4/4; `project_io_caps::tests` 5/5 — all exit 0.
- Frontend contracts: `native-persistence-contract.test.ts` and
  `native-export-driver-contract.test.ts` both exit 0.
- Production check: `cargo check --offline --manifest-path apps/desktop/src-tauri/Cargo.toml --lib -j 1` (no test flags) → exit 0.

### What the 17 IPC tests prove
Real dispatch via `get_ipc_response`: registered-name lookup, camelCase key
lookup, serde deserialization (valid/missing/malformed/unexpected), managed
`State`, remote-origin/ACL rejection (remote command rejected with
"not allowed"), unregistered command rejection, and JSON error envelopes.
P0-2 through dispatch: traversal, absolute outside-root, invalid id, missing
candidate, junction escape, valid delete with sibling preservation, and error
propagation. P0-7 through dispatch: valid save token, wrong-operation, expiry
(test-only TTL override), replay/single-use, path substitution, direct path
submission, failure invalidation, and unknown-job/path substitution for export.

### Honest limitations (do not upgrade status because of these tests)
- **264 commands share the production macro; under `MockRuntime` 103 unique
  commands (104 cfg sites) are excluded** because they take `AppHandle<Wry>`,
  leaving 161 dispatchable in the mock harness. It therefore proves dispatch for
  that subset (including the core P0-2/P0-7 cases), **not for all 264**. Notably `octavius_project_load` is not
  dispatched here; a test asserts that fact rather than pretending coverage.
- No real WebView2, `core.js`, IPC transport, or real `tauri.conf.json`
  capabilities are exercised (`mock_context` uses an empty ACL).
- **Native dialog consent/cancellation remains UNVERIFIED.** No fake dialog
  backend was introduced; tokens were issued directly into managed state, which
  models only the post-dialog state. Do not treat any passing test as dialog
  proof.
- P0-2/P0-7 therefore remain **PARTIALLY VERIFIED**, not VERIFIED CLOSED.
- Gate B and Gate C were not touched. The known false-negative in
  `vcs_write_failure_tests.rs:93-98` is explicitly deferred to Gate B.
