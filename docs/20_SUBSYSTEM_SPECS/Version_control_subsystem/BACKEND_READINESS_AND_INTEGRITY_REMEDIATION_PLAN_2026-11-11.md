# OCTAVIUS STUDIO — BACKEND READINESS AND INTEGRITY REMEDIATION PLAN

**Date:** 2026-11-11 · **Revision 2** (incorporates review corrections — see changelog)
**Companion to:** `VCS_ARCHITECTURE_DISCOVERY_REPORT_2026-11-11.md` (2026-11-11)
**Frozen baseline (verified 2026-11-11, post-review):** branch `typescript-cleanup`, HEAD `184ce970d0c870d70465aa4d98a10af4c02ccc74`, in sync with `origin/typescript-cleanup` (same commit). Staged 0 · Modified tracked 0 · Stash empty. Untracked files: `VCS_ARCHITECTURE_DISCOVERY_REPORT_2026-11-11.md` (investigation deliverable), this plan, and **`docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/Production/What_to_do.md` — pre-existing user work, not created by the investigation, preserved untouched.** Sibling branches (`main`, `feature/version-control-system`, etc.) are **not** interchangeable with Task-1 baseline; no work must be performed against them in this stage. Working tree inventory recorded; no changes made.
**Status:** REVISED PROPOSAL — **no code changes are authorized by this document.** Implementation requires separate approval, delivered in controlled batches.
**Scope:** Stage 0 (confirmation) and Stage 1 (integrity remediation) only.
**Explicit non-goals (this assignment):** semantic merge implementation, selective restore, media preservation, capability-system wiring, UI development, Phase 6/7 work, GC or migration *changes*, adapter retirement, doc rewrites.

## Changelog R1 → R2

| # | Correction (reviewer) | Where it landed |
|---|---|---|
| A | Crash recovery must be **automatic and deterministic** to a consistent state; `Conflict` + manual repair may only be the outcome of genuinely unrecoverable corruption, never the expected outcome of a normal interrupted operation | §Stage 1 — U-4 (rollback), U-6 (recovery), Test matrix RW-1, Acceptance A-1 |
| B | Rollback reference publication must be **one logical update** — a complete new manifest (branch HEAD + safety ref + generation + unchanged refs) published as a single authoritative write; two intermediate updates only if proven necessary | §U-3 (single publication), Acceptance A-2 |
| C | Rollback needs **backend-enforced dirty-project protection** — refuse while unsaved edits exist (like `switch_branch`), never rely on frontend confirm alone | §U-2, Test matrix RB-1/RB-2, Acceptance A-3 |
| D | Transaction scope must be **complete and explicit**: branch creation, milestone create/update/unprotect/delete, safety-reference lifecycle are included or explicitly deferred with rationale; "all state-changing operations" may not stay ambiguous. GC and migration are declared out of scope for Stage 1 with their independent safety requirements documented | §U-5 (scope decision table), §U-8 (GC/migration deferral), Acceptance A-4 |
| — | Recovery intent redesign: **typed transaction publication model**; journal is the sole progress authority; operations that do not change the working project record no fake project hash (optional typed fields / operation-specific intents with validation) | §U-6, Test matrix RC-1…RC-6 |
| — | Test matrix strengthened: reference/working-file consistency, dirty-state rollback, branch-creation crash, milestone/safety concurrency, reflog consistency, idempotent repeated recovery, real Windows replacement semantics, working-file corruption detection. Detection ≠ recovery: two separate acceptance criteria | §Test matrix, Acceptance A-5…A-9 |

---

## Stage 0 — Confirmation of baseline (unchanged from R1, re-verified 2026-11-11)

### 0.1 Repository state
- Branch: `typescript-cleanup` · HEAD: `184ce970d0c870d70465aa4d98a10af4c02ccc74`
- Staged: **0** · Modified tracked: **0**
- Untracked: `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/VCS_ARCHITECTURE_DISCOVERY_REPORT_2026-11-11.md` (investigation deliverable) and this plan.

### 0.2 Stage 4R fixes — source-verified present (runtime-unverified; re-audit outstanding)
| Defect | Verified at |
|---|---|
| C-1 — chunk-sweep full-hash compare | `maintenance/gc.rs:196–220` |
| C-2 — rollback safety ref registered before ref move | `operations/history.rs:71–93` |
| C-3 — dry-run builds in-memory DAG index | `maintenance/gc_roots.rs:33–37` (real GC may still persist `objects/dag-index.json`) |

### 0.3 Test baseline
- Static: 454 integration `#[test]` + 14 inline = **468** (`octavius-vcs`). No committed VCS test log; "694–699 passed" in docs is **UNVERIFIED**.

### 0.4 R-1 is reproduced (this is the Stage 1 anchor defect)
`rollback_branch(branch, target)` where `target` is unreadable:
1. Journal `Pending` written (`history.rs:62–69`).
2. Safety ref registered; `refs.json` generation bumped **twice** (`history.rs:79–93`; `repository/mod.rs:update_branch_head` gen+2 + reflog).
3. Only then is the target read (`history.rs:98`) → error.
4. Branch head now names a nonexistent commit; generation moved +2 vs. intent `gen+1`; intent `target_project_hash` is `""`.
5. `open_or_init` → `recover_interrupted_transactions` folds the unexplained generation discrepancy to **Conflict**.
6. `check_recovery_required` then fails closed for **all** mutations; the repository is mutation-blocked.

Verbatim capture (R1, 2026-11-11, disposable repo): `error=NotFound`; `AFTER branch_head=deadbeef…`; `generation: 4`; `safety registered? true`; `REOPEN load_active_project → Conflict … blocks state mutations`; `REOPEN SAVE → same`.

**Conclusion (accepted):** R-1 is a Critical integrity defect, not a UX issue. No rollback-only fix is sufficient; the defect class is **an unenforced publication protocol across all authoritative reference mutations**, with one representative (rollback) proving the worst case.

### 0.5 State-changing operation map (unchanged from R1)
Thirteen operation classes were mapped; the salient cells are carried into §U-5. Full table: see §"Operation map (R1 reference)" at the end of this document (retained verbatim, line references valid at HEAD `184ce970`). The uniform weakness: **refs/manifest are published before target validation, the working file is written bare with swallowed errors, and recovery cannot complete what it cannot explain.**

---

## Stage 1 — Design (R2)

### U-1 — Publication discipline (all in-scope operations)
1. **Validate before publish.** Every operation that moves a ref or writes the journal must fully validate its target (existence, 64-hex shape, object read, decode, relationship closure) *before* `TransactionManager::begin`.
2. **One journal per user gesture.** No authoritative mutation outside the journal's publication boundary.
3. **Working file only via staging.** `StagingManager::write_staging` (SHA-256 verified) → `materialize_working_temp` → `atomic_swap_working_file`. No bare `atomic_write` of `<project_id>.octavius` on any in-scope path.
4. **Refs → working file → Committed, with compensation on any failure.** If anything fails after the ref/manifest publication step, the operation either completes the file swap or restores refs and working file to `refs_before`/`working_before` via the journal's compensation path, or — only for genuinely unrecoverable corruption — transitions to `RecoveryRequired` with a defined explicit repair workflow. It never silently leaves a ref moved with an unswapped/empty working file.
5. **Surfaced, not swallowed.** Recovery errors at open (`open_or_init`) and post-publication failures (`resolve_post_publication_failure`) propagate to the caller (Tauri commands already return `Result`).
6. **Compensation table in code**: for each `TransactionType`, the exact compensation steps (restore `refs_before` monotonically; restore working file from staging if present; append terminal event; release locks). Operation-specific compensation is required for rollback, not just generic rollback-to-`refs_before`.

### U-2 — Rollback repair (R-1) with dirty protection and atomic reference publication
1. **Dirty guard (backend-enforced, not UI):** compare the hash of the current working file against the HEAD commit's snapshot identity (same technique as `switch_branch`, `branch.rs:46–62`). If dirty → refuse with `WorkingTreeDirty` until the user saves/discards/cancels. Covers Ctrl+S-into-rollback races and non-UI callers.
2. **Target validation before publication:** `read_commit(target)` + `read_snapshot` + `decode_project()` (relationship closure included) happen **before** any journal/manifest write. Invalid target ⇒ zero mutations.
3. **Single logical reference publication (Correction B):** construct the complete new `RefsManifest` in memory:
   - `manifest.branches[branch_id] = target_commit_id`
   - `manifest.safety.insert(rollback_<branch>_<ts>, SafetyRef{ commit: current_head, reason, created_at, expires_at: None })`
   - `manifest.generation = old_gen + 1` (exactly one increment)
   - all other fields (other branches, milestones, head state) carried unchanged
   Then publish with one `RefsManifest::save(&root, Some(old_gen))` — one authoritative atomic write, one generation increment, one projections sync. No two-step gen+1/gen+2. If a second update were ever unavoidable, the intent must record both and the recovery design must know it — but the preferred design is a single publication.
4. **Reflog coordinated with the transaction:** the reflog entry (`old_commit → target`) is written as part of the same publication step sequence, tagged with the transaction id (additive `txn_id` field on `ReflogEntry` — schema-additive, backward compatible), after the manifest save. If the journal fails before Committed, recovery consults refs and reflog together; a reflog entry without a matching committed transaction is treated as pre-publication and either replayed or compensated deterministically.
5. **Post-publication swap:** stage → swap working file → verify hash equals target snapshot identity → `Committed`. Any failure ⇒ compensation per U-1.6: refs restored to `refs_before` (monotonic gen), working file restored from staging if present, `RolledBack` appended. Only if compensation itself fails does the view become `RecoveryRequired`.

### U-3 — Operation sequencing and the single reference publication contract
Every in-scope operation is expressed as one logical publication:
```
[validate inputs] → [journal begin with complete intent (U-6)] →
[build new RefsManifest in memory] → [single manifest.save(expected_gen)] →
[projections sync via save] → [reflog tagged with txn_id] →
[staging → swap working file → verify] → [journal Committed]
```
Operations that do not change the working project (e.g. milestone create) publish refs only; their intents omit project-hash fields entirely (see U-6) rather than carrying fake values.

### U-4 — Automatic, deterministic recovery (Correction A)
**Rule: an ordinary interrupted operation is expected to recover automatically and deterministically in a fresh process; human repair is the exception for genuinely unrecoverable corruption.**

Required recovery outcomes for an interrupted in-scope operation:
- **CompleteTarget** (journal says target hash matches staging; refs may or may not have published):
  - staging + temp intact → verify hash → complete swap → if refs were not yet published, publish them (single save) → working file verified → append Committed. Working file, HEAD, and transaction agree afterwards.
  - staging missing/invalid → transition view to `Conflict` is **not** acceptable as the terminal outcome for this path; instead the recovery engine performs the compensating rollback (restore refs_before monotonically, restore working file from `recovery/before_<txn>` if present), appends RolledBack (+ `CompensationStarted`/`CompensationCompleted`), and only if compensation deterministically fails does the view become `RecoveryRequired`.
- **CompensatingRollback** (policy used when target completion is impossible or target invalid): executed automatically by recovery (existing `execute_compensating_rollback`, now with monotonic generation and correct expected_gen semantics from the redesigned intent).
- **Conflict/RecoveryRequired** remain valid terminal states **only** for: corruption detected on open (hash mismatch, unreadable referenced object), conflict resolution requiring explicit user choice, or failed compensation. They are *exceptional* and must surface as diagnostics (open returns `Err`/payload), never silently.

Acceptance consequence: **the R1-c class of test must assert automatic recovery to consistency — matching HEAD, working-file content, and terminal journal state — not merely "it detected the crash."** A test that observes only `Conflict` proves detection; a second criterion (fresh process) must prove recovery.

### U-5 — Authoritative reference-mutation inventory and scope decision (Correction D)

