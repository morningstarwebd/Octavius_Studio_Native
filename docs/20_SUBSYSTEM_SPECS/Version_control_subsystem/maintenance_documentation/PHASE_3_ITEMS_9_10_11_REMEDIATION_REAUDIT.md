# Phase 3 — Items 9/10/11 Remediation Re-Audit (2026-11-09)

**Scope:** the post-audit remediation delta for F-1 (HIGH, reclassified by user), F-2, F-3, F-10, F-13/A3, F-14, plus the `src/merge/mod.rs` reconstruction incident. This is **not** an audit of the whole subsystem (a consolidated independent audit already exists at `PHASE_3_ITEMS_9_10_11_CONSOLIDATED_INDEPENDENT_AUDIT.md`), and **not** an acceptance of Items 9/10/11 — acceptance remains the user's decision (see Sign-off Boundary, bottom).

**Verdict (remediation delta ONLY): PASS WITH ADVISORIES.** Every claimed behavior of the remediation was verified against source and by execution. No CRITICAL or HIGH finding in the delta. The advisories below are documentation-precision items, one diagnostic-loss nit, and explicit honesty limits — none invalidate the F-1 fix.

**Auditor:** independent subagent. Forbidden actions taken: none. `rust/` was not edited; nothing staged/committed/pushed; the only file created is this document.

---

## 1. Git attestation (measured)

| Check | Command | Result |
|---|---|---|
| HEAD | `git log --oneline -1` | `189f806e feat(editor): mount Audio tab in the right sidebar` ✔ unchanged |
| Staged | `git diff --cached --stat` | empty ✔ nothing staged/committed |
| Item 12/13/14/15/16 files | `git status --porcelain` review | No new media/markers/fonts/library/legacy adapter/schema file. The untracked list contains only Items 3–11 adapters/schemas/tests, the remediation split files, and docs. Item 12 untouched ✔ |
| Remote push state | not queried (read-only mandate) | Local refs unchanged by this audit; cannot attest remote state honestly |

Interested ref: the user-visible working tree remains fully uncommitted (Items 3–11 + remediation). HEAD moving is not this audit's concern.

## 2. Measured evidence (exact outputs, this machine, 2026-11-09)

**Full suite** — `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format`
PASS SUM = **578**, FAIL SUM = **0**. Per-crate:
- `octavius-vcs`: 347 passed / 0 failed
- `octavius-core`: 219 passed / 0 failed
- `octavius-format`: 12 passed / 0 failed

**Targeted re-runs (real output):**
- `cargo test -p octavius-vcs --test resolution_scope_test` → `running 6 tests ... test result: ok. 6 passed; 0 failed`
- `cargo test -p octavius-vcs --test resolution_inner_test` → `running 3 tests ... test result: ok. 3 passed; 0 failed`
- `--test mask_merge_test` → `10 passed; 0 failed`; `--test mask_adapter_test` → `6 passed; 0 failed`
- `cargo check -p octavius-vcs` → `Finished dev profile` (recompiled `octavius-vcs` fresh during the test run); `--message-format short` shows **no warnings** touching `resolve_scope.rs`, `json_path.rs`, `merge/mod.rs`, `json_object.rs`, `grading.rs`, `resolution.rs`.

**Line scan** — `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs`:
```
--- Warning files (> 320 and <= 400 lines): 7 ---
  WARN [325 lines] src/adapter/clip_transform.rs
  WARN [344 lines] src/adapter/effect.rs
  WARN [323 lines] src/adapter/mask.rs
  WARN [340 lines] src/adapter/registry.rs
  WARN [323 lines] src/adapter/track.rs
  WARN [382 lines] src/dag.rs
  WARN [352 lines] src/merge/mod.rs
--- Violating files (> 400 lines): 0 ---
Summary:
  Total scanned: 168
  Compliant:     161
  Warnings:      7
  Violations:    0
```

**Reconciliation vs implementer claims: EXACT.** 578/0 (347/219/12) matches claim; 168/161/7/0 matches claim; `merge/mod.rs` = 352 lines, warning tier, matches claim; “+9 tests vs 569” matches exactly (6 + 3 = 9). Suite and scan numbers in the addendum, INDEX_AND_HANDOVER.md (lines 5–7), and VCS_MASTER_IMPLEMENTATION_CHECKLIST.md (items 9/10/11 entries) are internally consistent with the measured state.

