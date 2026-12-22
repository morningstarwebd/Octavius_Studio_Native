# 03 — App layer: dispatch, store, persistence, recovery

Subsystem draft 03 for the competitive-intelligence register. Date: 2026-12-22.
Method: source-only inspection, no builds, no repo modifications. Every claim
below carries a path and line range; anything I did not verify is labelled
`UNVERIFIED` rather than inferred.

Scope (as assigned): `rust/engine/crates/octavius-app/src/**`,
`apps/desktop/src-tauri/src/commands/{dispatch,project,cache,snap,system,recovery_paths,track_forward,mod}.rs`,
`apps/desktop/src-tauri/src/state/{core,render,render_scheduler,transport,still_acquisition*,project_io_caps}.rs`.
Adjacent code was read only where the assigned files depend on it
(`octavius-format`, `octavius-core::command_registry`, `commands/vcs.rs` recovery,
`app.rs` registration, `error_envelope.rs`, `models.rs`). Those are marked
"adjacent".

---

## 1. Scope & coverage ledger

Dispositions: **Full** = read end to end · **Substantial** = main body read,
tests/periphery sampled · **Indexed** = structure, signatures and selected
regions read · **Not inspected**.

| File | Size | Disposition | Notes |
|---|---|---|---|
| `octavius-app/src/app_state.rs` | 12.7 KB | Full | Panel/layout model, 4 tests |
| `octavius-app/src/dispatch.rs` | 90 KB | Substantial | `Store` + `dispatch` read fully (1-679); 62 test fns indexed, not read |
| `octavius-app/src/dispatch_fenced.rs` | 23.7 KB | Full | Fence, receipts, approvals, 4 tests |
| `octavius-app/src/persistence_ops.rs` | 44 KB | Substantial | Main body 1-345 read; tests 346+ indexed (13 tests) |
| `octavius-app/src/changed_slices.rs` | 23 KB | Substantial | Mapping 91-329 read fully; 7 tests indexed |
| `octavius-app/src/asset_store.rs` | 15 KB | Substantial | 116-395 read; tests live in `asset_store/tests.rs` (20 tests) |
| `octavius-app/src/asset_store/staging.rs` | 10.9 KB | Substantial | Publish/sweep 125-249 read |
| `octavius-app/src/media_ops.rs` | 45.6 KB | Indexed | 23 public fns; consumer `commands/media.rs` (adjacent) |
| `octavius-app/src/interchange.rs` | 30.3 KB | Indexed | Entry points + error model; 3 tests |
| `octavius-app/src/keyframe_ops.rs` | 16.2 KB | Indexed | 12 fns, 7 tests |
| `octavius-app/src/color_ops.rs` | 7.5 KB | Indexed | 3 tests |
| `octavius-app/src/audio_ops.rs` | 7.2 KB | Indexed | 3 tests |
| `octavius-app/src/source_ops.rs` | 19.2 KB | Indexed | 7 tests |
| `octavius-app/src/text_ops.rs` | 6.7 KB | Full | Representative of the "library-only" ops modules |
| `octavius-app/src/transition_ops.rs` | 11 KB | Indexed | 5 tests |
| `octavius-app/src/timeline_view.rs` | 20.7 KB | Indexed | 8 tests |
| `octavius-app/src/shell_bindings.rs` | 15.3 KB | Indexed | 7 tests |
| `octavius-app/src/export_manager.rs` | 13 KB | Indexed | 10 tests |
| `octavius-app/src/timeline_ops/*.rs` | 6 submodules + 56 KB tests | Indexed | 71 tests in `timeline_ops/tests.rs` |
| `octavius-app/src/{timeline.rs,timeline_ops.rs,notices.rs,toolbars.rs,preview_default.rs,colorpicker.rs,color_picker_tokens.rs,ui_tokens.rs}` | 2-26 KB | Not inspected / partly indexed | Low relevance to this mission; `preview_default` confirmed as a consumer by `models.rs:380` |
| `src-tauri/commands/dispatch.rs` | 33 KB | Full | 26 commands |
| `src-tauri/commands/project.rs` | 20.8 KB | Full | 9 commands |
| `src-tauri/commands/cache.rs` | 2.7 KB | Full | 5 commands |
| `src-tauri/commands/snap.rs` | 6.4 KB | Full | 3 commands |
| `src-tauri/commands/system.rs` | 15.8 KB | Full | 11 commands |
| `src-tauri/commands/track_forward.rs` | 1.3 KB | Full | 1 command |
| `src-tauri/commands/recovery_paths.rs` | 7.3 KB | Full | No command; path validator + 7 tests |
| `src-tauri/commands/mod.rs` | 1.4 KB | Full | Module aggregation |
| `src-tauri/state/core.rs` | 71 KB | Substantial | Struct 1-403 read; method index; regions 610-700, 840-959, 1050-1179 read |
| `src-tauri/state/transport.rs` | 44.9 KB | Substantial | fn index, 39-238 and 675-706 read |
| `src-tauri/state/render.rs` | 40.7 KB | Indexed | 1-140 read |
| `src-tauri/state/render_scheduler.rs` | 30.2 KB | Indexed | 1-120 read |
| `src-tauri/state/still_acquisition.rs` | 19.2 KB | Indexed | 1-120 read |
| `src-tauri/state/still_acquisition_types.rs` | 16 KB | Indexed | Decode path 195-239 read |
| `src-tauri/state/still_acquisition_provider.rs` | 13.3 KB | Not inspected | |
| `src-tauri/state/project_io_caps.rs` | 7.4 KB | Full | 5 tests |

