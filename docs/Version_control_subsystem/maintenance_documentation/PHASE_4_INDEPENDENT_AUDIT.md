# Octavius Studio VCS — Phase 4 Independent Audit (Operations and Portability)

**Date:** 2026-11-09 · **Scope:** Revert, Cherry-pick, Render dependency manifest, Tauri command integration, R4 closure, Phase 3 regression guard · **Mode:** READ-ONLY verification; nothing was fixed, edited, staged, committed or pushed. **HEAD `189f806e36f6b8b1659f32c3699ac0224753dc97`; `git diff --cached --stat` is empty.** This document is the only file created by this audit.

**Verdict: PASS WITH ADVISORIES** — no CRITICAL and no HIGH findings. Every claim spot-checked against source held up under measurement, with the exceptions and caveats recorded below (advisory/LOW/INFO). **This is not acceptance. Acceptance remains the directive session's recorded decision.**

---

## Verification Matrix

### A. Revert / Cherry-pick production algebra and guards (`delta_apply.rs`) — PASS

| Item | Evidence | Result |
|---|---|---|
| Inverse vs forward algebra | Revert: `base = source`, `theirs = first_parent(source)` (`operations/delta_apply.rs:137-141`). Cherry-pick: `base = first_parent(source)`, `theirs = source` (same block). `ours = HEAD` in both. `three_way_merge` applied at `:143`. | ✅ Correct;matches the documented pre/post-delta boundary algebra |
| Conflict path publishes nothing | `DeltaResult::Conflict` returned at `delta_apply.rs:146-163` **before** `save_delta_commit` (`:166`); HEAD/refs untouched; `conflicted_revert_publishes_nothing_and_preserves_state` test passes (fresh reopen asserts `VThree` persists and HEAD unchanged) | ✅ |
| Staleness guard → `WouldBlock` | `delta_apply.rs:81-90` (`expected_head_commit_id` compare, `ErrorKind::WouldBlock`); exercised by `stale_expected_head_rejects_delta_application` (passed) and `matching_expected_head_proceeds` (passed) | ✅ |
| Resolution map flows to `resolve_merge_conflicts`; failure is closed | `delta_apply.rs:147-158`: on `Err(e)` returns `InvalidData` with `"Resolution failed (nothing published): {e}"` (`:153-156`) — byte-preserved failure specificity, refs unchanged. Combine path carries the identical upgrade at `combine.rs:148-155` | ✅ |
| Ancestry guard, cherry-pick → `InvalidInput` when incorporated | `delta_apply.rs:106-129`: `all_ancestors` (inclusive of HEAD itself) + `our_head_id == source_commit_id` disjunct; `already_on_branch` ⇒ `InvalidInput` for cherry-pick; inverse required for revert. Note: `dag::get_ancestors` (`dag.rs:106-122`) already contains `start_id`, so the `our_head_id == source_commit_id` disjunct at `:110` is redundant (harmless) | ✅ (redundant-check note, INFO) |
| Root refused → `InvalidInput` | `delta_apply.rs:92-104` (`source.parents.first()` `None` ⇒ `InvalidInput`); `revert_and_cherry_pick_refuse_root_commit` (passed, both ops) | ✅ |
| Multi-parent ⇒ first-parent base; single-parent append-only; commit on DIFFERENT line | Base selection uses `source.parents.first()` (`:93`) for both ops; single-parent `CommitObject` with `vec![parent_id]` (`:267-279`); publication gate first (`:233`). Test `multi_parent_merge_commit_cherry_picks_with_first_parent_base` (passed): merge commit cherry-picked on a new `alt` branch forked from the merge's first parent; resulting commit has exactly one parent = `pre_merge_head`; both sides' deltas land in the project | ✅ |
| Root commit / unreachable revert refused | Revert: source must be reachable from HEAD (`:110-120`); test `cherry_pick_refuses_already_incorporated_source` (passed); unrelated-source revert refusal is code-verified (`:111-119`), no dedicated test asserting the `!reachable` revert arm — see Finding L-2 | ✅ (arm untested, L-2) |
| Append-only; no history rewrite; single `RevertCommit`/`CherryPick` transaction type | `TransactionType::RevertCommit` / `CherryPick` (`delta_apply.rs:198,218`; declared `transaction/types.rs:14-15`); `update_branch_head` (`:292`); working-file sync after publication (`:294-299`, best-effort `let _ =`) | ✅ |
| `VcsOperations` / `VcsEngine` wiring | `operations/mod.rs:87-104`; `lib.rs:231-250` (`VcsEngine::revert_commit`, `VcsEngine::cherry_pick`); CLI updated (`bin/vcs_cli.rs:110-121` matches `DeltaResult::Reverted`); legacy blind snapshot ops removed (`history.rs` header note, 3-8) | ✅ |

