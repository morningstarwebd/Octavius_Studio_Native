# Octavius Studio VCS — Phase 3, Item 4: Effects Adapter — Implementation Report

**Document Reference:** `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/implementation/VCS_PRODUCTION_ARCHITECTURE_AND_IMPLEMENTATION_PLAN.md` (v3.1 frozen architecture + Addendum v1.2, Appendix B, §7, §C5)

**Date:** 2026-11-08

**Scope:** Phase 3, Item 4 only — `clip.applied_effects` (identity-keyed ordered effect stack), `Clip.effect_ids` (derived projection), `project.effects` (project-local definition map). Keyframes, Masks, Transitions, Audio, Captions, Text, Grading and every later Item are **not started**.

**Status:** IMPLEMENTED, independently AUDITED, remediated and re-verified — final verdict ACCEPTABLE (see `PHASE_3_ITEM_4_INDEPENDENT_AUDIT.md`). Item 4 is complete. The new adapter participates in every production publication gate.

---

## 1. Executive Summary

Phase 3, Item 4 delivered the second editing subsystem adapter:

- **`EffectAdapter`** (`"effect"`, `src/adapter/effect.rs`) — owns exactly three single-owner schema paths and registers into the canonical production registry factory (every production save/merge/candidate-publish path now runs its validator).
- **Production domain merge corrected** for this subsystem: `Clip.applied_effects` is now merged by stable identity (`AppliedEffect.id`) with an ordered-stack reconstruction; `Clip.effect_ids` is reconstructed from the merged stack; `project.effects` is merged **per key** instead of whole-map opaque fail-closed. Previously all three survived merge silently as "ours" (R3-class).
- Validation, backward compatibility, candidate-project rule and the publication gate all verified; 2 audit defects and 3 advisory findings were remediated the same day and re-verified by the independent auditor.

### Ownership model for effects (explicit)
- `applied_effects` is **authoritative** — array order = application order (verified against the web editor: read/written everywhere; compose in video-effects-utils, render-tools and lumetri-tools).
- `effect_ids` is **a derived projection** of `applied_effects` — never read by the web UI, only initialized; it is merged by reconstruction (like `Clip.track_id` / `Track.clip_ids`), asserted by test, and never "accepted on faith".
- `project.effects` is native-only `HashMap<String, Value>` — the web writer never emits it; zero consumers anywhere in code (model, native, UI). It is merged per key (presence-aware). **There are NO instance→definition reference edges in the model** — `AppliedEffect.kind` names built-in effect families (static definitions in the editor tree), not `project.effects` keys. `dependencies()` is therefore empty by design; this is documented, not a silent gap.

## 2. Canonical Registry — Verified

Grep-verified: `create_core_subsystem_registry()` is the single canonical factory used by `validate_publication_gate()` (save_version, save_merge_commit) and `VcsEngine::save_candidate_version()`. Phase 3 Item 3 established the fail-loud registration (`expect`) and the write-ordering contract (`write_order`). Item 4 registers `EffectAdapter` in the same factory (ids: project, sequence, track, clip, clip-transform, **effect**) — no nearby factories, participation in the shared gate guaranteed.

## 3. Ownership Matrix (single owner each)

| # | Schema path | Type / Collection | Merge policy | SupportLevel | Owner |
|---|---|---|---|---|---|
| 1 | `clip.applied_effects` | Opaque / OrderedEntityList (identity = `AppliedEffect.id`) | OrderedSequence | FullySupported | EffectAdapter |
| 2 | `clip.effect_ids` | Reference / OrderedEntityList | OrderedSequence (reconstructed, never merged) | FullySupported | EffectAdapter |
| 3 | `project.effects` | Opaque / KeyedMap | Structural (per-key presence) | FullySupported | EffectAdapter |

Disjoint from all other registered adapters (verified by grep + registry test asserting 6 adapters and zero duplicate paths): `ClipAdapter` (id/name/track_id/asset_id/display/source/type), `ClipTransformAdapter` (transform/details/label/link_group_id), `ProjectAdapter` (id/name/version/root_sequence_id/background/view_timeline), `SequenceAdapter`, `TrackAdapter`.

**Deliberately out of ownership (not this item):** `keyframe_ids`, `metadata`, rotoscope fields, keyframe/caption/other opaque subsystems — these keep "ours" silently until Items 5/6+ or remain Phase-5 scope.

## 4. Files Changed / Created

### New files
| File | Physical lines (checker) | Responsibility |
|---|---|---|
| `src/adapter/effect.rs` | ~333 (warning tier) | `EffectAdapter` — contract implementations |
| `src/schema/effect_schema.rs` | 56 | `EFFECT_SCHEMA` — the 3 typed descriptors |
| `src/merge/effects.rs` | ~230 | `merge_effect_stack` (identity-keyed, ordered) + `merge_effects_map` (per-key presence) |
| `src/merge/json_object.rs` | ~123 | Shared presence-aware JSON object merge (extracted from `entity.rs`); **delete-vs-modify now keeps the modifier's value** |
| `tests/effect_adapter_test.rs` | ~230 | 6 contract tests |
| `tests/effect_merge_test.rs` | ~260 | 12 merge-semantics tests |

