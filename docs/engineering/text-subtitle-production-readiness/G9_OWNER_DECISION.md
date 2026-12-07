# G9 Owner Decision (Reconciled)

Date: 2026-12-07 · Author: Text & Subtitle workstream · Status: **CONTRACT PROPOSED — CONTROLLED SLICE AUTHORIZED WITHIN TEXT/SUBTITLE OWNERSHIP.**
Evidence: [S] source-inspected, [P] proposal. No shared file was modified.

Reconciliation of the owner's ten recommendations against `G9_DECISION_REQUEST.md` (Q1-Q10).
Status per item: ACCEPTED · ACCEPTED WITH AMENDMENT · UNRESOLVED / DEPENDENT.

| Q | Question | Owner recommendation | Reconciliation | Status |
|---|---|---|---|---|
| Q1 | Canonical text/caption owner | Rust owns canonical persistent state; TS owns presentation/editing | Matches the request. Amendment: the canonical payload lives in the caption namespace of the existing clip details (or an approved typed slot), not a third store. `Project.captions` stays read-preserve. | ACCEPTED WITH AMENDMENT |
| Q2 | State mutation authority | One authoritative mutation path | Matches. The approved path is the existing dispatch facade; no new command system. | ACCEPTED |
| Q3 | Revision ownership | Rust assigns revisions; TS reconciles | Matches as a target. Current facade reconciles only after a decline; an explicit acknowledged-revision return is a shared-contract change owned by the state initiative. | ACCEPTED, DEPENDENT |
| Q4 | History / undo-redo | One history authority; redo restores recorded results | Matches. Note: the state audit already records a redo re-execution defect (F2), outside this workstream. | ACCEPTED, DEPENDENT |
| Q5 | DTO synchronization | Explicit versioned DTOs; no partial payload replacement | Matches. Requires a generated or conformance-tested Rust→TS contract. | ACCEPTED, DEPENDENT |
| Q6 | Keyframe ownership | One registry with explicit clip/property relations | Matches. Conflicts with the known multiple keyframe owners (state audit S1/K1/K2); shared ownership decision required. | ACCEPTED, DEPENDENT |
| Q7 | Caption/text relationships | Explicit ids and validated relationships | Matches. Resolve `Project.captions` vs caption clips explicitly; never merge. | ACCEPTED |
| Q8 | Persistence | Separate persistent content from transient UI state | Matches. Current `UiState` is persisted inside `Project` (state audit S2); this is a shared change. | ACCEPTED, DEPENDENT |
| Q9 | Compatibility / migration | Versioned migration, round-trip tests, preserve unknown fields | Matches. Our dual-read/dual-write design and semantic comparator implement this. | ACCEPTED |
| Q10 | First slice | Edit → native mutation → validation → revision ack → reconciliation → undo/redo → save/load | Matches. The full slice crosses shared contracts, so its shared part is authorized only after Q3/Q5/Q6/Q8 integration. | ACCEPTED WITH SEQUENCING |

## Contradictions and dependencies surfaced

1. **Revision acknowledgement (Q3)** is not implemented today; the facade reconciles only on decline (`dispatch-facade.ts:121-127, 247-274`).
2. **Redo semantics (Q4)** are a known shared defect (F2), not caption-specific.
3. **Keyframe singleton (Q6)** conflicts with the existing registry + module-level store (K1/K2).
4. **Transient UI state (Q8)** is currently persisted in the project (S2).
5. These four are state-machinery findings; Text & Subtitle must not fix them independently.

## Authorized first slice (within Text/Subtitle ownership)

Slice 0, executable without shared-contract changes:
- Replace the legacy delete-and-recreate preset/regroup paths with in-place mutations through the dispatch facade.
- Preserve clip, track, effect and keyframe identities; batch each gesture; verify semantics with the migration harness.
- No persisted schema change and no shared state file.

Slice 1 (after the shared contract lands):
- One caption: create → edit → reorder words → split → merge → undo → redo → save → reopen, with stable WordIds and preserved overrides.

## Decision record

- The ten recommendations are accepted as the target contract, with the amendments above.
- An unanswered or dependent item is **not** an approval of shared implementation.
- Text & Subtitle may implement Slice 0 now; Slice 1 shared integration is authorized only when the state-machinery owner lands Q3/Q5/Q6/Q8.

`AUTHORIZED: SLICE 0 · SHARED INTEGRATION PENDING · NOT PRODUCTION-READY`
