# Gate B — VCS durable-write command-path closure design

**Status: DESIGN ONLY — awaiting review. No implementation has been performed.**
Scope: P0-4. The four existing fault-injection tests prove only the
`persist_project_file` helper; production command paths remain unproven.

## 1. The six durable-write operations and call graphs

Common helper: `apps/desktop/src-tauri/src/commands/vcs.rs:82-92`
`persist_project_file(state, &project)`. It clones `current_project_path`,
encodes, calls `atomic_write`; **if the path is `None` it silently returns
`Ok(())`** (`vcs.rs:86-90`). Every caller persists *before* store hydration,
`saved_revision` advance and event emission.

| # | Operation | Handler / engine call | Persist | Post-persist side effects |
|---|---|---|---|---|
| 1 | restore version | `octavius_vcs_restore_version` `vcs.rs:278-299`; `engine.restore_version` `:285-287` | `:290` | `hydrate_and_broadcast` `:292` → store replace, cache invalidation, assets/matte sync, `octavius://project-changed`; `saved_revision` `:294-295`; `octavius://vcs-changed` `:296` |
| 2 | combine branches | `octavius_vcs_combine_branches` `vcs.rs:373-415`; `engine.combine_branches` `:381-387` | `:394` (Success arm only; Conflict arm `:407-413` deliberately publishes nothing) | hydrate `:396`; revision `:398-399`; event `:400` |
| 3 | rollback branch | `octavius_vcs_rollback_branch` `vcs.rs:453-473`; `engine.rollback_branch` `:460-462` | `:464` | hydrate `:466`; revision `:468-469`; event `:470` |
| 4 | recover candidate | `octavius_vcs_recover_candidate` `vcs.rs:489-519`; no engine call — validate + read + decode `:496-500` | `:504` | hydrate `:506`; revision `:508-509`; **remove recovery session dir** `:511-513`; event `:516` |
| 5 | revert commit | `octavius_vcs_revert_commit` `vcs.rs:735-747` → `apply_delta_response` `vcs.rs:687-731` | `:695-698` (Reverted arm) | hydrate `:699`; revision `:700-701`; event `:702`; `Published{message:"Revert of …"}` `:703-707`. Error category `internal` on persist failure. |
| 6 | cherry-pick | `octavius_vcs_cherry_pick` `vcs.rs:751-763` → `apply_delta_response` | `:710-713` (CherryPicked arm) | hydrate `:714`; revision `:715-716`; event `:717`; `Published{message:"Pick of …"}` `:718-722`. Error category `internal`. |

Adjacent but out of scope: `octavius_vcs_save_version` (`vcs.rs:133-188`) uses an
inline encode+`atomic_write` at `:147-151`; `switch_branch`, `abandon_conflict`
and `resolve_conflict` hydrate without persisting. These are recorded, not
changed.

## 2. Current feature-gate behaviour

- `pub const VCS_ENABLED: bool = false` — `state/core.rs:34`.
- Only native read: `AppState::ensure_vcs_engine` `core.rs:445-483`, specifically
  `core.rs:446-448` returning `"Octavius built-in VCS is disabled in this build."`.
  No other Rust read site. Frontend mirror `native-vcs-client.ts:24-38` returns
  `null` without invoking (UI-only, not a security boundary).
- Failures surface as `Result<_, String>` or `VcsCommandError { category:
  "internal", … }` (`vcs.rs:658-666`), pinned by `vcs.rs:982-987`.
- Four recovery handlers (`:477,489,523,539`) and three historical-preview
  handlers do **not** consult the gate. Operation #4 is therefore reachable
  today; #1/#2/#3/#5/#6 are not.

## 3. Why `VCS_ENABLED=false` disables the full paths

`ensure_vcs_engine` fails before any engine call, so five handlers return before
reaching `persist_project_file`. Additional prerequisites even with the gate on:
a project id (`core.rs:449-451`; seed id `"unhydrated-native-placeholder"`
`core.rs:361-362`), a writable repo parent (`core.rs:460-479`), valid repo
metadata (`octavius-vcs/src/repository/mod.rs:63-87,151-225`), engine
preconditions per operation (§4), and `current_project_path = Some(...)` for any
write to occur.

## 4. Safe test-only configuration (design options)

| Option | Release behaviour | Existing tests | Real production code exercised | Tradeoff |
|---|---|---|---|---|
| A. `#[cfg(test)] VCS_ENABLED = true` globally | unchanged | no existing test asserts the disabled error, but all ~1183 lib tests would see VCS enabled | yes | Simplest, but global side effects (tests reaching VCS handlers would create repos) |
| B. `RUSTFLAGS="--cfg octavius_vcs_test"` + `#[cfg(all(test, octavius_vcs_test))]` | unchanged (`not(test)` branch stays false) | normal `cargo test` unaffected | yes | RUSTFLAGS rebuilds all deps; slow, cold cache; extra CI invocation |
| **C. Cargo feature `vcs-test`**: `#[cfg(all(test, feature = "vcs-test"))]` | unchanged; `all(test, …)` prevents accidental release enable | unaffected without feature | yes | Clean CI (`cargo test --lib --features vcs-test`); crate-wide but opt-in; no lockfile change expected |
| **D. `#[cfg(test)]` opt-in override field on `AppState`**, checked in `ensure_vcs_engine` before the gate | release has no field/branch (or an inert `None` check) | unaffected; no existing test sets it | yes | Best per-test isolation; touches `AppState::new` and `ensure_vcs_engine` but not handler/persistence logic |
| E. status quo (helper tests only) | unchanged | green | **no** | Insufficient coverage |

