# Phase 3, Items 6 (Masks & Mattes), 7 (Transitions), 8 (Audio) — Consolidated Independent Audit

**Date:** 2026-11-09 · **Scope:** `MaskAdapter`, `TransitionAdapter`, `AudioAdapter` — ownership, merge, publication gate, deletion closure, legacy preservation, fresh-process reopening, full-suite verification.
**Method:** source inspection + read-only verification commands. No files under `rust/` were modified, formatted, or fixed. No git staging/commit/reset. This is the only file written by the audit.
**Auditor:** independent session (not the implementing session). Implementer ≠ auditor.
**Overall verdict:** **PASS WITH MANDATORY ADVISORIES — two clause-level FAILs (§A3 deletion closure on split/merge/unmerge/ClearAll paths; §A6 fresh-process proof). NOT a clean bill of health. See Findings F-1, F-2, F-3.**

---

## 1. Measured verification evidence (exact numbers, run by this auditor)

### 1.1 Workspace test suite

Command:

```
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format
```

Measured from the full captured log (`phase3_8_test_output.log`):

- **43 test binaries ran; every binary reported `test result: ok.`** — **506 passed, 0 failed, 0 ignored** across all binaries.
- Per-crate: `octavius-core` lib **206** passed; `octavius-format` lib **12** passed; `octavius-vcs` (lib + 29 integration/bins) **288** passed. (206 + 12 + 288 = **506**.)
- Item 7 adapter: `transition_adapter_test.rs` **9/9 passed**; Item 8 adapter: `audio_adapter_test.rs` **10/10 passed**; Item 6: `mask_adapter_test.rs` **8/8**, `mask_merge_test.rs` **6/6**.
- PowerShell note: the run was invoked with `2>&1 | Tee-Object`; cargo prints unused-import **warnings** to stderr and PowerShell's `NativeCommandError` wrapper reports "Exited with code 1". A re-run of the same suite binary with `$LASTEXITCODE` captured returns **0**. The warning set is pre-existing unused imports in source/test files; **0 errors, 0 failing tests**. Nothing was hidden: the log's non-`ok` result lines were empty.

### 1.2 Line limits

Command:

```
python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs
```

Measured output: **148 scanned · 141 compliant (≤320) · 7 warnings (321–400) · 0 violations (>400)**.
Warnings (all pre-existing warning-tier files, unchanged by this audit): `clip_transform.rs` 325, `effect.rs` 344, `mask.rs` 333, `registry.rs` 340, `track.rs` 323, `dag.rs` 382, `merge/mod.rs` 321.
`audio.rs` = **223 lines** (≤320). **The 506/0 and 148/141/7/0 figures in the Item 8 report are exact matches to this auditor's measurements.**

---

## 2. Item-by-item verdict summary

| # | Area (per directive) | Verdict |
|---|---|---|
| A1 | Ownership & capability composition | **PASS** |
| A2 | Cross-adapter merge behavior | **PASS** (production path) + 3 advisories (F-3/F-4/F-5 merged into findings) |
| A3 | Deletion & relationship closure | **FAIL** (F-1) + test-coverage gap (F-2) |
| A4 | Publication-gate validation | **PASS** (with F-9 precision note) |
| A5 | Save/restore lifecycle | **PARTIAL — selective restore does not exist** (F-7); full restore & gate proven |
| A6 | Fresh-process reopening | **FAIL** (advisory; F-6) |
| A7 | Legacy data preservation | **PASS WITH ADVISORIES** (incl. tracked save/restore divergence defect — confirmed pre-existing, not expanded) |
| A8 | Full workspace tests + line limits | **PASS** (exact measured figures, §1.2) |

---

## 3. Verification matrix

