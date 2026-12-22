# Wave 1 Integration - Implementation Results

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **0 staged, 0 committed, 0 pushed**

## 1. Implemented in this pass

### 1.1 Fenced mode in the parity runner

File: `rust/engine/crates/octavius-app/examples/parity_runner.rs` (now `10be2e36a3f728ae`).
The runner accepts `mode: "fenced"` and drives `dispatch_fenced` / `undo_fenced` / `redo_fenced` with a deterministic per-step transaction id (the idempotency key). Each step returns `receipt`, `fence`, `undoFence` and `error`. Undo/redo are serialized as `RevisionFence` (their real return type), never as a receipt. The default `state` mode is unchanged.

### 1.2 Identity scenario in the parity script

File: `verify/timeline-parity.mjs` (now `2587b29ab98f043f`).
Added `runRustFenced` and `identityScenario`:
1. `ADD_CLIP` then `SPLIT_CLIP` with client `temporaryIds { left: "tmp-left-1", right: "tmp-right-1" }`.
2. Assert the split receipt committed, `base.revision + 1 == result.revision`, ≥2 mappings with `entityKind = clip`, every authoritative id present in the project, and the receipt naming exactly the client temporary ids.
3. Continue from the committed project: `MOVE_CLIP` the mapped id, `DELETE_CLIP`, `UNDO`, `REDO`; assert the mapped clip is removed, restored, removed again, and that undo reports its fence.
4. **Hydration:** a fresh TS `EngineStore` built from the Rust project dispatches the same move/delete/undo/redo on the Rust-minted id and matches the Rust state at every step.

## 2. Executed evidence

```
node --import tsx verify/timeline-parity.mjs
PASS: identity scenario - 2 mappings valid, revisions monotonic, hydration + undo/redo matched
PASS: timeline-parity verified 144 operations across 8 rates (0 diffs, negative control active).
exit=0
```

Shell library suite (after the Wave 0 corrections):
```
cargo test -p octavius-tauri-shell --lib -- --test-threads=1
test result: FAILED. 1357 passed; 1 failed; 2 ignored
remaining: a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache (17.468 vs < 2.0)
```

Core/app/audio/VCS suites: 341/341 · 294/294 · 6/6 · 4/4.

## 3. Not implemented - with reasons

| Item | Reason |
|---|---|
| CMD-01 exhaustive descriptor | Requires an exhaustive audit of the 118-command catalogue and their history/atomicity policies; a partial table with a default was explicitly prohibited. Not attempted rather than half-done. |
| TIME-01 caller migration | Requires replacing `source_at_ms` and the TS overwrite mapping with `time_convert` - a cross-language change needing the full golden matrix first. |
| HIST-01 per-command history policy | Depends on CMD-01. |
| KEYFRAME-01 | Needs the golden corpus across three samplers before any unification; keyframes.rs is transferred but the corpus does not exist. |
| PA-08/PA-10/PA-12 | Field-by-field assertions, applied-step comparison and common-universe classification are specified but not yet implemented. |
| Cross-dissolve | Cause unestablished; no blend/tolerance change permitted without captured frames and a reference equation. |

## 4. Files changed by this programme (this pass)

| File | Hash |
|---|---|
| `parity_runner.rs` | `10be2e36a3f728ae` |
| `verify/timeline-parity.mjs` | `2587b29ab98f043f` |

Everything else in the working tree remains another owner's change, preserved untouched.