### B. `delta_apply_test.rs` honesty — PASS

11 tests, all passing on fresh run (execution shown verbatim in §G): `revert_undoes_last_change_as_new_single_parent_commit`, `revert_after_subsequent_commits_preserves_unrelated_work`, `revert_destructive_marker_change_restores_it`, `conflicted_revert_publishes_nothing_and_preserves_state` (fresh-process reopen after conflict), `conflicted_cherry_pick_can_be_resolved_to_theirs_and_persists` (fresh reopen asserts `THEIRS`), `cherry_pick_from_branch_applies_and_appends_single_parent_commit`, `cherry_pick_refuses_already_incorporated_source`, `multi_parent_merge_commit_cherry_picks_with_first_parent_base`, `revert_and_cherry_pick_refuse_root_commit`, `stale_expected_head_rejects_delta_application`, `matching_expected_head_proceeds`. Integration path is through `VcsEngine` (production path), not in-memory merge harnesses. No test was observed to assert a falsehood.

### C. Render dependency manifest — PASS (with INFO notes)

| Item | Evidence | Result |
|---|---|---|
| Deterministic double-build equality | `dependency_manifest_test.rs::manifest_is_deterministic_across_calls` (passed): same project+version ⇒ identical manifest, `manifest_sha256` equal, round-tripped project yields identical hash | ✅ |
| Entry coverage: media/upload/font/abi/mask | `render_manifest.rs:72-133` (`media_asset` from `media_assets` with `provenance.sha256` integrity when recorded, `native_path`/`source_url` path; `upload` from `uploads`; `font` from `fonts` with `url` or `fonts/<face>`; `render_abi` `export-snapshot:2`; `mask_segmentation_runtime` `facebook/sam2.1-hiera-tiny`). Tests `manifest_covers_media_uploads_fonts_and_abi`, `manifest_marks_mask_runtime_required_when_rotoscope_state_present`, `manifest_marks_mask_runtime_required_via_details_key` (all passed) | ✅ |
| Mask REQUIRED detection — both routes | `has_mask_or_rotoscope` (`render_manifest.rs:60-66`): `is_rotoscope_subject` ∨ any `details` key starting with `mask` (case-insensitive) ∨ `rotoscope_matte_set_id.is_some()`. Required only then (`:107-125`); otherwise `required: false`. Tests pin `rotoscope_matte_set_id` route and `maskOpacity` details route | ✅ |
| Verify report: integrity failure detection | `dependency_manifest_test.rs::verify_manifest_reports_missing_and_integrity_failures` (passed): in-memory `resolver_ok = Some(7u8×64)` bytes mismatch recorded `provenance.sha256` ⇒ `integrity_failed` non-empty; `ok == false`; nothing on disk ⇒ `asset-broll-city` and `upload-a` in `missing_required`; `BebasNeue-Regular` (https URL) in `skipped_non_file`, NOT in `missing_required`; `skipped_non_file` never counted as failure | ✅ |
| `ok` iff no missing required ∧ no integrity failures | `render_manifest.rs:226`: `ok = missing_required.is_empty() && integrity_failed.is_empty()` | ✅ |
| `manifest_to_json` stable | `render_manifest.rs:231-233` (`to_string_pretty`); test `manifest_json_roundtrip_is_stable` (passed) asserts byte equality across two builds | ✅ |
| No LUT entries anywhere | `render_manifest.rs` constructs only five kinds; grep over `rust/export`+`octavius-vcs` shows no LUT artifact in the render path (grading LUT names are free-form params, not loaded by any renderer) | ✅ (source-verified; absence asserted by construction, not by a test asserting absence — INFO) |
| No effect/transition entries in built manifest | `render_manifest.rs:16-18` (documented non-goal); built kinds limited to the five in `:72-133` | ✅ |
| ABI = `SNAPSHOT_VERSION` | `rust/export/crates/protocol/src/snapshot.rs:6` `pub const SNAPSHOT_VERSION: u32 = 2;`; `EXPORT_SNAPSHOT_ABI = "export-snapshot:2"` (`render_manifest.rs:32`); mask model mirrors `rust/export/crates/mask-intel/constants.json` `"model": "facebook/sam2.1-hiera-tiny"` (`render_manifest.rs:34`) | ✅ |
| Not persisted; `CommitObject.render_manifest_id` untouched | Creation sites set `render_manifest_id: None` (`objects.rs:211,217`); field stays `Option<String>` (`:150,190`); manifest never written to repo; `VcsEngine::render_dependency_manifest` rebuilds on demand (`lib.rs:255-258`) | ✅ |
| Manifest sha256 over sorted entries | `entries.sort_by(kind, id)` `:135`; `serde_json::to_vec(&entries)` → `sha256_hex` `:138-139` (entries infallibly serializable; `expect` documented) | ✅ |

