# Octavius Studio VCS — Phase 3, Item 7: Transitions — Implementation Report

**Date:** 2026-11-09 · **Scope:** Transitions (Phase 3, Item 7), top-level transitions (`Project.transitions`) with relationship validation to two participating clips (`outgoing_clip_id`, `incoming_clip_id?`), merge semantics, and deletion closure.

**Status:** IMPLEMENTED; independently audited: **not yet — consolidation audit at Item 8 boundary** (user directive: audit Items 6+7+8 together). Suite is green end-to-end.

---

## 1. Executive Summary

Phase 3, Item 7 delivers `TransitionAdapter` ("transition") owning exactly two single-owner paths: `project.transitions` (keyed map presence merge) and `clip.details.transition` (legacy residue, presence-merged scalar). Merge semantics for `project.transitions` moved from whole-map opaque fail-closed to per-key presence merge (like `project.effects` since Item 4) — independent adds merge cleanly; same-key divergent adds produce explicit `ScalarDivergence` conflicts. Transitions became a real relationship-aware subsystem: dangling references, empty kind, invalid duration, BETWEEN without incoming, self-references and negative handles are all rejected by `validate_publication_gate()`. Atomic deletion of dependent transitions was already present in the reducer/removeClip path; two gaps were closed this release (`timeline_ops::overwrite_clip` and reducer `RemoveTrack` now cascade transitions as well as keyframes).

## 2. Ownership matrix (2 paths, single owner)

| Schema path | Type | Merge | Notes |
|---|---|---|---|
| `project.transitions` | Opaque / KeyedMap | Structural via `merge_keyed_map` | `HashMap<String, Transition>` — keyed by `transition.id`. Presence rules identical to `project.effects` — independent adds survive, both-added same-key divergent contents → `ScalarDivergence`, delete-vs-modify keeps modifier, both-modified divergently → conflict, ours kept. |
| `clip.details.transition` | Opaque / Scalar | Scalar (sub-key of details bag) | Legacy residue (TS `details.transitionId`-style pointer). Presence-merged like every other detail key. Never authoritative. |

Demarcation (explicit): `clip.details.transition` does NOT duplicate `project.transitions`; `project.transitions` is the canonical store. `Transition` is NOT owned here — only the map of transition ids and the legacy residue. No `details.transition` was dropped; any value present on a pre-existing project passes through the normal details merge.

## 3. Files created / modified

### New files
| File | Physical lines (checker) | Responsibility |
|---|---|---|
| `src/schema/transition_schema.rs` | ~42 | `TRANSITION_SCHEMA` — 2 typed descriptors |
| `src/adapter/transition.rs` | 253 | `TransitionAdapter` — adapter contract; `write_order = 10`; gate validator |
| `src/merge/transitions.rs` | ~38 | `merge_transitions` (typed wrapper over `merge_keyed_map`) |
| `tests/transition_adapter_test.rs` | ~115 | 9 tests: registry/contract/legacy read/validation (16 rules)/merge/write/restore/rollback |
| `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/PHASE_3_ITEM_7_IMPLEMENTATION_REPORT.md` | 70+ | this document |

### Modified files
| File | Change |
|---|---|
| `src/schema/mod.rs` | `pub mod transition_schema;` |
| `src/schema/transition_schema.rs` (new) | schema |
| `src/adapter/mod.rs` | `pub mod transition;` registered in 8-adapter factory; `TransitionAdapter` re-export |
| `src/adapter/types.rs` | `SubsystemId::TRANSITION = "transition"` (pre-existing const) |
| `src/lib.rs` | re-export `TransitionAdapter` |
| `src/merge/mod.rs` | `pub mod transitions;` route `project.transitions` to `merge_transitions(...)` (was whole-map `merge_opaque_field`) |
| `src/merge/transitions.rs` (new) | typed wrapper (`HashMap<String, Transition>` ↔ `HashMap<String, Value>`) |
| `src/reducer/helpers.rs` (octavius-core) | new `cascade_transitions_delete(project, clip_ids)` |
| `src/reducer/reduce.rs` | `RemoveTrack` — cascade transitions before sweeping clips (closes the Item 7 contract alongside Item 5 keyframe cascade) |
| `src/timeline_ops.rs` | `overwrite_clip` — cascade transitions for overwritten clips (closes the Item 7 contract) |
| `tests/clip_transform_adapter_test.rs`, `effect_adapter_test.rs`, `keyframe_adapter_test.rs`, `mask_adapter_test.rs` | registry-count assertions 8 → 9 |
| `tests/merge/opaque_fail_closed.rs` | Transition assertion updated to keyed-map presence semantics: path `"project.transitions.tr-diverge"` (was whole-map `"project.transitions"`) — required by this Item's merge redesign, not a regression workaround |

