# GAP-08 · Real-Time Collaboration Implementation Blueprint

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Date:** 2026-12-22
- **Mode:** read-only inspection. No build, no test run, no source modification. The only writes are this document.
- **Evidence drafts read first:** `analysis-output/competitive-intelligence/drafts/08-vcs-connector-tools.md`, `07-export-runtime.md`, `03-app-dispatch-persistence.md`, `GAP_ANALYSIS_CODE_LEVEL.md`.
- **Verification rule applied:** every anchor below was re-checked against source in this session before being cited.
- **Classification vocabulary:** `VERIFIED` (read directly in source), `PARTIALLY VERIFIED` (some part read, rest not established), `INFERRED` (reasoned from verified facts, not direct evidence), `NOT FOUND` (absent within a stated search boundary), `NOT TESTED` (exists but not executed here), `BLOCKED` (cannot proceed without a decision or external dependency).

## 0. Verdict and the two questions this document keeps separate

| Question | Answer | Classification |
|---|---|---|
| Does Octavius have intentional *local* version control? | Yes: a native snapshot/commit-DAG engine with semantic merge, CAS refs, OS locking and crash recovery. It is a real engine, not a wrapper around git. | `VERIFIED` |
| Is that VCS surface enabled in the shipped desktop shell? | No. `VCS_ENABLED = false` in Rust and the frontend mirrors it. This is treated as a **given product constraint**; this blueprint does not propose enabling it or changing the decision. | `VERIFIED` |
| Does Octavius have real-time multi-user collaboration? | No. No collaboration, presence, account, permission or sync code exists in any first-party source area I searched. | `NOT FOUND` |
| Is the VCS engine reusable as a substrate for collaboration? | Partially: canonicalization, merge adapters, conflict typing and the snapshot/DAG model are reusable as a library. The network, authority, identity, presence, locking and asset-transfer layers do not exist and need new infrastructure. | `PARTIALLY VERIFIED` (reuse) / `NOT FOUND` (new layers) |

**Constraint restated:** `VCS_ENABLED` stays `false`. Collaboration is designed as separate infrastructure that may depend on the `octavius-vcs` **library** (merge, canonicalization, objects) without re-enabling the desktop VCS command surface. No entry in this document requires flipping that constant.

---

## E1 · Existing implementation map (exact-line excerpts)

### E1.1 The VCS engine

```rust
// rust/engine/crates/octavius-vcs/src/lib.rs:1-5
//! Octavius Version Control System (VCS) Engine.
//!
//! Provides native, production-grade content-addressed project snapshots, DAG topology,
//! branch lines, semantic timeline diffing, three-way combine (merge), milestones,
//! transaction safety, and maintenance.
```

```rust
// rust/engine/crates/octavius-vcs/src/objects.rs:47-48
/// Content-addressed snapshot storage envelope (§10.2).
/// Identity is strictly `content_sha256` = SHA-256 of uncompressed canonical project bytes.
```

```rust
// rust/engine/crates/octavius-vcs/src/objects.rs:134-140
/// Canonical immutable commit payload conforming to §10.2, §10.3, and §C2.
/// Excludes branch identity, repository-local sequence numbers, and self ID.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitPayload {
    pub format: String,
    pub schema_version: u32,
    pub parents: Vec<String>,
```

The commit payload is the only place any human identity is represented, and it is optional:
```rust
// rust/engine/crates/octavius-vcs/src/objects.rs:143-146
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
```

Refs (branches, milestones, safety pins, HEAD) are one JSON manifest with a generation counter:
```rust
// rust/engine/crates/octavius-vcs/src/repository/refs_manifest.rs:171-183
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RefsManifest {
    pub format: String,
    pub schema_version: u32,
    pub generation: u64,
    pub head: HeadRef,
    pub branches: HashMap<String, Option<String>>,
    pub branch_meta: HashMap<String, BranchMeta>,
    pub milestones: HashMap<String, String>,
    pub milestone_meta: HashMap<String, MilestoneMeta>,
    pub safety: HashMap<String, SafetyRef>,
    pub updated_by_txn: Option<String>,
}
```