### D. Tauri commands — PASS (with INFO notes)

| Item | Evidence | Result |
|---|---|---|
| New commands registered | `app.rs:133-137` `octavius_vcs_revert_commit`, `octavius_vcs_cherry_pick`, `octavius_vcs_list_milestones`, `octavius_vcs_render_dependency_manifest`, `octavius_vcs_verify_render_dependencies` all present in `invoke_handler(generate_handler![...])` (begins `:121`) | ✅ |
| Registration name == fn name exactly | fn definitions `commands/vcs.rs:725,741,757,767,787` match handler identifiers verbatim; `cargo check --no-default-features --all-targets` exit 0 with no macro errors, which is itself proof the names resolve | ✅ |
| All `async fn` | All five are `pub(crate) async fn` | ✅ |
| `cargo check` exit 0 | Measured fresh this session: **exit 0**, **0 errors** | ✅ |
| Warning count | Report claims "139 pre-existing warnings". Measured: `octavius-tauri-shell (lib test) generated 226 warnings`, plus example targets (`webview2_cdp_spike` 14, …) with further duplicates; examples report "5 duplicates"-style re-emission. Raw lines beginning with `warning` = 271 (multi-target recompilation). No phase-4-relevant new warning was introduced in `commands/vcs.rs` or `app.rs` (spot check: no `unused`/`dead_code` names from the new command set in warning output). Counting basis differs from the "139" figure — see Finding L-3 | ⚠️ figure not reproducible as stated; 0 errors, exit 0 |
| `worker_clock_tests.rs` fix unrelated | `git diff` shows exactly one added field `project_override: None` in an `ExportRequest` initializer in a worker-clock queueing test with comment noting the stale field; unrelated to Phase 4 (VCS commands/engine) | ✅ identified as unrelated |
| Typed DTOs; no generic-success fallthrough | `VcsDeltaResponse::Published{..} | Conflict{..}` (`vcs.rs:652-669`); every success arm mutates state **after** engine publication returns `Ok` (engine `save_delta_commit` completes before `apply_delta_response` is reached); the `Conflict` arm mutates nothing (`:714-719`); `.octavius` sync, saved-revision store and `octavius://vcs-changed` emit happen only in `Published` arms (`:677-713`) | ✅ |
| Error taxonomy | `map_vcs_err` (`vcs.rs:625-640`): WouldBlock→`stale_head`, NotFound→`not_found`, InvalidInput/InvalidData (with "Resolution failed")→`conflict_rejected` else `invalid_operation`, PermissionDenied→`permission_denied`, else `internal`; `map_vcs_err_string`→`internal` (`:642-650`). Unit-tested at `:821-833` | ✅ |
| Publication-before-claim | Tauri layer reaches a `Published` response only after `engine.revert_commit`/`cherry_pick` return `Ok`, which happens only after snapshot+commit+branch-ref publication (`delta_apply.rs:166-181`, `save_delta_commit:224-310`). No success path bypasses publication | ✅ |

### E. Compatibility contracts — PASS

