# Octavius Studio VCS — Phase 3, Item 3: `clip.transform` & Core `clip.details` Adapter — Implementation Report

**Document Reference:** `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/implementation/VCS_PRODUCTION_ARCHITECTURE_AND_IMPLEMENTATION_PLAN.md` (v3.1 frozen architecture + Addendum v1.2, Appendix B, §7, §C5)

**Date:** 2026-11-08

**Scope:** Phase 3, Item 3 only — `clip.transform` (6 scalar properties), core `clip.details` (speed, volume, muted), plus the top-level model fields `clip.label` / `clip.link_group_id`. Effects, Keyframes, Masks, Transitions, Audio, Captions, Text, Color grading, Media, Markers, Fonts and Library adapters are explicitly **not started**.

**Status:** IMPLEMENTED, independently AUDITED, remediated and re-verified (220 passing incl. the D-boundary ordering test; 0 failing; exit 0). See `PHASE_3_ITEM_3_INDEPENDENT_AUDIT.md` — initial verdict PASS-with-defects; all six findings remediated same-day; re-verified PASS.

---

## 1. Executive Summary

Phase 3, Item 3 delivered a new `ClipTransformAdapter` (`"clip-transform"`) registered in the canonical production registry factory, an explicit typed schema for the 11 owned property paths with single ownership, full `read`, `diff`, `merge`, `plan_restore`, `write`, `validate` and `dependencies` contract implementations, presence-aware deletion semantics for `details` keys, fail-closed conflicts on same-property divergence, and backward compatibility with pre-Phase-3 snapshots.

Additionally, the **production domain merge engine** (`three_way_merge`) now merges `Clip.transform` field-by-field and `Clip.label` / `Clip.link_group_id`; previously transform edits survived merge on **ours only, silently** (R3-class defect). The regression coverage requested by the Phase 2 hardening review was added: a rejected merge now has a test proving byte-for-byte repository and working-file stability.

### What was already there vs what this task changed
- **Phase 2 (closed):** 4 core adapters, canonical registry factory, publication gate in `save_version`, `save_merge_commit`, `save_candidate_version`.
- **This task:** added the transform/details subsystem adapter + domain-merge transform coverage + the publication-gate/registry registration for it + bytewise fail-closed regression test.

## 2. Canonical Registry — Verified, Not Assumed

Grep-verified that `create_core_subsystem_registry()` is the single canonical production factory used at all three production publication sites:

| Call site | Role |
|---|---|
| `src/operations/mod.rs` (`validate_publication_gate`) | Shared gate: relationship closure → adapter `validate_all` → Error/Fatal blocks publication; used by `save_version` and `save_merge_commit` |
| `src/lib.rs` (`VcsEngine::save_candidate_version`) | Candidate-project pipeline: `write_candidate` with post-write validation |
| `src/adapter/registry.rs` | `SubsystemRegistry::write_candidate`, `validate_all`, `coverage_report` |

**Rule established for future Phase 3 adapters** (documented in `src/adapter/mod.rs` module doc and enforced by test): every production editing adapter MUST be registered in this one factory. The factory now panics on registration failure (`expect`), because a silently dropped adapter means a silently skipped validator — previously `let _ =` discarded the result. Future adapters register there and automatically participate in every gate.

## 3. Ownership Matrix (11 paths, single owner)

| # | Schema path | Type | Unit | MergePolicy | SupportLevel | Owner |
|---|---|---|---|---|---|---|
| 1 | `clip.transform.position.x` | Number | Pixels | Scalar | FullySupported | ClipTransformAdapter |
| 2 | `clip.transform.position.y` | Number | Pixels | Scalar | FullySupported | ClipTransformAdapter |
| 3 | `clip.transform.scale.x` | Number | Unitless | Scalar | FullySupported | ClipTransformAdapter |
| 4 | `clip.transform.scale.y` | Number | Unitless | Scalar | FullySupported | ClipTransformAdapter |
| 5 | `clip.transform.rotation` | Number | Unitless | Scalar | FullySupported | ClipTransformAdapter |
| 6 | `clip.transform.opacity` | Number | Normalized | Scalar | FullySupported | ClipTransformAdapter |
| 7 | `clip.details.speed` | Number | Unitless | Scalar | FullySupported | ClipTransformAdapter |
| 8 | `clip.details.volume` | Number | Percent | Scalar | FullySupported | ClipTransformAdapter |
| 9 | `clip.details.muted` | Bool | Unitless | Scalar | FullySupported | ClipTransformAdapter |
| 10 | `clip.label` | String | Unitless | Scalar | FullySupported | ClipTransformAdapter |
| 11 | `clip.link_group_id` | String | Unitless | Scalar | FullySupported | ClipTransformAdapter |

