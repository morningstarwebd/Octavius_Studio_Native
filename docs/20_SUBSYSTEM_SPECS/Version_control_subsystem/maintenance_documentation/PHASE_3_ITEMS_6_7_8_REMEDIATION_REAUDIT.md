# Phase 3, Items 6/7/8 — Independent Re-Audit of the F-1..F-6 / F-14 Remediation

**Date:** 2026-11-09 · **Scope:** the claimed remediation of F-1, F-2, F-3, F-4, F-5, F-6, F-14 from `PHASE_3_ITEMS_6_7_8_CONSOLIDATED_INDEPENDENT_AUDIT.md`. F-7..F-11, F-12, F-13 are out of scope except for regression/"remains open" confirmation.
**Method:** independent source inspection + measurement runs. No `rust/` file was modified; no git operations were performed. This is the only file written by this re-audit.
**Re-auditor:** independent session (not the implementing session). Implementer ≠ auditor.

---

## 1. Measured verification evidence (exact numbers, run by this re-auditor)

### 1.1 Workspace test suite

```
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format
```

- **44 test binaries, every binary reports `test result: ok.` — 526 passed / 0 failed / 0 ignored** (exit code 0 captured from `$LASTEXITCODE`; the run was also captured to a log and re-counted: every `test result:` line is `ok`).
- Per-crate attribution: **octavius-core lib 219** (was 206 → +13), **octavius-format lib 12**, **octavius-vcs lib 14 + all integration binaries 281 → 295** (was 288 → +7). (219 + 12 + 295 = 526.)
  - +13 core = 10 integration tests (`reducer/tests/transition_retarget_tests.rs`) + 3 unit tests (`reducer/transition_retarget.rs`).
  - +7 vcs = `durability_item68_test.rs` 4 + `transition_adapter_test.rs::test_legacy_merge_honors_one_sided_delete_and_delete_vs_modify` 1 + `mask_adapter_test.rs` 2 (`test_mask_merge_honors_one_sided_delete_and_conflicts_on_divergent_adds`, `test_write_rejects_malformed_rotoscope_shapes`).
  - Failures: **none**. The only lines matching `FAILED|error[|failures:` in the log are benign (`0 failed` substrings and two test names containing "failed").
  - PowerShell note: run via `> log 2>&1`; exit code reported through `$LASTEXITCODE` = 0. No failures hidden by the `Tee`/stderr wrapper behavior described in the original audit.

### 1.2 Line limits

```
python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs
```

- **150 scanned · 143 compliant · 7 warnings · 0 violations** — exact match to the implementer's claim.
- Warnings (unchanged set): `clip_transform.rs` 325, `effect.rs` 344, **`mask.rs` 323**, `registry.rs` 340, `track.rs` 323, `dag.rs` 382, `merge/mod.rs` 323. → `mask.rs` remains in the **warning tier** (>320, ≤400), as claimed; it went 333→323 but did not return to compliant.
- New files: `adapter/mask_write.rs` **67 lines** (≤320, compliant); `durability_item68_test.rs` **201** (compliant); `reducer/transition_retarget.rs` 187 (not scanned by this script — it lives in `octavius-core`; counted by reading: ≤320).

### 1.3 Git state

- `git rev-parse HEAD` = **`189f806e36f6b8b1659f32c3699ac0224753dc97`** — unchanged.
- **Nothing staged** (`git diff --cached --name-only` empty). The working tree holds exactly the pre-existing Phase 3 uncommitted set; this re-audit added no modified/untracked paths inside `rust/`.
- No `git` staging/commit/reset operations were performed by this re-audit.

### 1.4 Ownership / registry regression check

- `adapter/mod.rs::create_core_subsystem_registry()` still registers **10 adapters** (Project, Sequence, Track, Clip, ClipTransform, Effect, Keyframe, Mask, Transition, Audio). All six Item 6/7/8 adapter test files assert `adapters().len() == 10` — all pass.
- `audio.rs` = **223 lines**, identical to the original audit's measurement → the audio adapter was not touched by the remediation.
- `write_order == 10` tier still contains **six** adapters (clip-transform, effect, keyframe, mask, transition, audio); clip/project/sequence/track remain at 0. **F-13 remains open and untouched** (see §6).
- No new schema-path ownership overlap introduced (remediation touches reducer + merge helpers + adapter internals; the adapter-contract and registry disjointness tests pass as part of the 526).