Total evidence base: roughly 350 KB of in-scope Rust read fully or in
substance, out of roughly 500 KB in scope. The unread remainder is mostly
inline test modules and the preview-presentation halves of `render.rs`
/ `still_acquisition_provider.rs`.

---

## 2. Architecture

### 2.1 State ownership

One managed `AppState` per process, owned by Tauri and reached through
`State<'_, AppState>` in every command (`apps/desktop/src-tauri/src/state/core.rs:53-403`).
All fields are `parking_lot::Mutex` / atomics (`lib.rs:20`); there is no
`RwLock` and no poisoning.

The authoritative project lives in exactly one place:

- `AppState.store: Mutex<Store>` (`state/core.rs:54`).
- `Store` owns `project`, `history`, the clip clipboard (`clipboard`,
  `clipboard_keyframes`), the effect clipboard, batch bookkeeping, the
  content `revision`, `last_changed`, the `epoch`/`lineage_revision` fence,
  the bounded transaction `receipts` log and `pending_approvals`
  (`octavius-app/src/dispatch.rs:32-69`).
- Undo history and clipboards therefore belong to the store, not to the
  shell or the UI. `Store::replace_project` drops both on project swap
  (`dispatch.rs:653-668`).
- The playback engine is a separate lock (`state/core.rs:60`) and is
  explicitly a clock mirror, not a second project writer: "Two independent
  locks, never held together" (`state/core.rs:54-60`).

### 2.2 Command flow (unfenced)

`octavius_dispatch` (`commands/dispatch.rs:163-262`):

1. Reject every command except five view/transport mirrors while a
   historical preview is active (`:169-181`).
2. `validate_settings_wire` validates `SET_SEQUENCE_SETTINGS`, `SET_CANVAS`,
   `SET_FPS` before parsing; invalid input returns an actionable `Err(String)`
   and nothing is clamped (`:46-99`, `:182`).
3. Deserialize the `{type, payload}` wire object into `EditorCommand`
   (`:183-184`). The exact UI payload shapes are pinned by
   `octavius-app/tests/bridge_wire_contract.rs`.
4. Under one store lock: read revision, `Store::dispatch(cmd)`, read
   `(revision, changed)` through `revision_and_changed`
   (`:198-204`; helper at `models.rs:210-215`).
5. For playhead/playing/rate commands, mirror store truth back into the
   playback engine (`:205-220`, impl `state/transport.rs:681-706`).
6. For render-relevant slices, invalidate the preview snapshot and wake
   workers via `note_preview_content_edit` (`:243-256`,
   `state/core.rs:914-934`). View-only/transport commands skip this.
7. Log one `[NATIVE-PREVIEW][DISPATCH]` line per command (`:138-157`,
   emitted at `:257`).
8. Emit `octavius://project-changed { revision, changed }` only when the
   revision moved, after the store lock is released (`:258-260`,
   `models.rs:224-229`).

Reducer semantics inside `Store::dispatch` (`dispatch.rs:115-244`):

- Store-local clipboard commands are consumed before anything else
  (`:116-118`, `:258-276`).
- Non-undoable commands (transport mirrors, persistent UI) reduce without
  touching history and **without bumping the revision** (`:119-126`).
- `UpdateEffect` gets a dedicated param-diff history entry; inside a batch it
  poisons the bounded-edit accumulator so the gesture falls back to a
  snapshot (`:127-181`).
- Undoable commands outside a batch use the cheapest exact history entry:
  clip edit → snapshot (`:182-210`). Inside a batch, members accumulate
  bounded clip edits or invalidate the accumulator (`:211-242`).
- `end_batch` pushes exactly one entry and bumps the revision once if the
  project changed, choosing merged clip edits → single-param diff (replayed
  and verified before trust) → full snapshot (`:446-558`).
- Undo/redo are refused while a batch is open (`:596-620`).

### 2.3 Fenced dispatch

`octavius_dispatch_fenced` (`commands/dispatch.rs:781-866`) is the
transactional API used by `native-content-driver.ts` (frontend call sites at
`apps/editor-ui/src/features/editor/bridge/native-content-driver.ts:518,600`).
It adds:

- `RevisionFence { epoch, revision }` and `ProjectEpoch`
  (`dispatch_fenced.rs:22-34`).
- Idempotent `TransactionReceipt`s keyed by transaction UUID with a canonical
  JSON payload digest; a replay with the same tag/digest/base returns the
  stored receipt, a different payload returns `IdReused`
  (`dispatch_fenced.rs:111-153`, `:191-229`, `:359-373`).
- `OperationClass`-driven mutation semantics (`:254-328`):
  TransportMirror/PersistentUi never push history or bump revision;
  NonUndoableContent bumps revision; ProjectLifecycle reduces and then
  advances the epoch and clears history/clipboards/batches/receipts/
  approvals; Content mirrors the unfenced path.
- Lineage check `revision == lineage_revision` (`:198-209`).
- Single-use transition-removal approvals bound to a fence
  (`:426-467`).
- RAII batch poisoning (`:174-182`, `:237-239`, `:403-413`).
- Temporary→authoritative id mapping for split clips (`:241-252`,
  `:330-357`).

