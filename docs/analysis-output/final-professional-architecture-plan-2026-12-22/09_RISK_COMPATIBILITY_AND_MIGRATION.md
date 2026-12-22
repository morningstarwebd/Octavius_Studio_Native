# 09 - Risk, Compatibility and Migration

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## 1. Project data and file format

| Risk | Current state | Mitigation | Rollback |
|---|---|---|---|
| Envelope migration | Writer emits `{format, schema_version, generator, project}` (`octavius-format/src/lib.rs:131-135`); reader accepts envelope, legacy envelope and bare JSON (`:162+`) | Keep the reader accepting all three; test unknown-field preservation; never silently drop data | Revert to the bare writer only if a reader regression is proven - old files still load either way |
| Schema version growth | `CURRENT_SCHEMA_VERSION` single constant; migration registry exists | Add migrations explicitly; reject newer versions loudly (`TooNew`) | Version stays readable by older builds only if schema is unchanged |
| Unknown fields | Not preserved by default serde | Preserve at envelope and nested levels or reject loudly (contract C5) | Per-field serde defaults |
| Save-time repair | `save_project_atomic` prunes dangling refs and synthesises missing assets (`persistence_ops.rs:76-77,102-162`) | Retain as a fail-safe while the inventory becomes consistent; remove the normal-path reliance | Keep the repair until the registry is authoritative |

## 2. Media registry migration

| Risk | Mitigation |
|---|---|
| Existing project asset ids change | Preserve logical `asset_id`; blobs dedupe by content hash |
| Missing media after migration | Explicit `Offline`/`Missing` status; never drop rows |
| Reference loss across undo/VCS/recovery | Reference index includes all owners before enabling GC |
| Orphan blobs | GC only after the reference index is proven complete; durable markers |
| Double import | Content-addressed dedupe |
| Old VCS snapshots | Restore through the compatibility reader and rebuild references explicitly |

Acceptance before enabling GC in production: reopen round-trip, shared-blob test, lease-vs-GC test, crash-recovery test.

## 3. Command protocol compatibility

| Change | Compatibility handling |
|---|---|
| Receipt gains `id_mappings` | `#[serde(default)]` on Rust; optional in TS - old shells and new frontends interoperate |
| Unknown-id delete declines | Behaviour change; frontend already treats `false` as failure |
| Undo/redo declined during batch | UI must surface a message; no silent ignore |
| `FrameResult` uncertainty | New API; existing callers keep their path until migrated |

## 4. Frontend / backend interop

Deploy order must tolerate mixed versions during development: frontend tolerates a missing field, backend tolerates an absent optional argument. A hard break requires a version bump in the envelope and a documented minimum shell version.

## 5. Rendering and capability migration

- The generated capability table must land together with both Rust and TS outputs, so a revert is one change of generated files.
- Any operation removed from the UI must still be accepted by the backend until the UI is updated (no mid-version breakage of saved projects).
- CPU-only routing must be explicit before declaring GPU support.

## 6. History and undo

Changing history entry shapes is internal to the process - history is not persisted. Verify `HistoryEntry` serialization is not part of any saved project or VCS snapshot before changing it; if it is, include a migration.

## 7. Worker and shutdown changes

- Shutdown wiring changes process exit behaviour. Risk: a shutdown that hangs delays exit. Mitigation: bounded deadline with a visible failure, and `prevent_exit` only once.
- Rollback: remove the exit hook; the OS reclaim still terminates the process.

## 8. Concurrency and working-tree risk

The repository has concurrent owners (63 tracked files modified externally at examination). Any implementation must:
1. Pin a snapshot with hashes.
2. Declare exclusive ownership.
3. Stop on an unexpected hash change.
4. Never overwrite another owner's work.

## 9. Compatibility test matrix

| Test | Purpose |
|---|---|
| Open a project saved by the previous bare-JSON writer | Backward compatibility |
| Open a legacy envelope (`schemaVersion: 1`) | History compatibility |
| Open a project from the current envelope writer | Current format |
| Save → reopen → compare all fields including unknown ones | Round-trip fidelity |
| VCS snapshot vs disk vs memory canonical hash | Three-representation invariant |
| Old frontend + new shell (missing optional fields) | Protocol tolerance |
| New frontend + old shell (extra arguments ignored) | Protocol tolerance |

## 10. Residual risks

- Live WebView2 and installation can regress without automated coverage until QUAL-01/02 environments exist.
- Audio semantics changes carry a real-time risk that only real-device tests cover.
- The working tree is actively changing; any plan can be invalidated by external edits.
