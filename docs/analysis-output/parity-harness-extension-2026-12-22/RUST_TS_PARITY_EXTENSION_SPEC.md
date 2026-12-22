# Rust/TS Parity - Extension Specification

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Preparation only** - shared ownership has not been released. This document defines the exact extension; it does not implement it.

## 1. Rust runner exposes each command's receipt

**File:** `rust/engine/crates/octavius-app/examples/parity_runner.rs` (CLEAN).
**Change:** extend `StepOut` and dispatch through the fenced entry, keeping a `mode` field for backward compatibility.

```rust
#[derive(Deserialize)]
struct Input { initial: serde_json::Value, commands: Vec<EditorCommand>,
               // new, optional: "state" (current) | "fenced"
               #[serde(default)] mode: Option<String> }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StepOut {
    applied: bool,
    history_depth: usize,
    project: serde_json::Value,
    // new: present only in fenced mode
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt: Option<TransactionReceipt>, // dispatch_fenced only
    #[serde(skip_serializing_if = "Option::is_none")]
    fence: Option<RevisionFence>,        // store fence after the step
    #[serde(skip_serializing_if = "Option::is_none")]
    undo_fence: Option<RevisionFence>,   // undo_fenced / redo_fenced return RevisionFence, not a receipt
}
```

Fenced loop:

```rust
let mut fence = store.fence();
for (i, cmd) in input.commands.into_iter().enumerate() {
    let tx = deterministic_tx_id(i); // stable per step, e.g. Uuid::from_u128(i as u128 + 1)
    let (applied, receipt, undo_fence) = match cmd {
        // Verified signatures: dispatch_fenced.rs:376,388 return RevisionFence, not TransactionReceipt.
        EditorCommand::Undo => { let f = store.undo_fenced(fence)?; fence = f; (true, None, Some(f)) }
        EditorCommand::Redo => { let f = store.redo_fenced(fence)?; fence = f; (true, None, Some(f)) }
        other => {
            let r = store.dispatch_fenced(tx, fence, other)?;
            if let Some(result) = r.result { fence = result; }
            (matches!(r.outcome, ReceiptOutcome::Committed), Some(r), None)
        }
    };
    steps.push(StepOut { applied, history_depth: store.history.depth(), project: ..., receipt, fence: Some(fence), undo_fence });
}
```

The deterministic transaction id is the idempotency key: rerunning the same step reuses it and must return the original receipt.

## 2. Temporary → authoritative id reconciliation

- The script keeps the Rust receipt's `id_mappings` per step.
- It applies them to the **TS** project (`replaceIdsEverywhere`: clip dictionary keys, track `clipIds`, `ui.selection`, link groups, effect/keyframe references) exactly as the production `reconcileReceipt` does.
- `remapDynamicIds` is removed for identity scenarios - ids are compared as real values after reconciliation.
- Assertion: every `temporary_id` is absent and every `authoritative_id` is present in the reconciled project.

## 3. Base and committed revisions

- `receipt.base` equals the fence supplied for that step.
- `Committed` → `receipt.result == Some(next fence)` and `next.revision == base.revision + 1`.
- `NoOp` → `result` is `None` or equal to base (per actual implementation) and the fence does not advance.
- The runner's final `fence` equals the last committed fence.
- Torn down by comparing the Rust fence to the TS store's revision after each step (the TS store exposes its revision; exact accessor determined during implementation).

## 4. Applied, no-op and rejected outcomes

Map and assert per step:

| Rust `ReceiptOutcome` | TS observed | Assertion |
|---|---|---|
| `Committed` | declared mutation semantics hold | outcome committed, revision advanced by exactly 1, and the history effect matches the command's policy. The canonical project diff may be **empty** if the command only commits metadata outside the project projection; the assertion is on semantics, not on a non-empty diff |
| `NoOp` | `applied = false` | project identical to previous step |
| `Rejected { reason }` | dispatch declined | no project mutation, no history entry |
| `Expired` | - | not expected in this harness |

The script currently discards `applied`; the extension compares it against a TS-observed change for every step.

## 5. Undo/redo against canonical states

- After each mutating step, capture `after_ts` and `after_rust`.
- Dispatch `UNDO`; assert both sides equal the previous step's canonical state.
- Dispatch `REDO`; assert both sides equal the captured `after`.
- Assert history depth before/after matches on both sides.

## 6. TypeScript hydration

- After a sequence, rebuild a fresh `EngineStore` from the Rust project JSON: `new EngineStore(structuredClone(rustProject))`.
- Verify more than "the object loads": the hydrated store's revision/envelope semantics, its selection state, and every identity reference (clip keys, track references, link groups, effect/keyframe ids) equal the pre-hydration values.
- Dispatch a follow-up command addressing an id that Rust minted.
- Assert it resolves on both sides - identity survives hydration - and that the follow-up's receipt continues the same revision sequence.
- Assert the hydrated canonical state equals the pre-hydration state.

## 7. Canonicalization exclusions

| Excluded today | Required change |
|---|---|
| `sceneMoveableRef` | Compare it. If it is genuinely runtime-only, assert it equals the value produced by `SET_SCENE_MOVEABLE_REF` on the TS side and absent/equal on Rust. |
| empty `appliedEffects`, `markers`, `guides`, `keyframes`, `effectIds`, `keyframeIds` | Compare for operations that write them (ripple delete, keyframes, markers); a documented exclusion only for operations that cannot write them. |
| `solo: false` | Compare. It hid the ripple-delete wipe. |

The canonicalizer keeps only exclusions justified per field in a comment.

## 8. Clipboard, speed/reverse, ripple, merged clips

Add to `buildScriptForRate` **only where both sides implement the command** (per the common-universe classification):
- clipboard copy/paste (TS and Rust both have arms);
- speed change and reverse (verify both);
- ripple trim with a locked track and ripple delete on a soloed track with effects;
- a merged/compound clip edit.
For commands that are Rust-only by design (masks, keyframes, roll/slip/slide), the harness asserts the TS side does **not** claim to handle them (classification test), not a false parity requirement.

## 9. Files and ownership dependencies

| File | Owner | Status |
|---|---|---|
| `verify/timeline-parity.mjs` | Concurrent programme | **BLOCKED** (externally modified) |
| `parity_runner.rs` | Unassigned | CLEAN - editable after ownership release |
| `dispatch_fenced.rs` (receipt types) | Concurrent programme | **BLOCKED** |
| `engine-core/index.ts` / `reducer.ts` | Concurrent programme (reducer.ts) | index CLEAN; reducer.ts **BLOCKED** |

**Technical limitation:** the extension cannot be implemented while `timeline-parity.mjs` and `dispatch_fenced.rs` remain externally owned. The smallest compatible change is the runner's fenced mode plus the script's receipt assertions - no new framework.
