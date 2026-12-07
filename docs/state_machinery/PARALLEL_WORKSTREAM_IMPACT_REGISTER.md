# Parallel Workstream Impact Register

| Field | Value |
|---|---|
| Initiative | State Machinery Production Hardening |
| Created | 2026-12-07 |
| Branch / HEAD at baseline | `gstreamer` / `b4c943ded` |
| Working tree | Contains uncommitted work from several parallel initiatives |
| Register status | **PHASE 0 COMPLETE** (baseline TS test run pending) |

This register is the preservation contract for the remediation. No source file is edited
until its category and overlap are recorded here.

---

## 1. Baseline repository facts (observed, not assumed)

```
git status --porcelain=v1
 M apps/editor-ui/scripts/static-serve.mjs
 M apps/editor-ui/tests/browser-auth-pending.test.ts
 M apps/editor-ui/tests/editor-dispatch-authority.test.ts
 M apps/editor-ui/tests/webgpu-preview-contract.test.ts
 M docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_PLAYBACK_CORRECTNESS_INDEX.md
R  PRODUCTION_READINESS_AUDIT_2026-12-06.md -> docs/PRODUCTION_READINESS_AUDIT_2026-12-06.md
R  SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md -> docs/SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md
 M rust/engine/crates/octavius-vcs/src/merge/entity.rs
 M rust/engine/crates/octavius-vcs/src/merge/mod.rs
 M rust/engine/crates/octavius-vcs/src/operations/mod.rs
 M rust/engine/crates/octavius-vcs/tests/acceptance_integration_test.rs
 M rust/export/crates/audio/src/lib.rs
?? docs/50_ENGINEERING_HYGIENE/naming/
?? docs/STATE_MACHINERY_AUDIT_2026-12-07.md
?? rust/engine/crates/octavius-vcs/src/merge/track.rs
?? rust/engine/crates/octavius-vcs/src/operations/finite_gate.rs
?? rust/engine/crates/octavius-vcs/tests/acceptance/merge_content_fields.rs
?? rust/export/crates/audio/src/downmix.rs
```

- No staged source changes: the index holds only two documentation renames
  (`PRODUCTION_READINESS_AUDIT_2026-12-06.md` and `SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md`
  moved into `docs/`).
- `git stash list` shows two pre-existing stashes from 2026-11-29. **They are not ours and
  will not be touched.**
- `git worktree list`:
  - `D:/Octavius_Studio_Native` → `gstreamer` @ `b4c943ded` (this tree)
  - `C:/Users/jishu/.local/share/opencode/worktree/9318b1/p0-4-recovery-spec` →
    `work/native-vcs-bridge` @ `9e1a65e98` (another active line; not touched)
- Recent commits are documentation and test additions for preview production readiness
  and VCS gate coverage.

### Non-destructive policy (enforced)

- No `git reset`, `checkout --`, `restore`, `clean`, `stash`, or branch switch.
- No reformatting of unrelated files.
- No file is replaced wholesale when a targeted edit is possible.
- Every edit is preceded by reading the current file and its diff.

---

## 2. Workspace strategy decision

**Decision: in-place, additive work on the current tree, grouped into separately
committable change sets.**

Rationale:

1. A separate worktree is created from a commit and therefore **cannot see** the
   uncommitted RS-5/RS-9, preview, audio and test changes. Moving the work to a worktree
   would either lose that context or require stashing/committing another initiative's
   work, which is forbidden.
2. The current tree is the only place where the real baseline (including the in-progress
   fixes) exists.
3. All remediation edits are kept in disjoint files or appended test modules, so they can
   be committed independently without including the parallel changes.
4. New remediation tests are added as new files (or new modules appended to existing test
   entry points already owned by this initiative) to avoid rewriting parallel test work.

---

## 3. Workstreams observed in the working tree

