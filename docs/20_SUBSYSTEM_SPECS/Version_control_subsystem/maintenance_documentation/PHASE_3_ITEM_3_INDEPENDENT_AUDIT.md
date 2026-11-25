# Independent Architectural Audit: Phase 3, Item 3
## `clip.transform` & Core `clip.details` — `ClipTransformAdapter` ("clip-transform")

- **Target Crate**: `rust/engine/crates/octavius-vcs` (workspace `rust/engine`)
- **Components Audited**:
  - `src/adapter/clip_transform.rs` (adapter contract)
  - `src/adapter/clip_transform_merge.rs` (entity merge)
  - `src/adapter/mod.rs` (canonical factory registration)
  - `src/adapter/types.rs` (`SubsystemId::CLIP_TRANSFORM`)
  - `src/lib.rs` (re-exports)
  - `src/merge/transform.rs` (domain-engine transform/label/link merge)
  - `src/merge/mod.rs`, `src/merge/entity.rs` (integration)
  - `src/schema/clip_transform_schema.rs` (CLIP_TRANSFORM_SCHEMA)
  - `tests/clip_transform_adapter_test.rs`, `tests/clip_transform_merge_test.rs`
  - `tests/merge_publication_validation_test.rs::test_failed_merge_publication_leaves_repository_byte_identical`
- **Specification Baseline**: VCS Production Architecture v3.1 + Addendum v1.2 (Appendix B, §7, §C5, §5.4), `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` (Phase 3, Item 3)
- **Auditor**: Independent general subagent (read-only source inspection; no file edits; did not implement the work being audited)
- **Audit Date**: 2026-11-08
- **Verdict**: **PASS-WITH-DEFECTS at audit time; all findings remediated and re-verified the same day (see §11).**

---

## 1. Ownership — PASS

All 11 owned paths (`clip.transform.position.x/y`, `clip.transform.scale.x/y`, `clip.transform.rotation`, `clip.transform.opacity`, `clip.details.speed/volume/muted`, `clip.label`, `clip.link_group_id`) are registered exactly once across `create_core_subsystem_registry()`. Disjoint from ClipAdapter's 9, SequenceAdapter's 7, TrackAdapter's 7, ProjectAdapter's 6. Registry dedups atomically (pre-commit validation; `canonical_schema_path` trims). Test asserts 11 paths and no cross-registry duplicate.
*Note (informational):* `src/schema/clip_schema.rs:119` also mentions `clip.details.volume` in the documentation coverage manifest (not the adapter registry; not wired into the publication gate).

## 2. Merge Coverage (production path) — PASS

`three_way_merge` → `merge_membership` → `merge_clip_fields` (`merge/entity.rs`):
- `transform` merged per field base-relatively (incl. `flip_x`, `flip_y`, `anchor_x`, `anchor_y`).
- `label` / `link_group_id` merged via `merge_clip_scalar_overlay`.
- `details` open keys merged by `merge_details_json` (unchanged).
- No silent-"ours" fallback for any of these fields; `merged = ours.clone()` is a carrier only.

## 3. Adapter Merge correctness — PASS with notes

- Independent edits merge cleanly (proven in tests through both paths).
- Same-property divergence conflicts (base=Some and base=None).
- Details delete-vs-modify → `ModifiedDeleted` with correct side attribution; both-deleted → absent; one-sided add → clean.
- Both-added-divergent (base=None) conflicts per field; no side silently wins.
- Presence conflicts mirror ClipAdapter precedent (ours-deleted subview dropped; theirs-deleted kept ours — asymmetric but consistent with precedent).

**Notes flagged (then remediated):**
- The adapter's normalized read fabricates defaults for absent scalars, so delete-vs-modify at the adapter boundary is only expressible for hand-crafted states (deletion semantics live in the domain engine). Module doc originally overstated this; rewritten to state the honest mechanism (see §10).
- Present-but-non-number details scalars were silently coerced to defaults at read; now preserved verbatim (see §10).

