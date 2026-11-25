# Octavius Studio VCS — Phase 3, Item 9: Captions — Implementation Report

**Date:** 2026-11-09 · **Scope:** Captions (Phase 3, Item 9) — top-level `Project.captions` keyed map; caption track/clip relationships (reuse); word-level timing, language/script/speaker preservation; merge and validation contracts.
**Status:** IMPLEMENTED; **not independently audited** — audits intentionally consolidated at the Items 9–11 boundary (user directive). Fresh-process durability coverage included in this Item.

---

## 1. What was built

**`CaptionAdapter`** (id `caption`, 1 owned path) is registered as the 11th adapter in `create_core_subsystem_registry()`:

| Schema path | Type | Merge | Notes |
|---|---|---|---|
| `project.captions` | `HashMap<String, Value>` keyed by id | keyed-map presence merge (`merge_keyed_map`) | Independent adds merge; same-key divergence → typed `ScalarDivergence`; delete-vs-modify keeps the modifier; `opaque_fail_closed` assertion updated to the presence-merge path `project.captions.cap-diverge`. |

Owned path count: **1**. Interop kept single-owner with existing adapters:

| Concern | Owner | How Captions reuse it |
|---|---|---|
| Caption clips (clip_type=Caption, on caption tracks) | `ClipAdapter`/`TrackAdapter` | ordinary clips; ordering/track closure unchanged |
| Caption styles, text, box formatting, `boxColor`/`fontSize`/`textAlign` etc. in `clip.details` | details-bag presence merge | byte-preserved round trips; no re-ownership |
| `clip.details.recordly.captions.*` (screen-record cues: `startMs/endMs`, word timings, speaker, language, Hindi/Hinglish strings) | details-bag presence merge | never parsed by the VCS; preserved byte-identically (asserted in tests + fresh-process reopen proof) |
| Animation/effect references for captions | `EffectAdapter` (applied_effects) | untouched |
| `TrackType::Caption`/`TrackGroup::Subtitle` | `TrackAdapter` | untouched |

## 2. Word-level timing & language preservation (explicitly requested)

Captions are stored as opaque JSON values. The adapter does **not** parse cue bodies into typed structs; it preserves their exact byte representation across `read → diff → merge → restore → write`, and the publication gate validates only structural integrity:

- language tag (non-empty string when present; empty tag = Warning)
- script string, speaker string (Error when wrong-typed)
- cue timing closure (start ≤ end, finite, non-negative — Error)
- word objects (`text` non-empty string; `startMs`/`endMs` finite; word timing inside cue window = Warning)
- style object type-correctness (Error)

Concurrent same-cue edits on both branches merge fail-closed at caption-key granularity, exactly like effects and transitions (presence matrix). Fine-grained `words[]`-union merging is **deliberately not implemented** — it is an explicit product decision, not implied by this Item.

Deletion semantics: caption **entities** (`project.captions`) die only via the caption's own delete path (candidate-write then commits — enforced by the adapter's write/read contract and fail-closed restore). Caption **clips** die with normal clip/track deletion and their details die with them. `project.captions` holds no clip references in either the TS or reference-fixture shapes, so no cascade is required (verified). Captions are preserved unchanged through `restore_version` and through a fresh-process reopen.

## 3. Files created / modified

### New
| File | Lines | Responsibility |
|---|---|---|
| `src/schema/caption_schema.rs` | ~40 | `CAPTION_SCHEMA` — 1 descriptor |
| `src/adapter/caption.rs` | 248 | `CaptionAdapter` — contract + gate validator; `write_order = 10` |
| `src/merge/captions.rs` | ~25 | typed `merge_captions` (keyed-map presence wrapper) |
| `tests/caption_adapter_test.rs` | ~200 | 13 tests: registry/ownership/validation/gate/merge/save-restore |
| `tests/durability_item9_test.rs` | ~160 | fresh-process byte-identity + merge-lifecycle + negative tests |