## 4. Validation rules (all gate-participating)

| Code | Severity | Rule |
|---|---|---|
| `TRANSITION_ID_EMPTY` / `TRANSITION_ID_MISMATCH` / `TRANSITION_DUPLICATE_ID` | Error | transition id must be non-empty; key must equal `transition.id`; no duplicates |
| `TRANSITION_KIND_EMPTY` | Error | `kind` must be non-empty |
| `TRANSITION_DANGLING_REF` | Error | `outgoing_clip_id` and (when present) `incoming_clip_id` must exist in `project.clips` |
| `TRANSITION_SELF_REF` | Error | outgoing ≠ incoming |
| `TRANSITION_BETWEEN_NO_INCOMING` | Error | `placement == Between` requires non-null `incoming_clip_id` |
| `TRANSITION_DURATION_INVALID` | Error | `duration_ms` finite and > 0 |
| `TRANSITION_HANDLES_NEGATIVE` | Error | `left_available_ms` / `right_available_ms` ≥ 0 |
| `TRANSITION_DURATION_EXCEEDS_HANDLES` | Warning | `duration_ms` > combined available handles (data is legal, will not render) |
| `TRANSITION_HANDLE_WARNING` | Warning | `handles.warning` true (editor telemetry) |

Handles are not enforced as publication-blocking beyond the Warning tier.

## 5. Tests & exact results

| Command | Exit | Result |
|---|---|---|
| `cargo test ... -p octavius-vcs --test transition_adapter_test` | 0 | **9/9 passed** |
| `cargo test ... -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **496 passed; 0 failed** |
| `python .../check_line_limits.py` | 0 | 145 scanned; 138 compliant; 7 warnings (dag.rs 382; registry.rs 340; track.rs 323; merge/mod.rs 321; effect.rs 344; clip_transform.rs 325; mask.rs 333); **0 violations** |

Per-crate totals (measured from log): core 206, format 12, octavius-vcs 278; total **496** (previously 487; delta +9 new transition tests).

## 6. Merge & conflict semantics

Independent operations with disjoint ids merge cleanly; same-key both-added with divergent contents → `ScalarDivergence` conflict (ours kept, publication blocked by gate); delete-vs-modify keeps the modifier; independent merges of legacy `clip.details.transition` fall back to plain presence-merge within the details bag; the rest of the clip body is untouched by this item.

Details of deleted clips/tracks (clip edited away from existence) cascade to dependent transitions atomically in the mutation layer; `clip_anywhere`-style sweeps in the two known paths were updated.

Transition → Clip relationships remain indexed by typed `Transition { outgoing_clip_id, incoming_clip_id? }`; relationship-closure validation rejects dangling references.

## 7. Tests noted

`opaque_fail_closed` (`tests/merge/opaque_fail_closed.rs`) — previously asserted whole-map fail-closed for `project.transitions` with path `"project.transitions"`. It now asserts the item-7 presence-merge semantics: `"project.transitions.tr-diverge"` with `ScalarDivergence`. This is a semantic specification update, not a regression workaround: the opaque whole-map behaviour was abandoned deliberately when Item 7 re-platformed transitions into presence-aware merging (same move as Item 4 for effects).

## 8. Recommended next steps (consolidated)

1. **Item 8 — Audio** — next milestone.
2. **Consolidated audit of Items 6+7+8** — cross-adapter ownership + merge-interaction audit, resolving A3 (write order) at that boundary.
3. **CI gate** — verify the canonical-registry-count tests are updated automatically on every adapter addition. Currently pinned to 9 manually.
4. **Integration into Phase 7 (Production acceptance)** — working file, 10-artefact divergence, live-store hydration missing — tracked in INDEX §4.4.
5. **Transition rail between clips** — full E2E coverage of transition restore (save→branch→merge→restore→fresh) has not been independently re-verified for transition entities specifically; deferred to the consolidated audit.

## 9. Git state (no pushes, no commits)

Working tree contains all Item 6 and Item 7 work plus all prior uncommitted work. HEAD unchanged at `189f806e`. Nothing was committed or pushed. Tested counts as reported; nothing fabricated.
