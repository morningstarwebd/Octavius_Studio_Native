# Rust/TS Integration Harness Plan

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Principle:** extend the existing parity infrastructure; do not introduce a second test framework.

## 1. Existing infrastructure (read in source)

`verify/timeline-parity.mjs` already is a Rust↔TS integration harness:

```js
// TS side
const { EngineStore, createEmptyProject } = await import(engineCorePath);
// Rust side
spawnSync("cargo", ["run","-q","--manifest-path","rust/engine/Cargo.toml",
                    "-p","octavius-app","--example","parity_runner"])
```

- A scripted command list per rate (`buildScriptForRate`, lines 52-96) runs through the TS `EngineStore` and through the Rust `parity_runner` example (`rust/engine/crates/octavius-app/examples/parity_runner.rs`).
- After every operation, the canonicalized project JSON from both sides is compared.
- Eight broadcast rates (`RATES`, line 184); it prints a pass count at the end.

## 2. Gaps for Wave 1 acceptance

| Gap | Consequence |
|---|---|
| Only project state is exchanged - no receipts | ID mappings, applied/no-op distinction and revision cannot be asserted |
| `canonicalize` drops `sceneMoveableRef`, empty arrays and `solo: false` (lines 30-32) | Exactly the fields where the known divergences live are invisible |
| No identity workflow | Split → mapped id → delete → undo → redo → hydrate is not exercised |
| Clipboard, speed/reverse, merged clips absent from the script | Parity is not established for them |

## 3. Smallest maintainable extension

**Step 1 - parity runner emits receipts** (`parity_runner.rs`):

```rust
// per step, instead of only the project:
serde_json::json!({
    "project": store.project(),
    "receipt": receipt,          // applied, base/committed revision, id_mappings
})
```

**Step 2 - the script asserts them** (`timeline-parity.mjs`):

```js
function buildIdentityScript(trackId) {
  return [
    { type: "ADD_CLIP", payload: { clip: clipA, trackId } },
    { type: "SPLIT_CLIP", payload: { clipId: "c1", splitTimeMs: 1500 } },
    // record mappings from the Rust receipt for the two new pieces
    { type: "MOVE_CLIP", payload: { clipId: "<mapped-left>", newStart: 2500 } },
    { type: "DELETE_CLIP", payload: { clipIds: ["<mapped-left>"] } },
    { type: "UNDO" },
    { type: "REDO" },
  ];
}
```

Assertions per step:
1. every `temporary_id` in the receipt exists in the committed project under its `authoritative_id`;
2. deleting an unknown id is declined (Rust `false`);
3. undo restores the exact pre-split canonical state; redo restores the post-edit state;
4. a "hydrate" step (TS store rebuilt from the Rust project JSON) keeps identity stable;
5. fields written by an operation (`solo`, `appliedEffects`, `sceneMoveableRef`) are compared, not dropped.

**Step 3 - expand the script** with ripple trim (locked track), ripple delete (solo/effects), clipboard copy/paste, speed/reverse and a merged clip.

## 4. Why not a new harness

A separate Rust↔TS test framework would duplicate process management, command serialization and comparison logic that already exist and run. Extending this script keeps one path and one set of fixtures. The cost is its `cargo run` per rate; acceptable for now, and it can be batched in one invocation later.

## 5. Ownership

`verify/timeline-parity.mjs` is **externally modified** (concurrent programme) - changes are blocked until ownership is released. `parity_runner.rs` ownership must be checked before editing (it lives in `octavius-app`, which has shared ownership).

## 6. Acceptance

```
node --import tsx verify/timeline-parity.mjs
  → all rates pass; identity assertions pass; no canonicalization of tested fields
```

Until it executes, CMD-02 remains BLOCKED.