---

## 2. Per-finding verdicts

| Finding | Sev | Verdict | One-line evidence |
|---|---|---|---|
| **F-1** | HIGH | **PASS** | All four clip-die sites now plan before mutation and reject on ambiguity atomically; transitions re-pointed/deleted per boundary presence; merge unions keyframe bags with shift, unmerge partitions back; split partition intact; ClearAll clears `keyframes_by_clip`; regression tests green. |
| **F-2** | MEDIUM | **PASS** | `transition_retarget_tests.rs` (10 tests) covers split/merge/unmerge/delete/RemoveTrack/overwrite/ClearAll + merge keyframe union + unmerge round-trip + identity preservation; `remove_clip_everywhere` now covered via `test_delete_clip_cascades_transition`; 3 unit tests (incl. forced-ambiguity rejection) green. |
| **F-3** | MEDIUM | **PASS** | `adapter/transition.rs:128-135` routes the legacy `clip.details.transition` merge through `merge_keyed_map`; new test proves clean path (one-sided delete honored) and conflict path (`ModifiedDeleted`, modifier kept). |
| **F-4** | MEDIUM | **PASS** | The `_ => one(oo, tt)` fallthrough arm is **gone**; every tuple normalized through empty default bags + `merge_mask_bag`/`merge_mask_asset_bag`/`merge_json_object`; all-empty merged clips dropped; divergent both-add conflicts; tests assert both. |
| **F-5** | LOW | **PASS** | `merge/transitions.rs:31-45` parse-failure arm pushes a typed `ScalarDivergence` conflict — no value is dropped silently. The arm is **unreachable from typed inputs** (verified, see §5.3) — the fix is fail-closed belt-and-braces, correctly disclosed by the implementer. |
| **F-6** | HIGH | **PASS** | `durability_item68_test.rs` genuinely respawns a fresh process (`current_exe` + `--exact item68_subprocess_reopen_worker` + `OCTAVIUS_ITEM68_REPO` env; prints `ITEM68:<sha256>`); lifecycle test covers branch fade edit + main mask edit merged, reopen asserts both, restore reproduces base hash, and a gate-rejected save leaves persisted state byte-identical. |
| **F-14** | LOW | **PASS** | `adapter/mask_write.rs::apply_rotoscope` fails closed: `is_rotoscope_subject` must be bool; string fields string-or-explicit-null; `rotoscope_matte_version` must be finite, ≥ 0, ≤ u64::MAX, `fract() == 0.0`; `string_or_none` deleted; new tests assert rejection of 2.9 / non-string / non-bool. |

**None of the seven mandated findings remains open. F-12 and F-13 were deliberately not fixed (tracked decisions) and are confirmed untouched — see §6.**

---

## 3. Verification matrix (finding → directive → code path → test → measured result)

### F-1 — reducer clip-die paths (HIGH)