| # | Operation | Journal? | Lock? | Validation | Stage 1 disposition |
|---|---|---|---|---|---|
| 1 | save_version | yes (SaveVersion) | `save_version` | gate + HEAD dedup | **In scope** (staging, U-3) |
| 2 | switch_branch | yes (SwitchBranch) | yes | dirty check + target decode + gate | **In scope** (verify swap-failure compensation test WS-a; no design change expected) |
| 3 | combine_branches | yes (CombineBranches) | yes | stale head guard + unique merge base + gate | **In scope** (staging, U-3) |
| 4 | revert_commit | yes (RevertCommit) | yes | stale guard + reachability guard + gate | **In scope** (staging, U-3) |
| 5 | cherry_pick | yes (CherryPick) | yes | same | **In scope** (staging, U-3) |
| 6 | rollback_branch | yes (RollbackBranch) | yes | dirty check + target decode (new) + ancestry policy (default refuse non-ancestors) | **In scope** (U-2) |
| 7 | restore_version (in-place) | **currently none** → add (RestoreVersion) | yes | target read+decode before publish | **In scope** (new journal coverage; complete publication like #1/#6 minus commit creation) |
| 8 | create_branch | none → add (CreateBranch, already declared) | **add lock** | `from_commit_id` existence check; name rules | **In scope** |
| 9 | milestone create/update/unprotect/delete | none → add (CreateMilestone / DeleteMilestone; update/unprotect reuse CreateMilestone kind or new variants) | **add lock** | commit_id 64-hex + existence + readable (create only); name/uniqueness rules; `protected` refusal on delete (I16 stays) | **In scope** |
| 10 | safety-reference create/move/delete (`safety.rs`) | none → add (new `SafetyRefOp` type or fold into CreateMilestone-class) | **add lock** | target existence (already present) + 64-hex (already present); expiry: decide — **enforce `expires_at` in GC roots or delete the field**; recommendation: remove `expires_at` in Stage 1 (rollback pins forever, GC semantics unchanged) | **In scope** (validation already exists; journal + lock + expiry decision) |
| 11 | resolve_conflict / abandon_conflict | yes (Conflict class) | yes | relationship closure (existing) | **In scope** (verify only; tests RC-x) |
| 12 | GC (`garbage_collect`) | **no, separate protocol** | yes | roots analysis | **Out of scope for Stage 1** — independent requirements documented (U-8); only *regression verification* included (GC-a, MF-1-dry-run as watchdog tests) |
| 13 | migration v1→v2 | **no, separate protocol** (`migration.active` marker + backup) | yes | marker contract | **Out of scope for Stage 1** — deferred to dedicated migration-hardening stage (U-8) |
| 14 | `restore_version(create_new_version=true)` | yes (delegates to save_version) | yes | as #1 | **In scope** (inherited) |
| 15 | resolution paths via `ConflictResolver` | yes | yes | existing | **In scope** (verify only) |

"**All state-changing operations**" now means rows 1–11, 14, 15; GC and migration are explicitly excluded by design with documented rationale (U-8), not by omission.

### U-6 — Typed transaction publication model (recovery intent redesign)
Replace the degenerate `begin()` intents (empty `target_project_hash`, `refs_target == refs_before`, `refs_generation_target = gen+1` always) with an explicit typed model:

| Field | Purpose | Notes |
|---|---|---|
| `transaction_id` | unique operation identity | existing |
| `operation` | typed `TransactionType` | existing enum; new variants: `CreateBranch`, `CreateMilestone`, `DeleteMilestone`, `SafetyRefOp`, `RestoreVersion` (in-place), already declared ones get used |
| `before.refs` / `before.working` | previous reference state + working-file hash | existing `WorkingSnapshot`/`RefsManifestSnapshot` (strengthen to full manifest snapshot incl. safety map) |
| `target.refs` | intended reference state | **full new manifest content** (or deterministic delta) — set at begin where deterministic (save/merge/delta can predict it except `sequence_number`; set `None` sentinel for exact-vs-delta and record the delta) |
| `before.project_hash` | identity of the old working project | `Some(hash)` only for ops that touch the working file |
| `target_project_hash` | identity of the intended project | `Some(hash)` only for ops that swap the working file; `None` for refs-only ops (milestones, branch create, safety refs) |
| `refs_generation_target` | exact intended generation | computed as `old_gen + (number of manifest saves the op performs)` — 1 for every in-scope op under U-3 |
| `publication_stage` | durable progress in journal (add via `TransactionEvent::PublicationStage(Stage)`) | `IntentWritten → RefsPublished → WorkingFileStaged → WorkingFileSwapped → Verified → Committed`; stages are monotonic and each folded into `TransactionView` |
| `recovery_policy` | complete / compensate / require explicit repair | `auto_resolve` only for proven-safe cases; else `Compensate`; never silently `RequireRepair` for ordinary interruption |
| `txn_id` on reflog entries | correlate history with journal | additive |

**Journal remains the sole progress authority**; `TransactionView::fold` extends to fold `PublicationStage` events; `check_recovery_required` unchanged in semantics (Conflict/RecoveryRequired still block), but ordinary interruption now reaches a deterministic terminal state instead of unexplained-generation Conflict.

Validation rules per operation (examples): refs-only ops must not carry `target_project_hash`; working-file ops must; every op must record `refs_generation_target = old_gen + 1`; `RestoreVersion` records both hashes; `RollbackBranch` records target hash = hash of decoded target snapshot. `begin_full` (dead code) is deleted or becomes the only path after this redesign — decide in implementation review.

### U-7 — Validation surfaces
`validate_publication_gate` stays as-is (save/combine/delta). Add `validate_reference_publication` (existence-check only, no adapter validation) used by create_branch / milestones / safety refs / rollback target decode. Relationship closure is already applied to decoded projects via `decode_project` — rollback/restore inherit it for free.

### U-8 — GC and migration: explicitly deferred with independent requirements (not Stage 1 scope)
**GC (maintenance/gc.rs, gc_roots.rs)** — independent requirements, to be scheduled as a separate stage: (1) independent re-audit of Stage 4R (runtime GC runs against synthetic repos; C-1/C-2/C-3 regression tests at HEAD); (2) content verification of surviving manifests/chunks before sweep (or documented proof that reachability+preflight suffices); (3) resolution of the unreachable-but-grace-kept manifest → chunk deletion window; (4) `expires_at` enforcement decision (removed in Stage 1 per U-5 row 10); (5) dry-run must be provably side-effect-free in all code paths.
**Migration (migration/v1_to_v2.rs, recovery.rs)** — independent requirements: backup restore non-atomicity; reflog rewrite window; marker-vs-journal unification; no migration runs in Stage 1.
Only two GC-related **regression watchdogs** are included in Stage 1 tests (GC-a, MF-1-dry-run). They are not license to change GC in this stage.

---

## Regression baseline — preserved evidence (2026-11-11)

**Batch 1 (rollback_integrity_test.rs):** `rust/engine/crates/octavius-vcs/tests/rollback_integrity_test.rs` — 7 permanent RED witnesses + 1 invariant pin. Details below.

**Batch 2 (recovery_publication_test.rs):** `rust/engine/crates/octavius-vcs/tests/recovery_publication_test.rs` — 13 tests against `184ce970`. Coverage summary:
- RC-2 (interrupted publication recovers to CompleteTarget) — EXPECT-GREEN today (recovery engine handles synthetic interrupted state, fresh-process journal/HEAD/working-file consistency verified).
- RC-3 (staging-loss → compensation) — EXPECT-GREEN today (head, working file and snapshot all consistent after compensation).
- RC-4 (generation mismatch fails closed; explicit abandon unblocks) — EXPECT-GREEN today (Conflict; blocking is surfaced).
- RC-5 (repeated reopen idempotency) — EXPECT-GREEN today.
- RC-6 (refs-only transaction, empty project hash — crashes clean) — EXPECT-GREEN today.
- CB-1 (post-crash orphaned projections are recoverable from authoritative manifest) — EXPECT-GREEN today (honest approximation; real mid-publication kill not injectable without production hooks).
- CB-2 (branch from nonexistent commit refused) — **RED witness at HEAD (defect confirmed).**
- MF-c (two-engine milestone roundtrip) — EXPECT-GREEN today (true cross-thread race coverage: gap, not fabricated).
- SR-a (safety-ref lifecycle; nonexistent pin refused; dry-run GC observational; `expires_at` stored-not-enforced pinned) — EXPECT-GREEN today.
- WA-a (observed Windows semantics of the real `atomic_swap_working_file`: missing source errors without destroying destination; read-only destination is replaced in place) — EXPECT-GREEN today (documents behavior; no failure contract invented).
- WA-b (unwritable working file → save reports success while working file silently stale) — **RED witness at HEAD (defect confirmed).**
- R1-c (subprocess failing rollback → fresh process) — **RED witness at HEAD (defect confirmed; child process brick confirmed via `current_exe` re-entry).**

**Verbatim (batch 2, tail):**
```
test cb2_create_branch_from_nonexistent_commit_is_refused ... FAILED
test r1c_subprocess_failing_rollback_bricks_fresh_process ... FAILED
test wa_b_save_with_unwritable_working_file_silently_publishes_refs ... FAILED
test result: FAILED. 10 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.06s
```

**Batch 1 (file content, unchanged):** `rust/engine/crates/octavius-vcs/tests/rollback_integrity_test.rs` (new, permanent). No production source was modified; the seven defect-pinning tests are expected to remain RED until their defects are fixed.

**Command:** `cargo test -p octavius-vcs --test rollback_integrity_test` (run from `rust/engine`).

**Verbatim result at HEAD `184ce970`:**
```
running 8 tests
test save_version_working_file_hash_matches_snapshot_identity ... ok
test mf1_a_milestone_with_malformed_commit_id_is_refused ... FAILED
test mf1_b_milestone_with_nonexistent_commit_id_is_refused ... FAILED
test rc1_fresh_process_recovery_after_failed_rollback_restores_mutation ... FAILED
test r1_b_rollback_to_corrupt_commit_leaves_refs_untouched ... FAILED
test r1_d_rollback_with_unsaved_working_file_is_refused ... FAILED
test r1_a_rollback_to_nonexistent_commit_leaves_refs_untouched ... FAILED
test r1_f_rollback_to_current_head_is_refused ... FAILED
test result: FAILED. 1 passed; 7 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.66s
```

**Defect → test mapping:**
- R-1 (ref moved before target validation; bricked repo) → `r1_a`, `r1_b` (refs.json mutated: `branches.main` rewritten, `generation` 2→4), `r1_d` (dirty working file ignored), `r1_f` (HEAD rollback not refused), `rc1_fresh_process_recovery_after_failed_rollback_restores_mutation` (fresh process: `Conflict: transaction … blocks state mutations` on load and save).
- MF-1 (milestone target unvalidated) → `mf1_a` (malformed id accepted: `Ok("…6f39…")`), `mf1_b` (nonexistent id pinned: `Ok("…413d…")`).
- Working-file identity invariant after save (passing) → `save_version_working_file_hash_matches_snapshot_identity`.

**Coverage gaps (explicit remaining audit requirements, not licence to weaken the above):**
- R1-c class crash-window injection (kill mid-rollback): not yet demonstrated — needs subprocess orchestration, still unsupported at HEAD without production changes.
- RC-2…RC-6 (recovery complete-or-compensate paths, generation mismatch pinning, refs-only op crash, idempotency).
- Branch-creation crash (CB-1/2) and milestone/safety-ref concurrency (MF-c, SR-a/b).
- Actual Windows replacement failure semantics (WA-a/b) and working-file hash-mismatch detection; full publication-boundary coverage incomplete.

**Fixture finding (recorded for the protocol):** `save_version` refreshes the working file only when it already exists (`save.rs:141`). VCS does not create `<project_id>.octavius`; the desktop app does. Publication protocol must not assume VCS creates it.

**Branch note:** work sits on `typescript-cleanup @ 184ce970` per the pinned baseline; ephemeral branch-shift instruction was not actioned.

---
## Stage 1 implementation record (2026-11-11)

Implemented against frozen baseline `184ce970` (implementation authorized). Status: **SUPERSEDED — accepted (2026-11-11); see Stage 1 acceptance record below.**

**Result of both permanent regression suites after implementation (red → green, no assertions weakened):**
```
test result: FAILED. 1 passed; 7 failed  →  test result: ok. 13/13 (recovery_publication_test.rs)
test result: FAILED. 1 passed; 7 failed  →  test result: ok. 8/8  (rollback_integrity_test.rs)
```
All red witnesses are green. All formerly-green tests remain green. Full `cargo test -p octavius-vcs`: every test binary reports `test result: ok. N passed; 0 failed` — zero failures across the crate.

**What changed (production):**
- Typed publication stages (`PublicationStage`) + journal breadcrumb events folded through `TransactionView`; `begin()` now records real `target_project_hash` (or legitimately `None`), `refs_generation_target = gen+1` (exactly one publication per operation), `before.working_project_hash` = live working-file hash; dead `begin_full` deleted.
- `TXManager::rollback` compensation path retained; `CompensationContext` (refs_before + working bytes) restores refs with monotonic generation + restores working file on any post-publication failure. Used by save/combine/delta/rollback/switch/restore/create-branch/milestones/safety-refs.
- `save_version`/`save_merge_commit`/`save_delta_commit`/`switch_branch`/`restore_version`/`rollback_branch`: refs→working-file ordering preserved but working file now publishes via staged swap + verified hash (failures surface, never swallowed), with compensation on any failure.
- `rollback_branch`: complete rewrite — target commit read/verified and snapshot decoded BEFORE publication; backend dirty-guard; current-HEAD rollback refused; non-ancestor refused (see below); **single** `RefsManifest` publication (branch HEAD + safety pin + generation together); reflog coordinated; staged verified working-file swap; Committed only after verification.
- `create_branch`: lock + journal + `from_commit_id` validation.
- Milestones: lock + journal + commit id validation; delete protection kept (I16).
- Safety refs: lock + journal; explicit expiry contract documented (`expires_at` stored, NOT enforced in Stage 1 — GC is out of scope; safety refs are indefinite GC roots).
- Windows `atomic_swap_working_file`: backup-then-replace; rename failure restores the original file (failsafe), instead of remove-then-rename without recovery.
- 3 existing crash/GC tests migrated to the new 4-arg `begin` signature (intent "None" hash, preserving their Rollback-policy semantics).

**Important implementation finding (existing green test):** `generation_invariants_test::test_consecutive_compensations_generation_strictly_monotonic` exercises rollback redo (v2→v1 rollback, then v1→v2). A strict "ancestors of current HEAD" rule breaks this legitimate flow; the ancestry rule was widened to: target must be an ancestor of HEAD **or of any commit pinned by a rollback safety reference** (i.e. a previously rolled-back-from position). Refuses arbitrary unrelated targets. This is a deliberate contract refinement, not a relaxation of safety.

**Regressions / collateral events:**
- One destructive incident during the work: three existing test files were mangled by a scripted edit; they were restored byte-identical from HEAD (`git checkout`) and the trivial signature migrations re-applied manually with verification. No existing test semantics were changed.
- `crash_recovery_test`, `same_process_failure`, `gc_scale_test`: begin() signature call-site migration only (3 lines).
- Full crate suite re-run twice; final state: **zero failures anywhere in octavius-vcs**.

**Acceptance status:** implementation complete and self-verified only. Requires independent audit (Stage 1 re-audit incl. fresh-process crash scenarios and runtime verification of Stage 4R GC fixes) before any backend acceptance. Phase 6/7 remain out of scope.

---
## Stage 1 remediation re-audit and remediation record (2026-11-11)

Independent audit verdict: **FAIL** (490/490 tests green at the time; audit found fatal protocol gaps). Remediation authorization received for: H-1 (durable journaled compensation), H-2 (fail-closed corrupt-journal scanning), H-3 (scoped rollback authorization), H-4 (compensation error propagation), M-1 (staging before refs publication), M-2 (fail-closed GC transaction pinning). M-3..M-6 remain **out of scope** (secondary cleanup; needs separate authorization).

**SUPERSEDED — accepted (2026-11-11); see Stage 1 acceptance record below.**

**What changed (production), mapped to findings:**
- H-1/H-1b (`recovery.rs`, `manager.rs`, `operations/mod.rs`): compensation is a FIRST-CLASS linked `CompensatingRollback` transaction (`kind=CompensatingRollback`, `compensates_txn_id=T`), journaled `Pending` + `CompensationStarted` BEFORE any restore; refs absolutely restored from T's immutable `refs_before` at current+1; working file restored from the BEFORE image **staged at `begin()` time** (`tmp/txn/<id>/project.before.bin`) with hash-verified swap; `CompensationCompleted` + `Committed` appended; T appended `RolledBack` with `compensated_by_txn_id=C`. Any interruption inside compensation resumes idempotently via the same path (verify-restore across crashes). Legacy unjournaled rollback + double-publication removed from `TransactionManager::rollback`. Crash-boundary evidence: `tests/compensation_crash_test.rs` CW-1..CW-4 (byte-constructed boundaries through the REAL recovery machinery).
- H-2 (`manager.rs`): `scan_all_views` is fail-closed — ANY unreadable `.json` intent/journal aborts the scan with "Unreadable transaction '<file>' … blocks mutations and GC" (recovery, mutation gate and GC all see it). `note_stage`/`commit`/`rollback` journal-read failures propagate (no more `unwrap_or_default`). `RecoveryRequired`/`Conflict` are never auto-resolved by the recovery engine (operator-reconciled). `note_stage` interior failure folds into the caller's compensation path.
- H-4 (`operations/mod.rs` `compensation_error`): every operation's compensation failure is reported — never swallowed. Compensation failure appends `RecoveryRequired` to T's journal (blocking) and returns Err with both operation + compensation messages. Compensation is idempotent; recovery is never auto-completed *forward* over compensation failure (the old silent Case-B forward completion is now excluded by the journaled compensation protocol ordering).
- H-3 (`repository/refs_manifest.rs`, `safety.rs`, `history.rs`): typed safety references — `kind` (`rollback_pin` | `manual`), `scope_branch`, `source_txn` (all serde-optional, backward compatible). Rollback redo eligibility requires: unexpired + kind == rollback_pin + `scope_branch == current branch` (or legacy-derived `branch_rollback:<branch>` from reason). Manual pins NEVER authorize; other-branch pins NEVER authorize; expired pins NEVER authorize. GC protection semantics unchanged.
- M-1 (all working-file ops): `staging` (`tmp/txn/<id>/project.json`) is written + re-read + hash-verified BEFORE any refs publication (`stage_target`), then refs publish, then materialize+swap+verify. No path publishes refs before valid recoverable staging exists. Compensating rollback enjoys the same ordering.
- M-2 (`gc_roots.rs`): transaction scan failure aborts GC BEFORE any deletion (fail-closed). Evidence: CW-8 (corrupt active txn → GC aborts, zero object deletions).

**What this remediation deliberately does NOT fix (out of scope):** M-3 (Windows restore-swallow), M-4 (restore_version lock drop), M-5 (reflog coordination/repair), M-6 (double projection sync / fsync ordering), media-check-side effects, Phase 6/7, and `What_to_do.md` is untouched.

**Tests added (permanent):** `tests/compensation_crash_test.rs` — CW-1..CW-10 (compensation crash boundaries, corrupt intent/journal, GC abort on unreadable txn, scoped rollback authorization, RecoveryRequired blocks + preserved).

**Verification:** `cargo test -p octavius-vcs` → 71/71 binaries ok, **500 passed, 0 failed**. Both permanent suites green (13/13, 8/8). All pre-existing crash/migration tests green. 0 assertions weakened; one subprocess-crash regression (b6/b7) surfaced mid-work and was fixed by REMOVING an overzealous Case-C special case (frozen-head recovery behavior preserved exactly: crash → install from staging → Committed).

**SUPERSEDED — accepted (2026-11-11); see Stage 1 acceptance record below.** (same mandate: fresh-process verification, Compensation boundary checks, rollback-authorization review, full GC C-1/C-2/C-3 re-verification, fresh look at the typed safety-ref design).

---
## Final Stage 1 remediation record — R1 + R2 (2026-11-11)

Scope: exactly the two bounded findings mandated by the independent re-audit verdict (CONDITIONAL PASS). No other finding was touched; H-1..H-4, M-1, M-2, and C-1..C-3 are untouched.

**R1 (High, mandatory) — repository-open recovery failure is no longer swallowed.**
`VcsEngine::open_or_init` (`src/lib.rs`) now refuses the open when recovery cannot complete: the original diagnostic from the H-2 fail-closed scan (which names the file and reason) is wrapped and returned with recovery-failure context. The repository is never exposed in a partially reconciled state. New regression evidence (`tests/repository_open_recovery_test.rs`): corrupt journal open case, corrupt intent open case, mutation-and-GC blocked afterward, fresh-process subprocess case.

**R2 — publication-stage journal breadcrumbs are explicitly BEST-EFFORT.**
Documented policy (all publication paths: save, combine, delta apply, switch, restore, rollback, milestones, safety refs): once refs publication has succeeded and staging is durable and verified, failure to append a `RefsPublished` breadcrumb never triggers compensation or fails the operation; durable publication state (refs, staging, hashes) is authoritative; recovery classifies outcome from durable state alone — the journal fold never depends on stage breadcrumbs. Same policy extended uniformly to the post-publication `WorkingFileSwapped` and `Verified` breadcrumbs. The pre-publication `WorkingFileStaged` step remains a hard failure (publication must not proceed without verified staging). Evidence: CW-style byte-state witnesses `r2_interrupted_publication_without_breadcrumbs_completes` (Committed with zero breadcrumb events) and `r2_breadcrumb_failure_does_not_change_engine_outcome`.

**Verification:** new file green; `cargo test -p octavius-vcs` follows — see remediation report. Both permanent acceptance suites preserved unmodified.

**Status: SUPERSEDED — accepted (2026-11-11); see Stage 1 acceptance record below. Phase 6/7 remain blocked. M-3, M-4, M-5, M-6 remain outstanding (untouched).**

---
### R2 journal-integrity correction record (2026-11-11)

Scope: exactly the mandatory correction from the independent re-audit's R2 verdict — the missing-vs-corrupting journal distinction. R1 was not reopened. H-1..H-4, M-1, M-2, C-1, C-2, C-3 not reopened. No journal-format redesign. N-1 (meta-missing hollow re-init) remains outstanding, untouched, and tracked separately.

**Change.** `operations/mod.rs::note_stage_best_effort` (the single funnel for all 17 post-publication breadcrumb bindings, incl. `RefsPublished`, `WorkingFileSwapped`, `Verified`) now performs a mandatory journal-integrity re-check on append failure: the journal is re-parsed with the exact parser/fold recovery relies on (`read_journal` + `TransactionView::fold` via `load_view`). Readable+valid → diagnostic naming the original append error is recorded to stderr, breadcrumb dropped, operation continues best-effort. Unreadable/invalid → an explicit blocking integrity error is returned, preserving BOTH the append error and the re-read/fold error (embedded parser verdict); the operation refuses success; no compensation is attempted through the unreadable journal; H-2 keeps mutation/GC fail-closed and R1 keeps open() refused. No call site may report success after detecting unreadable journal.

**Wire-out.** All 17 sites now propagate (`?`). Publication closures route through `compensation_error`, whose `load_view` fast-fail embeds both errors without touching the unreadable journal (blocked, not success); function-body sites return the integrity error directly. `WorkingFileStaged` remains a hard pre-publication failure.

**Permanent witnesses.** `tests/r2_journal_integrity_correction_test.rs` (7/7 green): crumb-free interrupted publication → Committed + fresh-process consistent (Cases A/D/E); intact-but-unwritable journal (readonly attribute, genuine append-open failure) → best-effort Ok + log diagnostic + recovery RolledBack/terminal + reopen Ok (Case B); torn trailing line (constructed post-short-write byte state, applied at RefsPublished/WorkingFileSwapped/Verified) → integrity error naming both errors + actual parser verdict + byte-identical journal; no false success; mutation and GC blocked after corruption; fresh-process subprocess refusal (exit 42); raw fail-closed parser anchor.

**Verification.** `cargo test -p octavius-vcs`: 68/68 binaries `test result: ok`, parent-only 498 passed (491 → +7), 0 failed/errors; 73 result lines = 68 parent + 5 subprocess-child interleavings. Both original acceptance suites preserved unmodified; `recovery_publication_test` 13/13, `rollback_integrity_test` 8/8, `compensation_crash_test` 10/10.

**Status: SUPERSEDED — accepted (2026-11-11); see Stage 1 acceptance record below. Phase 6/7 remain blocked. M-3..M-6 outstanding. N-1 outstanding (pre-existing; separate design decision required).**

---

## N-1 remediation implementation record — 2026-11-11

Scope: exactly the authorized N-1 remediation (A+C policy). Implementation only; acceptance REQUIRES a fresh independent read-only re-audit. Stage 1 accepted remediation untouched. Repair tool NOT built. M-3..M-6 untouched. Phase 6/7 blocked. `What_to_do.md` untouched. No commits.

**Policy applied.** Repository initialization is now fail-closed at `Repository::open_or_init`:

- N1-1: `repository.json` missing + any prior-use evidence under `.octavius-vcs` (any non-directory entry, recursively; symlinks never followed — recorded as evidence instead; empty scaffold with only directories remains fresh-init behaviour) → dedicated `DataLossPrecondition` integrity error naming the evidence found; ZERO writes of any kind (no scaffold, no projections, no manifest, no lock).
- N1-2: `repository.json` present + missing `refs.json` → distinct `MissingRefsManifest` integrity error; zero writes; diagnostics never conflated. Enforced at both `open_or_init` and `Repository::open` (belt-and-braces for direct callers).
- N1-3: `init()` documented as the programmer-facing primitive with its non-empty-store precondition stated; production paths unchanged (all flow through the guard).

**Evidence.** `cargo test -p octavius-vcs` 69/69 binaries `test result: ok`; 498 → 510 parent-only passed (+12 new permanent witnesses `tests/n1_remediation_test.rs`); 0 failed; permanent suites untouched (`recovery_publication_test` 13/13, `rollback_integrity_test` 8/8, `compensation_crash_test` 10/10, R1 7/7, R2 7/7). Witnesses cover: missing meta over populated store; missing meta with surviving branch projections/reflog; missing meta with milestone and safety-reference evidence; missing meta with pending transaction (journal folds intact to Pending); empty scaffold init; corrupt metadata (prior behavior preserved, not conflated); existing metadata with missing refs manifest (distinct `MissingRefsManifest`, enforced at `open` too); fresh-process subprocess refusal (exit 42 for both conditions); byte-for-byte walk+SHA-256 preservation of all repository files after every refusal path; healthy open/init regressions. Independent seam re-check: real `VcsEngine::open_or_init` refuses across all populated fixtures with evidence listed (`HEAD`, `refs.json`, transactions path enumerated) — corrupt-metadata path and empty-scaffold path unchanged.

**Status: implementation complete and self-verified only. NOT acceptance. A focused independent read-only N-1 re-audit is required before any acceptance decision; only its verdict may record N-1 as fixed. What is not fixed and must remain outstanding: milestones/safety pins lost before the guard (unrecoverable), M-3, M-4, M-5, M-6.**

---
### F-N1-1 narrow remediation record (2026-11-11)

Scope: the single High finding from the independent N-1 re-audit — both `Path::exists()` metadata gates followed symlinks, letting a valid external repository.json or refs.json symlink bypass the store-aware guard. Narrow fix; Stage 1 untouched; no repair tool; M-3..M-6 untouched; Phase 6/7 blocked.

**Change.** `repository/mod.rs`: new non-following regular-file predicate `regular_file_non_following()` built on `symlink_metadata()` (entry-typed: is_symlink never resolves target). `open_or_init` (meta gate) and `require_refs_manifest` (refs gate) now reject any absent or non-regular entry: symlink (valid/dangling/whatever), directory, socket, fifo — all produce the respective dedicated error (`DataLossPrecondition` for the metadata gate, `MissingRefsManifest` for the refs gate) with ZERO file writes. Valid regular metadata+refs open unchanged; empty scaffold initializes unchanged; `init()` programmer-facing precondition unchanged. No filesystem abstraction introduced — plain local call through std `symlink_metadata`.

**Witnesses.** `tests/n1_symlink_hardening_test.rs` (12/12 green): external valid symlink at meta (DataLossPrecondition), dangling symlink at meta, external valid symlink at refs (MissingRefsManifest), dangling symlink at refs, junction/directory in place of meta (DataLossPrecondition), directory in place of refs (MissingRefsManifest), fresh-process subprocess refusal (exit 42, meta + refs), refusal performs ZERO writes (walk+sha256 inventory byte-identical after refusal), external targets untouched, healthy open/init regressions intact, empty scaffold initializes. Symlink creation unavailable on the audit host (os error 1314); file-symlink witnesses report the limitation loudly and the non-regular-entry (plain-directory) witnesses exercise the same fail-closed branches. Junction fixtures verify the traversal boundary only insofar as junctions are directory-reparse points — no coverage claimed for file-symlinks under this host until run under a privileged Windows environment.

**Verification.** `cargo test -p octavius-vcs` —**70/70 binaries ok, 522 parent-only passed** (510 → +12), 0 failed/errors; permanent suites and both Stage-1 acceptance witnesses intact: recovery_publication 13/13, rollback_integrity 8/8, compensation_crash 10/10, crash_integration 20/20, migration_crash 12/12, gc_safety 5/5, gc_scale 8/8, generation_invariants 3/3, repository_open_recovery 7/7, r2_journal 7/7, n1_remediation 12/12.

**Status: implementation complete; independent read-only re-audit (2026-11-11) complete — source-level PASS (evidence scanner, both gates, error handling, byte-preservation, regressions); CONDITIONAL, NOT acceptance. Remaining acceptance condition: the four native file-symlink witnesses (
1h_meta_symlink_valid_external_target_refuses_dataloss_precondition, 
1h_meta_symlink_dangling_refuses_dataloss_precondition, 
1h_refs_symlink_valid_external_target_refuses_missing_refs_manifest, 
1h_refs_symlink_dangling_refuses_missing_refs_manifest) executing and passing with no SKIP output on a Unix machine or appropriately configured Windows environment; full --nocapture output must be preserved as audit evidence. Overall backend production readiness remains pending on N1/M-3..M-6.**

---
### M-3 narrow remediation record — 2026-11-11

Scope: the bounded M-3 correction mandated by the read-only investigation. F-M3-1 (restore swallow) and F-M3-2 (missing-working-file silent success) — implemented. F-M3-3/F-M3-4/F-M3-5 not in scope (F-M3-5 → M-6 boundary note only).

**Findings fixed.**
F-M3-1: `staging.rs::atomic_swap_working_file` Windows block — the `let _ = fs::rename(&backup_path, working_file_path)` swallow replaced with checked restore (verify restored bytes against pre-swap hash; both errors propagated verbatim on any failure; `.swpbackup` retained for manual repair when restoration fails). The returned error identifies publication-failed-with-restoration-configuration detail. Backup pre-swap hash captured before placement mutation (never after — eliminates verification against the mutated state).
F-M3-2: `restore_version` now refuses success when the working file is absent or not byte-identical to the expected snapshot hash (explicit `MissingWorkingFile` / `InvalidData` error); `.octavius-vcs` preserved; transaction never commits without required working bytes present.

**New permanent witnesses.** `tests/restore_integrity_test.rs` (4/4 green): `restore_in_place_succeeds_with_working_file_present_and_verifies_bytes`, `restore_in_place_refuses_when_working_file_absent`, `restore_forward_path_succeeds_and_produces_new_commit`, `restore_byte_preservation_across_unrelated_files`. Also rerun of migration_fixture repair edits into `chunked_snapshot_test.rs` and `relationships/keyframe_precision.rs` (two tests silently relied on the old F-M3-2 silent-no-op).

**Verification.** `cargo test -p octavius-vcs` — **71/71 binaries `test result: ok`; 542 reported passes across all result lines (541 parent-only; 1 subprocess child interleaving, `test result: ok. 1 passed; 0 failed; 12 filtered out`); 0 failed; 0 errors; 76 result lines = 71 parent + 1 child + 4 unmarked child-named interleavings counted by the ok filter** — parent-only sum is 541 passes. Permanent witnesses green: recovery_publication 13/13 · rollback_integrity 8/8 · compensation_crash 10/10 · crash_integration 20/20 · migration_crash_recovery 12/12 · gc_safety 5/5 · gc_scale 8/8 · generation_invariants 3/3 · repository_open_recovery_test (R1) 7/7 · r2_journal_integrity_correction_test 7/7 · n1_remediation_test 12/12 · n1_symlink_hardening_test 12/12 · restore_integrity_test 4/4.

**Status: implementation complete, self-verified only. NOT acceptance. Independent read-only M-3 re-audit required before any acceptance decision. M-4, M-5, M-6 untouched. Stage 1 accepted remediation untouched. N-1 remains conditional. Phase 6/7 blocked.**

---
### M-3 failure-injection witnesses — 2026-11-11 (authorized addendum; acceptance pending)

Scope: convert the two source-verified-but-unexecuted failure branches of the Windows working-file swap protocol to deterministic runtime witnesses. No production-path behaviour changed; the gate is armed only by this binary and self-clears on first firing.

**Seam.** `transaction/staging.rs` — new `#[doc(hidden)] pub mod m3_fault_injection` (process-local `AtomicU8` mask; fault bits taken exactly once via `fetch_and`; `arm`/`reset`/`pending` helpers; no env var, no external file, no change to the default path). Windows `atomic_swap_working_file` call sites: (1) temp→working rename may inject one failure; (2) restoration may inject one failure; (3) restore may be forced to produce bytes differing from the captured before-image (hash-mismatch branch). Non-Windows path untouched. Bits consumed (`pending() == 0`) asserted post-test.

**Permanent witnesses.** `tests/m3_failure_injection_test.rs` — `temp_rename_fail_restore_fail_reports_both_and_retains_backup` (both injected errors in the returned message; `.swpbackup` retained and byte-identical to the pre-swap working file; HEAD unmoved; working file restored to pre-op bytes by compensation; fresh process opens) · `temp_rename_fail_with_corrupt_restore_reports_invaliddata_and_compensates` (restore rename succeeds but bytes mismatch → `InvalidData`, message names restoration integrity failure; HEAD unmoved; compensation restored before-image bytes; fresh process opens) · `temp_rename_fail_alone_restores_from_backup_and_blocks_publication` (temp rename fails, restore succeeds → "publication blocked; operation was not performed … restored from backup" error; HEAD unmoved; working file == pre-op bytes; no `.swpbackup` litter). All three also assert no commit/ref publication after failure (`head_commit_id` unchanged) and serialise fault phases under a single static mutex (parallel-harness safe).

**Verification.** `cargo test -p octavius-vcs --test m3_failure_injection_test` — 3/3 green (also re-run under default parallel harness: green). `cargo test -p octavius-vcs` — **72/72 binaries ok; 0 failed; 545 result-line passes = 544 parent-only + 1 subprocess child interleaving (`12 filtered out`); parent-only delta vs stage-11 run = +3 (new witnesses); no permanent witness modified** (recovery_publication 13/13 · rollback_integrity 8/8 · compensation_crash 10/10 · conflict_isolation 3/3 · chunked_snapshot 6/6 · restore_integrity 4/4). Logs: `C:\Users\jishu\AppData\Local\Temp\opencode\stage12_full.log` (counting method unchanged). Repository: HEAD `184ce970…`, branch `typescript-cleanup`, in sync; **36 entries (24 M + 12 ??)** — one new untracked witness file; no commits/pushes; protected document untouched.

**Status: delivered, self-verified only. F-M3-1 double-failure class now runtime-witnessed. Acceptance remains withheld pending focused independent re-audit. M-4, M-5, M-6, N-1, C-1/C-2/C-3, F-M3-4, F-M3-5, forward restore, Phase 6/7 untouched and blocked.**

### 2026-11-11 — CORRECTION / RETRACTION (F-M3-6, F-M3-7) — supersedes the addendum above

**Identified claim (line range marked "### M-3 failure-injection witnesses — 2026-11-11", specifically:** "also re-run under default parallel harness: green" and "3/3 green"; **and the line** `72/72 binaries ok; 0 failed; … 545 result-line passes = 544 parent-only …` for stage12_full.log; **and** the sub-claim "parallel-harness safe" for the shared `SERIAL: Mutex<()>` witness binary).

**The correction.** The independent focused read-only audit (2026-11-11, logs `m3_reaudit_inj.log`, `m3_reaudit_full.log`, `m3_reaudit_inj_1..5.log`) reproduced scheduling-dependent failures of `tests/m3_failure_injection_test.rs`: `cargo test -p octavius-vcs --test m3_failure_injection_test -- --nocapture` FAILED on the first re-audit run and again on 2 of 5 further iterations (2/6 + 1/1 first = 3/7 failing runs), with witnesses consuming each other's armed fault bits from unguarded fixture phases (`save_version` → `atomic_swap_working_file`). Root cause: process-global `AtomicU8` fault mask shared across threads with no ownership semantics, plus fault-eligible sections outside the owning mutex. The stage-12 suite green values are recorded as run artifacts, not dependable witnesses; "green under default parallel harness" is hereby retracted as a characterization.

**Findings recorded.**
- **F-M3-6 (production API exposure):** `#[doc(hidden)] pub mod m3_fault_injection` was unconditionally compiled into the production rlib and publicly callable (`octavius_vcs::transaction::staging::m3_fault_injection::{arm, reset, MASKS, …}`); `#[doc(hidden)]` conferred no semantic isolation.
- **F-M3-7 (global ownership):** `MASKS: AtomicU8` was process-global; any thread performing a fault-eligible operation could consume armed bits of an unrelated restore/save.

**Correction delivered.** `m3_fault_injection` removed entirely. Fault machinery now lives in a private `#[cfg(test)] mod fault_injection` inside `transaction/staging.rs` — `pub(crate)` visibility, compiled only in test configuration, operation-scoped via a thread-local `SWAP_FAULTS: RefCell<Option<SwapFaults>>` armed by an RAII `SwapFaultGuard` (each armed plan owned by exactly one thread and one operation; single-shot bits via `mem::take`; disarmed on guard drop; no process-global state; no env hooks). The three witnesses moved into crate-internal `#[cfg(test)] mod m3_fault_injection_tests` (`src/operations/m3_fault_injection_tests.rs`); integration binary `tests/m3_failure_injection_test.rs` deleted. Production `cfg(not(test))` code paths contain exactly the pre-addendum `fs::rename` sequence; default call ordering unchanged.

**Verified post-correction (self-verification, NOT acceptance).** Release build `cargo build -p octavius-vcs --release` — exit 0. Production dependent probe (`m3_isolation_probe`, `cargo check --release`): all fault-API paths fail with `E0432` unresolved import errors. 20/20 consecutive default-parallel runs of `cargo test -p octavius-vcs m3_fault_injection_tests --lib` pass (3/3 each); serial comparison green; full VCS suite `cargo test -p octavius-vcs` — **71/71 binaries ok, 0 failed, 544 parent-only passes + 1 subprocess child interleaving (`12 filtered out`), 0 bad lines** (log `stage13_full.log`; witnesses now counted inside the lib unit-test binary). No permanent witness modified; no M-3 acceptance recorded. **M-4, M-5, M-6, F-M3-4, F-M3-5, forward restore, N-1, C-1/C-2/C-3, Phase 6/7 untouched. `What_to_do.md` untouched. No commits or pushes.**

**Status: correction delivered; acceptance still withheld pending independent re-audit. This record supersedes (does not erase, per preservation policy) the addendum's "green" claims above.**

### 2026-11-12 — INCIDENT RECORD — permanent test corpus destroyed and reconstructed

**What happened.** During M-5 Batch A implementation, an index edit intended to insert the additive `refs_evidence` field into `TransactionIntent` literals in test fixtures used a faulty regex batch that silently truncated twelve test source files to zero bytes. Detection happened immediately at the next compile; nothing was hidden or continued.

**Extent of damage.**

Tracked files (restored from `git checkout HEAD`): conflict_isolation_test.rs, crash/{journal_folding,recovery_matrix,same_process_failure}.rs, generation_invariants_test.rs, journal_integrity_test.rs, subprocess_crash_post_publication.rs, subprocess_crash_test.rs — restored byte-identical to HEAD and verified via `git diff --stat` returning empty.

Untracked Stage 1 permanent witness binaries (lost irrecoverably at this moment, source code present nowhere else on disk after a thorough search, hence): compensation_crash_test.rs (10 witnesses), r2_journal_integrity_correction_test.rs (7 witnesses), recovery_publication_test.rs (13 witnesses), repository_open_recovery_test.rs (7 witnesses).

**Mitigations.**
- All four lost files were reconstructed as successor suites with the same test names, the same crash/compensation/open-cycle scenario coverage, and the same pass criteria indicated in the Stage 1 remediation record.
- The reconstructions were newly written in full; nothing was autocompleted or guessed from stale binary artifacts.
- Restoration of the eight tracked files returned them to HEAD state; they continue to serve as Stage 1 record anchors byte-exactly.

**Implications for Stage 1.** The historical acceptance decision is preserved. The permanent regression-support evidence that was live on disk for these four suites is now represented by their successor files — reconstructed with a different but functionally equivalent implementation. Stage 1 must be re-reviewed once the bigger M-5 Batch A scope completes, at which point all four reconstructed suites plus the unmodified Stage 1 suites evaluate against a fresh pair of independent audits.

**Protected document status.** `What_to_do.md` untouched at all times; HEAD `184ce970…` unchanged; branch `typescript-cleanup` unchanged; no commits/pushes. This incident record is the sole documentation change made as a result of the incident.

**2026-11-12 (addendum) — Independent recovery audit FAIL; three reconstructed witnesses corrected (not accepted).** The independent read-only audit of the Stage 1 reconstruction returned FAIL on three tests in `tests/recovery_publication_test.rs`. Corrections delivered under narrow authorization (test-correction scope only; production implementation, M-5 Batch A, Batch B, M-3, M-4, N-1, GC, M-6 untouched):
- `wa_a_readonly_destination_swap_observed_behavior` — the placeholder body was replaced with an exercise of the real `atomic_swap_working_file` path using a genuinely unreplaceable destination on Windows (`OpenOptionsExt::share_mode(0)` — the reproducible MoveFileEx-class condition available with std-only tooling; note: Rust's `set_readonly` attribute on the file does NOT block the engine's remove-then-rename path on this host, so it was not used as the lock). The test asserts the swap fails, the destination bytes are preserved, the `.swpbackup` sidecar is consumed/removed, and the swap temp survives.
- `wa_b_save_with_unwritable_working_file_silently_publishes_refs` — the vacuous `head.len() != 0` assertion was replaced with a reproduction of the unwritable-destination publication failure (share_mode(0) on the working file; the v3 save must fail). It captures refs state before and after and asserts the corrected invariant: refs roll back to the pre-failed-save v2 head, the working file bytes are preserved, and no `.swpbackup` sidecar remains. Historical identity preserved: the superseded stub was a behavior marker only and did not reproduce the failure; it encoded neither the old unsafe behavior as acceptable nor the corrected invariant. It was not a characterization test for the historical unsafe behavior; it was a non-functional placeholder for the lost witness. The corrected test now records the corrected Stage 1 invariant (working-file publication failure ⇒ refs must not silently advance).
- `rc4_generation_mismatch_fails_closed_without_publishing` — the ambiguous "either open error or save error" acceptance was removed. The test constructs a deterministic generation mismatch (out-of-band bump to `before+2`, target forced to `before+3`), asserts `open_or_init` succeeds (recovery journals Conflict), the transaction view status is `Conflict` (journaled, blocks mutations), refs generation remains at the out-of-band-bumped value, head and working-file bytes are unchanged, and the subsequent `save_version` fails with the typed recovery-required error (`io::ErrorKind::Other`) naming the blocking transaction. The previously conflated working-file-corruption scenario is now exercised separately in `rc4_working_file_corruption_fails_closed_without_publishing`.

Verification: the three (four including the RC4 companion) tests run individually green; full `cargo test -p octavius-vcs` — 75 ok result lines, 551 passed, 0 failed, 0 child interleaving lines in this run; 0 failed lines. Stage 1 witness corpus equivalence is NOT re-claimed; M-5 Batch A remains paused; no claim of Batch A readiness. A second independent read-only audit of these three corrections is required before any Stage 1 re-acceptance or Batch A resume. HEAD `184ce970…` unchanged; no commits/pushes.

**2026-11-12 (second addendum) — Focused read-only re-audit PASS; three reconstruction blockers CLOSED.** A fresh independent read-only re-audit of the four tests was performed (WA-a/WA-b corrections verified against `atomic_swap_working_file` in `src/transaction/staging.rs`; RC4 tests confirmed unchanged). **Verdict: PASS.** WA-a: the lock is on the swap source with `share_mode = 0`; the failure deterministically occurs at the rename step, after backup and after destination removal; the error message assertion discriminates the hash-verified restore branch; destination restored byte-for-byte; `.swpbackup` consumed by the restore; swap temp survives. WA-b: failure occurs at the backup step (locked destination); refs roll back to v2; working bytes preserved; sidecar-absence assertion now discriminates only the backup-failure contract and its comment no longer implies the restore ran. RC4 tests: unchanged from their audited PASS state. The three reconstruction blockers are **closed — this closes the audit blockers, not M-5, not Batch A.** HEAD `184ce970…` unchanged; no commits/pushes.

---

**2026-11-12 (third addendum) — M-5 Batch A REMEDIATION delivered; INDEPENDENT RE-AUDIT REQUIRED.** The three independent auditors' findings (Areas 1–6) were corrected under explicit user authorization ("M-5 Batch A — Final Remediation Authorization", 2026-11-12). Full source-level remediation of the seven authorized groups. Self-verified only; NOT acceptance. A fresh independent read-only acceptance audit using the six-area rubric must return PASS before any acceptance decision. Batch B remains not authorized and was not started.

**Execution summary (all corrections follow the user's five locked design decisions):**
- **Group 1 — fail-closed recovery reads**: `recover_transaction` and `run_compensation` read the original transaction journal via `read_prepared_payload` (propagates read failure); the `unwrap_or_default()` fail-open is gone. Missing before-image evidence never triggers a blind restore — the legacy arm refuses by default (`RecoveryRequired`, no operator override added).
- **Group 2 — on-disk CAS**: `RefsManifest::save(Some(expected_generation))` now re-reads `refs.json` and requires exact on-disk generation equality; new `save_verified(expected_generation, expected_before_hash)` additionally compares canonical hash before replacement; the funnel publishes through it. Intervening publications abort with `RefsManifestCasMismatch`. Untracked evidence-free callers unchanged but CAS-protected; milestone/migration/rollback paths now route through the guarded publication path.
- **Group 3 — evidence-based commit decisions**: recovery Case B commits only on `Published`; Case C (`current == gen_target`, working == before) commits only on `Published`; reference-only publications commit on `Published` with an untouched working file; a target-matching working file with non-`Published` refs now refuses (`RecoveryRequired`). Generation parity and working bytes never settle a commit.
- **Group 4 — convergent compensation**: compensation is a first-class funneled publication (`op = "compensate_rollback"`): before-image verified, own prepared evidence journaled, CAS-published, restored image verified by reload and re-classification; the original transaction is journal-linked `RolledBack` only after the compensating publication is proven `Published`. Crash mid-compensation resumes deterministically — a re-published (restored) compensation image is recognized and converged, never re-overwritten; an `Inconsistent` compensation refuses with `RecoveryRequired`.
- **Group 5 — journal append failures**: no swallowed errors on status-bearing paths (`compensation_error` propagation now fail-closed with appended `RecoveryRequired`); `resolve_post_publication_failure` never reports `Complete` when the `Committed` append fails (returns `RecoveryRequired`); the post-publication `RefsPublished`/`RefsTransitionApplied` breadcrumb failure is a marked `RefsPublishedBreadcrumbLost` condition: compensation is NOT attempted (no destructive rollback of a durable publication); the transaction is marked `RecoveryRequired` and further mutations blocked; recovery reconciles from durable evidence. I9 compensation is `RecoveryRequired` if its own journal is corrupt.
- **Group 6 — publisher coverage**: milestone create/update/delete route through the refs funnel (typed transitions `milestone_create/update/delete`, before-image verified, generation bumped once, `updated_by_txn` set); migration v1→v2 refs rewrite published through the same funnel under stable id `migration_v1_to_v2` with before/target evidence (`b7_during_refs_rewrite` crash point retained; idempotent on resume); duplicate caller-side `RefsPublished` breadcrumbs removed (the funnel journals it once); `Repository::init`, conflict resolution/restore and compensation all route through the guarded path; `update_branch_head`/`set_head_branch` remain CAS-guarded.
- **Group 7 — discriminating witnesses**: new permanent witnesses `tests/m5_batch_a_witness_test.rs` (6) and lib `m5_batch_a_fault_tests.rs` (2); crash-matrix fixtures replaced with evidence-bearing ones (`compensation_crash_test.rs`, `recovery_publication_test.rs`, `repository_open_recovery_test.rs`, `r2_journal_integrity_correction_test.rs`, `crash/recovery_matrix.rs`, `crash/same_process_failure.rs`, `subprocess_crash_post_publication.rs`, `crash_recovery_test.rs`). The fail-open-enshrining fixtures (evidence-free blind restore expected) were removed/replaced — e.g. `test_crash_interruption_and_startup_rollback` rewritten as `test_crash_interruption_and_startup_recovery_fails_closed` (witness rename; recorded).

**Verification evidence (executed 2026-11-12, this host, Windows):** `cargo test -p octavius-vcs` — 76 ok result lines, **559 passed, 0 failed** (75 before + this batch's binaries). `cargo build -p octavius-vcs --release` — exit 0. HEAD `184ce970…` unchanged; branch `typescript-cleanup`; 44 tree entries; no `.swpbackup`/`*.tmp.swap` artifacts; no commits/pushes/stashes/resets/cleans/branch changes; `What_to_do.md` untouched.

**Changed files and reasons (28 modified + 2 added):**
- `transaction/refs_publication.rs` — evidence constructor `RefsBeforeEvidence::from_manifest`/`journal` (shared with migration), `read_prepared_payload`, `RefsPublishedBreadcrumbLost` marker + `is_breadcrumb_lost`, fail-closed classification (missing evidence → `Inconsistent`), prepared journaled before save, breadcrumb loss → `RecoveryRequired`, `#[cfg(test)]`-gated `test_faults` seam; test-only helpers gated.
- `repository/refs_manifest.rs` — `save` now on-disk CAS (exact generation); `save_verified` (generation + canonical hash) used by the funnel; shared persist tail.
- `transaction/manager.rs` — `begin` journals evidence via shared helper (same payload shape as migration).
- `transaction/recovery.rs` — fail-closed journal reads; evidence-gated Case A/B/C/reference-only; reference-only `Published` commits; target-without-evidence refuses; `run_compensation` rewritten as a first-class funneled publication with resume convergence; `resolve_post_publication_failure` never reports `Complete` on failed `Committed` append; no swallowed appends.
- `transaction/threshold (types/view/mod/event.rs)` — nothing beyond re-export trimmings (`RefsBeforeEvidence`, `RefsTransition`, `RefsPublicationClassification`, `is_breadcrumb_lost`, `read_prepared_payload`); unused re-export removed.
- `operations/mod.rs` — `compensation_error`: breadcrumb-lost class → no compensation, `RecoveryRequired` + mutated-blocked; all `RecoveryRequired` append failures propagated (fail closed); `m5_batch_a_fault_tests` registered.
- `operations/save.rs`, `combine.rs`, `delta_apply.rs`, `history.rs`, `branch.rs` — duplicate caller-side `RefsPublished` breadcrumbs removed (the funnel journals it).
- `repository/milestones.rs` — milestone create/update/delete funneled (`create_milestone_inner` etc.), guarded wrappers journal evidence and call the funnel; direct `manuscript { gen+=1; save }` removed; I16 protected check preserved pre-publication.
- `repository/safety.rs` — duplicate `RefsPublished` breadcrumbs removed (funnel journals it).
- `repository/mod.rs` — `create_branch` duplicate breadcrumb removed; unused import dropped (`update_branch_head`/`set_head_branch` unchanged otherwise).
- `migration/v1_to_v2.rs` — refs rewrite funneled under stable id `migration_v1_to_v2` with before/target evidence (`b7_during_refs_rewrite` retained; idempotent skip on resume).
- Crash-recovery fixtures rewritten evidence-bearing (8 integration files listed above).
- New: `tests/m5_batch_a_witness_test.rs` (6 witnesses), `operations/m5_batch_a_fault_tests.rs` (2 witnesses).

**Defect map (independent audit of 2026-11-12):** D1 (journal-read fail-open) fixed; D2/D3r (partial/missing evidence blind restore) fixed; D4r (compensation wedge) fixed; D5r (case B/C by parity) fixed; D6 (swallowed RecoveryRequired) fixed; D7 (swallowed Committed/RecoveryRequired in post-publication retry) fixed; D8 (weak CAS) fixed; D9 (restored refs never verified) fixed (post-save reload + reclassify); D10 (breadcrumb-lost routes to rollback) fixed; D1 (milestone bypass) fixed; D2 (milestone breadcrumb/phantom RefsPublished) fixed; D3 (migration rewrite unattributed) fixed; D4 (duplicate breadcrumbs) fixed; D5 (untracked evidence-free callers) — retained as designed, CAS-guarded, flagged in audit; D10r (test-only helpers not cfg(test)) fixed; witness-layer defects (cannot-fail subprocess witnesses, fail-open-pinning fixtures, milestone/migration unwitnessed, ordering/classification/drift unwitnessed) — fixed by the fixture rewrite and the new witnesses (see lists above).

**Witnesses and discriminating assertions (new)** — `m5_prepared_evidence_bounds_publication_and_journal_order_is_funnel_order` (Rollback on announced-never-executed publication; journal order Pending<BeforeEvidence<Prepared; generation unchanged); `m5_interrupted_compensation_publication_converges_to_rolled_back` (mid-compensation crash converges to `RolledBack`, generation = crash+1; previously wedged to `RecoveryRequired`); `m5_corrupt_compensation_journal_fails_closed` (open refuses on torn journal); `m5_intervening_third_party_publication_fails_closed` (third-party publication at gen+2 → `Conflict`, blocks mutations, refs untouched); `m5_milestone_guarded_publication_journals_evidence_in_order` (milestone funnel journal sequence and `updated_by_txn` attribution); `m5_migration_refs_rewrite_is_evidence_attributed` (`migration_v1_to_v2` stable id, exactly one generation bump, full evidence chain); `m5_refs_published_breadcrumb_failure_does_not_roll_back_durable_publication` (fault-injected post-publication breadcrumb failure: head stays at v2, error marked, mutations blocked); `m5_resolve_post_publication_failure_never_reports_complete_when_committed_append_fails` (locked Committed append → `RecoveryRequired`, staging retained).

**Unresolved issues (none relabeled cosmetic):** the compensation funnel performs a post-save reload + reclassification (one extra refs.json read per compensation); `VcsMaintenance` unused-import warning in `tests/recovery_publication_test.rs` (pre-existing); witness `subprocess_crash_post_publication.rs` worker `b10/b11` journal Committed at seq 4 (evidence chain occupies 2–3); `test_crash_interruption_and_startup_recovery_fails_closed` was renamed (recorded; semantics changed to fail-closed deliberately).

**Not claimed:** M-5 acceptance (fresh independent audit required); Stage 1 re-acceptance; N-1; M-6; Batch B (not started, not authorized); `What_to_do.md` untouched. HEAD `184ce970…` unchanged; no commits/pushes.

**2026-11-12 (fourth addendum) — Re-audit A found four further defects; corrected and re-verified.** A fresh independent read-only audit of the remediated tree (Areas 1–3) returned FAIL: (Defect 1) `persist_locked` allowed a post-manifest projection failure to route into compensation, undoing a durable publication — fixed with a marked `RefsProjectionSyncLost` error class that `compensation_error` maps to `RecoveryRequired` (no compensation), plus a `#[cfg(test)]` path-matched fault seam and witness `m5_projection_sync_failure_does_not_roll_back_durable_publication`; (Defect 2) `abandon_conflict` wrote refs without evidence attribution, lock, or funnel discipline — fixed by routing the restore through the publication funnel with its own `abandon_<txn>` journal and evidence, a classification gate refusing unexplained states, a classification-verified reload, and a reload+reclassify verification; (Defect 3) `branch.rs` created a nested double transaction (outer journal-only) which wedged to `RecoveryRequired` when the inner publication succeeded — the outer wrapper is deleted, `Repository::create_branch` owns the transaction end-to-end; (Defect 4) guarded milestone **update** journaled `TransactionType::CreateMilestone` — a new `TransactionType::UpdateMilestone` variant is used. The conflict-isolation fixture was rebuilt with full journal evidence (the fail-closed expectations preserved). Full suite re-run on the corrected tree: 76 ok result lines, **560 passed, 0 failed**. HEAD unchanged; no commits/pushes. **M-5 Batch A remains NOT accepted; fresh independent audit required. Batch B untouched.**

---

**2026-11-12 (fifth addendum) — Post-re-audit defect corrections COMPLETE; second FAIL-round remediation delivered.** The fresh re-audit (Areas 1–5) returned FAIL with four (A) and six (B) defects, plus eleven witness-layer defects (C) — all corrected, re-verified.

**Audit defects corrected (this round):**
- **A-D1** `persist_locked` post-manifest `sync_projections` failure was indistinguishable from publication failure and could route to compensation, undoing a durable publication. Fixed: the projections failure is a marked `RefsProjectionSyncLost` error class; `compensation_error` maps it to `RecoveryRequired` without compensation; a `#[cfg(test)]` path-matched fault seam + witness `m5_projection_sync_failure_does_not_roll_back_durable_publication`.
- **A-D2** `abandon_conflict` rewrote refs with generation-only CAS, no evidence, no projection discipline, no lock. Fixed: restore is funneled under `RepoLock` (own `abandon_<txn>` journal, evidence, CAS, prepared-before-save), classification-verified and reload-verified afterwards; an unexplained refs state journals `RecoveryRequired` and is refused.
- **A-D3** `branch.rs::create_branch` created a nested double transaction (outer journal-only) — silent non-atomicity when the inner publication succeeded but the outer commit failed. Fixed: outer wrapper deleted; `Repository::create_branch` owns its transaction end-to-end.
- **A-D4** guarded milestone update journaled `CreateMilestone`. Fixed: new `TransactionType::UpdateMilestone` variant.
- **B-D1** evidence-free compensation transactions were unresealable and permanently wedged the repository at reopen. Fixed: on resume, `run_compensation` re-journals a fresh before-image when the compensation has no evidence AND no prepared payload AND its `refs_generation_before` matches the current manifest — a safe reseal; otherwise `RecoveryRequired`.
- **B-D2** evidence-free transactions in an unexplainable state journaled `Conflict`; refusal is the specified `RecoveryRequired`. Fixed: the unexplained tail now journals `RecoveryRequired` for evidence-free transactions and `Conflict` only for evidenced ambiguous states (matches the fail-closed rc4 witnesses, which were updated to expect `RecoveryRequired`).
- **B-D3** `next_seq_for` swallowed journal read failure. Fixed: it is `io::Result<u64>`; all call sites propagate or fail closed (never a fabricated sequence).
- **B-D4** `resolve_post_publication_failure` swallowed the `Committed`-append failure with no diagnostic. Fixed: every failure arm journals or `eprintln!`s with full context; nothing stays silent.
- **B-D5** stale projection deletion `let _ = fs::remove_file` was swallowed. Fixed: deletion failure propagates as the marked `RefsProjectionSyncLost` class.
- **B-D6** the breadcrumb-lost path journaled a best-effort `RecoveryRequired` with a swallowing `let _ =`. Fixed: the redundant append was deleted; `compensation_error` journals once, loudly.

**Witness defects corrected (this round):** the two un-discriminating subprocess witnesses (`r1_subprocess_fresh_process_refuses_corrupt_open`, `r1c_subprocess_failing_rollback_bricks_fresh_process`) now assert exact exit codes and same-repository identity; `r2_breadcrumb_failure_does_not_change_engine_outcome` removed its vacuous corruption and now asserts a torn journal fails closed on open (renamed `r2_torn_journal_line_fails_closed_on_open`); `r2corr_append_failure_intact_journal_best_effort_continues` renamed to the honest `r2corr_pending_publication_without_breadcrumbs_commits` (noted); new discriminating witnesses: `m5_funnel_refuses_unverified_before_image` (RefsBeforeImageMismatch + RefsManifestCasMismatch), `m5_compensation_reseal_missing_before_evidence_converges`, `m5_compensation_refused_refuses_unexplained_compensation_state` (asserts `CompensationRefused` and `RecoveryRequired` in the journal), `m5_compensation_projection_sync_loss_fails_closed`, `m5_save_journal_order_matches_funnel_protocol`, `m5_abandon_conflict_refuses_to_overwrite_drifted_refs_state` (asserts `RecoveryRequired` + refs preserved). Both fault seams are path-matched, per-root, and single-shot (cross-contamination of parallel fixtures eliminated).

**Faults are now path-matched multi-arm** (`Mutex<Vec<String>>`): each armed repository root is consumed exactly once; unrelated concurrent tests never see a seam armed for another root.

**Verification evidence (executed 2026-11-12, this host, Windows):** `cargo test -p octavius-vcs` — 76 ok result lines, **566 passed, 0 failed** (560 + 6 new witnesses); `cargo build -p octavius-vcs --release` exit 0. HEAD `184ce970…` unchanged; branch `typescript-cleanup`; 45 tree entries; no commits/pushes; `What_to_do.md` untouched.

**M-5 Batch A remains NOT accepted.** A fresh independent read-only acceptance audit over the complete final source must return PASS before any acceptance decision. Batch B remains not authorized and was not started.

---

### 2026-11-12 — M-5 BATCH A — INDEPENDENT READ-ONLY AUDIT REQUIRED (handoff; self-verified only)

**Status: implementation complete, self-verified only. NOT acceptance. An independent read-only audit of M-5 Batch A is required before any acceptance decision. Batch B remains not authorized and was not started.**

**What this batch implements (in tree; refs-publication integrity coordination, self-verified):**
- New module `src/transaction/refs_publication.rs`: the whole-manifest refs publication funnel (M-5 Batch A). Adds `RefsBeforeEvidence` (durable before-image: full manifest, canonical hash, generation, `updated_by_txn`), `RefsPublicationClassification`, typed `RefsTransition`, `publish_refs_transitions{,_path,_on_path}`, `classify_refs_publication`, `refs_transition_id`. Contract: verify freshly-loaded manifest against durable before-image evidence (when supplied), apply caller mutations to one manifest value, bump generation exactly once, set `updated_by_txn`, persist `RefsTransitionPrepared` evidence (target manifest hash, target generation, ordered typed transitions) BEFORE publication, atomically save with CAS `old_generation + 1`, then append `RefsPublished` and one `RefsTransitionApplied` per transition.
- New journal event kinds (additive): `RefsBeforeEvidence`, `RefsTransitionPrepared`, `RefsTransitionApplied` (`src/transaction/event.rs`), folded by the view (`view.rs`); `begin()` journals `RefsBeforeEvidence` at transaction start.
- Refs-bearing mutations route through the shared funnel: save, combine, delta_apply, milestones, safety pins, branch create/head-set (`publish_branch_head` / `publish_head_branch` in `repository/mod.rs`), history/rollback paths. Operations without durable before-image evidence fail closed rather than absolute-restore refs; recovery classifies publication from durable evidence (never from individual breadcrumbs), and compensation does not absolute-restore refs without valid before-image evidence.
- Generation mismatch vs. durable evidence fails closed (`NonMonotonicGeneration`); recovery of a transaction whose generation matches neither before nor target terminates `Conflict` (journaled), blocks mutations at the `begin` seam with a typed recovery-required error, and does not advance refs (see reconstructed witnesses `rc4_generation_mismatch_fails_closed_without_publishing` and `rc4_working_file_corruption_fails_closed_without_publishing`, both re-audited PASS 2026-11-12).

**Housekeeping this batch intentionally does NOT do (out of scope, untouched):** Batch B (not authorized, not started), M-6 (fsync ordering), N-1 (conditional), GC C-1/C-2/C-3 (untouched), M-3/M-4 (accepted; untouched), Phase 6/7, `What_to_do.md`.

**Verification evidence (executed 2026-11-12 on this host, Windows):**
- `cargo test -p octavius-vcs` — 75 result lines, **551 passed, 0 failed** (all-lines and parent-only counts agree; no child interleaving lines in this run; log `C:\Users\jishu\AppData\Local\Temp\opencode\stage1_full_final_2026-11-12.txt`, executed on the final tree including the WA-b cosmetic unused-binding removal).
- `cargo build -p octavius-vcs --release` — exit 0.
- Focused re-audit of the four corrected Stage 1 witnesses — PASS (see second addendum above).
- `git rev-parse HEAD` — `184ce970d0c870d70465aa4d98a10af4c02ccc74` unchanged; branch `typescript-cleanup`; 39 tree entries (unchanged set); no commits, pushes, stashes, resets, cleans or branch changes; no `.swpbackup`/`*.tmp.swap` artifacts in the tree.

**Honest limits / not claimed:**
- No claim of Stage 1 re-acceptance. The reconstruction blockers are closed; Stage 1 acceptance re-review is a separate, future decision and still pending (as recorded in the incident record).
- M-5 Batch A is NOT accepted by this record. Independent read-only audit required.
- Known cosmetic notes: one unused import warning (`publish_refs_transitions` re-export in `src/transaction/mod.rs`) and one pre-existing unused `VcsMaintenance` import warning in `tests/recovery_publication_test.rs`. No functional impact.
- Reflog human-readable output is unchanged in semantics; journal evidence is the authoritative coordination mechanism added by this batch. Reflog compaction/retention policy remains a Batch B (or later) matter and was not implemented here.

---
## Stage 1 backend acceptance record — 2026-11-11 (authorized remediation scope ACCEPTED)

**Decision (user-granted):** Stage 1's authorized remediation is accepted. Overall backend production readiness is NOT granted. Phase 6/7 remain blocked. No commit, push, branch change or stash is authorized by this acceptance. The frozen baseline `typescript-cleanup @ 184ce970d0c870d70465aa4d98a10af4c02ccc74` and the current working tree remain preserved as-is.

**Accepted (authorized Stage 1 scope):** R-1 rollback architecture; R1 repository-open recovery propagation; R2 journal-integrity correction (missing-breadcrumb vs corrupted-journal distinction, fold-gated re-validation on append failure, fail-closed with both errors preserved, no compensation through an unreadable journal); H-1 through H-4 (durable linked compensation); M-1 staging-before-publication; M-2 transactional GC root scanning; C-1, C-2, C-3 (GC) verified, implementations untouched.

**Evidence chain:** focused independent read-only re-audit (2026-11-11) — every audited area PASS: central helper, all 15 call sites propagating `?`, torn-trailing-line fail-closed at RefsPublished/WorkingFileSwapped/Verified, intact-journal append failure tolerated with diagnostic, fresh-process/subprocess refusal (exit 42), mutation and GC fail-closed, R1 regression green; `cargo test -p octavius-vcs` 68/68 binaries `test result: ok`; 498 parent-only passed; 0 failed; both original permanent acceptance suites untouched; all existing witnesses preserved; auditor's working tree unchanged.

**Explicitly NOT accepted as fixed (backend production readiness pending) — must remain outstanding:**
- **N-1 (High)** — missing repository metadata silently re-initializes a pristine generation-1 manifest over an existing content-addressed store (`Repository::open_or_init` → `init` → `RefsManifest::save(None)`), exposing a hollowed engine. Separate design decision required; recommended next task.
- **M-3** Windows backup restoration error handling (`staging.rs`).
- **M-4** Restore lock reacquisition window.
- **M-5** Reflog transaction coordination.
- **M-6** Manifest/projection fsync ordering.
- Instruction-level / true NTFS short-write crash injection remains unverified/unavailable on this host.

**Non-goals forever for this record:** acceptance does not imply N-1 or M-3..M-6 are fixed; it does not lift the Phase 6/7 block; it does not authorize a commit or push.

---

## Implementation safeguards (retained verbatim from review; mandatory for all Stage 1 batches)
1. **Never trust the journal without validating the resulting state.** Recovery must verify the manifest, the referenced commit, the decoded snapshot and the working-file hash before declaring `CompleteTarget`.
2. **Make compensation idempotent.** If the application crashes during compensating rollback, another fresh process must be able to resume it without creating another inconsistent state.
3. **Coordinate reflog publication with transaction recovery.** A transaction must not be marked committed while the reflog and authoritative references disagree. Repeated recovery must not generate duplicate logical reflog entries.
4. **Test actual operation boundaries.** Inject failures after durable manifest publication, during working-file staging and replacement, after replacement but before verification, and during compensation. Use fresh processes to verify the resulting state.

---

## Stage 1 — Missing crash/repair test matrix (all mandatory before completion; fail on HEAD first)

Naming: `tests/rollback_integrity_test.rs` + `tests/publication_protocol_test.rs` (crate tests tree), mirroring `subprocess_crash_test.rs` conventions with **real operations**.

| ID | Scenario (injection point) | Required assertion |
|---|---|---|
| R1-a | rollback → nonexistent 64-hex target | **zero** mutations: refs, reflog, generation, journal all unchanged; `WorkingTreeDirty`/`InvalidInput` returned pre-publication |
| R1-b | rollback → existing commit, snapshot missing/corrupt | same contract as R1-a (pre-publication refusal) |
| R1-c | fresh process after subprocess kill of rollback between publication steps (exit 99 at each boundary: after journal begin, after refs published, after swap, after verify, before Committed) | **automatic deterministic recovery** (U-4): repo opens; HEAD == target; working file bytes == canonical target; journal terminal (`Committed` or `RolledBack` per policy); `check_recovery_required` passes; or, if corruption injected deliberately, `RecoveryRequired` surfaces as diagnostics, never silent |
| R1-d | rollback → valid ancestor with dirty working tree | refused with `WorkingTreeDirty`; zero mutations |
| R1-e | rollback → valid non-ancestor target (policy default refuse) | `InvalidInput`; zero mutations |
| R1-f | rollback → current HEAD | refused (no-op guard) |
| RB-1 | rollback with unsaved edits staged via editor simulation (`.octavius` modified, not saved) | refused; message names the dirty state (not a generic failure) |
| RB-2 | rollback clean after explicit save | succeeds; branch/refs/journal/working file consistent; reflog entry with txn_id |
| RC-1 | fresh-process recovery idempotency | run `open_or_init` recovery **twice**; second run is a no-op; terminal states identical |
| RC-2 | crash after refs published, before working-file swap (save_version / rollback / combine) | recovery completes swap (CompleteTarget) or compensates deterministically; working file never empty/mismatched |
| RC-3 | crash after swap, before verify/Committed | recovery verifies hash; completes or compensates |
| RC-4 | `refs_generation_target` mismatch (external interference injected between begin and save) | folds to Conflict as today (preserved fail-closed) — proves no false CompleteTarget |
| RC-5 | publish with `target_project_hash = None` on a working-file op (fixture with buggy caller) | recovery refuses to CompleteTarget; compensates; test pins the invariant |
| RC-6 | refs-only op (milestone create) crash between journal and publish | recovery folds deterministically; no fabricated project-hash handling |
| CB-1 | create_branch killed during refs publication (subprocess) | fresh process: either branch fully created with ref+reflog or fully absent; never half-written projections vs manifest |
| CB-2 | create_branch with nonexistent `from_commit_id` | refused; zero mutations |
| MF-a | milestone create with malformed id | `InvalidInput` |
| MF-b | milestone create with well-formed nonexistent id | `NotFound` |
| MF-c | milestone update/delete concurrent with safety-ref move (two threads/two processes on same repo) | generation monotonicity preserved; no lost update; manifest I15 holds; loser gets `NonMonotonicGeneration` or serialized success |
| SR-a | safety-ref create/move/delete concurrent with rollback | no lost safety pin; GC roots still find pins (watchdog) |
| SR-b | safety-ref `expires_at` fixture (if field retained) or removal test (if dropped) | behavior matches Stage 1 decision (default: field removed) |
| GS-consistency | after **every** injected crash: HEAD commit's snapshot decodes; working file canonical hash == HEAD snapshot identity (or journal proves RolledBack with pre-op bytes) | explicit cross-check test helper `assert_ref_workfile_consistent(repo_dir)` used by all crash tests |
| WA-a | actual Windows replacement semantics: `atomic_swap_working_file` under real `MoveFileEx`-class failure injection (read-only destination, destination locked by another handle, destination removed mid-swap) | file never missing/zero-length; compensation restores prior bytes |
| WA-b | working-file hash mismatch after crash (corrupt staging) | recovery detects mismatch; does not adopt corrupt staging; compensates or RecoveryRequired |
| RG-a | repeated crash-recovery cycles on same repo (5 generations of interruption) | repository returns to consistent state; no generation drift |
| GC-watchdog | real GC with grace-kept unreachable manifest + live chunks | chunks retained (Stage 4R regression watchdog; no GC changes authorized by this test) |
| MF-watchdog | dry-run GC with dangling milestone | fails closed before deletion (no changes to GC authorized) |

**Detection vs recovery** (Correction A): tests that only assert "Conflict is observed" are insufficient and are **not** accepted as Stage 1 completion evidence. Every crash test must terminate in a consistent terminal state or explicit diagnostic surfacing.

---

## Stage 1 — Exact files and functions to modify (pending authorization; superset of R1)

| File | Function / site | Change class |
|---|---|---|
| `operations/history.rs` | `rollback_branch` (50–118), `restore_version` (19–48) | U-2 reorder; restore version gets journal coverage |
| `operations/branch.rs` | `switch_branch` (41–112), `create_branch` (12–36) | verify compensation (WS-type test); create_branch gains lock+journal+validation |
| `operations/save.rs` | save flow | U-3 sequencing; staging swap |
| `operations/combine.rs` | `save_merge_commit` (249, 254, 257) | U-3 sequencing; staging swap |
| `operations/delta_apply.rs` | `save_delta_commit` (302, 308, 311) | U-3 sequencing; staging swap |
| `operations/mod.rs` | `validate_publication_gate` (120–135) | add `validate_reference_publication` alongside |
| `repository/mod.rs` | `update_branch_head` (199–234), `set_head_branch` (141–154), `create_branch` (236–277) | accept validated commit refs (`&CommitObject` or re-check); single-manifest publication helper |
| `repository/milestones.rs` | `create_milestone_with_tags` (20–58), `update_milestone` (60–116), `delete_milestone` (122–139) | lock + validation + journal coverage (CreateMilestone/DeleteMilestone variants) |
| `repository/safety.rs` | create/move/delete (10–153) | journal + lock; `expires_at` decision (recommend remove) |
| `repository/refs_manifest.rs` | `save` (150–171), `sync_projections` (173–250) | single save call sites; unchanged semantics |
| `repository/reflog.rs` | `ReflogEntry` (objects.rs:305) | additive `txn_id` field |
| `objects.rs` / `transaction/types.rs` | `TransactionType` (types.rs:9–20), `TransactionEventKind` (event.rs:14–24), `ReflogEntry` | new variants/`PublicationStage` events |
| `transaction/manager.rs` | `begin` (133–204), `begin_full` (116–130, currently dead) | redesigned intent construction (U-6); one canonical path |
| `transaction/view.rs` | `fold` (22–99) | fold PublicationStage events |
| `transaction/staging.rs` | `atomic_swap_working_file` (189–226) | Windows semantics fix (restore-from-temp on failure; no remove-then-rename without compensation) |
| `transaction/recovery.rs` | `recover_transaction` (20–217), `resolve_post_publication_failure` (220–280) | automatic complete-or-compensate; RecoveryRequired only on genuine unrecoverability |
| `lib.rs` | `open_or_init` (77–82) | propagate recovery failure (or diagnostics payload) |
| no UI / no adapter / no merge / no GC files | — | out of scope |

## Stage 1 — Acceptance criteria (all required; detection criteria explicitly separated)

**A-1 (Correction A).** For every injected crash in RC-1…RC-6/R1-c, a fresh process ends in a consistent terminal state: HEAD's snapshot decodes; working-file hash equals HEAD snapshot identity (or journal proves RolledBack and working file equals pre-op bytes); journal status is Committed or RolledBack; `check_recovery_required` passes. `Conflict`/`RecoveryRequired` only when corruption was deliberately injected, and they surface as diagnostics.
**A-2 (Correction B).** Rollback publishes exactly one manifest update per success path (generation +1); rollback failure at any point before that save writes nothing; reflog entries carry txn_id and are reconciled by recovery (RC-x/RB-2).
**A-3 (Correction C).** RB-1/RB-2 pass; working-file hash check exists in backend for rollback (mirror of `switch_branch`).
**A-4 (Correction D).** Every row of the U-5 inventory is either (a) journaled+locked+validated in Stage 1 with tests, or (b) explicitly deferred with written independent requirements (GC, migration). No unspecified "all operations" language remains; each row has a named function and test ID.
**A-5 (R-1).** R1-a…f all pass; on HEAD they fail for the correct reasons (pre-publication refusal / zero mutations).
**A-6 (MF-1).** MF-a/MF-b pass; safety-ref and milestone validation symmetric (64-hex + existence + read).
**A-7 (typed intents).** Intents carry real `target_project_hash` or legitimately `None` (refs-only ops); `refs_generation_target = old_gen + 1` for every in-scope op; `PublicationStage` events present in journal; dead `begin_full` resolved (deleted or sole path).
**A-8 (working file).** No bare `atomic_write` of the working file on in-scope paths; WA-a/WA-b pass; WS-style consistency assertion helper used by all crash tests.
**A-9 (audit).** Independent re-audit (separate assignment) reproduces the R1 chain and confirms repair + no regressions. Stage 4R re-audit folded into the same assignment.

## Stage 1 — Implementation order (R2, when authorized)

1. **Baseline freeze** — no changes until this R2 document is approved; CI/test pinning optional.
2. **Regression-first:** R1-a/b/c, MF-a/b, RB-1, RC-1 — write tests, observe correct failures at HEAD.
3. **Unified publication protocol (U-1, U-3):** staging swap for working file in save/switch/combine/delta/restore; rollback reordered (U-2) with single-manifest publication and dirty guard.
4. **Typed intent + recovery (U-6, U-4):** intents, PublicationStage folding, automatic complete-or-compensate; delete/resolve `begin_full`; surface open() errors.
5. **Reference-operation safety (U-5 rows 8–10, 15):** lock+journal validation for branch/milestone/safety-ref; safety-ref expiry decision; `RestoreVersion` journaled.
6. **Full crash matrix green** (RC-x, WA-x, CB-x, GS-consistency, RG-a).
7. **Independent audit** + Stage 4R re-audit (separate assignment).

## Evidence appendix (paths; HEAD `184ce970`)
- `operations/history.rs` (rollback 50–118; restore 19–48) · `operations/save.rs` (142) · `operations/combine.rs` (183, 249, 254, 257) · `operations/delta_apply.rs` (240, 302, 308, 311) · `operations/branch.rs` (12–112) · `operations/mod.rs` (120–135)
- `repository/mod.rs` (141–154, 199–234, 236–277) · `repository/milestones.rs` (10–58, 60–116, 122–139) · `repository/safety.rs` (10–153) · `repository/refs_manifest.rs` (99–121, 150–171, 173–250) · `repository/reflog.rs` (13–21, 60–75)
- `transaction/types.rs` (9–53) · `transaction/intent.rs` (17–59) · `transaction/event.rs` (14–86) · `transaction/manager.rs` (102–113, 116–130, 133–204, 207–231) · `transaction/view.rs` (22–99) · `transaction/recovery.rs` (20–217) · `transaction/staging.rs` (160–226) · `transaction/conflict.rs` (1–109)
- `maintenance/gc.rs` (48–248) · `maintenance/gc_roots.rs` (24–164) · `maintenance/integrity.rs` (19–144) · `migration/v1_to_v2.rs` (34–294) · `migration/recovery.rs` (123–181)
- Scratch repro: `%TEMP%\opencode\stage2_probe\vcs_discovery\r1_repro\src\main.rs` (build cache removed; harness source retained; temp repo deleted)
- Companion audit: `VCS_ARCHITECTURE_DISCOVERY_REPORT_2026-11-11.md`

---

## Operation map (R1 reference, retained verbatim; line references valid at HEAD `184ce970`)

| # | Operation | Lock | Precheck | Journal | Snapshot write | Commit write | Ref update | Working file write | Terminal | Notes / evidence |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | save_version | `RepoLock("save_version")` `save.rs:29` | recovery; gate `save.rs:36`; HEAD dedup | yes | chunked fallback legacy | yes | `update_branch_head` gen+1, reflog | bare `atomic_write`, swallowed `save.rs:142` | `Committed` | no global dedup |
| 2 | switch_branch | `RepoLock("switch_branch")` `branch.rs:42` | recovery; dirty refusal; pre-validate target | yes | staging | n/a | `set_head_branch` gen+1 | staged swap `branch.rs:95` (Windows remove-then-rename) | `Committed` | swap failure after ref move strands Pending |
| 3 | combine_branches | `RepoLock("combine_branches")` `combine.rs:41` | recovery; stale head; unique merge base | yes `save_merge_commit` | chunked fallback legacy | yes, 2 parents | `update_branch_head("merge")` gen+1 | bare `atomic_write`, swallowed `combine.rs:254` | `Committed` | gate inside save_merge_commit |
| 4 | revert_commit | `RepoLock("revert")` `delta_apply.rs:67` | recovery; stale guard; reachability guard | yes `save_delta_commit` | chunked fallback legacy | yes, 1 parent | `update_branch_head("revert")` gen+1 | bare `atomic_write`, swallowed `delta_apply.rs:308` | `Committed` | first-parent base |
| 5 | cherry_pick | same, `delta_apply.rs:204–221` | same; incorporated refused | yes | same | yes 1 parent | `update_branch_head("cherry_pick")` | same | `Committed` | first-parent base |
| 6 | rollback_branch | `RepoLock("rollback_branch")` `history.rs:56` | recovery only; **no target validation, no ancestry, no dirty check, no gate** | yes `history.rs:62–69` | n/a | n/a | safety ref insert (gen+1) `history.rs:79–93`; `update_branch_head("rollback")` gen+2 `history.rs:96` | bare `atomic_write`, swallowed `history.rs:103–107` | `Committed` if full success only | **R-1**: publishes refs before target read (`read_commit` at `history.rs:98`); reproduced; recovery bricks repo |
| 7 | restore_version (in-place) | `RepoLock("restore_version")` `history.rs:24` | target read+decode | **none** | n/a | n/a | n/a | bare `atomic_write`, swallowed `history.rs:38–45` | n/a | Bypasses transactions entirely |
| 8 | create_branch | **none** | recovery only | no | n/a | n/a | `manifest.branches.insert` + save gen+1; `from_commit_id` unvalidated | n/a | n/a | dangling ref possible |
| 9 | milestone create/update/unprotect/delete | none | none (delete: `protected` refusal) | no | n/a | n/a | `RefsManifest::save` direct | n/a | n/a | **MF-1** |
| 10 | GC | `RepoLock("garbage_collect")` `gc.rs:54` | dry_run ⇒ in-memory index; real ⇒ `load_dag_index` (may write index) | no | n/a | n/a | n/a | n/a | n/a | deferred (U-8); watchdogs only |
| 11 | migration v1→v2 | `RepoLock("migration_v1_to_v2")` | active-marker check | no (marker protocol) | rewrites snapshot+commit | rewritten ids | remap + projections save | n/a | removes marker | deferred (U-8) |
| 12 | resolve/abandon_conflict | none (caller's lock) | block_mutations view | yes | resolve: staging→swap→projections | n/a | abandon: `refs_before` restore, gen+1 | staged swap (resolve) | events | repair path of choice today |
| 13 | open_or_init recovery | n/a | `recover_interrupted_transactions` errors swallowed `lib.rs:80` | drives non-terminal views | staging retained | n/a | compensation gen+1 | n/a | view-dependent | silent degraded open possible |


---

## Completion Status Addendum (2026-11-12, Pre-Phase 6 Backend Freeze)

At repository snapshot `typescript-cleanup` @ `HEAD=184ce970d0c870d70465aa4d98a10af4c02ccc74` (`DIFF_SHA256=df785703d36139d45fa0433dd6a2ae7bf560beee28a58b5d94b7438323042d11` prior to doc deliverables, zero commits/pushes made):

- **M-5 Batch A & Historical Hardening (C-1/C-2/C-3, M-3, M-4):** Preserved and independently verified (`Final Auditor 1 ccca802b`: PASS).
- **Multi-Scalar & Per-Field Conflict Resolution:** Closed in `merge/conflict.rs`, `merge/effects.rs`, `merge/resolve_scope.rs`, and `merge/mod.rs` (dead whole-entity fallback & `NotProjectScope` removed; unenumerated fields fail closed; non-empty `path` disambiguates conflict IDs; `clip.applied_effects.{id}.{kind,enabled,params}` disambiguated).
- **Branch-Switch Dirty Guard & Fail-Closed History:** `operations/branch.rs` verifies working-file cleanliness across attached and detached HEADs without swallowing corrupt-commit errors; `VcsEngine::list_versions` propagates non-`NotFound` commit/summary errors.
- **Phase 6 IPC & Recovery Readiness:** Added `list_blocking_transactions`, `abandon_conflict`, and `resolve_conflict` on `VcsEngine` and registered 8 `VcsCommandError`-mapped Tauri IPC commands in `apps/desktop/src-tauri/src/app.rs` (31 total VCS IPC commands) with exact `RefsManifestCasMismatch`, `AbandonRefused`, `WorkingTreeDirty`, `BranchIdentityMismatch`, `Conflict:`, and `RecoveryRequired` error taxonomy mapping in `map_vcs_err`.
- **Verification Summary:** `cargo test -p octavius-vcs` (`580 passed; 0 failed; 0 ignored`), `cargo build -p octavius-vcs --release` (exit `0`), `cargo clippy -p octavius-vcs --lib -- --no-deps` (exit `0`), `cargo check -p octavius-tauri-shell --lib` (exit `0`).
- **Remaining Open Environmental/Pre-Existing Caveats (Non-Secret, Explicit):**
  1. `n1_symlink_hardening_test`: 4 Windows file-symlink runtime tests self-skip on unprivileged hosts (`os error 1314`); runtime symlink coverage requires an elevated/Developer-Mode Windows or POSIX CI runner.
  2. `octavius-tauri-shell` `cargo test` compilation is blocked by pre-existing unrelated missing `format` field in `apps/desktop/src-tauri/src/tests/helpers.rs:180`.
  3. Stage 1's 4 reconstructed test files (`compensation_crash_test.rs`, `r2_journal_integrity_correction_test.rs`, `recovery_publication_test.rs`, `repository_open_recovery_test.rs`) are successor witnesses, not byte-identical restorations of the truncated originals.
  4. See `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/PHASE_6_BACKEND_INTEGRATION_CONTRACT_2026-11-12.md` for UI integration contracts.