| Item | Evidence | Result |
|---|---|---|
| No test asserts old `Ok(Conflict)`-on-resolution-failure contract | repo-wide grep for `Resolution failed` in tests: only `resolution_scope_test.rs:84-85` (asserts `InvalidData` + message specificity). Every other resolution-failure assertion goes through `unwrap_err`/panic-on-`Conflict` arms expecting success | ✅ |
| `resolution_scope_test.rs::failed_resolution_leaves_head_and_persisted_project_unchanged` updated & passes | Test source at `resolution_scope_test.rs:44-94` (asserts `ErrorKind::InvalidData`, message contains `"Resolution failed"`, HEAD unchanged, fresh reopen shows `0.8`); executed: **passed** (7/7 in that binary) | ✅ |
| Combine upgrade mirrors delta path | `combine.rs:148-155` returns `Err(InvalidData "Resolution failed (nothing published): {e}")` — same specificity idiom as `delta_apply.rs:153-156` | ✅ |
| R4 closure mechanics | `combine.rs:77-99`: `CommitDag::load_from_repo` → `find_unique_merge_base` (`merge/merge_base.rs:21-58`, MCA §9.6/§C5/I13); `AmbiguousMergeBase`/`UnrelatedHistories` ⇒ typed `InvalidInput` **before any transaction** (before `three_way_merge`, before `TransactionManager::begin`); `find_merge_base(...).unwrap_or(ours)` fallback gone (grep: no `unwrap_or(ours` in `combine.rs`; `dag::find_merge_base` remains exported but no longer used by combine) | ✅ code-verified |
| MCA unit tests | `tests/merge/merge_base.rs` — `test_unique_merge_base_linear_and_branch`, `test_unrelated_histories_refusal`, `test_criss_cross_ambiguous_merge_base_refusal` (crosses M1/M2 → `AmbiguousMergeBase{B1,B2}`); all pass via `merge_integration_test` (25/25) | ✅ |

### F. Phase 3 regression guard — PASS

| Item | Evidence | Result |
|---|---|---|
| Durability Items 9–16 | All durability binaries executed fresh: item9 4/4, item10 4/4, item11 4/4, item12 4/4, item13 4/4, item14 4/4, item15 4/4, item68 4/4 | ✅ |
| Markers/fonts/library/media adapter tests | `marker_adapter_test` 11/11, `font_adapter_test` 11/11, `library_adapter_test` 11/11, `media_adapter_test` 11/11 | ✅ |
| Registry still 17 adapters | `adapter/mod.rs:83-101` registers exactly 17 (Project, Sequence, Track, Clip, ClipTransform, Effect, Keyframe, Mask, Transition, Audio, Caption, Text, ColorGrading, Media, Marker, Font, Library) — matches the Phase 3 census; registration would panic otherwise (`:102-104`) | ✅ |
| Tier-10 = 13 adapters | Measured `fn write_order == 10`: audio, caption, clip_transform, color_grading, effect, fonts, keyframe, library, markers, mask, media, text, transition = **13**; tier-0 = 4 (clip, project, sequence, track); F-13/A3 membership unchanged | ✅ |
| Schema paths disjoint | Fresh static extraction this session restricted to adapter-referenced PropertySchema statics: **120 paths, 120 distinct, 0 duplicates** (matches Phase 3 census of 120/0-collisions). Phase 4 adds no PropertySchema entries (`delta_apply.rs`, `render_manifest.rs` contain none). Registration enforces uniqueness fail-closed at build (`registry.rs:79-99`); all 17-adapter registrations succeed across the suite | ✅ (re-measured) |
| F-4 (no production call sites of adapter merge/plan_restore) | `src` grep: only the trait definitions and the `SubsystemRegistry::merge`/`plan_restore` capability-checked wrappers (`registry.rs:155-177`); no caller under `operations/` or elsewhere in production dispatch paths (publication gate dispatches `validate_all` only) | ✅ |
| F-12 fail-closed, no new arms | `resolve_scope.rs`: no relationship-scope arm added; `ety == "project"` falls through to terminal `ScopeOutcome::Unsupported` (`:138`); track/clip Item-16 paths fail closed (`:266-277`); unknown entity types → `:278`; relationship-closure conflicts carry path `project.relationships` / entity_type `project` (emitted merge/mod.rs:222-234) ⇒ `Unsupported` ⇒ `UnsupportedResolutionScope` (`resolution.rs:29`) ⇒ publish nothing | ✅ |

### G. Suite & line limits (measured fresh) — PASS