## 3. Verification matrix

| # | Requirement (directive) | Code path | Evidence | Result |
|---|---|---|---|---|
| 1 | Captions arm: KeepTheirs sets merged cue to theirs; theirs-lacks-cue ⇒ remove; KeepOurs symmetric; no cross-cue leakage; no whole-map replacement | `resolve_scope.rs:75-78` → `set_flat_map_entry` (`:39-48`) inserts/removes exactly the keyed entry; caption conflicts emitted by `merge_keyed_map` with `entity_type="project"`, path `project.captions.<id>` (`captions.rs:11-21`, `json_object.rs:160-227`) | Tests `caption_divergent_edit_keep_theirs...reopen`, `...keep_ours...reopen`, `caption_delete_vs_modify_keep_theirs_resurrects_and_reopen_matches` — all reopen from disk and assert `cap-1` == chosen side and `cap-2` untouched; 6/6 pass | PASS |
| 2 | Grading arm, nested: chosen side applied at exactly the conflicted sub-key; absent parents created as empty objects, not cloned from side; "existing non-object blocks traversal ⇒ Unsupported" honoured; no panics in resolver | `resolve_scope.rs:118-138` (nested params arm; clone→mutate→write-back), `json_path.rs` `resolve_keys_in` (literal-remainder fallback, `:17-36`), `get_within` (`:40-52`), `set_within` (`:56-76`; empty-object intermediates at `:65`, non-object blocker → false at `:62-63`), `delete_within` (`:80-93`) | Tests `grading_nested_theirs_delete_ours_modifier_keep_theirs_removes_subkey`, `grading_divergent_nested_params_keep_theirs_..._reopen_matches` (asserts `vignette.amount` 0.55 and `contrast` 1.0 survive resolution of `basicCorrection.exposure`), `..._keep_ours_...` — reopen-verified; 6/6 pass | PASS |
| 3 | Whole-params and `enabled` arms: wholesale value replacement; root type-divergence (object vs array) hits ONLY the `project.global_grading.params` arm, never the nested arm | `resolve_scope.rs:109-117` (`project.global_grading.enabled` scalar; `== "project.global_grading.params"` checked **before** the `params.` strip arm at `:118`); nested arm cannot match the root (strip requires trailing dot); merge emits root divergence as `ScalarDivergence` at the bag root (`json_object.rs:135-141`) | Test `grading_params_type_divergence_applies_whole_value_for_chosen_side` (both directions; asserts whole array/object replacement); 3/3 pass | PASS |
| 4 | Fail-closed on unsupported: `keyframe_track` conflicts ⇒ `UnsupportedResolutionScope`; combine publishes nothing; NO other silently-unchecked `_ =>` swallows a conflict | `resolve_scope.rs:139,214` (terminal `Unsupported`); `ordering.rs` uses ety `"ordered_sequence"` ⇒ `Unsupported`; `project.relationships` (F-12 DanglingReference) ⇒ ety `"project"`, no arm matches ⇒ `Unsupported` (line 139); `mod.rs:285-291,309-315,333-340` (all non-track/clip ⇒ `UnsupportedResolutionScope`); `combine.rs:112-131` (resolve failure ⇒ `CombineResult::Conflict` before `save_merge_commit`); sole `_ =>` in apply path (`resolve_scope.rs:105`) falls through to `Unsupported` — does not swallow | Test `unsupported_resolution_scope_is_rejected_explicitly` (asserts `Err(UnsupportedResolutionScope)` and path `keyframes.*`); pass. Refs-unchanged after failed resolve verified **by combine.rs code reading only** — no explicit refs-unchanged assertion in that test (see F-9) | PASS (with F-9 note) |
| 5 | F-3: grading conflicts carry `entity_type="project"`; mask-merge conflicts at `clip.details` unchanged; no call site passes a type inconsistent with its prefix; `"clip"` literals eliminated from `json_object.rs` conflict constructors | `merge_json_object` now takes `entity_type` param (`json_object.rs:29-38`); all constructors use the param (`:88,:99,:106,:124,:137`); `merge_keyed_map` retains literal `"project"` (correct for its callers: captions/effects/transitions/keyframes); grading passes `"project"` (`grading.rs:28-37`); effect params pass `"clip"` (`effects.rs:79-90`); audio/text pass `"clip.details"`+`"clip"` (`audio.rs:144`, `text.rs:143`); masks recursion passes `"clip"` (`masks.rs:94,146`); recursion propagates the caller's type (`json_object.rs:120`); rotoscope `"clip.rotoscope"`+`"clip"` (`masks.rs:146`, `mask.rs:171`) | Grep of all 10 `merge_json_object(` call sites (listed above) — all consistent with their prefixes; `cargo check` clean; grading conflicts in tests observed with `entity_type="project"` (`resolve_scope` grading tests resolve via project arms) | PASS |
| 6 | F-2: special case gated on `path_prefix == "clip.details"`; inner prefix derived (`format!("{}.{}.{}", path_prefix, key, inner)`); `merge_mask_bag` takes `prefix: &str`; audio/text still `"clip.details"`; grading params with a `masks` key presence-merge; mask suites preserved | `json_object.rs:64-78` (gate + derived prefix `clip.details.masks.masks` / `clip.details.maskAssets.assets` — byte-identical to former hardcodes); `merge_mask_bag(inner_key, base, ours, theirs, path_prefix: &str, clip_id, conflicts)` (`masks.rs:30-39`); audio/text call sites confirmed `clip.details`; grading path `project.global_grading.params` ≠ `clip.details` ⇒ special case skipped; mask inner conflicts pass `&path` (non-`clip.details`) so no recursive trigger | Mask suites green: `mask_merge_test` 10/10, `mask_adapter_test` 6/6. The `masks`-key-in-params presence-merge is **code-verified only** (no dedicated test; mandated that no test file be created) — see F-6 | PASS (F-6 note) |
| 7 | Public bytes enforced byte-identically: both caption and grading KeepTheirs/KeepOurs flows reopen with persisted chosen-side bytes | Engine → `save_merge_commit` → `canonicalize_project` → snapshot → reopen `load_active_project`; tests assert persisted values post-`drop(engine)` + `open_engine` | `cargo test -p octavius-vcs --test resolution_scope_test` → **6 passed / 0 failed**, including reopen assertions for cap-1/THEIRS, cap-1/OURS, cap-1 resurrect, exposure 0.95/0.85, exposure-delete, vignette 0.55 | PASS |
| 8 | Measure fresh: full 3-crate suite; line scan; report exact numbers; call out any deviation from 578/0 and 168/161/7/0 | commands as in §2 | 578/0; 347/219/12; scan 168/161/7/0 | PASS — exact match, zero deviation |
| 9 | Scope control: nothing changed under Items 12/13/14/15/16 (no media/markers/fonts/library/legacy adapter or schema files new); Item 12 untouched | `git status --porcelain` full review | No new item 12–16 paths; `docs/` + Items 3–11 paths only; Item 12 files absent | PASS |
| 10 | Git state: HEAD `189f806e`; nothing staged/committed/pushed | §1 | HEAD = `189f806e`; `git diff --cached` empty | PASS (local; remote not queried) |
| 11 | Addendum + INDEX/CHECKLIST internally consistent with measured state; overclaims flagged | `PHASE_3_ITEMS_9_10_11_CONSOLIDATED_INDEPENDENT_AUDIT.md` §Addendum; `INDEX_AND_HANDOVER.md:5-7,80,84-85`; `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md:239-241` | Suite/scan/HEAD figures match measurement exactly; "569→578 (+9)" exact; addendum's `mask_adapter_test, 10/10` figure is actually `mask_merge_test` 10/10 (`mask_adapter_test` = 6/6) — attribution swapped, both green (F-7); INDEX/CHECKLIST still say "re-audit pending" — accurate at writing time; this document closes it; updating them is outside this re-audit's write scope (F-8) | PASS WITH ADVISORIES (F-7/F-8) |
| 12 | Honesty items: resolution.rs doc comment does not claim a Before=Null leak; F-4 remains open; `resolve_merge_conflicts` still runs `validate_resolution_completeness` and gate re-validation AFTER application (no resolution-bypass) | `resolution.rs:9` (`§9.5, §I3` only — no Before=Null claim anywhere in `merge/`; grep `Before` = 0 hits); F-4 open re-verified: no production caller of adapter `.merge(`/`plan_restore(` (grep over `src/operations/` = only `save.rs` validate paths and `operations/mod.rs:106` `validate_all`); completeness before application (`mod.rs:273`); post-application re-validation `reconstruct_dual_projections` + `validate_project_relationships` (`mod.rs:344-350`, hard error); publication gate re-runs inside `save_merge_commit` (`combine.rs:151`) — see F-1 below | Grep evidence; code reading; suite green | PASS WITH ADVISORIES (F-1) |
| 13 | `merge/mod.rs` fresh evaluation: count `pub fn` items; no orphan references; compiles from scratch; nothing half-deleted | file read in full (352 lines); `pub fn` = **3** (`three_way_merge`, `three_way_merge_accumulate`, `resolve_merge_conflicts`); `use resolve_scope::{apply_project_scope_resolution, ScopeOutcome}` (`:29`) wired to one call site (`:282`); all three `ScopeOutcome` variants matched (`:283-291`); `cargo check` fresh: `Finished dev profile`, no warnings on this file; line scan 352 = warning tier exactly as claimed | Fresh-eval finding: coherent file; no orphan refs; no half-deleted seams (details §5 F-2) | PASS |

