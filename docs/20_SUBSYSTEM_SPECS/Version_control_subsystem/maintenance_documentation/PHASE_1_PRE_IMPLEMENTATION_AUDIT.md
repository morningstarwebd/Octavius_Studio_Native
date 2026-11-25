# Octavius Studio VCS — Phase 1 Pre-Implementation Audit
**Repository and Object Foundations (§14 P1, §10.1–§10.5, §11, §C2, §C3)**

**Audit Date:** November 6, 2026  
**Auditor:** Octavius Architecture Pair  
**Baseline Specification:** Octavius VCS Architecture Specification v3.1 + Addendum v1.2  
**Target Crate:** `rust/engine/crates/octavius-vcs` (and `octavius-core` model extensions)

---

## Executive Summary

Phase 0-1 (Merge Subsystem), Phase 0-2 (Relationship Integrity), and Phase 0-3 (Crash-Safe Operations) are formally accepted with all 127 tests passing across 17 test suites, 0 line-limit violations across 92 files, and full 11-boundary subprocess crash verification.

Before initiating Phase 1 implementation, this pre-implementation audit inspects the current repository state, object envelopes, storage boundaries, reference management, rational timebase models, and workspace consumers.

### Phase 1 Scope & Work Breakdown
Phase 1 establishes the permanent, hardened object foundation of the VCS before building Phase 2 adapters:
1. **Task 4.1: Canonical Commit & Snapshot Envelope v2** (§10.2, §10.3, §C2)
2. **Task 4.2: Input Hardening & Read Verification Boundary** (§10.2, §10.3, §10.11, §15.8)
3. **Task 4.3: Reference Lifecycle & Milestones** (§10.1.1, §10.6, §15.14)
4. **Task 4.4: Shared Rational Timebase Persistence** (§4 C3, §5.4)
5. **Task 4.5: Repository v1 → v2 Migration Runner** (§14 P1, §15.4)

---

## 1. Inspection of Existing Models & Envelopes

### A. Commit Object (`src/objects.rs:125-185`)
- **Current State (v1)**:
  ```rust
  pub struct CommitObject {
      pub format: String,
      pub schema_version: u32,
      pub id: String,
      pub parents: Vec<String>,
      pub snapshot_id: String,
      pub sequence_number: u64,
      pub created_at: i64,
      pub message: Option<String>,
      pub author: Option<String>,
      pub project_schema_version: u32,
      pub application_version: String,
      pub branch_id: String,
  }
  ```
- **Defects & Architectural Gaps**:
  1. `branch_id` is embedded in the immutable commit payload. Two identical commits on different branches produce divergent commit IDs, violating branch independence (§C2, R4).
  2. `sequence_number` (a repository-local ordinal) is embedded in the immutable payload. Reordering or cherry-picking alters immutable commit identity.
  3. `CommitObject::create` calculates `id` by serializing the whole struct into JSON, rather than hashing canonical commit payload bytes.
  4. Missing optional `render_manifest_id` (§C7) and `order_decisions_id` (§C2).
  5. Commit files are stored with pretty JSON, meaning `SHA-256(file_bytes) != commit_id`. Under §10.3, commit files must store canonical bytes directly so `SHA-256(file) == id`.

### B. Snapshot Object (`src/objects.rs:55-122`)
- **Current State (v1)**:
  ```rust
  pub struct SnapshotObject {
      pub format: String,
      pub schema_version: u32,
      pub created_at: i64,
      pub project_schema_version: u32,
      pub compression: CompressionCodec,
      pub uncompressed_bytes: u64,
      pub uncompressed_sha256: String,
      pub payload: Vec<u8>,
  }
  ```
- **Defects & Architectural Gaps**:
  1. `created_at` is stored in the storage envelope (§10.2 removes timestamps from the snapshot envelope; timestamp is not content).
  2. `content_sha256` is named `uncompressed_sha256` in v1. v2 specifies `content_sha256` as the uncompressed canonical project hash (§10.2).
  3. Decompression does not enforce a streaming decompression cap (vulnerable to decompression bombs).
  4. Envelope metadata (`compression`, `uncompressed_bytes`) must not participate in snapshot content identity.

---

## 2. Inspection of Serialization & Canonical JSON (`src/canonical.rs`)

### A. Existing Behavior
- `strip_transient_ui_state`: Correctly strips transient navigation properties (playhead, zoom, scroll, selection, modal state) while preserving persistent `ui.markIn` and `ui.markOut`.
- `sort_json_value`: Recursively sorts object keys into alphabetical order via `BTreeMap`.
- `canonicalize_project`: Serializes sorted Value to compact JSON bytes and computes SHA-256.

### B. Phase 1 Hardening Requirements
- Canonical serialization must be deterministic across machines, platforms, and map insertion orders.
- Commit payload canonicalization must use the same deterministic sorting and encoding.
- Maximum recursion depth limit (128 levels) must be enforced during parsing to prevent stack overflows from malicious or circular structures.

---

## 3. Inspection of Storage Write & Read Pathways (`src/repository/objects.rs`)

### A. Current Implementation
- `read_commit`: Calls `fs::read(path)` and deserializes without verifying `SHA-256(file) == commit_id`.
- `read_snapshot`: Reads file into memory without checking file size, then calls `decompress_payload` without bounding decompressed output.
- `snapshot_path` and `commit_path`: Naively construct paths from hashes without validating hex format or checking for directory traversal (`..`) or symlink escapes.

### B. Phase 1 Hardening Requirements (Task 4.2)
1. **Compressed Size Cap**: Refuse any object whose compressed size exceeds **64 MiB** (`67,108,864` bytes).
2. **Decompressed Size Cap**: Enforce a strict streaming decompression ceiling of **256 MiB** (`268,435,456` bytes).
3. **Read-Time Hash Verification**: Unconditionally recompute SHA-256 on every object read; fail-closed with `IntegrityViolation` if mismatch.
4. **Path Containment**: Validate that every object path resides strictly within the repository root; prevent symlink escape and traversal.

