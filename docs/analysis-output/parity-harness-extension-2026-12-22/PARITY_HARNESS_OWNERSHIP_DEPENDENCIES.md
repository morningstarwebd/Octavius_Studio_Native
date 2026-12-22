# Parity Harness - Ownership and Dependencies

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## 1. Ownership state (captured this session)

| File | Git status | Owner | Consequence |
|---|---|---|---|
| `verify/timeline-parity.mjs` | ` M` (externally modified) | Concurrent implementation programme | Cannot be edited |
| `rust/engine/crates/octavius-app/examples/parity_runner.rs` | CLEAN | Unassigned | Editable after programme ownership is assigned |
| `rust/engine/crates/octavius-app/src/dispatch_fenced.rs` | ` M` (+160/-21, actively changing) | Concurrent programme | Cannot be edited |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | ` M` | Concurrent programme | Cannot be edited |
| `apps/editor-ui/src/features/editor/engine/engine-core/index.ts` | CLEAN | Unassigned | Read-only for now |

## 2. Dependency graph

```
dispatch_fenced.rs receipt types (OWNED)
        │
        ▼
parity_runner.rs fenced mode (CLEAN - implementable after ownership)
        │
        ▼
timeline-parity.mjs assertions (OWNED)
        │
        ├── engine-core reducer id semantics (OWNED)
        └── engine-core index.ts hydration (CLEAN)
                │
                ▼
        PA-01 … PA-12 acceptance
```

The runner extension is useless without the script assertions, and the script cannot assert mappings the runner does not return. Both are required; the script is externally owned, so the extension is blocked as a whole.

## 3. Handoff required

From the concurrent owner:

1. Declaration of completion for `timeline-parity.mjs`, `dispatch_fenced.rs` and `reducer.ts`.
2. Agreement that `parity_runner.rs` is assigned to the Wave 1 harness work.
3. Confirmation that receipt types are stable enough to serialize in the runner.

## 4. What can proceed now

- Nothing that changes the harness. This preparation package (4 documents) is the complete deliverable until ownership is released.

## 5. Risks

| Risk | Mitigation |
|---|---|
| Receipt types change while the runner is written | Pin the type hash at baseline; re-read before editing |
| The script's canonicalization is changed by the owner | Reconcile against the latest script before extending |
| Duplicate implementations | Extend the existing script and runner only - never create a second parity framework |
| The Rust-only command set is mistaken for missing TS work | Classify the common universe first |