| Requirement (directive item 3 / A3) | Code path (inspected) | Order of operations | Test (measured) | Result |
|---|---|---|---|---|
| `split_clip` — transitions remapped, not dropped or dangled | `reducer/clips.rs:340-440`; plan computed at :371-382 against **pre-generated piece ids** (`piece_ids`), covering ALL linked group members, before any `clips.remove` | plan (:371) → `Err` → `return false` with project untouched (:380-382) → mutate loop (:383-436) → `apply_transition_actions` (:437) | `test_split_clip_retargets_transition_endpoints_to_surviving_halves` (asserts IN→left-half, OUT→right-half, BETWEEN-outgoing→right, BETWEEN-incoming→left, props kind/duration/easing/handles preserved); `test_split_clip_preserves_unrelated_transitions_identity`; split keyframe partition unchanged (`partition_keyframe_value`, `t <= local_split` → left) | PASS |
| `merge_clips` — Entrance(first)→merged, Exit(first)→Lost, Exit(second)→merged, Entrance(second)→Lost | `reducer/clips.rs:442-585`; plan at :498-515 (pre-mutation, merged_id pre-generated); keyframe bags removed at :519-520 **after** plan success; merged clip built :522-575; `apply_transition_actions` :582 | plan → `Err` → return false → mutate → apply | `test_merge_clips_retargets_surviving_boundaries_and_deletes_lost_ones` (t-out-a/t-in-b/t-between deleted; t-in-a/t-out-b/t-in-x/t-out-x retargeted; identity kept); `test_merge_clips_merges_keyframe_bags_with_time_shift` (times `[100.0, 800.0, 2050.0, 3000.0]` — second bag shifted by first span 2000 ms, sorted) | PASS |
| `unmerge_clip` — children restored with original ids, entrance→first/exit→last, keyframe bag partitioned back | `reducer/clips.rs:23-97`; children display-sorted :39-44; plan :49-61; bag removed :63 (after plan); `partition_keyframe_values_multi` :64; apply :94 | plan → `Err` → return false (bag **not** removed yet) → mutate → apply | `test_unmerge_restores_children_retargets_transitions_and_splits_keyframes` (children keep ids `c`/`d`; t-prefix → `c`; kf times 100.0/100.0 exact round-trip); `test_unmerge_retargets_in_out_transition_edges` | PASS |
| Unambiguous-mapping failure leaves project untouched | `reducer/transition_retarget.rs:68-105` — pure read plan over `project.transitions` before any mutation | plan is `&Project` (immutable) | unit `ambiguous_mapping_is_rejected_without_touching_the_project` (forced closure mapping both endpoints to the same id; project byte-compared after failed plan) | PASS |
| Between-transition at a merged cut deleted | Exit(first)→`Lost`, Entrance(second)→`Lost` (`clips.rs:502,507`) | inside plan | `test_merge_clips_retargets_...` asserts `t-between` deleted ("the cut joined both endpoints") | PASS (by design — boundary ceased to exist) |
| `ClearAll` — `keyframes_by_clip` cleared | `reducer/reduce.rs:124-140` — now `project.keyframes_by_clip.clear()` at :130 alongside clips/tracks/sequences/transitions | n/a (all clips die) | `test_clear_all_clears_transitions_and_keyframes` | PASS |
| Keyframe bags for merge/unmerge keep interior times exact | `reducer/keyframes.rs:12-83` (`merge_keyframe_values`: union by property, second bag `time += shift_ms`, stable sort; bag metadata from first bag), `:92-150` (`partition_keyframe_values_multi`: left-biased, times `u - offsets[target]`, children-with-no-kfs omitted) | — | merge: expected exact times list asserted. unmerge: 100.0/100.0 restored | PASS (see §5.1 for float caveat) |
| Split keyframe partition still works | `keyframes.rs:152-207` (`partition_keyframe_value`) — unchanged; `t <= local_split` → left (left-biased boundary rule) | — | existing `keyframe_cascade_tests.rs` + reducer suite green | PASS |
| Masks carried by clip structs in all paths | split: `..original.clone()` copies both halves' mask provenance (`clips.rs:389-416`); merge: originals (incl. second clip's masks) preserved in `merged_clip_data` and restored on unmerge (view-level `details = first.details`, unchanged pre-existing semantics); unmerge: children cloned back verbatim (`clips.rs:84-87`) | — | `test_unmerge_restores_children...` (ids/fields restored) | PASS (documented, unchanged) |

### F-2 — Item-7 cascade coverage (MEDIUM)