## 4. Findings

**F-1 (ADVISORY) — publication gate is re-validated on the production path, not inside `resolve_merge_conflicts`.** The resolver performs `validate_resolution_completeness` *before* application and `validate_project_relationships` *after* (`mod.rs:344-350`). `validate_publication_gate` is **not** called inside the resolver; it runs in `save_merge_commit` (`combine.rs:151`) on the only production publication path. Hence no resolution-bypass in production, but in-memory/direct callers of `resolve_merge_conflicts` (e.g. `resolution_inner_test.rs`) obtain an `Ok(Project)` that has not passed the publication gate. This is inherent to the resolver API's contract and matches the pre-remediation design; it is recorded rather than "fixed" (the mandate forbids fixes). Overstating it as "gate re-validated inside the resolver" would be an inexact claim about the API; not present in the addendum, which does not claim otherwise.

**F-2 (ADVISORY) — `mod.rs` reconstruction incident: blast radius verified coherent, provenance unverifiable.** The addendum's "content-identical to the pre-corruption file modulo the intentional split" claim is **not verifiable from this tree** (no pre-corruption reference exists). What fresh evaluation *can* attest: the file compiles from scratch, the full suite is green, line count (352) matches the line-scan warning tier exactly as the addendum states, exactly 3 `pub fn` items, every reference resolves (grep of `resolve_scope`/`ScopeOutcome`/`UnsupportedResolutionScope` call sites), and no marker of structural damage (duplicate items, truncated arms, orphaned imports) exists. The incident therefore had no observable integrity effect on the delivered artifact. Residual: the addendum's byte-identity claim rests on the implementer's backup comparison and must be treated as unverifiable hearsay by any reader of this record.

