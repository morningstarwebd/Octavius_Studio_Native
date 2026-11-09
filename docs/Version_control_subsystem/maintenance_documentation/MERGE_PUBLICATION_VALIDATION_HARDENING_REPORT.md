# Octavius Studio VCS — Merge Publication Validation Hardening Report

**Report Date**: November 8, 2026  
**Status**: COMPLETE & VERIFIED  
**Objective**: Close the validation asymmetry between normal repository saves and branch-merge publication before introducing Phase 3 editing adapters, establishing a unified pre-publication validation gate.

---

## 1. Summary of Architectural Hardening

Prior to this task, normal repository saves (`save_version`) enforced both relationship closure validation (`validate_project_relationships`) and core subsystem adapter validation (`registry.validate_all`), whereas merge publication (`save_merge_commit`) relied exclusively on `validate_project_relationships` during merge computation.

While `validate_project_relationships` strictly protects graph topological integrity (dangling track/clip references and dual projections), it does **not** inspect adapter-owned property invariants (e.g., non-negative clip duration, zero timebase, or invalid project metadata). As Phase 3 introduces specialized adapters for effects, keyframes, masks, audio, and captions, this asymmetry posed a genuine risk of publishing versions that bypassed adapter validation.

### Remediation Implemented
1. **Unified Publication Validation Gate (`validate_publication_gate`)**:
   Introduced a single canonical gate in [`src/operations/mod.rs:90-111`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/src/operations/mod.rs#L90) that coordinates:
   - `crate::relationships::validate_project_relationships(project)`
   - `crate::adapter::create_core_subsystem_registry().validate_all(project)`
   - Strict severity policy: `Error` and `Fatal` block publication; `Warning` and `Info` are permitted.
2. **Eliminated Validation Logic Duplication**:
   - [`src/operations/save.rs:36`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/src/operations/save.rs#L36): Refactored to delegate directly to `super::validate_publication_gate(project)?`.
   - [`src/operations/combine.rs:150`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/src/operations/combine.rs#L150): Integrated `super::validate_publication_gate(project)?` as the **first check** inside `save_merge_commit()` before any canonicalization, transaction creation, or object publication.
3. **Comprehensive Regression Test Suite**:
   Created [`tests/merge_publication_validation_test.rs`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/tests/merge_publication_validation_test.rs) with 4 targeted regression tests proving that clean and resolved merges pass the gate, while invalid adapter properties fail closed before transaction begin.

---

## 2. Before vs. After Validation Call Graphs

### 2.1 Before Hardening (Asymmetric Gates)
```mermaid
flowchart TD
    subgraph SaveVersionPath ["save_version (Prior State)"]
        SV["save_version(project)"] --> RelVal1["validate_project_relationships()"]
        RelVal1 --> AdaptVal1["registry.validate_all()"]
        AdaptVal1 --> Txn1["TransactionManager::begin()"]
        Txn1 --> Pub1["Publish Snapshot & Commit"]
    end
    
    subgraph MergeCommitPath ["save_merge_commit (Prior State)"]
        CB["combine_branches()"] --> M["three_way_merge()"]
        M --> RelVal2["validate_project_relationships() (Only Graph)"]
        RelVal2 --> SMC["save_merge_commit()"]
        SMC --> NO_ADAPTER["NO registry.validate_all() call!"]
        NO_ADAPTER --> Txn2["TransactionManager::begin()"]
        Txn2 --> Pub2["Publish Merge Commit"]
    end
```

### 2.2 After Hardening (Unified Canonical Gate)
```mermaid
flowchart TD
    subgraph CanonicalGate ["Unified validate_publication_gate (src/operations/mod.rs:90)"]
        Gate["validate_publication_gate(project)"]
        Gate --> Step1["1. validate_project_relationships(project)"]
        Gate --> Step2["2. create_core_subsystem_registry().validate_all(project)"]
        Gate --> SeverityPolicy{"Violation >= Error?"}
        SeverityPolicy -->|Yes| ErrBlock["Err(io::ErrorKind::InvalidData)<br/>FAIL CLOSED"]
        SeverityPolicy -->|No| OkProceed["Ok(())<br/>Permit Publication"]
    end

    SV["save_version() (src/operations/save.rs:36)"] --> Gate
    SMC["save_merge_commit() (src/operations/combine.rs:150)"] --> Gate

    OkProceed --> TxnBegin["TransactionManager::begin()"]
    TxnBegin --> SnapshotWrite["repo.write_snapshot()"]
    SnapshotWrite --> CommitWrite["repo.write_commit()"]
    CommitWrite --> RefUpdate["repo.update_branch_head()"]
```

---

## 3. Exact Source Code Changes

### 3.1 [`src/operations/mod.rs`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/src/operations/mod.rs)
- Added `validate_publication_gate(project: &Project) -> io::Result<()>` at lines 90–111.
- Added forwarding helper `VcsOperations::validate_publication_gate` at lines 85–87.
- **Physical Line Count**: 151 lines ($\le 320$ threshold).

### 3.2 [`src/operations/save.rs`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/src/operations/save.rs)
- Replaced 14 lines of duplicate validation code with `super::validate_publication_gate(project)?;` at lines 35–36.
- **Physical Line Count**: 150 lines ($\le 320$ threshold).

### 3.3 [`src/operations/combine.rs`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/src/operations/combine.rs)
- Added `super::validate_publication_gate(project)?;` at line 150 in `save_merge_commit()`.
- Executes before `canonicalize_project()` and before `TransactionManager::begin()`.
- **Physical Line Count**: 231 lines ($\le 320$ threshold).

---

## 4. Regression Test Suite & Verification Results

Created dedicated regression suite: [`tests/merge_publication_validation_test.rs`](file:///d:/Octavius_Studio_Native/rust/engine/crates/octavius-vcs/tests/merge_publication_validation_test.rs) (208 lines $\le 320$).

| Test Name | Verification Scope | Result |
| :--- | :--- | :---: |
| `test_valid_clean_merge_publishes_successfully` | Proves that a clean 3-way merge modifying disjoint track and clip properties passes `validate_publication_gate`, creates a 2-parent merge commit, and updates branch HEAD. | **PASS** |
| `test_valid_conflict_resolved_merge_publishes_successfully` | Proves that a conflict-resolved merge via `ConflictResolutionMap` passes `validate_publication_gate` and publishes successfully. | **PASS** |
| `test_merge_fails_closed_when_adapter_validation_fails` | **Core Asymmetry Proof**: Constructs two valid branches that, when merged cleanly on disjoint properties (`display.from` vs `display.to`), produce a negative clip duration ($3000\text{ms} > 2000\text{ms}$). This passes `validate_project_relationships()` but violates `ClipAdapter::validate()`. Proves that `save_merge_commit` rejects it fail-closed before transaction begin. | **PASS** |
| `test_publication_gate_policy_and_severity` | Direct unit test of `validate_publication_gate`: verifies relationship closure errors block publication, adapter `Error`/`Fatal` violations block publication, and valid projects succeed. | **PASS** |

### Proof of Fail-Closed Non-Modification on Rejection
In `test_merge_fails_closed_when_adapter_validation_fails`:
1. `engine.combine_branches(&s_a.commit_id, None, None).unwrap_err()` returns `io::ErrorKind::InvalidData`.
2. Error message contains `"Adapter validation violation [NEGATIVE_CLIP_DURATION]"`.
3. `TransactionManager::check_recovery_required(&engine.repo.root)` confirms **zero active, pending, or dangling transactions**.
4. Active branch HEAD commit ID is **100% unchanged** (`head_before == head_after == s_b.commit_id`).
5. Refs manifest generation counter is **100% unchanged** (`manifest_before.generation == manifest_after.generation`).
6. Working `.octavius` file remains bit-for-bit identical to pre-merge state.

---

## 5. Crate-Wide Test Suite & Physical Line Limit Audit

```
================================================================================
Crate Test Execution:
  octavius-vcs:     203 passed; 0 failed (+4 new regression tests)
  octavius-core:    202 passed; 0 failed
  octavius-format:   12 passed; 0 failed
  Total Workspace:  417 passed; 0 failed; 0 regressions (100% Passing)
--------------------------------------------------------------------------------
Physical Line Count Scan (§20.2):
  119 files scanned:
    Compliant (<= 320 lines): 118
    Warnings (> 320, <= 400 lines): 1 (src/dag.rs [382 lines], grandfathered P1)
    Violations (> 400 lines): 0
  Result: 100% Compliant (Exit Code 0)
================================================================================
```

---

## 6. Classification & Final Status

| Item | Classification | Status |
| :--- | :--- | :---: |
| **Merge Publication Validation Gate** | **CLOSED & HARDENED** | Normal saves and merge publication now share identical, canonical validation logic. |
| **Selective RestorePlan Application** | **DEFERRED (Phase 4)** | Planning capability implemented in adapters; interactive UI command workflow scheduled for Task 7.3. |
| **Phase 2 Status** | **FORMALLY CLOSED & ACCEPTED** | Zero remaining validation asymmetry. Ready for Phase 3 adapter expansion. |

Phase 2 is now closed. Phase 3 adapter development may proceed directly with **Phase 3, Item 3: `clip.transform` & Core `clip.details` Adapter**.