Publication is compare-and-swap on generation **and** canonical hash:
```rust
// rust/engine/crates/octavius-vcs/src/repository/refs_manifest.rs:388-392
/// Saves with on-disk compare-and-swap against the expected before-image:
/// the on-disk manifest must be exactly `expected_generation` AND hash to
/// `expected_before_hash` (canonical encoding, not the raw file bytes).
/// This is the publication boundary's mutation barrier — a manifest that
/// drifted since the caller loaded it is rejected instead of overwritten.
```

Cross-process exclusion is a single OS file lock:
```rust
// rust/engine/crates/octavius-vcs/src/transaction/lock.rs:1-4
//! OS-level exclusive repository lock (§10.6, §10.8).
//!
//! OS lock is the sole authority across processes.
//! Timestamp-based stale-lock breaking is prohibited.
```

### E1.2 The merge substrate (the strongest reusable part)

```rust
// rust/engine/crates/octavius-vcs/src/merge/mod.rs:67-78
pub fn three_way_merge(base: &Project, ours: &Project, theirs: &Project) -> MergeResult {
    let outcome = three_way_merge_accumulate(base, ours, theirs);
    if outcome.conflicts.is_empty() {
        MergeResult::Clean {
            merged_project: outcome.merged,
        }
    } else {
        MergeResult::Conflicted {
            conflicts: outcome.conflicts,
            partial_project: outcome.merged,
        }
    }
}
```

Combine is fenced against a stale head and refuses ambiguous merge bases:
```rust
// rust/engine/crates/octavius-vcs/src/operations/combine.rs:55-64
    if let Some(expected) = expected_head_commit_id {
        if our_head_id != expected {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!(
                    "Stale operation: Active branch HEAD has moved from '{expected}' to '{our_head_id}' during review"
```

```rust
// rust/engine/crates/octavius-vcs/src/operations/combine.rs:77-78
    // 1. Find the unique maximal common ancestor (MCA). Fail closed on
    // ambiguous bases or unrelated histories
```
Lines `:79-99` then return `AmbiguousMergeBase` or `UnrelatedHistories` errors instead of choosing a base (read in this session).

The registry holds exactly 17 adapters:
```rust
// rust/engine/crates/octavius-vcs/src/adapter/mod.rs:82-104 (abridged)
pub fn create_core_subsystem_registry() -> SubsystemRegistry {
    let mut reg = SubsystemRegistry::new();
    for adapter in [
        Arc::new(ProjectAdapter::new()) as Arc<dyn SubsystemAdapter>,
        Arc::new(SequenceAdapter::new()),
        ...
        Arc::new(LibraryAdapter::new()),
    ] {
        reg.register(adapter)
            .expect("production subsystem registry must not have duplicate ids or schema paths");
    }
    reg
}
```

### E1.3 What exists for identity, permissions, assets, IPC and UI

| Concern | Reality | Evidence |
|---|---|---|
| User identity | Only `author: Option<String>` on a commit payload. No account, session or principal type. | `objects.rs:145-146` |
| Permissions / roles | No ACL, role or tenant model in the VCS crate. `PermissionDenied` occurrences are OS filesystem error kinds. | Search over `octavius-vcs/src` for `permission|role|acl|tenant|account|login|token`: only `io::ErrorKind::PermissionDenied` sites, e.g. `transaction/lock.rs:46`, `repository/secure_path.rs:20` |
| Presence | Nothing. | `NOT FOUND` (§E1.4) |
| Asset sharing | The VCS stores the **project JSON**, not media bytes. Media is referenced by `asset_ref` / `native_path` / optional `provenance.sha256`; the render manifest lists those references. Media bytes live in the separate local asset store. | `adapter/media.rs:12-18`; `operations/render_manifest.rs:10-11`; repository init creates only `objects/snapshots`, `objects/commits`, `metadata/summaries`, `refs/*`, `thumbnails`, `transactions`, `reflog/heads` (`repository/mod.rs:197-205`) |
| Object leases | Exist for previews/background exports (GC pinning), not edit locking. | `maintenance/lease.rs:1`, `:10-11`, `:19`, `:53` |
| IPC | 31 `#[tauri::command]` functions in `commands/vcs.rs` (grep count; first at `:97`, last at `:1006`), registered in `app.rs`. | `apps/desktop/src-tauri/src/commands/vcs.rs` |
| UI | `native-vcs-client.ts` is the TS bridge; it is compiled out by the mirrored kill switch. | `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:23-39` |
| Tests | 103 files under `octavius-vcs/tests` (77 top-level `.rs`), plus desktop command-path tests. Existence only; not executed in this pass. | Directory inventory 2026-12-22 |