The Tauri command wraps `StoreError` in a typed
`CommandErrorEnvelope { code, message, retryable, details }`
(`error_envelope.rs:9-72`), and returns the new fence, receipt and changed
slices to the caller (`commands/dispatch.rs:744-751`, `:860-865`).

`octavius_project_envelope` (`:754-760`) and `octavius_transaction_status`
(`:763-777`) are the read side; the frontend polls both from
`native-content-driver.ts:466-618`.

### 2.4 Tauri registration

All commands are registered once through the `octavius_registered_commands!`
macro (`apps/desktop/src-tauri/src/app.rs:13-410`, wired at `:655`). I counted
**274 `octavius_*` registration entries** in that macro. The same macro is
expanded by the headless IPC tests (`src/tests/ipc_boundary_tests.rs:30`), so
registration drift cannot hide. Many commands are gated
`#[cfg(not(test))]`, including `octavius_dispatch`, `octavius_dispatch_fenced`,
`octavius_project_load`, `octavius_project_hydrate`, `octavius_undo` and
`octavius_redo` (`app.rs:83-117`).

---

## 3. IPC command registration table

`app.rs` column = line in `app.rs` macro. "implemented" is source-level: the
command has a body and is in the macro. Reachability notes come from grepping
`apps/editor-ui/src` for the invoke name (no frontend search for the system
commands beyond the ones listed).

### 3.1 `commands/dispatch.rs`

| Command | File:line | app.rs | Implemented / reachable |
|---|---|---|---|
| `octavius_dispatch` | `dispatch.rs:164` | 100 | Yes · live (`native-content-driver.ts:457`) |
| `octavius_track_mask` | `dispatch.rs:271` | 328 | Yes · UI caller not searched |
| `octavius_track_mask_cancel` | `dispatch.rs:349` | 329 | Yes · UI caller not searched |
| `octavius_undo` | `dispatch.rs:372` | 110 | Yes · live (`native-history-client.ts:69`) |
| `octavius_redo` | `dispatch.rs:391` | 112 | Yes · live (`native-history-client.ts:71`) |
| `octavius_batch_begin` | `dispatch.rs:413` | 113 | Yes · live (`native-content-driver.ts:593,634`) |
| `octavius_batch_end` | `dispatch.rs:423` | 115 | Yes · live (`native-content-driver.ts:614,641`) |
| `octavius_batch_cancel` | `dispatch.rs:445` | 117 | Yes · live (`native-content-driver.ts:625,650`) |
| `octavius_clipboard_copy` | `dispatch.rs:503` | 285 | Yes · live (`native-content-driver.ts:657`) |
| `octavius_clipboard_paste` | `dispatch.rs:510` | 287 | Yes · live (`native-content-driver.ts:661`) |
| `octavius_clipboard_cut` | `dispatch.rs:526` | 289 | Yes · no UI caller found |
| `octavius_effect_copy` | `dispatch.rs:540` | 290 | Yes · no UI caller found |
| `octavius_effect_copy_all` | `dispatch.rs:549` | 291 | Yes · no UI caller found |
| `octavius_effect_paste` | `dispatch.rs:555` | 293 | Yes · no UI caller found |
| `octavius_keyframe_add` | `dispatch.rs:561` | 295 | Yes · live (`native-content-driver.ts:665`) |
| `octavius_keyframe_update` | `dispatch.rs:587` | 297 | Yes · live (`:676`) |
| `octavius_keyframe_remove` | `dispatch.rs:611` | 299 | Yes · live (`:686`) |
| `octavius_keyframe_move` | `dispatch.rs:631` | 301 | Yes · live (`:695`) |
| `octavius_mask_add` | `dispatch.rs:653` | 303 | Yes · live (`:711`) |
| `octavius_mask_update` | `dispatch.rs:673` | 305 | Yes · live (`:720`) |
| `octavius_mask_remove` | `dispatch.rs:695` | 307 | Yes · live (`:736`) |
| `octavius_shape_add` | `dispatch.rs:716` | 309 | Yes · no UI caller found |
| `octavius_undo_redo_state` | `dispatch.rs:736` | 122 | Yes · no UI caller found |
| `octavius_project_envelope` | `dispatch.rs:755` | 104 | Yes · live (`native-content-driver.ts:466`) |
| `octavius_transaction_status` | `dispatch.rs:764` | 106 | Yes · live (`:470`) |
| `octavius_dispatch_fenced` | `dispatch.rs:782` | 102 | Yes · live (`:518,600`) |

### 3.2 `commands/project.rs`

| Command | File:line | app.rs | Implemented / reachable |
|---|---|---|---|
| `octavius_new_project` | `project.rs:12` | 75 | Yes · caller not located (named only in a doc comment, `native-persistence-client.ts:10`) |
| `octavius_project_io_begin` | `project.rs:52` | 78 | Yes · live (`native-persistence-client.ts:196`) |
| `octavius_project_save` | `project.rs:126` | 79 | Yes · live (`:199`) |
| `octavius_project_save_copy` | `project.rs:145` | 80 | Yes · live (`:202`) |
| `octavius_project_save_current` | `project.rs:160` | 81 | Yes · live (`:205`) |
| `octavius_project_load` | `project.rs:215` | 83 | Yes · live (`:210`) |
| `octavius_project_hydrate` | `project.rs:304` | 85 | Yes · live (`:226`) |
| `octavius_get_project` | `project.rs:464` | 123 | Yes · live (`native-persistence-client.ts:221`) |
| `octavius_store_revision` | `project.rs:475` | 124 | Yes · live (`native-history-client.ts:81`) |

