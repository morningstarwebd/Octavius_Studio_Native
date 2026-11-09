# Independent Architectural Audit: Phase 3, Item 5 — Keyframes
## `KeyframeAdapter` ("keyframe") — Option 1: Deferred Migration

- **Target Crate**: `rust/engine/crates/octavius-vcs` (workspace `rust/engine`)
- **Components Audited**:
  - `src/adapter/keyframe.rs`, `src/adapter/keyframe_merge.rs` (adapter + helpers)
  - `src/schema/keyframe_schema.rs`, `src/schema/mod.rs`
  - `src/merge/mod.rs` (`project.keyframes` call-site change), `src/merge/json_object.rs` (`merge_keyed_map`), `src/merge/effects.rs` (delegation)
  - `src/adapter/mod.rs` (7-adapter factory), `src/lib.rs` (re-export)
  - `tests/keyframe_adapter_test.rs` (6), `tests/keyframe_merge_test.rs` (8)
  - Regression substrate: full 3-crate suite; `opaque_fail_closed`, `merge_publication_validation_test`
- **Specification Baseline**: VCS Production Architecture v3.1 + Addendum v1.2 (§3.7, §7, §C4, §14), frozen user decision "Option 1 (deferred migration)" (2026-11-08)
- **Auditor**: Independent general subagent (read-only source inspection; did not implement the work; no files modified)
- **Audit Date**: 2026-11-09
- **Verdict**: **PASS (with advisories A1–A5)** — no task failed; advisories non-blocking, recorded for follow-up.

---

## Audit Scope & Method
Read-only source inspection; direct execution of full suite + targeted suites + line-limit checker; cross-checks against the frozen Option-1 requirements (ADAPTER owns `keyframes_by_clip` + `clip.keyframe_ids`; legacy `project.keyframes` preserved verbatim, never migrated; warnings never block; structural corruption fail-closed; legacy preservation through save → branch → merge → restore → reopen).

## Verified & Passing (numbered)

