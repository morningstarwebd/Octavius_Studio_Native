# Independent Architectural Audit: Phase 3, Item 4 — Effects
## `EffectAdapter` ("effect") — `clip.applied_effects`, `clip.effect_ids`, `project.effects`

- **Target Crate**: `rust/engine/crates/octavius-vcs` (workspace `rust/engine`)
- **Components Audited**:
  - `src/merge/effects.rs` (stack-identity merge, order reconstruction, `project.effects` per-key presence merge)
  - `src/merge/json_object.rs` (shared presence-aware JSON bag merge, extracted from `entity.rs`)
  - `src/merge/entity.rs` (`merge_clip_fields`: `applied_effects` merge + `effect_ids` reconstruction)
  - `src/merge/mod.rs` (orchestration, `pub mod effects`)
  - `src/adapter/effect.rs`, `src/adapter/clip_transform.rs`, `src/adapter/clip_transform_merge.rs`
  - `src/schema/effect_schema.rs`, `src/schema/{clip,project}_schema.rs` (manifest-lite alignment)
  - `src/adapter/{traits,registry}.rs`, `project.rs`, `sequence.rs`, `track.rs`, `clip.rs`, `clip_transform.rs`, `mod.rs`
  - `tests/effect_adapter_test.rs` (6), `tests/effect_merge_test.rs` (12), `tests/clip_transform_adapter_test.rs`
- **Specification Baseline**: VCS Production Architecture v3.1 + Addendum v1.2 (Appendix B, §5.4, §7, §C5), `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` (Phase 3, Item 4)
- **Auditor**: Independent general subagent (read-only source inspection; did not implement the work; no file edits)
- **Audit Date**: 2026-11-08 (initial) and re-audit same day after remediation
- **Verdict**: **FAIL** (initial read-only audit) → all findings remediated same day → **ACCEPTABLE** (re-audit).

---

## Initial audit verdict: FAIL (both reproduced defects are real)

### Confirmed passing before any fixes
- Ownership: three paths single-owned by `EffectAdapter`; previously unowned `project.effects` now claimed once; zero adapter overlap anywhere.
- Registry/gate: `EffectAdapter` registered in `create_core_subsystem_registry()`; all three production paths (`save_version`, `save_merge_commit`, `save_candidate_version`) run its validator; fail-loud factory; `write_order` contract works with fail-fast unknown ids; D-boundary regression test passes.
- Backward compatibility: fixtures and legacy clips pass validation; `EFFECT_IDS_OUT_OF_ORDER` is Warning-only and never blocks.
- Line limits: 131 scanned, 0 violations. Full suite: 450/450 (before remediation).

### Defect 1 (data loss, FAIL): delete-vs-modify dropped the modifier's stack entry
Case A (ours deletes `fx-gaussian-blur`, theirs modifies `radius=9.0`): merged stack kept only `[fx-color-grading]`; blur vanished though ModifiedDeleted conflict was recorded — publication blocked, but the partial merged project (what a resolution UI would present) silently lost the modifier's instance. Root cause in the Phase-2 order reconstruction: the deleting side's `seq` excluded the survivor, base already contained the id, the id never reached `order`.
**Fix**: deterministic backfill over ours-then-theirs surviving entries after branch selection; splice branch dedups ids already present.
**Re-audit**: case A merged `[color-grading, gaussian-blur(9.0)]` ✓; case B (mirror) ✓; adversarial case F (delete + insert both sides) ✓ — modifier retained exactly once.

### Defect 2 (panic, FAIL): `expect` reachable from ordinary concurrent edits
Base `[color-grading, blur]`; ours inserts `fx-shared-add` at index 1, theirs appends it → compatible-insertions branch re-inserted X twice → `expect("order must cover every merged entry")` panicked at `effects.rs:210`.
**Fix**: splice skips ids already in `v`; a `filter_map` collect replaced the `expect` entirely.
**Re-audit**: no panic; `count(fx-shared-add) == 1` in three-way merge; regression test `test_concurrent_same_id_adds_at_different_stack_positions_no_panic` added and passing.