### 3.3 `commands/cache.rs`, `snap.rs`, `track_forward.rs`

| Command | File:line | app.rs | Implemented / reachable |
|---|---|---|---|
| `octavius_cache_stats` | `cache.rs:34` | 255 | Yes · no UI caller found |
| `octavius_cache_clear` | `cache.rs:40` | 256 | Yes · no UI caller found |
| `octavius_cache_set_capacity` | `cache.rs:46` | 257 | Yes · no UI caller found |
| `octavius_cache_invalidate` | `cache.rs:54` | 258 | Yes · no UI caller found |
| `octavius_cache_tier` | `cache.rs:61` | 259 | Yes · no UI caller found |
| `octavius_snap_begin` | `snap.rs:96` | 118 | Yes · exercised by `snap_session_tests`; deliberately off the pointer path (`snap.rs:27-36`) |
| `octavius_snap_evaluate` | `snap.rs:119` | 119 | Same as above |
| `octavius_snap_end` | `snap.rs:164` | 120 | Same as above |
| `octavius_track_forward_selection` | `track_forward.rs:21` | 121 | Yes · live (`track-forward-selection.ts:32`) |

### 3.4 `commands/system.rs`

| Command | File:line | app.rs | Implemented |
|---|---|---|---|
| `octavius_ping` | `system.rs:10` | 71 | Yes · harness/IPC test uses it |
| `octavius_clock_anchor` | `system.rs:18` | 72 | Yes · included |
| `octavius_versions` | `system.rs:25` | 73 | Yes · included |
| `octavius_runtime_status` | `system.rs:37` | 126 | Yes · included |
| `octavius_system_telemetry` | `system.rs:57` | 249 | Yes · included (async, no locks) |
| `octavius_resource_telemetry_start` | `system.rs:64` | 250 | Yes · included |
| `octavius_resource_telemetry_stop` | `system.rs:75` | 251 | Yes · included |
| `octavius_resource_telemetry_summary` | `system.rs:82` | 252 | Yes · included |
| `octavius_resource_telemetry_export` | `system.rs:104` | 254 | Yes · included (test-gated) |
| `octavius_clock_probe` | `system.rs:155` | 261 | Yes · included |
| `octavius_perf_snapshot` | `system.rs:160` | 260 | Yes · included |

No command in this scope is a stub: every registered name has a real body.
`LOAD_PROJECT`, `UNDO` and `REDO` are deliberately no-ops in the reducer
(`octavius-core/src/reducer/reduce.rs:42,1426`); the loader and history own
those operations instead.

---

## 4. Persistence & recovery

### 4.1 File format, schema, migrations (adjacent `octavius-format`)

- Writers emit a versioned envelope `{format: "octavius.project",
  schema_version, generator, project}` (`octavius-format/src/lib.rs:133-156`);
  the format id and schema constants are at `:26-32`.
- The decoder accepts three shapes: versioned envelope, legacy
  `{schemaVersion, project}` envelope, and bare TS-shaped project
  (`lib.rs:162-257`). Newer schemas are rejected with a named
  `TooNew` error instead of partial parsing (`:178-189`); invalid versions
  are `InvalidSchemaVersion`; malformed JSON is `Corrupt` (`:40-70`).
- The migration registry is **empty** (`MIGRATIONS: &[MigrationFn] = &[]`,
  `lib.rs:38`) and only schema v1 exists, so the migration loop at
  `:191-199` currently has nothing to run. The mechanism is implemented,
  unexercised.
- Load repairs: sequence fps/timebase contradictions are repaired and
  reported as `LoadRepair` records (`lib.rs:72-84`, `:202`) that the Tauri
  load/hydrate commands return to the UI (`project.rs:279-284`,
  `:335-338`). Media probes are validated fail-closed (`lib.rs:259-300`);
  clip durations are normalized silently (`:208,232,248`), with no repair
  record.

### 4.2 Save path

`octavius_project_save` / `save_copy` / `save_current`
(`project.rs:126-167`) consume a dialog capability, then
`save_project_to_path_async` (`project.rs:169-207`):

- clone `project` + `revision` under one store lock (`:174-177`);
- write on `spawn_blocking` via `persistence_ops::save_project_to_file`
  (`:179-186`);
- for a normal save, retain the path, clear the recovery-dirty marker, mark
  the recovery session clean at the persisted revision, invalidate the VCS
  engine (`:194-201`);
- deliberately do **not** advance `saved_revision` (comment `:188-193`).

The writer (`persistence_ops.rs:61-83`) prunes track→clip references that
point at missing clips (`:86-91`) and synthesizes missing `MediaAsset` rows
from clip details (`:102-162`) before encoding, so a save cannot produce a
file the strict loader rejects. Writes are atomic (`octavius-format::atomic_write`,
`persistence_ops.rs:80`).

Doc/code contradiction: the module header claims files are written as the
"bare `Project`" (`persistence_ops.rs:1-22`), but the writer calls
`encode_project_file`, which writes the D-29 envelope. The crate's own test
`persistence_ops.rs:506` (`saved_file_uses_d29_versioned_envelope`) pins the
envelope as the real behaviour. The header is stale.

