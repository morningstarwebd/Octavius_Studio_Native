# Wave 1 - Command Completion

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Basis:** read-only revalidation of the currently owned source. No file in this workstream was edited (ownership not released - see `WAVE_1_OWNERSHIP_AND_HANDOFF.md`).

## CMD-01 - Canonical command semantics

| Requirement | Status | Evidence |
|---|---|---|
| Exhaustive command descriptor | **NOT IMPLEMENTED** | No `CommandSemantics`/`command_semantics` symbol in `rust/engine/crates` (search executed) |
| One canonical execution path | **PARTIAL** | Both entries reach `Store::dispatch_fenced` (`dispatch_fenced.rs:193`) and the same reducer; ordinary/fenced wrappers remain |
| Per-command history policy | **NOT IMPLEMENTED** | Five history entry forms remain; no policy table |
| Explicit applied / no-op / error outcomes | **PARTIAL** | `ReceiptOutcome` (`dispatch_fenced.rs:38`), `TransactionReceipt` (`:47`); no full audit of every command's outcome |
| Atomic failure behaviour | **PARTIAL** | `rollback_batch` (`:341`), batch poisoning (`:155-159`); forced-failure integration test not run |
| Idempotency | **IMPLEMENTED (source-verified)** | Stored receipt returned for a matching transaction; `IdReused` on payload mismatch (`:202-210`) |
| Identity mapping | **IMPLEMENTED (source-verified)** | `IdMapping` (`:56-59`), `id_mappings` on the receipt (`:72`), populated for split (`:330-353`) |
| Atomic delete request | **IMPLEMENTED (source-verified)** | `delete_clips_linked` returns `false` if the request is empty or any id is missing (`reducer/clips.rs:8-11`) |

## CMD-02 - Integration qualification

**Status: BLOCKED.**

The required workflow - split → receipt → reconcile → select → move → delete → undo → redo → save → hydrate - needs:
- the fenced dispatch internals currently owned by the other programme;
- a long-running integration harness across Rust and the TS mirror (none exists in the repository as an executable test).

Source inspection is explicitly not accepted as integration proof, so CMD-02 is not marked complete.

## Minimal design for the descriptor (for the owner or the next wave)

```rust
// octavius-core/src/command.rs - single exhaustive table, no permissive default
pub struct CommandSemantics {
    pub history: HistoryPolicy,       // None | SemanticInverse | SnapshotFallback
    pub atomicity: CommandAtomicity,   // Single | TransactionalBatch | ExternalEffect
    pub projection: ProjectionPolicy,  // ApplyReceipt | ReconcileSnapshot
    pub execution: CommandExecution,  // LocalReducer | RuntimeOperation | ExternalEffect
}

pub fn command_semantics(cmd: &EditorCommand) -> CommandSemantics {
    match cmd { /* every variant listed; compiler enforces exhaustiveness */ }
}
```

The match must be exhaustive without a wildcard, so adding a command fails to compile until its policy is declared.

## Conclusion

CMD-01 is not complete (descriptor and history policy missing). CMD-02 is blocked. The identity half of the command architecture is implemented and source-verified.