## 4. Details Keys — speed/volume/muted consistency; non-number survival — PASS (with gaps, then remediated)

- Domain and adapter paths are consistent (same conflict kinds, same side attribution).
- Present-but-non-number `speed`/`volume`/`muted` cannot survive publication: `validate()` rejects them (`DETAILS_SPEED_INVALID`, `DETAILS_VOLUME_OUT_OF_RANGE`, `DETAILS_MUTED_INVALID` — all Error → block).

**Gap A (moderate, remediated):** `clip.details` itself was not required to be an object → corrupt bags (`"fast"`, `[1]`, `5`) were publishable at save. Fixed: `DETAILS_NOT_OBJECT` (Fatal) blocks publication.
**Gap B (minor, remediated):** `owned_view` coerced present-but-malformed scalars to defaults at read; now raw values are preserved; publication rejected.

## 5. Publication Gate Integration — PASS

All three production call sites run the new adapter's `validate()`:
`save_version` → `validate_publication_gate` (relationship closure first, then `validate_all`, Error||Fatal blocks before transaction begin) · `save_merge_commit` → same gate before `TransactionManager::begin` · `save_candidate_version` → `write_candidate` → `validate_all` → `InvariantViolation` → no commit.
The factory `.expect()` (was `let _ =`) fails loudly on duplicate id/path — a programming error, not a runtime I/O condition; previous behavior could silently drop a production validator from the gate. No other callers are affected.

## 6. Validation Boundaries — PASS with enumerated gaps (then remediated)

| Check | Code | Severity | Blocks? |
|---|---|---|---|
| transform field (x,y,scale,rotate,opacity,**anchor_x,anchor_y**) not finite | `TRANSFORM_NON_FINITE` | Fatal | Yes |
| opacity outside [0,1] (closed; 0 and 1 allowed) | `TRANSFORM_OPACITY_OUT_OF_RANGE` | Error | Yes |
| zero scale axis | `TRANSFORM_DEGENERATE_SCALE` | Error | Yes |
| details non-object | `DETAILS_NOT_OBJECT` | Fatal | Yes |
| speed ≤ 0 / not finite / not number | `DETAILS_SPEED_INVALID` | Error | Yes |
| speed > 100 | `DETAILS_SPEED_OUT_OF_RANGE` | Error | Yes |
| volume outside [0,200] | `DETAILS_VOLUME_OUT_OF_RANGE` | Error | Yes |
| muted non-bool | `DETAILS_MUTED_INVALID` | Error | Yes |
| label / link_group_id > 512 chars | `LABEL_TOO_LONG` / `LINK_GROUP_ID_TOO_LONG` | Error | Yes |
| link_group_id empty | `LINK_GROUP_ID_EMPTY` | Error | Yes |

Gap 1 (moderate, remediated): **`flip_x`/`flip_y`/`anchor_x`/`anchor_y` had no validation**; NaN/inf anchors from hand-crafted native snapshots could publish. Fixed — anchors now covered by the finite check (flips are typed bool). Note: flip/anchor are merged by the domain engine but owned by no adapter; ownership of those paths is a follow-up item if they become user-facing.
Gap 2 (remediated): `details` non-object case (see §4).

## 7. Backward Compatibility — PASS-with-defect (then remediated)

- Old snapshots missing `transform`/`details` deserialize (serde defaults) and pass validation ✓.
- Missing `label`/`link_group_id` → None ✓.

**Defect (moderate, remediated):** `ClipTransformAdapter::write` hard-failed on legacy clips whose `details` is `Value::Null` (`AdapterError::MalformedProject`) — would wedge `save_candidate_version` on genuinely old snapshots. Fixed: null `details` on the candidate is upgraded to `{}` (nothing to lose); present-but-non-object remains fail-closed.

## 8. Write Path — PASS with one fail-open defect (then remediated)

Verified: only-owned fields patched; foreign details keys preserved; missing clip id → `InvalidReference`; non-object details → `MalformedProject`; explicit null label clears, absent key unchanged.

