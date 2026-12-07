# State Machinery Remediation Register

| Field | Value |
|---|---|
| Initiative | State Machinery Production Hardening |
| Source audit | `docs/STATE_MACHINERY_AUDIT_2026-12-07.md` |
| Created | 2026-12-07 |
| Branch / HEAD | `gstreamer` / `b4c943ded` |
| Register owner | State-machinery remediation |
| Current phase | **Phase 0 → G1** |

Status vocabulary (required completion states in **bold**):

`OPEN` · `IN PROGRESS` · **FIXED AND VERIFIED** · **NOT REPRODUCIBLE WITH EVIDENCE** ·
**REQUIRES AN EXPLICIT ARCHITECTURAL DECISION** · **BLOCKED WITH A DOCUMENTED DEPENDENCY**

Decision vocabulary (per the engineering-intelligence directive):

`A FIX NOW` · `B IMPROVE FIX` · `C REPLACE APPROACH` · `D ALREADY CORRECT` ·
`E DEFER FOR COORDINATION` · `F DO NOT IMPLEMENT` · `G INVESTIGATE FURTHER`

---

## 1. Baseline evidence (2026-12-07)

| Check | Command | Result |
|---|---|---|
| Rust compile (engine) | `cargo check -p octavius-core -p octavius-format -p octavius-vcs` | Pass. One warning: unused `Track` import, `octavius-vcs/src/merge/entity.rs:3` (owned by RS-5 work, not this initiative). |
| Rust tests (engine) | `cargo test -p octavius-vcs -p octavius-core -p octavius-format --no-fail-fast` | Pass: 902 tests across 83 test binaries, 0 failed. Log: `%TEMP%\opencode\baseline-cargo-test.log`. |
| TypeScript compile | `npm run typecheck` (`apps/editor-ui`) | Pass, no diagnostics. |
| TypeScript tests | `npm test` (`apps/editor-ui`) | 322 test files → 4000 tests, 128 suites: 3999 pass, **1 pre-existing failure** (`tests/diff-based-undo.test.ts` performance assertion: 100 param-undo ops took 12.811 ms vs <10 ms). Unrelated to this initiative; recorded, not masked. Log: `%TEMP%\opencode\baseline-ts-test.log`. |
| `octavius-app` / desktop shell | not yet run | Pending: platform toolchain required. |
| Working tree | `git status --porcelain=v1` | 10 modified, 2 staged renames, 7 untracked directories/files owned by other workstreams. See `PARALLEL_WORKSTREAM_IMPACT_REGISTER.md`. |

**Interpretation:** the baseline is green for the three engine crates and TS typecheck. That
does not prove any audit finding is absent; several findings concern behavior that the
existing green suite does not exercise (e.g. journal truncation at a line boundary,
path traversal through persisted ids, restore-without-dirty-guard).

---

## 2. Finding inventory

Every audit finding is tracked. Critical/High findings get individual rows; Medium/Low
findings are grouped by subsystem but every ID is named. A row moves to a completion
state only with evidence recorded in §4 or a later group log.

### 2.1 Critical

| ID | Finding | Primary evidence | Overlap | Decision | Status |
|---|---|---|---|---|---|
| S1 | Multiple owners per persistent property | `model.rs`, `reducer/*`, TS stores | Timeline/Text/Media | **G** (ownership spec in Phase 3) | OPEN |
| S2 | Transient UI state inside authoritative project | `model.rs:527-642` | Timeline/Preview/Text | **G** (separation spec in Phase 3) | OPEN |
| S3 | Dual undo authority / dual live state | `store.ts`, `dispatch.rs`, `dispatch-facade.ts` | AI dispatch, panels | **E** (no facade contract change yet) | OPEN |
| S4 | Live mutation without candidate validation | `dispatch.rs:101-227` | Timeline/Text | **A** (Phase 2 dispatch contract) | OPEN |
| P2 | Ordinary save has no finite gate while VCS save does | `persistence_ops.rs:55-66`, `project.rs:148-161`, `finite_gate.rs` | Persistence | **A** (G5 after path group) | OPEN |
| P3 | Recovery session never cleared or shut down | `commands/vcs.rs:627-645`, `project.rs`, `state/core.rs:380` | Preview/session | **A** (G5) | OPEN |
| F1 | TS reducer mutates `clip.details` in place, corrupting undo snapshots | `engine-core/reducer.ts:869-872` | Timeline/Text | **A** (G6 frontend) | OPEN |
| V3 | Persisted ids used as filesystem path components | `repository/refs_manifest.rs:409-493` | VCS RS-5/RS-9 (same crate, different files) | **A** | **IN PROGRESS (G1)** |
| V8 | Journal reads silently truncate above 16 MiB | `transaction/event.rs:147-185` | VCS | **A** (G2) | **NOT REPRODUCIBLE WITH EVIDENCE** (already bounded at open; post-read guard added) |
| V18 | In-place restore never moves refs, no dirty guard, false HEAD claim | `operations/history.rs:21-95` | Timeline (restore UI) | **A** (G3) | OPEN |

