# Integration Ledger

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## Contract versions and interface assumptions per workstream

| Workstream | Contract in force | Interface assumptions | Reconciled |
|---|---|---|---|
| A - Bridge/commands | `CommandEnvelope` + `TransactionReceipt { transaction, command_tag, payload_digest, base, result, outcome, id_mappings }` (`dispatch_fenced.rs:22-73`) | Temporary ids supplied by the client; receipt maps them; transaction id is the idempotency key | Parity harness asserts mappings and revisions |
| B - Timeline/time | `RationalTime`/`FrameRate`/`FrameResult` (`temporal.rs`, `wire_time.rs`) | Ticks are the internal authority; f64 ms only at the wire; ambiguity is reported, never silently resolved | `wire_time` 6/6; `check_numerics.py` 54/54 |
| B - History | Five entry forms; batch guard; quarantine | No per-command policy yet | HIST-01 pending CMD-01 |
| C - Media | `MediaAsset.duration` in **seconds** by producer convention (`media_ops.rs:408`) | Consumers convert; no delete/GC authority verified | D-22 refuted |
| C - Persistence | Versioned envelope `{format, schema_version, generator, project}` (`format/lib.rs:131-135`); decode accepts legacy shapes | Save is atomic; recovery journal is secondary | Round-trip executed in the harness |
| D - Lifecycle | `ExitRequested` → `prevent_exit` → shutdown → `exit` (`app.rs:709-711`); `WorkerSupervisor` admission states | Cancellation tokens do not join tasks; handles must be owned | Supervisor unit tests reported |
| E - Recovery | `RecoverySession` created in the project path; `mark_clean(persisted_revision)` | The persisted revision is the snapshot's, never the current one | Source read |
| F - Audio | Shared streaming semantics; explicit channel layout | 150 ms Lane B drain and -1.0 dBTP headroom are unproven as production semantics | Track chain 6/6 executed |
| G - Qualification | Status labels per `IMPLEMENTATION_PROGRESS.md` | A blocked gate is never a pass | - |

## Cross-workstream boundaries

- `snapshot`/`protocol` and receipt types: changed only with A and C reviewing together.
- `engine-core/reducer.ts`: owner B; A submits proposals.
- The parity harness is the integration witness for A↔B.

## Current tree

68 tracked files modified externally at last count plus this programme's changes; 0 staged; 0 committed. Every boundary change must be re-hashed before integration.