| Requirement (directive) | Spec / user directive | Code path inspected | Test / evidence | Result |
|---|---|---|---|---|
| A1.1 10 adapters in canonical factory | §B registry rules | `adapter/mod.rs:63-80` — all 10 registered, `.expect()` panics on duplicate id/path | `*_adapter_test.rs` (6 files, all assert `len()==10`), `adapter_contract_test.rs:155` (DuplicateAdapter/DuplicateSchemaPath) | **PASS** |
| A1.2 Disjoint schema paths (registry-owned) | Single ownership | `adapter/{clip,clip_transform,effect,keyframe,mask,transition,audio,project,...}.rs` — CLIP_SCHEMA does NOT declare fades/volume; PROJECT_SCHEMA (registered subset = 6 paths) does NOT declare `project.transitions`; AUDIO=∅ volume/muted/transition; TRANSITION=∅ mask paths | Runtime disjointness asserted in all 6 adapter registry tests | **PASS** |
| A1.3 `create_core_subsystem_registry()` only canonical factory | One canonical factory | Only `lib.rs:118` and `operations/mod.rs:105` call it; no other `SubsystemRegistry::new()` in production code; no adapter registration anywhere in `octavius-app` | grep sweep across `rust/engine` | **PASS** |
| A1.4 CapabilitySet sanity | Adapters advertise only real caps | All three advertise `CapabilitySet::all()` and implement all 7 methods (read/diff/merge/plan_restore/write/validate/dependencies); Default trait methods return `UnsupportedCapability` (fail-closed) | `traits.rs:118-130`; contract tests | **PASS** (note: `write` unused by production — see F-7) |
| A1.5 Re-exports / lib.rs | adapter mod + lib.rs consistent | `lib.rs:22-28` re-exports all 10; `SubsystemId::{MASK,TRANSITION,AUDIO}` in `adapter/types.rs:18-26`; schema mod wiring `schema/mod.rs` | compile + tests | **PASS** |
| A1.6 since_schema values | deterministic descriptors | mask=2, transition=2, audio=2 | descriptors inspected | **PASS** (value 2 matches sibling Phase 3 descriptors; it documents ordinal schema epoch, not data-age) |
| A1.7 `write_order = 10` for mask/transition/audio | D-boundary contract | `mask.rs:96`, `transition.rs:80`, `audio.rs:100`; ClAdapter/Project/Sequence/Track = 0 | `registry.rs:220-259` stable sort | **PASS** — see F-13 (six adapters now share order-10; A3 crowding noted honestly) |
| A2.1 Independent transition adds merge | keyed-map semantics | `merge/mod.rs:207` → `merge/transitions.rs:13-29` → `merge_keyed_map` (`json_object.rs:147-214`) | `transition_adapter_test.rs::test_independent_transition_adds_merge_cleanly` | **PASS** |
| A2.2 Same-key divergent adds → typed conflict | Fail-closed | same as above: `(None,Some,Some)`, o≠t → `ScalarDivergence`, ours kept | `test_same_key_divergent_transition_adds_conflict` (asserts path `project.transitions.tr-same`) | **PASS** (kind not asserted in the test; code confirmed `ScalarDivergence`) |
| A2.3 delete-vs-modify deterministic + documented | Keep modifier | `merge_keyed_map` lines 180-208: delete-vs-modify → `ModifiedDeleted` + modifier kept; delete-vs-unchanged → key dropped (honored); both-modified divergent → `ScalarDivergence`; ours kept | code + doc comments (`json_object.rs:16-18`, `transitions.rs` header) | **PASS** |
| A2.4 `clip.details.transition` can't overwrite `project.transitions` | disjoint paths | Different paths, different owners (`TransitionAdapter` owns both, same adapter, different paths). No cross-path read/write anywhere | source sweep | **PASS** |
| A2.5 Fades merge as details-bag keys; divergence → typed conflict; clean merge otherwise | details-bag presence | Production: `entity.rs:255` → `merge_details_json` → `merge_json_object` (`(None,Some,Some)` o≠t → `clip.details.fadeInMs` `ScalarDivergence`) | `audio_adapter_test.rs` (production-merge tests, 110-140) | **PASS** |
| A2.6 Audio volume unaffected by AudioAdapter merge | volume owned elsewhere | `AudioAdapter` never reads/writes `clip.details.volume`/`muted` (ClipTransformAdapter owns) | `audio_adapter_test.rs:41-49, 62-65` | **PASS** |
| A2.7 Masks+effects+keyframes+transitions merge interactions; transitions.delete vs clips-merge interplay | fail-closed everywhere | Clip deleted one side + transition referencing it added on other side → `three_way_merge_accumulate` step 9 merges transitions cleanly-in-step, then step 10 `validate_project_relationships` (DanglingTransitionClip, `validation.rs:126-142`) blocks clean publish / converts to `project.relationships` DanglingReference conflict → `CombineResult::Conflict` | code trace (`merge/mod.rs:207-236`); `test_merge_fails_closed_when_adapter_validation_fails` proves gate-fail path is fail-closed; **no end-to-end transition-vs-clip-delete test exists** | **PASS (fail-closed) / F-12: conflict is UNRESOLVABLE via `resolve_merge_conflicts`** (`merge/mod.rs:268-313` — entity_type `project` matches no resolution arm; `validate_project_relationships` re-fails). No silent edit loss; but no in-app exit either |
| A3.1 Clip deletion cascades transitions in `delete_clips_linked` | TS delete contract | `reducer/clips.rs:8-21` → `remove_clip_everywhere:222-233` (inline sweep) | sources inspected; no dedicated test | **PASS (code) / test gap F-2** |
| A3.2 `RemoveTrack` cascades transitions | this Item | `reducer/reduce.rs:20-33` — `cascade_transitions_delete` at :29 (and keyframes at :28) | **no transition-cascade test anywhere** | **PARTIAL — code present, untested (F-2)** |
| A3.3 `overwrite_clip` cascades transitions | this Item | `timeline_ops.rs:189-204` — `cascade_transitions_delete` at :195 + keyframes at :203 | only *keyframe* cascade is tested (`keyframe_cascade_tests.rs:83`); transition arm untested | **PARTIAL — code present, untested (F-2)** |
| A3.4 `unmerge_clip` cascades transitions | claimed by item/user | `reducer/clips.rs:23-66` removes merged clip, inserts new-id children; **no transition or keyframe cascade** | source | **FAIL (F-1 HIGH)** |
| A3.5 `ripple_delete` cascades transitions | reducer contract | `ripple_delete/planner.rs:236-247` → `ripple_delete/transitions.rs:9-113` (removes deleted-endpoint transitions, clamps surviving durations); removes KF tracks at `planner.rs:518-544` | `ripple_delete/tests.rs:504-600` (2 transition tests) | **PASS** |
| A3.6 `split_clip`/`merge_clips` — clips-die paths cascading transitions | "everywhere a clip can die" | `split_clip` (`clips.rs:309-389`): original clip REMOVED, two new-id clips inserted; keyframes partitioned correctly, **transitions NOT handled → dangle**; `merge_clips` (`clips.rs:392-506`): two adjacent clips removed, new-id merged clip inserted; **no keyframe or transition cascade → dangle** (adjacency precondition `clips.rs:409` means merged clips are exactlyBETWEEN-transition candidates) | source | **FAIL (F-1 HIGH)** |
| A3.7 `relationships/validation.rs` DanglingTransitionClip at gate | I4 | `validation.rs:27-28, 126-142`; runs FIRST in `validate_publication_gate` (`operations/mod.rs:102-117`) | code trace; gate blocks save with Error | **PASS** |
| A3.8 Clip deleted in merge-publication candidate judged fairly (A2 soundness) | Item 5 A2 (closed earlier) | Keyframes cascade tested (`keyframe_cascade_tests.rs`); merge side of clip-delete vs KF/transition edits yields blocking conflicts (§A2.7) | tests cited | **PASS (soundness check only, not re-audited)** |
| A3.9 ClearAll clip-sweep cascades | reducer contract | `reducer/reduce.rs:124-138` clears clips/tracks/sequences/**transitions**/markers — **but NOT `keyframes_by_clip`** → orphans keyframe tracks on every cleared project | source | **FAIL (F-1, same finding, Item 5-adjacent clause)** |
| A4.1 `validate_publication_gate` = relationships → adapter validation; Error/Fatal blocks save/merge/restore | §10.1, §10.8 | `operations/mod.rs:102-117`; order correct: relationship closure first (fail-fast), then `create_core_subsystem_registry().validate_all()`; called by `save_version` (`save.rs:36`) and `save_merge_commit` (`combine.rs:151`) | `merge_publication_validation_test.rs:132-184` (HEAD+refs-manifest unchanged, 0 transactions) and `:234-314` (**byte-identical** `.octavius-vcs` tree + working `.octavius` file after rejected merge) | **PASS** — the byte-identity test is the strongest publication evidence in the suite |
| A4.2 Representative rule-by-rule across the three adapters | gate-participating rules | Audio: `AUDIO_FADE_{IN,OUT}_INVALID`(E) → gate err test `audio_adapter_test.rs:73-78`; exceeds-duration/overlap (W) → gate ok `:85-99`; Transition: `TRANSITION_DURATION_INVALID`(E) → gate err test `:184-190`; Mask: `MASK_FEATHER_OUT_OF_RANGE`(E) → gate err `mask_adapter_test.rs:142-148`; valid → gate ok `:114-119` | tests | **PASS** (not every code is individually gate-tested; the gate calls the same `validate()` so Error⇒block holds by construction) |
| A4.3 Candidate-project rule proof | byte-identical failure | `save_candidate_version` failure tests (mask/transition/audio): assert Err + `head_commit_id == None` + active project unchanged | `audio_adapter_test.rs:159-172`, `transition_adapter_test.rs:168-180`, `mask_adapter_test.rs:124-137`, `lifecycle_rejection_test.rs`, `keyframe_adapter_test.rs:99-118`, `effect_adapter_test.rs:152-173`, `clip_transform_adapter_test.rs:101-121` | **PASS with F-9 precision**: these tests exercise `write_candidate`'s **post-write adapter validation** (`AdapterError::InvariantViolation`, `registry.rs:249-256`) — the candidate is discarded *before* `save_version`/the gate is reached. They prove "no publish + active project untouched (borrowed immutably) + HEAD unwritten". The **gate itself** is exercised directly by `merge_publication_validation_test.rs` (relationships→adapter, byte-identical failure) and by the `validate_publication_gate` assertions in adapter tests. Fail-closed behavior is genuinely proven; the specific label "gate" on the rollback tests is imprecise |
| A5.1 Save → branch → merge → restore → verify, transitions/fades/masks survive | E2E | `user_journey_e2e.rs`, `e2e_lifecycle_test.rs`, `e2e_lifecycle_test.rs:263` (fresh-process step) — **zero** transition/fade/mask entities or assertions anywhere; only clip/track/merge flow is E2E'd | grep across `tests/`: no `transition|fade|mask|audio` in E2E files | **FAIL (coverage gap, honestly declared absent — F-6)** |
| A5.2 Transitions/fades survive **selective restore** (`plan_restore` path) | typed restore plan | `plan_restore` exists and is unit-tested (`transition_adapter_test.rs:192-215`, `audio_adapter_test.rs:176-195`) — **but no production code consumes it** (`grep` across `operations/` & `rust/engine`: zero call sites outside tests). Selective restore does not exist. `Adapter::write()` *cannot remove* entities (transition/masks: insert/update only; audio: null-tombstone removal only) so even a wired restore could not delete anything | source sweep | **FAIL — UNVERIFIABLE/ABSENT (F-7)** |
| A5.3 Full restore (`restore_version`) | full snapshot decode | `history.rs:15-44` decodes snapshot and returns it; `create_new_version=true` re-saves through the gate; working file written but never read back by restore | code | **PASS (trivially — snapshot bytes are authoritative) BUT untested for these entities (F-6)** |
| A5.4 Transitions/fades survive branch/merge byte-level | Items 6-8 claims | no test exists asserting fades/transitions through save→branch→merge→restore round trip with content equality | `three_representation_test.rs`, `canonical_envelope_v2_test.rs` have no transition/fade/mask content | **FAIL (F-6, advisory)** |
| A6.1 Fresh-process reopen proof (A4-style for keyframes) | A4 precedent (`keyframe_adapter_test.rs:222-250` — sha256 of `keyframes_by_clip` + legacy `project.keyframes` via subprocess worker) | **No equivalent test exists for transitions or fades/masks** (grep `fresh process` across tests: only keyframes + crash tests) | absence | **FAIL** — recorded explicitly per directive item 6 |
| A6.2 Crash/subprocess reopen tests cover transitions | durability | `subprocess_crash*`, `crash_recovery_test.rs`, `canonical_envelope_v2_test.rs:219` — no transition/fade content | absence | included in F-6 |
| A7.1 `project.keyframes` legacy map, Option 1 deferred migration | spec-preserved verbatim | no Item 6/7/8 code touches it; `merge/mod.rs:214` presence-merge unchanged; `KeyframeAdapter` Item 5 path only | grep | **PASS** |
| A7.2 `clip.details.transition` residue read verbatim; presence-merge; no hijack | legacy additive | Production: passes through `merge_json_object` in `merge_clip_fields` (delete-vs-unchanged honored; delete-vs-modify → ModifiedDeleted conflict) ✔; adapter-level merge: **divergent from production semantics** (F-3); `TransitionAdapter::read` surfaces it as `legacy_clip_transitions`; `write()` null-tombstones it; `plan_restore` ignores it (transitions only) — harmless residue of restore scope, noted | code | **PASS (production path) / adapter path FAIL (F-3)** |
| A7.3 Nested `details.audio.fadeInMs` residue preserved; one-sided merge fine; no ownership hijack | directive item 7 | Flat keys now declarated (`clip_schema.rs:131,147`); nothing reads nested shape; nested residue is just an unowned details-bag key → merged by presence rule, one-sided additions survive | `tests/merge/entity_merge.rs:8-32` — theirs adds `details.audio.fadeInMs:500`, ours edits volume → Clean merge, both survive | **PASS** (report said "two merge tests" — only **one** such test exists; trivial inaccuracy, F-11) |
| A7.4 Save-time `<project_id>.octavius` vs restore divergence (tracked defect) | record, do not expand | Confirmed live: `save_version` writes the working file only when it exists (`save.rs:130-134`); `restore_version` never reads it (`history.rs:34-41`); `load_active_project` reads the working file only when there is no HEAD commit (`lib.rs:78-96`); A rejected merge leaves the working file untouched (proven byte-identical in `merge_publication_validation_test.rs:262-300`) | code | **PASS — defect confirmed pre-existing, tracked (PHASE_3_ITEM_8 report §7.4 / INDEX §4.4); per directive NOT expanded/fixed here** |
| A8.1 Exact test counts | directive item 8 | see §1.1 | measured | **PASS (506/0; vcs 288 / core 206 / format 12)** |
| A8.2 Line limits; audio.rs ≤320; 0 >400 | §20.2 | see §1.2 | measured | **PASS (148/141/7/0; audio.rs 223)** |
| A8.3 Claims comparison | implementing reports | see §6 below | — | **OVERSTATED: F-2, F-9; otherwise accurate** |