| Requirement | Code/test inspected | Measured |
|---|---|---|
| RemoveTrack transition-cascade test | `reduce.rs:20-33` (`cascade_transitions_delete` at :29); `transition_retarget_tests.rs:200-206` | `test_remove_track_cascades_transition` green |
| overwrite_clip transition-cascade test | `timeline_ops.rs:195` | `test_overwrite_clip_cascades_transition` green |
| `remove_clip_everywhere` transition-cascade test | `clips.rs:244-267` (inline sweep at :253-264 — the F-11 duplicate remains, see §6) | covered by `test_delete_clip_cascades_transition` (`delete_clips_linked` → `remove_clip_everywhere`) |
| Assertion strength | tests assert: surviving transitions keep **id**, kind, `duration_ms`, easing, handles; deleted transitions gone; unrelated transitions untouched | verified by reading all 10 + 3 tests |
| Merge keyframe case | `merge_keyframe_values` called at `clips.rs:521` | `test_merge_clips_merges_keyframe_bags_with_time_shift` — exact times asserted |
| Ambiguous-rejection | plan shared helper | unit test `ambiguous_mapping_is_rejected_without_touching_the_project` — project compared byte-for-byte after rejection |

### F-3 — legacy `clip.details.transition` merge (MEDIUM)

| Requirement | Evidence |
|---|---|
| Route through shared helper, bag-granularity presence | `adapter/transition.rs:115-138` — explicit comment documents why; call is `merge_keyed_map("clip.details.transition", "clip", &b_hash, &o_hash, &t_hash, &mut conflicts)` |
| Delete-vs-unchanged honored | `json_object.rs:179` (`(Some(t), None, Some(t2)) if t == t2 => {}`) → key dropped; asserted in `test_legacy_merge_honors_one_sided_delete_and_delete_vs_modify` (residue absent after merge, no conflict) |
| Delete-vs-modify → `ModifiedDeleted`, modifier kept | `json_object.rs:180-186` (code `ModifiedDeleted`, `ConflictSide::Ours`); asserted in the same test (`kind == ModifiedDeleted`, `payload["legacy_clip_transitions"][CLIP]["kind"] == "wipe"`) |
| Same-key divergence → `ScalarDivergence` | `json_object.rs:167-177, 203-208` (production-path behavior unchanged) |
| Both paths present-tested | **Yes** — clean path and conflict path both asserted in `transition_adapter_test.rs:186-219` |

### F-4 — mask adapter fallthrough (MEDIUM)

| Requirement | Evidence |
|---|---|
| `_ => one(oo, tt)` arm removed | Read `adapter/mask.rs:130-191` end-to-end — no fallthrough arm exists; every tuple (`(bb,oo,tt)` × masks/maskAssets/rotoscope) is normalized through empty default bags and merged via `merge_mask_bag` / `merge_mask_asset_bag` / `merge_json_object("clip.rotoscope", ...)` respectively |
| One-sided delete honored | `(Some(b), None, Some(t)) if b == t => {}` in `merge_mask_bag` (`merge/masks.rs:80`) — bag diff = empty for the deleted side; asserted by `test_mask_merge_honors_one_sided_delete_and_conflicts_on_divergent_adds` (merged bag empty, no conflict; also the scoped-delete case through `mo == mt` short-circuit at `mask.rs:157`) |
| Delete-vs-modify keeps modifier + conflict | `merge/masks.rs:81-91` (`ModifiedDeleted`, modifier kept) |
| Divergent both-added → typed conflict | `merge/masks.rs:72-78` (`ScalarDivergence`, ours kept); asserted — conflict path contains the mask id `mN`, outcome is `Conflicted` |
| Empty-merged clips dropped | `mask.rs:175-186` — `masks_empty && assets_empty && roto_empty ⇒ continue` (not emitted into merged map) |
| Rotoscope presence | `mask.rs:167-173` — `ro == rt ⇒ ro` (fast path); else `merge_json_object` on `{}` default with `Some(&rb)` |
| Note | dropping an all-empty clip from the merged map means `write()` will not re-add residue for it; `Adapter::write` still cannot delete entities (F-7 family, unchanged) — i.e. the adapter-merge contract expresses deletion as *absence*, consistent with the production path's presence semantics |

### F-5 — silent deserialize-drop in `merge_transitions` (LOW)