### 2.2 High

| ID | Finding | Primary evidence | Overlap | Status |
|---|---|---|---|---|
| S5 | Derived state persisted and never recomputed | `clips.rs:265`, `reduce.rs:121-123` | Timeline/Text | OPEN |
| N1 | View-only commands are undoable and snapshot the project | `helpers.rs:123-144`, `dispatch.rs:187` | Timeline | OPEN |
| N2 | Reducer reports success without change | `reduce.rs` many arms | Timeline | OPEN |
| N3 | History serialization failure stores empty snapshot and wedges undo | `history.rs:631, 695-744` | — | OPEN |
| N4 | `ClearAll` leaves dangling root and stale collections | `reduce.rs:172-188` | Timeline | OPEN |
| N6 | fps/timebase dual owner; zero denominator divergence; PAR unvalidated | `reduce.rs:485-514`, `reducer.ts:1325-1357` | Timeline/Preview | OPEN |
| N7 | Move clip to missing track / NaN start | `clips.rs:591-636`, `reducer.ts:821-861` | Timeline | OPEN |
| N8 | Split duplicates effect/keyframe refs; merge drops effects | `clips.rs:342-587` | Text/Subtitle/Effects | OPEN |
| N19 | Track lock enforced inconsistently across authorities | `reducer.ts:143-154`, `timeline_ops.rs:153` | Timeline | OPEN |
| F2 | Redo re-executes instead of restoring recorded result | `store.ts:515-548` | — | OPEN |
| F3 | Redo pushes entry for a declined command | `store.ts:529-544` | — | OPEN |
| F6 | TS/Rust whole-project command divergence | `reducer.ts:187-205, 472-487, 489-671, 702-819` | Timeline/Text | OPEN |
| F8 | Autosave swallows failure; load path deletes data | `editor-storage.ts:34-189` | Project Media | OPEN |
| F9 | `LOAD_PROJECT` through facade is reverted by reconciliation | `native-command-scope.ts:68-76`, `reduce.rs:25` | AI dispatch | OPEN |
| K1 | Keyframe edit writes native store twice → two undo entries | `use-keyframe-store.ts:239-294` | Text/Subtitle/Timeline | OPEN |
| K2 | Per-key add wipes bezier handles | `keyframes.rs:331-356`, `reduce.rs:974-988` | Text/Subtitle | OPEN |
| M1 | `ui.*` and `show_upload_modal` silently take ours in merge | `merge/mod.rs:86, 217-218` | VCS RS-5 | OPEN |
| P1 | Decoder accepts invalid projects, drops future fields, no size cap | `octavius-format/src/lib.rs:143-223` | Persistence | OPEN |
| P10 | Dirty state is a monotonic counter comparison | `commands/vcs.rs:113-115` | Shell | OPEN |
| P11 | Plain save and VCS save race on the same file | `project.rs:148-161`, `vcs.rs:183-190` | Persistence | OPEN |
| P12 | Load validates, hydrate/save do not | `project.rs:196-279` | Persistence | OPEN |
| V1 | Public untracked ref mutations bypass the repository lock | `repository/mod.rs:266-295, 376-424` | VCS | OPEN |
| V2 | `update_branch_head` can create a ghost branch | `repository/mod.rs:403-409`, `356-374` | VCS | OPEN |
| V5 | Crash during init bricks the repository directory | `repository/mod.rs:178-217`, `63-87` | VCS | OPEN |
| V13 | Recovery 'complete target' skips full publication gate | `transaction/recovery.rs:308-333, 760-886` | VCS | OPEN |
| V14 | Compensation can succeed with divergent working file | `transaction/recovery.rs:208-232, 702-735` | VCS | OPEN |
| V15 | Windows swap crash window unrecoverable | `transaction/staging.rs:339-473` | VCS/Windows | OPEN |
| V17 | Branch switch: unborn branch, stale working file, unstaged target hash | `operations/branch.rs:60-165` | Timeline | OPEN |
| V19 | Rollback can overwrite working file from non-active branch | `operations/history.rs:107-284` | Timeline | OPEN |
| U3 | Legacy adapter replaces live maps from partial payloads, bypasses native store | `legacy-state-adapter.ts:59-168, 380-468` | Timeline/Media | OPEN |

