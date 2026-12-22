# Wave 1 - Command Architecture Results

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Scope:** CMD-01 (canonical command semantics), CMD-02 (identity and receipts).

## Status: PARTIAL - CMD-02 implemented, CMD-01 not implemented

| Item | Status | Evidence |
|---|---|---|
| `IdMapping { temporary_id, authoritative_id, entity_kind }` on the transaction receipt | **IMPLEMENTED (source-verified)** | `octavius-app/src/dispatch_fenced.rs:56-72` (`IdMapping`, `entity_kind`), populated for split at `:330-353` |
| Atomic delete request validation | **IMPLEMENTED (source-verified)** | `octavius-core/src/reducer/clips.rs` `delete_clips_linked`: returns `false` if the request is empty **or any requested id is missing** |
| One canonical `CommandSemantics` descriptor for every command | **NOT IMPLEMENTED** | No `CommandSemantics` / `command_semantics` symbol exists in `rust/engine/crates` (search executed). Ordinary and fenced dispatch remain two entry paths over the same reducer, but no single exhaustive policy table exists. |
| No clipboard silent no-op | **UNVERIFIED** | Requires the descriptor or a per-command audit; not executed |
| Receipt distinguishes a true no-op from applied | **PARTIALLY-VERIFIED** | Receipt carries `applied`/outcome; exact enum behaviour not re-read |
| Failed transaction leaves state, history and revision unchanged | **PARTIALLY-VERIFIED** | Fenced store has rollback/batch-poison primitives (`dispatch_fenced.rs:341`, tests in `octavius-app` 294/294 run this session); a forced-failure integration test was not run |
| Idempotency / duplicate handling | **IMPLEMENTED (source-verified)** | `dispatch_fenced` returns the stored receipt for a matching transaction id and rejects payload reuse (`IdReused`); tests exist in `octavius-app` |

## What could be implemented in this programme

Nothing further in this workstream: `dispatch_fenced.rs` and `engine-core/reducer.ts` are owned by the concurrent programme (tracked modifications) and were not edited. Editing them would overwrite another owner's in-progress work, which the assignment forbids.

## Required acceptance test - NOT RUN

```
Split -> receipt -> reconcile ids -> select mapped clip -> move -> delete -> undo -> redo -> save -> hydrate -> verify
```

This integration workflow is the gate for CMD-01/CMD-02 completion. It has not been executed.

## Conclusion

The identity half of Wave 1A is implemented at source; the semantic-classification half is not. Wave 1A is **not complete**.