| Measurement | Command | Result |
|---|---|---|
| Full suite | `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format` | **675 passed / 0 failed** (octavius-vcs 444 + octavius-core 219 + octavius-format 12); exit code 0 on fresh invocation. (An earlier piped invocation printed exit code 1 with identical all-pass output — shell pipeline artifact; re-measured clean: `EXIT=0`.) |
| Line-limit scan | `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs` | **196 scanned / 185 compliant / 11 warnings (>320 ≤400) / 0 violations (>400)** — exactly the expected figures. Phase 4 files all compliant: `delta_apply.rs` 310, `delta_apply_test.rs` 310, `render_manifest.rs` 233, `dependency_manifest_test.rs` 136, `combine.rs` 256, `resolution_scope_test.rs` 367 (warning, pre-existing), `merge_publication_validation_test.rs` 332 (warning, pre-existing) |
| Git HEAD | `git rev-parse HEAD` | `189f806e36f6b8b1659f32c3699ac0224753dc97` ✅ |
| Nothing staged | `git diff --cached --stat` | **empty** ✅ |
| Shell check | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features --all-targets` | **exit 0**, 0 errors; warnings as measured under §D (library/test targets re-emit warnings; "139" figure not reproducible — L-3) |

---

## Findings

### CRITICAL
None.

### HIGH
None.

### MEDIUM
None.

### LOW

- **L-1 — `combine_branches` ambiguous-base/unrelated-histories refusal is not exercised through the engine path.** The R4 wiring (`combine.rs:81-99`) is code-verified and the underlying `find_unique_merge_base` unit tests pass (`merge/merge_base.rs` via `merge_integration_test`, 25/25), but no integration test drives `VcsOperations::combine_branches` on an ambiguous or unrelated DAG and asserts typed `InvalidInput` before any transaction. A future refactor that moved the refusal below transaction begin would not be caught by the suite. (delta_apply's analogues — staleness/root/ancestry guards — *are* covered by delta_apply_test.rs.)

- **L-2 — Revert's "unreachable source" refusal arm is untested.** `delta_apply.rs:111-119` refuses reverting a commit not reachable from HEAD; every revert test uses on-branch sources. The arm is a two-line guard; behavior is code-verifiable, but a regression here would silently widen revert reach and nothing would fail.

- **L-3 — Shell warning count deviates from the implementation report.** Report states "139 pre-existing warnings" accepted; measured `octavius-tauri-shell` **lib test target alone emits 226 warnings** (plus example targets with further duplicates; raw warning-prefixed lines = 271 across all `--all-targets` compilation units). Exit is 0 with 0 errors, so the compile claim holds, but the accepted-baseline number in the report cannot be reproduced as written and should be corrected or its counting basis documented.

- **L-4 — Tauri `Published` response can coexist with an internal error.** If `hydrate_and_broadcast` fails after native publication (e.g. `sync_project_assets`/`sync_preview_matte` error), the command returns `Err(internal)` even though the commit is already durable and the `.octavius` sync may be partially applied; the authoritative state on disk is the engine's, and a caller that "retries" a revert without `expected_head_commit_id` would publish a second revert commit. The `.octavius` sync failure itself is silently swallowed (`let _ = atomic_write(...)`, `commands/vcs.rs:683-685,701-703`). Behavior is deliberate ordering (publication-before-claim), but the failure mode is under-specified for callers; recorded for decision.

### INFO

- **I-1 — Error-message token imprecision.** The directive phrase "…UnsupportedResolutionScope…" does not appear literally in the produced message: `ResolutionError`'s `Display` (`resolution.rs:29`) renders "No path-aware resolution arm exists for conflict … at path …; merge was NOT published". The `InvalidData` kind and the `"Resolution failed (nothing published): "` prefix do hold (both `delta_apply.rs:155` and `combine.rs:153`), and `resolution_scope_test.rs:85` passes via the `|| msg.contains("resolution arm")` disjunct. The specificity contract is met; the token name in docs is not.
- **I-2 — Redundant guard disjunct** at `delta_apply.rs:110` (`|| our_head_id == source_commit_id`) duplicates what the inclusive `all_ancestors` already provides; harmless defensive duplication.
- **I-3 — `verify_render_dependencies` wire shape.** Tauri passes a single `request` argument with `#[serde(default)] asset_dir` (`commands/vcs.rs:775-790`), i.e. the JS call must be `{ request: { asset_dir? } }`, not a flat `{ asset_dir? }`. No editor-side caller exists yet to arbitrate; flagging for the Phase-6 integration audit.
- **I-4 — Manifest absence assertions.** No test asserts *absence* of LUT/effect/transition entries in a built manifest; the exclusion in `render_manifest.rs:16-18,72-133` is source-verified (only five kinds are ever constructed) but is not test-pinned.
- **I-5 — `CommitObject.render_manifest_id`** remains `None` at all creation sites (`objects.rs:211,217`); manifest stamping deferred as documented; digest recomputed on demand — drift impossible by construction, pinning is a future-milestone product decision.
- **I-6 — No success before publication** verified at both layers: engine publishes then returns `Ok(DeltaResult::..)`; Tauri mutates store/file/revision only after `Ok` (`commands/vcs.rs:671-721`); `Conflict` arm mutates nothing.
- **I-7 — Suite exit code artifact.** Piped invocations of `cargo test … | Select-String` reported process exit 1 despite all-pass output; re-measured cleanly (`EXIT=0`). Harness behavior, not a product defect.
- **I-8 — Line-limit status of phase files** all compliant; the two pre-existing 320–400-line warnings in scope files (`resolution_scope_test.rs` 367, `merge_publication_validation_test.rs` 332) predate this phase and did not grow.