### 2.3 Medium and Low (grouped; every ID tracked)

| Area | IDs | Status |
|---|---|---|
| Native reducer / store | N5, N9, N10, N11, N12, N13, N14, N15, N16, N17, N18 | OPEN |
| Lock 3 slices | L1, L2, L3, L4, L5 | OPEN |
| Frontend store | F4, F5, F7, F10, F11 | OPEN |
| Keyframe singleton | K3, K4, K5 | OPEN |
| Persistence / format | P4, P5, P6, P7, P8, P9 | OPEN (P6 in G1) |
| VCS | V4, V9, V10, V11, V12 FIXED AND VERIFIED; V6, V7, V16, V20, V21, V22 OPEN | mixed |
| Merge | M2, M3, M4, M5, M6 | OPEN |
| Shell / UI | U1, U2, U4 | OPEN |

---

## 3. Correction group plan

Groups are ordered by data-loss/security risk and by isolation from protected workstreams.
A group is only closed when its regression tests have been observed failing before the
fix and passing after it.

| Group | Theme | Findings | File isolation | Status |
|---|---|---|---|---|
| **G1** | Filesystem boundary enforcement | V3, P6, V4 | Fully isolated: `refs_manifest.rs`, `octavius-format/recovery.rs`, `repository/mod.rs` | **FIXED AND VERIFIED** |
| **G2** | Journal strictness and transaction-state legality | V8, V9, V10, V11, V12 | Isolated: `transaction/{event,manager,recovery}.rs`, `refs_publication.rs` | **FIXED AND VERIFIED** (V8 NOT REPRODUCIBLE; see §5) |
| **G3** | Recovery and operation semantics | V13, V14, V15, V17, V18, V19, V20, V22 | `transaction/{recovery,staging}.rs`, `operations/{history,branch}.rs`; V22 touches active `operations/mod.rs` → defer or coordinate | QUEUED |
| **G4** | Repository durability and history metadata | V1, V2, V5, V6, V7, V16, V21 | Isolated repository files | QUEUED |
| **G5** | Persistence, recovery and shell ownership | P2, P3, P4, P5, P7, P8, P9, P10, P11, P12, P1 | `octavius-format`, `octavius-app`, desktop commands | QUEUED |
| **G6** | Frontend store correctness | F1–F11, K1–K5, U1–U4 | Editor TS stores; WebGPU state deferred (Preview workstream) | QUEUED |
| **G7** | Dispatch contract and changed slices | S4, N1–N19, L1–L5 | `dispatch.rs`, `changed_slices.rs`, `octavius-core/reducer` | QUEUED |
| **G8** | Merge completeness | M1–M6 | Blocked by RS-5/RS-9 until that work lands | **BLOCKED BY ACTIVE WORKSTREAM** |
| **G9** | Single ownership architecture | S1, S2, S3, S5 | Requires explicit architectural decision and migration plan | QUEUED (decision required) |

---

## 4. Detailed finding cards (G1)

### V3 — Persisted ids are used as filesystem path components