### E1.4 The product kill switch (given constraint)

```rust
// apps/desktop/src-tauri/src/state/core.rs:36-44
/// Built-in VCS kill-switch.
///
/// Development-mode default: the Octavius built-in version control system is
/// disabled. No repository is ever opened or initialized, so no `.octavius-vcs`
/// history is created, reopened or recorded. The UI bridge mirrors this switch
/// so VCS calls become silent no-ops instead of surfacing errors.
/// Set to `true` to restore normal VCS behavior.
/// Built-in VCS switch (D-27: enabled across release and test builds).
pub const VCS_ENABLED: bool = false;
```

```rust
// apps/desktop/src-tauri/src/state/core.rs:571-575
    /// Resolves or initializes the VCS engine for the active project.
    pub fn ensure_vcs_engine(&self) -> Result<octavius_vcs::VcsEngine, String> {
        if !VCS_ENABLED {
            return Err("Octavius built-in VCS is disabled in this build.".to_string());
        }
```

```ts
// apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:23-29
/**
 * Development-mode kill-switch for the built-in VCS. Mirrors `VCS_ENABLED` in
 * the native shell. While false, every VCS command is a silent no-op and the
 * native shell is never invoked...
 */
const VCS_ENABLED = false;
```
Consumed at `native-vcs-client.ts:37` (`if (!VCS_ENABLED) return null;`).

**Observation (documentation defect, not a decision change):** the comment at `state/core.rs:43` says "D-27: enabled across release and test builds" while the constant at `:44` is `false` and the comment at `:38-42` says disabled. The code is authoritative: disabled.

### E1.5 Absence evidence for collaboration

- **Method:** ripgrep over `*.rs`, `*.ts`, `*.tsx` under the whole repository root for the regex `collaborat|multi-user|multi_user|cloud.?sync|project.?server`, case-insensitive where relevant.
- **Result:** `0` matches. `NOT FOUND`.
- **Directories inspected:** `rust/`, `apps/desktop/src-tauri/src/`, `apps/editor-ui/src/`, `connector/`, `tools/`, `specs/` (source files only; documentation excluded from the match set by the `*.rs/*.ts/*.tsx` filter).
- **Limit:** this proves no literal match in that boundary. It does not prove a feature could not be composed from parts; the readiness matrix below is the compositional assessment.

---

## Readiness assessment: reuse vs new

| Collaboration primitive | VCS/Octavius today | Reuse classification | What is missing |
|---|---|---|---|
| Project authority | One working file + `refs.json` on one machine; OS lock is sole cross-process authority (`transaction/lock.rs:1-4`) | **ADAPT** (single-node CAS semantics) | Server or elected peer authority, session epochs, network-visible revision |
| User identity | Optional `author` string (`objects.rs:146`) | **NEW** | Accounts, device identity, session tokens |
| Permissions | None (filesystem only) | **NEW** | Roles (owner/editor/reviewer), per-project and per-item policy |
| Presence | None | **NEW** | Cursor/selection/playhead presence channel, throttling |
| Locking vs concurrent editing | Whole-repo OS exclusive lock; object leases for GC (`maintenance/lease.rs`) | **ADAPT** (lease concept) | Distributed edit leases or optimistic concurrency; lock expiry/fencing |
| Change propagation | Local dispatch only (`octavius_dispatch`, draft 03) | **NEW** | Op log, transport, ordering, backpressure |
| Merge / conflict resolution | 17-adapter three-way merge, typed conflicts, resolution map (`merge/mod.rs`, `operations/combine.rs`) | **REUSE AS-IS** (library) | Triggering policy, resolution UX at sync time |
| Snapshot / checkpoint storage | Content-addressed snapshots and commit DAG (`objects.rs:47-61`, `:136-153`) | **REUSE AS-IS** | Remote object store / transfer |
| Asset sync | Local content-addressed asset store; VCS only references paths | **ADAPT** (hash identity) | Upload/download, dedupe negotiation, missing-asset policy |
| Offline behaviour | Local snapshots and commits are inherently offline | **REUSE** (model) | Sync/resume protocol, rebase of queued ops |
| Security boundary | Local OS lock only; no auth in VCS | **NEW** | TLS, authn/z, origin policy, rate limits, audit log |
| Recovery | Journaled transactions, recovery classification (`transaction/manager.rs`) | **REUSE** (pattern) | Server-side durable session log and replay |

