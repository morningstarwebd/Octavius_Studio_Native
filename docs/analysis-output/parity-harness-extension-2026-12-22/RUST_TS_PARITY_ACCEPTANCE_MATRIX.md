# Rust/TS Parity - Acceptance Matrix

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Status vocabulary:** PLANNED (specified, not implemented) · BLOCKED (owned by another programme) · READY (implementable after ownership release).

| ID | Acceptance criterion | Harness assertion | Failure message | Status |
|---|---|---|---|---|
| PA-01 | Split produces valid identity mappings | After `SPLIT_CLIP`, the Rust receipt has ≥2 `id_mappings` with `entity_kind = Clip`, unique `temporary_id`s and non-empty `authoritative_id`s | `split receipt must map every minted piece` | BLOCKED (runner + receipt types owned) |
| PA-02 | Mapped IDs exist in the committed project | Every `authoritative_id` is a key in `project.clips` and appears in its track's `clipIds`; no `temporary_id` remains anywhere (clips, tracks, selection, link groups) | `authoritative id missing / temporary id leaked` | BLOCKED |
| PA-03 | Invalid deletion is rejected without unintended mutation | Delete of an unknown id returns `false`/`Rejected`; project JSON and history depth are identical to before | `unknown-id delete must not mutate` | BLOCKED (delete lives in reducer, owned) |
| PA-04 | Undo restores the expected state | After `UNDO`, both sides equal the canonical state captured before the last mutating step | `undo state mismatch` | BLOCKED |
| PA-05 | Redo restores the expected edited state | After `REDO`, both sides equal the state captured after the edit | `redo state mismatch` | BLOCKED |
| PA-06 | Hydration preserves IDs and project semantics | A fresh `EngineStore(rustProject)` accepts a follow-up command on a Rust-minted id; canonical state unchanged by hydration | `hydration lost identity` | BLOCKED (reducer.ts owned; index.ts CLEAN) |
| PA-07 | Revision progression is correct | `receipt.base == supplied fence`; `Committed` advances revision by exactly 1; `NoOp` does not advance; final fence equals the last committed | `revision progression violated` | BLOCKED |
| PA-08 | Relevant fields are compared, not canonicalized away | `sceneMoveableRef`, empty `appliedEffects`/`markers`/`guides`/`keyframes`/`effectIds`/`keyframeIds` and `solo` appear in compared output for operations that write them | `field silently canonicalized` | BLOCKED (script owned) |
| PA-09 | All eight rates pass | The extended script prints PASS across 23.976, 24, 25, 29.97, 30, 50, 59.94, 60 | `rate <fps> failed` | BLOCKED |
| PA-10 | Applied / no-op distinguished | Per-step comparison of Rust `ReceiptOutcome` with a TS-observed state change | `applied outcome mismatch` | BLOCKED |
| PA-11 | Idempotent retry | Re-dispatch the same transaction id; the returned receipt is **semantically equal** on every typed field (`transaction`, `command_tag`, `payload_digest`, `base`, `result`, `outcome`, `id_mappings`) and the project is unchanged. Byte equality is asserted only if the serialization contract guarantees stable ordering | `retry must return an equivalent receipt` | BLOCKED |
| PA-12 | Clipboard, speed/reverse, ripple, merged covered where both sides implement them | Script includes those commands; Rust-only commands are asserted as classified | `common-universe coverage incomplete` | BLOCKED (needs common-universe classification) |

## Current state

All twelve are PLANNED and BLOCKED on ownership of `verify/timeline-parity.mjs`, `dispatch_fenced.rs` and `engine-core/reducer.ts`. `parity_runner.rs` and `engine-core/index.ts` are clean and could be extended once ownership of the programme is assigned.

No acceptance item is claimed passed. The existing harness's 144-op state parity remains valid and unchanged.