---

## What could NOT be verified honestly

1. That `"UnsupportedResolutionScope"` literally appears in the runtime error string — it does not (I-1); only the source-level variant name exists. Any claim otherwise would be false.
2. The exact "139 pre-existing warnings" baseline — measured 226 for the lib-test target alone; the figure's provenance is unknown to this audit (L-3).
3. Runtime behavior of the new Tauri commands against a live UI (hydration, emission, `.octavius` sync) — there is no command-State test harness in-repo (stated limitation, confirmed: no `mock_app`/command harness under `apps/desktop/src-tauri/src/tests/` for VCS commands). Verification is compile-level plus `map_vcs_err` unit tests plus engine-level behavior.
4. The editor-side TypeScript contract for the new commands (out of scope per the report; Phase 6 owns presentation).
5. That a retry-after-partial-failure cannot duplicate a revert without `expected_head_commit_id` — that is a design property, not a measured defect (L-4).

## Residuals for decision (not fixed here, not in scope to fix)

- R-1 (from L-1/L-2): add engine-level refusal tests for combine ambiguous/unrelated bases and for revert of an unreachable source (Phase 5+ test-hardening candidate).
- R-2 (from I-1): align reported/expected error token (either document Display text or include variant name); amend the implementation report wording.
- R-3 (from L-3): re-baseline the shell warning count in the phase documentation to a reproducible number, with the counting basis stated.
- R-4 (from L-4/I-3): specify retry semantics and hydration-failure handling for the new delta commands before UI wiring lands in Phase 6.
- R-5 (from F): F-4 / F-12 remain open by design; no new arms introduced; status quo preserved.
- R-6 (from C/I-4): optionally pin a manifest-absence test (no LUT/effect/transition kinds) in a future hardening pass.

## Sign-off boundary

This audit is an input to the acceptance decision; it is **not** acceptance. Acceptance — including the verdict above being adopted, amended, or rejected — remains the directive session's recorded decision. All file:line references were verified against the working tree at HEAD `189f806e` with Phase 3/4 content uncommitted and nothing staged. No files were modified by this audit; this document is the sole artifact produced.

---

## Remediation addendum (2026-11-09, by the directive session)

- I-1 / contract wording — confirmed: the enforced contract is InvalidData + "Resolution failed (nothing published): <Display>", and Display renders "No path-aware resolution arm exists for conflict …" (not the enum name). Specificity requirement is honored as written.
- L-1 (no engine-level ambiguous-base fixture through combine_branches) — disposition: accepted as advisory; unit tests exist in merge/merge_base.rs; the wiring is a 5-line call site documented in PHASE_4_IMPLEMENTATION_REPORT; no contrived history will be built for ceremony.
- L-3 (warning count reproducibility) — implementation report corrected to not pin a single number.
- L-4 (post-publication hydration failure semantics) — documented in PHASE_4_IMPLEMENTATION_REPORT §Known limitations: publication already succeeded; UI must refresh from VCS; re-save is idempotent.
- L-2 (whole-arm coverage gaps in revert/pick refusals) — accepted as documented LOW residuals.
- Measurement after phase gate: suite 675/675; line scan 196/185/11 warnings/0 violations; shell check exit 0; HEAD 189f806e; nothing staged/committed/pushed.
- Directive session ruling: Phase 4 accepted at engine+persistence level; Phase 5 authorized.