| Requirement | Evidence |
|---|---|
| Typed conflict, nothing dropped silently | `merge/transitions.rs:31-45` — on parse failure: push `MergeConflict(path="project.transitions.<id>", entity_type="project", kind=ScalarDivergence, side=Both, …)`. Conflict → merge is `Conflicted` → combine does not publish (fail-closed) |
| Arm unreachable from typed inputs (claim verified) | `merge_transitions` accepts `HashMap<String, Transition>`; `serde_json::to_value` of a `Transition` cannot fail (no custom fallible serializer; required fields always emit; `incoming_clip_id` deliberately emits `null`, see `model.rs` and the parity contract test at `model.rs:1189-1216`). `merge_keyed_map` can only select/recursively combine values that exist in the union; scalar fields cannot disappear (all three sides are full serializations; only `o == t / b == t` whole-key deletions exist in this flow). The only theoretical producing path would be a present-in-all-three scalar field removed by `(Some(bv), None, Some(tv))` at some recursive level — impossible here since `ours` (a full serialize) always carries every key. `.unwrap_or(Value::Null)` at `to_value` (line 24) can degrade a value to Null only on serializer failure → which then trips the parse-failure arm → typed conflict (still fail-closed) |
| Honest status | **Unreachable defensive arm, now fail-closed.** Not a production behavior hole; the original finding's "should emit a typed conflict" is satisfied |

### F-6 — fresh-process byte proof + lifecycle (HIGH)

| Requirement | Evidence |
|---|---|
| Real fresh-process respawn | `item68_subprocess_reopen_worker` gated by `OCTAVIUS_ITEM68_REPO`; parent `run_worker` respawns `std::env::current_exe()` with args `--exact item68_subprocess_reopen_worker --nocapture` and sets the env var; asserts clean exit and `ITEM68:` line; worker reopens via `VcsEngine::open_or_init` and prints sha256 of canonical entities (`transitions`, `fadeInMs`, `fadeOutMs`, `masks`, `maskAssets`) |
| Byte-identical across reopen | `test_transitions_audio_masks_byte_identical_across_fresh_process_reopen` — saves fixture, drops engine, reopens in subprocess, asserts sha256 equality with pre-save hash; fixture **does** carry a transition (`trans-cross-dissolve-1`, BETWEEN, kind cross-dissolve, 1000 ms), fades (125/250 ms) and mask + mask asset state added by `fixture()` (`durability_item68_test.rs:18-49`) |
| Lifecycle: branch fade edit + main mask edit merged | `test_save_branch_merge_restore_reopen_lifecycle` — branch `feat/audio-check` fade edit via `save_candidate_version` (999.0), main mask edit (feather 40→80) via `save_candidate_version`; `combine_branches` **must** return `Success` (conflict ⇒ panic); fresh reopen asserts **both** edits present |
| Restore path proven | after restore of `base_commit`, `hash_entities(&restored) == base_hash` and the **fresh-process** reopen hash also equals `base_hash` |
| Rejection path proven | `save_candidate_version` with `fadeInMs = -1.0` must err; after rejection, fresh-process reopen hash still equals `base_hash` (persisted state unchanged) |
| Gate-negative after reopen | `test_gate_rejects_malformed_fades_and_masks_after_reopen` — reopens fresh process, asserts `validate_publication_gate` rejects `fadeOutMs: "not-a-number"` and a `type: "triangle"` mask; asserts persisted state hash unchanged. **Caveat:** this test never submits a candidate (it calls the gate directly), so its "persisted state unchanged" assertion is trivially true; the genuine rejected-save-then-reopen case is covered by the lifecycle test above — accepted as a fair division of proof, noted here honestly |
| Coverage nuance | hashed canonical entities do **not** include the five typed rotoscope provenance fields or legacy `clip.details.transition` residue; F-6 directive names transitions/fades/masks — covered. Noted |
| Note on `--nocapture` + early return | worker without the env var returns silently and prints nothing — standard worker pattern; parent asserts the `ITEM68:` line exists and exit status is success |

### F-14 — lenient coercions (LOW)

