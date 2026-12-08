# G6 / F6 — TypeScript ↔ Rust Whole-Project Command Parity

| Field | Value |
|---|---|
| Finding | F6 — TS/Rust whole-project command divergence (High) |
| Analysis date | 2026-12-08 |
| Branch / HEAD | `gstreamer` / `c91a09312c7ca389d80d5ec365c4324610a42042` |
| Method | Static cross-layer source comparison (TS `reducer.ts` vs Rust `reduce.rs` + `reducer/clips.rs`) |
| Rust execution | **NOT PERFORMED** — native baseline blocked at the G2 gate and an active `cargo test` in `rust/export` by the gstreamer workstream |
| TS execution | Performed (see §6) |

This document records the semantic comparison only. It does **not** close F6: F6's acceptance
criterion requires parity tests on both sides and agreement verified by execution on both
sides. The Rust half could not be executed.

---

## 1. Command-by-command result

| Command | TS implementation | Rust implementation | Divergence |
|---|---|---|---|
| `CLEAR_ALL` | `reducer.ts:487-508` | `reduce.rs:172-188` | **None — corrected 2026-12-08** |
| `REMOVE_TRACK` | `reducer.ts:202-231` | `reduce.rs:34-48` | **None — corrected 2026-12-08** |
| `SPLIT_CLIP` | `reducer.ts:513-616` | `clips.rs:342+` | **None — corrected 2026-12-08** |
| `CLONE_CLIP` | `reducer.ts:619-694` | `clips.rs:269-332` | **None** (shared defects, not divergence — see §4) |
| `MERGE_CLIPS` | `reducer.ts:725-798` | `clips.rs:444-580` | **None — corrected 2026-12-08** |
| `UNMERGE_CLIP` | `reducer.ts:801-842` | `clips.rs:23-90` | **None — corrected 2026-12-08** |

All six commands now match the native contract **as read from source**. Rust runtime parity
remains **unverified** because the native gate never opened (§7).

---

## 2. Corrected in this increment

### 2.1 `CLEAR_ALL` — dangling keyframes and live markers survived

TS cleared `clips`, `tracks`, `sequences`, `transitions` and the **legacy** `markers` map, but
not `keyframesByClip` and not the **live** `timelineMarkers` array.

Rust clears all of them, and its own comment records the same defect class:

> `// §1 #10 unification: TS clears the dead markers map while Rust cleared only the live
> // timeline_markers array. Clear BOTH so no stale marker survives a clear-all on either side.`
> — `reduce.rs:179-183`

Rust had already been fixed on its side; the TS side had not. Effect: after `CLEAR_ALL`, the
project retained keyframe tracks addressing clips that no longer existed, and every timeline
marker survived a clear-all.

Correction: `reducer.ts` `CLEAR_ALL` now also sets `keyframesByClip: {}` and `timelineMarkers: []`.

### 2.2 `REMOVE_TRACK` — no cascade

TS deleted the track and its clips and filtered `trackIds`. It did not touch `keyframesByClip`
or `transitions`.

Rust (`reduce.rs:42-43`) calls `cascade_keyframes_by_clip_delete` and
`cascade_transitions_delete`. The latter (`helpers.rs:41-58`) removes a transition when **either**
`outgoing_clip_id` or `incoming_clip_id` is doomed.

Correction: TS now prunes `keyframesByClip` for the doomed clips and removes transitions whose
`outgoingClipId` or `incomingClipId` is doomed, matching the Rust predicate exactly.

---

## 3. Corrected in the boundary pass (2026-12-08, second pass)

The TS transition convention was established from the source itself before implementing:
`ADD_TRANSITION` documents at `reducer.ts:1115-1116` that a clip can carry **both** an `IN` and an
`OUT` transition, and that *both have `incomingClipId === null`*. Placement — not a null check —
therefore distinguishes an entrance from an exit. `transitionIntervalMs` confirms the geometry:
`IN` sits at `display.from`, `OUT` at `display.to`, `BETWEEN` around the cut.

Role mapping derived from that, matching `plan_transition_actions`:

| Situation | Role | Native target | TS target |
|---|---|---|---|
| `IN`, `outgoingClipId` = clip | entrance | left piece | left piece |
| `OUT`, `outgoingClipId` = clip | exit | right piece | right piece |
| `BETWEEN`, `outgoingClipId` = clip | exit | right piece | right piece |
| `BETWEEN`, `incomingClipId` = clip | entrance | left piece | left piece |

### 3.1 `SPLIT_CLIP` — transitions retargeted

