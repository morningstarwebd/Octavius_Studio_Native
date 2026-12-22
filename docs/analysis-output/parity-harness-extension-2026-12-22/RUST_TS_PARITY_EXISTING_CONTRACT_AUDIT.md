# Rust/TS Parity - Existing Contract Audit

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Method:** both harness files read in full in this session. Ownership recorded: `verify/timeline-parity.mjs` is **externally modified** (` M`); `parity_runner.rs` is CLEAN; `dispatch_fenced.rs` is **externally modified**; `engine-core/index.ts` is CLEAN.

## 1. What exists today

### `verify/timeline-parity.mjs` (208 lines)

| Behaviour | Source | Observation |
|---|---|---|
| TS side | imports `EngineStore`, `createEmptyProject` from `engine-core/index.ts` (lines 22-28) | Real reducer |
| TS steps | `runTs` (98-114): `store.dispatch(cmd)` / `undo()` / `redo()`, records **only** `{ project }` | `applied` and history are not recorded on the TS side |
| Rust side | `runRust` (116-130): `cargo run -p octavius-app --example parity_runner` with `{ initial, commands }` | One process per rate |
| Rust steps | runner returns `{ applied, historyDepth, project }`; the script maps **only** `historyDepth` and `project` (126-129) | `applied` is discarded; `historyDepth` is mapped but **never compared** |
| Id handling | `remapDynamicIds` (132-166) renames every non-`c1`/`c2` clip to `__split_N` by track order and every link group to `__link_N` | Id divergence is **erased, not asserted** |
| Canonicalization | `canonicalize` (34-50) drops `sceneMoveableRef`; drops empty `appliedEffects`, `markers`, `guides`, `keyframes`, `effectIds`, `keyframeIds`; drops `solo:false` | Exactly the fields where known divergences live are invisible |
| Comparison | `findFirstDiff` per step (195-201) | Project JSON only |
| Rates | `RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60]` (184) | All 8 |
| Negative control | `findFirstDiff({a:1},{a:2})` must be non-null (205-206) | Proves the comparator can fail |
| Script | 15 operations per rate (`buildScriptForRate` 52-96) | No clipboard, speed/reverse, merged clips |

### `rust/engine/crates/octavius-app/examples/parity_runner.rs` (54 lines)

```rust
let mut store = Store::new("parity");
store.replace_project(initial);
for cmd in input.commands {
    let applied = match cmd {
        EditorCommand::Undo => store.undo(),
        EditorCommand::Redo => store.redo(),
        other => store.dispatch(other),
    };
    steps.push(StepOut { applied, history_depth: store.history.depth(), project: ... });
}
```

It uses the **unfenced** `Store::dispatch`. It never constructs a `RevisionFence`, never calls `dispatch_fenced`, and therefore never produces a `TransactionReceipt` or `IdMapping`.

## 2. Existing receipt contract (read from source)

`dispatch_fenced.rs:22-73` (serde camelCase):

```rust
pub struct RevisionFence { pub epoch: Uuid, pub revision: u64 }
pub struct ProjectEnvelope { pub fence: RevisionFence, pub project: Project }
pub enum ReceiptOutcome { Committed, NoOp, Rejected { reason: String }, Expired }
pub enum EntityKind { Clip, Track, Effect, Keyframe }
pub struct IdMapping { pub temporary_id: String, pub authoritative_id: String, pub entity_kind: EntityKind }
pub struct TransactionReceipt {
    pub transaction: Uuid, pub command_tag: String, pub payload_digest: u64,
    pub base: RevisionFence, pub result: Option<RevisionFence>,
    pub outcome: ReceiptOutcome,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub id_mappings: Vec<IdMapping>,
}
```

Entry: `Store::dispatch_fenced(tx_id: Uuid, expected: RevisionFence, cmd: EditorCommand) -> Result<TransactionReceipt, StoreError>` (`:193`), `undo_fenced` (`:314`), `redo_fenced` (`:326`).

## 3. What the current harness can and cannot prove

**Can:** the TS and Rust reducers agree on canonicalized project JSON for 15 operations × 8 rates, and the comparator can detect a deliberate difference.

**Cannot:**
- assert that a receipt's id mappings are correct or even exist (the runner never returns one);
- compare `applied`/no-op outcomes (discarded);
- compare history depth (mapped but unused);
- distinguish "ids differ but were normalized" from "ids are identical";
- assert any field in the canonicalization exclusion sets;
- cover the split-to-hydration identity workflow, because ids are erased before comparison;
- cover clipboard, speed/reverse or merged clips.

## 4. Verdict

The harness is a valid **state-parity** check, not an **identity/receipt** check. It cannot satisfy CMD-02 as written. The gap is in what the runner returns and what the script asserts - the architecture of the harness (one script, one Rust example, stdin/stdout JSON) is sound and should be extended, not replaced.