| Requirement | Evidence |
|---|---|
| Exact non-negative integer matte version | `mask_write.rs:49-62` — `Number` only; `f = n.as_f64().unwrap_or(NaN)`; accepts iff `f.is_finite() && f >= 0.0 && f <= u64::MAX as f64 && f.fract() == 0.0` (u64::MAX as f64 truncates up to 2⁶⁴ — a value of exactly 2⁶⁴ passes `<=` and casts-saturate to u64::MAX; harmless one-value edge, noted); else `MalformedProject` |
| Non-bool `is_rotoscope_subject` rejected | `mask_write.rs:29-34` (`req_bool`); required field, hard error |
| String fields string-or-null | `mask_write.rs:21-27` (`req_str_or_null`); explicit JSON null clears the field; non-string scalars rejected |
| `string_or_none` deleted | `grep string_or_none` across `src/` → **no matches** |
| Lenient paths removed | `mask.rs` no longer contains the f64→u64 `as_u64().or_else(f64→u64)` coercion; `apply_rotoscope` is the only rotoscope writer |
| Tests assert rejection | `test_write_rejects_malformed_rotoscope_shapes` (2.9 rejected, `42` for track id rejected, `"yes"` for subject flag rejected) |
| Residual (out of remediation scope) | `merge/masks.rs:140` (`merge_rotoscope_json`) **still contains** the lenient `x.as_f64().map(|f| f as u64)` closure — same fail-open class. It has **zero callers** (dead `pub fn`, verified by repo-wide grep) → unreachable; flagged in §6 for the owner, not re-opened as a failure |

---

## 4. Measured claims of the implementer vs this re-audit

| Implementer claim | Measured by this re-audit | Verdict |
|---|---|---|
| 526 passed / 0 failed; vcs 295 (incl. new adapter + durability tests), core 219 (retarget), format 12 | **526/0, exact per-crate split confirmed**; durability_item68 = 4 tests | **EXACT** |
| 150 scanned / 143 compliant / 7 warnings / 0 violations; mask.rs 323 warning tier; transition_retarget.rs 187, mask_write.rs ~70 | **EXACT** (150/143/7/0; mask.rs 323; mask_write.rs 67; transition_retarget.rs 187 by direct read) | **EXACT** |
| Registry still 10 adapters; audio adapter untouched | 10 adapters asserted by 6 contract files (all green); audio.rs = 223 lines, identical to original audit | **EXACT** |
| "12 tests" in `transition_retarget_tests.rs` | 10 integration tests in that file + 3 unit tests in `transition_retarget.rs` = 13 total; arithmetic +13 core consistent | **INACCURATE (trivial), not material** |
| F-12 / F-13 deliberately NOT fixed; tracked decisions | Confirmed open and untouched (§6) | **ACCURATE** |
| F-5 arm unreachable from typed inputs | Verified independently (§F-5) — accurate claim, correctly disclosed | **ACCURATE** |
| masks carried by clip structs in all paths (documented, unchanged) | Verified (split duplicates full clip state; merge keeps full originals in `merged_clip_data`; unmerge restores verbatim); merge view-level `details = first.details` unchanged — second clip's masks are **not lost** (preserved inside `merged_clip_data`) | **ACCURATE** |

---

## 5. Residuals and advisories (honest list)

