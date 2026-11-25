# Octavius Studio VCS — Phase 3, Item 5: Keyframes Adapter — Implementation Report

**Document Reference:** `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/implementation/VCS_PRODUCTION_ARCHITECTURE_AND_IMPLEMENTATION_PLAN.md` (v3.1 + Addendum v1.2, Appendix B, §7, §C4)

**Date:** 2026-11-08 (implemented) / 2026-11-09 (audited)

**Scope:** Phase 3, Item 5 only — `project.keyframes_by_clip` (typed; composite identity), `clip.keyframe_ids` (U13 opaque legacy; explicit ownership), `project.keyframes` (legacy retired map). Masks, Transitions, and every later Item are not started.

**Status:** IMPLEMENTED; independently AUDITED; verdict **PASS (with advisories)** — see `PHASE_3_ITEM_5_INDEPENDENT_AUDIT.md`. Item 5 is complete at the engine layer. Fresh-process/subprocess crash coverage for keyframe bytes is NOT included (see §10/limitations) — do not cite this item as crash-verified.

---

## 1. Executive Summary

Phase 3, Item 5 delivered `KeyframeAdapter` (implementation of the user-approved "Option 1: deferred migration"). The adapter owns exactly three single-owner schema paths; validation enforces a strict two-tier policy (warnings must never block publication; structural corruption fails closed); the domain merge engine now routes the legacy `project.keyframes` map through a per-key presence merge (was whole-map opaque fail-closed). `keyframes_by_clip` merge behavior was NOT changed — the existing composite-track merge (`merge_composite_keyframe_tracks`, relationships/keyframes.rs) remains authoritative at the typed layer; the adapter implements the same semantics over JSON subviews, verified arm-by-arm against the typed merge by the independent auditor.

### Owners vs adapter boundaries (explicit)
- `clip.transform.*`, `details.*`, `label`, `link_group_id` → ClipTransformAdapter (Item 3)
- `clip.applied_effects`, `effect_ids`, `project.effects` → EffectAdapter (Item 4)
- `project.keyframes_by_clip`, `clip.keyframe_ids`, `project.keyframes` → KeyframeAdapter (this item)

## 2. Resolution of open questions recorded at acceptance-time

| Spec puzzle | Decision (Option 1, 2026-11-08) | Where enforced |
|---|---|---|
| Legacy `project.keyframes` — migrate or preserve? | Preserve verbatim; per-key presence merge; Warning when non-empty; NEVER migrated | `merge_keyed_map` route in `merge/mod.rs`; `LEGACY_KEYFRAMES_PRESENT` (Warning) |
| `clip.keyframe_ids` semantics (U13) | Explicit ownership; verbatim preservation (ours wins); Warning `UNVERIFIED_LEGACY_PROJECTION`; never rebuilt from tracks | adapter read/merge/write; `relationships/projection.rs` untouched |
| Track-level vs keyframe-level merge | Whole-track presence semantics (explicitly chosen, matching existing domain behavior); keyframe values/interpolation/Bézier handles preserved verbatim | `merge_track_map` + golden-fixture E2E |
| Duplicate timestamps | Legal legacy state; `DuplicateKeyframeTime` Warning; never reorder/dedup | `parse_track_loose` + `DUPLICATE_KEYFRAME_TIME` (Warning) |
| Structural corruption | Fail-closed Error; blocks publication gate | `KF_TRACK_NOT_PARSEABLE`, `KF_TRACK_MISSING_CLIP` |

## 3. Canonical Registry — Verified (7 adapters)

`create_core_subsystem_registry()` now registers ProjectAdapter, SequenceAdapter, TrackAdapter, ClipAdapter, ClipTransformAdapter, EffectAdapter, KeyframeAdapter (factory panics on duplicate ids/paths — fail loud by Item-3 hardening). Gate runs the new validator on every production publication path (`save_version`, `save_merge_commit`, `save_candidate_version` → `write_candidate` → Error/Fatal → `InvariantViolation`). `write_order = 10` (after ClipAdapter at 0, same tier as ClipTransform/Effect).

## 4. Ownership Matrix (3 paths)

| # | Schema path | Type / Collection | Merge policy | IdentityRule | SupportLevel |
|---|---|---|---|---|---|
| 1 | `project.keyframes_by_clip` | Opaque / KeyedMap (nested: clip_id -> property -> KeyframeTrack) | Structural (per-track presence) | EntityId (composite `(clip_id, property)` is the semantic identity; Composite(Vec<String>) not const-constructible in statics) | FullySupported |
| 2 | `clip.keyframe_ids` | Opaque / OrderedEntityList | Singleton (adapter contract = verbatim keep) | EntityId | Opaque |
| 3 | `project.keyframes` | Opaque / KeyedMap | Structural (per-key presence) | EntityId | Opaque |

Disjoint from other adapters (verified by grep + registry test). Registry test asserts 7 adapters + uniqueness of all owned paths.

## 5. Files Changed / Created

### New files
| File | Physical lines (checker) | Responsibility |
|---|---|---|
| `src/schema/keyframe_schema.rs` | ~40 | `KEYFRAME_SCHEMA` — 3 typed descriptors |
| `src/adapter/keyframe.rs` | 297 | `KeyframeAdapter` — read/diff/merge/plan_restore/write/validate/dependencies; write_order=10 |
| `src/adapter/keyframe_merge.rs` | ~112 | `merge_track_map` (whole-track presence), `parse_track_loose` (legacy-tolerant), `validate_track` |
| `tests/keyframe_adapter_test.rs` | ~150 | 6 tests incl. gate policy, candidate rollback, plan_restore, full legacy-preservation E2E |
| `tests/keyframe_merge_test.rs` | ~150 | 8 tests: track-presence matrix, cross-layer parity scenarios, legacy map per-key merge |