### Modified
| File | Change |
|---|---|
| `src/schema/mod.rs` | `pub mod caption_schema;` |
| `src/schema/project_schema.rs` | `project.captions` entry updated to FullySupported/since_schema=2; duplicate stale Opaque entry removed |
| `src/merge/mod.rs` | `pub mod captions;` `merged.captions` routed through `merge_captions` (was `merge_opaque_field`) — presence merge, same as effects/transitions |
| `src/adapter/mod.rs` | `CaptionAdapter` registered as 11th (registry still panics on duplicates); doc comment; re-export |
| `src/lib.rs` | `CaptionAdapter` re-export |
| `tests/{clip_transform,effect,keyframe,mask,transition,audio}_adapter_test.rs` | registry-count assertions 10 → 11 |
| `tests/merge/opaque_fail_closed.rs` | caption assertion upgraded to presence-merge typed conflict (`project.captions.cap-diverge` at `ScalarDivergence`); divergent same-key adds fixture used for clarity |

## 4. Validation rules (all gate-participating)

| Code | Severity | Rule |
|---|---|---|
| `CAPTION_NOT_OBJECT` / `CAPTION_ID_MISSING` / `CAPTION_ID_MISMATCH` / `CAPTION_ID_INVALID` (folded into ID_MISSING) | Error | entity must be a JSON object with a non-empty string `id` equal to its map key |
| `CAPTION_TIMING_INVALID` | Error | `startMs`/`endMs` finite, ≥ 0, `endMs > startMs` |
| `CAPTION_CONTENT_MISSING` | Error | empty text AND empty/absent words |
| `CAPTION_WORDS_INVALID` | Error | word object shape; `text` non-empty string; word timing finite and sane |
| `CAPTION_WORD_OUTSIDE_CUE` | Warning | word timings fall outside cue window (renderer clips) |
| `CAPTION_LANGUAGE_INVALID` | Error/Warning | non-empty string tag required when present |
| `CAPTION_SCRIPT_INVALID` / `CAPTION_SPEAKER_INVALID` | Error | non-empty strings when present |
| `CAPTION_STYLE_NOT_OBJECT` | Error | style must be a JSON object when present |

## 5. Tests & exact results

| Command | Exit | Result |
|---|---|---|
| `cargo test -p octavius-vcs --test caption_adapter_test --test durability_item9_test` | 0 | **13 + 4 passed; 0 failed** |
| `cargo test -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **543 passed; 0 failed** (vcs **312**, core **219**, format **12**) |
| `python check_line_limits.py` | 0 | 155 scanned; 148 compliant; 7 warnings; **0 violations** |

Registry tests now assert **11** adapters everywhere.

## 6. Relationship closure & deletion

Captions are time-anchored entities with no cross-entity references in either storage shape (verified TS state initialization `factories.ts`, the recordly pipeline, and the fixture). No validation relationship edges are required; clips referencing captions don't exist. The gate rejects malformed captions before publication; candidate commits roll back with the active project byte-identical (proven by `test_candidate_rollback_validation_failure_preserves_active` and `test_rejected_invalid_caption_candidate_preserves_persisted_state`).

## 7. Known limitations (honest)

1. **Not independently audited** — audit deferred to the Items **9–11 consolidated boundary** (user directive).
2. **Same-cue concurrent edits on both branches → typed conflict** (presence merge granularity). Word-level sub-key union would be a separate opt-in decision.
3. **Caption-track full lifecycle coverage** (e.g. apply/remove caption template commands through the reducer) is not exercised — caption clips ride ordinary clip machinery but no reducer-level caption-specific commands exist in Rust; TS applies captions via the screen-record/recordly path, which persists unchanged.
4. **Word timing validation is authoritative but shallow** — semantic rules (overlap between adjacent cues, durations below frame quantum, overlapping speaker turns) not enforced.
5. Item 5 (Keyframes) advisory **A3** (write_order crowding at order-10) still open — six adapters share the tier; `caption` joins it. Same exposure; unchanged risk.

## 8. Git state

Working tree contains Item 6/7/8 remediation + Item 9 work; HEAD unchanged at `189f806e`. Nothing staged, committed, reset, or pushed.