**Defect (minor, remediated):** present-but-non-object `transform` in the mutation state was silently ignored → undetectable no-op mutation passing validation. Fixed: `MalformedProject` (fail-closed).
**Note:** `speed`/`volume`/`muted` values are inserted verbatim by `write` without type checks; production safety comes from `validate_all` running after the writes (Error/Fatal blocks publication). Direct `Write`-capability callers outside the gate would bypass validation — flagged, no such callers exist in production.

## 9. Candidate-Project Rule — PASS (code-verified, not only tests)

`write_candidate` clones the active project, mutates only the candidate, validates all registered adapters, fails before any repository write on Error/Fatal. Verified ordering: candidate mutation → validation → only then repository transaction. Tests confirm active project opacity unchanged and `head_commit_id == None` after rejection.

## 10. Tests — PASS (genuine; gaps remediated)

Genuine non-vacuous coverage for the ownership, read defaults, diff, merge-through-both-paths, delete-vs-modify, candidate rollback, gate, plan_restore, write contracts. The bytewise merge-publication regression test was scrutinized:

- The `.octavius-vcs/lock` file is excluded from byte comparison **correctly**: `RepoLock::acquire` truncates and rewrites it with `{pid, started_at_ms, operation}` on every acquisition (`transaction/lock.rs`), and `combine_branches` acquires it before the gate — bytes must differ. The test asserts its JSON shape and `operation == "combine_branches"` instead.
- The gate runs strictly before `TransactionManager::begin` (`combine.rs:151 → 158`); a rejected merge performs zero object/refs/reflog/staging/transaction writes — which is what the test actually proves, including for `refs.json`.

**Remediated gaps:** both-added base=None merge test added; non-number details gate/adapter tests added; boundary accepts (speed 100, volume 0/200, opacity 0/1); details non-object tests; legacy `details: null` write test; malformed scalar preservation test; unused import removed; test split into two suites to satisfy the line cap.

## 11. Line Limits

`check_line_limits.py rust/engine/crates/octavius-vcs` — 125 files scanned: **124 compliant, 1 warning (`src/dag.rs` 382, grandfathered from Phase 1), 0 violations.** (During remediation the test file was split 469 → 278+210 lines and the schema extracted to `src/schema/clip_transform_schema.rs`.)

## 12. Suite Runs

- `cargo test ... -p octavius-vcs` (after remediation): **219 passed; 0 failed**, all binaries ok.
- `-p octavius-core`: **202 passed; 0 failed** · `-p octavius-format`: **12 passed; 0 failed**.
- Total: **433 passed; 0 failed.**

## 13. Other Findings / Regression Risk

- Fixture projects are not rejected by the new validator (full suite green).
- Factory panic-on-registration affects no other caller; no test asserts exactly-4 adapters (one asserts exactly 5; future phases must bump it).
- Non-owned clip scalars (`applied_effects`, `effect_ids`, `keyframe_ids`, `metadata`, rotoscope/merge fields, …) **silently take ours** in `merge_clip_fields` — pre-existing Phase 2 behavior; tracked as open risk R3 for the Phase 3/4 items that claim those subsystems. This task did not touch it.
- `flip_x`/`flip_y`/`anchor_x`/`anchor_y` are domain-merged but have no schema ownership; if they become user-facing edits they must be claimed by an adapter with validation (tracked).
- Working tree also contains the (verified) 2026-11-08 Phase 3 publication-gate hardening — reviewed sound; unregressed by this task.

## Final Verdict

**PASS-WITH-DEFECTS at audit time → PASS after same-day remediation.** All six audit defects (2 moderate, 4 minor) were fixed and re-verified in the same session; the two moderate items — `DETAILS_NOT_OBJECT` validation and backward-compatible `details: null` candidate writes — were user-visible correctness failures and would have blocked acceptance. The publication-gate bytewise fail-closed proof and the independent cross-checks stand.