### Modified files
| File | Change |
|---|---|
| `src/schema/mod.rs` | `pub mod keyframe_schema;` |
| `src/schema/property.rs` | (unchanged; Composite identity not const-usable) |
| `src/merge/json_object.rs` | added `merge_keyed_map` (presence-map merge; delegated by `merge_effects_map` — single implementation for both) |
| `src/merge/effects.rs` | `merge_effects_map` now delegates to `merge_keyed_map` (no semantic change) |
| `src/merge/mod.rs` | `project.keyframes` merged via `merge_keyed_map("project.keyframes", …)` (was whole-map opaque fail-closed) — single changed line |
| `src/adapter/mod.rs` | `KeyframeAdapter` registered; `pub(crate) mod keyframe_merge` |
| `src/lib.rs` | `KeyframeAdapter` re-exported |
| `tests/clip_transform_adapter_test.rs`, `tests/effect_adapter_test.rs` | Registry-count assertions bumped 6 → 7 |

## 6. Merge Semantics (verified by tests + auditor)

**Domain (`three_way_merge`):** `keyframes_by_clip` merged by composite identity via `merge_composite_keyframe_tracks` (unchanged, tested at track granularity); `project.keyframes` merged per-key with presence semantics (both-added divergent → conflict; delete-vs-modify keeps modifier); `clip.keyframe_ids` merged as ours-verbatim (spec-preserved).

**Adapter (`KeyframeAdapter::merge`)** implements the same whole-track matrix over JSON subviews: independent tracks merge; same-track divergent edits conflict (`project.keyframes_by_clip.<clip>.<prop>`); delete-vs-modify → `ModifiedDeleted`, modifier's track retained; same-added-divergent → conflict; clean deletes accepted. Legacy map merge identical to `project.effects` semantics. `keyframe_ids` verbatim-keep (ours wins) per the frozen Option-1 contract.

## 7. Validation Boundaries (explicit)

| Violation | Code | Severity | Blocks? |
|---|---|---|---|
| Non-empty `clip.keyframe_ids` | `UNVERIFIED_LEGACY_PROJECTION` | Warning | No |
| Non-empty legacy `project.keyframes` | `LEGACY_KEYFRAMES_PRESENT` | Warning | No |
| Duplicate keyframe time in track | `DUPLICATE_KEYFRAME_TIME` | Warning | No |
| `keyframes_by_clip` track structurally invalid (non-object / missing keyframes / non-finite time) | `KF_TRACK_NOT_PARSEABLE` | Error | **Yes** |
| Track entry for missing clip | `KF_TRACK_MISSING_CLIP` | Error | **Yes** |
| >1024 tracks per clip | `KF_TOO_MANY_TRACKS` | Error | **Yes** |

Fixture-shaped legacy tracks (keyframes without `id`) ARE accepted (loose parse; structurally strict, not typed-model-strict).

## 8. Test Evidence (direct commands, 2026-11-09)

| Command | Exit | Result |
|---|---|---|
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **467 passed; 0 failed** (core 202 + vcs 253 + format 12) |
| `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs` | 0 | 136 files scanned; 130 compliant; 6 warnings (unchanged set incl. grandfathered `dag.rs` 382); **0 violations** |

Keyframe suites: `keyframe_adapter_test` 6 (gate policy, rollback, plan_restore, legacy E2E), `keyframe_merge_test` 8 (matrix + legacy map semantics).

## 9. Independent Audit Remediation

Audit (read-only, `ses_e439721eaffeuYjfBTvH6Rrr6h`): initial verdict **PASS (with advisories)** — no code defects. Advisories: A1 silent-empty coercion (**FIXED** — `key_map_of` now returns `Result<_, AdapterError>` and fails closed as `MalformedProject`); A4 missing byte-level typed-keyframe E2E (**FIXED** — `test_typed_keyframes_byte_identical_across_fresh_process_reopen`, genuine subprocess reopen, sha256 byte comparison of `keyframes_by_clip` and legacy `project.keyframes`); A5 unused imports (**FIXED**); A2 delete-clip candidate rejection (`KF_TRACK_MISSING_CLIP`) — **OPEN**, deletion/orphan-track contract undecided; A3 ClipAdapter→KeyframeAdapter write-order coupling — **OPEN** (documented contract).

E2E coverage: save → branch → merge → restore → reopen preserved `project.keyframes` and `clip.keyframe_ids` byte-for-byte (asserted); `keyframes_by_clip` asserted semantically only (see limitations).

## 10. Deferred / Not Done (explicit)

- No fresh-process/subprocess crash test for keyframe bytes; session reopen is same-process only.
- No byte-level E2E for `keyframes_by_clip` (semantic only).
- No `DuplicateKeyframeTime` dedup, reorder, or track normalization anywhere — verbatim preservation by design.
- `clip.keyframe_ids` semantics (U13) remain unresolved — preserved, not reconstructed.
- `project.keyframes` (legacy) is NOT migrated — per the frozen Option-1 decision; migration needs a typed spec before it is safe.
- Fine-grained keyframe-level merge inside one track (time-merge of keyframes) does not exist — whole-track presence merge only.
- Masks / Transitions / Audio / Captions / Text / Grading / Media / Markers / Fonts / Library — not started.
- The Item-4 manifest-lite divergence remains documented (does not feed the registry).
- Nothing has been committed to git — the working tree contains Items 2(hardening)/3/4/5 uncommitted; pushing/committing is prohibited until the user approves.