| Field | Detail |
|---|---|
| Finding ID | V3 |
| Severity | Critical (security) |
| Affected files/functions | `rust/engine/crates/octavius-vcs/src/repository/refs_manifest.rs` — `RefsManifest::load`, `sync_projections` (branch/milestone/safety projection writes) |
| Root cause | `refs.json` is persisted data treated as trusted. Branch, milestone and safety ids are joined directly into paths (`heads_dir.join(b_id)`, `milestones_dir.join(m_id)`, `safety_dir.join(s_id)`, plus `{id}.meta.json`). No id validation exists at load or at path construction. |
| Reproduction | Create a temp repository root; write a syntactically valid `refs.json` whose `branches`/`branch_meta` contain an id such as `../../../sentinel_escape`; call `RefsManifest::load` then `sync_projections`; observe files created outside the repository root. Sentinel directory outside the repo must remain unchanged after the fix. |
| Existing test coverage | None located for id validation or projection containment. Existing `RefsManifest` tests cover serialization and head validation only. |
| Required correction | Introduce one validation boundary for ref component ids: non-empty, no `.`/`..`, no `/` or `\`, no drive/UNC prefix, no control characters, bounded length. Validate every branch/milestone/safety key (and HEAD branch) in `load`, and re-verify containment before each filesystem write. Fail with a typed `InvalidData` error naming the offending id. |
| Expected invariant | No projection path can resolve outside `repo_root`; malformed persisted ids make `load` fail closed without writing anything. |
| Regression test | New `rust/engine/crates/octavius-vcs/tests/refs_id_security_test.rs`: malicious ids in each of the three maps; external sentinel file/dir; assert `Err` and sentinel untouched. Also assert legitimate ids still project correctly. |
| Dependencies | None. |
| Overlap with active work | None: `refs_manifest.rs` is untouched in the working tree. The VCS RS-5/RS-9 work is in `merge/*` and `operations/mod.rs`, different files. |
| Decision | **A FIX NOW** |
| Status | **FIXED AND VERIFIED** |

### P6 — `discard_candidate` is a public path-traversal footgun

| Field | Detail |
|---|---|
| Finding ID | P6 |
| Severity | Medium (security; High in the directive's triage) |
| Affected files/functions | `rust/engine/crates/octavius-format/src/recovery.rs` — `discard_candidate` |
| Root cause | `recovery_root(base_dir).join(session_id)` with no validation, followed by `remove_dir_all`. A caller-side check in the desktop command is not a library boundary. |
| Reproduction | Create `base/Recovery` and `base/sentinel/keep.txt`; call `discard_candidate(base, "../sentinel")`; observe the sentinel directory deleted. After the fix the call must return `Err(InvalidInput)` and leave the sentinel intact. |
| Existing test coverage | `scan_and_discard_candidates_test` covers the happy path only (`recovery.rs:402-432`). |
| Required correction | Validate `session_id` as exactly one normal path component (non-empty, not `.`/`..`, no separators, no drive prefix, no NUL/control chars). Resolve the candidate directory and verify it is strictly contained in `recovery_root` before deletion. |
| Expected invariant | `discard_candidate` can only delete a directory inside `<base>/Recovery`. |
| Regression test | New integration test in `rust/engine/crates/octavius-format/tests/recovery_candidate_security_test.rs` with an external sentinel. |
| Dependencies | None. |
| Overlap with active work | None. |
| Decision | **A FIX NOW** |
| Status | **FIXED AND VERIFIED** |

### V4 — Thumbnail APIs interpolate unvalidated commit ids

| Field | Detail |
|---|---|
| Finding ID | V4 |
| Severity | Medium (security; High in the directive's triage) |
| Affected files/functions | `rust/engine/crates/octavius-vcs/src/repository/mod.rs` — `Repository::write_thumbnail`, `Repository::read_thumbnail` |
| Root cause | `self.root.join(format!("thumbnails/{commit_id}.jpg"))` with an unvalidated public parameter. |
| Reproduction | Open a temp repository; call `write_thumbnail("../../sentinel", b"x")`; observe `sentinel.jpg` created outside the repository. After the fix: `Err(InvalidInput)` and no file. Same for `read_thumbnail` (must not read outside). |
| Existing test coverage | None located. |
| Required correction | Validate commit ids at the repository boundary as 64 lowercase hex (the repository already has this rule in `operations::is_64_hex`; move/duplicate a repository-level helper rather than depending upward). Reject anything else with `InvalidInput`. |
| Expected invariant | Thumbnail IO addresses only `<repo>/thumbnails/<64-hex>.jpg`. |
| Regression test | New `rust/engine/crates/octavius-vcs/tests/thumbnail_id_security_test.rs` with an external sentinel. |
| Dependencies | None. |
| Overlap with active work | None: `repository/mod.rs` is untouched in the working tree. |
| Decision | **A FIX NOW** |
| Status | **FIXED AND VERIFIED** |

---

## 5. Verification log

Appended per group after tests actually run.

### G1

- [x] Reproduction tests written and observed to fail against baseline.
- [x] Fix implemented.
- [x] Reproduction tests pass.
- [x] Adjacent engine suite passes.
- [x] Diff inspected for parallel-work collisions.
- [x] Register updated.

**G1 result (2026-12-07): FIXED AND VERIFIED.**

Files changed:

| File | Change |
|---|---|
| `rust/engine/crates/octavius-vcs/src/repository/refs_manifest.rs` | Added `validate_ref_id` + `RefsManifest::validate`; enforced on `load`, `persist_locked` and `sync_projections`. Rejects empty/`.`/`..`, separators, drive/ADS colon, control chars, trailing dot/space, >255 bytes and Windows device names. |
| `rust/engine/crates/octavius-vcs/src/repository/mod.rs` | Added `validate_commit_id_component` (64 lowercase hex); `write_thumbnail` errors and `read_thumbnail` returns `None` for invalid ids; paths now built with `join`. |
| `rust/engine/crates/octavius-format/src/recovery.rs` | `discard_candidate` validates the session id as one safe component and re-verifies canonical containment under the recovery root before deletion. |
| `rust/engine/crates/octavius-vcs/tests/refs_id_security_test.rs` | New: 5 tests (branch, milestone, safety, HEAD ids; legitimate ids still project). |
| `rust/engine/crates/octavius-vcs/tests/thumbnail_id_security_test.rs` | New: 2 tests (traversal rejected, valid id round-trips). |
| `rust/engine/crates/octavius-format/tests/recovery_candidate_security_test.rs` | New: 2 tests (traversal rejected with external sentinel, happy path). |

Evidence:

- Before fix: `refs_id_security_test` 4 failed / 1 passed; `thumbnail_id_security_test` 1 failed / 1 passed; `recovery_candidate_security_test` 1 failed / 1 passed.
- After fix: 5/5, 2/2, 2/2 pass.
- Full engine suite after fix: **911 passed, 0 failed across 86 test binaries** (baseline 902 across 83; +9 new tests, +3 new binaries). Log: `%TEMP%\opencode\g1-cargo-test.log`.
- No file owned by another workstream was modified. `git status` for this group shows only the six files above.

Remaining limitations: the general `atomic_write` API still accepts caller-controlled paths by design; containment is enforced at the refs/thumbnail/recovery boundaries, which are the untrusted-id boundaries identified in the audit. Other untrusted-id boundaries (`write_thumbnail` callers, migration marker `backup_path`) are tracked under G4/G5.

### G2

- [x] Lifecycle reproduction tests written and observed to fail against baseline (4 of 6 failed).
- [x] Fix implemented.
- [x] Reproduction tests pass (8/8).
- [x] Adjacent engine suite passes (full suite green).
- [x] Diff inspected for parallel-work collisions.
- [x] Register updated.

**G2 result (2026-12-07).**

| Finding | Root cause confirmed | Correction | Regression tests |
|---|---|---|---|
| **V8** | **Not reproducible as described.** `read_journal` opens through `open_secure_file`, which already rejects any file larger than 16 MiB. The oversized-journal test passed on the baseline. | Defense-in-depth only: after the bounded read, if the `Take` limit is exhausted (file grew after the open-time size check), return `InvalidData` instead of folding a possibly truncated history. | `oversized_journal_is_rejected_never_truncated` (guard, passes before and after) |
| **V9** | Journal append never synced the `transactions` directory after creating the journal file. | `append` now calls `sync_dir` when it created the file. On Windows directory fsync is a documented no-op, so no stronger guarantee is claimed there. | Not directly observable; exercised by every transaction test and clean reopen. |
| **V10** | `commit`/`rollback` appended terminal events without consulting the journal. | Both load the intent and fold the journal first; terminal transactions are refused with `InvalidInput`. `commit` maps intent/journal/fold failures to the `RefsPublishedCommitLost` class so a durable publication is never routed into compensation. | `commit_after_rollback_is_refused_and_journal_stays_foldable`, `rollback_after_commit_is_refused_and_journal_stays_foldable` |
| **V11** | `scan_all_views` aborted the whole inventory on the first corrupt entry, so recovery never reached healthy transactions. | New `scan_inventory` separates foldable views from corrupt entries (with the readable intent retained). `scan_all_views` stays strict for mutation gates/GC. Recovery now reconciles healthy transactions first, then reports the corrupt entries. Compensation lookup fails closed only when a corrupt entry might be the compensation. | `corrupt_transaction_does_not_block_recovery_of_a_healthy_one`, adapted `m5_bf4_ambiguous_corrupt_compensation_fails_closed_instead_of_forking` |
| **V12** | `check_recovery_required` ignored `Pending`, so a crashed transaction did not exclude new mutations. | `begin` and untracked ref publication now use `check_no_unresolved_transaction` (any non-terminal state blocks). `check_recovery_required` keeps its old Conflict/RecoveryRequired semantics for maintenance such as GC, which must still run and pin active transactions. A process-local `BEGIN_GUARD` serializes the check with intent creation; cross-process exclusion remains the caller-held OS lock. | `pending_transaction_blocks_a_new_transaction_until_resolved`, `concurrent_begins_allow_exactly_one_pending_transaction`, `journal_event_with_foreign_transaction_identity_is_rejected` |

**Files changed (G2):**

- `rust/engine/crates/octavius-vcs/src/transaction/event.rs`
- `rust/engine/crates/octavius-vcs/src/transaction/manager.rs`
- `rust/engine/crates/octavius-vcs/src/transaction/recovery.rs`
- `rust/engine/crates/octavius-vcs/src/transaction/refs_publication.rs`
- `rust/engine/crates/octavius-vcs/tests/transaction_lifecycle_integrity_test.rs` (new)

**Shared test adaptations (required by the new V12 invariant, each preserving its original purpose):**

- `tests/crash_recovery_test.rs`: the partial branch write is now written at the manifest layer, because a real crash residue is not an API call and the gate correctly refuses a second mutation while the transaction is pending. The recovery assertions are unchanged.
- `tests/gc_scale_test.rs`: the branch move that makes v2 unreachable is written at the manifest layer for the same reason; the GC pinning assertion is unchanged.
- `tests/m5_batch_a_witness_test.rs`: the intervening third-party publication is written at the manifest layer; the assertion that recovery must not roll it back is preserved (now checks the sentinel head).
- `src/operations/m5_batch_a_fault_tests.rs`: bf4's corrupt sibling now carries a readable intent claiming to be a compensation for the original, so the test verifies the remaining fail-closed guarantee (never fork a second compensation) rather than the now-replaced "any corruption blocks everything" behavior. Unrelated corruption is covered by the new isolation test.

**Evidence:** full engine suite after G2: **919 passed, 0 failed across 87 test binaries** (baseline 902 + 9 from G1 + 8 from G2). Log: `%TEMP%\opencode\g2-cargo-test-final.log`.

**Remaining limitations:** V12's pending-transaction exclusion is only as strong as the caller-held OS repository lock across processes; `TransactionManager::begin` itself does not acquire that lock (it is non-reentrant). This is the documented API contract and is enforced by every production operation entry point.

### G6 (frontend store correctness) — partial, in progress

TS-only work while the Rust build is occupied. No Rust file touched.

| Finding | Root cause confirmed | Correction | Regression tests |
|---|---|---|---|
| **F1** | `UPDATE_CLIP` without a `details` payload reused the previous state's details object and `delete`d from it, mutating the undo snapshot. | Copy before stripping `appliedEffects`; forward-state sanitization unchanged. | `tests/reducer-immutability.test.ts` (3): previous snapshot untouched, undo restores the key, forward state still strips it. 2 of 3 observed failing before the fix. |
| **F2** | Redo re-executed the stored command instead of restoring the recorded result, so history depended on reducer determinism and on command objects remaining unmutated. | `SnapshotHistoryEntry` records `after`; redo restores it. `future` holds history entries. | `tests/redo-authority.test.ts` (1): redo restores the recorded state after the dispatched command payload is mutated; undo of the redo still works. |
| **F3** | A redo whose command was declined still pushed an undo entry (phantom history). | Declined `param_diff` redo consumes the entry and pushes nothing. | `tests/redo-authority.test.ts` (1): declined redo leaves `canUndo === false`. |
| **K1** | Five per-key keyframe ops both dispatched `SET_KEYFRAME_TRACK` through the facade (native write #1) and mirrored the same edit through `octavius_keyframe_*` (native write #2) → two native undo entries. Static evidence: `apps/desktop/src-tauri/src/commands/dispatch.rs` maps the per-key commands to `KeyframeAdd/Update/Remove/Move`; `octavius-core/reducer/reduce.rs:784` handles `SetKeyframeTrack`. | Per-key ops now apply the whole-track command locally only (`skipHistory` under native authority, matching the facade's own policy) and keep the per-key native mirror. Handle/preset ops keep the facade whole-track path. The local-only leg is an audited direct-dispatch exemption (`tests/editor-dispatch-authority.test.ts`), same hand-rolled-mirror class as the paste fallback. | `tests/native-keyframe-mask-contract.test.ts` static guard: five local-only legs pair with five per-key mirrors and no mirror follows a facade dispatch. **Behavioral native verification pending** (needs the desktop shell). |
| **F4** | `cancelBatch` set `batchDepth = 0`, so cancelling an inner gesture batch closed the outer batch and its edits lost their history entry. | Decrement depth; clear `batchBefore` only at zero. The documented "keep applied values when no restore" semantics is preserved. | `tests/reducer-noop-and-batch.test.ts` (2): inner cancel leaves the outer batch recording one undoable entry; cancel with a snapshot rolls back and records nothing. |
| **F5** | `REMOVE_EFFECT` / `UPDATE_EFFECT` / `TOGGLE_EFFECT` always built a new state, so missing effects and unchanged params created undo entries (and disagreed with the native reducer, which declines missing effects). | Return the same state for a missing instance or unchanged params (`deepEqualValue` for nested params). Real changes still apply. | `tests/reducer-noop-and-batch.test.ts` (5): no-op cases add no history entry; a real nested param change applies and undoes; toggling to the current value is a no-op. |
| **F8** | `saveProjectToStorage` swallowed every write failure (quota, unavailable storage); `loadProjectFromStorage` deleted adjustment/colormatte clips and uploads, blob-sourced clips/uploads and media assets, and returned an empty project on unreadable data that the next autosave would overwrite. | Save returns `{ ok }` / `{ ok: false, error }` and logs; a pending edit is cleared only after a successful save (`commitPendingSave`), so retries still have something to save. Load repairs instead of deleting: blob sources resolve to native URLs when possible, everything else is kept (matching the native loader); invalid display/trim is repaired; unreadable stored data is copied to `acs_project_v1_recovery` before falling back. If that copy cannot be written, autosave refuses to overwrite the only remaining copy. | `tests/editor-storage-load.test.ts` (8) + `tests/editor-storage-guard.test.ts` (1): failed save reported, success stored, adjustment/colormatte/blob clips and uploads kept, blob→native resolution, corrupt data preserved and never clobbered by later saves, invalid range repaired not deleted, pending edit kept on failure / cleared on success, and autosave refusal when the recovery copy cannot be written. |
| **U3** | `buildProjectFromLegacyPayload` replaced tracks/clips while keeping keyframes, transitions and selection from the old project (dangling refs); `updateState` mixed a state captured at entry with fresh reads; listener exceptions were swallowed by empty `catch` blocks; unknown `subscribeTo*` names were masked silently. | Prune keyframes/transitions/selection to surviving clips; re-read the store at each use; log listener failures explicitly; warn once when an unknown subscription is masked by the full snapshot. **Still open in U3:** the direct `LOAD_PROJECT` dispatch (same dependency as F9) and the per-listener snapshot cost (deferred: a shared cached snapshot would introduce cross-listener aliasing without runtime coverage). | `tests/legacy-state-adapter-u3.test.ts` (1): removed clip's keyframes/transition/selection pruned, surviving ones kept. |
| **F11** | `subscribe` was keyed by function identity, so subscribing the same function twice and unsubscribing once removed both registrations. | Reference-counted subscriptions; the listener and its `skipPlayhead` flag are removed only at the last unsubscribe. | `tests/engine-store-subscription.test.ts` (3): one unsubscribe keeps the other live, last unsubscribe removes, skipPlayhead survives. |
| **K4** | `removeEffectParamTracks` dispatched one `REMOVE_KEYFRAME_TRACK` per property, so removing one effect's N keyframe lanes cost N undo entries. | One atomic `REMOVE_KEYFRAME_TRACKS` for the whole effect (the command already existed). | `tests/keyframe-removal-batching.test.ts` (1): N removed tracks cost exactly one history entry; unrelated tracks survive. |
| **K5** | `enableProperty` created an empty track and synced it, so keyframeless tracks reached the project and VCS (and a later disable dispatched a no-op removal natively). | The empty track stays in the UI singleton; persistence starts at the first keyframe. `disableProperty` removes natively only when the track was actually persisted. | `tests/keyframe-removal-batching.test.ts` (1): enabling a property leaves `engineStore.keyframesByClip` unchanged. |
| **U2** | `use-store.ts` kept a local scroll copy that was never hydrated from `ui.scrollX/Y`, so the hook and project could disagree. | Hydrate the local pan buffer from the engine values on change; the local copy stays the fast path during panning. | Covered by the existing scroll/zoom suites in the full run; no new file (hook-level React state). |
| **U4** | `audio-editor-store.set` replaced state and woke every listener even when no value changed, causing render churn on drag ticks. | Notify only when at least one patched key differs (`Object.is`). | `tests/audio-editor-store-notify.test.ts` (2): identical values notify zero times, a real change notifies once. |
| **F9** | `LOAD_PROJECT` is mirrored to Rust, which deliberately declines it, so the facade reconciles and reverts the local load. | **BLOCKED WITH A DOCUMENTED DEPENDENCY:** the fix belongs to the native loader / `LoadProject` reducer contract (Rust, Cargo owned by G2). The current direct dispatch in `legacy-state-adapter` is an audited exemption. | Not started; no native build available. |

Evidence (executed): `tests/redo-authority.test.ts`, `tests/reducer-immutability.test.ts`, `tests/diff-based-undo.test.ts`, `tests/history-depth-contract.test.ts`, `tests/historical-preview-containment.test.ts`, `tests/effect-nested-lumetri-path.test.ts`, `tests/clipboard-batch-contract.test.ts` → **40 passed, 0 failed**; `native-keyframe-mask-contract` + `keyframe-discovery` → 13 passed; `tests/reducer-noop-and-batch.test.ts` → 7 passed; `npm run typecheck` clean.

Remaining G6 findings: F6–F7, F9–F10, K2–K3, U1, plus the open U3 legs. K1 needs a native-shell runtime check; F6 and F9 need the Rust suite/loader contract once Cargo is free.

### G6 remaining obligations (frozen TS increment)

The independent TypeScript increment is frozen at **4126/4126 tests passing** (128 suites, 2026-12-07). Each remaining finding has an owner, a dependency, an acceptance criterion and evidence.

| Finding | Owner | Dependency | Acceptance criterion | Evidence reference |
|---|---|---|---|---|
| **F6** | State-machinery remediation | Rust suite (Cargo); G2's diff stays its owner's | TS and Rust reducers agree on `CLEAR_ALL`, `REMOVE_TRACK`, `SPLIT_CLIP`, `CLONE_CLIP`, `MERGE_CLIPS`/`UNMERGE_CLIP`; the dead `MERGE_CLIPS` tautology guard is removed; parity tests exist on both sides | `STATE_MACHINERY_AUDIT_2026-12-07.md` §F6 |
| **F9** | State-machinery remediation + native loader owner | A loader/`LoadProject` contract decision (Rust) | A `LOAD_PROJECT` dispatched through the facade is not reverted by reconciliation; the `legacy-state-adapter` direct-dispatch exemption (and its allow-list entry) can be removed | register §2.2 F9; `legacy-state-adapter.ts` comment at the direct dispatch |
| **K1** | State-machinery remediation | Running desktop shell | Exactly ONE native keyframe write and ONE undo entry per per-key edit, observed in the shell | `native-keyframe-mask-contract.test.ts` static guard; `dispatch.rs` per-key handlers; `reduce.rs:784` |
| **K2** | State-machinery remediation | Rust suite | Adding one key preserves the other keys' bezier handles | `STATE_MACHINERY_AUDIT_2026-12-07.md` §K2 (`keyframes.rs:331-356`, `reduce.rs:974-988`) |
| **F7** | Architecture owner | Decision on undo-depth authority | One documented depth contract, or an explicit per-authority policy with rationale | `MAX_HISTORY` TS 10 vs native 120 (`store.ts`, `history.rs`) |
| **K3** | Architecture owner | Keyframe ownership decision (with G9 Q6) | The singleton vs project ownership boundary is defined; no heuristic-only sync remains | audit §K3; `G9_OWNER_DECISION.md` Q6 |
| **F10** | State-machinery remediation | Decision on batch history payload | Redo no longer replays a project payload (done via F2) AND the memory aspect is decided: no second project retained per batch entry | `store.ts` `endBatch` |
| **U1** | Preview workstream | Preview ownership | WebGPU status/presentation fields have one invariant; liveness timer cleared on teardown | audit §U1 |
| **U3 legs** | State-machinery remediation | F9 for the dispatch leg; runtime profiling for the cost leg | Direct `LOAD_PROJECT` dispatch removed after F9; per-listener snapshot cost measured before any cache is introduced | this register, U3 row |
| **G9** | Architecture owner | Explicit architectural decision | S1/S2/S3/S5 single-ownership architecture decided and migrated | `G9_DECISION_REQUEST.md`, `G9_OWNER_DECISION.md` |

### Native verification sequence (execute only when Cargo is free)

1. **Ownership check first, every time:** confirm no `cargo`/`rustc` process is running and that G2's final diff belongs to its owner. The register records G2 as FIXED AND VERIFIED, but its diff is still uncommitted.
2. **Baseline:** `cargo test -p octavius-vcs -p octavius-core -p octavius-format --no-fail-fast`; compare with G2's evidence (919 passed, 0 failed, 87 binaries).
3. **F6:** write failing parity tests first (same command fixture through the TS reducer and the Rust reducer for each divergent command), then fix one command at a time, running both suites after each.
4. **K2:** reproduce the wiped bezier handles in a Rust test, fix, run `octavius-core` tests.
5. **K1:** in the desktop shell, perform one per-key edit and assert one native history entry via the native history snapshot before/after.
6. **F9:** only after the loader contract decision; verify that a facade `LOAD_PROJECT` is not reverted, then remove the direct-dispatch exemption.
7. Record for each: test names, command output, log path, and what was NOT verified.