---

## 4. Findings

### F-1 — HIGH — Clip-destructive reducer paths leave transitions/keyframes dangling; project becomes unsavable (fail-closed at the gate, but with no in-app repair)

**This contradicts the user directive's claim that "clip deletion cascades transitions everywhere a clip can die (`delete_clips_linked`, `unmerge_clip`, `RemoveTrack`, `timeline_ops::overwrite_clip`, `ripple_delete`)".**

Evidence (rotation by clip-removal site; all sites found by grep, no others exist):

| Site | File:line | Transitions cascading? | Keyframes cascading? |
|---|---|---|---|
| `overwrite_clip` | `timeline_ops.rs:195`, `:203` | yes (`cascade_transitions_delete`) | yes (`cascade_keyframes_by_clip_delete`) |
| `delete_clips_linked` → `remove_clip_everywhere` | `reducer/clips.rs:16-17`, `:222-233` | yes (inline sweep — duplicate implementation, F-11) | yes (`clips.rs:16`) |
| `RemoveTrack` | `reducer/reduce.rs:24-29` | yes (`:29`) | yes (`:28`) |
| `ripple_delete` | `ripple_delete/planner.rs:236-247`, `:518-544` | yes (`ripple_delete/transitions.rs` removes endpoint-dead transitions, clamps survivors) | yes (`:518-521`) |
| **`split_clip`** | `reducer/clips.rs:333-390` | **NO** — original clip removed, two new-id halves inserted; **any transition touching the original now dangles** | yes (partitioned correctly, `:370-379`) |
| **`merge_clips`** | `reducer/clips.rs:481-505` | **NO** — both adjacent clips removed (`:481-482`), new-id merged clip inserted; **BETWEEN-transitions dangle** | **NO** — two keyframe tracks orphaned |
| **`unmerge_clip`** | `reducer/clips.rs:56-64` | **NO** — merged clip removed, new-id children inserted | **NO** — keyframe tracks orphaned |
| **`ClearAll`** | `reducer/reduce.rs:124-138` | yes (`:128`) | **NO** — `keyframes_by_clip` never cleared → orphans all tracks |