| Workstream | Evidence in tree | Files | Protected |
|---|---|---|---|
| A. Preview Production Readiness | IPv6 dev-server bind, detach-context contract, preview docs | `apps/editor-ui/scripts/static-serve.mjs`, `apps/editor-ui/tests/webgpu-preview-contract.test.ts`, `docs/30_PREVIEW_PERFORMANCE/.../PREVIEW_PLAYBACK_CORRECTNESS_INDEX.md`, moved `SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md` | Yes |
| B. Timeline Production Readiness | No uncommitted timeline files at baseline; tests exist in `apps/editor-ui/tests` and `octavius-vcs` | Timeline modules, `octavius-core/reducer/*`, `octavius-app/timeline_ops` | Yes (shared with state engine) |
| C. Source Monitor Production Readiness | No uncommitted files identified | `source-monitor-*`, `octavius-playback` | Yes |
| D. Project Media Panel Production Readiness | No uncommitted files identified; media model shared | `project-panel*`, `media_assets`, `uploads`, `asset_store` | Yes (shared with ownership migration) |
| E. Text/Subtitle Editor Production Readiness | No uncommitted files identified; text model shared | `reducer/text.rs`, `text.rs`, caption/subtitle panels | Yes (shared with split/merge work) |
| F. Effect Renaming / Identity Cleanup | New naming strategy docs | `docs/50_ENGINEERING_HYGIENE/naming/*` | Yes (shared with effect ownership) |
| G. VCS RS-5/RS-9 fixes | Active uncommitted VCS work | `merge/entity.rs`, `merge/mod.rs`, `operations/mod.rs`, `merge/track.rs`, `finite_gate.rs`, acceptance test | Yes (overlaps remediation) |
| H. Audio export work | Active uncommitted audio work | `rust/export/crates/audio/src/lib.rs`, `downmix.rs` | Yes |
| I. Browser-agent/auth and AI dispatch | Modified tests | `browser-auth-pending.test.ts`, `editor-dispatch-authority.test.ts` | Yes |
| J. State-machinery remediation (this initiative) | Audit document | `docs/STATE_MACHINERY_AUDIT_2026-12-07.md`, this register, remediation register | Owned |

---

## 4. File-level collision register

Category 1 = Isolated · 2 = Shared · 3 = Actively modified · 4 = Contract-sensitive.
A file can be 2/4 or 3/4; the highest-risk category governs.

### 4.1 Currently modified / untracked files (must not be overwritten)

| File | Category | Owning workstream | Remediation may touch? |
|---|---|---|---|
| `apps/editor-ui/scripts/static-serve.mjs` | 3 | A. Preview | **No** |
| `apps/editor-ui/tests/browser-auth-pending.test.ts` | 3 | I. Browser/AI | **No** |
| `apps/editor-ui/tests/editor-dispatch-authority.test.ts` | 3/4 | I. AI dispatch contract | **No** (contract test; coordinate before changing dispatch counts) |
| `apps/editor-ui/tests/webgpu-preview-contract.test.ts` | 3 | A. Preview | **No** |
| `docs/30_PREVIEW_PERFORMANCE/.../PREVIEW_PLAYBACK_CORRECTNESS_INDEX.md` | 3 | A. Preview | **No** |
| `rust/engine/crates/octavius-vcs/src/merge/entity.rs` | 3/4 | G. RS-5 | **No** until RS-5 lands; then only by coordination |
| `rust/engine/crates/octavius-vcs/src/merge/mod.rs` | 3/4 | G. RS-5 | **No** until RS-5 lands |
| `rust/engine/crates/octavius-vcs/src/operations/mod.rs` | 3/4 | G. RS-9 | **No** (V22 would need this file → deferred) |
| `rust/engine/crates/octavius-vcs/tests/acceptance_integration_test.rs` | 3 | G. RS-5 | **No** (add a separate test entry file instead) |
| `rust/export/crates/audio/src/lib.rs` | 3 | H. Audio | **No** |
| `PRODUCTION_READINESS_AUDIT_2026-12-06.md` → `docs/...` | 3 (rename) | Documentation reorg | **No** |
| `SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md` → `docs/...` | 3 (rename) | A. Preview | **No** |
| `docs/50_ENGINEERING_HYGIENE/naming/*.md` | 3 | F. Naming/effects | **No** |
| `rust/engine/crates/octavius-vcs/src/merge/track.rs` | 3 | G. RS-5 | **No** until RS-5 lands |
| `rust/engine/crates/octavius-vcs/src/operations/finite_gate.rs` | 3 | G. RS-9 | **No** until RS-9 lands |
| `rust/engine/crates/octavius-vcs/tests/acceptance/merge_content_fields.rs` | 3 | G. RS-5 | **No** |
| `rust/export/crates/audio/src/downmix.rs` | 3 | H. Audio | **No** |
| `docs/STATE_MACHINERY_AUDIT_2026-12-07.md` | 1 | J. This initiative | Owned |

