# Octavius Studio VCS — Phase 3, Item 11: Color Grading — Implementation Report

**Date:** 2026-11-09 · **Scope:** Color grading (Phase 3, Item 11) — project-level global grading (`project.global_grading`) owned here; clip-level Lumetri grading stays with EffectAdapter; keyframes/grading animation stays with KeyframeAdapter.
**Status:** IMPLEMENTED; **NOT independently audited** — Items 9+10+11 consolidated audit is the next checkpoint per user directive. Fresh-process durability included.

---

## 1. What was built

**`ColorGradingAdapter`** (id `color-grading`, 2 owned paths) registered as the 13th canonical adapter:

| Schema path | Type | Merge | Notes |
|---|---|---|---|
| `project.global_grading.enabled` | Bool | Scalar (presence) | Color workspace master switch; presence matrix like any scalar |
| `project.global_grading.params` | Opaque JSON object | Presence merge (recursive, `merge_json_object`) | Lumetri-module bag: independent sub-key edits on both branches merge cleanly; divergence at a shared sub-key raises typed `ScalarDivergence` at `project.global_grading.params.<key>` |

Ownership boundaries explicitly preserved:

| Concern | Owner | Status |
|---|---|---|
| Project-level global grading (`enabled` + `params`) | **ColorGradingAdapter** | NEW |
| Clip-level grading (lumetri-color applied effects: basicCorrection / creative / colorWheelsAndMatch / curves / hslSecondary / vignette / `inputLUT` name) | `EffectAdapter` | untouched |
| Keyframe tracks for grading (any `effect.{id}.{param}` or `transform.*`) | `KeyframeAdapter` | untouched |
| `clip.transform.*`, details typography | `ClipTransformAdapter` | untouched |
| `clip.applied_effects` container | `EffectAdapter` | untouched |
| Sequence-level color space/output | **does not exist in the project model** (Sequence carries only id/name/fps/duration/canvas/background/track_ids) | deliberately NOT invented |
| LUT library/external grading dependencies (`inputLUT` names) | referenced by-name inside lumetri params; project-model LUT entity does NOT exist; catalog resolution delegated to Item 15 Library when implemented | documented boundary |
| `project.fonts` | not a LUT registry; untouched | → Item 14 |

## 2. Merge upgrade (documented semantic change)

`project.global_grading` moved from `merge_opaque_field` (whole-object fail-closed scalar divergence on ANY edit on both branches) to presence merge — identical in structure to `clip.details` and `project.captions`:

- identical concurrent edits merge (was: conflict) ✔
- independent sub-key edits on both branches merge cleanly (was: conflict) ✔
- divergent edits at a shared sub-key fail closed with typed `ScalarDivergence` (was: conflict at whole object) — same fail-closed guarantee,finer granularity ✔
- adversarial type mismatch between `enabled` and `params` fails closed at the gate ✔

`opaque_fail_closed.rs` updated to the presence semantics — path `project.global_grading.params.saturation` (like Items 7/9). This is a semantic specification change, not a regression workaround.

## 3. Validation rules (gate-participating)

| Code | Severity | Rule |
|---|---|---|
| `GLOBAL_GRADING_PARAMS_NOT_OBJECT` | Error | `params` must be a JSON object; anything else blocks publication |
| `GLOBAL_GRADING_PARAMS_NOT_FINITE` | Error | defensive deep-bounded walk of params rejects non-finite numbers (unreachable via serde_json boundary; documented as defence-in-depth) |

`enabled` is structurally `bool` in the typed model — any non-bool is a deserialization error before the gate is reached.

## 4. Files created / modified

### New
| File | Lines | Responsibility |
|---|---|---|
| `src/schema/color_grading_schema.rs` | ~42 | `COLOR_GRADING_SCHEMA` — 2 descriptors |
| `src/adapter/color_grading.rs` | 186 | `ColorGradingAdapter` — contract; `write_order = 10`; gate validator |
| `src/merge/grading.rs` | ~38 | `merge_global_grading` — presence merge for enabled + deep-presence params |
| `tests/color_grading_adapter_test.rs` | ~140 | 10 tests: registry/boundary/read/validation/gate/merge/rollback/plan_restore |
| `tests/durability_item11_test.rs` | ~160 | subprocess fresh-process proofs: save → branch → merge → restore → reopen |

### Modified
| File | Change |
|---|---|
| `src/schema/mod.rs` | `pub mod color_grading_schema;` |
| `src/schema/project_schema.rs` | `project.global_grading` entry: Opaque → PartiallySupported (commented; manifest-lite manual sync) |
| `src/merge/mod.rs` | `pub mod grading;` `merged.global_grading` routed through `grading::merge_global_grading` |
| `src/adapter/types.rs` | `SubsystemId::COLOR_GRADING = "color-grading"` |
| `src/adapter/mod.rs` | `ColorGradingAdapter` registered as 13th |
| `src/lib.rs` | `ColorGradingAdapter` re-export |
| `tests/{clip_transform,effect,keyframe,mask,transition,audio,caption,text}_adapter_test.rs` | registry-count assertions 12 → 13 |
| `tests/merge/opaque_fail_closed.rs` | `project.global_grading.params.saturation` at typed ScalarDivergence (both diverges at shared sub-key) |

## 5. Tests & exact results

| Command | Exit | Result |
|---|---|---|
| `cargo test -p octavius-vcs --test color_grading_adapter_test --test durability_item11_test` | 0 | **10 + 4 passed; 0 failed** |
| `cargo test -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **569 passed; 0 failed** (vcs **338**, core **219**, format **12**; 44+ binaries) |
| `python check_line_limits.py` | 0 | 164 scanned; 157 compliant; 7 warnings; **0 violations** |

## 6. Known limitations (honest)

1. **Not independently audited yet.** Consolidated Items 9+10+11 audit is the immediate next checkpoint.
2. `enabled` non-bool cannot survive the typed model boundary; `GLOBAL_GRADING_PARAMS_NOT_FINITE` is defence-in-depth and unreachable from serde_json input (documented).
3. `params` sub-structure is intentionally opaque — same-key divergence conflicts; no leaf-level decomposition or Lumetri-module-aware merge.
4. `inputLUT` name resolution is policy-free — presence-carried only (delegated to Item 15 Library when the catalog lands).
5. Item 5 advisory **A3** (write_order = 10 crowding) — grading joins the tier; unchanged.

## 7. Git state

HEAD `189f806e`; all Items 6–11 changes uncommitted; nothing staged, committed, reset, or pushed.