---

## 4. Inspection of `refs.json` & Reference Projections (`src/repository/refs_manifest.rs`)

### A. Current Implementation
- `RefsManifest` tracks `generation`, `head` (`HeadRef`), `branches` (`HashMap<String, Option<String>>`), `branch_meta`, `milestones`, `milestone_meta`, and `safety` (`SafetyRef`).
- Updates are persisted atomically via `manifest.save(&root, Some(old_gen))`.
- Projections (`HEAD`, `refs/heads/*`, `refs/heads/*.meta.json`) are synchronized as derived caches.

### B. Phase 1 Hardening Requirements (Task 4.3)
1. **Unborn HEAD & Nullable Branch Entries**: Explicitly test and support unborn branches (`branches[id] == None`).
2. **Branch Lifecycle Rules**:
   - `create_branch`: Must enforce name uniqueness, non-empty, and valid source commit (§10.1.1).
   - `rename_branch`: Metadata-only rename preserving branch UUID and commit pointer.
   - `delete_branch`: Refuse deletion of currently active branch (`CannotDeleteCurrentBranch`).
3. **Milestone Lifecycle Rules**:
   - `create_milestone`: Target commit must exist.
   - `update_milestone`: Metadata update or explicit repointing.
   - `delete_milestone`: Removes entry; leaves commit for GC reachability.
4. **Safety Reference Lifecycle**:
   - Explicit safety ref creation on rollback/revert with retention expiration.
5. **GC Reachability**: GC must protect all roots in `refs.json` (branches, milestones, safety refs, active transactions).

---

## 5. Inspection of Sequence Model & Rational Timebase

### A. Current Model in `octavius-core`
- `Sequence` in `octavius-core/src/model.rs:256`:
  ```rust
  pub struct Sequence {
      pub id: String,
      pub name: String,
      pub duration: f64,
      pub fps: f64,
      pub canvas: CanvasSize,
      pub track_ids: Vec<String>,
      pub background: Background,
  }
  ```
- `FrameRate` in `octavius-core/src/time.rs:105`:
  `FrameRate { pub num: i64, pub den: i64 }` with `TICKS_PER_SECOND = 254_016_000_000`.

### B. Specification Requirement (§4 C3, §5.4, Task 4.4)
- Add additive persisted rational timebase:
  ```rust
  pub struct SequenceTimebase {
      pub num: u32,
      pub den: u32,
  }
  ```
- On `Sequence`:
  `pub timebase: Option<SequenceTimebase>`
- Accessors:
  - `sequence.timebase() -> Result<FrameRate, TimebaseError>`
  - `sequence.fps_f64() -> f64`
- Rate Categories:
  - Preset (24, 25, 30, 50, 60, 24000/1001, 30000/1001, 60000/1001).
  - Exact in `i128` ticks (`(TICKS_PER_SECOND * den) % num == 0`).
  - Legacy-ambiguous (`f64` without exact rational match). Never silently approximate.

---

## 6. Repository Schema Versions

| Schema File | Current Version | Phase 1 Target |
|---|---|---|
| `repository.json` | `repo_schema_version = 1` | `repo_schema = 2`, `min_reader = 2` |
| `refs.json` | `schema_version = 1` | `schema_version = 2` |
| `SnapshotObject` | `schema_version = 1` | `schema_version = 2` |
| `CommitObject` | `schema_version = 1` | `schema_version = 2` |

---

## 7. Workspace Consumer Inventory

| Component / Module | Files | Dependence | Impact of Phase 1 Changes |
|---|---|---|---|
| **Save Operation** | `src/operations/save.rs` | Creates snapshot & commit | Update to commit envelope v2 (no branch/seq in payload), canonical commit bytes. |
| **Combine (Merge)** | `src/operations/combine.rs` | Creates merge commit | Multi-parent commit payload v2, canonical bytes. |
| **Branch Operations** | `src/operations/branch.rs` | Reads commit, updates branch refs | Unborn branch support, branch rename/delete lifecycle. |
| **History Operations** | `src/operations/history.rs` | Reads commits/snapshots | Enforces read verification boundary on restore/rollback. |
| **Garbage Collector** | `src/maintenance/gc.rs` | Scans refs, milestones, safety | Protects milestone and safety roots from `refs.json`. |
| **Integrity Checker** | `src/maintenance/integrity.rs` | Verifies objects | Uses centralized read verification boundary. |
| **Test Suites** | `tests/*.rs` (17 suites) | Read/write commits & snapshots | Must maintain 100% backward compatibility via test migration helpers or v2 native APIs. |

---

## 8. Prioritized Implementation Plan

```
Task 4.1: Canonical Commit & Snapshot Envelope v2
   │
   ▼
Task 4.2: Input Hardening & Read Verification Boundary
   │
   ▼
Task 4.3: Reference Lifecycle & Milestones
   │
   ▼
Task 4.4: Shared Rational Timebase Persistence
   │
   ▼
Task 4.5: Repository v1 → v2 Migration Runner
```

### Mandatory Rules
1. Implement tasks strictly one at a time.
2. Maintain all existing Phase 0-1, Phase 0-2, and Phase 0-3 tests passing.
3. Observe physical line limits ($\le 320$ physical lines warning, 400 hard cap per file).
4. No Python in implementation/tests; no Playwright.
5. No speculative schema fields; fail-closed handling everywhere.

---

**Audit Sign-off:** Stage 0 complete. Proceeding to Task 4.1 implementation.