### Modified files
| File | Change |
|---|---|
| `src/merge/mod.rs` | `pub mod effects; pub(crate) mod json_object;` `Project.effects` routed to `merge_effects_map` (was whole-map opaque fail-closed) |
| `src/merge/entity.rs` | `merge_clip_fields` merges `applied_effects` identity-keyed and rebuilds `effect_ids` from the merged stack (before relationship reconstruction/validation) |
| `src/merge/entity.rs` / `json_object.rs` | `merge_details_json` generalized to `merge_json_object(prefix, …)`; delete-vs-modify now **keeps the modifier's value** instead of dropping the key (conflict still recorded; publication still blocked) |
| `src/adapter/mod.rs` | `EffectAdapter` registered; registry doc updated; module visibility `pub(crate) mod clip_transform_merge` retained |
| `src/adapter/types.rs` | `SubsystemId::EFFECT = "effect"` (already existed) |
| `src/adapter/clip_transform_merge.rs` | `presence_conflict` now takes the conflict **path** parameter (was hardcoded `clip.transform`) |
| `src/adapter/effect.rs`, `clip_transform.rs` | Subview-presence arms: ours-deleted vs theirs-modified now **keeps the modifier's subview** (was: modifier's subview dropped); conflict path now correct per adapter |
| `src/adapter/traits.rs`, `registry.rs`, `{project,sequence,track,clip}.rs`, `clip_transform.rs` | `write_order` contract (Item 3 D-boundary): structural adapters = 0, clip-transform = 10, effect = 10; `write_candidate` orders writes by adapter `write_order` (stable), fail-fast on unknown ids before any candidate mutation |
| `src/schema/clip_schema.rs`, `project_schema.rs` | §14.0 manifest-lite entries `clip.applied_effects` / `project.effects` aligned to `FullySupported` with ownership comments |
| `src/lib.rs` | `EffectAdapter` re-exported |

### Not this task
Effects/Keyframes definition authoring UI, Phase 4+ items, anything committed to git — **the working tree is intentionally uncommitted** (see INDEX §3/§4.4).

## 5. Merge Semantics (verified in code; exercised in tests)

**Domain merge (`three_way_merge` → `merge_clip_fields`):**
- Concurrent independent adds (ours X, theirs Y) merge cleanly; base entries intact; `effect_ids` reconstructed from the merged stack.
- Same-property divergence of one instance (kind / enabled / params keys) → `ScalarDivergence` conflict with `clip.applied_effects.<id>.params.<key>`-shaped paths; publication blocked.
- Independent params on the same instance merge recursively-cleanly.
- Delete vs modify of the same instance → `ModifiedDeleted` conflict; **the modifier's entry is retained** in the partial/merged project (this was the audit's worst defect; fixed and regression-tested in both orientations).
- Clean delete of an instance (other side untouched) → accepted.
- Stack order: at most one side reordered → that side's order wins; identical orders → trivial; compatible insertions on both sides → ours placement wins ties, every inserted entry preserved; incompatible dual reorders → `OrderConflict`, entries preserved, ours order kept under conflict.
- Concurrent same-id adds at different stack positions → deterministic, entry appears exactly once, no panic (audit case C regression test).

**Adapter merge (`EffectAdapter::merge`, registry contract):** same entry/stack algorithm operating on adapter subviews; identical incompatible-add outcomes; corrupt subviews (`applied_effects` not an array / unparseable entry) → `ScalarDivergence` conflict (`checked_parse`, fail-closed); presence conflicts retained-with-modifier.

**`project.effects` per-key presence merge:** independent adds on both branches both survive; same-key concurrent adds (base absent, divergent values) → `ScalarDivergence` with path `project.effects.<key>`; delete-vs-modify → `ModifiedDeleted`, modifier kept; modification both sides divergently → conflict. The previous whole-map "any divergence conflicts" behavior is gone — `tests/merge/opaque_fail_closed.rs` still passes (module `merge_integration_test`, filter `opaque_fail_closed`, 3/3).

## 6. Validation Boundaries (explicit)

| Violation | Code | Severity | Blocks publication? |
|---|---|---|---|
| effect instance id empty | `EFFECT_ID_EMPTY` | Error | Yes |
| effect instance id > 512 chars | `EFFECT_ID_TOO_LONG` | Error | Yes |
| duplicate effect instance id in one clip | `EFFECT_DUPLICATE_ID` | Error | Yes |
| effect kind empty | `EFFECT_KIND_EMPTY` | Error | Yes |
| effect kind > 128 chars | `EFFECT_KIND_TOO_LONG` | Error | Yes |
| effect `params` present but not a JSON object | `EFFECT_PARAMS_NOT_OBJECT` | Error | Yes |
| `project.effects` value not a JSON object | `EFFECT_DEFINITION_NOT_OBJECT` | Error | Yes |
| stale `effect_ids` mirror | `EFFECT_IDS_OUT_OF_ORDER` | Warning | **No** (Warning ≠ block) |
| stack order/params/entry corruption | (merge paths) | conflicts | Yes |