---

## E2 · Change inventory

All entries are **PROPOSED** future work; none exists today. "Action" describes the intended change, never a change made in this pass.

| File (proposed) | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-collab/src/lib.rs` | Collaboration domain types and invariants | **CREATE** | No collaboration code exists (`NOT FOUND`) | `octavius-core` model, `octavius-vcs` merge/canonical |
| `.../octavius-collab/src/authority.rs` | Server-authoritative revision, epoch fencing | **CREATE** | Refs CAS is single-node (`refs_manifest.rs:388-438`); multi-user needs an epoch/revision fence like `dispatch_fenced.rs` | `authority` types |
| `.../octavius-collab/src/oplog.rs` | Ordered operation log, idempotency keys | **CREATE** | Change propagation absent | Command model (`octavius-core/src/commands.rs`) |
| `.../octavius-collab/src/presence.rs` | Ephemeral presence, TTL | **CREATE** | Presence absent | Transport |
| `.../octavius-collab/src/leases.rs` | Edit leases with fencing tokens and expiry | **CREATE** (adapts VCS lease concept, `maintenance/lease.rs:1-11`) | OS lock is whole-repo, single machine | Authority |
| `.../octavius-collab/src/merge_review.rs` | Runs `three_way_merge` on checkpoint divergence, surfaces typed conflicts | **CREATE** (reuses `octavius-vcs`) | Merge engine exists (`merge/mod.rs:67-78`) but has no sync trigger | `octavius-vcs` |
| `.../octavius-collab/src/assets.rs` | Asset manifest exchange and content-addressed transfer | **CREATE** (reuses SHA-256 identity from asset store / media map) | VCS references paths only (`render_manifest.rs:10-11`) | Asset store |
| `rust/engine/crates/octavius-collab-server/` (new binary crate) | Authoritative project session service | **CREATE** | No project server exists (`NOT FOUND`) | `octavius-collab`, TLS stack, storage |
| `apps/desktop/src-tauri/src/commands/collab.rs` | IPC commands: join, leave, presence, lock, submit ops, sync status | **CREATE** | Desktop has no collaboration commands | `octavius-collab` |
| `apps/desktop/src-tauri/src/state/collab.rs` | Session state, connection state, pending-op queue | **CREATE** | `AppState` has no such fields (`state/core.rs:53-403`) | `commands/collab.rs` |
| `apps/editor-ui/src/features/editor/collaboration/*` | Presence avatars, lock indicators, conflict review UI | **CREATE** | No UI code exists | IPC |
| `apps/desktop/src-tauri/src/ai/credentials.rs` (pattern only) | Credential vault reuse for server tokens | **ADAPT** | `keyring`-backed vault already exists at `ai/credentials.rs:1-18`, `:104-107` | `keyring` |
| `apps/desktop/src-tauri/src/state/core.rs` | VCS switch | **NO CHANGE** | Product decision is a given constraint (`state/core.rs:44`) | — |
| `rust/engine/crates/octavius-vcs/*` | Merge/canonical/objects | **NO CHANGE (dependency reuse)** | Already implements the hard semantics | `octavius-core` |

---

## E3 · Proposed contracts (PROPOSED — none exists today)

### E3.1 Authority and revision fence

```text
PROPOSED (not implemented)

ProjectSession {
  project_id: string          // stable project identity
  session_id: uuid
  authority_epoch: u64        // bumped when the authority changes (server restart, project swap)
  revision: u64              // monotonic accepted-operation counter
  base_snapshot_id: string   // content hash of last checkpoint
}

Fence { authority_epoch, revision }
```

Rule: every client operation carries the `Fence` it was computed against. The authority accepts an operation only if its fence equals the current authority state, otherwise it returns `Stale { current: Fence }` and the client must rebase. This mirrors the existing local fence idea in `dispatch_fenced.rs:22-34` (`RevisionFence { epoch, revision }`, `ProjectEpoch`) — that local contract is `VERIFIED`; the network version is `PROPOSED`.

### E3.2 Operation envelope

```text
PROPOSED

OperationEnvelope {
  op_id: uuid                // idempotency key; replays return the stored receipt
  session_id: uuid
  client_id: uuid
  base: Fence
  command: EditorCommand     // the existing 118-command wire model
  client_seq: u64
}

OperationReceipt {
  op_id: uuid
  accepted: bool
  resulting_fence: Fence
  changed_slices: [string]
  conflict: Option<ConflictRef>   // if the op needs merge review
}
```

Idempotency requirement: replaying the same `op_id` with the same command returns the stored receipt; a different command under the same `op_id` is rejected (`IdReused`), following the local receipt semantics in `dispatch_fenced.rs:111-153`.

### E3.3 Presence (ephemeral, never persisted)

```text
PROPOSED

Presence { client_id, display_name, color, playhead_ms, selection: [entity_id], active_clip_id, ttl_ms }
```

Presence is not part of the project, not saved, and not merged.

### E3.4 Edit leases

```text
PROPOSED

LeaseRequest { scope: LeaseScope, ttl_ms }
LeaseScope = Project | Sequence(id) | Track(id) | Clip(id) | Keyframe(clip_id, property_path)
LeaseGrant { lease_id, holder: client_id, scope, fencing_token: u64, expires_at_ms }
```

Leases are advisory UX guards; correctness still comes from the authority fence. An expired lease can be re-granted with a higher fencing token, and a stale holder's operations are rejected by the authority.

### E3.5 Checkpoint and merge review

```text
PROPOSED

Checkpoint { checkpoint_id, session_id, revision, snapshot_id, parents: [checkpoint_id], created_by, message }
MergeReview { base_checkpoint, ours, theirs, conflicts: [MergeConflict], resolution: Option<ConflictResolutionMap> }
```

`MergeConflict` and `ConflictResolutionMap` are the **existing** VCS types (`merge/conflict.rs`, exported at `lib.rs:46-49`); the network envelope is new.

### E3.6 Asset manifest

```text
PROPOSED

AssetEntry { asset_id: "sha256:<hex>", size: u64, media_kind, package_path: Option<string> }
AssetManifest { project_id, entries: [AssetEntry] }
AssetRequest { asset_ids: [string] }
```

Identity is the existing SHA-256 content identity (asset store and connector media map); transport is new.

---

## E4 · Integration path

### E4.1 Target architecture

```mermaid
flowchart LR
  subgraph Client A
    UI[Editor UI] -->|EditorCommand| DRV[dispatch_fenced]
    DRV --> STORE[(Local Store)]
    DRV --> CLIENT[collab client]
    CLIENT --> OPLOG[(Pending op log)]
    CLIENT --> ASSET[(Local asset store)]
  end
  subgraph Authority
    SRV[octavius-collab-server] --> AUTH[Authority fence]
    SRV --> OPS[(Durable op log)]
    SRV --> CKPT[(Checkpoint store<br/>octavius-vcs objects)]
    SRV --> MERGE[three_way_merge<br/>octavius-vcs]
    SRV --> PRES[Presence / leases]
  end
  CLIENT <-->|TLS WebSocket| SRV
  ASSET <-->|content-addressed transfer| SRV
  CKPT -.->|reuse| VCS[octavius-vcs library]
  MERGE -.->|reuse| VCS
  KILL[VCS_ENABLED=false<br/>state/core.rs:44] -.->|unchanged constraint| STORE
```

The desktop's built-in VCS switch stays out of this path; collaboration does not call `ensure_vcs_engine`.

### E4.2 Phased path

| Phase | Deliverable | Exit criterion | Depends on |
|---|---|---|---|
| P0 | Contracts + offline op log + local authority simulation | Two in-process clients converge on a recorded op order | E3 |
| P1 | Server authority with durable log and reconnect | Client kill/restart resumes without duplication or loss | P0 |
| P2 | Asset sync and missing-media policy | A project opened on a second machine resolves all assets or reports each missing one | P1 |
| P3 | Async merge review using `octavius-vcs` at checkpoints | Divergent checkpoints merge cleanly or present typed conflicts | P2 |
| P4 | Presence + advisory leases + permission model | Role denial and lease expiry are enforced and observable | P1 |
| P5 | Hardening: TLS, audit, rate limits, deployment | Security review passes; offline and partition scenarios pass | P4 |

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
  [*] --> Disconnected
  Disconnected --> Joining: join(project_id, token)
  Joining --> Syncing: authenticated
  Joining --> Rejected: auth / permission failure
  Syncing --> Live: base snapshot + assets resolved
  Live --> Reconnecting: transport loss
  Reconnecting --> Syncing: resume with fence
  Reconnecting --> OfflineEditing: user continues locally
  OfflineEditing --> Syncing: reconnect
  Live --> MergeReview: checkpoint divergence
  MergeReview --> Live: clean or resolved
  MergeReview --> ConflictBlocked: unresolved conflicts
  ConflictBlocked --> MergeReview: resolution submitted
  Live --> [*]: leave / project close
  Rejected --> [*]
```

Session lifecycle invariants:
1. A client never applies an unacknowledged operation to authoritative state; it may apply optimistically locally and must be able to roll back to the last authoritative snapshot.
2. `authority_epoch` changes invalidate all outstanding client fences; clients must resync.
3. Presence and leases expire; project data does not depend on them.
4. A checkpoint is the only durable cross-client artefact; presence/ops are session-scoped after compaction.

---

## E6 · Concurrency and performance

| Concern | Today (verified) | Proposed design |
|---|---|---|
| Writer model | Single in-process `Store` mutex (`dispatch.rs:32-69` via draft 03; `state/core.rs:54`) | Single authority serializes accepted ops; no distributed write merge at op time |
| Local merge cost | Whole-project canonicalization and 3-way merge over the entire `Project` (`canonical.rs:68-85`; `merge/mod.rs:81+`) | Do not merge per keystroke. Send commands; checkpoint every N seconds/ops and merge only at checkpoints |
| Snapshot size | Whole project JSON per snapshot; chunked snapshots share unchanged top-level keys (`objects_chunked.rs:1-18`) | Reuse chunk sharing for checkpoints; content-addressed upload avoids resending unchanged chunks |
| Presence | None | Coalesce to ≤10 Hz, drop stale entries by TTL |
| Backpressure | Local dispatch is synchronous | Bounded pending queue; `Stale` responses force resync rather than unbounded rebase |
| Locking | Whole-repo OS exclusive lock `share_mode(0)` (`transaction/lock.rs:34-53`) | Item leases + authority fencing; never share one OS lock across users |
| Benchmarks | No collaboration benchmark exists; VCS scale bench exists but no committed results (`bin/scale_bench.rs`, draft 08 UNKNOWN) | Add latency/throughput budgets in E8 |

`INFERRED` performance statement: because a snapshot is the entire canonical project, per-edit network snapshots would be O(project size). The command-stream design avoids that; it is an inference from the verified snapshot model, not a measured result.

---

## E7 · Failure handling (no partially mutated state)

| Failure | Required behaviour | Reuses |
|---|---|---|
| Client submits op with stale fence | Reject with `Stale`; client rebases from the authoritative snapshot; no partial application | Fence concept (`dispatch_fenced.rs:22-34`) |
| Duplicate op after reconnect | Return stored receipt; never apply twice | Receipt pattern (`dispatch_fenced.rs:111-153`) |
| Server crash mid-op | Durable op log + checkpoint; on restart, replay to last committed op; uncommitted op is not visible | Journaled transaction pattern (`transaction/manager.rs`) |
| Authority changes (server restart/leader change) | Bump `authority_epoch`; all old fences invalid; clients resync | Refs publication classification (`refs_publication.rs:340-380`, as documented in draft 08) |
| Merge conflict at checkpoint | Checkpoint publication blocked; `MergeReview` shows typed conflicts; no partial merged project is published | `MergeResult::Conflicted` + resolve map (`combine.rs:129-154`) |
| Asset missing | Block checkpoint or mark asset unresolved, never silently substitute | Render manifest never substitutes defaults (`render_manifest.rs:23-24`) |
| Lease expiry during edit | Holder's next op is rejected with `LeaseLost`; its local changes remain in the pending log for rebase | Lease/fencing (new) |
| Partition/offline | Local edits queue; on reconnect they are rebased and either accepted or surfaced as conflicts | Local snapshot model |
| Permission revoked mid-session | Server rejects further ops; client keeps local copy but cannot checkpoint | New authz |

Invariant: **the authority publishes either the previous checkpoint or a complete new one**, never a partially merged project. This follows the existing local rule that a conflicted merge does not publish (`combine.rs:129-154`).

---

## E8 · Measurable tests and acceptance

| # | Test | Type | Acceptance |
|---|---|---|---|
| T1 | Two clients submit interleaved non-conflicting commands; both converge | Integration | Identical canonical project hash on both clients and server |
| T2 | Two clients edit the same scalar; checkpoint triggers merge review | Integration | Exactly one typed conflict; no checkpoint published until resolution |
| T3 | Replay the same `op_id` 100 times | Unit | One receipt stored; project hash unchanged after replays |
| T4 | Kill server after durable op write but before ack; client retries | Crash | No duplicate op; final state equals a single application |
| T5 | Client offline for N edits, reconnects against a moved head | Integration | All N either accepted after rebase or reported as conflicts; zero silent losses |
| T6 | Lease expired, stale holder submits | Unit | `LeaseLost`; no mutation |
| T7 | Role `reviewer` attempts an edit | Integration | `PermissionDenied`; revision unchanged |
| T8 | Asset on second machine missing | Integration | Named missing asset; no silent placeholder |
| T9 | Presence storm (1,000 updates/s) | Perf | Coalesced; project latency unaffected beyond budget |
| T10 | Checkpoint merge on the largest benchmark project | Perf | Merge time recorded (budget TBD under unresolved decision U6) |

`NOT TESTED` today: none of these exist; all are acceptance criteria for future work.

---

## Unresolved decisions

| # | Decision | Options | Blocks |
|---|---|---|---|
| U1 | Authority topology | Central server / elected peer / managed cloud | E4 P1 |
| U2 | Sync model | Command log + server serialization / CRDT / full-snapshot merge only | E3, E6 |
| U3 | Identity provider | Local accounts / OIDC / OS identity | E3.3, E4 P4 |
| U4 | Permission granularity | Project-level roles / per-item ACLs | E3.4 |
| U5 | Asset sharing scope | Metadata only / full media proxy / original media | E3.6 |
| U6 | Performance budget | Max merge ms and max op latency at target project size | E8 T10 |
| U7 | Encryption at rest / in transit | TLS only / TLS + project encryption | E4 P5 |
| U8 | Offline policy | Unlimited offline edits / bounded queue | E5 |
| U9 | Deployment target | Windows-only service / cross-platform | E4 P5 |
| U10 | Whether checkpoints are exposed to users as "versions" | Hidden auto-checkpoints / visible history | E5, UI |

---

## Appendix · Claim ledger

| Claim | Evidence | Classification |
|---|---|---|
| VCS is a native snapshot/DAG engine | `lib.rs:1-5`, `objects.rs:47-61`, `:136-153` | `VERIFIED` |
| 17 merge adapters exist | `adapter/mod.rs:82-104` | `VERIFIED` |
| Refs use generation + hash CAS | `refs_manifest.rs:388-438` | `VERIFIED` |
| OS exclusive lock is cross-process authority | `transaction/lock.rs:1-4`, `:28-54` | `VERIFIED` |
| VCS is disabled in the product | `state/core.rs:44`, `:571-575`; `native-vcs-client.ts:29`, `:37` | `VERIFIED` |
| No collaboration/presence/identity/ACL code exists | repo-wide grep, 0 matches; VCS identity is optional `author` (`objects.rs:146`) | `NOT FOUND` |
| Media bytes are not stored by VCS | `adapter/media.rs:12-18`; `render_manifest.rs:10-11`; `repository/mod.rs:197-205` | `VERIFIED` |
| VCS tests exist but were not run here | 103 files under `tests/` | `NOT TESTED` |
| Command-stream sync will beat per-edit snapshot sync | Inferred from whole-project canonical snapshots | `INFERRED` |
| All E3 contracts | None implemented | `PROPOSED` |