**Recommendation:** C or D, combined with per-test temp directories and the real
`VcsEngine`. Do **not** mock the engine or replace `atomic_write`. Feature-gate
production behaviour must remain `false`. Handlers requiring `tauri::AppHandle`
need a headless app handle (see Gate A's `tauri::test` approval item); if that is
not approved, the affected handlers must be reported as still unexercised rather
than substituted with mocks.

## 5. Fault-injection points

Use the **existing real failure mode**, not a test hook in `atomic_write`:
set `state.current_project_path = Some(<existing directory>)`
(`vcs_write_failure_tests.rs:21-25,45-47`). `atomic_write` creates a
same-directory temp (`atomic.rs:19-28,52`) then `rename(tmp, directory)` fails;
the temp is removed and the error returned (`:64-70`). This exercises production
encode, sync, Windows retry (raw 5/32, `:78-102`) and cleanup. Injection must
happen **after** the engine operation and before persistence — i.e. set the
fault target on `AppState` before invoking the command; the engine works against
a separate fixture path.

Fixtures per operation:
- unique temp project dir + unique project id; set `assets_base` to a temp dir
  before any `AppState`-derived operation to avoid real APPDATA writes
  (`core.rs:382-386`);
- seed working file `<proj_dir>/<project_id>.octavius`, then call
  `engine.save_version` so bytes are canonical and match HEAD hash
  (`octavius-vcs/tests/restore_integrity_test.rs:52-74`; hash guards at
  `operations/history.rs:75-81,158-169`);
- at least two versions for restore/rollback/revert; a second branch/commit for
  combine and cherry-pick (`delta_apply.rs:106-129`, `combine.rs:77-99`);
- operation #4 needs a stale recovery session under
  `<assets_base>/Recovery/<id>/` with `session.json` and encoded
  `snapshot.octavius` (`recovery.rs:159-204,286-347`).

**Canonical/pretty mismatch:** engine materialization writes sorted compact
canonical JSON (`octavius-vcs/src/canonical.rs:66-78`) while
`encode_project_file` writes pretty JSON (`octavius-format/src/lib.rs:113-115`).
If both write the same file, later engine hash guards fail. Keep the fault target
distinct from the engine working file, or seed canonical bytes last.

## 6. Expected filesystem state after each failure

Common shell-side assertions: handler returns `Err` with a non-empty OS error;
`store.revision()` and `saved_revision` unchanged; `store.project` unchanged; no
`octavius://project-changed` / `octavius://vcs-changed` emitted; no `.tmp`
artifact. **Fix an existing weak assertion:** `vcs_write_failure_tests.rs:93-98`
filters names containing `"octavius"`, but the temp file is
`.not-a-file.<pid>-<n>.tmp` — this is a false negative and must become a `.tmp`
suffix / directory-count check.

Per-operation distinctions:
- #1 with `create_new_version=true` publishes a forward commit
  (`history.rs:32-45`); #3 adds a rollback pin + reflog (`history.rs:204-254`).
- #2/#5/#6 conflict arms publish nothing — useful negative witnesses.
- **Repo-side divergence is expected and must be asserted, not assumed away:**
  the engine has already published commit/refs/staging before
  `persist_project_file` (`combine.rs:264-281`, `delta_apply.rs:317-334`,
  `history.rs:225-266`). A persist failure can leave the repo advanced while the
  shell file/state is stale. Assert the head moved and document this as a known
  cross-layer limitation.
- #4 only: on failure the recovery snapshot and session directory survive
  (`vcs.rs:511-513` runs only after success); after repointing to a valid file,
  retry succeeds, session dir is removed, `saved_revision` advances.

## 7. Recovery expectations and isolation

- Repeat operations on the same fixture to prove idempotence of the helper's
  cleanup and no stale temp accumulation (`cleanup_stale_temp_files` is **not**
  called by `atomic_write`, `atomic.rs:118-164`).
- Interrupted-write recovery: create a stale `.tmp` sibling, verify a subsequent
  `atomic_write` succeeds and leaves it untouched (current design), then verify
  the canonical target is still decodable.
- Windows specifics: rename retries are Windows-only for raw 5/32
  (`atomic.rs:84-93`); `sync_dir` is a no-op off Unix and errors are ignored
  (`:72,104-114`) — directory durability is not guaranteed.
- Isolation: unique dirs and one `AppState` per test; drop `VcsEngine` before
  `remove_dir_all` so the OS lock file is released (`transaction/lock.rs:12,28-53`);
  clear `*state.vcs_engine.lock() = None` if the path changes (id-only cache at
  `core.rs:454-458`); `AppState::new()` claims a global perf producer
  (`core.rs:332`) — do not assert producer ownership/order.

## Gate B acceptance (unchanged from programme)

All six real command paths execute; production persistence code exercised;
failure propagation, data preservation, temp cleanup and recovery verified;
production gate unchanged; existing persistence tests green. If a handler cannot
be reached without weakening security or mocking production logic, retain
PARTIAL and record the exact limitation.

---

## 8. Gate B implementation record (2026-11-27)

### Authorization-start fingerprint
Porcelain entries **864**; sorted-status SHA-256
`02A2D9FD1DEF8B67E0956EB11F98ED4EE696783211D240A983BFB0DC4D2BCE02`;
Cargo.lock SHA-256 `7CA31B92…4B5A`, diff 34/0. External cargo processes were
running and were left untouched. Concurrent caption/clipping/docs/TS edits were
observed and not modified.

### Files changed for Gate B
- `apps/desktop/src-tauri/Cargo.toml` — added `[features] vcs-test = []` with a
  comment explaining the test-only activation.
- `apps/desktop/src-tauri/src/state/core.rs` — `VCS_ENABLED` is `true` only under
  `#[cfg(all(test, feature = "vcs-test"))]`; every other configuration (including
  a release build with the feature passed) is `false`.
- `apps/desktop/src-tauri/src/tests/vcs_write_failure_tests.rs` — fixed the
  false-negative temp-file assertion: it now matches the real `.tmp` suffix
  instead of the substring `"octavius"` (the temp file is
  `.not-a-file.<pid>-<n>.tmp`).
- `apps/desktop/src-tauri/src/tests/vcs_command_path_tests.rs` — new, 8 tests;
  `tests/mod.rs` registers it behind `#[cfg(feature = "vcs-test")]`, so the
  default test build (VCS disabled) stays green and the gate-enabled build runs
  all six command paths.

### Test architecture
Each fixture creates a real `VcsEngine` in a PID-scoped temp project, saves two
versions on main plus one on a side branch, seeds the canonical working file,
and builds a real headless `AppHandle<Wry>` via `Builder::any_thread()`. Fault
injection sets `current_project_path` to an existing **directory** so the
production `atomic_write` rename fails naturally — no mock persistence and no
fault hook in production code. All six real command handlers are invoked (the
async two via `now_or_never()`).

### Evidence
- `cargo test --offline --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --features vcs-test --no-run -j 1` → exit 0 (after one known `rustc 0xc0000409 / allocator failure` under external memory pressure; stabilized with `-Zthreads=1 -C debuginfo=0 -C codegen-units=1`).
- `exe vcs_command_path_tests` → **8 passed, 0 failed**, exit 0. Covers:
  restore, combine, rollback, recover, revert, cherry-pick failure propagation;
  success + repeated operations; engine-failure negative witness; recovery retry
  after interrupted write for the recovery path.
- Regressions: `vcs_write_failure_tests` 4/4, `recovery_ipc_tests` 7/7,
  `project_io_capability_tests` 4/4, `export::path_tests` 5/5,
  `recovery_paths::tests` 7/7, `path_guard::tests` 4/4,
  `project_io_caps::tests` 5/5, `ipc_boundary_tests` 17/17 — all exit 0.
- Production check with feature passed:
  `cargo check --offline … --lib --features vcs-test -j 1` → exit 0. Because
  `test` cfg is false there, `VCS_ENABLED` stays `false`; release behaviour is
  unchanged.

### Honest qualifications
- The six failure tests assert caller-visible errors, unchanged `store.revision`
  / `saved_revision`, no `.tmp` artifacts, and a still-decodable authoritative
  file. The engine legitimately materializes its result into the working file
  *before* shell persistence, so byte-for-byte equality with the pre-command seed
  is **not** asserted; the durable guarantee is decodability and stability.
- Cross-layer divergence is real and recorded (tests emit
  `cross-layer head: before/after`): repository refs can advance while the shell
  file/state remains stale. This is not atomic across the VCS and shell layers.
- Only the recovery path currently has a full retry-after-failure witness; the
  other five operations' recovery is inferred from the shared helper plus the
  successful-operation test, not from a second post-failure command invocation.
- Directory fsync remains best-effort/no-op on Windows (pre-existing).
- **Gate B status: PARTIALLY VERIFIED.** Five of eight acceptance criteria are
  fully demonstrated; recovery-after-interrupt is demonstrated for the recovery
  command and inferred from the shared helper for the other five. Do not mark
  VERIFIED CLOSED until a post-failure retry is demonstrated for each operation
  or the reviewer explicitly accepts the shared-helper evidence.