**F-3 (INFO) — `json_path.rs:67` `expect("key was just ensured present")`.** Reached only after lines 61-66 guarantee insertion + objectness of the key; not panic-reachable in the resolver's paths. No other `unwrap`/`expect`/`panic!` exists in `resolve_scope.rs` or `json_path.rs`. (`effects.rs:197`, `ordering.rs:105-142`, `cycles.rs:62-66` unwraps are pre-existing, outside this delta.)

**F-4 (INFO) — `delete_within` is best-effort by design** (`json_path.rs:80-93`): parent absent ⇒ returns `true` (path is absent — correct); intermediate non-object ⇒ `true` without deletion. Unreachable in the delete arm today (keys are produced by `resolve_keys_in(&target, ...)` on the same `target` value, which requires object levels), and any set-side mismatch is funneled to `Unsupported`. Recorded for precision; not a defect.

**F-5 (INFO) — params root divergence can only ever reach the whole-params arm.** The nested arm's prefix (`project.global_grading.params.`) cannot match the root path `project.global_grading.params`, and the whole-params arm is checked first; double protection. The `MAX` risk shape (object-vs-array) is pinned by test `grading_params_type_divergence_applies_whole_value_for_chosen_side` (both choices, 3/3 pass).

**F-6 (ADVISORY) — "grading params containing a `masks` key now presence-merge" is code-verified only.** The gate is `path_prefix == "clip.details"` (`json_object.rs:64`); any other prefix falls to ordinary presence rules by construction, including `project.global_grading.params`. No dedicated test exists (deliberately: no file creation permitted for tests in this re-audit), and the green mask suites do not exercise that specific shape. Classification: verification gap, not a defect; the behavior follows from the one-line gate plus the presence matrix proven by existing merge tests. The addendum does not claim a test for it, so no overclaim — but a future acceptance should know this claim currently rests on inspection only.