**Demarcation rules (explicit):**
- `ClipAdapter` (Phase 2) keeps `clip.id`, `clip.name`, `clip.track_id` (derived projection), `clip.asset_id`, `clip.display.from/to`, `clip.source.from/to`, `clip.type`. Zero overlap.
- `clip.label` / `clip.link_group_id` are **top-level `Clip` model fields** (`Option<String>` on `Clip`), NOT keys inside `details`. They are owned here under `clip.label` / `clip.link_group_id` — deliberately not `clip.details.label`, which would be a fiction about the model.
- `details` keys beyond `speed`/`volume`/`muted` are NOT claimed by this adapter; they remain the domain merge engine's open-JSON-bag responsibility (`merge_details_json` in `merge/entity.rs`).
- `flip_x`, `flip_y`, `anchor_x`, `anchor_y` are merged natively by the domain merge engine (`merge_transform` in `merge/transform.rs`, fail-closed per field) but are NOT claimed as this adapter's schema paths. Rationale: out of Item 3's specified scope; noting explicitly to avoid double ownership and silent non-ownership gaps. If these properties become user-facing edits, a follow-up item must claim them.
- `sequence.timebase.*` remains owned by `SequenceAdapter`.

## 4. Files Changed / Created

### New files
| File | Physical lines (checker) | Responsibility |
|---|---|---|
| `src/merge/transform.rs` | 95 | `merge_transform` (domain engine, all 10 transform fields, per-field fail-closed merge) and `merge_clip_scalar_overlay` (label/link_group_id merge) |
| `src/adapter/clip_transform.rs` | 310 | `ClipTransformAdapter` — adapter contract implementations |
| `src/adapter/clip_transform_merge.rs` | 145 | Cohesive entity merge algorithm: presence-aware details keys, owned scalar attribution |
| `src/schema/clip_transform_schema.rs` | 17 | `CLIP_TRANSFORM_SCHEMA` — the 11 typed property descriptors |
| `tests/clip_transform_adapter_test.rs` | 298 | 13 tests: registry registration, ownership, read/defaults, backward compat, diff, candidate rollback, gate, plan_restore + write, corrupt details, boundaries, legacy write, **D-boundary write-order contract** |
| `tests/clip_transform_merge_test.rs` | 210 | 5 tests: subsystem + domain merge — independent edits, same-property divergence, delete-vs-modify, label/link, both-added base=None |