Failure behavior (why this is not silent corruption, and why it still fails the directive): the editor command produces an in-memory project that violates I4; the next `save_version`/`save_merge_commit`/`save_candidate_version` fails closed at `validate_publication_gate` (`operations/mod.rs:102-117`) with `DanglingTransitionClip` / `DanglingKeyframeClip` (`relationships/validation.rs:27-41,118-142`). For `merge_clips`,
`first.display.to == second.display.from` (adjacency precondition, `clips.rs:409-410`) is exactly the BETWEEN-transition case, so merging two transition-joined adjacent clips — the canonical "merge the cut" action — makes the project unsavable with no gate-satisfying resolution.

**No test anywhere exercises split_clip/merge_clips/unmerge_clip/ClearAll against transitions (or, for the latter two, keyframes).** Required remediation (owner: Item 7/Item 5 reducer authors; NOT done by this audit): cascade-delete or retarget dependent transitions in `split_clip`, `merge_clips`, `unmerge_clip`, `ClearAll`; add reducer regression tests for each site.

### F-2 — MEDIUM — The two cascade sites Item 7 *did* add (RemoveTrack, overwrite_clip) have zero transition-cascade tests

`test_remove_track_cascades_keyframes_for_all_clips_on_track` covers only keyframes (`reducer/tests/keyframe_cascade_tests.rs:70-80`); `test_overwrite_clip_cascade_deletes_dependent_tracks` covers only keyframes (`:83-93`); `reducer/tests/transition_tests.rs` has no cascade case; no `remove_clip_everywhere`-level transition test exists either. The Item 7 report's "two gaps were closed this release… deletion cascades" is under-evidenced: code is correct on read, coverage is absent — and F-1 shows the closure is incomplete even so.