**F-7 (MINOR, documentation) — addendum mask-test citation swapped.** Addendum: "verified by `mask_adapter_test`, 10/10, and `mask_merge_test`". Measured: `mask_merge_test` = 10/10, `mask_adapter_test` = 6/6. Both suites are 100% green; only the attribution is wrong. INDEX/CHECKLIST contain no such error.

**F-8 (MINOR, process) — INDEX_AND_HANDOVER.md / VCS_MASTER_IMPLEMENTATION_CHECKLIST.md still carry "re-audit pending".** Accurate at the addendum's writing time; this document satisfies that pending item. Editing those files is outside this re-audit's single-file mandate; the user/implementer should refresh the status line to point at this report.

**F-9 (ADVISORY) — refs-unchanged after a failed resolve is untested.** `unsupported_resolution_scope_is_rejected_explicitly` proves the `Err(UnsupportedResolutionScope)` result, and `combine.rs:127-131` proves `save_merge_commit` is never called on that path; but no test asserts branch HEAD / refs / working file are byte-identical before and after a failed keyframe_track resolution. The fail-closed property is code-verified only at the refs layer (the publication gate is exercised by durability tests elsewhere, out of delta scope). If the user's acceptance wants this pinned, that is a test-authoring decision, not something this audit may implement.

**F-10 (INFO) — `Err(_)` in `combine.rs:127` discards the specific `ResolutionError`.** On resolve failure the caller receives a generic `Conflict { conflicts, partial_project }`; the `UnsupportedResolutionScope` detail (conflict id, path) is swallowed. Publication remains fail-closed; diagnostics are degraded (user cannot tell "unsupported scope" from another resolution failure without re-running the resolver). Character: diagnostic loss, not correctness.

**F-11 (INFO) — caption delete-vs-modify KeepOurs arm has no dedicated reopen test.** `resolve_scope.rs` implements it correctly (`side` lacks cue ⇒ `resolved.captions.remove(key)`), and it is symmetric with the tested KeepTheirs resurrect path; `caption_divergent_edit_keep_ours_*` covers KeepOurs where ours *has* the cue. The remove-path branch is code-verified, not test-pinned.