1. **Boundary keyframe at an exact cut goes to the left child** (`partition_keyframe_value`: `t <= local_split`; `partition_keyframe_values_multi` left-biased at boundaries). Consistent with pre-existing split semantics; documented; not a defect. **Unmerge applies the same left-bias.**
2. **Round-trip time exactness** is asserted for exact integer-millisecond times (100.0 ms). For arbitrary sub-millisecond f64, `u = t + shift; u - offsets[target]` can drift by ≤ 1 ulp from `t`. Not covered by tests; theoretically possible; no observed failure; noted for completeness — the gate does not care about sub-ms drift, but equality-pinned snapshot tests might.
3. **F-5 arm unreachable from typed inputs** — verified (§F-5); the fail-closed conflict is correct belt-and-braces. F-5 is satisfied, not falsified.
4. **`transition_retarget.rs:97`** — `.expect("endpoint_of returned Lost after the lost check")` is an internal-invariant panic (unreachable after the `lost` precheck); also `apply_transition_actions` (`:109-124`) silently no-ops a `Retarget` if the planned id vanished mid-candidate — unreachable within one candidate because plan and apply share the pre-mutation map. Neither is a fail-open publication shape (a real divergence would surface at `validate_publication_gate`), but both are latent shapes; recorded.
5. **`remove_clip_everywhere` keeps its inline transition sweep** (`clips.rs:253-264`) instead of calling `cascade_transitions_delete` — the F-11 duplicate persists (LOW, out of remediation scope). Its behavior is now covered by `test_delete_clip_cascades_transition`.
6. **Merge deletes a `Between` transition whose endpoints both die into the merged cut** — by design (boundary nonexistent); tested. A user merging two clips across a transition will lose the transition (not the clips); the lost boundary is reported via deletion, not via conflict. This is the semantic the remediation set out to implement ("retarget-or-delete per boundary persistence"), but it is destructive-by-design for that one placement; flag it in user-facing docs/60_RELEASE/release notes.
7. **Merge keyframe union does not de-duplicate keyframes at identical times** when both halves contribute one at the same merged time (stable sort only). Non-dropping, but callers should not assume uniqueness.
8. **Linked-group split covered by plan logic** (linked siblings containing `splitTimeMs` are all retargeted via `group_clips`) but **no dedicated test** with a transition anchored to a linked sibling split in the same operation. Retargeting path verified by reading; commit-coverage gap, LOW.
9. **Unmerge multi-property keyframe partition** (one bag carrying several property tracks split across children) is code-reviewed, not explicitly tested for cross-child assignment per property.
10. **F-12 remains OPEN and untouched** — project-scope `DanglingReference` conflicts (orphaned-transition) are still unresolvable: `resolve_merge_conflicts` matches only `"track"`/`"clip"` arms (`merge/mod.rs:275-311`), `"project"` matches none, relationships re-validation re-fails → `IllegalResolution`. No resolution arm was added; no app-level exit exists for that conflict class. **Users can still hit a permanent combine dead-end** (fail-closed, no data loss, but no in-app exit). This was mandated as a decision by the original audit ("decide and implement… or document"); the remediation deliberately did not do it. It must be presented to the user as an open item, not silently dropped.
11. **F-13 remains OPEN and untouched** — six adapters at `write_order = 10`; intra-tier order caller-controlled (`registry.rs` stable sort). A3 (write_order/dependency closure) still open; six adapters deep.
12. **Split's ambiguity branch is practically unreachable** (every piece id is unique per group); the ambiguity path is proven only via the synthetic closure in the unit test. The mechanism is still correct and fail-closed.
13. **`merge_rotoscope_json`** (`merge/masks.rs:125-153`) retains the lenient `f64 as u64` coercion — dead code (zero callers), same class as F-14; should be deleted or hardened by the owner.
14. **Durability hash does not cover** the five typed rotoscope provenance fields nor legacy `clip.details.transition` residue — the F-6 directive (transitions/fades/masks) is covered; provenance fields are proven only by round-trip through `mask_write.rs` tests, not fresh-process byte proof.
15. **Gate-negative durability test** calls `validate_publication_gate` directly (no candidate submitted); the real rejected-save→reopen path is covered in the lifecycle test — proof division noted, accepted.
16. **mask.rs 323 lines** still >320 → warning tier; no file >400. **transition_retarget.rs** lives in `octavius-core` and is not scanned by `check_line_limits.py` (scope mismatch, not a violation).
17. The **whole remediation is uncommitted**; verification was against the working tree, not a commit boundary; HEAD `189f806e` unchanged. The working tree is 100+ entries of Phase 3 work — attribution of any single hunk to "this remediation" vs earlier uncommitted Items 6/7/8 was done by file ownership and content, not by diff against a remediation-only baseline.
18. **Split of linked clips** where a transition is anchored between two *different* linked clips both of which split in the same operation retargets both endpoints to the respective right/left halves correctly (verified by reading `plan_transition_actions` and the split plan) but has no dedicated end-to-end reducer test.

---

## 6. F-12 / F-13 — confirmed open, deliberately unremediated