### 4.2 Planned remediation files (Phase 1 first groups)

| File | Category | Overlap with active work? | First group | Decision |
|---|---|---|---|---|
| `octavius-vcs/src/repository/refs_manifest.rs` | 2/4 | None in working tree | G1 (V3, V6) | **SAFE TO IMPLEMENT** |
| `octavius-format/src/recovery.rs` | 2 | None | G1 (P6, P4, P5) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/repository/mod.rs` | 2/4 | None | G1 (V2, V4) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/transaction/event.rs` | 2/4 | None | G2 (V8, V9) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/transaction/manager.rs` | 2/4 | None | G2 (V10, V11, V12) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/transaction/recovery.rs` | 2/4 | None | G2/G3 (V13, V14) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/transaction/staging.rs` | 2/4 | None | G3 (V15) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/operations/history.rs` | 2/4 | None | G3 (V18, V19, V20) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/operations/branch.rs` | 2/4 | None | G3 (V17) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/repository/reflog.rs` | 2 | None | G4 (V7) | **SAFE TO IMPLEMENT** |
| `octavius-vcs/src/migration/recovery.rs` | 2/4 | None | G4 | **SAFE TO IMPLEMENT** |
| `octavius-core/src/reducer/*`, `reduce.rs`, `clips.rs` | 2/4 | None, but Timeline/Text depend on behavior | Phase 2 | **SHARED CHANGE — COORDINATION REQUIRED** (behavior-preserving tests first) |
| `octavius-app/src/dispatch.rs`, `changed_slices.rs` | 2/4 | None | Phase 2 | **SHARED CHANGE — COORDINATION REQUIRED** |
| `apps/editor-ui/.../engine-core/reducer.ts`, `store.ts` | 2/4 | None | Phase 2/5 | **SHARED CHANGE — COORDINATION REQUIRED** with AI dispatch contract test |
| `apps/editor-ui/.../bridge/dispatch-facade.ts` | 2/4 | None, but AI agent depends on it | Phase 3/5 | **SHARED CHANGE — COORDINATION REQUIRED** |
| `apps/editor-ui/.../store/use-keyframe-store.ts` | 2/4 | None, but Text/Subtitle/Timeline depend on keyframes | Phase 5 | **SHARED CHANGE — COORDINATION REQUIRED** |
| `apps/desktop/src-tauri/src/commands/{vcs,project}.rs`, `state/core.rs` | 2/4 | None | G5 (P3, P10, P11) | **SHARED CHANGE — COORDINATION REQUIRED** (desktop integration tests) |
| `apps/editor-ui/.../engine/legacy-state-adapter.ts` | 2/4 | None | Phase 5 | **SHARED CHANGE — COORDINATION REQUIRED** |
| `apps/editor-ui/.../player/webgpu-preview-state.ts` | 3 by domain | Preview workstream active in same area | Phase 5 | **BLOCKED BY ACTIVE WORKSTREAM** until Preview contract is stable |
| `apps/editor-ui/.../layout/editor-storage.ts`, `octavius-format/{lib,atomic,autosave}.rs` | 2/4 | None | Phase 4 | **SAFE TO IMPLEMENT** with compatibility tests |

---

## 5. Shared contract map