### Modified files (this task)
| File | Change |
|---|---|
| `src/adapter/mod.rs` | Registers `ClipTransformAdapter` in `create_core_subsystem_registry()`; registration now fail-loud (`expect`) instead of `let _ =`; module doc states the canonical-factory rule; `pub(crate) mod clip_transform_merge` |
| `src/adapter/traits.rs` | Adds `SubsystemAdapter::write_order` (deterministic candidate-mutation write ordering; default 100) — the D-boundary enforcement contract |
| `src/adapter/registry.rs` | `write_candidate` applies mutations in ascending `write_order` (stable for equal tiers), not caller order; fail-fast on unknown subsystem ids before any write |
| `src/adapter/project.rs` / `sequence.rs` / `track.rs` / `clip.rs` | `write_order = 0` (structural prerequisites) |
| `src/adapter/clip_transform.rs` | `write_order = 10` (requires clip entities materialized by `ClipAdapter`) |
| `src/adapter/types.rs` | Adds `SubsystemId::CLIP_TRANSFORM = "clip-transform"` |
| `src/lib.rs` | Re-exports `ClipTransformAdapter` |
| `src/merge/mod.rs` | Adds `pub mod transform;` |
| `src/merge/entity.rs` | `merge_clip_fields` additionally merges full `transform` (via `merge/transform::merge_transform`) and label/link_group_id (via `merge_clip_scalar_overlay`) — previously these survived on ours silently |
| `src/schema/mod.rs` | Registers `pub mod clip_transform_schema;` |
| `tests/merge_publication_validation_test.rs` | Adds `tree_snapshot()` helper + new test `test_failed_merge_publication_leaves_repository_byte_identical` — byte-for-byte comparison of every file under `.octavius-vcs` (objects, transactions, staging, refs, reflog) and of the user-facing working `.octavius` file before/after a rejected merge; volatile OS `lock` diagnostic file excluded (documented in test; test asserts its JSON shape and operation instead) |

### Pre-existing, uncommitted (NOT this task)
`src/operations/save.rs`, `src/operations/combine.rs`, `src/operations/mod.rs`, `tests/e2e_lifecycle_test.rs` — the 2026-11-08 publication-gate hardening session. Untouched by this task except that the shared gate now also invokes the new adapter's validator automatically.

## 5. Merge Semantics (verified)

**Subsystem-level (`ClipTransformAdapter::merge`, used via registry contract):**
- Independent edits (e.g. ours `x=40 + volume=30` vs theirs `rotate=15 + muted=true`) merge cleanly.
- Identical edits merge cleanly.
- Same-property divergence (ours `rotate=10` vs theirs `rotate=25`) emits `ScalarDivergence` conflict → `MergeOutcome::Conflicted` → publication blocked until resolved (fail-closed).
- Details keys: both deleted → absent; cleanly deleted → accepted; add-on-one-side → accepted; delete-vs-modify → `ModifiedDeleted` conflict with side attribution, modifier's value kept.
- Missing/non-scalar keys in state → conflicts (new scalar conflict), never silent acceptance.

**Domain level (`three_way_merge`, used by `combine_branches`):**
- `Clip.transform` merged per field — independent edits from both branches are preserved in the merged project; same-property divergence conflicts with `clip.transform.<field>` paths.
- `clip.label` / `clip.link_group_id` merged with the same base-relative scalar rule.
- `details` keys merged by `merge_details_json` (unchanged, already presence-aware).

**Adapter `write`:** patches owned fields only; a clip absent from the candidate is refused (`InvalidReference`, fail-closed — owned subview cannot create clips; ClipAdapter must run first); non-object `details` → `MalformedProject`.

## 6. Validation Boundaries (explicit)

| Violation | Code | Severity |
|---|---|---|
| transform field not finite (NaN/inf; native-code paths) | `TRANSFORM_NON_FINITE` | Fatal |
| opacity outside [0.0, 1.0] | `TRANSFORM_OPACITY_OUT_OF_RANGE` | Error |
| scale.x or scale.y == 0.0 (degenerate) | `TRANSFORM_DEGENERATE_SCALE` | Error |
| details.speed not a finite number or ≤ 0 | `DETAILS_SPEED_INVALID` | Error |
| details.speed > 100.0 (MAX_SPEED) | `DETAILS_SPEED_OUT_OF_RANGE` | Error |
| details.volume not finite or outside [0, 200] | `DETAILS_VOLUME_OUT_OF_RANGE` | Error |
| details.muted not boolean | `DETAILS_MUTED_INVALID` | Error |
| label > 512 chars | `LABEL_TOO_LONG` | Error |
| link_group_id empty | `LINK_GROUP_ID_EMPTY` | Error |
| link_group_id > 512 chars | `LINK_GROUP_ID_TOO_LONG` | Error |

Missing keys/transform fields are **never** violations (backward compatibility). Error and Fatal severity block publication through the shared gate.

## 7. Backward Compatibility