Unknown `kind` strings are **not** violations — the VCS has no built-in effect registry; only structural validity is enforced.

## 7. Backward Compatibility

- Pre-Phase-3 snapshots: clips without `applied_effects`/`effect_ids` and projects without `project.effects` deserialize (serde defaults) and pass validation; verified by test.
- `effect_ids` mirror mismatch (stale legacy mirrors) is Warning-only and never blocks save/merge/candidate publication.
- `clip.details` delete-vs-modify behavior changed semantics deliberately: modifier's value now retained (with conflict) instead of key silently dropped; publication was blocked before and after. Recorded as a shared-helper change, not an effects-specific one.

## 8. Test Evidence (direct commands executed 2026-11-08, after remediation)

| Command | Exit | Result |
|---|---|---|
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **452 passed; 0 failed** (vcs 238 + core 202 + format 12) |
| `cargo test ... -p octavius-vcs --test effect_adapter_test` | 0 | 6 passed |
| `cargo test ... -p octavius-vcs --test effect_merge_test` | 0 | 12 passed |
| `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs` | 0 | 131 scanned; 126 compliant; 5 warnings (`dag.rs` 382, `registry.rs` 340, `track.rs` 323, `effect.rs` ~330, `merge/mod.rs` 321); **0 violations** |

Note on accounting: baseline after Item 3 was 434; Item 4 adds 18 (6 + 12). 434 + 18 = 452 ✓ consistent.

## 9. Audit Remediation (2026-11-08, independent audit → FAIL → fix → re-audit → ACCEPTABLE)

| Independent-audit finding | Remediation | Re-verified |
|---|---|---|
| `merge_effect_stack` silently dropped the modifier's entry on delete-vs-modify (cases A/B) | deterministic backfill over ours-then-theirs surviving entries; splice dedups same-id adds | re-audit: cases A/B/F re-executed → modifier retained exactly once |
| `expect("order must cover every merged entry")` panic on concurrent same-id adds at different positions (case C) | `filter_map` collect; no expect; regression test added | re-audit: no panic; entry exactly once |
| Adapter subview-presence arm dropped the modifier's modified subview (ours deleted / theirs modified) + mislabeled conflict path `clip.transform` | modifier's subview inserted; conflict path parameterized per adapter; same fix applied to Item 3 `clip_transform.rs` | re-audit: runtime check `blur_retained=true`, path correct |
| Vacuous "modifier kept" test (did not assert retention) | strengthened; asserts `partial_project` retains blur with theirs'/ours' modified radius; second-orientation test added; no-panic test added | 10 → 12 merge tests pass |
| §14.0 manifest-lite declared effects paths PartiallySupported/Opaque (drift) | aligned to FullySupported with ownership comments | re-audit PASS |
| BOMs from previous session's writes; unused import | all BOMs stripped, import removed | clean |

Re-audit outcome: **ACCEPTABLE for Phase 3, Item 4.** Remaining (advisory, not blocking): no test yet for the `MalformedProject` missing-`applied_effects` write arm; no dedicated adapter-level test for the presence arm (coverage via code reading + domain tests); `unwrap_or(t_seq.len() - 1)` in the splice is safe-by-construction; ModifiedDeleted survivors may be placed at stack end (relative position), content always preserved.

## 10. Deferred / Not Done (explicit)

- `keyframe_ids`, `metadata`, `is_rotoscope_*`, `rotoscope_*` — untouched; still silently "ours" until Items 5+ / follow-ups.
- `flip_x`/`flip_y`/`anchor_x`/`anchor_y` — no adapter ownership yet (Item 3 follow-up A); domain-merged fail-closed only.
- `EffectAdapter::validate` does not verify `kind` against any built-in effect registry — no such registry exists in the VCS (the web editor's `video-effects/categories/*` is a frontend-static list, not a VCS dependency).
- No instance→definition reference validation — the model has no such edge (verified across core/vcs/export/native read paths); documented in schema and adapter headers.
- No property-level `params` schema enforcement — params are open JSON per effect family; per-key presence merge only.
- Keyframes, Masks, Transitions, Audio, Captions, Text, Grading, Media, Markers, Fonts, Library — **not started.**
- Nothing was committed to git (working tree intentionally dirty; see INDEX §3).

## 11. Known Truths & Honest Limitations

- Publication gates block on `Error || Fatal`. `EFFECT_IDS_OUT_OF_ORDER` (Warning) never blocks; a project with a stale mirror still saves and still merges (mirror rebuilt on merge/write).
- The domain merge remains the authoritative whole-project merger; the adapter merge must match its semantics — verified same-rules, and the audit compared both.
- `project.effects` candidate-write semantics = "owned projection replaced verbatim": a candidate built from a stale read can clobber keys wholesale. This is the candidate-project rule's inherent semantics, not a merge — do not call with partial/draft states.
- The publication-gate bytewise fail-closed proof (Item 3) still passes (`merge_publication_validation_test.rs`).
- This is engine-layer verification only — no UI wiring, no Tauri commands, no E2E through the app; those are later phases.
- Complex multi-edit fuzzing was not performed; re-audit exercised representative orderings incl. adversarial (delete + insert both sides).