Path trust: the renderer never supplies a project path. A native dialog
issues a token (`project.rs:52-73`); `ProjectIoCapabilities` keeps the path in
Rust, tokens are UUIDs with a 5-minute TTL and are consumed (removed) before
any validation or I/O (`state/project_io_caps.rs:15,84-124`). Save targets
require an existing canonical parent; load targets require an existing file
with `octavius`/`json` extension (`project.rs:78-116`). Note the asymmetry:
save does not enforce an extension (`:78-97`).

### 4.3 Load / hydrate

`octavius_project_load` (`project.rs:215-285`), synchronous:

1. consume load token (`:220-223`);
2. `load_project_from_file` → `octavius_format::decode`
   (`persistence_ops.rs:170-181`);
3. full VCS publication gate before the project can become live state
   (`project.rs:226-231`);
4. materialize legacy storage modes (`:232`, impl `persistence_ops.rs:283-336`),
   allow linked video sources (`:233`);
5. `replace_project` under the store lock, dropping history and clipboards,
   then read revision/changed (`:237-242`);
6. shut down the old recovery session and start a new one for the loaded
   file (`:244-257`). A `RecoverySession::start` failure is silently ignored
   (`if let Ok(rec)` with no else, `:248-256`);
7. set current path, `saved_revision = revision`, clear dirty marker,
   invalidate cached VCS engine (`:259-262`);
8. invalidate render caches, clear the audio reuse cache, re-point the asset
   directory, re-seat the matte provider (`:263-271`);
9. emit `project-changed`, kick GPU warm, return `{project, repairs}`
   (`:272-284`).

`octavius_project_hydrate` (`project.rs:304-339`) is the boot path fed by the
UI's localStorage project. It decodes from a JSON value, materializes legacy
modes, replaces the project, invalidates caches, re-points assets/mattes and
emits. Differences from File Open, all real:
- **no publication gate**;
- **no recovery session** started;
- **`saved_revision` is not advanced**, so after hydrate revision = 1 while
  saved_revision = 0 (initialized at `state/core.rs:555`), i.e. the app boots
  "dirty" and can write a recovery snapshot of an unmodified project.

### 4.5 Crash recovery / autosave

There is **no Rust timer for autosave**. The recovery write is driven by the
UI calling `octavius_vcs_trigger_recovery_snapshot`
(`commands/vcs.rs:609-665`, frontend `native-vcs-client.ts:496`; cadence
`UNVERIFIED`).

- `AppState` holds `saved_revision`, `last_recovery_save`,
  `recovery_first_dirty`, `recovery_session` (`state/core.rs:394-400`).
- `RecoverySession` (adjacent `octavius-format/src/recovery.rs:149-282`)
  creates `<base>/Recovery/<timestamp>-<pid>/` with `session.lock` (OS file
  lock, crash detection without PID polling), `session.json`, and
  `snapshot.octavius`, all written atomically.
- Debounce/max-wait constants 5 s / 30 s live in `commands/vcs.rs:21-22`, and
  the command re-implements the debounce decision at `:626-630` rather than
  calling `RecoverySession::should_snapshot` (`recovery.rs:216-232`), which is
  used only by its own tests. This is duplicated logic.
- `session.mark_dirty(rev)` then `save_snapshot` happen immediately, so the
  session's internal debounce state is bypassed (`vcs.rs:655-660`).
- `scan_recovery_candidates` (`recovery.rs:286-347`) skips sessions whose OS
  lock is still held, and only offers sessions with snapshot + meta and
  `clean_exit == false` (`:317-331`). But nothing ever persists
  `clean_exit = true`: `shutdown()` sets it in memory and then deletes the
  directory (`recovery.rs:275-281`). If that delete fails (`let _ =`), a
  cleanly closed session is still offered as a crash candidate.
- Recovery of a candidate (`vcs.rs:550-589`): candidate path is validated
  against the server-derived recovery root (`commands/recovery_paths.rs:17-48`,
  canonicalized, junction-safe), decoded, publication-gated, persisted to the
  project file **before** touching live state, hydrated, and the session
  directory removed. `saved_revision` is deliberately not advanced
  (`vcs.rs:576-579`).
- Discard (`vcs.rs:593-605`) deletes only the validated session directory.
- The `active: Arc<AtomicBool>` field on `RecoverySession`
  (`recovery.rs:156,202,276`) is never read (`dead field`).

### 4.6 Asset store

`octavius-app/src/asset_store.rs`:
- `<base>/project-<sanitized-id>/assets` (`:126-142`), name fallback when the
  id is unusable, loud `EmptyProjectIdentity` otherwise.
- Content-addressed destination `<sha256[..16]>.<ext>` (`:146-160`).
- Ingest streams and hashes in one pass into a `.ingest-<pid>-<nonce>.part`
  staging file (`:188-232`, `:296-387`), dedupes only after verifying the
  existing destination actually hashes to the staged hash (integrity, not
  size), re-stages truncated/corrupt copies, and refuses to register a
  truncated asset (`:346-386`).
- Staging publish follows the same rule (`asset_store/staging.rs:125-215`);
  abandoned staging files are swept at boot, keeping files owned by live
  processes (`:241-288`). The shell wires the sweep in `process_lifecycle.rs:18`.