- Pre-Phase-3 snapshots whose clips lack `transform`/`details` JSON keys deserialize via serde defaults (identity transform, empty details) and pass validation; verified by `test_read_defaults_and_old_snapshot_without_transform_keys`.
- Absent transform/details fields read as defaults (position 0, scale 1, rotation 0, opacity 1, speed 1.0, volume 100, muted false) — the same defaults the TS runtime uses.
- Explicit nulls in JSON claims `label`/`link_group_id` elsewhere are untouched.

## 8. Test Evidence

**Executed commands and exit codes (this session, incl. post-audit remediation):**

| Command | Exit | Result |
|---|---|---|
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs` | 0 | **220 passed; 0 failed** (incl. 13 `clip_transform_adapter_test`, 5 `clip_transform_merge_test`, 5 `merge_publication_validation_test`) |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core` | 0 | **202 passed; 0 failed** |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-format` | 0 | **12 passed; 0 failed** |
| `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs` | 0 | 125 files scanned; 124 compliant; 1 grandfathered warning (`src/dag.rs` 382); **0 violations** |

Total workspace passing: **434** (220 + 202 + 12).

Note on accounting: earlier docs cite 417 and 413. These drifted across documents because of subprocess-worker counting differences; the numbers above are direct measurements of the listed commands on this machine.

## 9. Audit Remediation (2026-11-08, after independent audit)

An independent read-only audit (see `PHASE_3_ITEM_3_INDEPENDENT_AUDIT.md`) found defects; all were remediated and re-verified in the same session:

| Audit finding (severity) | Remediation |
|---|---|
| `validate()` did not require `details` to be an object — corrupt detail bags publishable | `DETAILS_NOT_OBJECT` (Fatal); gate test `test_validate_rejects_non_object_details` incl. string/number/array/bool cases + OK null case |
| `write()` hard-failed on legacy clips missing `details` (`Value::Null`), blocking old snapshots | null `details` on candidate upgraded to `{}` (nothing to lose); present-but-non-object details still fail closed (`MalformedProject`) |
| `write()` silently ignored present-but-non-object `transform` (fail-open) | present-but-non-object `transform` → `MalformedProject` (fail-closed) |
| Neither flip/anchor nor `anchor_x/anchor_y` finite-checked | `anchor_x`/`anchor_y` added to the `TRANSFORM_NON_FINITE` loop (flips are typed bool, cannot be non-finite) |
| Adapter read silently normalized present-but-malformed details scalars to defaults | view preserves raw values verbatim; gate rejection test `test_adapter_read_preserves_malformed_details_scalars` |
| Both-added-divergent subview (base=None) untested | `test_both_added_divergent_subview_conflicts_no_silent_ours` added |
| Claimed "presence-aware deletion" overstated what `read()` can express | module doc rewritten to state the honest mechanism (domain engine carries deletion semantics; adapter presence branches cover external/hand-crafted states) |
| Unused import in test; schema monolith | test now asserts exported `CLIP_TRANSFORM_SCHEMA` parity; schema extracted to `src/schema/clip_transform_schema.rs` (adapter module back to 310→ now compliant); test split into `clip_transform_adapter_test.rs` + `clip_transform_merge_test.rs` (both ≤320) |

Re-verification after remediation: **219 passed; 0 failed**; 0 files above 400 lines (1 grandfathered warning, `src/dag.rs`).

## 9.5 Acceptance-Review Follow-Ups (boundaries A–D, 2026-11-08 owner review)

Recorded after the accepting review. Verdicts established by direct inspection; not aspirational.

**A. Flip/anchor schema ownership — GAP CONFIRMED, follow-up MANDATORY (not optional).** `flip_x`/`flip_y`/`anchor_x`/`anchor_y` are user-editable in the editor: `flip.tsx` (toggle buttons → `setFlip` command), `transform-section.tsx` and `effect-controls/sections/motion-section.tsx` (anchor sliders bound to `anchorX/anchorY`, mapped 0–100 ↔ 0–1), `commands.ts` (`setFlip`), AI `transform-tools.ts` (patches `anchorX/anchorY/flipX/flipY`), and export compilation (`compile-scene.ts` compiles `flipX` tracks). They are domain-merged (fail-closed) and anchors are finite-validated, but NO adapter owns their schema paths and no full subsystem lifecycle exists for them. **Required follow-up:** extend the Item 3 ownership (or a dedicated item) so all four paths get typed schema ownership, `write_order`, validation (flip bools, anchor bounds [0,1] finite) and restore planning. Until it lands, treat flip/anchor editing as NOT non-lossy across branch combines. Do not silently fold them into this item — they are excluded from the 11-path ownership matrix deliberately (documented in §3).

**B. Silent-Ours clip scalars remain.** `applied_effects`, `keyframe_ids`, `metadata`, `is_rotoscope_*`, `rotoscope_*`, `effect_ids` all still take "ours" in `merge_clip_fields`. Item 4 (Effects) closes this for `applied_effects` + `effect_ids` (projection). `keyframe_ids`/`metadata` remain Phase 3 Items 5+ / follow-ups. No doc may claim general clip merge is lossless before those close.

**C. Rotation unit — CONFIRMED: degrees.** UI source of truth `engine-core/commands.ts` (`setRotation(clipId, degrees)`, documented "angles in degrees" at :52) and `scene/interactions.tsx` renders `rotate(${rotate}deg)` (:298) and parses the CSS `rotate(` back as degrees (:580). The Rust `Transform.rotate` does not encode units — the web editor is the canonical writer; the VCS is unit-agnostic and stored semantics are degrees. The schema unit for `clip.transform.rotation` stays `Unitless` deliberately: no `Degrees` variant exists in the `Unit` enum, and inventing one without a spec bump would misrepresent the value set's semantics elsewhere in the schema system. A future spec change may add `Unit::Degrees` for all angle paths.

**D. Candidate mutation ordering — RESOLVED.** The candidate-mutation orchestration no longer applies caller order blindly: `SubsystemAdapter::write_order` (default 100) orders writes — `ProjectAdapter`/`SequenceAdapter`/`TrackAdapter`/`ClipAdapter` declare 0 (structural), `ClipTransformAdapter` declares 10 (requires clip entities). `SubsystemRegistry::write_candidate` sorts mutations stably by `write_order` and fails fast on unknown subsystem ids before any write. Regression test: `test_write_candidate_applies_mutations_in_adapter_order_not_caller_order` proves reversed caller order now succeeds. `write_order` appears in the module docs of `traits.rs`/`registry.rs` and is binding for future Phase 3 adapters (e.g. effects declare >0 since they patch clip-owned entities).

## 10. Deferred / Not Done (explicit)

- `flip_x`, `flip_y`, `anchor_x`, `anchor_y` are merged natively by the domain engine but not owned as schema paths by this adapter (out of Item 3 scope; must be claimed or explicitly excluded if they become user-facing).
- `sequence.timebase` merge remains as-is (owned by SequenceAdapter; merge-time semantics out of Item 3 scope).
- Effects, Keyframes, Masks, Transitions, Audio, Captions, Text, Color grading, Media, Markers, Fonts, Library — **not started**.
- Combine dialog defaults resolutions to "ours" and never sends the staleness guard — UI concern, unaddressed here (R5).
- Phase 4 (cherry-pick/revert exposure, render manifest) — not started.

## 10. Known Truths & Honest Limitations

- The `lock` file bytes legitimately differ after every lock acquisition (pid + timestamp + operation name, by design); the bytewise fail-closed test excludes it explicitly and asserts its JSON shape and operation instead.
- The domain merge engine still treats genuinely contentious/lossy territory as before (e.g. mask/caption-style opaque subsystems), unchanged by this task.
- The publication-gate bytewise test does not prove absence of staging residue through a *mid-flight crash during publication* — that is the P0-3 crash matrix's job (already covered by subprocess tests).
- Independent pre-merge audit for this task: `PHASE_3_ITEM_3_INDEPENDENT_AUDIT.md` — verdict PASS-with-defects; all findings remediated the same day and re-verified (see §9).