| Contract | Defined in | Consumers | Change rule |
|---|---|---|---|
| `Project` model and JSON shape | `octavius-core/src/model.rs` | VCS, format, desktop, editor TS types | No field removal/rename without migration; additive only, coordinated with all panels |
| `EditorCommand` union | `octavius-core/src/commands.rs` + `apps/editor-ui/.../engine-core/commands.ts` | Store, facade, AI tools, timeline, panels | Document every caller; keep TS/Rust conformance test green |
| `Store::dispatch` semantics | `octavius-app/src/dispatch.rs` | desktop commands, tests, shell mirrors | Preserve existing public behavior unless a test proves the change; add new outcomes without breaking bool API |
| Dispatch facade | `apps/editor-ui/.../bridge/dispatch-facade.ts` | AI tools, timeline, keyframes, panels | No interface change in Phase 1 |
| Refs manifest | `octavius-vcs/src/repository/refs_manifest.rs` | Every VCS operation, projections, recovery | Additive validation only; generation and CAS semantics preserved |
| Transaction journal | `octavius-vcs/src/transaction/*` | VCS save/restore/merge/recovery | No format change without reading old journals; keep backward compatibility |
| Project file format | `octavius-format/src/lib.rs` | desktop save/open, autosave, recovery, VCS fixtures | Backward compatible; future-version refusal must not delete data |
| Keyframe identity | `octavius-core/src/keyframes.rs` + TS `use-keyframe-store` | Text/Subtitle/Timeline/effects | Highest-risk shared contract; only coordinated migrations |

---

## 6. Verification status per workstream

| Workstream | Baseline verified? | Evidence |
|---|---|---|
| Rust engine (vcs/core/format) | **Yes** | 902 tests / 83 binaries, 0 failed (2026-12-07) |
| Rust `octavius-app` / desktop shell | **Pending** | Not yet built in this session; requires platform dependencies |
| TypeScript compile | **Yes** | `npm run typecheck` → clean |
| TypeScript tests | **Pending** | `npm test` running in background; result to be recorded |
| Preview | **Pending** | Parallel workstream owns verification |
| Timeline | **Pending** | Parallel workstream owns verification |
| Source Monitor | **Pending** | Parallel workstream owns verification |
| Project Media | **Pending** | Parallel workstream owns verification |
| Text/Subtitle | **Pending** | Parallel workstream owns verification |
| Effects/naming | **Pending** | Parallel workstream owns verification |
| VCS RS-5/RS-9 | **Pending** | Uncommitted work in tree; not modified by this initiative |

A remediation group only reaches `VERIFIED WITHOUT REGRESSION` when the relevant
subsystem tests above have actually run and passed.

---

## 7. Change log

### G1 (2026-12-07) — filesystem boundary enforcement

| Files | Category | Protected workstreams affected |
|---|---|---|
| `octavius-vcs/src/repository/{refs_manifest,mod}.rs`, `octavius-format/src/recovery.rs`, 3 new test files | 2/4 (shared library boundaries) | **None.** No Preview/Timeline/Source/Media/Text/Effects file touched. |

Verification: new security tests 9/9; full engine suite 911/0. Status:
**VERIFIED WITHOUT REGRESSION (engine scope)**.

### G2 (2026-12-07) — journal and transaction-state legality

| Files | Category | Protected workstreams affected |
|---|---|---|
| `octavius-vcs/src/transaction/{event,manager,recovery,refs_publication,mod}.rs` | 2/4 | **None** |
| `octavius-vcs/tests/transaction_lifecycle_integrity_test.rs` (new) | 1 | **None** |
| `octavius-vcs/src/operations/m5_batch_a_fault_tests.rs`, `tests/{crash_recovery,gc_scale,m5_batch_a_witness}_test.rs` | 2/4 (existing VCS tests adapted) | **None of A–F.** These belong to the VCS initiative; no other workstream had uncommitted changes in them. |

Each adapted test keeps its original verification goal; only the crash/interleaving
setup moved to the manifest layer because the new pending-transaction gate correctly
refuses a second engine mutation. Rationale per file is in
`REMEDIATION_REGISTER.md` §5 (G2).

Verification: lifecycle suite 8/8; full engine suite **919/0 across 87 binaries**.
Status: **VERIFIED WITHOUT REGRESSION (engine scope)**. Desktop shell integration
remains `VERIFICATION PENDING`.