`splitPairs` records `(source, left, right)` during the split loop; after the pieces exist the
transitions are remapped once per pair, mirroring the native plan-then-mutate ordering.

### 3.2 `MERGE_CLIPS` — transitions remapped, keyframe bags folded

- `first.entrance → merged`, `second.exit → merged`; `first.exit` and `second.entrance` are
  **dropped** (the internal cut disappears inside the compound) — mirroring `EndpointMap::Lost`.
- Both bags are removed from the map and folded into the compound id, with the second bag's times
  shifted by `second.display.from - first.display.from`, then re-sorted per property — mirroring
  `merge_keyframe_values`.
- The dead tautology guard was removed in the first pass.

### 3.3 `UNMERGE_CLIP` — transitions remapped, bag partitioned

- `entrance → first child`, `exit → last child` — mirroring `clips.rs:65-67`.
- The compound bag is partitioned across the children with the documented **left-biased** rule
  (a keyframe exactly on a boundary belongs to the earlier child), mirroring
  `partition_keyframe_values_multi`.

An early test expectation was wrong, not the code: a key at compound-local 500 with children of
500 ms each lands in the *first* child at local 500, not the second at local 0. Both are absolute
time 500; the left-bias is the documented rule. The test now pins that explicitly.

---

## 4. Two audit claims that do not hold against current source

The audit's `CLONE_CLIP` bullet asserts two divergences. Neither survives inspection:

1. **"keeps the source `linkGroupId`"** — Rust does the same: `cloned = Clip { id, name,
   track_id, display, ..src }` (`clips.rs:311-320`) copies `link_group_id` from the source. No
   divergence.
2. **"keeps stale `keyframeIds` even though `cloneClipKeyframes` regenerates keyframe ids"** —
   Rust likewise copies `keyframe_ids` via `..src` and its `clone_keyframes_for_clip`
   (`reducer/keyframes.rs:241-250`) only populates `keyframes_by_clip[clone_id]` without
   rewriting the clone's `keyframe_ids`. No divergence.

Both are **shared defects present identically in both layers**, so they are outside F6's scope
(F6 is divergence). They remain real bugs and need a separate finding and an owner decision on
which side is canonical. Recorded here rather than fixed, because changing one layer alone would
*create* a divergence.

---

## 5. Remaining work

**None on the TypeScript side.** All six commands now match the native contract read from source.

One native-side asymmetry is worth recording: Rust's `split_clip`, `merge_clips` and
`unmerge_clip` **reject the whole operation atomically** when a transition mapping is ambiguous
(`TransitionRetargetError::Ambiguous { .. } => return false`). The TS equivalents retarget
unconditionally and cannot fail closed, because the TS reducer has no error channel — a decline
is expressed as "return the same state". Making TS fail closed would require a new outcome in
the `Project`-returning reducer signature, which is a contract change, not a parity fix. Recorded
as a known, bounded asymmetry rather than silently approximated.

---

## 6. Executed evidence (TypeScript only)

```
cd apps/editor-ui
node --import tsx --test tests/command-parity-project-scope.test.ts
node --import tsx --test tests/command-parity-boundaries.test.ts
```

| Test file | Tests | Phase | Result |
|---|---|---|---|
| `command-parity-project-scope.test.ts` | 4 | before correction | **0 passed / 4 failed** |
| `command-parity-project-scope.test.ts` | 4 | after correction | **4 passed / 0 failed** |
| `command-parity-boundaries.test.ts` | 7 | after correction | **7 passed / 0 failed** |

The boundary tests were written after their implementation, so they had no natural failing-first
run. Instead their sensitivity was demonstrated by a **controlled mutation**: the split remap was
short-circuited and the two `SPLIT` tests failed (`5 passed / 2 failed`); the keyframe-fold helper
was short-circuited and the `MERGE` bag test plus the boundary-bias test failed
(`5 passed / 2 failed`). Both probes were then removed and the file re-run green. This shows the
tests detect the absence of the behaviour rather than merely passing alongside it.

Full-suite regression runs: `docs/state_machinery/evidence/`.

---

## 7. What this document does not claim

- F6 is **not closed**: parity is established by reading the native source, not by executing it.
  The Rust half has never run. Closing F6 requires the native suite plus Rust-side parity tests.
- No Rust file was modified; no Rust test was run.
- The two `CLONE_CLIP` items in §4 are not fixed, because fixing one layer alone would create a
  new divergence without an owner decision on canonical behavior.
- The atomic-rejection asymmetry in §5 is not fixed, for the same reason.