1. **OWNERSHIP — PASS.** 7-adapter canonical factory (`mod.rs:55`); `KEYFRAME_SCHEMA` claims exactly `project.keyframes_by_clip`, `clip.keyframe_ids`, `project.keyframes`; zero overlap with the 15 transform/details paths and 3 effect paths; registry test asserts 7 + uniqueness of all owned paths across the whole registry; register() panics on duplicate id/path (fail-closed).
2. **OPTION-1 CONTRACT — PASS.** No migration/regeneration of legacy data anywhere (`write` re-serializes verbatim; `merge` uses per-key presence merge; no `merge_opaque_field` remains for `project.keyframes` — single changed line `merge/mod.rs:212` with per-key presence semantics otherwise identical to `project.effects`).
3. **VALIDATION — PASS.** `UNVERIFIED_LEGACY_PROJECTION` (Warning, per clip), `LEGACY_KEYFRAMES_PRESENT` (Warning, map), `DUPLICATE_KEYFRAME_TIME` (Warning, after sort), `KF_TRACK_NOT_PARSEABLE` (Error), `KF_TRACK_MISSING_CLIP` (Error, dangling), `KF_TOO_MANY_TRACKS` (Error, >1024). Fixture legacy-shaped tracks (keyframe entries without `id`) accepted via loose parse. Warnings never block the gate; Errors block (test-proven for NOT_PARSEABLE; MISSING_CLIP blocks by gate's Error-severity policy).
4. **MERGE PARITY — PASS.** Adapter (`keyframe_merge.rs` JSON) vs domain (`relationships/keyframes.rs` typed) — identical semantics for distinct-property independence, same-track divergent conflict (ours kept), delete-vs-modify → ModifiedDeleted + modifier kept (both orientations), clean delete, identical add, divergent add conflict. Attribution variance only (ConflictSide::Both vs Ours/Theirs; path prefixes). No arm silently drops.
5. **DOMAIN MERGE — PASS.** `project.keyframes` → per-key presence merge (was whole-map opaque fail-closed); `keyframes_by_clip` merge call-site unchanged (`merge_composite_keyframe_tracks`); `relationships/keyframes.rs` untouched.
6. **GATE + CANDIDATE RULE — PASS.** Adapter registered → gate runs its validator on every production path (save_version, save_merge_commit, save_candidate_version→write_candidate). `write_order = 10` (ClipAdapter=0). Unknown subsystem ids fail fast before any candidate write. Rejected keyframes candidate discards candidate; active project untouched (`head_commit_id == None` asserted).
7. **E2E PRESERVATION — PASS with limitations.** Suite genuinely performs save → branch → merge → restore → reopen and byte-compares legacy `project.keyframes` and `clip.keyframe_ids` (to_vec comparisons) around every transition; `keyframes_by_clip` asserted semantically (opacity 5 keyframes, new scale track present). Limitations honestly scoped: same-process reopen only (no subprocess); no byte-level assertion of `keyframes_by_clip`; restore path is snapshot-decode, not adapter plan_restore; single merge direction.
8. **LINE LIMITS — PASS.** 136 files scanned; 130 compliant; **6 warnings unchanged** (`clip_transform.rs` 325, `effect.rs` 344, `registry.rs` 340, `track.rs` 323, `dag.rs` 382, `merge/mod.rs` 321); **0 violations**; Item 5 files introduced zero new warnings (`keyframe.rs` 297→compliant, `keyframe_merge.rs` 112→compliant).
9. **SUITE — PASS.** core 202 + format 12 + vcs 253 = **467 passed, 0 failed**. `keyframe_adapter_test` 6/6, `keyframe_merge_test` 8/8. `merge_integration_test` 25/25 (opaque_fail_closed 3/3). `merge_publication_validation_test` 5/5 (incl. `test_failed_merge_publication_leaves_repository_byte_identical`). clip_transform 13/13, effect suites green.
10. **WARNINGS-NOT-BLOCKING — PASS** (one sub-assertion indirect, noted): fixture `keyframe_ids:["kf-clip1-opacity"]` → Warning + gate `is_ok`; DUPLICATE_KEYFRAME_TIME → Warning + gate ok; KF_TRACK_NOT_PARSEABLE → Error + gate err; REMOTE MISSING_CLIP blocks by gate policy (Error), proven indirectly.
11. **REGRESSIONS — PASS.** Full suite green; registry-count assertions consistent; no previously-green test failed.
12. **HONEST CORRECTNESS — Mixed, NO hard failure.** No `unwrap`/`expect`/`panic!` reachable from adversarial data in new code; merge/plan arms index nothing; conflicts recorded for every lossy arm; `clip.keyframe_ids` ours-wins is the frozen contract (not silent-ours violation).

## Advisories (non-blocking)

- **A1.** `key_map_of` silently coerces a malformed `SubsystemState` payload (e.g. `{"keyframes_by_clip": 42}`) into an empty map instead of erroring — only reachable via hand-crafted state, not production paths; an otherwise fail-open edge.
- **A2.** Legitimate delete-clip candidate rejected: ClipAdapter deletes clip (order 0), then KeyframeAdapter's `write` fails `InvalidReference` (candidate discarded, active untouched). Fail-closed; could be converted to a skip-with-warning.
- **A3.** KeyframeAdapter's `write` depends on ClipAdapter having written first (order 10); a caller bypassing the shared factory could zero verbatim `clip.keyframe_ids`. Documented by `write_order`; shared factory is the supported path.
- **A4.** No byte-level E2E for `keyframes_by_clip`; "reopen" is same-process (no subprocess crash test for keyframe bytes).
- **A5.** Unused imports at `keyframe.rs:24` (conflict types) — **fixed same-day** (2026-11-09); suite re-verified: **467/467**, line checker exit 0, 0 violations.

Manifest-lite catalog still lists legacy `project.keyframes` entries (informational; not wired into the gate; same pre-existing §14.0 divergence class as documented for effects).

## Verification matrix (requirement → spec § → code path → test → result)

| Requirement | Path | Test | Result |
|---|---|---|---|
| keyframes_by_clip composite identity | `merge/mod.rs:214`, `keyframe_merge.rs` | merge_test 8/8 | PASS |
| keyframe_ids verbatim | adapter merge read/write/validate | `test_keyframe_ids_preserved_verbatim` | PASS |
| Legacy map preserved, never migrated | `merge/mod.rs:212`, `merge_keyed_map` | `test_legacy_project_keyframes_*` | PASS |
| Warnings never block | gate (`operations/mod.rs:102`) | fixture/warning tests | PASS |
| Structural corruption fails closed | gate + adapter validators | parseable/not_parseable/missing-clip tests | PASS |
| Full legacy-preservation lifecycle | engine save/branch/merge/restore/reopen | `test_legacy_keyframe_data_survives_full_lifecycle` | PASS w/ limits |

## Final Verdict

**PASS (with advisories A1–A5).** Phase 3, Item 5 satisfies the frozen Option-1 requirements at the engine layer. A1, A2, A3 and A4 are follow-ups for hardening and test coverage, not correctness defects; A5 is fixed (same-day, 467/467). Do not describe Item 5 as fresh-process crash-verified; do not describe legacy migration as implemented — both are explicit non-goals at this stage.
