# W7 - Recovery Qualification (local evidence + runtime plan)

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Branch:** `production-readiness`
**Status: LOCAL PERSISTENCE EVIDENCE ONLY - LIVE KILL/RESTART RECOVERY IS NOT CLAIMED.**

## 1. Scope and honest claim

This record covers the persistence boundary only:

- `save_project_to_file` / `load_project_from_file` in
  `rust/engine/crates/octavius-app/src/persistence_ops.rs`
- the atomic writer `octavius_format::atomic_write`
  (`rust/engine/crates/octavius-format/src/atomic.rs`)
- the recovery-session file format `octavius_format::recovery`
  (`rust/engine/crates/octavius-format/src/recovery.rs`)

It does **not** claim that a crashed application process recovers its session.
That requires the running app (WebView2 GUI session) and is prepared in §4,
not executed.

## 2. Local evidence (executed)

Command (exactly as assigned):

```
$env:CARGO_TARGET_DIR='D:\octavius-tauri-target'; cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-app --lib persistence -- --test-threads=1
```

Result:

```
running 19 tests
...................
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 292 filtered out; finished in 0.37s
```

The filter matches the module path `persistence_ops::tests`, so all 19 tests of
the module ran: 14 pre-existing and 5 new W7 tests.

### New W7 tests

| Test | What it proves | Result |
|---|---|---|
| `truncated_project_file_is_rejected_loudly` | A valid project file is saved, then an empty copy and a half-written copy are loaded. Both are rejected with an error that names the decode step - never a partial load. | PASS |
| `failed_save_preserves_the_previous_project_file` | An existing project file is saved; a second save to an invalid target (its parent is a regular file) fails. The original file is byte-identical afterwards and still loads to the same `Project`. | PASS |
| `round_trip_preserves_assets_clip_references_and_proxy` | A project with a media asset carrying a `MediaProxy`, a clip referencing that asset and a track owning the clip survives save/load together: asset record, proxy metadata, content hash, clip → asset reference, track → clip reference and clip details. | PASS |
| `missing_media_file_after_reload_keeps_the_asset_record` | An asset whose `native_path` file is deleted between save and reload still loads as a record (path, kind, storage mode, hash, size preserved). Missing media is not a load error; resolution happens later. | PASS |
| `recovery_snapshot_is_written_scanned_and_restorable` | A real `RecoverySession` writes `session.json` + `snapshot.octavius`; while the OS lock is held the scanner skips it; after the lock is released (crash simulation) it appears as one candidate with the right project id/name/revision; the snapshot loads as a normal project file; the candidate can be discarded and disappears. | PASS |

## 3. What the local tests deliberately do NOT prove

- Real process death. The "crash" in the recovery test is a dropped OS lock
  handle inside the same process; the real semantics (the OS releases the lock
  when the process dies) belong to §4.
- A kill in the middle of a write or rename. The failed-save test proves the
  writer's failure path leaves the previous file intact, not the kill window.
- The app's recovery orchestration: starting the session on project load
  (`apps/desktop/src-tauri/src/commands/project.rs:244-257`), the 5 s poll /
  debounce loop (`apps/desktop/src-tauri/src/commands/vcs.rs:607-665`,
  `apps/editor-ui/src/features/editor/navbar.tsx:90-104`), the restore dialog
  (`recovery-dialog.tsx`) and clean-shutdown cleanup
  (`apps/desktop/src-tauri/src/app.rs:728-730`).
- Cross-process lock behaviour, multi-instance behaviour and UI restore.

## 4. Live kill/restart scenarios prepared for the runtime machine

Common setup on a runtime machine (see §5):

1. Launch the shell per the E6/E7 package procedure and confirm
   `Get-Process octavius-tauri-shell | Select MainWindowHandle` is **non-zero**.