- Concurrency note: the dest-exists → remove → rename window is not
  serialized across processes; two simultaneous ingests of identical bytes
  can both rename. The bytes are identical by construction (same hash), so
  the outcome is correct, but the path is not lock-protected.

### 4.7 Interchange

`octavius-app/src/interchange.rs` is a complete XMEML import/export plus an
OTIO "pilot" JSON export, with explicit `UnsupportedFeatureNotice`
classification instead of silent flattening (`:16-22`, `:133`, `:294`,
`:379`, `:678`). It is **not reachable from the desktop shell**: a repo-wide
search for `export_xmeml|import_xmeml|export_otio_pilot|project_to_interchange`
finds only the module itself and its tests, and no Tauri command or UI code
references interchange. Classification: implemented + unit-tested, unused by
the product.

---

## 5. Concurrency & robustness

### 5.1 Lock inventory and ordering

- `parking_lot::Mutex` throughout (`lib.rs:20`) → no poisoning; a panic while
  holding a lock does not surface as an error, it just releases.
- Documented order 1: `publish_gate → preview_snapshot → frame_cache`
  (`state/core.rs:612-624`, `:907-925`, `:630-656`).
- Documented order 2: `store` and `playback` are never held together
  (`state/core.rs:54-60`). In practice transport operations take
  `transport_gate → playback`, release, then `store`
  (`state/transport.rs:208-238`, `:89-101`), and dispatch takes `store`,
  releases, then `transport_gate → playback` for mirroring
  (`commands/dispatch.rs:198-220`). No path I read holds `store` while
  acquiring `playback`.
- `cache_insert_is_current_holding` exists precisely because `frame_cache`
  is non-reentrant; the live worker holds the guard across check + insert
  (`state/core.rs:1141-1178`), with a regression test
  (`state_cache_tests.rs:489`).

### 5.2 Lock-held-across-work findings

- `octavius_vcs_trigger_recovery_snapshot` holds `recovery_first_dirty`,
  `last_recovery_save` and `recovery_session` while acquiring the store lock,
  encoding the whole project to JSON, and performing file I/O
  (`commands/vcs.rs:619-660`). This is the inverse order
  (`recovery_* → store`) of the save path (`store`, released, then
  `recovery_first_dirty`, `project.rs:174-200`). I found no cycle today
  because the save path does not hold the store while taking the recovery
  locks, but the edge is unlisted in the documented lock order and long FS
  work under locks is a latency risk.
- `octavius_vcs_scan_recovery` holds the `recovery_session` lock across a
  filesystem scan (`vcs.rs:542-545`).

### 5.3 Async paths

Only a few in-scope commands are async: `octavius_project_save*` and
`octavius_track_mask`. Both clone/snapshot under a lock and then
`spawn_blocking`, with no guard held across `.await`
(`project.rs:174-186`; `commands/dispatch.rs:278-332`). `State<'_, AppState>`
across the await is sound because `AppState: Send + Sync` is asserted by
`state_cache_tests.rs:14`.

### 5.4 Panics / unwraps

A grep for `.unwrap()/.expect()/panic!` over the four central files
(`commands/dispatch.rs`, `commands/project.rs`, `state/core.rs`,
`state/transport.rs`) returns **zero** matches. The remaining unwraps are in
test modules, or these non-test sites:

- worker-spawn/invariant expects: `state/still_acquisition.rs:146,301,400`,
  `state/render_scheduler.rs:184,435`,
  `dispatch_fenced.rs:466` (`expect("verified approval present")` after a
  checked lookup).
- float ordering unwraps that panic on NaN: `timeline_view.rs:274`,
  `timeline_ops/markers.rs:40,80` (marker times come from project JSON and
  arithmetic; a NaN would abort the IPC call).
- `state/still_acquisition_types.rs:237` unwraps `declared` inside an error
  formatter; it is flow-guarded by the `bail!` at `:222-227`, so it is safe
  today but fragile to edits.
- `transition_ops.rs:111,119` unwraps are guarded by `is_some()` in the same
  expression.

### 5.5 Race risks (labelled by evidence)

- Concurrent saves to the same path are not serialized: each call snapshots
  the project under the lock, then writes on a blocking thread; atomic
  temp+rename makes it last-writer-wins, not corrupt. Edits made during a
  save are not in that file (by design, snapshot at save start).
