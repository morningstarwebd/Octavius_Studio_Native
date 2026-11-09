# Octavius Studio VCS — Phase 3, Item 16: Legacy / Reserved Collections & Fields — Implementation Report

**Date:** 2026-11-09 · **Status:** Implemented + audited + remediated; Phase 3 acceptance recorded in the Phase 3 closure record. HEAD `189f806e`; uncommitted.

## 1. Objective

Close every remaining preservation gap without creating new editor functionality, per the directive §4.3 — classify **every discovered persisted field**, and make unsupported collections/fields fail closed rather than silently merging as `ours`.

## 2. Findings that triggered code changes

`merged = ours.clone()` meant every un-armed persistent field silently took `ours`. Item 16 enumerated the entire model (Project root, UiState, Sequence, Track, Clip, nested records) against `merge/`. Previously un-covered and now merged fail-closed:

- **Sequence:** `canvas`, `background`, `timebase` (engine scalars).
- **Track:** `hidden`, `paired_track_id`, `track_type`, `group`.
- **Clip:** `clip_type` (was silently Video behavior in rewrites), `keyframe_ids`, `metadata`, `is_merged`, `merged_clip_data`, `source_fps`, `source_duration`, `insertion_in`, `insertion_out`.
- **Root `version`:** monotonic file/schema counter → merged `max()` (documented; cannot regress).

**Adapter write paths reconstructed entities from their owned subset** (`ClipAdapter` rebuilt clip with `clip_type=Video` and reset 9 fields; `SequenceAdapter` rebuilt with `canvas 1920×1080` + `background #000000`; `TrackAdapter` rebuilt with `Video/Video/None`). Fixed: all three `write()` now mutate same-id entities **in place applying only owned fields**; entities absent from state are deletions (collection-complete `read()`/`retain` semantics, unchanged); missing-from-candidate ids are created minimally. Un-owned persistent data survives a candidate save byte-identically.

## 3. Fail-closed resolution routing (HIGH-2)

Track/clip-typed conflicts at the Item-16 paths now return `UnsupportedResolutionScope` (publication refused; refs/working state preserved) instead of falling through to the Phase-2 whole-entity arms, which overwrite merge-derived state elsewhere on the same entity. Sequence paths were already fail-closed; legs unchanged for pre-existing Phase-2 paths.

## 4. The ledger

`PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md` — full field-by-field classification (Project root / Sequence / Track / Clip / nested records / external resources), including explicit preservation of: `assets` (legacy reserved, fail-closed opaque), `markers` (dead legacy map, fail-closed, un-owned), `keyframes` (Item 5 Option 1), `ui.*` (transient, ours-wins; markIn/markOut engine-merged), `show_upload_modal`, `view_timeline` (ours-wins; NOT stripped from canonical identity — snapshot-history safety), Resolution v1 (UnsupportedResolutionScope for new paths — whole-entity arms would clobber merge-derived state).

## 5. Tests

`tests/legacy_fail_closed_test.rs`: divergent canvas / timebase / paired_track_id / clip_type / metadata produce typed conflicts (publication blocked); identical edits merge clean; `version` merges as max(); metadata resolution Theirs → `UnsupportedResolutionScope` refusal.

Measurements at Phase 3 gate: **658 passed / 0 failed** (vcs 427, core 219, format 12); line scan **192 scanned / 181 compliant / 11 warnings (grandfathered; entity.rs at 399 — warning tier) / 0 violations**.

## 6. Known limitations (honest)

1. `entity.rs` is at the warning tier (399 lines, ≤400 hard cap) — not restructured.
2. Ledger-owned Item-16 fail-closed conflicts cannot be **resolved** via the resolution map (refusal is deliberate until a per-conflict entity-impact design is authorized — F-12 policy).
3. `ui.*` persisted non-mark fields ride `merged = ours.clone()` (transient UI content; no user content at stake; canonical identity neutralizes most).
4. `merged_clip_data` presence-merged whole-`Vec` (no deep node merge) — safe default.
5. Explicitly NOT owned by adapters: engine-scope scalars stay engine-owned — disjoint-ownership invariant holds for all 17 adapters.
6. Editor-facing (TypeScript) paths untouched; candidates published by `save_candidate_version` round-trip now losslessly for the fixed adapters.

## 7. Audit + remediation

Independent audit (`PHASE_3_ITEM_16_INDEPENDENT_AUDIT.md`): PASS WITH ADVISORIES, no CRITICAL; HIGH-1 (adapter write reset un-owned fields) and HIGH-2 (track/clip Item-16 conflicts resolved via entity-wide Phase-2 arms) **both remediated this session** with regression tests; MEDIUM ledger corrections (ownership claim, count) applied. Residuals recorded: no resolution arms for Item-16 paths; `entity.rs` warning tier; `ui.*` ours-wins residual. F-15-01 closed by an end-to-end asset-ref `save_candidate_version` test.

## 8. Git state

HEAD `189f806e`; uncommitted; nothing staged, committed, pushed; maintenance docs untracked.