### F-3 — MEDIUM — Adapter-level merge of legacy `clip.details.transition` loses one-sided deletes and modifies-without-conflict (divergent from the production path and from `merge_json_object`)

`adapter/transition.rs:115-148` implements its own inline presence match instead of routing through the shared helper its doc comment promises ("presence-merge followed by generic detail merge" — line 11). Consequences, both beyond the production path but real in the contract path (`SubsystemRegistry::merge`):

- `(Some(b), None, Some(t))` — ours deleted residue, **theirs unchanged**: arm `(_, None, Some(v))` at **:135** re-inserts `t`. A one-sided delete is silently discarded.
- `(Some(b), None, Some(t))` with `t != b` — ours deleted, **theirs modified**: same arm re-inserts `t` **with no conflict pushed** (delete-vs-modify silently allowed; `merge_json_object` would emit `ModifiedDeleted` at modifier-kept).
- `(Some(b), Some(o), None)` — theirs deleted, ours modified: arm `(_, Some(v), None)` at **:134** keeps `o` silently.
- `(Some(b), Some(o), None)` with `o == b` — theirs deleted, ours unchanged: same arm keeps `o`; the delete is silently lost.

The production path (`three_way_merge` → `merge_details_json` → `merge_json_object`) honors delete-vs-unchanged (`(Some(bv), None, Some(tv)) if bv == tv => {}`) and raises `ModifiedDeleted` for delete-vs-modify — so `opaque_fail_closed`-style semantics hold there. The adapter-level merge is contract/test-only machinery (`registry.merge` has no production callers), but it is public API and its semantics now disagree with both its own documentation and the helper it duplicates. Fix: route the legacy merge through `merge_json_object` like the production path.

### F-4 — MEDIUM — Adapter-level `MaskAdapter::merge` has an OURS-preference fallthrough (silent divergence acceptance)

`adapter/mask.rs:179-182` — the catch-all arm for any `(bb, oo, tt)` tuple that is not all-`Some` does `one(oo, tt)` = `oo.or(tt)` with **no conflict**, e.g.:

- `(Some(bb), None, Some(tt))` where `tt == bb` (ours deleted the clip's mask state, theirs unchanged) → keeps `tt`: **ours' delete silently lost**.
- `(bb=None, Some(oo), Some(tt))` with `oo != tt` (both branches independently added same-clip-id mask content — crafted/colliding adds only) → keeps `oo`: **divergent both-adds silently accepted** exactly where every sibling merger raises `ScalarDivergence`.

Again, production path (`merge_json_object` special case → `merge_mask_bag`) is correct (one-side delete honored at `json_object.rs:81-84`; delete-vs-modify → `ModifiedDeleted` at :84-89; both-adds → conflict at :70-78); this is the same dual-implementation divergence as F-3.

### F-5 — LOW — `merge_transitions` silently drops transitions that fail to parse instead of conflicting

`merge/transitions.rs:28` — `serde_json::from_value::<Transition>(v).ok()` inside `filter_map` deletes a merged transition whose value fails to deserialize, **without any conflict or error**. Unreachable in normal flow (values originate from serialized `Transition`s) but it is a fail-open shape in the "must never silently discard conflicting data" layer. Should emit a typed conflict (e.g. `ScalarDivergence`/`MalformedProject`-class) and keep the value verbatim.

### F-6 — HIGH (advisory-flagged FAIL per directive item 6) — No fresh-process reopen / byte-identical proof for transitions or fades; no E2E save→merge→restore→reopen coverage for the three adapters' entities

- Only **keyframes** have the A4-style subprocess reopen test (`keyframe_adapter_test.rs:215-250`, sha256 of `keyframes_by_clip` + legacy `project.keyframes` compared after reopening in a fresh process).
- **No** test re-opens a repo in a fresh process and asserts byte-identity (or even content-equality) of `project.transitions`, `clip.details.fadeInMs/fadeOutMs`, or mask state.
- `user_journey_e2e.rs`, `e2e_lifecycle_test.rs`, `three_representation_test.rs`, `canonical_envelope_v2_test.rs` contain **zero** transition/fade/mask entities. All Item 7/8 testing is: adapter contract + merge-unit + gate tests against in-memory fixtures.
- Consequence: fades/transitions are *carried* by snapshot bytes (full restore can't corrupt them) but **nothing proves it**, and selective restore can't remove them even if implemented (F-7). The Item 7 and Item 8 implementation reports both disclose this; directive item 6 requires removing showcase of it as "passed" — it is **not passed**.

### F-7 — MEDIUM — `plan_restore` is dead production machinery; "selective restore" does not exist; identifier removals are unimplementable through `Adapter::write`

- `plan_restore` has **zero call sites in production code** (grep over `operations/`, `lib.rs`, `octavius-app`); it exists only for adapter contract tests.
- `restore_version` restores whole snapshots (`history.rs`), never adapter plans.
- Adapter `write()` cannot remove entities: `TransitionAdapter::write` (`transition.rs:172-193`) inserts/overwrites only (no remove arm); `MaskAdapter::write` (`mask.rs:220-247`) insert/overwrite only; `AudioAdapter::write` removes only on null tombstone (`audio.rs:184-188`, fades-only). Plans *report* `EntityRemoved` (transition `transition.rs:164-167`; audio has no `EntityRemoved` at all; masks `mask.rs:212-216`) but **nothing applies them**.
- Verdict on directive item 5 "transitions/fades survive **selective restore** (`plan_restore` path)": **unverifiable — no such path exists.** Full restore: likely sound (snapshot decode), untested for these entities (F-6). Do not mark either as passed.

### F-8 — LOW — Item 7 report claims "16 rules" and "two merge tests use details[\"audio\"]"; measured evidence is thinner

`transition_adapter_test.rs` exercises 7 validation codes + fixture-clean; `entity_merge.rs` is the only `details["audio"]` merge test (1 file, not "two tests"). Cosmetic, but reports are the acceptance record.

### F-9 — LOW — "candidate rollback" tests do not fire the publication gate; the gate is proven by different tests

`test_candidate_rollback_*` (mask/transition/audio/keyframe/effect/clip-transform) assert Err + `head_commit_id == None` + active project untouched; the failure that fires is `write_candidate`'s internal post-write validation (`registry.rs:249-256` → `AdapterError::InvariantViolation`). The **publication gate itself** is directly proven by: `validate_publication_gate` assertions in `test_validation_rules_gate_behavior` / `test_gate_blocks_invalid_transition` / `test_publication_gate_rejects_invalid_mask`, and at merge-commit scope by `merge_publication_validation_test.rs:132-314` (relationships→adapter order; HEAD/refs-manifest byte-identical; **byte-identical whole-tree** after rejection). Fail-closed is proven everywhere it matters — but let the record say which test proves which gate.

### F-10 — LOW — `merge_transitions` does document & keyed-map path is otherwise solid; transition reducer clamp paths are tested (`state_tests.rs:893-918`, `trim_tests.rs`); ClipTransformAdapter volume/muted ownership confirmed; EffectMaskScope confirmed NOT touched by Item 6 (no `effectMasks` references anywhere in src except deferral notes; `effect.rs` untouched and its opaque params merge untouched)

Recorded to close directive items 2/6 honestly: deferral kept.

### F-11 — LOW — Duplicated transition-sweep implementations; trivial report drift

`remove_clip_everywhere` inline-implements `cascade_transitions_delete`'s rule (`clips.rs:222-233`) rather than calling the shared helper; `ClearAll` (`reduce.rs:128`) clears transitions but (F-1 says) not keyframes — asymmetric sweep styles across sites. Apart from this: line counts, file lists and claims in PHASE_3_ITEM_6/7/8 reports check out against source (see §6), with F-8/F-9 as exceptions.

### F-12 — MEDIUM — Clip-delete vs concurrent transition-add merge yields a **permanent, unresolvable** conflict; relationships re-validation defeats resolutions

Scenario: branch A deletes clip C (reducer cascade drops A's dependent transitions); branch B, still seeing C, adds transition T referencing C. Merge: clips merge per presence (delete honored), transitions keep T ((None,Some,None) arm), `project.relationships` step-10 fails → `DanglingReference` conflict (`merge/mod.rs:224-236`) → `CombineResult::Conflict`. If the user supplies resolutions (`resolve_merge_conflicts`, `merge/mod.rs:248-323`): the DanglingReference conflict has `entity_type = "project"` → **no arm matches** → nothing applied → `validate_project_relationships` re-fails → `ResolutionError::IllegalResolution` → `CombineResult::Conflict` again. There is no user-reachable way to publish. Fail-closed ✔, silently lossless ✔, but **unresolvable** — an app-level exit (e.g. resolution arm that deletes the orphaned transition, or an Integrity-repair path) is missing. Same class: clip ModifiedDeleted conflicts naming clips keep working via `track`/`clip` arms ✔.

### F-13 — LOW — Six adapters now share `write_order = 10`; intra-tier order is caller-controlled (A3 impact)

Order-10 tier: `clip-transform`, `effect`, `keyframe`, `mask`, `transition`, `audio`. `write_candidate` stable-sorts by (order, caller index), so within the tier the **caller's mutation vector order** decides everything (`registry.rs:229-243`). Today every order-10 adapter depends on nothing in the tier (all depend on order-0 clips or nothing), so this is safe; but the A3 design debt is now six adapters deep — any future order-10 adapter that must follow another order-10 adapter would silently get caller order, not adapter-declared order. A3 remains OPEN; this Item trio makes it materially more crowded. Recommend A3 (they called it A3 already) be scheduled before the next adapter lands.

### F-14 — LOW — Lens on `AudioAdapter`/`MaskAdapter` lenient coercions (fail-open shapes, practically unreachable)

- `mask.rs:241` — `clip.rotoscope_matte_version`: `x.as_u64().or_else(f64 → as u64)` — a JSON float `2.9` truncates to `2` silently; negative float saturates to `0` silently (which then trips `ROTOSCOPE_MATTE_VERSION_ZERO` at the gate — blocked, after silent coercion).
- `mask.rs:322-328` `string_or_none` — non-string scalars for `rotoscope_*` fields are silently dropped to `None` during `write()` (provenance pointers nulled without any validation complaint).
- `audio.rs:186` — `v.is_null()` tombstone removal is fine; `mask.rs` has no tombstones (F-7 family).

None of these can be reached through honest adapter usage (values flow from `read()`/`serde` round trip), but they are fail-open lenient coercions in the "no silent repair" layer; they should error (`MalformedProject`/`InvalidReference`) like `audio.rs` does for missing clips.

---

## 5. What could NOT be verified, and why

1. **Fresh-process byte-identity of transitions/fades/masks across save→reopen** — no such test exists (F-6). Cannot be un-manufactured by this audit; would require implementing a subprocess worker + sha256 assertions.
2. **Selective restore via `plan_restore`** — no production entry point exists; adapter plans are unit tests only (F-7). Directive item 5's selective-restore clause answered: absent.
3. **Unmerge/split/merge/ClearAll behaviour in the real editor** — verified by source only; the reducer is not exercised by any test for these commands vs transitions/keyframes (F-1). I did not run a GUI session.
4. **Whether EffectAdapter's deferred `EffectMaskScope` is semantically correct as deferred** — out of Item 6 scope by directive; verified only that Item 6 did not touch `effect.rs` or `effectMasks`.
5. **`combine_branches` uses `find_merge_base().unwrap_or_else(our_head)` (R4, legacy)** — pre-existing, known, unmodified by Items 6/7/8; recorded as cross-cutting context, not re-audited.
6. **`<project_id>.octavius` vs native store divergence beyond the tracked defect** — the user-visible 3-way divergence (HEAD snapshot / working file / native store) is mapped, the specific tracked defect confirmed; any app-level repair strategy is out of scope.
7. **Per-adapter merge in `SubsystemRegistry::merge` reachability** — confirmed unused by production today; if a future caller uses it, F-3/F-4 become production bugs. Flagged, not fixed.
8. **No full-repo git diff isolation of Item 6/7/8 changes** — the working tree holds all uncommitted Phase 3 work (HEAD `189f806e` unchanged, 55 entries). Claims were verified against current source vs the reports, not against a historical Item-boundary diff.

---

## 6. Comparative assessment vs the implementing session's claims

| Claim (source) | Measured by this audit | Verdict |
|---|---|---|
| Item 6 report: 487/487 green (Item 6 boundary) | not re-runnable at that boundary; current suite 506/0 green | consistent |
| Item 7 report: 496/496 green | plausible at boundary; current 506/0 | consistent |
| Item 8 report: **506 passed / 0 failed; vcs 288 / core 206 / format 12** | measured: **506 passed / 0 failed; 43 binaries all ok; 288/206/12** | **EXACT** |
| Item 8 report: **148 scanned / 141 compliant / 7 warnings / 0 violations** | measured: **148/141/7/0** (list matches: mask.rs 333, effect.rs 344, registry.rs 340, track.rs 323, merge/mod.rs 321, clip_transform.rs 325, dag.rs 382) | **EXACT** |
| `audio.rs` 223 lines | checker shows 223 | **EXACT** |
| Item 7 report: `opaque_fail_closed.rs` updated to `project.transitions.tr-diverge` / `ScalarDivergence` | file confirms; assertion strength preserved (still requires the typed conflict; more specific path); semantic change matches Item 7's presence-merge redesign; **not a weakened gate** | **ACCURATE** |
| Item 7 report: RemoveTrack & overwrite_clip transitions cascades "closed this release" | code present (`reduce.rs:29`, `timeline_ops.rs:195`) but **zero tests**; and **unmerge_clip / split_clip / merge_clips / ClearAll remain uncovered and actually broken** (F-1) | **OVERSTATED** (closure incomplete; no coverage) |
| Item 7 report: transitions "atomic deletion cascade everywhere a clip can die" (user directive) | **false for 4 of 8 clip-removal sites** (F-1) | **OVERSTATED — directive claim does not hold** |
| Item 8 report: stale `clip.schema` declarations corrected to flat paths | verified: `clip_schema.rs:131,147` flat, `since_schema:1`; writers all flat (TS UI, native `audio_ops.rs`); nothing consumes nested `details.audio.*` | **ACCURATE** |
| Item 8 report: "two merge tests using `details[\"audio\"]`" | only one such test exists (`entity_merge.rs`) | **OVERSTATED (trivial)** |
| Item 8 report: channel/routing/pan/stereo not in project model | verified absent across `model.rs`, plugins, TS DTOs; pan exists only as an audio **effect parameter** (EffectAdapter opaque params) and UI panel state — no routing/channel/stereo-bus persistence anywhere | **ACCURATE** (with recorded nuance) |
| Item 6 report: EffectMaskScope deferred; EffectAdapter not touched by Item 6 | confirmed: no `effectMasks` references outside deferral notes; `effect.rs` contains no mask logic | **ACCURATE** |
| Item 6 report: registry-count assertions pinned 8→9→10 | all 6 adapter test files now assert `==10` everywhere they exist; no stale 7/8/9 assertions remain | **ACCURATE** |
| Item 6/7/8 reports: A3 remains open, write_order=10 | all three register at 10; 6 adapters share tier (F-13) | **ACCURATE (and now more crowded)** |
| Item 7/8 reports: "E2E/fresh-process not separately verified — deferred to consolidated audit" | honest self-disclosure; auditor confirms absence (F-6) | **HONEST but leaves the directive item 6 FAIL standing** |
| Item 8 report: save-time `.octavius` vs restore divergence is a pre-existing tracked defect, not expanded | confirmed live in `save.rs:131-134` vs `history.rs:34-41`; **NOT re-audited, NOT fixed** | **ACCURATE** |
| Item reports: file lists for Item 8 (`audio.rs`, `audio_schema.rs`, tests, re-exports) | all real files, contents match description (`audio_schema.rs` 52 lines vs "~40"; test file 215 vs "~150") | **ACCURATE (line estimates loose)** |
| Item reports: publication gate byte-identical after rejected save/merge | `merge_publication_validation_test.rs` proves whole-tree byte-identity + working file + HEAD + refs manifest | **ACCURATE and strong** |

---

## 7. Consolidated verdict and mandatory remediation

**Verdict: PASS WITH MANDATORY ADVISORIES. Item 3 (deletion closure) FAIL. Item 6 (fresh-process proof) FAIL. Do not accept these items as independently audited-clean.**

Fail-closed core is genuinely intact: the publication gate blocks all identified invalid states before bytes hit disk (whole-tree byte-identical after rejection), ownership is single and disjoint in the registry, the canonical factory is unique, merges fail closed on divergence, and the implementing session accurately recorded its own E2E gaps. The defects are concentrated exactly where the directive predicted: the clip-lifecycle deletion paths and the (missing) end-to-end/fresh-process evidence.

**Mandatory before acceptance:**

1. **F-1** — cascade or retarget transitions in `split_clip`, `merge_clips`, `unmerge_clip`, `ClearAll` (and add keyframes handling where absent); regression tests per site. *(reducer-layer fix; this audit changes nothing)*
2. **F-2** — add transition-cascade tests for `RemoveTrack`, `overwrite_clip`, `remove_clip_everywhere`.
3. **F-6** — add subprocess fresh-process sha256/content proofs for `project.transitions`, fades, and mask state; add at least one save→branch→merge→restore→reopen E2E asserting fades/transitions presence and content.
4. **F-3/F-4** — route the adapter-level legacy/mask merge fallthroughs through `merge_json_object` (or delete the divergent duplicate merge) so contract-path semantics match the production path.
5. **F-12** — decide and implement the resolution arm for project-scope `DanglingReference` (orphaned-transition) conflicts, or document the dead-end explicitly in user-facing combine UX; at minimum remove the impossibility.
6. **F-5/F-14** — fail-open shapes → typed errors.
7. **F-13** — close A3 before the 11th adapter lands; restate the order-10 tier documentation.
8. Re-run this audit's §1 commands after remediation; expect line counts to move; require 0 violations and 506 → n+new tests, 0 failing.

**Suggested checklist flip (not applied by this audit):** mark Items 6/7/8 as "implemented, independently audited — FAIL with mandatory findings F-1..F-6" — do NOT mark accepted.

*This audit changed no source files, staged nothing, and deleted nothing. Git HEAD remains `189f806e`.*