- `emit_project_changed` runs after the store lock is released
  (`models.rs:217-229`). Two concurrent mutations can therefore emit
  revisions out of order (rev N+1 before rev N). Whether every UI mirror
  tolerates a non-monotonic event is `UNVERIFIED` (frontend mirror code is
  outside this draft's verified set).
- `octavius_dispatch` re-reads store truth after releasing the lock to mirror
  the transport (`commands/dispatch.rs:211-218`); a concurrent change can
  make it mirror a newer value. That is idempotent, so benign.
- Save marks recovery clean at the revision captured before the write
  (`project.rs:174-200`); a crash during the write leaves the recovery
  snapshot valid.

---

## 6. Defects, stubs, dead code, duplication

Severity is my judgement from evidence; none of these was executed.

| # | Kind | Finding | Evidence | Severity |
|---|---|---|---|---|
| D1 | broken-inconsistent (latent) | `dispatch_fenced` classifies `COPY_SELECTION`, `EFFECT_COPY`, `EFFECT_COPY_ALL` as `OperationClass::TransportMirror` and therefore never routes them to `dispatch_store_local`; the reducer returns `false` for them, so a fenced copy is a NoOp receipt and the clipboard is not filled. Unfenced `dispatch` handles them correctly. | `dispatch_fenced.rs:254-258`; `command_registry.rs:304,320-321`; `reduce.rs:1101-1106`; `dispatch.rs:116-118` | Medium (latent) |
| D2 | broken-inconsistent | Boot hydrate leaves `saved_revision` at 0 while the store revision becomes 1 → UI reports dirty at boot; recovery snapshot of an unmodified project is possible. | `project.rs:304-339` vs `:259-260`; `state/core.rs:555`; `vcs.rs:612-615` | Medium |
| D3 | broken-inconsistent | `octavius_project_hydrate` skips the VCS publication gate that File Open and recovery both enforce for the same live-state transition. | `project.rs:230-231,568` vs `:304-339` | Medium |
| D4 | implemented-incompletely-integrated | No Rust autosave timer; recovery depends entirely on the frontend calling `octavius_vcs_trigger_recovery_snapshot`. | `vcs.rs:609-665`; `native-vcs-client.ts:496` | Medium (design) |
| D5 | duplicated | Recovery debounce/max-wait reimplemented in the shell instead of `RecoverySession::should_snapshot`; the session method is production-dead. | `vcs.rs:21-22,626-630`; `recovery.rs:216-232` | Low |
| D6 | broken-inconsistent | `clean_exit` is never persisted true (shutdown deletes the dir); a leftover dir after a failed delete is offered as a crash candidate. | `recovery.rs:275-281`, `:320` | Low |
| D7 | dead code | `RecoverySession::active` is written and never read. | `recovery.rs:156,202,276` | Low |
| D8 | silent failure | `RecoverySession::start` error on File Open is discarded; the project runs without crash protection and nothing is logged. | `project.rs:248-256` | Medium |
| D9 | misreport | Save returns `bytes` = length of the bare project JSON, not the envelope actually written. | `project.rs:182`, `persistence_ops.rs:66-83` | Low |
| D10 | error-contract inconsistency | Historical-preview decline returns `Ok(false)` on the unfenced path but a typed `Err` on the fenced path; the two dispatch APIs also use `String` vs `CommandErrorEnvelope`. | `dispatch.rs:176-181` vs `:796-804` | Low |
| D11 | duplicated | `dispatch_fenced`'s Content branch re-implements `dispatch` and omits the `UpdateEffect` param-diff optimization (correct, but pushes whole snapshots). | `dispatch_fenced.rs:291-327` vs `dispatch.rs:127-181` | Low |
| D12 | duplicated classification | `is_undoable` (reducer) and `command_capability().operation_class` (registry) are independent classifications of the same 118 commands; only four variants are sampled in a test. | `reduce.rs` `is_undoable`; `command_registry.rs:483-501` | Medium (structural) |
| D13 | latent state leak | `Store::replace_project` clears `clipboard` and `effect_clipboard` but not `clipboard_keyframes`. Paste only reads keyframes for ids present in `clipboard`, so it is currently unreachable, but it is stale state retained across project swaps. | `dispatch.rs:653-668` | Low |
| D14 | implemented-unused | `interchange.rs` (XMEML + OTIO pilot) has no IPC or UI entry point. | `interchange.rs:294,379,678`; repo-wide grep | Info |
| D15 | legacy/unused | `shell_bindings.rs`, `timeline_view.rs`, `app_state.rs`, `toolbars.rs`, `notices.rs`, `colorpicker.rs`, `color_picker_tokens.rs`, `ui_tokens.rs` are Slint-era view models with no consumer in the Tauri shell (`timeline_view` constants are used only by `timeline_ops` tests). | repo-wide grep; `lib.rs:1-10` | Info |
| D16 | implemented-unused | `text_ops`, `source_ops`, `color_ops`, `audio_ops`, `keyframe_ops`, `transition_ops` are tested library surfaces with no caller found in the repo. | repo-wide grep; e.g. `text_ops.rs:174-217` | Info (may be planned API) |
| D17 | duplicated authority | Snap math exists twice: native `SnapEngine` sessions and the TS pointer-path engine, deliberately (documented). | `snap.rs:27-36` | Info |
| D18 | test-surface asymmetry | `octavius_batch_begin` is registered in test builds but `octavius_batch_end`/`cancel` are not; `octavius_dispatch`, `dispatch_fenced`, `undo`, `redo`, `project_load`, `project_hydrate` are `cfg(not(test))`, so IPC tests cannot exercise them. | `app.rs:83-117` | Low |
| D19 | code hygiene | Duplicated `#[cfg(not(test))]` attributes on three registrations. | `app.rs:30-31,98-99,101-102` | Info |
| D20 | sync I/O on command thread | `octavius_project_load` is synchronous: file read, decode, publication gate and materialization all run on the IPC thread. | `project.rs:215-285` | Low |
| D21 | stale docs | `persistence_ops.rs` header describes bare-project saves; reality is the D-29 envelope. | `persistence_ops.rs:1-22` vs `:66-83`; test `:506` | Info |
| D22 | partial success reporting | `Store::paste_from_clipboard` returns `true` even when no clip was added (e.g. missing lanes), possibly with no selection change. | `dispatch.rs:304-356` | Low |
| D23 | validation asymmetry | Save dialog target accepts any extension; load restricts to `.octavius`/`.json`. | `project.rs:78-116` | Low |
| D24 | bounded receipt log | Receipts cap at 256; `transaction_status` returns `Unknown` once a receipt is evicted, so late replays look unknown. By design but worth UI awareness. | `dispatch_fenced.rs:20,184-196` | Info |
| D25 | NaN panic surface | `partial_cmp(..).unwrap()` on user data in timeline/marker view projections. | `timeline_view.rs:274`; `timeline_ops/markers.rs:40,80` | Low |

No placeholder/mock command bodies were found in this scope. `VCS_ENABLED = false`
(`state/core.rs:44`) is a deliberate product kill-switch, not a stub: VCS
commands still have real bodies.

---

## 7. Test evidence

Tests are present; **none were executed in this pass** (no builds), so this is
"tests exist", not "tests pass".

`octavius-app` (inline `#[test]`, counted per file):

| Area | Tests |
|---|---|
| `dispatch.rs` | 62 |
| `timeline_ops/tests.rs` | 71 |
| `media_ops.rs` | 22 |
| `asset_store/tests.rs` | 20 |
| `persistence_ops.rs` | 13 |
| `ui_tokens.rs` | 13 |
| `colorpicker.rs` | 14 |
| `export_manager.rs` | 10 |
| `timeline_view.rs` | 8 |
| `changed_slices.rs` | 7 |
| `dispatch_fenced.rs` | 4 |
| others (app_state, keyframe, source, shell, text, timeline, toolbars, transition, audio, color, preview_default) | 1-7 each |
| **Total inline** | **295** |

Plus integration tests in `octavius-app/tests/`:
`bridge_wire_contract.rs` (UI payload → `EditorCommand` → reducer),
`drop_wire_contract.rs`, `parity_replay.rs`, `settings_wire_contract.rs`,
`transition_visual_guard.rs`.

`octavius-format`: `recovery.rs` has 3 inline tests (lock lifecycle, debounce,
scan/discard); the crate also has a `tests/` directory (not inventoried).
`commands/recovery_paths.rs`: 7 tests (traversal, absolute escape, junction,
wrong file name, nesting, missing, valid). `state/project_io_caps.rs`: 5 tests.
`dispatch_fenced.rs`: fence/lineage, receipt idempotency, batch rollback vs
lifecycle, split id mapping + atomic delete.

`src-tauri` test suite (31 files under `src/tests`, 5 integration files under
`tests/`). Relevant to this scope: `project_io_capability_tests.rs` (direct
command calls: single-use tokens, wrong operation, save-as/load/repeat save
identity), `ipc_boundary_tests.rs` (real IPC: registration, camelCase args,
ACL origin rejection, recovery path containment, project save token flow),
`recovery_ipc_tests.rs`, `state_cache_cache_tests` (`state_cache_tests.rs`,
preview/cache era invariants incl. the frame-cache self-deadlock regression at
`:489`), `snap_session_tests.rs`, `storage_readback.rs`,
`project_drift_tests.rs`.

Coverage gaps established by search:
- no `src-tauri` test invokes `octavius_dispatch`, `octavius_dispatch_fenced`,
  `octavius_undo`/`octavius_redo` through IPC (they are `cfg(not(test))`);
  `octavius-app` tests cover `Store` itself, and `bridge_wire_contract`
  covers the wire shapes, but the Tauri wrapper (preview invalidation, event
  emission, transport mirror) is only exercised end to end.
- no test asserts `OperationClass` agrees with `is_undoable` across the 118
  commands (only four samples, `command_registry.rs:483-501`).
- no test covers the D1 fenced-copy path.
- boot hydrate's `saved_revision`/recovery-session gap (D2/D3) is untested.

---

## 8. Open questions

1. Does the boot sequence reset `saved_revision` after
   `octavius_project_hydrate` (D2), or is "dirty at boot" intentional
   ("localStorage is uncommitted")? I saw no such reset in Rust.
2. How often does the UI call `octavius_vcs_trigger_recovery_snapshot`
   (`native-vcs-client.ts:496`), and does it also fire on project close?
   UNVERIFIED (frontend cadence not traced).
3. Are `interchange`, `text_ops`, `source_ops`, `color_ops`, `audio_ops`,
   `keyframe_ops`, `transition_ops` intended future surfaces or leftovers?
   No roadmap doc was consulted; the repo is the source of truth and no
   caller exists.
4. Are `octavius_snap_*`, `octavius_cache_*`, `octavius_effect_*`,
   `octavius_clipboard_cut`, `octavius_shape_add` dead IPC surface, or invoked
   dynamically somewhere I did not match? I only searched
   `apps/editor-ui/src` for the literal names.
5. The 5-minute capability TTL (`project_io_caps.rs:15`): if a user leaves the
   save dialog result pending longer than that, the save is rejected and the
   dialog must be reopened. Intended UX?
6. Do the `is_undoable` and `OperationClass` tables actually agree for all 118
   commands (D12)? Only a full cross-check test would answer it.
7. Is `VCS_ENABLED = false` (`state/core.rs:44`) the current shipping
   configuration, or a development-mode default overridden elsewhere? I saw
   only the constant in the scope I read; the VCS draft (08) should confirm.
8. Is the out-of-order `project-changed` emission acceptable to every UI
   mirror (revision monotonicity assumption)?