2. Open a disposable project saved under a temp folder; record
   `<assets_base>` (the projects base directory). Recovery lives in
   `<assets_base>\Recovery\<session-id>\` with `session.json`,
   `snapshot.octavius`, `session.lock`.
3. Kill the process with `Stop-Process -Name octavius-tauri-shell -Force`
   (or `taskkill /F /PID <pid>`); relaunch and capture `[RECOVERY]` log lines,
   the dialog state and the directory listing.

| # | Scenario | Exact steps | Expected observation | Evidence |
|---|---|---|---|---|
| L1 | Kill before the first snapshot | Edit a clip, kill within < 5 s (before the next navbar poll writes) | No candidate for the newest edit, or a candidate with the last snapshot only. Bounded loss (poll 5 s + debounce 5 s) is the documented policy boundary - record what was lost, never call it recovery of the newest edit. | session dir listing + snapshot revision vs store revision |
| L2 | Kill after a snapshot | Edit, wait ≥ 6 s, verify `snapshot.octavius` mtime advanced and `session.json.revision` matches, kill | Relaunch → dialog lists one candidate → Recover → project equals the snapshot, session dir removed, `[RECOVERY] Candidate successfully recovered and directory cleaned up` | snapshot hash before kill vs loaded project JSON after restore |
| L3 | Kill during a project save | Large project, Ctrl+S, kill inside the save window | Reopen the file: either the previous complete content or the new complete content, never truncated - a truncated file is rejected loudly by the loader (locally proven in W7-1) | file bytes + load result after relaunch |
| L4 | Kill during a snapshot write | Wait for the snapshot, kill while the `.snapshot.octavius.<pid>-<n>.tmp` temp file exists | Relaunch: snapshot decodes, or the candidate is absent/rejected loudly. Never a partially restored project. | temp file presence at kill + snapshot decode result |
| L5 | Clean exit leaves no candidate | Edit, wait for a snapshot, close the app normally | `Recovery` session dir removed by `rec.shutdown()`; relaunch shows no candidate | directory listing before/after |
| L6 | Discard a candidate | Kill with a snapshot, relaunch, click Discard | Session dir removed; second scan is empty | dialog result + directory listing |
| L7 | Two instances | Instance A holds a session; start instance B | B's scan does not list A's live session (lock held); after killing A it may | scan output from both instances |
| L8 | Restore then crash again | Recover a candidate, edit, kill again | Next launch offers a candidate for the recovered project's new dirty state only - no duplicate restore of the old one | candidate list + project content |
| L9 | Corrupted snapshot is refused | After a kill, truncate `snapshot.octavius`, relaunch, attempt Recover | Recover fails loudly with a decode error and the session directory is preserved for inspection (cleanup happens only after a successful persist) | error text + directory still present |

Nothing in this table has been executed. It is the exact list to run; a
scenario that is not run is not a pass.

## 5. Runtime dependencies

| Dependency | Why it is needed | Status on this host |
|---|---|---|
| WebView2 GUI session | The recovery dialog, the 5 s snapshot poll and normal editing are renderer-driven | Not available - the shell stalls before window creation (`HWND=0`, see `docs/unification/LIVE_GUI_SCENARIO_RESULTS.md`) |
| Non-zero HWND / visible window | Proves the app is really running before a kill is meaningful | Blocked (`MainWindowHandle=0`) |
| Interactive input or an enabled IPC path | Make real edits and click Recover/Discard; no UI-automation harness exists and CDP/Playwright are prohibited | Blocked |
| Renderer VCS kill switch | `VCS_ENABLED = false` in `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:29` makes scan/trigger/recover/discard silent no-ops from the UI | Currently disabled - the live run must either enable it deliberately or record the UI path as unreachable |
| Process kill permission | Simulate a crash (`Stop-Process -Force`) | Available |
| Writable `<assets_base>` | Recovery root is `<assets_base>/Recovery` (`state/core.rs:407`, `commands/vcs.rs:541`) | Available (local tests used isolated temp dirs) |
| Timing window | 5 s navbar poll, 5 s debounce, 30 s max wait (`commands/vcs.rs:21-22`) | Available |
| Disposable project + disk space | Never touch real user projects | Available |

## 6. Current wiring facts (read from the repository, not assumed)

- The recovery session starts on project load (`commands/project.rs:244-257`)
  and is removed on clean shutdown (`app.rs:728-730`).
- Snapshots are written by `octavius_vcs_trigger_recovery_snapshot`, polled
  every 5 s by the navbar; the debounce is 5 s with a 30 s maximum wait.
- The restore path is `octavius_vcs_scan_recovery` →
  `octavius_vcs_recover_candidate` (publication gate, persist, hydrate, then
  delete the session dir) and `octavius_vcs_discard_recovery_candidate`
  (`commands/vcs.rs:536-605`).
- The renderer currently gates all of these behind `VCS_ENABLED = false`, so
  the shipped UI does not exercise recovery. This is a runtime finding to
  confirm, not a recovery claim.

## 7. Remaining limitations

- W7 is **not accepted** as crash-recovery qualification. Only the
  persistence-level pieces are proven; §4 is unexecuted.
- The local failed-save test uses an invalid target path (the writer fails
  before touching anything). A kill inside the rename window is L3/L4.
- The local recovery test uses the library API directly. The app's session
  lifecycle, lock cross-process semantics and restore dialog are runtime.
- Adjacent command-level tests exist (`apps/desktop/src-tauri/src/tests/recovery_ipc_tests.rs`,
  `commands/recovery_paths.rs`); they were not re-run in this task.