- **F-12 (MEDIUM — project-scope DanglingReference unresolvable):** confirmed live. `merge/mod.rs:268-313` — `"track"`/`"clip"` arms only; `"project"` unmatched → no-op → `validate_project_relationships` re-fails → `ResolutionError::IllegalResolution`. The remediation added **no** resolution arm and no app-level exit. **Open.**
- **F-13 (LOW — six adapters share `write_order = 10`):** confirmed — exactly six at 10 (clip-transform, effect, keyframe, mask, transition, audio); four at 0; stable sort within tier. **Open.**
- **F-11 (LOW — duplicated transition sweep):** inline copy retained, now tested. **Open, LOW.**
- **F-7/F-8/F-9/F-10** from the original audit were out of this remediation's scope; Spot-checks: F-7 (write() cannot remove entities — adapter-merge now expresses deletes as absence, but restore still cannot delete) unchanged; F-9 (rollback tests fire `write_candidate`'s internal validation, not the gate; gate proven by merge-publication byte-identical test) unchanged; F-10 unchanged. None expanded.

---

## 7. Verification — no `unwrap()`/`.ok()` fail-open shapes in new code

- `transition_retarget.rs`: one `.expect` on a documented, unreachable internal invariant (§5.4); `.unwrap()`s confined to `#[cfg(test)]`. No `.ok()`.
- `mask_write.rs`: **none**.
- `durability_item68_test.rs`: `unwrap()`s are test-harness success-path unwraps (normal).
- `merge/transitions.rs` (F-5 site): parse-failure pushes typed `ScalarDivergence`; serializer failure at `to_value` degrades to `Null` → flow into merge → parse-failure arm → typed conflict (fail-closed). No silent drop.
- `apply_transition_actions` Retarget on absent id — silent no-op, unreachable in-candidate (§5.4).
- `keyframes.rs` additions: `unwrap_or_default()` / `unwrap_or(Ordering::Equal)` benign defaults; no data-dependent silent acceptance.
- No silent `ours` default introduced anywhere in the new merge paths; all divergence/delete-vs-modify paths name a **typed** conflict (`ScalarDivergence` / `ModifiedDeleted`).

---

## 8. Explicit verdict (for the user's decision — not marked by this re-audit)

**On the seven mandated findings (F-1, F-2, F-3, F-4, F-5, F-6, F-14): the remediation is verified PASS independently, with measured evidence (526/0 suite, 150/143/7/0 line limits, HEAD unchanged, registry 10, audio untouched).** Fail-closed behavior is intact end-to-end: the publication gate was never weakened (gate-negative proofs and byte-identical rejection re-verified), ownership stays single and disjoint, and merges fail closed on divergence.

**What remains open, deliberately and verifiably:** F-12 (MEDIUM — no in-app resolution for project-scope dangling-transition conflicts; combine can dead-end permanently), F-13 (LOW — A3 write_order-10 tier, six adapters), F-11 (LOW — inline duplicate sweep), plus the residuals in §5 (notably: F-5 arm unreachable-but-present, durability hash scope, boundary-keyframe left-bias, merge deletes cut-spanning Between transitions by design).

**Whether the consolidated Items 6/7/8 checkpoint is acceptable to close is the user's call.** This re-audit does not mark it accepted and does not block it: it states that every *mandated* remediation holds under independent verification, and that the *explicitly deferred* items (F-12/F-13) are still open and must not be described as fixed. If the user accepts the checkpoint, the following must be tracked explicitly so they are not lost: **F-12** (product decision + implementation or explicit user-facing dead-end documentation), **F-13** (A3 scheduling before the 11th adapter), **F-11**, **§5.5–5.18**, and the uncommitted state of the entire Phase 3 tree (HEAD `189f806e`, nothing staged).

**No HIGH finding from the original audit remains unremediated.** F-1 and F-6 — the two structural FAILs — are genuinely closed. The original audit's checklist flip recommendation now reads: Items 6/7/8 are "implemented, independently re-audited — mandated findings verified closed; F-12/F-13 open by tracked decision" — acceptance still to be signed off by the user.

*This re-audit changed no source files, staged nothing, and performed no git operations. Git HEAD remains `189f806e`.*