### Defect 3 (fail-open/adapter, FAIL): subview-presence arm dropped the modifier's subview
`(Some(bv), None, Some(tv))` pushed a ModifiedDeleted conflict but never inserted `tv` — theirs-modified work vanished from the merged adapter state (mirror arm was correct). The presence-conflict path was also hardcoded to `clip.transform` for effect conflicts.
**Fix**: modifier's subview inserted (with conflict); `presence_conflict` now parameterized per adapter (`clip.applied_effects` vs `clip.transform`); the identical Item 3 asymmetry in `clip_transform.rs` was fixed in the same pass.
**Re-audit**: blur retained (`blur_retained=true`); path attribution correct in both adapters.

### Defect 4 (vacuous test, FAIL): "modifier kept" test never asserted retention
**Fix**: the test now asserts `partial_project` retains the blur entry with theirs' modified `radius` (9.0); a second orientation (ours modifies / theirs deletes) added with `radius` 7.5; a no-panic regression test added; merge test count 10 → 12.

### Advisory findings (fixed)
- §14.0 manifest-lite declared `clip.applied_effects` / `project.effects` PartiallySupported/Opaque vs the adapter's FullySupported — aligned with ownership comments.
- BOMs introduced by an earlier session's writes (8 files); unused import in `merge/entity.rs` — both cleaned.
- Audit command correction: the opaque regression suite is module `merge::opaque_fail_closed` inside target `merge_integration_test` — exact command `cargo test -p octavius-vcs --test merge_integration_test opaque_fail_closed` → 3/3 in both audit runs.

### Known semantic change to a shared helper (recorded deliberately)
`merge_json_object` (clip details **and** effect params): delete-vs-modify now **keeps the modifier's value** with a `ModifiedDeleted` conflict instead of dropping the key. Publication was blocked before and after; the change is fail-closed and intentional for effects, and is explicitly recorded because it affects the accepted Item 3 path.

## Re-audit verdict (same day): ACCEPTABLE for Phase 3, Item 4
Independent re-execution of every reproduction case (H: adapter base=None both-added; F: adversarial delete+insert both sides; G: same-position same-id adds) — all pass; no panic; no dropped entries; full three-crate suite **452/452**; 0 line-limit violations; determinism verified (BTreeSet ids, o-then-t backfill). Remaining (non-blocking advisories): no test yet for the `MalformedProject` missing-`applied_effects` write arm; no dedicated adapter-level presence-arm test; `t_seq.len() - 1` splice expression is safe-by-construction (`position` always succeeds there); ModifiedDeleted survivors may be appended at stack end (position degraded, content preserved); adapter-path conflict order is unsorted (advisory only).

## 13-section verification matrix (condensed to audited facts)

| # | Requirement | Result |
|---|---|---|
| 1 | Single ownership, no adapter overlap | PASS |
| 2 | Domain merge: identity-keyed merge, reconstructed `effect_ids`, before closure validation | PASS |
| 3 | Stack merge: presence rules, per-field merge, order reconstruction (5 branches + backfill) | FAIL → FIXED; re-verify PASS |
| 4 | Params recursive bag merge; shared `merge_json_object` semantics change documented | PASS (with note) |
| 5 | `project.effects` per-key; opaque regression suite green (3/3, via `merge_integration_test`) | PASS |
| 6 | Adapter contract fail-closed (corrupt/missing/unparseable → errors+conflicts) | FAIL → FIXED; re-verify PASS |
| 7 | Validation severities vs gate policy (Warning never blocks) | PASS |
| 8 | Registry/gate/write-order integration; unknown ids fail fast pre-write | PASS |
| 9 | Backward compat (fixtures, legacy snapshots, Warning-only mirror) | PASS |
| 10 | Tests non-vacuous after remediation (repro re-run: all PASS) | FAIL → FIXED; re-verify PASS |
| 11 | Line limits: 131 scanned, 0 violations; 452/452 suite | PASS |
| 12 | 0 regressions; `merge_integration_test` opaque tests green | PASS |
| 13 | No reachable unwrap/expect panic in Item 4 production paths | FAIL → FIXED; re-verify PASS |

## Final verdict
**Phase 3, Item 4 (Effects) is ACCEPTED for the engine layer.** The acceptance is scoped: Item 4 closes silent-ours for `applied_effects`/`effect_ids`/`project.effects` and gives the gate the corresponding validator; it does **not** cover keyframes/metadata/rotoscope fields (silently ours until Items 5/6+), UI/Tauri wiring, or export evaluation of effects (external to the VCS crate). Nothing related to this work was committed to git — the working tree is intentionally uncommitted.