**F-12 (INFO) — F-4 and F-12 remain open, by design.** Re-verified: zero production callers of adapter `merge()`/`plan_restore()` (operations layer dispatches only `validate_all`). `PHASE_3_F4_F13_ARCHITECTURE_DECISIONS.md` records the F-4 decision request (options A/B/C) and the F-13/A3 documented invariant with an explicit re-open trigger (any tier-10 adapter reading a peer's uncommitted write output). The addendum does not claim F-4/F-12 closed. Claim set is honest. The F-13 "zero tier-10 peer reads" analysis was spot-checked for shape (registry guards re-verified: `DuplicateSchemaPath` rejection at `registry.rs:83`; stable tier sort at `:236-242`) but **not re-derived in full** by this re-audit.

## 5. `src/merge/mod.rs` — fresh evaluation (post-corruption)

Evaluated on its own merits, not on the reconstruction claim.

- **Structure:** module docs §7.4/§9.5/§C4/§C5 header retained; module list identical in form to the described pre-split layout; `pub(crate) mod resolve_scope;` + scoped import at `:28-29`; three `pub fn` (`three_way_merge:62`, `three_way_merge_accumulate:76`, `resolve_merge_conflicts:253`). No duplicated fn definitions; no commented-out halves; no stray TODO/reconstruction markers (grep `TODO|reconstruct|corrupt|TEMP` — none).
- **Phase 2 wholesale-replace arms** (track/clip) retained verbatim in form at `:292-341`; only their fall-through changed: `UnsupportedResolutionScope` instead of any silent path (previously any ety outside track/clip also errored — now explicitly so, with the new variant named).
- **Correctness of the resolve loop:** re-runs the merge (`:259`), completeness-check first (`:273`), per-conflict `resolutions.choices[&conflict.id]` indexing is total because completeness passed; application order = sorted conflict order (`conflict_order_key` at `:243`) — deterministic.
- **Post-application:** dual-projection reconstruction (`:344`) + relationship validation (`:345-350`) hard-error on failure — an application that strands a reference cannot publish.
- **Compile from scratch:** clean (`cargo check` — `Finished dev profile`, no warnings in this file per `--message-format short`).
- **Line 352 = warning tier**, exactly as the addendum states; one line from the 353 boundary and two fewer than the 400 hard cap — compliancy today is fine but the file is near its budget; not a finding, a capacity note.
- **Smell test:** nothing smells half-deleted. The only residue-suspicion this re-audit entertained — that the `resolve_scope.rs` split left dead imports in `mod.rs` — is disproven (`use resolve_scope` used; `use serde::{Deserialize, Serialize}` used at `:31-42`; no unused import warnings on this file).

## 6. What could NOT be honestly verified

1. **The pre-corruption identity of `mod.rs`.** No baseline exists in-tree; the reconstruction claim rests entirely on the implementer's backup comparison. Fresh evaluation shows a coherent artifact (above); the *claim* of content-identity is accepted only as hearsay.
2. **The F-13/A3 tier-10 "zero peer reads" analysis.** Spot-verified for registry guards only; the nine `fn write()` bodies were not individually re-audited here.
3. **End-to-end caption/grading runtime behavior in the app**, including the TypeScript `UPDATE_CLIP.details` path — out of scope (engine/format layer only).
4. **Byte-identity beyond the persisted chosen-side assertions** — durability is asserted at `captions.cap-1`, `global_grading.params.basicCorrection.exposure/contrast`, `vignette.amount`, and `cap-2` presence only; no whole-project canonical hash is asserted by the remediation tests (consistent with F-11 of the consolidated audit — methodology match, not a new gap).
5. **Remote push state** — not queried.
6. **Refs/working-state identity after a failed resolve** (F-9).
7. **`masks`-key-in-params presence-merge behavior** (F-6).

## 7. Residual risks for the user's acceptance call

1. **F-1's remediation changes observable product behavior for every non-track/clip conflict family.** OrderConflict/OrderAmbiguous (`ordered_sequence`), `project.relationships` DanglingReference (F-12), `keyframe_track`, mask/rotoscope conflicts, and any future ety now *fail the resolve explicitly* instead of silently publishing ours. Previously "selecting KeepTheirs" on such conflicts **published the wrong bytes without error**; now the merge fails and nothing publishes. This is the correct fail-closed posture and matches the addendum's honest scoping, but it is a **product-visible behavior change** the user should accept consciously: any in-flight user flow that "resolved" a keyframe/mask/ordering conflict will now dead-end instead of corrupting the project. The Phase-2 track/clip wholesale-replace arms remain exactly as previously accepted.
2. **Resolution-arm semantics exist only for the implemented families.** Everything else is `UnsupportedResolutionScope` by design — the user is not being asked to accept per-family semantics for e.g. order cycles; they are being asked to accept "no merge, explicit failure" as the interim product behavior.
3. **`combine.rs:127` diagnostics** (F-10): support flows should expect generic `Conflict` results from infeasible resolutions; the specific reason is only available by re-running the resolver in-process.
4. **Publication gate inside the resolver** (F-1): direct API consumers of `resolve_merge_conflicts` never see gate validation; production callers go through `save_merge_commit` so they are covered, but any future non-`combine_branches` publication path added later must call `validate_publication_gate` itself or it will bypass.
5. **`mod.rs` reconstruction** (F-2) leaves a provenance scar in the process record: acceptable only under the implementer's backup-comparison claim, which the record now flags as unverifiable. No integrity consequence was found.
6. **INDEX/CHECKLIST staleness** (F-8): after this report, those statuses are one revision behind reality until refreshed.
7. **Commit authorization remains absent** — the entire Phase 3 working tree plus this remediation is uncommitted at HEAD `189f806e`. This re-audit changed no file except this document and stages nothing.

## 8. Sign-off boundary

This document is a verification record for the **remediation delta only**. It does not accept, reject, or re-accept Items 9, 10, 11, and it does not close F-1 at the level of "accepted" — F-1 is verified *fixed as implemented and tested*, which is different from "accepted".

**Acceptance of Items 9/10/11 remains, in full, the user's decision.** Nothing in this report should be read as sign-off, cutover authorization, commit/push authorization, or closure of F-4, F-12, or the F-13 re-open-trigger obligation.
