# Octavius Studio — VCS Production Architecture and Implementation Plan

**Status:** Approved architecture (frozen v3.1) plus Implementation Quality and Verification Addendum v1.2; not yet implemented
**Scope:** Native version control for Octavius Studio (`octavius-vcs`, `octavius-core`, `octavius-format`, Tauri bridge, presentation layer)
**Audience:** The implementing agent, reviewers, and the independent production auditor
**Rule:** Every statement is either marked **VERIFIED** against source, **PROPOSED** design, or **UNRESOLVED**. No claim of production readiness is made here.

This document supersedes prior architecture drafts in this folder for *design authority*. It does not erase their history; it records what was found, what was wrong in earlier drafts, and what must now be built.

**Document control**

| Field | Value |
|---|---|
| Version | 3.1 (frozen architecture) + **Implementation Quality and Verification Addendum v1.2** |
| Date | 2026-11-05 |
| Predecessors | `implementation plan.md`, `implmentation plan fixes.md`, `limitations.md`, v3.0 of this document |
| Change class | Final targeted contract corrections (rollback generation, store boundary), the controlled §20 addendum, the five pre-implementation clarifications in §20.10, and the seven second-review corrections in §20.11; no source modified |
| Next action | **Frozen.** P0-1 implementation begins only after the §20 gates are adopted. Further changes require implementation evidence of a genuine defect |
| Readiness claim | **Approved design is not production readiness.** No phase, and no P0–P3 completion, is evidence of a production-ready VCS. See §1.4 and §20.9 |

**Contents**

- [0. How to read this document](#0-how-to-read-this-document)
- [1. Executive summary](#1-executive-summary)
- [2. Evidence baseline](#2-evidence-baseline)
- [3. Guarantee model](#3-guarantee-model)
- [4. Contracts C1–C10](#4-contracts-c1c10)
- [5. Property schema specification](#5-property-schema-specification)
- [6. Entity identity and legacy migration](#6-entity-identity-and-legacy-migration)
- [7. Relationship edges](#7-relationship-edges)
- [8. Duplicate representation reconciliation](#8-duplicate-representation-reconciliation)
- [9. Merge semantics by subsystem](#9-merge-semantics-by-subsystem)
- [10. Storage architecture](#10-storage-architecture)
- [11. Security and threat model](#11-security-and-threat-model)
- [12. Determinism specification](#12-determinism-specification)
- [13. Invariants I1–I18](#13-invariants-i1i18)
- [14. Implementation phases](#14-implementation-phases)
- [15. Test plan](#15-test-plan)
- [16. Runtime verification checklist](#16-runtime-verification-checklist)
- [17. Unresolved decisions](#17-unresolved-decisions)
- [18. Residual risks](#18-residual-risks)
- [19. Appendices](#19-appendices)
- [20. Implementation Quality and Verification Addendum — v1.2](#20-implementation-quality-and-verification-addendum--v12)

---

## 0. How to read this document

### 0.1 Verification labels

| Label | Meaning |
|---|---|
| **VERIFIED** | Confirmed by reading the named source file and line range |
| **PARTIAL** | Some of the claim is confirmed; the rest depends on runtime behaviour |
| **MISSING** | The capability does not exist in source |
| **BROKEN** | The capability exists but violates its stated contract |
| **NOT VERIFIED** | Not inspected; must appear in §16 |
| **PROPOSED** | Design decision made here; not yet in source |

### 0.2 Non-goals

- Rewriting the Octavius project model into a new serialization shape. `Project`, `Sequence`, `Track`, `Clip` stay structurally as they are; VCS adapts to them. The one permitted additive change is the shared rational timebase field on `Sequence` (§C3), because an exact timebase cannot be reconstructed from `fps: f64` after the fact.
- Replacing `octavius-core::time::{Tick, FrameRate}`. The existing implementation is the foundation.
- Building a second content catalog. `effects_registry`, `fonts_registry`, `transitions_registry`, `audio_registry`, `lumetric_registry` remain the content catalogs. The Version Adapter Registry is a separate, VCS-only layer.
- Nested sequences. The editor model has no nested-sequence entity; the registry must be able to accept one later, but no adapter may fake it now.
- Preventing reverse engineering. Not achievable for a local desktop application. See §11.5.

### 0.3 Terminology

| Term | Meaning |
|---|---|
| **Snapshot** | Immutable canonical project content, content-addressed |
| **Commit** | Immutable node in history: parents + snapshot + metadata |
| **Branch** | Mutable named reference to a commit |
| **Edge** | A first-class parent/child relationship between entities |
| **Projection** | A legacy model field derived from an edge (`clip_ids`, `track_id`) |
| **Subsystem** | A coherent slice of persistent project state with one adapter |
| **Adapter** | Rust code that reads/writes/diffs/merges/restores/validates one subsystem |
| **Tier** | Capability level declared by an adapter |
| **Coverage** | The fraction of persistent fields with a declared schema |
| **Totality** | The property that merge examines every field and never defaults |

### 0.4 Accepted corrections and explicit retractions

These are recorded so the reasoning cannot be lost or silently reversed later.

| # | Earlier statement | Status | Corrected position |
|---|---|---|---|
| R1 | "Sort arrays such as `applied_effects`, `clip_ids`, keyframes and mask points by stable ID before hashing." | **Retracted** | Canonicalisation is schema-declared per collection. Effects, mask paths, caption words and ordered membership preserve semantic order. Only unordered sets sort by ID. (§C1) |
| R2 | "Commit identity is reproducible only within a run." | **Retracted** | A hash is deterministic for identical input. The payload varies because it contains timestamps. Commit identity is now fully specified and branch-independent. (§C2) |
| R3 | "Remove `ours.clone()` as the merge seed." | **Retracted** | Seeding from ours is permitted. The requirement is exhaustive field coverage with no default arm. (§C5) |
| R4 | Commit payload retained `branch_id` and `sequence_number` while excluding them from the hash. | **Corrected** | Both are removed from the immutable payload. Branch data lives in branch records; the ordinal lives in a rebuildable commit index. (§C2) |
| R5 | Membership described as both an unordered edge set and an ordered list. | **Corrected** | Membership is an ordered relationship edge; merge handles membership and position. (§C4, §7) |
| R6 | "Only the eight presets are usable." | **Corrected** | Presets are a UI convenience. Any rationally exact rate is representable, including 120 fps. (§C3) |
| R7 | Legacy conversion "within 0.5 tick". | **Corrected** | Quantisation is ≤ 0.5 tick relative to the represented f64; the original decimal also carries f64 representation error. (§C3) |
| R8 | Cardinality rules stated as guarantees while also listed as unresolved. | **Corrected** | Every constraint is labelled VERIFIED, PROPOSED or UNRESOLVED. (§C4) |
| R9 | Asset portability solved by relative paths. | **Corrected** | Path portability is not byte portability. Dependencies carry a checksum and an explicit missing/mismatch state. (§C7) |
| R10 | Revert described ambiguously as "not an inverse patch". | **Corrected** | Argument order verified as mathematically correct; remaining defects are ancestry, root, mainline, conflict objects and exposure. (§C6) |
| R11 | Conflict ordering called nondeterministic. | **Corrected** | Conflict output is sorted deterministically. (§C5) |
| R12 | GC roots under-specified. | **Corrected** | Roots and transitive edges enumerated, including leases, recovery and pending transactions. (§C9) |
| R13 | Signatures assumed sufficient for tamper evidence. | **Corrected** | Signatures require a protected trust anchor; rollback detection requires a monotonic counter or external anchor. (§C10) |
| R14 | Set merge used "remove only if removed on both". | **Retracted** | Presence is compared against the base. A removal on one side survives an unchanged side; removal vs modification or conflicting reference is a conflict. (§5.5, §7.4) |
| R15 | Historical identity was assigned independently per snapshot by ordinal. | **Retracted** | Identity lineage propagates through the commit DAG. Ambiguous lineage is reported, not guessed. A pre-v2 legacy boundary is defined as the fallback. (§6.3) |
| R16 | Snapshot envelope metadata was conflated with snapshot identity. | **Corrected** | Snapshot content identity is the SHA-256 of the uncompressed canonical project. Compression, byte counts and timestamps are storage-envelope metadata outside that identity. (§10.2–§10.3) |
| R17 | I17 required HEAD, the project file and the store to agree. | **Retracted** | HEAD is the last committed state; the project file and store may legitimately hold unsaved edits. Consistency is defined over branch, HEAD, working project, in-memory project, dirty flag and recovery journal. (§13) |
| R18 | P0-1 depended on a schema registry scheduled in P1. | **Corrected** | P0 ships a minimal static coverage/property/collection manifest. P1 generalises it into the Version Adapter Registry. No phase may depend on later infrastructure. (§14.0) |
| R19 | Project subsystem coverage omitted top-level collections and the library. | **Corrected** | `Project.effects`, `assets`, `keyframes`, `markers`, `uploads`, `folders`, `fonts`, `global_grading` and `clip.details.transition` receive explicit owners. A dedicated library adapter owns folders and uploads. (§2.2, §8.2, §9.2) |
| R20 | `KeyframeTrack` and `clip.keyframe_ids` identity were left undefined. | **Corrected** | A `KeyframeTrack` has the composite identity `(clip_id, canonical_property_path)`. `keyframe_ids` is a legacy, currently unwritten projection and is never authoritative. (§C4, §7.5) |
| R21 | Property-schema examples asserted unverified units and domains. | **Corrected** | `details.volume` is percent 0–200 with 100 = unity; `fadeInMs` and keyframe `time` are clip-local milliseconds; mask points are typed `MaskPoint` entities. (§5.12) |
| R22 | Security treated "unsigned" and "unverifiable" as the same state. | **Corrected** | Six explicit verification statuses; unsigned is a normal state, not corruption. Trust anchors require explicit pinning. (§11.3) |
| R23 | Adapter capabilities were said to be inferred from implemented methods. | **Retracted** | Rust cannot infer intent from a method body. Capabilities are explicit, validated and composed; all fallible adapter operations return typed `Result`. (§Appendix B) |
| R24 | "Update refs and HEAD in one atomic ref write." | **Retracted** | Branch refs and HEAD are separate files in v1 and cannot be replaced by one rename. v2 uses one authoritative `refs.json` manifest with a monotonic generation; individual ref files are rebuildable projections. (§10.1, §10.6) |
| R25 | The resolution enum was assumed to cover every conflict kind. | **Corrected** | Legal resolutions are defined exhaustively per `ConflictKind`, including `OrderAmbiguous` and `DanglingReference`; `AmbiguousBase` is non-resolvable and aborts the merge. (§9.5) |
| R26 | P0-1's gate required I13 while its work list omitted merge-base implementation. | **Corrected** | Unique maximal common ancestor detection and `AmbiguousMergeBase` / `UnrelatedHistories` refusal are P0-1 work items; P1 only hardens them. (§9.6, P0-1) |
| R27 | Rollback could rewrite the manifest at `refs_generation_before`. | **Retracted** | Rollback is a `CompensatingRollback` transaction that publishes the before *contents* at a new, higher generation and links the original record. A published generation is never reused or decreased. (§10.6, §10.8) |
| R28 | The native in-memory project was part of the mutating write sequence. | **Corrected** | The store is a derived view. The candidate is built and validated off to the side and installed by one atomic swap only after the working-file rename is durable; it is rebuilt from disk on restart. (§10.8, I17) |
| R29 | Temporal schema named domains only, so a fade duration and a keyframe position shared one type. | **Corrected** | `TemporalKind { Position, Duration, SampleIndex }` × `TimeDomain` × `Unit`; kind mismatch is `TemporalKindMismatch` and is never coerced. (§5.4, §C3, I14) |
| R30 | `merge_sequence` behaviour was described but no complete deterministic algorithm was specified; the `merge_tree` pseudocode filtered an `Option`. | **Corrected** | §7.3.1 is the normative algorithm: anchoring, cycles, ambiguity, deterministic tie-breaks; §7.4 filters the vector, not the `Option`. (§7.3.1, §7.4, §15.13) |
| R31 | Same-process failure after refs publication had no defined outcome. | **Corrected** | After the publication boundary every failure resolves to `Complete`, `Compensate` or `RecoveryRequired`; no ambiguous success or generic error. (§10.8, §15.12) |
| R32 | Authority for safety refs was not inventoried; branch/milestone lifecycle was not allocated to a phase. | **Corrected** | §10.1.1 inventories every reference type with authority, update protocol, signature coverage, generation and GC rules; P1/P4 own branch and milestone lifecycle. (§10.1.1, P1, P4) |
| R33 | Dependency portability covered bytes but not rendering dependencies. | **Corrected** | An explicit render-dependency manifest pins fonts, LUTs, effect/transition implementations and runtime version; missing historical implementations are reported, never substituted. (§C7, §10.10, §15.17) |
| R34 | No file-size, module-structure or test-execution contract existed. | **Corrected** | §20 is the controlled addendum: 400-line limit (warn 320), required module/API/schema/test layout, T0–T4 tiers, traceability and per-phase evidence. (§20) |
| R35 | The ordered-sequence algorithm built an all-pairs precedence graph, which contradicts its own 5,000-element bounded-time test. | **Corrected** | Constraints are built from **adjacent pairs only** (at most `2(n-1)` edges); cycle detection runs on the sparse graph; target `O(n log n + a log a)`; §15.13 measures runtime and peak memory. (§7.3.1, §10.11, §15.13) PROPOSED algorithm; complexity contradiction VERIFIED. |
| R36 | Synthetic ordering provenance was described but had no representation, persistence or hash. | **Corrected** | `OrderDecision` records are returned by `merge_sequence`, carried by `merge_tree`, serialised canonically, content-addressed under `objects/order-decisions/` and referenced by `order_decisions_id` in the commit payload; later diffs classify them as merge convention, not user intent. (§7.3.1, §7.4, §C2, §10.1, §15.13) PROPOSED; representation gap VERIFIED. |
| R37 | The 400-line limit had no counting rule, so two implementers could measure the same file differently. | **Corrected** | Physical-line counting is defined explicitly: blank, comment-only and doc-comment lines count; macro-expanded code does not exempt the handwritten file; a final line without a newline counts; CRLF and LF are equivalent; the checker scans all maintained handwritten files and exemptions are auditable. (§20.2) PROPOSED; ambiguity VERIFIED. |
| R38 | Folder terminology implied a folder hierarchy that does not exist in the model. | **Corrected** | `ProjectFolder` is `{ id, name, created_at }` with no `parent_id` (`model.rs:782-786`). The only library relationship is `UploadedFile.folder_id`, a 0..1 membership edge to a flat folder. No folder→folder edge, no nesting; "folder contents" is the `Project.uploads` subsequence filtered by `folder_id`. (§8.2, §9.2, §7.3.1, P3, §15.21) **VERIFIED** model shape; terminology corrected. |
| R39 | No fixture exercised the whole project across every subsystem and the full lifecycle. | **Corrected** | §15.17.1 adds the T3 Complex Project Preservation fixture and the Create → Save → Commit → Branch → Edit → Merge → Restore → Restart → Verify journey, plus an explicit output-verification tolerance policy. (§15.2, §15.17.1, §20.6) PROPOSED; coverage gap VERIFIED. |
| R40 | Cycle handling contradicted itself: Kahn-left nodes (in-cycle *and* downstream) were described, but only cycle members were omitted from `order`, so a downstream node could be emitted before its unresolved predecessor. | **Corrected** | §7.3.1 defines cycle members via strongly connected components and a separate **blocked set** (cycle members + every node transitively reachable from them). Neither set is emitted; both appear in one `OrderConflict` as `cycle_ids` + `deferred_ids`; an `Order` resolution must permute all of them. Step 7 admits both. (§7.3.1, §15.13, §20.11) PROPOSED; contradiction VERIFIED and now closed. |
| R41 | The `O(n log n + a log a)` bound was asserted, but no indexing or one-pass strategy was specified for anchors, transitive additions or nested-pair comparison, so a naive implementation could rescan per addition and become quadratic. | **Corrected** | §7.3.1 Step 4 is now a one-pass scan with `id → index` maps, left-to-right anchor tracking, a topological pass over the addition-anchor graph, and O(1) nested-pair comparison; §15.20 benchmarks adversarial insertion patterns, not only the 5,000-element happy path. (§7.3.1, §15.20, §20.11) PROPOSED; gap VERIFIED and now specified. |
| R42 | `OrderDecision` canonical sorting used `(collection, anchor_prev, anchor_next)`, which is not unique, yet the record is content-addressed and part of commit identity. | **Corrected** | Canonical ordering is now the total key `(collection, anchor_prev_or_empty, anchor_next_or_empty, reason, parent_order, ours_ids, theirs_ids, decision_id)` where `decision_id = SHA-256(canonical bytes of the single decision)`; identical decisions are deduplicated before hashing. (§7.3.1, §15.14.1, §20.11) PROPOSED; non-uniqueness VERIFIED and now total. |
| R43 | `TransactionRecord` carried mutable `status` and `compensated_by_txn_id` fields while the same section declared the record immutable and status/link changes as an append-only event fold — two competing authorities for recovery. | **Corrected** | §10.8 now separates **immutable intent** (`TransactionIntent`, written once, no status/link fields), **append-only events** (`transactions/<txn_id>.events.jsonl`: `Pending`, `Committed`, `RolledBack`, `Conflict`, `RecoveryRequired`, `CompensationStarted`, `CompensationCompleted`, `Resolved`, `Abandoned`) and a **derived `TransactionView`** (effective status + compensation links) obtained by folding the events. Recovery replays intent + events. (§10.8, §10.1.1, §15.12, §20.11) PROPOSED; contradiction VERIFIED and now separated. |
| R44 | §15.13 tested contradictory reorders but did not distinguish cycle members, downstream-blocked nodes and independent nodes. | **Corrected** | §15.13 gains separate fixtures for a pure cycle, a cycle with a downstream chain, a cycle with an independent component, two disjoint cycles, and nodes anchored to blocked IDs. (§15.13, §20.6, §20.11) PROPOSED; coverage gap VERIFIED and now closed. |
| R45 | The complex-project fixture allowed either a conflict-free merge or one conflict per subsystem, so unnecessary conflicts would still pass. | **Corrected** | §15.17.0 now prescribes the expected outcome per subsystem: disjoint edits **must merge clean**, genuinely incompatible edits **must conflict**, and opaque subsystems **must be preserved without a semantic-merge claim**. (§15.17.0, §20.6, §20.11) PROPOSED; ambiguity VERIFIED and now prescribed. |
| R46 | Navigation metadata was inconsistent: the contents list linked §20 as v1.0 while the document control said v1.1. | **Corrected** | Header, contents and headings all read **v1.2**; §20.10 (v1.1 clarifications) and §20.11 (this pass) are distinct. (§0, §20, §20.11) Editorial; inconsistency VERIFIED and now fixed. |

---

## 1. Executive summary

### 1.1 What exists today

A working snapshot-history engine with content-addressed snapshots, a commit DAG, branches, milestones, a partial semantic diff, a partial three-way merge, transactions for some operations, and GC. It is a real foundation, not a prototype.

### 1.2 What is broken today — the ten findings that drive this plan

1. **Merge silently keeps ours.** `three_way_merge` seeds from `ours.clone()` (`merge.rs:79-80`) and only examines a handful of fields. `clip.details` (~170 keys), `display`, keyframes, masks, audio, captions and membership are never merged. **VERIFIED**
2. **An added clip becomes invisible after merge.** `merge.rs:226-228` inserts the clip into `merged.clips` but never appends it to `track.clip_ids`, the authoritative membership list. **VERIFIED**
3. **A partial conflict resolution still commits.** `combine_branches` passes the caller's resolution map to `resolve_merge_conflicts`, which leaves unresolved conflicts at the ours-based `partial` project, then writes a merge commit. **VERIFIED**
4. **Merge has no transaction.** `save_merge_commit` (`operations.rs:402-463`) writes objects and updates the ref without `TransactionManager`. **VERIFIED**
5. **Crash recovery can delete a saved version.** `save_version` updates the branch ref before committing the transaction (`operations.rs:149-158`); recovery always rolls back to `head_commit_before` (`transaction.rs:192-198`). **VERIFIED**
6. **GC protects nothing for active transactions.** GC reads `head_commit_id`/`snapshot_id` (`maintenance.rs:288-292`), but `TransactionRecord` writes `head_commit_before/after` and `snapshot_hash_before/after` (`transaction.rs:57-60`). **VERIFIED**
7. **Branch switch can desynchronise HEAD and the project file.** `switch_branch` writes `HEAD`, returns a `Project`, and the frontend hydrates; no file write, no dirty check (`operations.rs:194-225`, `commands/vcs.rs:214`). **VERIFIED**
8. **Branch identity is inside commit identity.** `branch_id` is hashed into the commit (`objects.rs:122-168`), so identical commits cannot be shared across branches. **VERIFIED**
9. **History is partially unmergeable and untraversable.** `list_versions` walks first parents only, unpaged (`lib.rs:74-93`); `CommitDag::load_from_repo` reads every commit object. **VERIFIED**
10. **The repository is neither verified on read nor hardened on input.** Reads decode without hash verification (`repository.rs:158-163`), object paths are unvalidated (`repository.rs:135-139`), decompression is unbounded (`objects.rs:42-52`). **VERIFIED**

### 1.3 What is approved

- The two-registry architecture: a native Version Adapter Registry (authoritative Rust semantics) and a frontend Presentation Registry (display only).
- Schema-aware canonicalisation.
- First-class relationship edges.
- Stable identity with versioned migration.
- Merge totality and fail-closed conflict handling.
- Eighteen invariants with executable tests.
- The phase order in §14.
- The implementation-quality contract in §20 (file limits, module separation, test tiers, traceability, evidence).

### 1.4 What "production ready" means here

Not "no possible failure". It means:

> Every persistent object has a defined identity; every change is accounted for; every unsupported merge fails explicitly; every dependency is validated; every recovery operation has a demonstrable consistency guarantee; and every residual risk is written down with an owner.

**Approved design ≠ production-ready.** This document records an architecture and an implementation plan. Nothing in it is evidence that a working, portable, scalable or independently accepted VCS exists. P0–P3 passing their gates proves core merge, relationship and crash-safety foundations; it does not prove production readiness. That requires P4–P7, platform results and independent audit (§20.9).

That is the standard this plan is measured against.

### 1.5 Order of work

1. Adopt the §20 quality gates (file limit, module layout, test tiers, evidence).
2. Land the P0 corrections: temporal kind, ordered-sequence merge, same-process recovery, reference inventory.
3. P0 (merge, relationships, crash safety) lands **before** any adapter. A registry built on a merge that still keeps ours silently would make data loss more legible, not less likely.
4. P1–P7 follow the phase gates in §14; no phase is complete on compilation.

Document correction in this pass changed no source code. The first code change is P0-1, and it starts only when the §20 gates are adopted.

---

## 2. Evidence baseline

### 2.1 File inventory examined

| File | Size | Role |
|---|---|---|
| `rust/engine/crates/octavius-vcs/src/canonical.rs` | 5.2 KB | Canonical JSON, transient stripping, hashing |
| `rust/engine/crates/octavius-vcs/src/dag.rs` | 13.8 KB | DAG load, generations, LCA, graph view |
| `rust/engine/crates/octavius-vcs/src/diff.rs` | 33.4 KB | Semantic diff |
| `rust/engine/crates/octavius-vcs/src/lib.rs` | 7.3 KB | `VcsEngine` facade |
| `rust/engine/crates/octavius-vcs/src/maintenance.rs` | 18.9 KB | Integrity, leases, GC |
| `rust/engine/crates/octavius-vcs/src/merge.rs` | 38.7 KB | Three-way merge, conflict resolution |
| `rust/engine/crates/octavius-vcs/src/objects.rs` | 9.2 KB | Snapshot/commit objects |
| `rust/engine/crates/octavius-vcs/src/operations.rs` | 22.0 KB | Save, branch, switch, restore, merge, cherry-pick, revert |
| `rust/engine/crates/octavius-vcs/src/repository.rs` | 18.3 KB | Layout, refs, branches, reflog |
| `rust/engine/crates/octavius-vcs/src/transaction.rs` | 8.5 KB | Transaction records and recovery |
| `rust/engine/crates/octavius-format/src/atomic.rs` | — | Atomic write, fsync, rename |
| `rust/engine/crates/octavius-format/src/recovery.rs` | — | Session lock, recovery candidates |
| `rust/engine/crates/octavius-core/src/model.rs` | — | Persistent project model |
| `rust/engine/crates/octavius-core/src/time.rs` | — | `Tick`, `FrameRate` |
| `rust/engine/crates/octavius-core/src/keyframes.rs` | — | Typed keyframe model |
| `rust/engine/crates/octavius-app/src/asset_store.rs` | — | Media byte storage |
| `apps/desktop/src-tauri/src/commands/vcs.rs` | — | Exposed VCS commands |
| `apps/desktop/src-tauri/src/commands/project.rs` | — | Project open/save |
| `apps/desktop/src-tauri/src/state/core.rs` | — | Engine resolution, store state |

### 2.2 Persistent model inventory — VERIFIED

| Entity | Location | Key fields |
|---|---|---|
| `Project` | `model.rs:887-932` | `id`, `name`, `version`, `root_sequence_id`, `sequences`, `tracks`, `clips`, `assets` (legacy), `effects` (project-local definitions), `transitions`, `captions`, `keyframes` (legacy), `markers` (legacy), `ui`, `uploads`, `folders`, `media_assets`, `show_upload_modal`, `fonts`, `keyframes_by_clip`, `background`, `view_timeline`, `timeline_markers`, `global_grading` |
| `Sequence` | `model.rs:258-268` | `id`, `name`, `duration: f64`, `fps: f64`, `canvas`, `track_ids: Vec<String>`, `background`; v2 adds additive `timebase: Option<{num, den}>` (§C3) |
| `Track` | `model.rs:236-253` | `id`, `track_type`, `group`, `name`, `order`, `locked`, `muted`, `hidden`, `clip_ids: Vec<String>`, `paired_track_id` |
| `Clip` | `model.rs:112-175` | `id`, `clip_type`, `track_id: String`, `asset_id`, `name`, `display`, `trim`, `transform`, `details: Value`, `applied_effects: Vec<AppliedEffect>`, `effect_ids`, `keyframe_ids`, `metadata`, `link_group_id`, rotoscope fields, `merged_clip_data: Option<Vec<Clip>>`, `source_fps`, `source_duration`, `insertion_in/out` |
| `TimeRange` | `model.rs:179-182` | `from: f64`, `to: f64` (milliseconds) |
| `Transition` | `model.rs:305-320` | `id`, `kind`, `outgoing_clip_id`, `incoming_clip_id: Option`, `placement`, `duration_ms`, `alignment`, `easing`, `params`, `reverse`, `handles` |
| `AppliedEffect` | `model.rs:84-90` | `id`, `kind`, `params: Value`, `enabled`; one applied instance in a clip's ordered stack |
| `Keyframe` | `keyframes.rs:52-69` | `id`, `time: f64` (clip-local ms), `value`, `interpolation`, handles, preset ref |
| `KeyframeTrack` | `keyframes.rs:73-83` | `property`, `keyframes: Vec<Keyframe>`, `default_value`, `value_type_name`; **no `id` field** |
| `MaskPoint` | `engine-core/types.ts:508-517` | `id?`, `x`, `y`, `handleIn?`, `handleOut?`; persisted inside `details.masks` |
| `MediaAsset` | `model.rs:806-830` | `id`, `name`, `kind`, `duration`, `width`, `height`, `fps`, `probe`, `persist_status`, `asset_ref`, `decode_strategy`, `native_path` |
| `UploadedFile` | `model.rs:739-777` | `id`, `file_name`, `file_path`, `file_size`, `content_type`, `type`, `object_url`, `status`, `progress`, `created_at`, `duration`, `width`, `height`, `fps`, `color`, `folder_id`, `probe` |
| `ProjectFolder` | `model.rs:779-786` | `id`, `name`, `created_at`; **flat, no `parent_id`** |
| `FontData` | `model.rs` | project font reference record |
| `GlobalGradingState` | `model.rs:858-868` | `enabled`, `params: Value` |
| `TimelineMarker` | `model.rs` | typed markers: `id`, `time_ms`, `end_time_ms?`, `label`, `color`, `type`, `clip_id?`, `notes?` |
| `Caption` | `model.rs` / `details` | captions and word-level data in `details` |

### 2.3 Verified defect register

| # | Defect | Anchor | Consequence |
|---|---|---|---|
| D1 | Merge seeded from ours; unhandled fields silently retained | `merge.rs:79-80`, `386`, `421`, `555` | Silent data loss |
| D2 | Only `name`, `trim`, `transform`, `appliedEffects` merged | `merge.rs:313-362` | `details`, `display`, keyframes, masks, audio ignored |
| D3 | Added clip not added to `track.clip_ids` | `merge.rs:226-228` | Clip invisible after merge |
| D4 | Track changes on both sides never field-merged | `merge.rs:164-199` | Disjoint edits conflict; `clip_ids` change produces empty field list |
| D5 | Media/markers merged as union by ID only | `merge.rs:568-582` | Modifications and deletions lost |
| D6 | Keyframe/effect conflicts labeled `TransitionConflict` | `merge.rs:545-556` | Wrong UI, wrong resolver |
| D7 | Incomplete resolution map still commits | `operations.rs:377-390` | Silent ours with a success commit |
| D8 | Merge writes no transaction | `operations.rs:402-463` | No crash protection |
| D9 | No common ancestor falls back to `our_head` | `operations.rs:341-342` | Wrong merge base |
| D10 | LCA is single maximal ancestor with tie-break | `dag.rs:158-194` | Criss-cross merges semantically wrong |
| D11 | Cherry-pick/revert return `Err` on conflict | `operations.rs:512-514`, `562-564` | No resolvable conflict set |
| D12 | Cherry-pick/revert not exposed | `commands/vcs.rs` handler list | No UI path |
| D13 | Revert has no ancestry check; `unwrap_or_default()` on unborn HEAD | `operations.rs:545-549` | Garbage merge / read of `""` |
| D14 | Recovery always rewinds to `head_commit_before` | `transaction.rs:192-198` | Saved version can vanish |
| D15 | Branch ref written before transaction commit | `operations.rs:149-158` | Window for D14 |
| D16 | GC active-transaction keys never match | `maintenance.rs:288-292` vs `transaction.rs:57-60` | Reachable objects collected |
| D17 | Snapshot/commit schema version hardcoded `1` | `objects.rs:79`, `operations.rs:97,123` | No envelope evolution |
| D18 | `branch_id` inside commit hash | `objects.rs:122-168` | Branch-specific commits |
| D19 | Commit file written pretty, not canonical | `repository.rs:171` | File bytes do not hash to ID |
| D20 | Branch head written twice (`refs/heads/<id>` and `.meta.json`) | `repository.rs:272-279` | Split-brain on crash |
| D21 | Object paths unvalidated | `repository.rs:135-139` | Path traversal from IDs |
| D22 | Reads do not verify hashes | `repository.rs:158-163` | Silent corruption/tamper |
| D23 | Decompression unbounded | `objects.rs:42-52` | Memory DoS |
| D24 | Arrays not canonicalised | `canonical.rs:46-64` | Order churn changes hashes |
| D25 | History first-parent only, unpaged | `lib.rs:74-93` | Missing commits at scale |
| D26 | Full DAG loaded from disk | `dag.rs::load_from_repo` | O(n) memory |
| D27 | Repo located beside project file | `state/core.rs:346-380` | Save As / move loses history |
| D28 | Media bytes in appdata, absolute `native_path` | `asset_store.rs:17,54,92-112`, `model.rs:827` | Versions not portable |
| D29 | Branch switch does not write project file | `operations.rs:194-225` | HEAD/file disagreement |
| D30 | No branch delete/rename; branches are UUID refs | `repository.rs:297-341` | Lifecycle gaps |

### 2.4 Facts that changed the design

- `Tick` and `FrameRate` already exist and are used by playback, but **not** by the project model or VCS. `Tick` base `254_016_000_000` divides every supported preset and both audio rates exactly. **VERIFIED**
- `Clip.track_id` is a required `String`; `Track` has no sequence-owner field. **VERIFIED**
- `Keyframe` has a stable `id`. `KeyframeTrack` has no `id`; its only stable identity is `(clip_id, canonical_property_path)`. **VERIFIED** (`keyframes.rs:73-83`)
- Mask points are not `Vector2`: `MaskPoint` carries optional `id`, `x`, `y`, `handleIn` and `handleOut`. **VERIFIED** (`engine-core/types.ts:508-517`)
- `clip.details.volume` is a percentage in `0..=200` with `100` = unity, not decibels. **VERIFIED** (`media-toolbar.tsx:36-40`; `transform-tools.ts:32,91-97`)
- `clip.details.audio.fadeInMs` is a clip-local duration bounded by the clip duration, not a timeline position. **VERIFIED** (`audio-tools.ts:307-325`)
- Keyframe `time` is milliseconds from the clip start, not sequence time. **VERIFIED** (`keyframe-engine.ts:34-37`)
- `Project.effects`, `Project.keyframes` and `Project.markers` are initialised empty and are not read by any current editing path; `Project.markers` is cleared on clear-all as a compatibility write (`reduce.rs:126-130`). **VERIFIED.** Only `state.assets` is still read (`render-graph.ts:303`, `GuideLayer.tsx:78`).
- `clip.effect_ids` and `clip.keyframe_ids` are `Vec<String>`, written empty by every command path. One test fixture writes the track-shaped token `"kf-clip1-opacity"`, and one AI tool returns `{id, kind}` objects under an `effectIds` key, so the field's shape is not consistently typed. Their semantics are therefore **UNRESOLVED** and they must not be treated as authoritative. (`model.rs:146-147`; `project-tools.ts:137`; `fixtures.rs:148-149`)
- `Project.ui` is **not** uniformly transient. `ui.markIn` / `ui.markOut` are user-authored work-area marks (menu-bar actions, AI `set_work_area` tool) and are persisted with the project. Everything else in `UiState` is session/view state and is excluded by contract: selection, active track, playhead, playback, zoom/scroll, timeline visibility, layout/menu/drawer state, crop-modal staging, export progress, workspace and panel state. `ui.projectId` duplicates `Project.id` and is derived. **VERIFIED** (`model.rs:455-568`; `menu-bar.tsx:966-972`; `control-tools.ts:154-174`).
- `clip.details.transition` has no authoritative writer; it is only read for cleanup when a transition is removed (`reducer.ts:1101-1107`). Transitions are top-level `Project.transitions`. **VERIFIED**
- `clip.details` holds ~170 distinct keys across audio, text, masks, crop, effects, transitions and word-level captions. **VERIFIED by audit**
- `applied_effects` is an ordered `Vec`; its order is render-semantic. **PARTIAL** (needs §16 check 1)
- Existing content catalogs are not VCS registries and must not be duplicated. **VERIFIED**

### 2.5 What was not verified

See §16. Static reading cannot settle renderer order, UI hydration source, ordering semantics, or multi-process behaviour.

---

## 3. Guarantee model

### 3.1 The seven rules that must never be violated

1. **Never silently keep ours.** A divergence is merged or conflicted, never defaulted.
2. **Never write a commit with unresolved conflicts.**
3. **Never reconstruct a relationship heuristically.** Edges are merged once and projected.
4. **Never derive a permanent identity from a position.** Index is not identity.
5. **Never claim portability without verifying dependency bytes.**
6. **Never read an object without verifying its hash.**
7. **Never present a deterministic tie-break as a semantically correct merge base.**

### 3.2 Four separate identities

| Identity | Input | Stable across | Must not contain |
|---|---|---|---|
| Snapshot | canonical project JSON, transient UI stripped (`ui.markIn` / `ui.markOut` retained) | machines, runs, ordering, compression | timestamps, branch, app version, envelope metadata |
| Commit | canonical commit payload | any branch | `branch_id`, repo-local ordinal, self `id` |
| Branch | branch record | — | never enters a commit hash |
| Render dependency | canonical render-dependency manifest (§C7) | machines, runs | unpinned effect/font/LUT implementations; mutable external state |

The snapshot answers "what are the edits?". The commit answers "what are the edits, on which history, under which rendering pins?". The render manifest answers "which implementations produce the output?". Conflating them is the portability defect in §C7.

### 3.3 What the system guarantees, stated honestly

- **Determinism** of content identity, given canonical input and declared collection kinds.
- **Totality** of merge coverage, enforced by schema completeness tests.
- **Recoverability**: every mutating operation is either fully applied or fully absent after restart.
- **Tamper evidence** under a protected trust anchor; not tamper prevention.
- **Confidentiality** against other local users and file exfiltration when encryption is enabled; not against the owner.

---

## 4. Contracts C1–C10

### C1 — Canonicalisation

Every property path declares exactly one `collection_kind`. Canonicalisation must never change interpretation.

| Kind | Canonical rule | Hash changes on reorder | Examples |
|---|---|---|---|
| `unordered_set` | Sort by stable ID | No | media asset ID sets, font refs, membership sets only after runtime proof |
| `ordered_stack` | Preserve order | Yes | `applied_effects` |
| `temporal_ordered` | Stable sort by `time`; equal-time entries keep their existing relative order | No across distinct times; **Yes** for equal-time reorder | keyframe arrays |
| `geometric_ordered` | Preserve order | Yes | mask path points, matte paths |
| `linguistic_ordered` | Preserve order | Yes | caption words |
| `ordered_membership` | Preserve declared order | Yes | `track.clip_ids`, `sequence.track_ids` (default until U1/U3) |
| `unordered_membership` | Sort by stable ID | No | only after runtime proof |
| `ordered_entity_list` | Preserve persisted order | Yes | `uploads`, `folders`, `media_assets`, `fonts`, `timeline_markers` (provisional) |
| `keyed_map` | Sort keys; recurse values | No | `sequences`, `tracks`, `clips`, `transitions`, `assets`, `effects`, `captions`, `keyframes`, `markers`, `keyframes_by_clip` |

Rules:

- Object keys are sorted recursively (existing behaviour, `canonical.rs:46-64`).
- Arrays are canonicalised **only** according to their declared kind.
- `f64`: normalise `-0.0` to `0.0`; reject `NaN` and `±Infinity` at write time.
- Unknown JSON keys inside a registered object are canonicalised as `opaque_scalar` (keys sorted, values untouched, arrays preserved in order).
- Canonicalisation is idempotent: `canon(canon(x)) == canon(x)`.
- Canonicalisation is interpretation-preserving: a domain comparator must report equality after `decode(canon(x))`.
- **`temporal_ordered` preserves equal-time order.** `(time, id)` is retracted: it reorders keyframes that share a timestamp and changes what the evaluator returns.
  - Canonical form is a **stable sort by `time` only**. Ordering across distinct timestamps is redundant with the timestamp and may normalise; ordering among equal timestamps is semantic and is preserved verbatim.
  - Two arrays that differ only in the order of distinct timestamps canonicalise identically. Two arrays that differ in the relative order of keyframes at the **same** timestamp canonicalise differently and therefore hash differently.
  - The evaluator returns the **last** keyframe at an exact timestamp (`keyframe-engine.ts:361-367`); the Rust sampler passes the time-sorted order into the curve evaluator. Order is therefore meaningful, not incidental.
  - Writers should not create duplicates (`addKeyframe` replaces at the same time), but `moveKeyframe` can, so duplicates are legal legacy state. Merge preserves their order and never deduplicates them.
- **Derived projections are not independent merge inputs.**
  - `clip.effect_ids` is normalised from `applied_effects` (IDs in stack order) before hashing; it is never merged as a collection and never retained if it disagrees with the stack.
  - `clip.keyframe_ids` is opaque legacy (U13). It is preserved verbatim and hashed as data, but it is never regenerated from `keyframes_by_clip` and never used to decide identity or membership.
  - Neither field may create a conflict on its own, and neither may resurrect a deleted entity.

### C2 — Commit identity

**Immutable payload (schema 2):**

```
format: "octavius.commit"
schema_version: 2
parents: [commit_id, ...]          // ordered; first parent = mainline
snapshot_id: sha256_hex
message: string | null
author: string | null
committer: string | null
created_at: i64                    // author time, ms
committed_at: i64                  // committer time, ms
project_schema_version: u32
application_version: string
render_manifest_id: sha256_hex | null   // pins fonts/LUTs/effect+transition implementations/ABI (§C7)
order_decisions_id: sha256_hex | null   // merge ordering provenance, when synthetic placements exist (§7.3.1)
```

- `commit_id = SHA-256(canonical_bytes(payload))`.
- The object file stores exactly those canonical bytes, so `SHA-256(file bytes) == commit_id`.
- No self-referential `id` field.
- `branch_id` is **not** in the payload. It lives in the branch record and reflog.
- `sequence_number` is **not** in the payload. It lives in `metadata/commit-index/<id>.json`, is repository-local, advisory, and rebuildable by DAG traversal. DAG traversal order is **not** the original chronological order; the ordinal is a display hint, never a source of historical truth.
- `render_manifest_id` is the content hash of the render-dependency manifest (§C7). The snapshot identity remains project-content-only; the commit identity includes the rendering pin. Two commits with the same snapshot but different pinned effect/font/LUT implementations therefore have different commit IDs, which is the intended reproducibility boundary. `null` is legal only for legacy/opaque projects and is reported as `RenderDependencyManifestMissing` when reproducibility is claimed.
- `order_decisions_id` is the content hash of the canonical `OrderDecision` record for a merge (§7.3.1). It is `null` when the merge produced no synthetic placement. It is **not** snapshot content: snapshot identity remains project-content-only, and a project with the same content hashes identically whether this field is null or set. The record is content-addressed at `objects/order-decisions/<sha256>.json`, so a later diff can distinguish a merge convention from a user reorder without trusting mutable metadata.
- Signature lives in `objects/signatures/<id>.sig` and covers the full payload bytes.
- Ref updates are signed as `{branch_id, new_commit, previous_commit, counter}` to detect rollback.

**Example — one commit, two branches:**

```
objects/commits/ab/cdef…            <- immutable payload, id = sha256(bytes)
refs/heads/<branch-A>.meta.json     -> head_commit_id = abcdef…
refs/heads/<branch-B>.meta.json     -> head_commit_id = abcdef…
reflog/heads/<branch-A>             -> "branch_create abcdef…"
reflog/heads/<branch-B>             -> "branch_create abcdef…"
```

Both branches share one object. No field inside the object mentions either branch.

**Migration from v1:** v1 hashed `id: ""`, `branch_id`, `sequence_number`, `application_version`. v2 IDs differ. Upgrade rewrites all commit objects, recomputes snapshot IDs under v2 canonicalisation, rewrites refs, reflogs and milestones in one transaction, preserves DAG shape, and records an `upgrade` event. Commit and snapshot IDs change once; the old objects are retained under the backup/safety refs until GC. v3.0 was never an implementation baseline, so no repository migrated by a v3.0 prototype is supported without re-migration.

### C3 — Timebase

**Domains:**

| Domain | Representation | Kind | Rule |
|---|---|---|---|
| Common timeline | `Tick(i64)` | Position or Duration | Exact integer arithmetic only |
| Sequence frame | `(frame: i64, rate: FrameRate)` | Position or Duration | `tick = frame * TICKS_PER_SECOND * den / num`, validated exact |
| Clip-local time | `ClipLocalTick` / `ClipLocalMs(f64)` | Position or Duration | Measured from the clip's own start; a position is unbounded, a duration is bounded by clip duration; never a timeline position |
| Source media | `(frame: i64, rate: FrameRate)` tagged `Source` | Position or Duration | Never conflated with sequence time |
| Audio | `(sample: i64, sample_rate: u32)` | Position, Duration or SampleIndex | Exact sample arithmetic; never frame-snapped; sample counts are durations, offsets are positions |
| Subframe animation | `Tick` | Position or Duration | Never rounded to a frame |
| `FrameStamp` | `{frame, rate, tick}` | Position | Invariant `tick == tick_of(frame, rate)`; mismatch is an error |

A duration may not enter a position operation. `kind` is part of the type (§5.4); conversion between kinds without an explicit domain operation is `TemporalKindMismatch`.

**Shared timebase contract — the editor is not allowed to stay approximate (PROPOSED, required):**

`Sequence.fps: f64` cannot preserve an exact rational rate. The single authoritative representation is an additive persisted rational on `Sequence`, in both the Rust model and the TypeScript model:

```rust
pub struct SequenceTimebase { pub num: u32, pub den: u32 } // frames per second

pub struct Sequence {
    // ... existing fields unchanged ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timebase: Option<SequenceTimebase>,
}
```

Persisted as `sequence.timebase = { "num": 24000, "den": 1001 }`.

Rules:

1. `timebase` is the only source of frame-rate truth for VCS canonicalisation, playback, export, conform and UI frame display.
2. `fps: f64` remains for legacy readers and is always **derived** as `num / den`. No consumer may convert `fps` back into a timebase and call the result exact.
3. VCS registers `sequence.timebase.num` and `sequence.timebase.den` as required `Integer` scalar fields, not opaque metadata. A snapshot with an exact-in-ticks rate but no `timebase` is `LegacyAmbiguousRate`.
4. Migration derives `timebase` from `fps` only when `f64 == num/den` for a known preset under the documented literal rule. Otherwise it records `LegacyAmbiguousRate` and refuses exact-frame operations until the user selects a rate. It never invents a rational.
5. A rate being exactly representable in ticks does **not** imply every renderer, conform path or exporter supports it. `Editor-supported` remains a separate product allowlist (U11); an unsupported rate yields `UnsupportedRate`, not a silent approximation.
6. A VCS-only sidecar is explicitly rejected as a design: if the editor still interprets the sequence through `fps: f64`, the contract is not met.

**Accessor contract (one implementation, every consumer):**

```rust
impl Sequence {
    /// Exact rate. Errors with LegacyAmbiguousRate or InexactRate.
    pub fn timebase(&self) -> Result<FrameRate, TimebaseError>;
    /// Display/legacy only. Never feeds conform, export or VCS hashing decisions.
    pub fn fps_f64(&self) -> f64;
}
```

The TypeScript model mirrors the same field (`timebase?: { num: number; den: number }`) and exposes one `sequenceTimebase(sequence)` accessor. Playback, conform, export and the UI all call that accessor; the VCS registry reads `sequence.timebase.num` and `.den` directly as registered fields. No consumer is permitted to reconstruct a rational from `fps` after migration.

**Four rate categories:**

| Category | Definition | Example |
|---|---|---|
| Preset | Returned by `FrameRate::from_f64` | 24, 25, 30, 50, 60, 23.976, 29.97, 59.94 |
| Exact | `(TICKS_PER_SECOND * den) % num == 0` in i128 | **120**, 100, 144, 240, 15, 12.5 |
| Editor-supported | Declared **per consumer** (editor playback, conform, exporter); not a VCS capability | Product allowlists, versioned with the app |
| Legacy-ambiguous | f64 rate with no exact rational | Must be reported |

`from_f64` is a *preset resolver only*. A mathematically exact rate is never rejected merely because it is absent from the eight-preset list. 120 fps is exact: `254_016_000_000 / 120 = 2_116_800_000`.

**Temporal-domain assignments for existing persisted fields (VERIFIED unless noted):**

| Field | Domain | Evidence |
|---|---|---|
| `clip.display.from`, `.to` | Timeline milliseconds | `model.rs:179-182`; `display` is `TimeRange` |
| `clip.trim.from`, `.to` | Source milliseconds | `model.rs:179-182` |
| `clip.details.audio.fadeInMs`, `.fadeOutMs` | **Clip-local duration** | `audio-tools.ts:307-325` bounds each by clip duration |
| `keyframes_by_clip[clip][property].keyframes[].time` | **Clip-local milliseconds** | `keyframe-engine.ts:34-37` |
| `timeline_markers[].time_ms`, `.end_time_ms` | Timeline milliseconds | `model.rs` `TimelineMarker` |
| `transition.duration_ms` | Duration (milliseconds) | `model.rs:305-320` |
| `sequence.duration` | Timeline milliseconds (legacy derived cache) | `model.rs:258-268` |

A duration is never compared with a position. `fadeInMs` is not a timeline tick and must not be merged or validated as one.

**Exact frame durations (VERIFIED arithmetic):**

| Rate | Ticks/frame |
|---|---|
| 24 | 10,584,000,000 |
| 24000/1001 | 10,594,584,000 |
| 25 | 10,160,640,000 |
| 30 | 8,467,200,000 |
| 30000/1001 | 8,475,667,200 |
| 50 | 5,080,320,000 |
| 60 | 4,233,600,000 |
| 60000/1001 | 4,237,833,600 |
| 48 kHz sample | 5,292,000 |
| 44.1 kHz sample | 5,760,000 |

**Arithmetic rules:**

- All conversions use `i128` intermediates and checked operations; final conversion uses `i64::try_from`.
- Overflow returns `TimeOverflow`; never wraps. Current code truncates and casts (`time.rs:149-165`) — must be replaced.
- `frame_duration` must error on non-exact rates rather than truncate.
- `tick_of` must be the exact inverse of `frame_at` for exact rates; property test required.

**Legacy conversion:**

```
tick = round(ms_repr * TICKS_PER_MS)      // TICKS_PER_MS = 254_016_000
```

Honest error statement:

```
|tick / TICKS_PER_SECOND - ms_original|
  <= 0.5 / TICKS_PER_SECOND + 0.5 * ulp(ms_original)
```

The first term is quantisation; the second is the f64 representation error that already existed. Never claim an arbitrary legacy float was originally exact. Every converted value records `legacy_conversion: true`. `NaN`/`Infinity` are rejected.

### C4 — Relationships

```
RelationshipEdge {
  from: (namespace, id),
  to:   (namespace, id),
  kind: EdgeKind,
  order: Option<OrderKey>,     // present only for ordered membership
}
```

`OrderKey` is the index in the parent's persisted ordered array. No new persisted field is required; the array *is* the order.

**Merge of ordered membership** uses a base-relative three-way *sequence* merge keyed by entity ID:

1. Decide each entity's presence with the exhaustive §5.5 truth table (executable form in §7.4) before considering position.
2. Match children by ID across base/ours/theirs.
3. Merge membership and position together.
4. Additions anchor to the nearest common neighbours.
5. If both sides reorder the same pair incompatibly, emit `order_conflict`.
6. If an addition's anchor is ambiguous, emit `order_ambiguous` rather than appending silently.

**Write-back and validation:**

```
sequence.track_ids := ordered children of Sequence→Track edges
track.clip_ids     := ordered children of Track→Clip edges
clip.track_id      := the single Track→Clip parent
```

Then run the validator. A disagreement is an integrity error, never a silent choice.

**Cardinality status — must not be asserted as verified:**

| Constraint | Status | Basis |
|---|---|---|
| `Clip.track_id` required | **VERIFIED** | `model.rs:116` |
| `Track.clip_ids`, `Sequence.track_ids` exist as arrays | **VERIFIED** | `model.rs:250,266` |
| `Track` has no sequence-owner field | **VERIFIED** | `model.rs:236-253` |
| Exactly one track per clip in `Project.clips` | **PROPOSED** | Structurally implied; runtime unconfirmed (U3) |
| One sequence per track | **UNRESOLVED** | No reverse field exists (U2) |
| Track pairing symmetric | **UNRESOLVED** | One-way `paired_track_id` may be legal (U4) |

The adapter API must not reject one-way pairing or multi-sequence tracks until those are resolved.

**Other edges:**

| Edge | Owner field | Cardinality |
|---|---|---|
| Project → root Sequence | `root_sequence_id` + `Project.sequences` keys | exactly 1 root |
| Project → Sequence | `Project.sequences` keyed map | 0..n |
| Sequence → Track | `sequence.track_ids` | 0..n, ordered (U2) |
| Track → Clip | `track.clip_ids`, `clip.track_id` | 0..n, ordered (U1/U3) |
| Clip → MediaAsset | `clip.asset_id` | 0..1 |
| Clip → AppliedEffect | `clip.applied_effects[]` | 0..n, ordered stack |
| Clip → KeyframeTrack | `keyframes_by_clip[clip_id][canonical_property_path]` | 0..n; identity is composite, see below |
| Clip → Mask | `details.masks.masks[].id` | 0..n |
| Mask → MaskPoint | `details.masks.masks[].points[]` | ordered geometric path; point identity is `point.id` after migration |
| AppliedEffect → EffectDefinition | `effect.kind` | 0..1 catalog definition; the catalog is not versioned |
| Project → project-local EffectDefinition | `Project.effects[key]` | 0..n, opaque definitions |
| Transition → Clip | `outgoing_clip_id` / `incoming_clip_id` | 2 for BETWEEN, 1 for IN/OUT (incoming may be `null`) |
| Track ↔ Track pairing | `paired_track_id` | 0..1, symmetry unresolved |
| Clip → Rotoscope source | `rotoscope_source_track_id` | 0..1 |
| Merged clip → children | `merged_clip_data` | 0..n, not in `Project.clips` |
| Project → UploadedFile | `Project.uploads[]` | 0..n |
| ProjectFolder → UploadedFile | `UploadedFile.folder_id` | 0..n; folders are flat, no `parent_id` |
| Project → ProjectFolder | `Project.folders[]` | 0..n |
| Project → FontData | `Project.fonts[]` | 0..n |
| Project → TimelineMarker | `Project.timeline_markers[]` | 0..n |
| Project → GlobalGradingState | `Project.global_grading` | 0..1 singleton |

**Keyframe track identity (PROPOSED, from VERIFIED model absence):**

`KeyframeTrack` has no `id`. Its stable identity is the composite:

```
KeyframeTrackId = (clip_id, canonical_property_path)
```

- Individual `Keyframe` objects keep their own `id`.
- A track is created, renamed, moved and deleted as part of its clip; it is not an independently addressable entity.
- Merge matches tracks by the composite key. Two tracks with the same property in the same clip are an integrity error.
- If the model later gains a track-level `id`, migration promotes the composite key to that ID without changing keyframe identities.

**Effect definitions versus applied instances:**

- The **content catalog** (effect registry, `video-effects` definitions, audio effect registry) declares `kind`, controls, defaults, ranges and capability flags. It is application content, not project state, and is not versioned.
- `Project.effects` holds project-local effect definitions as an opaque keyed map. It is versioned and owned by the effects adapter.
- `Clip.applied_effects[]` holds applied **instances**: `{id, kind, params, enabled}` in render order. Only instances and project-local definitions are versioned. `kind` resolves to a catalog definition but never embeds the whole catalog in the snapshot.

**Ordered membership presence:** the merge of every edge set uses the base-relative truth table in §7.4. An unchanged side never cancels a removal made by the other side.

### C5 — Merge totality

- Merge is defined per `(entity, property_path)`. No default arm is permitted.
- **Merge is accumulating.** It returns the partial merged state plus the complete conflict vector; an implementation that returns on the first conflict is non-conforming (§7.4).
- `let mut merged = ours.clone()` is allowed as a seed. The requirement is that **every field is examined**; the seed statement is not the defect.
- Typed structs use exhaustive destructuring without `..` where feasible.
- Dynamic JSON uses the property schema; unregistered keys are `opaque_scalar`:
  - changed on one side → take it;
  - changed differently on both sides → **conflict**;
  - unchanged → equal.
- **Entity presence is always compared against the base.** An unchanged side never cancels a change made by the other side. A one-sided deletion against an unchanged side is a deletion, not a preservation. The exhaustive table is §5.5 and the executable algorithm is §7.4.
- `Set` policy is therefore **not** "union minus double deletion". It is the base-relative presence table; a removal against a modification or a still-live reference is a conflict.
- A merge commit may only be written when:
  1. the conflict set is empty, **or** the resolution map covers every conflict ID exactly once;
  2. the merged project passes the integrity validator;
  3. every relationship projection is consistent.
- Conflict ordering is deterministic: sort by `(subsystem_rank, entity_type, entity_id, property_path, conflict_kind)`.
- Merge base is the unique maximal common ancestor (§9.6). More than one candidate → `AmbiguousMergeBase { candidates }` and the merge refuses; criss-cross is unsupported until acceptance tests exist. No common ancestor → `UnrelatedHistories`. `our_head` is never a fallback, and no generation/ID tie-break is permitted.

### C6 — Revert and cherry-pick

**Verified argument directions:**

| Operation | base | ours | theirs | Semantics |
|---|---|---|---|---|
| Cherry-pick | source parent | HEAD | source commit | Applies the selected change |
| Revert | target commit | HEAD | target parent | Reverses the selected change, preserves later work |

Both are mathematically correct. Required changes:

| Requirement | Current | Target |
|---|---|---|
| Ancestry check | none | Policy U9; default: revert requires target ∈ ancestors(HEAD) |
| Root commit revert | error from missing parent | Explicit `CannotRevertRoot` with product decision U10 |
| Mainline for merge commits | rejected | Optional `mainline_parent` |
| Conflict output | `Err(String)` | `Conflicted { conflicts, partial_project }` |
| Commit on unresolved | impossible by error | Still impossible, enforced by C5 |
| Exposure | none | Tauri commands + UI |
| Heritage | none | `cherry_picked_from`, `reverted_commit` in commit metadata |
| Unborn HEAD | `unwrap_or_default()` → `""` | Explicit `NoHeadCommit` error |

**Mandatory fixture:** commit A changes brightness; commit B changes audio gain; revert A restores brightness and preserves B; cherry-pick B onto another branch applies audio and leaves brightness untouched.

### C7 — Dependency portability

The VCS preserves an **editable production**, not only project JSON. Four identities must be distinguished; conflating them is the defect this contract removes.

| Layer | What it covers | Identity |
|---|---|---|
| Project identity | structure, edits, parameters | snapshot hash (§C2) |
| Media dependency identity | video, audio, images, mattes | asset ID + SHA-256 of bytes |
| Rendering dependency identity | fonts, LUTs, effect/transition definitions, runtime modules that change output | logical ID + version + implementation hash |
| Runtime compatibility | application/renderer version needed to interpret the dependencies | `application_version` + engine ABI |

`application_version` alone is **not** a rendering pin: the same effect name and parameters can render differently after an implementation change.

**Asset dependencies:**

```
Dependency {
  logical_id, kind, sha256, byte_size, mime,
  locator,                       // repo-relative preferred
  status: Resolved | Missing | ChecksumMismatch
}
```

**Render-dependency manifest (new, mandatory):**

```
RenderDependency {
  logical_id,                   // e.g. "lut:film-2383", "effect:gaussian_blur", "font:Inter"
  kind: Font | Lut | EffectImpl | TransitionImpl | Plugin | RuntimeModule,
  version,                      // declared implementation/content version
  content_sha256,               // required for Embedded and External; null only for BuiltIn
  implementation_abi,           // required engine/effect ABI
  transport: Embedded | External | BuiltIn,
  fallback: None | Declared { reason },
  status: Resolved | Missing | ChecksumMismatch | VersionMismatch | ImplementationUnavailable
}
```

Rules:

1. Every font, LUT, applied-effect definition, transition implementation and non-builtin plugin that can change output appears in the manifest. The manifest is canonical, content-addressed at `objects/render-manifests/<sha256>.json`, and its hash is recorded in the commit payload as `render_manifest_id`. A commit that requires reproducibility but has `null` is `RenderDependencyManifestMissing`.
2. **Embedded** dependencies are copied into `assets/` and hashed in the manifest. **External** dependencies record a locator and hash but are not copied. **BuiltIn** dependencies record the application/engine version that provided them.
3. A resolved path or name with the wrong hash/version is `ChecksumMismatch` / `VersionMismatch`, never `Resolved`.
4. A historical render dependency whose implementation is no longer available is `ImplementationUnavailable`. The project opens in `Degraded` state with the affected effects marked unavailable; it is **never** silently substituted with a newer implementation and never rendered as if the pinned implementation were present.
5. Effect identity is `(kind, version, implementation_abi)`. Renaming or re-parameterising does not create a new identity; changing the implementation does.
6. Built-in effects are pinned by application version and ABI, not by a hash of the executable. When a renderer cannot honour the pinned ABI, it reports `VersionMismatch` and refuses to claim byte-identical output.
7. Verification runs on package import, restore, preview and export. "Portable" is claimed only after a clean-machine resolution test that includes fonts, LUTs, effects and transitions — not only media bytes.
8. A missing render dependency never blocks *opening* the project for inspection; it blocks claiming reproducible rendering/export and is surfaced in the export result.

Applies to media, fonts, LUTs, mattes, effect definitions and transition implementations. The rendering-reproducibility claim is explicitly limited to: same snapshot + same pinned dependencies + same runtime ABI → same output within the renderer's declared determinism.

### C8 — Determinism and history

| Data | Classification |
|---|---|
| Snapshot hash | Deterministic for identical canonical content |
| Commit hash | Deterministic for identical payload; payload includes timestamps, so it varies by design |
| Conflict order | Deterministic after sorting |
| `HashSet` iteration | Must never influence output; replace with `BTreeSet`/sorted `Vec` in merge, diff, GC |
| Array order | Per C1 schema; never global sorting |
| LCA tie-break | Deterministic selection, **not** semantic correctness; ambiguity reported |
| Unrelated histories | Explicit error, never a silent base |

History traversal must support:

- first-parent and full-DAG modes;
- paging with a stable cursor;
- an index so listing does not require decoding every commit;
- side-branch commits visible in the graph view.

### C9 — Reachability and integrity

**Roots:** `HEAD` target, all branch refs, milestones, safety refs, active preview/export leases, recovery objects, pending transactions. The complete inventory — authority, update protocol, signature coverage, generation rules and GC behaviour for each reference class — is normative in §10.1.1. A root that is not in that table is not a root.

**Edges:** `commit.parents → commit`, `commit.snapshot_id → snapshot`, `commit.render_manifest_id → render manifest`, `render manifest → font/LUT/effect/transition implementation`, `snapshot → media asset/matte`, `merged_clip_data → child clips`. Merge parents are ordinary parent edges, not roots.

**Read-time integrity:** every `read_commit`/`read_snapshot` verifies the hash before decode. A mismatch is an error, never a silent decode.

**Identifier namespaces:**

| Namespace | Rule |
|---|---|
| Object hash | exactly 64 lowercase hex characters |
| Branch ID | UUID v4 (canonical dashed) |
| Milestone ID | UUID v4 |
| Editor entity ID | opaque, 1..=128 chars, no path separators or control characters |

**Bounded input:** compressed input capped (default 64 MiB); decompressed bytes capped (default 256 MiB); decompression ratio capped; JSON depth enforced by a bounded parser or a string/escape-aware pre-scan before parse; `unbounded_depth` never enabled; element count capped.

### C10 — Security

| Property | Mechanism | Limit |
|---|---|---|
| Integrity | SHA-256 on read | Detects corruption, not forgery |
| Authenticity | Ed25519 over payload and ref updates; anchor in OS keychain | Key holder can sign |
| Rollback detection | Monotonic ref counter; optional external anchor | Without an anchor, rollback to an older valid state is detectable only within retained local history |
| Confidentiality | XChaCha20-Poly1305, key wrapped by OS keychain | Owner can decrypt |
| Anti-reverse-engineering | Not achievable | Cost-raising only |

Signing and encryption are threat-model decisions (U6, U7). Path validation, bounded parsing, read-time hash verification and malformed-project rejection are correctness requirements and ship regardless.

**Unsigned is a normal state**, reported as `Unsigned` or `IntegrityVerified`. It is never `Unverifiable` and never a failure to open. `Unverifiable` is used only when a signature is expected but cannot be checked. See §11.1 and §11.3 for the full status enum and trust anchoring.

---

## 5. Property schema specification

### 5.1 Schema record

```rust
PropertySchema {
    path: &'static str,              // "clip.details.volume"
    value_type: ValueType,           // Number, Bool, Color, Frame, Vector, Curve, Reference, String, Enum, MaskPoint, Opaque
    unit: Unit,                      // Pixels, Percent, Decibels, Milliseconds, Frames, Ticks, Unitless, ...
    temporal: Option<TemporalSemantics>, // kind + domain + unit; None = non-temporal; see §5.4
    collection_kind: CollectionKind, // set / stack / temporal / geometric / linguistic / ordered_membership / ordered_entity_list / keyed_map
    merge_policy: MergePolicy,       // Scalar, Set, OrderedSequence, Structural, Reference, Singleton, Unsupported
    identity: IdentityRule,          // None, EntityId, Composite(&'static [&'static str]), ContentHash
    validation: Validation,          // Range, Enum, Reference, Custom
    dependencies: &'static [DepKind],
    display: DisplayMeta,            // label, group, renderer
    since_schema: u32,
}
```

### 5.2 Path grammar

```
<entity>.<field>(.<segment>|<key>)*
```

Rules:

- Registered paths are literal.
- `<id>` segments match a stable entity ID and are matched structurally, not by position.
- Unknown keys remain addressable as `opaque_scalar`.
- A path may not contain a positional index as an identifier.

### 5.3 Value types and units

`ValueType`: `Number`, `Integer`, `Bool`, `String`, `Enum`, `Color`, `Vector2/3/4`, `MaskPoint`, `Curve`, `FrameStamp`, `Tick`, `Reference`, `Opaque`.

`Unit`: `Pixels`, `Percent`, `Decibels`, `Milliseconds`, `Seconds`, `Frames`, `Ticks`, `Degrees`, `Unitless`, `Custom(&'static str)`.

Units describe the **stored** value. A renderer may convert a stored percent to decibels for processing; the schema, diff and merge never change the stored unit.

### 5.4 Time semantics

**A position is not a duration.** The previous `TimeSemantics` vocabulary named domains only (`TimelineMs`, `ClipLocalMs`, …) and could not distinguish "keyframe at 500 ms" from "fade lasting 500 ms". A single-domain type is insufficient: a duration must never be accepted where a position is required. The schema therefore declares a **kind**, a **domain** and a **unit**.

```rust
pub enum TemporalKind {
    Position,     // a coordinate on a timeline, clip or source
    Duration,     // a length between two positions, or a bounded interval
    SampleIndex,  // a monotonic sample ordinal, not a time coordinate
}

pub enum TimeDomain {
    Timeline,      // sequence/absolute time
    ClipLocal,     // measured from the clip's own start
    Source,        // inside the source media
    SequenceFrame, // integer sequence frames
    AudioSample,   // audio sample domain
    Subframe,      // sub-frame animation ticks
}

pub struct TemporalSemantics {
    pub kind: TemporalKind,
    pub domain: TimeDomain,
    pub unit: Unit, // Milliseconds, Seconds, Ticks, Frames, Unitless (sample count)
}
```

Every temporal property declares exactly one `(kind, domain, unit)` tuple. A property whose `temporal` is `None` is non-temporal and may not be compared to a temporal value. For temporal properties, the schema-level `unit` must equal `temporal.unit`; a mismatch is a registration error.

**Valid combinations (exhaustive):**

| Kind | Domain | Unit | Meaning |
|---|---|---|---|
| `Position` | `Timeline` | `Milliseconds` / `Ticks` | Absolute timeline coordinate |
| `Position` | `ClipLocal` | `Milliseconds` / `Ticks` | Coordinate relative to clip start |
| `Position` | `Source` | `Milliseconds` / `Frames` | Coordinate inside source media |
| `Position` | `SequenceFrame` | `Frames` | Integer sequence frame |
| `Position` | `AudioSample` | `Unitless` (count) | Sample offset |
| `Position` | `Subframe` | `Ticks` | Sub-frame coordinate |
| `Duration` | `Timeline` | `Milliseconds` / `Ticks` | Interval on the timeline |
| `Duration` | `ClipLocal` | `Milliseconds` / `Ticks` | Bounded interval inside a clip |
| `Duration` | `Source` | `Milliseconds` / `Frames` | Interval inside source media |
| `Duration` | `SequenceFrame` | `Frames` | Frame count |
| `Duration` | `AudioSample` | `Unitless` (count) | Sample count |
| `Duration` | `Subframe` | `Ticks` | Tick count |
| `SampleIndex` | `AudioSample` | `Unitless` | Monotonic sample ordinal |

Any other combination is a schema registration error, not a runtime conflict.

Rules:

1. `Position + Position` is only meaningful as `duration_between(a, b) -> Duration` in the same domain. Two positions may be compared for ordering; they may not be added.
2. `Position + Duration -> Position` and `Position - Duration -> Position` are the only legal arithmetic mixes, and only in the same domain. `Duration + Duration -> Duration`; `Duration - Duration -> Duration` may be negative only where the schema allows it.
3. A value whose `kind` differs from the expected kind is `TemporalKindMismatch`. It is never coerced because the units happen to match.
4. Cross-domain conversion requires an explicit converter returning `Result`; it is never implicit. A failed conversion is `InexactConversion`, never a rounded value.
5. Merge, diff and equality compare only values with the same `(kind, domain, unit)`. A kind mismatch is a schema/integrity error, never a merge conflict and never a silent ours.
6. `temporal_ordered` sorts by the `Position` coordinate only. Durations are never used as sort keys.
7. Duration ranges are `>= 0` unless the schema explicitly declares a signed duration; positions are unbounded unless declared. Cross-field predicates such as `trim.to >= trim.from` are declared in the schema, not inferred.
8. The stored representation does not change. This is a schema, validation and merge correction; the project model gains no new runtime field.

**Field-specific declarations:**

| Field | Kind | Domain | Unit |
|---|---|---|---|
| `keyframes_by_clip.<clip>.<prop>.keyframes[].time` | `Position` | `ClipLocal` | `Milliseconds` |
| `clip.details.audio.fadeInMs` / `.fadeOutMs` | `Duration` | `ClipLocal` | `Milliseconds` |
| `transition.duration_ms` | `Duration` | `Timeline` | `Milliseconds` |
| `sequence.duration` | `Duration` | `Timeline` | `Milliseconds` |
| `clip.display.from` / `.to` | `Position` | `Timeline` | `Milliseconds` |
| `clip.trim.from` / `.to` | `Position` | `Source` | `Milliseconds` |
| `timeline_markers[].time` | `Position` | `Timeline` | `Milliseconds` |
| `ui.markIn` / `ui.markOut` | `Position` | `Timeline` | `Milliseconds` |
| audio sample offset | `Position` | `AudioSample` | `Unitless` (count) |
| audio sample count | `Duration` | `AudioSample` | `Unitless` (count) |

**Migration of the old vocabulary:** `ClipLocalMs` maps to `Position + ClipLocal` **only** for fields declared as coordinates. Every duration field previously typed `ClipLocalMs` or `TimelineMs` is re-declared as `Duration` with the same domain. The mapping is recorded in the schema migration, so an old project cannot reinterpret a fade as a keyframe position. Data bytes are not rewritten.

### 5.5 Merge policies

| Policy | Behaviour |
|---|---|
| `Scalar` | One-sided change wins; both-sided differing → conflict |
| `Set` | Base-relative three-way presence (table below), then entity content merge; removal vs modification or a still-live reference → conflict |
| `OrderedSequence` | Presence per `Set`, then sequence merge by ID; incompatible reorder → conflict |
| `Structural` | Child entities merged recursively by ID; presence per `Set` |
| `Reference` | Merge as edge; dangling target or deletion against a live reference → conflict with `DanglingReference` |
| `Singleton` | Exactly one value per owner; scalar or structural merge inside it, never duplicate creation |
| `Unsupported` | Any divergence on both sides → conflict |

**Base-relative presence truth table (exhaustive; this replaces "remove only if removed on both"):**

`Present` means the entity ID is in the collection. `Modified` means the entity's canonical content differs from the base entity with the same ID. `Unchanged` means that content is canonically equal to the base. All six present/absent combinations and all content combinations are enumerated; there is no default arm.

| Base | Ours | Theirs | Result |
|---|---|---|---|
| Absent | Absent | Absent | Absent |
| Absent | Present | Absent | Keep ours' addition |
| Absent | Absent | Present | Keep theirs' addition |
| Absent | Present | Present, equal to ours | Keep one addition |
| Absent | Present | Present, differing | Merge the two additions structurally; unresolved difference → conflict |
| Present | Unchanged | Unchanged | Keep |
| Present | Absent | Unchanged | **Delete** |
| Present | Unchanged | Absent | **Delete** |
| Present | Absent | Absent | **Delete** |
| Present | Modified | Unchanged | Take ours' modification |
| Present | Unchanged | Modified | Take theirs' modification |
| Present | Modified | Modified, equal | Keep the common modification |
| Present | Modified | Modified, differing | Merge properties; unresolved difference → conflict |
| Present | Absent | Modified | **Conflict** (`ModifiedDeleted`) |
| Present | Modified | Absent | **Conflict** (`ModifiedDeleted`) |

Rules:

1. An unchanged side must never cancel a change made by the other side.
2. A one-sided deletion against an unchanged side deletes.
3. A deletion against a modification, or against a reference that remains live, is a conflict.
4. "Both absent" is a deletion, not an "unreachable" arm.
5. The same table governs media assets, fonts, markers, uploads, folders, project-local effect definitions, masks, applied effects and every other entity collection.
6. Ordered collections apply this table first, then merge position. Position disagreement never resurrects a deleted entity.
7. Exhaustiveness is tested: every row above is a named fixture (§15.6).

### 5.6 Validation

Validation is per registered property, not a global "is this JSON" pass. Every schema record must state its validation rule; a property with no rule is a registration error.

| Rule | Exact behaviour |
|---|---|
| Numeric range | `min` / `max` with explicit inclusive/exclusive bounds; a value outside is `OutOfRange` |
| Numeric representation | Reject `NaN`, `±Infinity`; reject a non-integer where `Integer` is declared; reject overflow during conversion or arithmetic |
| Enum | Exact declared value, case-sensitive; an unknown value is `InvalidEnumValue`, never a default |
| Boolean/string | Declared type only; string length and control-character limits apply |
| Reference | Target namespace validated; nonexistent target is `InvalidReference` / `DanglingReference`; a reference to the wrong entity type is rejected |
| Temporal | `(kind, domain, unit)` must match §5.4; range sign rules apply; a position/duration mismatch is `TemporalKindMismatch`; no implicit conversion |
| Cross-field | Declared predicates only (e.g. `trim.to >= trim.from`, `fadeIn + fadeOut <= clip duration`); a failed predicate names the fields and the violating values |
| Bézier / curve handles | Handle count must match the curve kind; every coordinate finite; malformed or missing handles are `MalformedCurve`, never repaired by guessing |
| Mask points | Minimum point count for the declared path kind; unique point IDs within one mask; no duplicate coordinates used as identity; a closed path requires the declared closure rule |
| Transition topology | `outgoing_clip_id` and `incoming_clip_id` exist; `incoming_clip_id` absent only for IN/OUT placement; `duration_ms` is a `Duration` within the available handles; no self-transition or cycle |
| Collections | Duplicate IDs are an integrity error; an ordered result must be a permutation of the surviving IDs; an unordered set is compared order-insensitively |
| Unknown keys | Preserved, flagged `untyped`, never dropped or defaulted (§5.8) |

**Failure behaviour:** validation returns a typed error and the operation is rejected. It never clamps, rounds, substitutes a default or partially accepts. Warnings (for example `DuplicateKeyframeTime`) are explicitly classified as warnings and do not alter the stored value. The same validator runs on load, merge-result acceptance, restore and commit.

Completeness of this table is part of the coverage report: a registered property with no validation rule fails the schema registry test.

### 5.7 Display metadata

Label, group, renderer hint (`number`, `slider`, `color`, `curve`, `mask-preview`, `text`), precision. Display metadata is presentation-only and never affects hashing or merging.

### 5.8 Unknown-key policy

1. Preserve the value byte-for-byte (after canonical key sort).
2. Report as `untyped` in diffs.
3. One-sided change applies.
4. Both-sided differing change conflicts.
5. Coverage is measured: `known_keys / (known_keys + unknown_keys)` per subsystem.
6. Unknown keys are listed in the integrity report so coverage cannot silently regress.

### 5.9 Arrays and deletions

- Arrays must declare a kind; an unregistered array is `opaque_ordered` and conflicts on both-sided change.
- Deletion is represented as absence at the entity level, not as an empty placeholder.
- Deleting an entity that another branch modified → conflict (`ModifiedAndDeleted`).
- Deleting an entity that another branch references → conflict (`DanglingReference`).

### 5.10 Duplicate representations

Covered in §8. Schema records must name the canonical field and mark the projection as `derived`, excluded from independent merge.

### 5.11 Schema versioning

- Each subsystem declares `schema_version`.
- A schema change increments it and adds a migration.
- Migration runs on repository open, inside a transaction, with a backup.
- Old readers refuse unknown required features; new readers upgrade.

### 5.12 Example records

```
# VERIFIED (source-backed) examples — units are the stored units, not renderer units.
clip.details.volume                    Number,  Percent,      None,          Scalar,  range [0, 200], unity 100
clip.details.playbackRate              Number,  Unitless,     None,          Scalar,  range [0.1, 4]
clip.transform.opacity                 Number,  Unitless,     None,          Scalar,  range [0, 1]
clip.details.audio.fadeInMs            Number,  Milliseconds, Duration/ClipLocal,   Scalar,  range [0, clip duration]
clip.details.audio.fadeOutMs           Number,  Milliseconds, Duration/ClipLocal,   Scalar,  range [0, clip duration]
clip.details.masks.masks[].points[]    MaskPoint, Pixels,    None,          geometric_ordered, identity point.id
clip.details.masks.masks[].feather     Number,  Percent,      None,          Scalar,  range [0, 100]
clip.applied_effects[]                 Entity,  —,            None,          OrderedSequence, identity EntityId
clip.applied_effects[].params.<key>    keyed scalar per control, control unit, None, Scalar
keyframes_by_clip.<clip>.<prop>        KeyframeTrack, —,      None,          Structural, identity (clip_id, property)
keyframes_by_clip.<clip>.<prop>.keyframes[]  Curve, Milliseconds, Position/ClipLocal, temporal_ordered; equal-time order is semantic
keyframes_by_clip.<clip>.<prop>.keyframes[].time  Number, Milliseconds, Position/ClipLocal, Scalar
clip.display.from, .to                 Number,  Milliseconds, Position/Timeline,    Scalar
clip.trim.from, .to                    Number,  Milliseconds, Position/Source,      Scalar
transition.duration_ms                 Number,  Milliseconds, Duration/Timeline,    Scalar,  range [0, sequence duration]
sequence.duration                      Number,  Milliseconds, Duration/Timeline,    Scalar,  range [0, ...]
sequence.timebase.num                  Integer, Unitless,     None,          Scalar,  range > 0
sequence.timebase.den                  Integer, Unitless,     None,          Scalar,  range > 0

# PROPOSED examples — validation range is a product decision, not verified.
clip.details.text.fontSize             Number,  Pixels,       None,          Scalar,  no declared range (UI-controlled)
clip.details.text.letterSpacing        Number,  Pixels,       None,          Scalar,  no declared range (UI-controlled)
```

Corrections recorded here:

- `clip.details.opacity` is **not** a canonical field. Opacity is stored once as `clip.transform.opacity` in `0..=1`; the engine does not write `details.opacity` (`engine-core/types.ts:13-14,255`). The schema must not register a second owner.
- `clip.details.volume` is percent, not decibels. A renderer converts percent to gain; diff and merge keep the percent value.
- `playbackRate` is `0.1..=4` in the current command path (`commands.ts:224`), not `(0, 16]`.
- Mask feather is `0..=100` percent (`mask-tools.ts:97,144`), not `0..=500` pixels.
- Effect parameters are not a single `Number` schema. Each `kind` declares `EffectControl { key, type, default, min?, max?, step?, unit?, options?, animatable? }` (`data/video-effects/types.ts:24-38`). The adapter validates `params[key]` against the control for that `kind`; unknown keys remain `opaque_scalar`.
- Mask points are typed `MaskPoint` with optional stable `id`, not `Vector2[]`.

---

## 6. Entity identity and legacy migration

### 6.1 Existing stable IDs

`Project`, `Sequence`, `Track`, `Clip`, `Transition`, `AppliedEffect`, `Keyframe`, `MediaAsset`, `UploadedFile`, `ProjectFolder`, `TimelineMarker` and `FontData` all carry `id`. **VERIFIED**

### 6.2 Missing identities

Verified missing or optional:

- `MaskPoint.id` is optional (`engine-core/types.ts:508-517`); a mask path may contain points without IDs.
- `KeyframeTrack` has no `id` at all (`keyframes.rs:73-83`); it uses the composite identity in §C4.
- Caption words are stored in open JSON and have no verified stable ID.
- Some legacy marker representations and some effect parameters inside `details` carry no ID.

Everything else that persists per entity carries an `id` (§6.1). Those four cases are the complete missing-identity set; no other entity is assumed to lack one.

### 6.3 Migration algorithm — DAG-aware lineage (PROPOSED; selected strategy)

The previous ordinal-at-migration-time algorithm is retracted. Assigning IDs independently per snapshot makes an insertion look like a delete-plus-recreate and destroys historical diffs. The selected strategy is **DAG-aware identity lineage**. Strategy B (explicit legacy boundary) is the defined fallback, not a silent alternative.

**Core rule:** identity is propagated from parent to child through the commit DAG. A historical snapshot is never mutated; each commit gets an identity sidecar keyed by commit ID.

**Deterministic ID generation:**

```
id = UUIDv5(
    namespace = SHA-256("octavius.identity.v2" || repository_id),
    name      = collection_path || "\0" || seed_kind || "\0" || seed_value
)
```

`seed_kind` is one of:

| seed_kind | seed_value | Used when |
|---|---|---|
| `root_ordinal` | `root_commit_id \0 ordinal` | assigning legacy items at a root commit |
| `parent_lineage` | `parent_commit_id \0 parent_entity_id` | the item is matched to a parent item |
| `new_content` | `introducing_commit_id \0 canonical_content_hash \0 disambiguator` | the item is a genuine addition |

`disambiguator` is the stable ordinal of the item among all items with the same `(collection_path, canonical_content_hash)` that are introduced by the **same commit**, read in the commit's persisted order. It is only a tie-break inside one commit; it never identifies an entity across commits.

Random UUID v4 is not used, because two machines migrating the same repository must produce the same IDs.

**Why `introducing_commit_id` is mandatory:** the previous seed `(collection_path, canonical_content_hash, occurrence_index)` collided when two branches independently added two different clips with identical content at the same occurrence index. A content hash is not an identity. Two users can add the same title card at the same position on two branches; those are two entities, not one. Including the introducing commit makes independent additions distinguishable while inherited entities keep their original ID.

**Introducing commit definition:**

- An item present in a root commit has `introducing_commit_id = root_commit_id`.
- An item first present in a child commit (not matched to any parent) has `introducing_commit_id = that child commit`.
- An item first present in a merge commit (not matched to either parent) has `introducing_commit_id = the merge commit`.
- An item matched to a parent is **not** new; it uses `parent_lineage` and never `new_content`.
- An item whose lineage is ambiguous is reported, never reclassified as new.

**Algorithm:**

1. Acquire the repository lock; open one transaction; back up `.octavius-vcs`.
2. Load the full commit DAG and produce a deterministic topological order (parents before children; ties by commit ID).
3. **Roots.** For each root commit, assign IDs to every legacy item using `root_ordinal` seeds. The root is the only place position is allowed to create identity.
4. **Children.** For each child commit, for each identity-bearing collection:
   - Compare against each parent snapshot's **assigned identity map**, not against raw positions.
   - Inherit an ID when the item matches a parent item unambiguously by canonical content (ignoring the generated ID). Record the source as `parent_lineage` with the parent commit and parent entity ID.
   - Otherwise, if the item sits in a gap bounded by two already-matched anchors and exactly one parent item is unaccounted for in that gap, inherit that item's ID and record `identity_preserved_by_anchor`.
   - Otherwise, if the item has no parent candidate, treat it as a genuine addition and assign the `new_content` seed above using **this commit's ID** and its disambiguator.
   - If more than one parent candidate remains, do **not** guess. Record `LegacyIdentityAmbiguous { commit_id, collection_path, ordinal, candidates }`.
5. **Merge commits.** Reconcile lineage from both parents:
   - Both parents agree on an ID for the same matched item → accept.
   - One parent has an ID and the other has none for the same item → accept the existing ID.
   - Both parents assigned different IDs to the same item → `IdentityLineageConflict`, with both candidates recorded. The collection is marked `legacy_boundary` at that commit unless a human resolves it.
   - An item present in neither parent is a genuine addition and uses `new_content` with the merge commit as `introducing_commit_id`.
6. **Materialisation.** Write the identity map to `migrations/identity/<commit_id>.json` as `{collection_path, ordinal, id, seed_kind, introducing_commit_id, source}` entries. Do not rewrite snapshot objects. On the first v2 write of the working project, the current HEAD's map is materialised into the project payload.
7. **Ledger.** Write `migrations/identity/v2.json` containing the policy version, the root set, counts, every ambiguity/conflict, and a hash of all sidecars. The migration is not "successful" if ambiguities are silently dropped.
8. **Never regenerate.** Reordering after migration does not change an assigned identity.

**Strategy B — explicit legacy boundary (fallback):**

Use only when Strategy A cannot establish lineage (shallow or rewritten history, missing parents, or lineage conflicts above the configured threshold).

- Record `identity_epoch = v2` at a named boundary commit per subsystem.
- Pre-boundary snapshots are **snapshot-level history**. Object-level identity is not guaranteed across the boundary.
- A diff across the boundary reports `LegacySnapshotBoundary` and shows whole-collection replacement rather than fabricated per-item edits.
- A merge where either side predates the boundary refuses for affected collections with `LegacyBoundaryMergeUnsupported`. It never guesses.

The strategy actually used is recorded in `repository.json` as `identity_policy: "dag_lineage_v2" | "legacy_boundary_v2"` so behaviour is auditable and never implicit.

### 6.4 Duplicate and collision handling

- Duplicate IDs inside one namespace: **integrity error**, reported with both locations.
- ID present in two namespaces: allowed only if the namespaces are distinct and declared.
- Two branches independently adding identical content are **not** a collision: they carry different `introducing_commit_id` values and therefore different deterministic IDs. Matching them after the fact is a merge decision, never a migration assumption.
- Two items with identical content in the same commit are separated by the `disambiguator`. A disambiguator collision is resolved by incrementing it; log the retry. Cap at 16 attempts, then fail the migration.
- A generated ID that equals an existing persisted ID for a different entity is a collision, not a merge.

### 6.5 Reordering stability

Property test: shuffle a collection containing generated IDs; every ID remains attached to the same logical member; only `unordered_*` collections produce identical hashes.

DAG test: the Commit A → Commit B insertion in §1.2 of the review (X, Y → Z, X, Y) must preserve X and Y identities and assign exactly one new identity to Z.

Branch-independence test (mandatory): branch B1 and branch B2 each add a clip with identical canonical content at the same position, in two different commits. Migration must assign **different** IDs, because `introducing_commit_id` differs. A third clip inherited from the common parent must keep its original ID on both branches. This test is required before P1 migration is declared complete; the insertion test above does not cover it.

### 6.6 Deletion vs recreation

Identity is not position. Deleting and re-adding a member creates a new ID unless the editor explicitly restores the old one. Merge treats delete+add as `ModifiedAndDeleted` conflict when the other side edited the original.

### 6.7 Compatibility with v1 snapshots

v1 snapshots lack generated IDs. Migration writes sidecars; it does not mutate immutable objects. Read-only preview uses the sidecar when present. If no unambiguous lineage exists and Strategy B is selected, preview reports whole-collection replacement across the epoch boundary. A v1 snapshot is never rewritten in place.

---

## 7. Relationship edges

### 7.1 Edge model

```rust
pub struct EdgeKey { pub kind: EdgeKind, pub from_ns: Namespace, pub from_id: EntityId,
                     pub to_ns: Namespace, pub to_id: EntityId }

pub struct RelationshipEdge { pub key: EdgeKey, pub order: Option<u32> }
```

### 7.2 Edge kinds

| Kind | From | To | Ordered |
|---|---|---|---|
| `SequenceContainsTrack` | Sequence | Track | Yes (U2) |
| `TrackContainsClip` | Track | Clip | Yes (U1) |
| `ClipUsesAsset` | Clip | MediaAsset | No |
| `ClipAppliesEffect` | Clip | Effect | Yes |
| `ClipHasKeyframeTrack` | Clip | KeyframeTrack (composite `(clip_id, property)`) | No |
| `TransitionJoinsClip` | Transition | Clip | Yes (in/out) |
| `TrackPairedWith` | Track | Track | No (symmetry U4) |
| `ClipRotoscopeSource` | Clip | Track | No |
| `MergedClipContains` | Clip | Clip | Yes |

`KeyframeTrack` is not a top-level entity namespace. Its `EdgeKey` encodes the composite identity as `track:<clip_id>/<escaped_property_path>`. Individual `Keyframe` IDs are scoped inside that track and never form a top-level edge.

### 7.3 Ordering

`order` is the index in the persisted array. Canonical output writes the array in that order. Set-like edges have `order = None` and are sorted by ID for hashing.

#### 7.3.1 Ordered-sequence merge algorithm (normative)

`merge_sequence(B, O, T)` is the only permitted implementation for every ordered collection (`track.clip_ids`, `sequence.track_ids`, `clip.applied_effects`, `timeline_markers`, and the `folder_id`-filtered `Project.uploads` subsequence — folders are flat, there is no folder→folder edge; see §8.2). It is deterministic, accumulates conflicts and never invents an order.

**Inputs:** three `Vec<EntityId>` already filtered to surviving IDs (presence has run; deleted IDs are absent). Duplicate IDs in one input are `DuplicateOrderEntry` (integrity error, not a merge conflict). Unknown IDs are `DanglingReference`.

**Output:**

```rust
pub enum OrderOrigin { UserReorder, SynthesisedConvention }

pub struct OrderDecision {
    pub collection: String,       // e.g. "track.clip_ids", "timeline_markers"
    pub anchor_prev: Option<EntityId>,
    pub anchor_next: Option<EntityId>,
    pub ours_ids: Vec<EntityId>,   // in ours' relative order
    pub theirs_ids: Vec<EntityId>, // in theirs' relative order
    pub reason: String,            // "same_anchor_insertion"
    pub parent_order: String,      // "ours_then_theirs" or "theirs_then_ours"
}

pub struct OrderedSequenceResult {
    pub order: Vec<EntityId>,                 // partial: every unambiguously placed survivor
    pub conflicts: Vec<MergeConflict>,
    pub decisions: Vec<OrderDecision>,        // synthetic placements only; empty when none
    pub origin: OrderOrigin,
}

impl OrderedSequenceResult {
    pub fn decisions_bytes(&self) -> CanonicalBytes {
        // Canonical ordering is a TOTAL key, not (collection, prev, next):
        //   (collection, anchor_prev_or_empty, anchor_next_or_empty,
        //    reason, parent_order, ours_ids, theirs_ids, decision_id)
        // where decision_id = SHA-256(canonical bytes of that single
        // decision). Two decisions identical in all fields are
        // deduplicated before hashing. Hashed for order_decisions_id
        // (§C2). Provenance, not snapshot identity.
        todo!()
    }
}
```

`origin` is `UserReorder` when the result order is fully determined by user-authored sequences, and `SynthesisedConvention` when any same-anchor, first/last or non-adjacent-anchor fallback placement was applied. A `SynthesisedConvention` result must have a non-empty `decisions`; a `UserReorder` result must have an empty one. `decisions` is never discarded: it is carried by `merge_tree`, serialised canonically, content-addressed at `objects/order-decisions/<sha256>.json` and referenced by `order_decisions_id` in the commit payload (§C2, §10.1). A later diff reads the record and classifies the placement as merge convention rather than user intent; the record is provenance, never an ordering authority.

**Numerical contract:** the algorithm is `O(n log n + a log a)` where `n` is the number of common elements and `a` the number of additions, and uses `O(n + a)` working storage. The bound is the reason Step 3 builds adjacent edges only; an all-pairs precedence graph is non-conforming and fails §15.13.

**Step 1 — classify.**

```
common(x)  = ids present in B ∩ O ∩ T, in x's order
added(x)   = ids in x but not in B
deleted(x) = ids in B but not in x
```

`common(O)` and `common(T)` are total orders over the same ID set. Only `common` participates in reorder detection.

**Step 2 — deletions.** `deleted = deleted(O) ∪ deleted(T)`. A deleted ID is removed from every order before any anchoring. It is never an anchor and is never resurrected by position. A one-sided deletion against an unchanged side is a deletion; against a modified side, presence already produced `ModifiedDeleted`.

**Step 3 — reorder constraints.** Build a **sparse** directed graph on `common` from adjacent pairs only:

- For each consecutive pair `(common(O)[i], common(O)[i+1])` add edge `a → b`; likewise for `common(T)`. That is at most `2(n-1)` edges.
- Adjacent edges carry the same transitive information as all pairs: a total order's adjacent chain implies every non-adjacent precedence. The all-pairs graph (`n(n-1)/2` edges, ~12.5M for n=5,000) is explicitly retracted as a defect — it contradicted §15.13's bounded-time requirement.

Run a deterministic topological sort (Kahn's algorithm with a priority queue keyed by):

```
(base_index if present, ours_index if present, theirs_index if present, canonical_id)
```

Cycle analysis operates on this sparse graph in two phases:

1. **Strongly connected components (Tarjan, deterministic visit order).** A node is a *cycle member* iff its SCC has more than one node, or it has a self-loop. Cycle members are the only nodes actually *in* a cycle.
2. **Blocked set.** A node is *blocked* iff it is neither a cycle member nor emitted yet and is transitively reachable from a cycle member following edge direction (`a → b` means `a` must precede `b`, so everything downstream of a cycle depends on an unresolved predecessor). After Kahn's algorithm, the non-zero-in-degree remainder is exactly *cycle members ∪ blocked* — Kahn alone cannot distinguish the two, which is why the SCC pass is required. The earlier text conflated them; that was a defect.

**Emission rule.** The partial order emits only nodes that are neither cycle members nor blocked. Cycle members and blocked nodes are *both* omitted from `order`, remain in the entity state, and are reported in a single `OrderConflict` whose payload lists `cycle_ids` (canonical order) and `deferred_ids` (blocked nodes, canonical order). The lexicographically smallest cycle (deterministic traversal) is reported; its members are listed separately from the blocked nodes so a consumer can tell "contradiction" from "consequence".

**Resolution of deferred nodes.** An `Order` resolution for this conflict must name a permutation of `cycle_ids ∪ deferred_ids` (complete and exact, per §9.5). Only then are those nodes placed; they are never emitted piecemeal, never "kept in relative order", and never restored by a later merge without an explicit resolution. An addition anchored only to a cycle member **or** to a blocked node is `OrderAmbiguous`, not placed by guessing transitively through an unresolved node.

**Step 7 output check (amended).** The result must contain every surviving ID exactly once, except IDs represented by (a) an `OrderAmbiguous` conflict, (b) an `OrderConflict`'s `cycle_ids`, or (c) an `OrderConflict`'s `deferred_ids`. A duplicate or any other missing ID is `OrderInvariantViolation`, not a merge result. Emitting a blocked node is an `OrderInvariantViolation` even if the ID set is otherwise complete.

**Step 4 — additions.** `added = added(O) ∪ added(T)`. The same ID added on both sides is **one entity**, placed once. Each added occurrence carries `(side, index_in_side)`.

**One-pass indexing strategy (normative — this is what makes the complexity bound real, not aspirational):**

1. Build `id → index` maps for `B`, `O` and `T` in one linear pass each, plus a merged-common-order position map (`id → position in the Step-3 order`) in one linear pass. All lookups below are O(1).
2. For each side, compute every addition's `(prev, next)` in **one left-to-right scan** of that side's sequence, tracking the last surviving ID seen and looking ahead only to the next surviving ID. No per-addition rescan of the sequence. Cost: `O(|side|)` per side.
3. The addition-anchor dependency graph is built during the same scans (an edge `addition → anchor` when an anchor is itself an addition). Resolve anchors in **one topological pass** over that graph (DFS with three-colour marking, deterministic visit order); a back edge is an anchor cycle → `OrderAmbiguous`. Cost: `O(a + e)` with `e ≤ 2a`.
4. Nested-pair comparison for a both-sides addition is O(1): compare `pos[prev_a] ≤ pos[prev_b]` and `pos[next_b] ≤ pos[next_a]` using the merged-common position map. Never compare by scanning either sequence again.
5. Grouping additions by `(prev, next)` (Step 5) uses a single hash/btree keyed by the resolved pair: `O(a log a)`.

Total: `O(n + a log a)` time, `O(n + a)` storage. An implementation that rescans a side sequence per addition, walks the full sequence to resolve each transitive anchor, or compares pairs by scanning is **non-conforming**, even if it passes the correctness tests, and it will fail §15.20.

Anchor resolution:

- Only one side introduced the ID → use that side's `(prev, next)`.
- Both sides introduced it → if the pairs are identical, use them. If one pair is nested inside the other in the merged common order (`prev_a <= prev_b` and `next_b <= next_a`, compared via the position map), use the narrower pair. Otherwise emit `OrderAmbiguous { entity_id, prev_candidates, next_candidates }` and omit the ID from `order`.
- If `prev` or `next` is itself an addition, resolve transitively **through the addition-anchor graph built in (3)**, not by recursion that rescans; a cycle in addition anchors is `OrderAmbiguous`, not a guess.
- An anchor that is a cycle member or a blocked node (Step 3) makes the addition `OrderAmbiguous` immediately; transitive resolution never passes through an unresolved node.

**Step 5 — same-anchor insertions.** Group additions by their resolved `(prev, next)` pair.

- Preserve each side's relative order inside its own group.
- When both sides add distinct items at the same anchor, emit all `Ours` items in their side order, then all `Theirs` items in their side order. This is a deterministic convention (`side_rank: Ours < Theirs`), not a semantic claim. It produces an `OrderDecision` record (§7.3.1 output) and sets `origin = SynthesisedConvention`; a later diff must not mistake it for user intent.
- The same ID from both sides appears once, at the first position implied by the rule.
- If an addition's anchors are not adjacent in the final order, it is placed immediately after `prev` and before the first item that follows `prev`. This fallback is also a synthesised convention and produces an `OrderDecision` with `reason = "nonadjacent_anchor_fallback"`. It is deterministic and does not claim a finer position.
- **Asymmetry is intentional.** The convention is relative to the merge's `ours`/`theirs` designation, which comes from first-parent order. For a fixed parent order the result is fully reproducible. Reversing the parents gives the mirror-image convention (`theirs` then `ours`); the two commits are related but not identical, because `OrderDecision.parent_order` differs and is recorded. Neither orientation is "correct"; reproducibility is defined per parent order (§15.13 tests both).

**Step 6 — ambiguity.** `OrderAmbiguous` is emitted per unresolved addition, never per collection. Independent ambiguous additions accumulate. An ambiguous ID is omitted from `order`; it is not appended at the end and not sorted by ID.

**Step 7 — output check.** As amended in Step 3: every surviving ID exactly once, except (a) `OrderAmbiguous` IDs, (b) an `OrderConflict`'s `cycle_ids`, or (c) an `OrderConflict`'s `deferred_ids` (blocked nodes). Emitting a cycle member or a blocked node is an `OrderInvariantViolation`. Any other duplicate or missing ID is likewise `OrderInvariantViolation`, not a merge result.

**Fast path:** if `B == O` or `B == T`, the changed side is the result after presence filtering (subject to deletion rules). If `O == T`, that order wins. These are optimisations only; they must produce the same output as the general algorithm.

**Determinism:** no `HashSet` iteration, no filesystem order, no locale collation. Every tie-break is one of the explicit keys above. Re-running on identical inputs produces the identical order and conflict vector.

**Examples that must pass:** full permutation of `common` with one side reordered; simultaneous insertion at the same anchor; insert + delete on opposite sides; independent reorders that compose without a cycle; contradictory reorders that form a cycle; first/last element moves; several ambiguous anchors in one collection; a 5,000-element sequence with 40 insertions. The concrete fixtures are §15.13.

### 7.4 Merge algorithm

Presence is decided against the base **before** position. The previous `(_, true, true) => keep` seed and its `_ => unreachable` arm are retracted: they preserve entities the base says were deleted.

**Merge accumulates; it does not abort on the first conflict.** A `Result<_, Conflict>` return type is non-conforming: it discards every conflict after the first and cannot satisfy resolution completeness (§9.5), deterministic conflict IDs (§9.4) or partial-state preservation. The merge returns the partially merged state and the complete, deterministically ordered conflict vector.

```rust
pub struct MembershipMergeResult {
    pub entities: BTreeMap<EntityId, Entity>,   // non-conflicting projection
    pub order: Option<Vec<EntityId>>,           // present for ordered collections
    pub conflicts: Vec<MergeConflict>,          // complete, never truncated
    pub order_decisions: Vec<OrderDecision>,    // ordering provenance; never empty when synthesised
    pub order_origin: OrderOrigin,
}

pub struct EntityMergeResult {
    /// Non-conflicting projection. Conflicted property paths are absent,
    /// so a partial state can never be committed as if they were resolved.
    pub entity: Entity,
    /// Every field-level conflict found inside this entity.
    pub conflicts: Vec<MergeConflict>,
}

fn merge_membership(base, ours, theirs) -> MembershipMergeResult {
    let ids = union_of_ids(base, ours, theirs);
    let mut out = MembershipMergeResult {
        entities: BTreeMap::new(),
        order: None,
        conflicts: Vec::new(),
    };

    for id in ids {
        let b = base.get(id);
        let o = ours.get(id);
        let t = theirs.get(id);

        // Exhaustive over presence. `eq` ignores the entity id.
        // Every arm either inserts a value or records a conflict. No arm returns.
        match (b, o, t) {
            (None,    None,    None)    => {}

            // additions
            (None,    Some(o), None)    => { out.entities.insert(id, o.clone()); }
            (None,    None,    Some(t)) => { out.entities.insert(id, t.clone()); }
            (None,    Some(o), Some(t)) => {
                if eq(o, t) {
                    out.entities.insert(id, o.clone());
                } else {
                    let r = merge_additions(id, o, t);
                    out.entities.insert(id, r.entity);
                    out.conflicts.extend(r.conflicts);
                }
            }

            // removals: only a side that is unchanged relative to base may be
            // treated as "did not touch it"
            (Some(b), None,    Some(t)) if eq(b, t) => {}   // ours deleted, theirs untouched
            (Some(b), Some(o), None)    if eq(b, o) => {}   // theirs deleted, ours untouched
            (Some(_), None,    None)                => {}   // both deleted

            // deletion against modification: the entity is deliberately absent
            // from the partial state and represented only by its conflict.
            (Some(_), None,    Some(_)) => {
                out.conflicts.push(conflict(id, ModifiedDeleted, Ours));
            }
            (Some(_), Some(_), None) => {
                out.conflicts.push(conflict(id, ModifiedDeleted, Theirs));
            }

            // present on all three sides
            (Some(b), Some(o), Some(t)) => {
                match (eq(b, o), eq(b, t)) {
                    (true,  true)  => { out.entities.insert(id, b.clone()); }
                    (false, true)  => { out.entities.insert(id, o.clone()); }
                    (true,  false) => { out.entities.insert(id, t.clone()); }
                    (false, false) => {
                        if eq(o, t) {
                            out.entities.insert(id, o.clone());
                        } else {
                            let r = merge_entity(id, b, o, t);
                            out.entities.insert(id, r.entity);
                            out.conflicts.extend(r.conflicts);
                        }
                    }
                }
            }
        }
    }

    out.conflicts.sort_by(conflict_order_key);
    out
}
```

Ordering is merged only over the IDs present in the partial state. **Filter the vector, not the `Option`:**

```rust
// `order` is `Option<Vec<EntityId>>`; `None` means the collection is set-like.
// `.filter()` on an Option filters the Option itself and leaves the vector
// untouched — that was the defect in the previous pseudocode.
fn alive(order: Option<&[EntityId]>, entities: &BTreeMap<EntityId, Entity>) -> Vec<EntityId> {
    order
        .unwrap_or(&[])
        .iter()
        .filter(|id| entities.contains_key(*id))
        .cloned()
        .collect()
}

fn merge_tree(base, ours, theirs) -> MembershipMergeResult {
    let mut m = merge_membership(base, ours, theirs);
    let result = merge_sequence(
        alive(base.order.as_deref(), &m.entities),
        alive(ours.order.as_deref(), &m.entities),
        alive(theirs.order.as_deref(), &m.entities),
    );
    m.order = Some(result.order);
    m.conflicts.extend(result.conflicts);
    m.order_decisions = result.decisions;
    m.order_origin = result.origin;
    m.conflicts.sort_by(conflict_order_key);
    m
}
```

Rules:

- No control-flow exit on conflict. `merge_membership` visits every ID; `merge_entity` and `merge_additions` visit every registered property path and push one conflict per unresolved path.
- Conflict IDs are deterministic and unique within a merge: `{kind}:{entity_type}:{entity_id}:{property_path}:{occurrence}`. `occurrence` disambiguates multiple conflicts that share a path (for example two order conflicts). Identical conflict IDs are a bug.
- A `ModifiedDeleted` entity is **absent** from `entities`. It is neither kept as ours nor dropped silently; the conflict record carries `base`, `ours` and `theirs`, and resolution must insert, replace or confirm deletion.
- A field-level conflict keeps the entity with its non-conflicting fields merged and the conflicted paths **absent**. The partial state is therefore never a valid commit until resolution supplies those paths.
- `merge_additions` and `merge_entity` return `EntityMergeResult`; they never return ours as a fallback.
- `merge_sequence` returns one `OrderedSequenceResult { order, conflicts, decisions, origin }`; contradictory reorders and ambiguous anchors accumulate as `OrderConflict` / `OrderAmbiguous`. A `SynthesisedConvention` result must serialise its `decisions` to `objects/order-decisions/<sha256>.json` and set `order_decisions_id` in the commit payload (§C2). A later diff must present those placements as merge convention, never as user reorder.
- For unordered sets, sort survivors by ID after presence. Position never resurrects an entity.
- Both-sides-deleted is an explicit arm. It is never folded into a default.
- The match is exhaustive over every `(Option, Option, Option)` presence combination. A `_` arm is a review failure and a test failure, not a valid shortcut.

**Accumulation requirements:**

1. A merge of 500 clips with 40 conflicts returns one result containing all 500 decisions and all 40 conflicts.
2. Independent non-conflicting edits on every other entity survive the same call.
3. Re-running the merge on identical inputs produces the identical conflict vector in the identical order.
4. The final operation refuses to write a merge commit while `conflicts` is non-empty and the resolution map is incomplete (§9.5).

**Exhaustive test requirement:** every row in the §5.5 truth table, including both-deleted, is a named fixture in §15.6. A multi-conflict fixture must produce the full conflict set in one pass. The `[Clip A, Clip B] → [Clip A] / [Clip A, Clip B]` example must yield `[Clip A]`.

### 7.5 Projection and write-back

After merge:

1. Build the merged edge set.
2. Regenerate `sequence.track_ids`, `track.clip_ids`, `clip.track_id`.
3. **`clip.effect_ids` is a projection, not an input.** `applied_effects` is the ordered authority. If `effect_ids` is present, normalise it to the applied-effect IDs in stack order before hashing; if it is absent, leave it absent. It never decides membership or merge.
4. **Do not regenerate `clip.keyframe_ids`.** It is legacy and its semantics are unresolved (U13). Preserve an existing value verbatim as opaque and hash it as data; never derive it from `keyframes_by_clip`, because tracks have composite identity and no field-to-track mapping is proven.
5. Materialise `MaskPoint.id` for new points at creation; never derive point identity from index during merge.
6. Validate closure.
7. Only then canonicalise and hash.

### 7.6 Validation rules

- Every `Project.clips` entry has exactly one `TrackContainsClip` parent (single-parent policy, pending U3).
- Every `clip.track_id` equals that parent.
- Every ID in `track.clip_ids` exists and points back.
- Every ID in `sequence.track_ids` exists.
- If `clip.effect_ids` is present and the writer maintains it, it equals the IDs of `applied_effects` in stack order. It is never an independent authority.
- `clip.keyframe_ids` is opaque until U13 resolves. A non-empty value is reported as `UnverifiedLegacyProjection`; it is not validated against tracks.
- Every `KeyframeTrack` is addressable as `(clip_id, canonical_property_path)`; duplicate property tracks in one clip are an integrity error.
- Keyframes within a track are time-sorted; duplicate timestamps are legal legacy state and retain a defined order. The validator reports `DuplicateKeyframeTime` as a warning and never reorders or deduplicates them.
- Every `MaskPoint` in a migrated collection has a stable `id`; duplicate point IDs within one mask are an integrity error.
- Transition endpoints exist. `incoming_clip_id` may be absent only for `placement` IN/OUT.
- `paired_track_id` resolves (symmetry checked only if U4 resolves to yes).
- No duplicate IDs in any namespace.
- No persistent field is unowned: the coverage manifest must account for `Project.effects`, `assets`, `keyframes`, `markers`, `uploads`, `folders`, `fonts`, `global_grading`, `background`, `view_timeline`, `ui.markIn` and `ui.markOut` (§14.0). All other `ui.*` fields are declared transient and listed as excluded, not omitted.

### 7.7 Nested sequences

Deferred. The registry reserves `SequenceContainsSequence` and `ClipReferencesSequence`, with no adapter and no UI. Any attempt to merge nested content returns `UnsupportedSubsystem`.

---

## 8. Duplicate representation reconciliation

### 8.1 Method

For each duplicate: name both locations, choose canonical, declare projection, declare sync direction, declare migration.

### 8.2 Matrix

| Domain | Representations | Canonical | Projection / sync | Migration |
|---|---|---|---|---|
| Track membership | `track.clip_ids`; `clip.track_id` | Edge set + order | Write both from edges; validate equality | None needed |
| Sequence membership | `sequence.track_ids`; no reverse field | `sequence.track_ids` edge | Validate existence | None |
| Effects — instances | `clip.applied_effects`; `clip.effect_ids`; legacy effect keys in `details` | `applied_effects` (ordered stack) | `effect_ids` is a derived projection: if maintained, IDs in stack order; never an input | Drop duplicated `details` effect keys after review |
| Effects — definitions | `Project.effects[key]`; content catalog | `Project.effects` for project-local definitions | Catalog is application content, not project state; `kind` is a reference | No merge between catalog and project definitions |
| Masks | `details.masks.masks[]`; `details.maskAssets.assets[]`; `effect.params.effectMasks.masks[]` | Per-scope canonical: clip masks vs effect masks are distinct scopes | No cross-write; each scope has its own adapter | Assign `MaskPoint.id` through DAG lineage; never by index |
| Keyframes | `keyframes_by_clip` typed; `clip.keyframe_ids`; legacy JSON `Project.keyframes` | `keyframes_by_clip`; track identity `(clip_id, property)` | `keyframe_ids` is legacy/unresolved (U13); preserve opaque, do not derive | Migrate legacy JSON on write; `Project.keyframes` is retired |
| Markers | Typed `timeline_markers`; legacy `Project.markers`; marker keys in `details`/`ui` | `timeline_markers` | None | Retire `Project.markers` after verification; migrate on write |
| Assets | `media_assets[]`; legacy `Project.assets`; `clip.asset_id`; `clip.details.asset` references | `media_assets[]` by ID | `asset_id` is an edge; legacy `assets` is read by the renderer and must be versioned until retired | Keep `assets` in sync or migrate references; do not drop while `render-graph.ts` reads it |
| Library | `Project.folders[]`; `Project.uploads[]`; `UploadedFile.folder_id` | `uploads[]` by ID; `folder_id` membership edge | **No folder→folder edge and no `parent_id` exists.** `ProjectFolder` is `{ id, name, created_at }` — flat and leaf-shaped (**VERIFIED** `model.rs:782-786`). The only relationship is `UploadedFile.folder_id`, a 0..1 membership edge: an upload belongs to at most one flat folder. There is no "folder hierarchy" and no nested-folder structure. "Folder contents" is not an edge-list collection: it is the `Project.uploads` subsequence ordered by the uploads order, filtered by `folder_id`. | None. Changing this requires adding `parent_id` **and** a new edge, which is a model change, not a merge-rule change |
| Uploads | `Project.uploads[]`; packaged asset bytes | `uploads[]` by ID | `object_url`/`file_path` are locators, not identity | Dependency manifest records hash and locator |
| Clip transition residue | `clip.details.transition`; `Project.transitions` | `Project.transitions` | `details.transition` has no authoritative writer; read only for cleanup | Ignore in merge as opaque; delete on transition removal |
| Global grading | `Project.global_grading`; per-clip grading in `details` | `global_grading` singleton plus per-clip scope | Never project project-wide grade into clip state | None |
| Timebase | `Sequence.fps: f64`; `Sequence.timebase` | `timebase {num, den}` | `fps` is derived; editor/playback/export read `timebase` | Derive or mark `LegacyAmbiguousRate` |
| Branch head | `refs/heads/<id>`; `refs/heads/<id>.meta.json`; `HEAD` | `refs.json` (one manifest) | Projections are rebuildable; the manifest is the only authority (D20) | Migrate all writers to the manifest; projections are compatibility output |
| Commit ordinal | `sequence_number` in commit | `metadata/commit-index` | Rebuildable, advisory | v2 removes from commit |
| Fonts / LUTs | Font registry vs project refs | Project stores references only | Registry is a catalog, not VCS | None |

### 8.3 Rule

No two adapters may independently own the same logical datum. A projection is never merged independently; it is regenerated from the canonical representation.

Every persistent `Project` field has exactly one owning adapter, including fields that are currently empty or legacy. A field may be declared `transient` (excluded by contract) or `opaque` (owned but untyped), but never unowned. The ownership table is part of the coverage manifest in §14.0, and P3 cannot be declared complete while any field is unowned.

---

## 9. Merge semantics by subsystem

### 9.1 Policy vocabulary

`Scalar`, `Set`, `OrderedSequence`, `Structural`, `Reference`, `Singleton`, `Unsupported`.

### 9.2 Table

| Subsystem | Owner adapter | Policy | Notes |
|---|---|---|---|
| Project identity/config | `project` | Scalar per field | `id`, `name`, `version`, `root_sequence_id`, `background`, `view_timeline`; `show_upload_modal` is transient |
| Project work area | `project` | `Singleton` scalars | `ui.markIn`, `ui.markOut` — user-authored work-area marks in TimelineMs; persisted, versioned, restored |
| Project UI/session | none | excluded by contract (transient) | `ui.selection`, `activeTrackId`, `playheadTime`, `isPlaying`, `playbackRate`, `zoom`, scroll, `timelineVisible`, layout/menu/drawer fields, crop-modal fields, export progress fields, `workspace`, panel state, guides visibility; `ui.projectId` is a derived duplicate of `Project.id` |
| Sequence | `sequence` | Scalar + `OrderedSequence` for `track_ids` | Track membership via edges; `timebase` is a two-field singleton |
| Track | `track` | Scalar per field, **field-level** | Name, order, flags; `clip_ids` via edges |
| Clip core | `clip` | Scalar per field | `name`, `trim`, `display`, `transform`, `track_id` via edge; `transform.opacity` is the only opacity |
| `clip.details` | `clip-details` | Scalar per registered path; untyped per unknown key | Conflicts on both-sided unknown change |
| Effects — instances | `effects` | Structural, `OrderedSequence` | Per-effect, per-parameter; reorder conflicts; render order is the vector order |
| Effects — project definitions | `effects` | `keyed_map` + Structural | `Project.effects[key]`; never merged with catalog definitions |
| Keyframes | `keyframes` | `temporal_ordered` per property | Track identity `(clip_id, canonical_property_path)`; keyframe `time` is clip-local; equal-time order is semantic and preserved |
| Masks | `masks` | `geometric_ordered` per mask; scalar feather/opacity | Typed `MaskPoint` with stable `id`; point order is semantic |
| Transitions | `transitions` | Scalar + adjacency validation | Top-level `Project.transitions`; prune only when an endpoint is genuinely deleted; `incoming_clip_id` may be `null` for IN/OUT |
| `clip.details.transition` | `transitions` | Opaque residue | No authoritative writer; never treated as a second transition source |
| Audio | `audio` | Scalar per path; clip-local fades | `fadeInMs`/`fadeOutMs` are durations, never timeline positions |
| Captions | `captions` | `linguistic_ordered`; word identity | Temporal + order merge |
| Text | `text` | Scalar per style path | Font reference validated |
| Colour grading (clip) | `grading` | Scalar per node/parameter | Structural per node |
| Global grading | `grading` | `Singleton` | `Project.global_grading.enabled` + `params`; project-wide only |
| Media assets | `media` | Set by ID; reference validation | Relink/modify/delete detection; checksum on bytes |
| Legacy `Project.assets` | `media` | `keyed_map`; opaque values | Still read by `render-graph.ts`; versioned until retired |
| Markers | `markers` | Set by ID, scalar fields | `timeline_markers`; deletions propagate |
| Legacy `Project.markers` | `markers` | `keyed_map`; opaque values | Empty in current writers; preserve until migration |
| Library | `library` | Set by ID; scalar fields | `Project.folders`; flat, no `parent_id`, no folder→folder edge (**VERIFIED** `model.rs:782-786`) |
| Uploads | `library` | Set by ID; scalar fields + `folder_id` reference | `Project.uploads`; bytes are dependencies, not inline content |
| Fonts | `fonts` | Set by reference ID | `Project.fonts`; bytes are dependencies |
| Track pairing | `track` | Reference | Symmetry per U4 |
| Timebase | `sequence` | `Singleton` | `{num, den}`; `fps` derived, never independently merged |

### 9.3 Unknown JSON

Preserved. One-sided change applies. Both-sided differing change conflicts. Never dropped, never merged as an opaque blob.

### 9.4 Conflict object

```rust
MergeConflict {
    conflict_id: String,          // "{kind}:{entity_type}:{entity_id}:{path}:{occurrence}"
    subsystem: SubsystemId,
    entity_type: String,
    entity_id: String,
    property_path: String,        // "" for membership-level conflicts
    kind: ConflictKind,           // ModifiedModified, ModifiedDeleted, OrderConflict,
                                  // OrderAmbiguous, DanglingReference,
                                  // UnsupportedSubsystem, AmbiguousBase
    base: Option<Value>,
    ours: Option<Value>,
    theirs: Option<Value>,
    message: String,
}
```

`conflict_id` is deterministic across runs and unique within one merge. The deterministic order key is `conflict_order_key = (subsystem_rank, entity_type, entity_id, property_path, kind)` (§C5); `occurrence` is a stable counter over conflicts that share the same `(kind, entity_type, entity_id, property_path)` tuple, assigned after the conflict list is sorted by that key. A duplicate `conflict_id` is an integrity error, not a merge result.

### 9.5 Conflict resolution and completeness

A conflict is insufficient to drive a UI unless the resolution shape is typed. Resolution is a tagged value, not a bare JSON scalar:

```rust
pub enum Resolution {
    KeepOurs,
    KeepTheirs,
    Delete,
    Value(serde_json::Value),                  // scalar or whole-property replacement
    Entity(serde_json::Value),                 // whole-entity or whole-collection payload
    Properties(BTreeMap<PropertyPath, serde_json::Value>),  // structural conflict
    Order(Vec<EntityId>),                      // absolute order for a sequence conflict
    Reference(ReferenceResolution),            // dangling-reference remediation
}

pub enum ReferenceResolution {
    PointTo(EntityId),                         // retarget to an existing entity
    RemoveReference,                           // remove the edge/field
    RestoreTarget(serde_json::Value),          // re-insert the missing referenced entity
}
```

**Every `ConflictKind` must be resolvable or explicitly non-resolvable.** The legal set is exhaustive:

| `ConflictKind` | Legal `Resolution` | Notes |
|---|---|---|
| `ModifiedModified` (scalar / opaque leaf) | `KeepOurs`, `KeepTheirs`, `Value` | `Value` replaces the single path |
| `ModifiedModified` (structural) | `Properties`, `KeepOurs`, `KeepTheirs` | `Properties` must cover every conflicted path in the subtree |
| `ModifiedDeleted` | `KeepOurs`, `KeepTheirs`, `Delete`, `Entity` | entity is absent from the partial state; `Entity` re-inserts it |
| `OrderConflict` | `Order`, `KeepOurs`, `KeepTheirs` | `Order` must be a permutation of the surviving IDs |
| `OrderAmbiguous` | `Order`, `Delete` | the insertion has no unambiguous anchor; it must be placed explicitly or dropped |
| `DanglingReference` | `Reference`, `KeepOurs`, `KeepTheirs` | retarget, remove, or restore the target |
| `UnsupportedSubsystem` | `Entity`, `KeepOurs`, `KeepTheirs` | whole-collection choice; never a partial field guess |
| `AmbiguousBase` | **none — abort the merge** | not presented as a per-conflict resolution |

Rules:

- One conflict ID maps to exactly one `Resolution`.
- The resolution kind must be legal for the conflict kind per the table. `Value` never resolves a whole-entity or whole-collection conflict. `Entity` is legal only for `ModifiedDeleted` and `UnsupportedSubsystem`. `Order` is legal for both `OrderConflict` and `OrderAmbiguous`. `Reference` is legal only for `DanglingReference`.
- `KeepOurs` / `KeepTheirs` are legal only where the corresponding side is present. `KeepOurs` on a membership conflict means "keep ours' value", not "keep the seed".
- A structural conflict may be resolved per path; paths not mentioned remain unresolved. The map must cover every conflicted path in the conflict's `property_path` subtree.
- `AmbiguousBase` is an **operation-level** refusal. `resolve_merge_conflicts` rejects any resolution map containing an `AmbiguousBase` conflict and returns `AmbiguousMergeBase`; the UI must not offer a resolution form for it.
- `UnsupportedSubsystem` may be surfaced to the user as a whole-collection keep-ours/keep-theirs/entity choice. If the product cannot present that choice safely, the operation aborts with `UnsupportedSubsystem`; it is never silently resolved.
- Resolutions are applied to the partial state, then the whole project is re-validated.

`resolve_merge_conflicts` must:

1. Recompute the conflict set from the same base/ours/theirs inputs.
2. If any conflict has kind `AmbiguousBase`, abort with `AmbiguousMergeBase` before accepting a resolution map.
3. Require exactly one resolution per conflict ID.
4. Reject unknown or stale IDs.
5. Reject an empty map when conflicts exist.
6. Reject a resolution whose kind is illegal for the conflict kind (table above).
7. Apply resolutions to the partial state without re-running the merge.
8. Re-run the validator on the resolved project.
9. Only then write the merge commit.

### 9.6 Merge base

**Selected algorithm (v2, criss-cross disabled):**

1. Compute `A = ancestors(ours)` and `B = ancestors(theirs)`, inclusive of each commit.
2. `C = A ∩ B`.
3. Reduce `C` to its maximal elements: keep `c` only if no other `c' ∈ C` has `c` as a strict ancestor. The result is the set of maximal common ancestors (MCAs). This is **not** "the greatest generation".
4. `|MCAs| == 1` → that commit is the base.
5. `|MCAs| > 1` → `AmbiguousMergeBase { candidates: sorted(MCAs) }`. The merge refuses. No tie-break, no "newest wins", no smallest-ID choice, no invented virtual base.
6. `C` empty → `UnrelatedHistories`.
7. The chosen base is recorded in the merge commit metadata.

**Termination and correctness:** ancestor computation is a finite DAG traversal with a visited set. The maximality test terminates because strict ancestry is acyclic. A commit is never its own strict ancestor.

**Criss-cross merge support is disabled until proven.** The current `dag.rs:154-190` implementation chooses among maximal common ancestors by greatest generation and then smallest commit ID. That is a heuristic, not a merge base, and can select a commit that is not the correct common ancestor. It must not author merge commits. P0 must implement step 3 exactly, or refuse whenever `|MCAs| > 1`.

Enabling criss-cross requires, before the flag is turned on:

- a recursive merge-base implementation (virtual base, or a documented equivalent);
- executable acceptance tests on a criss-cross graph, including merging two merges;
- deterministic results independent of commit-creation order;
- the base set recorded in commit metadata.

Until then, criss-cross merges return `AmbiguousMergeBase` and are an unsupported operation, not a silent heuristic.

---

## 10. Storage architecture

### 10.1 Layout

Current (v1):

```
<project_dir>/.octavius-vcs/
  repository.json
  HEAD
  refs/heads/<id>
  refs/heads/<id>.meta.json
  refs/milestones/<id>.json
  refs/safety/
  reflog/heads/<id>
  objects/snapshots/<aa>/<rest>
  objects/commits/<aa>/<rest>
  metadata/summaries/<aa>/<rest>.json
  transactions/tx_<uuid>.json
  leases/<lease>.json
  migrations/
```

Target (v2) adds:

```
  refs.json          (authoritative: HEAD + branches, milestones and safety refs; one atomic replace)
  tmp/txn/<txn_id>/  (durable staging objects for state-changing transactions)
  transactions/<txn_id>.events.jsonl (append-only status/compensation events)
  recovery/<txn_id>.json          (immutable before-state recovery object)
  objects/signatures/<commit_id>.sig
  objects/render-manifests/<sha256>.json (content-addressed render-dependency manifest)
  objects/order-decisions/<sha256>.json (canonical OrderDecision record; provenance only, never identity)
  metadata/commit-index/<commit_id>.json
  metadata/manifests/<snapshot_id>.json
  metadata/render/<commit_id>.json (derived pointer to render manifest; never identity)
  objects/chunks/<aa>/<rest>
  assets/            (optional packaged bytes: media and embedded render dependencies)
  migrations/identity/
  migrations/schema/
```

**Authoritative refs vs projections.** `refs.json` is the single authoritative source of HEAD and every branch, milestone and safety reference. `HEAD`, `refs/heads/<id>`, `refs/heads/<id>.meta.json`, `refs/milestones/<id>.json` and `refs/safety/*` are **rebuildable projections** retained for compatibility with v1 tooling and external readers; they are re-derived from `refs.json` after every successful ref transaction and on open when missing or stale. A crash during projection rebuild is harmless: readers of v2 must read `refs.json` first and must never treat a projection as authority. The v1 split-brain defect (D20) is removed by this rule, not by ordering the writes more carefully.

### 10.1.1 Reference inventory — one authority per class

Every reference-like object is listed here. There is exactly one authority per class; anything not in this table is not a root and cannot be used to protect an object from GC.

| Reference class | Sole authority | Update protocol | Signature coverage | Generation | GC behaviour |
|---|---|---|---|---|---|
| `HEAD` (symbolic) | `refs.json` → `head.branch` | Manifest transaction only | Covered by the manifest signature | `refs_generation_target` | Root: the named branch and its commit |
| `HEAD` (detached) | `refs.json` → `head.detached_commit` | Manifest transaction only | Manifest signature | `refs_generation_target` | Root: the detached commit |
| Branch ref | `refs.json` → `branches[id]` | Manifest transaction only | Manifest signature | `refs_generation_target` | Root while non-null |
| Branch metadata (name, timestamps) | `refs.json` → `branch_meta[id]` | Same transaction as the branch change | Manifest signature | `refs_generation_target` | No object protection; metadata only |
| Milestone ref | `refs.json` → `milestones[id]` | Manifest transaction only | Manifest signature | `refs_generation_target` | Root while present |
| Milestone metadata | `refs.json` → `milestone_meta[id]` | Same transaction as the milestone | Manifest signature | `refs_generation_target` | No object protection |
| Safety ref | `refs.json` → `safety[name]` | Manifest transaction only | Manifest signature | `refs_generation_target` | Root until explicitly removed **and** the retention window expires |
| Reflog | `reflog/**` (append-only) | Append after manifest commit | Not signed; audit only | None | **Not a root.** It never protects an object |
| Lease | `leases/<lease-id>.json` | Temp write + fsync + rename under the repository lock | Integrity hash; signature optional | None (not a ref) | Root while unexpired, plus the grace period |
| Recovery object | `recovery/<txn-id>.json` | Written once at step 2, immutable | Hash recorded in the transaction | None | Root while its transaction is pending, `Conflict` or `RecoveryRequired` |
| Pending transaction | `transactions/<txn-id>.json` (immutable `TransactionIntent`) + `.events.jsonl` | Intent written once, never rewritten; all status/link changes are append-only events; `TransactionView` is the fold (§10.8) | Optional signature; hash chain | Carries `before`/`target`; no generation of its own | Root while non-terminal; retained for audit after terminal |
| Compensating transaction | Same as pending, `kind = CompensatingRollback` | Same, plus link events | Same | Same | Root while the original or the compensation is non-terminal |
| Commit index / summary | `metadata/commit-index/**`, `metadata/summaries/**` | Derived after commit | None | None | **Not a root.** Rebuildable cache |
| Object signature | `objects/signatures/<commit>.sig` | Written with the object | Signature itself | None | Not a root; follows its commit |

**Reference invariants:**

1. A mutable ref exists in exactly one place. Safety refs are **entries inside `refs.json`**, not a separate authoritative file; `refs/safety/` is a projection only. No second file may become authoritative by convention.
2. Every change to `HEAD`, a branch, a milestone or a safety ref is a manifest transaction at generation `before + 1`. A generation gap with no committed transaction is `RecoveryConflict`.
3. Deleting a ref is an update of the manifest, never a file deletion. The commit remains until reachability no longer includes it.
4. If signing is enabled, the manifest signature covers `generation`, `head`, `branches`, `branch_meta`, `milestones`, `milestone_meta`, `safety`, `updated_by_txn` and the previous generation. A manifest whose signature does not cover the actual contents is `SignatureInvalid`, never silently trusted.
5. Leases and recovery objects are independent of the ref generation. They are protected by the repository lock and their own integrity record; a ref transaction never rewrites them.
6. The reflog and commit index never resurrect a deleted branch and never block GC. Only the roots in this table do.
7. An unborn branch (`branches[id] == null`) is legal for a newly created repository. `HEAD` may name it, but every operation requiring a commit returns `NoHeadCommit`; the first commit fills the entry in the same transaction.
8. A branch is never moved by an arbitrary "set ref" command. It moves only as part of commit, merge, restore, cherry-pick, revert or compensating rollback.

**Branch lifecycle:**

| Operation | Rule | Failure |
|---|---|---|
| Create | ID is UUID v4; name is non-empty, unique at the manifest level, not `HEAD`; source is an existing commit or `HEAD` | `BranchNameExists`, `InvalidBranchName`, `NoHeadCommit` |
| Rename | Metadata only; branch ID and commit are unchanged | `BranchNotFound`, `BranchNameExists` |
| Delete | Refuses the current branch; deletes the manifest entry; the commit becomes unreachable unless another root holds it | `CannotDeleteCurrentBranch`, `BranchNotFound` |
| Move | Only through a commit-producing operation or a compensating transaction | `RefUpdateOutsideTransaction` |

**Milestone lifecycle:**

| Operation | Rule | Failure |
|---|---|---|
| Create | ID is UUID v4; target commit must exist and be reachable from the repository's object set | `CommitNotFound` |
| Update | Metadata only (name, description); target commit may be repointed only by an explicit operation that records both old and new | `MilestoneNotFound` |
| Delete | Removes the manifest entry; the commit remains if reachable elsewhere | `MilestoneNotFound` |

Lifecycle persistence and manifest invariants are **P1** deliverables. Tauri command exposure, UI actions and save-as history policy are **P4** deliverables. No lifecycle operation may bypass the transaction protocol.

### 10.2 Envelopes

`repository.json`:

```json
{
  "format": "octavius.repository",
  "repo_schema": 2,
  "min_reader": 2,
  "project_schema": 2,
  "created_by": "...",
  "features": ["chunked_snapshots", "signed_refs"],
  "project_id": "..."
}
```

`SnapshotObject` — the **storage envelope**, not the identity:

```json
{
  "format": "octavius.snapshot",
  "schema_version": 2,
  "project_schema_version": 2,
  "compression": "gzip",
  "uncompressed_bytes": 0,
  "content_sha256": "...",
  "payload": "..."
}
```

Rules:

- `content_sha256` is the SHA-256 of the **uncompressed canonical project bytes**. It is the snapshot ID and the object's path. There is no second meaning.
- `created_at` is removed from the snapshot object. Creation time is not content. If a transport wrapper needs it, it lives in `metadata/manifests/` beside the object, is marked non-authoritative and is not covered by `content_sha256`.
- `compression`, `uncompressed_bytes` and `project_schema_version` are envelope metadata. They do not participate in snapshot identity.
- `schema_version` is supplied, never hardcoded.
- Unknown required feature → refuse to open with `UnsupportedRepositoryFeature`.
- Newer `min_reader` → refuse, do not guess.

### 10.3 Object model

| Object | Identity | Stored bytes |
|---|---|---|
| Snapshot | SHA-256 of **uncompressed canonical project** | Compressed envelope |
| Chunk | SHA-256 of **uncompressed chunk** | Compressed envelope |
| Commit | SHA-256 of canonical commit payload | Canonical bytes (so `SHA-256(file) == id`) |
| Render manifest | SHA-256 of canonical render-dependency manifest | Canonical bytes (so `SHA-256(file) == id`) |
| Signature | commit ID | Ed25519 signature |
| Summary | commit ID | Pretty JSON (derived) |
| Commit index | commit ID | Pretty JSON (derived) |
| Branch | branch UUID | Pretty JSON |
| Snapshot envelope (optional) | `envelope_sha256` of stored file bytes, recorded in the manifest | Envelope bytes; an integrity check for transport, never an object ID |

**Read and verification order (mandatory):**

1. Read the envelope bytes within the compressed input cap.
2. If a manifest records `envelope_sha256`, verify the stored file bytes against it.
3. Decompress within the decompressed output cap.
4. Verify `SHA-256(uncompressed bytes) == content_sha256`.
5. Verify `uncompressed_bytes` matches the actual length.
6. Decode the canonical project; validate schema and bounds.
7. Only then expose the snapshot.

A mismatch at step 4 is `IntegrityViolation`, never a fallback decode. A mismatch between the compressed file hash and the snapshot ID is not a test that can succeed and must never be written as one.

**Compression variants:**

- Identity is defined over uncompressed bytes, so `gzip`, `none` and a future `zstd` encoding of the same content share one snapshot ID.
- The repository writes exactly one canonical representation per snapshot ID. An alternative encoding is a cache entry that references the same content ID; it is not a second object at the same path and must not overwrite the canonical representation.
- Changing compression never changes history and never rewrites refs.

**Canonical-representation rules:**

- `repository.json.canonical_compression` names the codec used for **new** writes. Changing the setting affects future objects only; every existing object keeps its bytes and its path.
- The canonical object path does not depend on the codec. Replacing the canonical bytes in place is forbidden as an ordinary operation, because the same path would then mean two different byte strings.
- If a repository genuinely must re-encode the canonical representation, it does so under the exclusive repository lock: write the new bytes to a temp file in the object directory, fsync, atomically rename over the canonical path, fsync the directory, and update the object's manifest record with `{codec, encoded_bytes, content_sha256}` in the same transaction. The content ID does not change. A crash before the rename leaves the old object valid; a crash after the rename leaves the new object valid and the manifest is reconciled from the object on open.
- Alternative codecs live only under `cache/objects/<codec>/<content_id>`. They are non-authoritative, may be deleted at any time, are written temp+rename+fsync, and a partial entry is ignored and rebuilt. No reader may return cache content without re-verifying `SHA-256(uncompressed) == content_sha256`.
- A codec declared in an envelope but not supported by the reader is `UnsupportedRepositoryFeature`; it is never guessed from the payload.

**Commit objects are different:** commit files store canonical bytes directly, so `SHA-256(file bytes) == commit_id`. Do not generalise the snapshot rule to commits or vice versa.

**What is authenticated:** a signature covers the commit payload, which contains `snapshot_id` (= `content_sha256`) and `render_manifest_id`. The storage envelope is not a signed object. Re-compressing a snapshot cannot forge content because verification recomputes `content_sha256` over the uncompressed bytes. Envelope metadata is therefore never trusted as content and never needs to be signed for integrity of the project.

Derived objects are rebuildable and excluded from integrity failures except as warnings.

### 10.4 Chunking

Target: project split at subsystem granularity:

```
manifest = {
  format, schema_version,
  project_root_hash,
  chunks: [ { path, entity_id, chunk_hash, bytes } ]
}
```

- Edit cost is proportional to changed chunks.
- Dedup is per chunk.
- Full-project snapshot remains available for compatibility.
- Chunking is introduced behind `features: ["chunked_snapshots"]`; readers without it fall back to the monolithic snapshot.

### 10.5 Dedup

- Snapshot dedup by content hash (already exists).
- Chunk dedup by chunk hash.
- Commit dedup: identical payload → identical ID → second write is a no-op.
- Media dedup by content hash in the asset store.

### 10.6 Atomicity and durability

- Write temp file in the target directory.
- `flush` + `fsync` file.
- Rename over the target.
- `fsync` the parent directory on POSIX.
- Windows: use `MOVEFILE_WRITE_THROUGH` or document the weaker guarantee and surface it in the integrity report.
- Multi-file operations (commit + signature + ref + reflog) run inside one transaction journal.

**Refs manifest — the only atomic ref write:**

The statement "update refs and HEAD in one atomic ref write" is only true if those values live in one file. They do not in v1. The v2 contract is therefore a single authoritative manifest:

```json
{
  "format": "octavius.refs",
  "schema_version": 1,
  "generation": 42,
  "head": { "branch": "<branch-id>", "detached_commit": null },
  "branches": { "<branch-id>": "<commit-id-or-null>" },
  "branch_meta": {
    "<branch-id>": { "name": "main", "created_at": "...", "updated_at": "..." }
  },
  "milestones": { "<milestone-id>": "<commit-id>" },
  "milestone_meta": {
    "<milestone-id>": { "name": "...", "description": "...", "created_at": "..." }
  },
  "safety": {
    "<safety-name>": { "commit": "<commit-id>", "reason": "...", "created_at": "...", "expires_at": null }
  },
  "updated_by_txn": "<transaction-id>"
}
```

- Exactly one file, `.octavius-vcs/refs.json`, contains HEAD and every branch, milestone and safety ref. It is replaced by temp write → `fsync` → rename over `refs.json` → `fsync` directory.
- `generation` is a monotonically increasing integer. Every transaction records `refs_generation_before` and `refs_generation_target`. A manifest whose generation matches neither is a third state, not a half-written ref.
- **A generation is never reused and never decreases.** This includes rollback: restoring earlier ref *contents* is published as a new manifest at a higher generation, never by rewriting an older number. See the compensating-rollback rule in §10.8.
- No operation may edit `HEAD`, `refs/heads/*`, `refs/milestones/*` or `refs/safety/*` directly. Those paths are projections and are written only from a committed manifest.
- Reflog appends happen after the manifest rename. A missing reflog entry is a warning; a manifest generation gap is `RecoveryConflict`.
- A reader that finds `refs.json` missing or unparseable does **not** silently reconstruct from projections. It reports `RefsManifestCorrupt` and requires an explicit repair from the transaction journal or backup.

### 10.7 Locking

- The repository-level lock file (`.octavius-vcs/lock`) is opened with an **OS-level exclusive lock** (`LockFileEx` / `flock`). The OS lock is the authority.
- The holder record (`pid`, `host`, `started_at`, `operation`) is diagnostic only. A timestamp never proves a lock is stale.
- If the OS lock cannot be acquired, fail with `RepositoryLocked { holder }`. Do not break the lock.
- An orphan lock *file* with no OS lock held is removed on open. A held OS lock is never removed, even if the recorded timestamp is old.
- Force-break requires an explicit user action and a platform process check proving the holder is gone. The force-break is recorded in the reflog.
- P0-3 is required before concurrent use is claimed.
- **Within one application instance**, every state-changing command is serialised through one repository command queue guarded by the repository lock; two commands never hold overlapping transactions. The OS lock is the cross-process authority; the in-process queue is the intra-process authority. A read-only history query may run concurrently with a write only against a published, immutable manifest generation.
- A command retry after a timeout must be idempotent or return the original transaction result; it must never start a second transaction for the same operation.

### 10.8 Crash boundaries and recovery — full working-state protocol

The transaction must cover the complete transition, not only objects and refs. A branch switch, restore, merge or rollback changes all of:

| State | Before | Target |
|---|---|---|
| Active branch | A | B |
| HEAD commit | A's commit | B's commit |
| Persisted working project | A's state | B's state |
| Native in-memory project | A's state | B's state |
| Dirty flag | false | false (switch requires clean) |
| Recovery journal | previous sequence | new sequence |
| Branch refs | unchanged | unchanged (switch); changed only for merge/restore that create a commit |

**Transaction intent — immutable, written once (this replaces the old single `TransactionRecord` struct, which wrongly mixed intent with mutable status):**

```rust
TransactionIntent {           // immutable after write; never rewritten
    id, operation,
    before: WorkingSnapshot {
        active_branch, head_commit,
        working_project_hash,      // content hash of the persisted project
        dirty, journal_seq,
    },
    target: WorkingSnapshot,

    // Durable location of the fully written target project. Recovery must be
    // able to find and verify the target bytes without the in-memory state.
    target_project_staging_ref: StagingObjectRef,
    target_project_hash: ContentHash,

    // Adjacent temp file used for the atomic rename over the working project.
    // May be absent after a crash; recovery re-materialises it from staging.
    working_temp_ref: Option<WorkingTempRef>,

    refs_generation_before: u64,
    refs_generation_target: u64,
    refs_before: RefsManifestSnapshot,  // full manifest content at generation_before
    refs_target: RefsManifestSnapshot,  // full manifest content at generation_target

    // Rollback is itself a transaction. It never rewrites an old generation.
    kind: Forward | CompensatingRollback,
    compensates_txn_id: Option<TransactionId>, // set only for CompensatingRollback.
                                              // Immutable: it is part of intent.

    recovery_policy: CompleteTarget | Rollback,
    // NOTE: no `status` and no `compensated_by_txn_id` here. Both are
    // derived from the event journal below, never stored in the intent.
}
```

**Append-only event journal — the only place status changes live:**

```rust
TransactionEvent {            // one line per event in
                              // transactions/<txn_id>.events.jsonl
    seq: u64,                 // strictly increasing within the file
    txn_id: TransactionId,
    kind: Pending | Committed | RolledBack | Conflict
        | RecoveryRequired | Resolved | Abandoned
        | CompensationStarted | CompensationCompleted,
    compensates_txn_id: Option<TransactionId>,  // on Compensation* events
    compensated_by_txn_id: Option<TransactionId>, // on RolledBack, when compensated
    note: Option<String>,
}
```

**Derived transaction view — computed, never stored:**

```rust
TransactionView {
    intent: TransactionIntent,
    status: Pending | Committed | RolledBack | Conflict | RecoveryRequired,
    compensated_by_txn_id: Option<TransactionId>,
    compensation_of: Option<TransactionId>,
}
```

`TransactionView = fold(events, over intent)`: replay events in `seq` order; the last status-bearing event determines `status`; `CompensationCompleted` sets `compensated_by_txn_id` on the compensated transaction's view and `compensation_of` on the compensating transaction's view. Folding is deterministic and idempotent — replaying the same journal twice yields the same view (§15.12 asserts this). No code may read a `status` field from disk, because there is none; every reader folds intent + events. That is what lets recovery replay the journal after an interrupted write and still distinguish a completed compensation from an unfinished original: the evidence is the event stream, not a mutable field in a record that a crash could have half-updated.

**Status semantics:** `Committed` and `RolledBack` are terminal. `Conflict` and `RecoveryRequired` are **not** terminal. `Conflict` means the transaction cannot be completed automatically and awaits an explicit user decision. `RecoveryRequired` means a post-publication failure left the target or before state unresolved in-process; it blocks every state-changing command until recovery resolves it. Both permanently retain their staging object, `refs_before`/`refs_target` and recovery object until the state is resolved or abandoned. No GC, maintenance pass or cleanup rule may delete them while either status is set.

`RefsManifestSnapshot` is the full canonical content of §10.6 — `head`, `branches` (nullable for unborn), `branch_meta`, `milestones`, `milestone_meta` and `safety` — excluding the `generation` and `updated_by_txn` fields. Recovery compares content, not just branch commit IDs, so a milestone or safety-ref change is covered by the same before/target rule.

**Generation rule:** a published generation is immutable and is never reused, including by rollback. Operational rollback restores ref *contents*, not a generation number.

**Transaction records are append-only.** The intent written at step 3 is never deleted and never rewritten in place. **All** status transitions and compensation links are appended as events to `transactions/<txn_id>.events.jsonl`; there is no mutable field to update. The `TransactionView` (effective status + `compensated_by_txn_id` + `compensation_of`) is the fold of that event stream over the immutable intent. Recovery always reconstructs the view by folding, so a crash during an event append cannot introduce a state that a half-updated record field would have allowed. Event-append interruption, truncated lines and replay idempotence are specified and tested in §15.12.

**Staging object rules:**

- `StagingObjectRef` is a repository-relative path: `.octavius-vcs/tmp/txn/<transaction_id>/project.json`.
- It is written and fsynced during step 7, **before** any ref is updated. `target_project_hash == SHA-256(uncompressed staging bytes)`.
- It is durable across process termination and power loss on the same filesystem. It is not an object-store object: it has no ref, is outside GC reachability, and is never content-addressed.
- It is deleted only after the transaction reaches `Committed` or `RolledBack`, **or** after a `Conflict` / `RecoveryRequired` transaction is explicitly resolved or abandoned by the user. Neither status is a cleanup-triggering terminal state. A recovery pass that needs it must never delete it first.
- `working_temp_ref` is `.<project-file-name>.tmp.<transaction_id>` in the project file's directory. Rename to the working file is atomic only if source and destination are on the same volume, which is why the staging copy precedes it.
- If `working_temp_ref` is missing, recovery recreates it by copying `target_project_staging_ref`, re-verifying `target_project_hash`, and fsyncing before the rename.

**Order for any operation that changes working state (switch, restore, merge, rollback):**

```
1.  acquire OS repository lock
2.  persist the current working project as a recovery object; record its hash in before
3.  begin transaction (before, target, staging_ref, target_hash, refs_before, refs_target,
    refs_generation_before, refs_generation_target, kind, recovery_policy)
4.  write and fsync all new objects (snapshots, commits, signatures)
5.  write derived metadata (summary, commit index)
6.  build the candidate project out-of-place and validate it fully in memory
    (schema, edges, conflicts resolved); the live store is not touched
7.  write the candidate to target_project_staging_ref; fsync file and staging directory;
    verify SHA-256(staging) == target_project_hash
7b. copy staging bytes to working_temp_ref; fsync it
8.  replace the entire refs manifest (HEAD + all branch, milestone and safety refs plus
    their metadata) with generation = refs_generation_target via temp write, fsync,
    rename, fsync dir; then rebuild the projection files (HEAD, refs/heads/*,
    refs/milestones/*, refs/safety/*); projection errors are warnings, never authority
9.  rename working_temp_ref over the working file; fsync the file and parent directory
9b. only after step 9 is durable, swap the native store to the validated candidate
    with one atomic pointer replace; the live store is never mutated before this point
10. persist dirty=false and advance the journal sequence; fsync the journal
11. append a `Committed` event to the transaction journal; delete staging
12. release lock
```

**Native-store swap boundary (mandatory):**

- The native in-memory project is a **derived view** of the persisted working project, not a fourth authority. It is never written field-by-field during an operation.
- The candidate is built and validated off to the side, then installed by one atomic pointer swap at step 9b. A failed validation, a failed staging write, a failed manifest update or a failed file rename discards the candidate and leaves the live store exactly as it was.
- The frontend receives the new project snapshot only after step 11; it never displays the target while the persisted file is still the before-state.
- If the process dies after step 9 but before 9b, the persisted file is already the target. On restart the store is **rebuilt from the persisted project**, so the visible state is the target; there is no state in which the store holds before while disk holds target after a completed start-up. Conversely, a crash before step 9 leaves disk at before and the store is rebuilt from before.
- The dirty flag and journal sequence are persisted at step 10, after the store swap, and are re-derived from the journal on restart.

**Recovery rules (checked in this order):**

The refs manifest is one file replaced by one rename, so the ref state is exactly `refs_generation_before` or `refs_generation_target` for the transaction being examined. A generation that matches neither, and is not explained by a compensating transaction, is external interference or corruption.

**Step 0 — resolve compensation links before applying generation rules.** The transaction journal is append-only and is scanned on recovery. For the transaction `T` under examination:

- If a `CompensatingRollback` transaction `C` with intent `compensates_txn_id == T.id` exists and its derived view is `Committed`: finalize `T` by appending a `RolledBack` event with `compensated_by_txn_id = C.id` (its derived view updates; its intent does not), and treat the current generation as `C.refs_generation_target`. Do **not** re-examine `T`'s older target generation.
- If `C` exists and its derived view is `Pending`: resume `C` using the forward rules below. Never start a second compensation for `T`.
- If `C` exists and its derived view is `Conflict` or `RecoveryRequired`: `T` remains blocked; both intents, journals and their staging objects are retained until explicit user action.

**Step 1 — no compensation exists:**

- Working file == `before.working_project_hash` and manifest generation == `refs_generation_before` → roll back in place (no manifest write); delete temp; status `RolledBack`.
- Working file == `target_project_hash` and manifest generation == `refs_generation_target` → roll forward; status `Committed`.
- Manifest generation == `refs_generation_target` but working file is still `before` (crash between 8 and 9):
  - `recovery_policy == CompleteTarget`: verify `target_project_staging_ref` exists, `SHA-256(staging) == target_project_hash`, and the decoded project validates. Then re-create `working_temp_ref` from staging if necessary, fsync, rename, fsync the directory, rebuild projections, swap the store from the persisted file, and mark `Committed`.
  - Staging missing, hash mismatched, or validation fails → `RecoveryConflict`; do **not** invent a target and do **not** pair the new HEAD with the old working project. Append a `Conflict` event (derived view status `Conflict`) and retain staging.
  - `recovery_policy == Rollback` → **compensating rollback**, never a generation rewrite:
    1. Create a new transaction `C` with `kind = CompensatingRollback`, `compensates_txn_id = T.id`, target refs = `refs_before`, target project = the before recovery object, target hash = `before.working_project_hash`.
    2. `C.refs_generation_before` is the current generation (normally `T.refs_generation_target`); `C.refs_generation_target = C.refs_generation_before + 1`. Generation 42 is never written again after 43 has been published; the rollback publishes 44.
    3. Publish `C` with the normal forward sequence (steps 7–11), including its own staging and `recovery_policy = CompleteTarget`.
    4. When `C` commits: append `T = RolledBack` with `compensated_by_txn_id = C.id`; `C` is `Committed`. The original `T` record is preserved forever.
    5. The compensating manifest is the only write that restores the before *contents*. It carries a new generation and `updated_by_txn = C.id`.
- Working file == `target` but manifest generation == `refs_generation_before` (impossible by ordering) → `RecoveryConflict`; status `Conflict`.
- Manifest generation is neither the transaction's `before` nor its `target`, and no compensation explains it → `RecoveryConflict`; append a `Conflict` event. Never reconstruct refs from projections.
- Projection files (`HEAD`, `refs/heads/*`) disagreeing with the manifest are stale, not authoritative. They are rebuilt; this is a warning, not a conflict.
- Never delete objects or staging files during recovery. Staging cleanup is a separate maintenance pass that runs only after the transaction is terminal, and `Conflict` is not terminal.

**Compensation is crash-safe by construction:** `C` is an ordinary forward transaction with a durable staging object, its own before/target generations and its own recovery policy. A crash during `C` is recovered by the same rules applied to `C`; a crash after `C` commits but before `T` is marked `RolledBack` is resolved by step 0. There is never a state in which the generation moves backwards, and never two compensations for one original.

**Same-process failure after publication (mandatory).** The rules above recover a dead process. They do not cover an I/O error while the application keeps running. The **irreversible publication boundary** is the successful rename in step 8. After it, no operation may return an ordinary error and leave its state ambiguous.

Before the boundary (steps 1–7b, and step 8 failing before its rename): no published state changed. Discard the candidate, leave the live store and the persisted file at `before`, append a `RolledBack` event (or delete the pending transaction), and return the typed error.

After the boundary, every failure must resolve to exactly one of:

1. **Complete.** Retry the remaining steps (`9`, `9b`, `10`, `11`). If they succeed, return success. This is the required path when step 9 or 9b already succeeded and only the journal/dirty write or the final transaction event failed: the file and store are target, so rolling back would be the wrong outcome.
2. **Compensate.** Publish a `CompensatingRollback` at the next generation and return `RolledBack` together with the original error. Only legal when the target project is not already durably installed, or when the product explicitly chooses rollback; never after a successful step 9.
3. **`RecoveryRequired`.** Append a `RecoveryRequired` event (the derived view's status becomes `RecoveryRequired`; no intent field changes), retain staging, journal, ref snapshots and the recovery object, block every state-changing command, and return `RecoveryRequired { transaction_id }` — not a generic error. Read-only commands and diagnostics remain available. On restart, recovery runs before any mutation is accepted.

Selection is deterministic:

- If step 9 or 9b has succeeded, the only legal outcomes are **Complete** (preferred, with at most one immediate retry for a transient error) or **`RecoveryRequired`**. Never compensate a durably installed target.
- If step 8 succeeded but step 9 has not, **Complete** is preferred; if the file rename fails persistently, **Compensate**; if compensation also fails, **`RecoveryRequired`**.
- If the target no longer validates, **Compensate** (if the before-state is known good); otherwise **`RecoveryRequired`**.

`RecoveryRequired` is a first-class repository state, persisted as an event and visible to the frontend. While it is set, the command layer rejects branch switch, save/commit, merge, restore, revert, cherry-pick, rollback, GC and migration with `RecoveryRequired { transaction_id }`; it must not accept a new operation that could overwrite the retained staging. The command that triggered it returns the same typed value, never `Ok` and never an untyped string.

A successful operation returns to the caller only after step 11. A same-process failure is covered by the fixtures in §15.12; the process-kill matrix in §15.3 remains separate and both are required.

**Branch switch preconditions:**

- Default: refuse when `dirty == true` with `WorkingTreeDirty`. The user may discard or save first. The system never pairs branch B's HEAD with branch A's working project.
- If the product later adds auto-stash, the stash is a content-addressed recovery object recorded in the transaction, and recovery still resolves to A-complete or B-complete, never mixed.

**Merge, restore and rollback** use the same protocol. A merge is not "committed" because a ref moved; it is committed only after the merged project is validated and materialised at the target hash. A rollback is not a generation rewrite: it is a `CompensatingRollback` forward transaction whose target contents are the before-state and whose generation is the next one after the published target.

### 10.9 GC reachability

Roots and edges per C9. Additional rules:

- Objects younger than the grace period are retained.
- Active leases and pending transactions protect their objects.
- A transaction in status `Conflict` or `RecoveryRequired` protects its staging object, recovery object and ref snapshots until it is explicitly resolved, abandoned or recovered.
- A `CompensatingRollback` transaction and the original it compensates protect both records and both staging objects until the compensation is terminal.
- Merge parents are followed as parent edges.
- GC is dry-run first, then applied, with a report.
- GC refuses to run if the repository lock cannot be acquired.

### 10.10 Portability and packaging

- `Package { project, assets[], render_dependencies[] }` copies bytes or records external locators.
- The package manifest stores hash, size, MIME, logical ID and relative locator for every asset.
- The **render-dependency manifest** (§C7) is canonical, content-addressed as `objects/render-manifests/<sha256>.json`, and pinned by `render_manifest_id` in the commit payload. `metadata/render/<commit_id>.json` is a derived pointer for fast lookup, never identity. It pins `kind`, `version`, `content_sha256`, `implementation_abi`, `transport` and `status` for every font, LUT, effect definition, transition implementation, plugin and runtime module that can change output.
- **Embedded** dependencies are copied into `assets/` and hashed. **External** dependencies keep a locator and hash. **BuiltIn** dependencies are pinned by application version and engine ABI. A package that claims reproducibility must embed every non-built-in dependency or declare it external explicitly.
- Import verifies asset and render-dependency hashes; mismatch is `ChecksumMismatch` or `VersionMismatch`.
- A missing asset yields `Degraded` project state with `MissingDependency`, not corruption.
- A missing or incompatible historical render implementation yields `Degraded` with `ImplementationUnavailable` / `VersionMismatch`. The affected effects are marked unavailable; the renderer must not substitute a newer implementation and must not claim byte-identical output.
- Opening for inspection is always allowed. Export is refused, or returned with an explicit degraded result, when a rendering dependency required by the selected output is unresolved.
- Clean-machine portability is claimed only after resolving assets **and** render dependencies and comparing output against the recorded reference where one exists.
- Save As offers: link history, copy history, start fresh. Default: copy history.

### 10.11 Size and latency model

Targets (to be measured, not assumed):

| Metric | Target |
|---|---|
| Save on 50-clip project | < 150 ms p95 |
| Save on 500-clip project | < 600 ms p95 |
| History list first page | < 100 ms |
| Diff between adjacent commits | < 200 ms at 500 clips |
| Repo growth per save (unchanged media) | < 5% of full snapshot |
| GC on 10,000 commits | < 30 s |

Any target missed blocks the scale gate.

---

## 11. Security and threat model

### 11.1 Four properties, never conflated

| Property | Question | Mechanism |
|---|---|---|
| Integrity | Was the data corrupted? | SHA-256 |
| Authenticity | Who wrote it? | Ed25519 |
| Confidentiality | Who can read it? | AEAD encryption |
| Anti-RE | Can the binary be studied? | Not solvable |

**Verification outcome is a separate axis from the four properties.** Every read reports exactly one:

| Status | Meaning |
|---|---|
| `Unsigned` | No signature exists and signing is not configured. This is the normal open state for an unsigned repository; integrity may still be true. |
| `IntegrityVerified` | An explicit verification pass completed and all hashes match. No authenticity claim is made. |
| `AuthenticityVerified` | Signature valid and the signing key is trusted. |
| `Unverifiable` | A signature is expected but cannot be checked (missing key, untrusted key, unsupported algorithm). |
| `SignatureInvalid` | Signature bytes do not verify against the payload. |
| `RollbackSuspected` | A monotonic counter or external anchor indicates an older state was presented as current. |

An unsigned repository must never be reported as corrupt, and optional signing must never be a success condition for opening or verifying an unsigned repository.

### 11.2 Threats

| Threat | Control | Residual |
|---|---|---|
| Local user edits JSON | Signed commits/refs; verify on read | Unsigned repository is `Unsigned`, not invalid; deleting signatures yields `Unverifiable` only when signing is expected |
| Forged history | Sign ref updates with counter | Needs an external trust anchor |
| Rollback to older valid state | Monotonic counter + optional external anchor | A full-filesystem rollback defeats local counters; external anchor required for strong detection |
| Repository theft | Encryption at rest | Owner can decrypt |
| Malicious project file | Schema validation, bounded parsing, path validation | Unknown-key smuggling mitigated by conflict policy |
| Decompression bomb | Compressed input cap and decompressed output cap; ratio bound | CPU and memory bounded |
| Deep JSON | Bounded parser or string/escape-aware depth pre-scan; `serde_json` recursion limit | None if the pre-scan is correct; naive brace counting is not accepted |
| Path traversal | Component-aware containment, symlink resolution, namespace-specific IDs | None if every entry point uses the same validator |
| Object substitution | Hash verification on read | None |
| Concurrent writers | OS-level repository lock | Force-break requires proven-dead holder |

### 11.3 Trust anchors

- A keypair is generated per user profile and stored in the OS keychain (DPAPI / Keychain / libsecret).
- A public-key fingerprint stored **inside `repository.json` is not a trust anchor by itself**. An attacker who can edit the repository can replace the key and the fingerprint together.
- Trust must come from one of:
  1. explicit user confirmation on repository import or first open, recorded outside the repository (OS keychain or user trust store) as `{key_id, fingerprint, trusted_at, source: user_confirmed}`;
  2. an external organizational pin provided by policy;
  3. a signature chain rooted in an already-trusted key.
- A key that is present but not trusted yields `Unverifiable { reason: UntrustedKey }`.
- A missing key yields `Unverifiable` **only when a signature is expected**. When signing is off, the state is `Unsigned` or `IntegrityVerified`.
- Signed ref updates with a counter detect rollback only against the retained local counter. Without an external anchor, a full restore of the repository directory cannot be distinguished from a legitimate older state; the status is `RollbackSuspected` only when the counter regresses, otherwise the limitation is reported, not hidden.

### 11.4 Input hardening

| Input | Rule |
|---|---|
| Object hash | `^[0-9a-f]{64}$` |
| Branch/milestone ID | UUID v4 canonical |
| Editor entity ID | 1..=128 chars, no `/`, `\`, `:`, NUL, control chars |
| Path containment | Component-aware containment, not string-prefix. Reject `..`, absolute, drive-relative and UNC components. Resolve existing components and symlinks, then re-check containment. For not-yet-created paths, validate every existing ancestor and create the final component with exclusive semantics. |
| Compressed object size | ≤ configured cap (default 64 MiB) |
| Decompressed object size | ≤ configured cap (default 256 MiB) |
| Decompression ratio | ≤ configured ratio (default 200:1) |
| JSON depth | Bounded parser or string/escape-aware pre-scan ≤ 128; reject before recursion. Naive brace counting is unsafe inside strings and escapes. |
| JSON elements | ≤ configured cap |
| Floats | Reject `NaN` and `±Infinity` |
| Archive/package members | Path containment per member; reject links that escape the target root |

### 11.5 What is explicitly not claimed

- That the application cannot be reverse engineered.
- That encryption prevents the owner from reading their own project.
- That signatures prevent modification rather than detect it.
- That a local attacker with full filesystem and process control can be stopped.

---

## 12. Determinism specification

### 12.1 Deterministic by contract

- Snapshot hash for identical canonical content.
- Commit hash for identical commit payload.
- Render-dependency manifest hash for identical pinned dependencies and order.
- Conflict ordering.
- Merge result content for a fixed base/ours/theirs and fixed schema.
- GC decision for a fixed root set and clock.

### 12.2 Variable by design

- `created_at`, `committed_at`.
- Branch/milestone UUIDs.
- `application_version`.
- Merge base choice in criss-cross histories (reported, not hidden).
- Repository-local `sequence_number`.

### 12.3 Rules

1. No `HashMap`/`HashSet` iteration may reach output without sorting.
2. No floating-point comparison without a declared tolerance where the value is derived.
3. No wall-clock value inside snapshot content.
4. No positional identity.
5. No global array sorting.

### 12.4 Reproducibility tests

- Same fixture hashed in two processes → identical snapshot hash.
- Same fixture with unordered collections shuffled → identical hash.
- Same fixture with ordered collections reordered → different hash, same IDs.
- Same fixture with the same render dependencies in different catalog order → identical render-manifest hash (manifest entries sorted by `logical_id`).
- Same merge inputs run 100 times → identical conflict list and merged content.

---

## 13. Invariants I1–I18

### 13.1 Acceptance matrix

| ID | Guarantee | Executable test | Failure outcome |
|---|---|---|---|
| I1 | Field coverage is total | The coverage manifest enumerates every persistent `Project` field, edge and dynamic key, with exactly one owning adapter (or an explicit `transient`/`opaque` declaration). Transient `ui.*` fields (all except `ui.markIn` / `ui.markOut`) and derived projections are listed as excluded. A coverage report is generated per commit and per phase. | Merge refused; unowned or missing paths listed |
| I2 | Every delta accounted for | One-sided mutation appears in result, or a dependency conflict is raised | Merge refused |
| I3 | Resolution completeness | Empty/partial/unknown/stale map on conflict → error | Commit not written |
| I4 | Relationship closure | Internal dangling edge blocks hydration. External missing dependency yields `Degraded` with `MissingDependency`. | Rejected vs degraded, explicitly distinguished |
| I5 | Identity stability | Shuffle unordered collections → same hash. Reorder ordered collections → same IDs, different hash. DAG insertion preserves ancestor identities. | Migration rejected |
| I6 | Content determinism | Two processes, same fixture → same snapshot hash | Build fails |
| I7 | Crash atomicity | Kill at each fsync boundary; reopen; state is before or after. The refs manifest is one file with one generation, so no partial ref state exists; projections may be stale and are rebuilt. A published generation never decreases or repeats; rollback is a compensating transaction at a higher generation. A same-process failure after publication resolves to `Complete`, `Compensate` or `RecoveryRequired`, never an ambiguous result. | Recovery reaches a consistent state, or explicitly blocks on `RecoveryRequired` |
| I8 | GC reachability | All roots in §10.1.1 (refs, milestones, safety, leases, recovery, pending/compensating transactions) survive GC; reflog and commit index are explicitly not roots; transitive closure computed | GC aborted |
| I9 | Read integrity | Flip one byte in any object → read fails | Read error |
| I10 | Bounded input | Compressed cap, decompressed cap, ratio cap, depth enforced by a bounded parser or string/escape-aware pre-scan, element cap; `unbounded_depth` never enabled | Load refused |
| I11 | Namespace-correct IDs | 64-hex, UUID, editor ID each validated by own rule; path containment is component-aware | Operation rejected |
| I12 | Tamper evidence and verification status | Rewrite object+commit+ref → `SignatureInvalid`/`IntegrityViolation`; unsigned repository → `Unsigned` or `IntegrityVerified`, never a failure; missing key when a signature is expected → `Unverifiable`; counter regression → `RollbackSuspected` | Explicit verification outcome |
| I13 | Merge-base correctness | Criss-cross → `AmbiguousMergeBase`; unrelated → `UnrelatedHistories`; never `our_head` | Merge refused |
| I14 | Temporal-kind integrity | Round-trip sequence/source/audio/subframe/clip-local domains; a `Duration` never enters a `Position` operation; kind mismatch is `TemporalKindMismatch`; no cross-domain coercion; durations never compared to positions | Load/commit rejected |
| I15 | Ordered-data integrity | Canonicalise→decode→domain compare; effect stack, mask path, caption order preserved | Canonicalisation rejected |
| I16 | Dependency closure | Package, then resolve on a clean machine, verifying hashes | Package incomplete |
| I17 | Working-state consistency | Kill during save, branch switch, merge, restore, revert, cherry-pick or rollback; on restart the active branch, HEAD, persisted working project, in-memory project, dirty flag and recovery journal are mutually consistent. No new HEAD may be paired with the old branch's working project. A dirty project may legitimately differ from HEAD. The native store is derived: it is swapped only after the working file is durable and is rebuilt from disk on restart. A post-publication I/O failure resolves without ambiguity. | Recovery completes the target, restores the before-state, or blocks on `RecoveryRequired`; never mixed |
| I18 | Revert/cherry-pick semantics | Brightness/audio fixture; root policy; ancestry policy | Operation refused |

### 13.2 Harness

- **Property tests** (proptest): merge totality, canonicalisation idempotence, identity stability, inverse time conversions.
- **Fuzz**: object parser, ID parser, path builder, JSON canonicaliser.
- **Crash injection**: kill at every write/fsync/rename boundary.
- **Golden fixtures**: 1, 50, 500, 5000 clips; multi-sequence; multi-track; masks; captions; effects.
- **Differential tests**: identical inputs, repeated runs, compare hashes and conflict lists.

### 13.3 Required fixtures

| Fixture | Purpose |
|---|---|
| `single_clip` | Minimum project |
| `two_tracks_multi_clip` | Vertical slice |
| `branch_rename_vs_add` | The nine-step scenario |
| `effect_stack_reorder` | Ordered stack |
| `mask_path_edit` | Geometric order |
| `caption_words` | Linguistic order |
| `keyframe_same_time` | Duplicate-time semantics |
| `criss_cross` | Merge base |
| `unrelated_histories` | Base refusal |
| `media_relink` | Dependency closure |
| `legacy_v1_repo` | Migration |
| `corrupt_object` | Read integrity |
| `bomb_gzip` | Bounded input |
| `traversal_ids` | Path containment |
| `set_presence_matrix` | Every row of the §5.5 truth table, including both-deleted |
| `identity_lineage_insert` | DAG-aware identity across an insertion |
| `identity_lineage_merge` | Merge-commit lineage reconciliation |
| `snapshot_envelope_variants` | Same content, different compression → same ID |
| `dirty_working_state` | Save, edit without commit, switch/restore/merge (I17) |
| `library_folders_uploads` | Folders, uploads and `folder_id` edges |
| `legacy_empty_collections` | `Project.effects`, `assets`, `keyframes`, `markers` ownership |
| `ordered_sequence_matrix` | §7.3.1 permutations, simultaneous insertion, cycles and ambiguity |
| `resolution_matrix` | Every legal and illegal resolution per `ConflictKind` |
| `temporal_kind_mismatch` | A duration offered where a position is required, in validation, comparison and merge |
| `refs_lifecycle` | Branch/milestone create/rename/delete, unborn and detached HEAD |
| `same_process_failure` | Failure after each post-publication step without killing the process |
| `render_dependency_portable` | Embedded vs external fonts/LUTs/effects and clean-machine import |
| `concurrent_repository` | Two instances, lock races and read-during-write |

---

## 14. Implementation phases

Each phase has a gate. No phase ships on compilation.

### 14.0 Phase dependency rule and the P0 minimum infrastructure

No phase may depend on infrastructure introduced later. v3.0 had P0-1 requiring a schema manifest that P1 introduced, and P0-2 requiring identity/canonicalisation rules scheduled in P1. That dependency inversion is retracted.

**`manifest-lite` — required before P0-1:**

A static, checked-in manifest generated from one source of truth, containing for every persistent `Project` field and collection:

- the owning subsystem;
- value type and unit;
- collection kind (§C1);
- merge policy (§5.5);
- temporal `(kind, domain, unit)` declaration (§C3, §5.4);
- `transient` / `opaque` declaration where applicable.

It ships with:

- a coverage assertion that every field observed in a fixture is registered or explicitly `opaque`; unknown fields fail closed;
- a total property-path merge dispatcher with **no default arm**;
- entity equality ignoring ID, canonical entity hashing, and ordered/unordered collection comparison;
- the §5.5 presence table and the §7.4 algorithm.

`manifest-lite` is not a second schema. P1 moves the same data behind the Version Adapter Registry and deletes the duplicate.

**What P0-1 may claim:** fail-closed coverage over registered fields, correct removal semantics, resolution completeness, deterministic conflicts, and explicit `UnsupportedSubsystem` for unregistered fields.

**What P0-1 may not claim:** full property-level semantic merging for subsystems whose schemas arrive in P3. A both-sided change to an unregistered field is a conflict, never "ours".

**What each later phase adds:**

| Phase | Infrastructure |
|---|---|
| P1 | Schema registry crate, dynamic registration, schema versioning/migration, canonical commit/snapshot v2, read verification, DAG identity migration, timebase persistence, input hardening, reference inventory and branch/milestone lifecycle persistence |
| P2 | Adapter trait, explicit capability composition, core vertical slice |
| P3 | All editing adapters and their property schemas |
| P4–P6 | Operations, portability, presentation |
| P7 | Independent acceptance |

**Coverage report — mandatory per phase:** every phase delivers a report with four columns: **fully supported / partially supported / opaque / unsupported**. A subsystem is not complete because its primary entity works. P0's report is generated from `manifest-lite`; P1+ reports are generated from the registry.

### P0-1 — Merge fail-closed

**Objective:** eliminate silent ours and incorrect set preservation.

Work items:

- Build `manifest-lite` (§14.0) with field ownership, collection kinds, merge policies and the temporal `(kind, domain, unit)` declaration (§5.4).
- Replace field-level ad-hoc merge with a coverage-driven dispatcher over `manifest-lite`. Remove every `_ => {}` arm and every default branch.
- Implement the §5.5 base-relative presence table and the §7.4 accumulating merge for every entity collection, including both-deleted. **No early return on the first conflict**; the result carries the partial state plus the complete conflict vector.
- Implement the normative ordered-sequence algorithm in §7.3.1 for every ordered collection, including track membership, clip order, effect stacks and marker order. Cyclic reorders produce `OrderConflict`; ambiguous additions produce one `OrderAmbiguous` each; deletions are never resurrected by ordering.
- Implement `MembershipMergeResult` / `EntityMergeResult`, deterministic conflict IDs with `occurrence`, and typed `Resolution` (§9.4–§9.5), with an exhaustive legal-resolution table per `ConflictKind`.
- Implement unique maximal common ancestor detection (§9.6 steps 1–6); refuse with `AmbiguousMergeBase` when `|MCAs| > 1` and `UnrelatedHistories` when none exists. Remove the `dag.rs:154-190` generation/ID tie-break from every merge path. Recursive criss-cross support remains deferred.
- Replace the multi-file ref write with the authoritative `refs.json` manifest (§10.6): one file, one rename, monotonic generation; `HEAD`/`refs/heads/*` become rebuildable projections.
- Implement media/marker modification and deletion per the presence table.
- Reject a `Duration` offered where a `Position` is required in validation, comparison and merge; never coerce by matching units.
- Fix keyframe/effect conflict labels.
- Implement resolution completeness validation.
- Add deterministic conflict ordering and complete-set accumulation.
- Reject unsupported simultaneous changes explicitly; never retain ours.
- Validate the merged project before writing the merge commit.
- Add the nine-step scenario, the full presence matrix, the ordered-sequence matrix and the temporal-kind fixtures as tests, including the multi-conflict accumulation fixture.

Gate: I1, I2, I3, I13, I14 plus a coverage report, the accumulation fixtures in §15.6, the temporal-kind fixtures in §15.10.1, the ordered-sequence fixtures in §15.13, the `criss_cross` / `unrelated_histories` fixtures. No `_ =>` arm remains; no path returns on the first conflict; no merge base is chosen by generation or commit-ID tie-break; no ordered merge uses index-only reasoning.

### P0-2 — Relationship integrity

**Objective:** a merged clip is never invisible.

Work items:

- Introduce `RelationshipEdge` and edge derivation.
- Merge edges once with the §7.4 presence rule; project to `clip_ids`, `track_id`, `track_ids`.
- Define `KeyframeTrack` composite identity `(clip_id, canonical_property_path)`.
- Freeze `effect_ids` as a projection and `keyframe_ids` as opaque, per §7.5 and U13.
- Validator on merge, restore and hydration.
- Fixture `branch_rename_vs_add` must pass with restart.

Gate: I4, I5, I15. Historical DAG identity migration is explicitly a P1 deliverable; P0-2 only requires stable identity for entities created within the P0 fixtures.

### P0-3 — Crash-safe operations

**Objective:** no contradictory state after a crash.

Work items:

- Fix GC transaction key lookup.
- Implement the full working-state transaction and recovery protocol in §10.8, including `target_project_staging_ref`, `target_project_hash` and `working_temp_ref`.
- Single authority rule: VCS HEAD = committed version; project file and in-memory store = working state; journal reconciles.
- Implement rollback as a `CompensatingRollback` transaction at a new generation; never rewrite or reuse a published generation.
- Implement the native-store swap boundary: build and validate off to the side, install with one atomic pointer swap only after the working-file rename is durable, and rebuild the store from disk on restart.
- Branch switch refuses on dirty state and never pairs a new HEAD with the old working project.
- OS-level lock authority; no timestamp-based stale-lock breaking.
- Merge, restore, cherry-pick and revert use the same transaction protocol.
- Implement same-process failure recovery after the publication boundary: `Complete`, `Compensate` or `RecoveryRequired`, with the command layer blocking state-changing operations while `RecoveryRequired` is set (§10.8).
- Cover save/version creation, branch switch, merge, restore, revert, cherry-pick and rollback in the operation-wide crash matrix, not only switch/merge/restore/rollback.

Gate: I7, I8, I17 plus crash-injection results for save, branch switch, merge, restore, revert, cherry-pick and rollback, including the staging-recovery, compensating-rollback, same-process-failure and native-store boundary fixtures in §15.8 and §15.12 and the ref-projection fixtures in §15.3. Assert that refs generations are strictly increasing across every rollback fixture and that no post-publication failure returns an untyped error.

### P1 — Repository and object foundations

Work items:

- Promote `manifest-lite` into the schema registry crate; delete the duplicate.
- Repository envelope v2, snapshot envelope v2, commit payload v2.
- Snapshot content identity vs storage envelope (§10.2–§10.3).
- Commit index, signatures, ref counters.
- Read-time hash verification; verification status enum.
- Namespace-specific ID validation; component-aware path containment and symlink checks.
- Compressed and decompressed caps, ratio cap, bounded/escape-aware depth enforcement.
- Schema versioning and migration runner with v1→v2 upgrade.
- Implement the complete reference inventory (§10.1.1): `refs.json` as the only authority for HEAD, branches, milestones and safety refs; signed manifest coverage; nullable (unborn) branch entries; detached HEAD.
- Implement branch create, rename and delete through the manifest transaction protocol, including `CannotDeleteCurrentBranch`, name uniqueness, `BranchNotFound` and the unborn-HEAD rule.
- Implement milestone create, update and delete through the same protocol, with metadata-only rename and explicit repoint semantics.
- Projection rebuild (`HEAD`, `refs/heads/*`, `.meta.json`, `refs/milestones/*`, `refs/safety/*`) is derived only and never authority.
- Unique maximal common ancestor detection is a P0-1 deliverable. P1 only hardens it: run `criss_cross` and `unrelated_histories` against the shipped implementation; do not add a second algorithm.
- DAG-aware identity lineage migration and `identity_policy` selection (§6.3), including the mandatory branch-independence test.
- Shared rational timebase persistence and `LegacyAmbiguousRate` handling (§C3).
- Remove `branch_id` and `sequence_number` from commit payload.
- Write canonical commit bytes.

Gate: I6, I9, I10, I11, I12, I14 plus a migration report listing every ambiguity and lineage conflict, passing branch-independence and identical-within-commit identity tests (§15.4), and the repository-lifecycle and reference-consistency suites in §15.14. No lifecycle operation may write a projection directly or publish a non-monotonic generation.

### P2 — Registry vertical slice

Scope: Project → Sequence → Track → Clip, including the additive `Sequence.timebase`.

Work items:

- Adapter trait with typed `Result`s, explicit capability composition and candidate-project writes (Appendix B).
- Read/write/diff/merge/restore/validate/deps for the four core types.
- Property schema for core fields and project configuration.
- End-to-end lifecycle: save → commit → branch → edit → merge → restore → restart.

Gate: the nine-step scenario plus I1–I5, I15, and a coverage report for the core slice.

### P3 — Editing adapters

Order:

1. Project configuration and metadata (`name`, `version`, `root_sequence_id`, `background`, `view_timeline`).
2. `sequence.timebase`.
3. `clip.details` core.
4. Effects: instances (`applied_effects`) and project-local definitions (`Project.effects`).
5. Keyframes (`keyframes_by_clip`, composite track identity).
6. Masks and mattes (typed `MaskPoint`).
7. Transitions (top-level; `details.transition` as residue).
8. Audio (clip-local fades).
9. Captions.
10. Text.
11. Colour grading (per clip) and global grading (`Project.global_grading`).
12. Media (`media_assets`) and legacy `Project.assets`.
13. Markers (`timeline_markers`, legacy `Project.markers`).
14. Fonts.
15. **Library: folders (`Project.folders`) and uploads (`Project.uploads`, `folder_id`).**
16. Legacy/reserved empty collections and any remaining field listed in the coverage manifest.

Each adapter must implement the full tier or be declared Tier 1. A dedicated library adapter owns folders, uploads and the `UploadedFile.folder_id` membership edge. There is no folder hierarchy edge and no `parent_id`; nested folders are not part of this model and must not be implemented without a model change. The library adapter is not covered by media or fonts.

Gate: per-adapter acceptance suite, I14, I15, and a coverage report per adapter. P3 is not complete while any persistent field remains unowned.

### P4 — Operations and dependencies

Work items:

- Expose cherry-pick and revert with conflict objects.
- Ancestry checks, mainline, root policy, heritage metadata.
- Preview vs restore semantics.
- Expose branch create/rename/delete and milestone create/update/delete through the Tauri command layer, invoking the P1 domain operations. No lifecycle logic in the command handler.
- Packaging, asset manifest, render-dependency manifest (§C7), content-addressed render manifest object, `render_manifest_id` in commit payload, resolver, degraded state.
- Save As history policy.

Gate: I16, I18 plus the repository-lifecycle command tests, the dependency-portability suite in §15.17 (missing media, hash mismatch, missing font/LUT, incompatible effect version, broken external reference, clean-machine import) and the presentation/API suite in §15.19. A clean-machine import must resolve render dependencies, not only media bytes.

### P5 — Storage and scale

Work items:

- Chunked snapshots and manifests.
- History index and paging.
- Diff performance.
- GC at scale.
- Migration coverage for every schema version.

Gate: performance budgets in §10.11.

### P6 — Presentation registry

Work items:

- Descriptor-driven inspectors.
- Specialised keyframe, mask, transition, effects, audio, grading views.
- Remove fabricated history metadata.
- Actions gated by native capabilities.
- Unknown data shown as unknown.

Gate: no UI action without a native capability; no fabricated metadata.

### P7 — Production acceptance

Work items:

- Independent audit against I1–I18 **and §20**.
- Adversarial suite.
- Crash/restart matrix.
- Scale report with p50/p95 on the fixed reference machine (§20.8).
- Platform results for Windows and POSIX durability, including symlink/reparse-point handling.
- Residual risk register sign-off.
- Explicit statement that P0–P3 completion alone is not production acceptance.

Gate: auditor sign-off, not self-certification. The auditor must be able to reproduce every claimed result from the recorded commands and fixtures.

---

## 15. Test plan

### 15.1 Pyramid and execution tiers

Test layers:

- Unit: per adapter, per merge rule.
- Property: canonicalisation, identity, time conversions, merge totality.
- Integration: repository lifecycle.
- E2E: desktop, restart, branch/merge/restore.
- Adversarial: corruption, tampering, traversal, bombs.

These layers describe **what** a test proves. The execution tiers **T0–T4** in §20.4 describe **when** it runs. Every fixture in this section names its primary invariant and its tier; a slow test is moved to a slower tier, never deleted or skipped.

Test-writing rules that apply to every fixture below (§20.5): one primary behaviour; deterministic IDs, timestamps and seeds; small builders over large fixtures; parameterised tables for exhaustive cases; deterministic failpoints for transaction boundaries; real process-kill tests retained for phase/release gates; no expensive setup repeated when a subsystem fixture can be reused.

### 15.2 The nine-step acceptance scenario

1. Create a project with two video tracks and several clips.
2. Commit.
3. Create a branch.
4. Rename a track on one branch.
5. Add a clip on the other branch.
6. Merge.
7. Restore the merge commit.
8. Restart Octavius.
9. Confirm relationships and placements are correct.

Extended cases:

- Reorder clips on one branch, add on the other.
- Reorder effects on one branch, edit a parameter on the other.
- Edit two different keyframes at different times.
- Delete a clip on one branch, edit it on the other → conflict.
- Relink media on one branch, edit on the other.
- Revert an old commit after unrelated later edits.
- Cherry-pick a commit that conflicts → resolvable object.
- Crash during each step → consistent state.

### 15.3 Crash injection matrix

Kill after: temp write, file fsync, rename, dir fsync, object write, refs-manifest temp write, refs-manifest rename, each individual projection write (`HEAD`, each `refs/heads/<id>`, each `.meta.json`), safety-ref projection write, compensating-rollback manifest write/rename, reflog append, project-file rename, native-store swap, journal write, dirty-flag write, transaction commit.

For each: expected before-state or after-state, never mixed.

**Operation-wide coverage (mandatory).** The matrix runs for **every** state-changing operation, not a subset:

| Operation | Boundary coverage |
|---|---|
| Save / create version | object write, manifest, project rename, journal, commit |
| Branch switch | refs manifest, project rename, store swap, journal |
| Merge | objects, manifest, project rename, store swap, commit |
| Restore | manifest, project rename, store swap, journal |
| Revert | objects, manifest, project rename, commit |
| Cherry-pick | objects, manifest, project rename, commit |
| Rollback | original manifest, compensation manifest, project rename, link event |
| Branch create/rename/delete | manifest, projection rebuild |
| Milestone create/update/delete | manifest, projection rebuild |
| GC | plan write, delete batch, manifest update |

A row is not satisfied by "the process restarts". It must assert the resulting refs generation, HEAD, working file hash, store contents, dirty flag, journal sequence and object reachability.

**Ref-transaction fixtures (mandatory):**

- Kill after every individual projection write → the manifest generation is unchanged or target; the next open rebuilds every projection from the manifest. No projection is ever treated as authority.
- Kill between the manifest rename and projection rebuild → manifest is target, projections stale, recovery completes and rebuilds; never `RecoveryConflict`.
- Kill after the manifest rename but before the project rename → recovery completes the target from staging (§10.8).
- Tamper one projection to a third commit while the manifest is intact → projections are rebuilt; no split-brain.
- Manifest generation neither `before` nor `target` → `RecoveryConflict`, transaction `Conflict`, staging retained.
- Kill during a safety-ref update → safety ref is either previous or target; it never disappears, and the object it protects remains reachable.

### 15.4 Migration tests

- v1 repo → v2 repo, all refs and history preserved.
- v1 snapshot with no generated IDs → IDs assigned by DAG lineage and recorded in sidecars exactly once.
- Insertion between commits preserves existing identities and assigns one new identity.
- **Two branches independently add identical clips** → different generated IDs (different `introducing_commit_id`); an inherited clip keeps its original ID on both branches.
- Two identical items introduced in the same commit → different IDs via `disambiguator`.
- Ambiguous lineage → reported, not guessed.
- Merge-commit lineage conflict → reported with both candidates.
- Cross-boundary diff → `LegacySnapshotBoundary` when Strategy B is selected.
- v2 repo opened by a reader without a required feature → refused.
- Same repository migrated twice on two machines → identical generated IDs.

**Identity edge cases for masks, paths and captions (mandatory):**

- **Single-point mask with no neighbours**: edit the only point's geometry → identity is preserved or the migration reports `AmbiguousLineage`; it never invents a deletion plus insertion.
- **First point changed**: change geometry of the first point in a path → first-point identity is preserved; the change is not modelled as an insertion before the old first point.
- **Last point changed**: same rule at the tail; no trailing insertion.
- **Several adjacent points changed in one operation**: each changed point either keeps its identity or is reported; the migration does not collapse the run into one new entity.
- **Insert and delete several identical-content points**: identical geometry with no stable ID → `legacy_boundary` or explicit ambiguity; the migration does not manufacture a false history to maximise coverage.
- **Reorder while changing geometry**: order change and geometry change in the same commit are separated; identity follows the stable anchor, not the array index.
- **Duplicate caption words**: two identical words in one cue map to two distinct identities via the disambiguator; neither is silently dropped.
- **Empty and newly initialised collections**: empty mask/caption/effect arrays migrate without creating phantom entities or sidecars.
- **Repeated migration interrupted at each persistent write**: kill after sidecar write, ledger write, ref rewrite, commit rewrite and backup creation; retry converges to the same IDs; a second run is a no-op.
- **Incomplete ledger**: a migration whose ledger is missing or truncated is not treated as successful; the repository refuses to claim migration completion.
- **Backup restoration**: restoring the pre-migration backup after a partial migration yields the exact original repository; retry produces the same result as a clean first run.

The rule for all of the above: **the migration must never manufacture a false history merely to increase apparent coverage.** When identity cannot be established safely, the legacy-boundary mechanism is used and recorded.

### 15.5 Security tests

- Rewrite object + commit + ref → `SignatureInvalid` or `IntegrityViolation`.
- Remove signature from a signing repo → `Unverifiable`; unsigned repo → `Unsigned`, not a failure.
- Untrusted key with a valid signature → `Unverifiable { UntrustedKey }`.
- Replay older signed ref state → `RollbackSuspected`.
- Traversal IDs and symlink escape → rejected by component-aware containment.
- Gzip bomb → rejected on compressed cap, decompressed cap and ratio cap.
- Deep JSON with braces inside strings/escapes → rejected before recursion, and not falsely rejected when legal.

### 15.6 Set presence matrix (exhaustive)

Every row of §5.5 is a separate fixture, including:

- base present / ours deleted / theirs unchanged → deleted;
- base present / ours unchanged / theirs deleted → deleted;
- base present / both deleted → deleted;
- base present / ours deleted / theirs modified → `ModifiedDeleted`;
- base present / ours modified / theirs deleted → `ModifiedDeleted`;
- base absent / both added identically → one kept;
- base absent / both added differently and compatible → merged;
- base absent / both added differently and incompatible → conflict;
- the `[Clip A, Clip B] → [Clip A] / [Clip A, Clip B]` example → `[Clip A]`.

The same matrix runs for ordered membership, media assets, markers, folders, uploads, masks and applied effects.

**Accumulation fixtures (mandatory):**

- 500 clips, 40 independent conflicts → one merge call returns all 500 decisions and all 40 conflicts.
- Every non-conflicting edit in the same call survives.
- Conflict IDs are unique and deterministic; a second run on identical inputs returns the identical vector in the identical order.
- A `ModifiedDeleted` entity is absent from the partial state and present only as a conflict.
- Resolution of all 40 conflicts produces a valid project; resolution of 39 is refused with `UnresolvedConflicts`.

#### 15.6.1 Schema validation matrix

- Lower and upper bounds, inclusive and exclusive, accepted at the boundary and rejected one step outside.
- Integer overflow on input and on conversion → `OutOfRange`/`TemporalOverflow`; no wraparound.
- `NaN`, `Infinity`, negative duration where unsigned, and non-integer where `Integer` is declared are rejected.
- Unknown enum value is `InvalidEnumValue`, never the first variant.
- Dangling reference, wrong-namespace reference and wrong-entity-type reference are each rejected with distinct errors.
- Malformed Bézier handle count/coordinate → `MalformedCurve`; never repaired.
- Mask with fewer points than the declared kind allows, duplicate point IDs or duplicate identity coordinates → rejected.
- Transition with a missing endpoint, self-reference, cycle or duration beyond available handles → rejected; legal IN/OUT with absent incoming endpoint accepted.
- Temporal position/duration kind mismatch and out-of-range duration → rejected (§15.10.1).
- A warning (`DuplicateKeyframeTime`) is reported without changing the stored value; an error rejects the operation.
- Validation never clamps, rounds or substitutes a default: the offending value is present in the error and the operation is refused.

#### 15.6.2 Frame-rate support tests

- Any mathematically exact rational rate accepted by the VCS round-trips through `sequence.timebase` without conversion to `f64`.
- A representable rate unsupported by playback, conform or export returns `UnsupportedRate` from that consumer; the project is not converted.
- Each consumer's allowlist is versioned and independent; a rate supported by the exporter but not playback is accepted and rejected by the correct consumer.
- `LegacyAmbiguousRate` is reported rather than invented when `fps` has no exact rational; exact-frame operations are refused until the user selects a rate.
- A repository opened on a machine whose consumer lacks a rate does not rewrite `timebase` or the snapshot.
- The snapshot hash is unchanged by a consumer allowlist version change.

### 15.7 Snapshot identity tests

- Same canonical project compressed as gzip and none → same snapshot ID.
- Alter `created_at` or compression metadata → same snapshot ID.
- Flip one compressed byte → decompression or envelope check fails, or content hash fails.
- Flip one uncompressed byte → content hash fails.
- Verify the test never compares the compressed file hash to the snapshot ID.
- Change `canonical_compression` from `gzip` to `none` → existing snapshot IDs unchanged and old snapshots still read.
- Write an alternative codec → appears only under `cache/objects/<codec>/<content_id>`; deleting the cache leaves the canonical object readable.
- Corrupt a cache entry → ignored and rebuilt; never returned without re-verifying `SHA-256(uncompressed)`.
- Simulate a crash during in-place re-encode (before rename) → old canonical object remains valid; after rename → manifest is reconciled from the object on open.

### 15.8 Working-state tests

- Commit A, edit brightness without committing, restart → HEAD=A, project=A+edit, dirty=true, no data loss.
- Crash during branch switch at each step → either A-complete or B-complete, never A's HEAD with B's project.
- Crash during merge after ref update but before project write → recovery completes the merge target or restores A-complete.
- Crash during restore and rollback → same rule.
- Dirty branch switch → refused with `WorkingTreeDirty`.

**Staging-recovery fixtures:**

- Crash after `target_project_staging_ref` is fsynced but before the ref write → recovery rolls back from `before`; the staging file is deleted only after the transaction is terminal.
- Crash after the ref write but before the rename, staging intact → recovery verifies `SHA-256(staging) == target_project_hash`, recreates `working_temp_ref` if missing, renames, and reaches `Committed`.
- Crash in the same window with `working_temp_ref` already present but truncated → recovery discards it and re-copies from staging.
- Crash in the same window with the staging file missing or hash-mismatched → `RecoveryConflict`; the new HEAD is never paired with the old working project.
- Crash with `recovery_policy == Rollback` in the same window → restore `before` project and refs; status `RolledBack`.
- Staging bytes decode but fail whole-project validation → `RecoveryConflict`, not a commit.
- A transaction that reaches `Conflict` or `RecoveryRequired` retains its staging object, `refs_before`/`refs_target` and recovery object indefinitely until it is resolved, abandoned or recovered; GC and maintenance skip it.
- Abandoning a `Conflict` transaction restores the before-state explicitly and only then deletes staging.
- Resolving a `Conflict` transaction completes the target explicitly and only then deletes staging.

**Compensating-rollback fixtures (mandatory):**

- Transaction publishes generation 43, project rename fails, policy is `Rollback` → compensation publishes generation 44 with before contents; generation 42 is never written again. Assert `generation` is strictly increasing across the whole test.
- The compensation intent has `kind = CompensatingRollback` and immutable `compensates_txn_id` set; the original intent is preserved and its derived view gains `compensated_by_txn_id` only when a `CompensationCompleted` event is appended — there is no field on the original record that changes.
- Crash after the compensation manifest rename but before its project rename → restart resumes the compensation and converges to before; no second compensation is created.
- Crash after the compensation commits but before the original is marked `RolledBack` → step 0 finalizes the original from the committed compensation.
- Crash during the original rollback attempt, then during the compensation, then restart → refs, working project, journal and generation all converge to the before-state, with exactly one committed compensation.
- Deleting or corrupting the compensation record is an integrity error; the repository refuses to guess and reports `RecoveryConflict`.

**Native-store boundary fixtures:**

- Inject a failure at the working-file rename (step 9) → the live store still contains the before-state, the frontend has not received the target, and the persisted file is before.
- Kill the process after step 9 but before step 9b → on restart the store is rebuilt from the persisted target file; no frontend instance ever observed the target while disk held before.
- Kill after step 9b but before step 10 → restart re-derives `dirty` and the journal sequence from disk; store and file agree.
- A candidate that fails validation never reaches step 9b and never replaces the live store.
- No code path mutates the live store before the working-file rename is durable.

### 15.9 Coverage tests

- A fixture containing every `Project` field is loaded and the coverage report has zero unowned fields.
- An unregistered field is either `opaque` (reported) or fails closed; it is never silently ignored.
- Each phase's report distinguishes fully/partially/opaque/unsupported.

**`Project.ui` fixtures:**

- `ui.markIn` / `ui.markOut` set, committed on branch A, branch switch to B and back → values round-trip.
- `ui.markIn` edited on two branches → ordinary scalar `ModifiedModified` conflict, not silence.
- `ui.selection`, `playheadTime`, `zoom`, scroll and layout fields changed on one branch → not versioned, not diffed, no conflict, no stale write.
- `ui.projectId` differing from `Project.id` is reported as a derived-field integrity warning, never merged independently.

### 15.10 Keyframe ordering tests

- Two keyframes at the same timestamp with different values and different interpolation, in forward and reversed array order → canonical forms differ and hashes differ.
- Same two keyframes in the same relative order but with distinct timestamps reordered → canonical forms equal.
- Evaluator test: at the shared timestamp, the returned value equals the **last** entry in the persisted order (`keyframe-engine.ts:361-367`); reversing the array changes the result.
- Merge of two tracks that both add an equal-time keyframe → conflict; no silent dedupe, no reordering.
- `moveKeyframe`-created duplicates survive save → load → canonicalise → save without reorder.
- The validator emits `DuplicateKeyframeTime` as a warning and leaves the array untouched.

#### 15.10.1 Temporal-kind tests

- A keyframe `time` accepts `Position + ClipLocal`; a `Duration + ClipLocal` offered to the same field fails with `TemporalKindMismatch` even when the numeric value is identical.
- A fade duration accepts `Duration + ClipLocal`; a `Position + ClipLocal` offered to the same field fails with `TemporalKindMismatch`.
- `Position + Duration -> Position` and `Position - Duration -> Position` are tested for the same domain; a cross-domain mix is rejected.
- `Position + Position` is rejected except through `duration_between(a, b) -> Duration`; `Duration + Duration` is accepted.
- Two values `500 ms` — one `Position/Timeline`, one `Duration/Timeline` — are not equal, are never compared for merge, and do not produce a false one-sided win.
- A schema registration with a kind/domain/unit combination outside §5.4 is rejected at registration, not at runtime.
- `temporal_ordered` refuses a duration as a sort key.
- An explicit converter that cannot represent the target exactly returns `InexactConversion`; no rounded value is produced.
- Migration maps old `ClipLocalMs` by **field declaration**, not by stored number: a fade becomes `Duration/ClipLocal`, a keyframe time becomes `Position/ClipLocal`.
- A merge where one side changes a position field and the other changes a duration field with the same numeric payload surfaces the schema mismatch; it never resolves by "same number, keep ours".
- A position in `Timeline` is not comparable to a position in `ClipLocal` without an explicit converter.

### 15.11 Conflict resolution matrix (exhaustive)

Every branch in the resolution implementation has at least one positive test and one negative test. Each row below is a separate fixture; parameterised tables are acceptable but must still report the failing case.

| Conflict kind | Permitted resolutions — each tested independently | Forbidden / must fail |
|---|---|---|
| `ModifiedModified` scalar | `KeepOurs`, `KeepTheirs`, `Value(v)` | Missing key, wrong value type, value outside schema range |
| `ModifiedModified` structural | `Properties(map)`, `KeepOurs`, `KeepTheirs` | Partial property map that omits a conflicted path, unknown property path, wrong entity type |
| `ModifiedDeleted` | `KeepOurs`, `KeepTheirs`, `Delete`, `Entity(e)` | `Entity` with a malformed payload, `Value` instead of `Entity`, resolution that both deletes and re-inserts |
| `OrderConflict` | `Order(permutation)`, `KeepOurs`, `KeepTheirs` | `Order` that is not a permutation of the surviving IDs, duplicate ID, unknown ID, deleted ID |
| `OrderAmbiguous` | `Order(permutation)`, `Delete` | Order that omits a surviving ambiguous ID, duplicate ID, order containing a deleted ID |
| `DanglingReference` | `Reference(PointTo(id) \| RemoveReference \| RestoreTarget(v))`, `KeepOurs`, `KeepTheirs` | `PointTo` a nonexistent entity, wrong namespace, self-reference, wrong entity type |
| `UnsupportedSubsystem` | `Entity(e)`, `KeepOurs`, `KeepTheirs` | Silent acceptance, partial-field guess, resolution without an explicit whole-entity payload |
| `AmbiguousBase` | **None** | Every attempt is rejected at the operation level with `AmbiguousMergeBase`; no resolution map may make it committable |

Cross-cutting resolution fixtures:

- Unknown conflict ID in the map → `UnknownConflict`.
- Stale conflict ID from a different merge → `StaleResolution`.
- Duplicate conflict ID (map with two entries for one ID) → `DuplicateConflictResolution`.
- Incomplete map (39 of 40) → `UnresolvedConflicts`, and no commit is written.
- Resolution for the wrong `ConflictKind` → `ResolutionKindMismatch`.
- Structural resolution that leaves a dangling edge → `ResolutionInvalid`.
- Resolution applied to a transaction in `RecoveryRequired` → `RecoveryRequired`.
- Resolution is deterministic: the same map applied twice yields the same merged hash and the same remaining conflict set.

### 15.12 Same-process failure recovery (post-publication)

These fixtures do **not** kill the process. They inject an error at a specific step and assert the in-process outcome plus the repository state.

- Fail step 8 after a successful manifest rename but before projection rebuild → `Complete` succeeds; projections rebuilt; caller receives success.
- Fail step 9 (working-file rename) persistently → `Compensate` publishes the next generation; caller receives `RolledBack` plus the original error; HEAD, file and store are before.
- Fail step 9 after the rename succeeded but before its fsync → treated as post-rename; only `Complete` or `RecoveryRequired`; never a silent before state.
- Fail step 9b (store swap) → `Complete` retries the swap; store becomes target; no rollback.
- Fail step 10 (dirty flag / journal write) after step 9b → `Complete` retries and succeeds; caller receives success only after step 11.
- Fail step 11 (transaction commit event) → `Complete` retries the append; a duplicate append is idempotent; caller is not told failure while the target is installed.
- Fail every retry after step 9 has succeeded → `RecoveryRequired { transaction_id }`; staging, journal and ref snapshots retained.
- While `RecoveryRequired` is set, save, commit, branch switch, merge, restore, revert, cherry-pick, rollback, GC and migration all return `RecoveryRequired`; read-only history and diagnostics still work.
- Restart after `RecoveryRequired` → recovery runs before any mutation is accepted; the same transaction resolves to `Committed` or remains blocked with an explicit state.
- A command that triggers `RecoveryRequired` never returns `Ok`, an empty project or an untyped string.
- No post-publication path returns a generic error after the durable target is installed; the state is `Complete`, `Compensate` or `RecoveryRequired` exactly.
- Assert the frontend receives either the before snapshot (pre-publication failure) or the target snapshot (post-step-11 success), never a third value.

**Transaction-journal integrity fixtures:**

- Truncated event line → recovery refuses to guess; transaction becomes `Conflict`/`RecoveryRequired`.
- Malformed event payload and unknown event version → `RecoveryConflict`, not silent skip.
- Duplicated event append (retry) → replay is idempotent; status fold is unchanged.
- Interrupted append (partial write) → the valid prefix is replayed and the partial suffix is discarded only if the append protocol marks it; otherwise `RecoveryConflict`.
- Event journal contains a `Committed` event but the intent file is missing or its hash mismatches → `RecoveryConflict`; the event alone is never trusted without its intent.
- Intent exists but the event journal has no commit event → derived view is not `Committed` → `RecoveryConflict`; never assume success from the intent.
- No code path reads a `status` field from the intent file: fold intent + events to build the view; a test that writes a status into the intent and expects it to be honoured must fail.
- Replaying the event stream twice yields the same effective status and the same `compensated_by_txn_id`.

### 15.13 Ordered-sequence merge (normative algorithm)

Every case calls `merge_sequence(B, O, T)` directly; the same cases run through track membership, clip order, effect stacks and marker order.

- Identity: `B == O == T` → unchanged.
- Fast path: `B == O` and `T` reordered → `T` wins; `B == T` and `O` reordered → `O` wins; `O == T` → that order wins.
- Full permutation of `common` on one side → that permutation, no conflict.
- Independent reorders that compose without a cycle → composed order.
- Contradictory reorders forming a cycle → `OrderConflict` listing the lexicographically smallest deterministic cycle; the conflict payload separates `cycle_ids` from `deferred_ids` (see the cycle fixtures below).

**Cycle fixtures (separate cases — cycle members, downstream-blocked and independent nodes are never lumped together):**

- **Pure cycle.** `common = [a, b, c]`; ours `[a, b, c]`, theirs `[c, a, b]` arranged so all three are mutually cyclic → `cycle_ids = [a, b, c]`, `deferred_ids = []`, `order` empty for this collection; no node is emitted; an `Order` resolution permuting exactly `[a, b, c]` is required and accepted, a partial permutation is rejected.
- **Cycle with a downstream chain.** A feasible component `[x, y]` precedes a cycle `[a, b]` which precedes `[d, e]` (both sides agree `a,b < d < e`, disagree within the cycle) → `cycle_ids = [a, b]`, `deferred_ids = [d, e]` (blocked, not cyclic); `order` contains only `[x, y]`; `d`/`e` are absent even though their relative order is undisputed; an `Order` resolution naming only `[a, b]` is rejected as incomplete; naming `[a, b, d, e]` in a consistent order is accepted.
- **Cycle with an independent component.** One component is cyclic, another component's relative order is identical on both sides → the independent component is fully emitted in `order`; the cyclic component contributes only the conflict; no independent node is deferred.
- **Two disjoint cycles.** Each cycle produces its own `OrderConflict` (or one conflict listing both cycles' members distinctly); emitting either cycle's nodes while omitting the other is a failure.
- **Addition anchored to a blocked node.** A new ID anchored only to a deferred node → `OrderAmbiguous` for that addition; transitive resolution never passes through the blocked node.
- **Emission invariant.** In every fixture above, asserting that `order` contains any `cycle_ids` or `deferred_ids` member fails the test immediately (that is the defect R40 closed); Step 7's exception list is exercised explicitly.
- Simultaneous insertion at the same anchor by both sides → deterministic `Ours`-then-`Theirs` order; the result records the convention.
- Same ID added on both sides → placed once, never duplicated.
- Insert on one side, delete a neighbour on the other → deletion wins; the addition anchors to the nearest surviving predecessor.
- Delete first element, insert before old second → deterministic placement after the surviving predecessor or `OrderAmbiguous`; never resurrect the deleted element.
- Delete last element, append → appended after the surviving tail.
- Ambiguous anchors (nested vs disjoint) → exactly one `OrderAmbiguous` for that addition; other additions still placed.
- Several ambiguous additions in one collection → one conflict each; all non-ambiguous IDs placed.
- Addition whose anchors are themselves additions → transitive resolution; an anchor cycle is `OrderAmbiguous`.
- Duplicate ID in one input → `DuplicateOrderEntry`, integrity error, not a merge conflict.
- Unknown ID in an input → `DanglingReference`.
- Result contains every surviving ID exactly once except `OrderAmbiguous` IDs, `cycle_ids` and `deferred_ids` → `OrderInvariantViolation` otherwise (including emitting a blocked node).
- 5,000-element sequence with 40 insertions and 3 reorders → deterministic output, bounded time **and** measured peak memory, no quadratic scan; the same input under the adversarial patterns in §15.20 also passes.
- Re-running on identical inputs → identical order and identical conflict vector.
- No `HashSet` iteration, locale collation or filesystem order influences the result.

### 15.14 Repository lifecycle and reference consistency

- Branch create from HEAD → manifest generation +1; branch appears; HEAD unchanged.
- Branch create from an explicit commit → branch points at that commit; no working-state change.
- Branch create with duplicate name → `BranchNameExists`; no manifest write.
- Branch create with empty/`HEAD`/whitespace name → `InvalidBranchName`.
- Branch rename → ID and commit unchanged; only metadata changes; a second rename is idempotent.
- Branch delete of a non-current branch → ref removed; commit retained only if another root holds it.
- Branch delete of the current branch → `CannotDeleteCurrentBranch`; no manifest write.
- Branch delete leaves no commits reachable → repository remains openable with an unborn HEAD; no corruption.
- Detached HEAD → `head.detached_commit` set; commit/merge/restore operate correctly; branch creation from detached HEAD works.
- Unborn HEAD → every commit-requiring operation returns `NoHeadCommit`; first commit fills the branch entry.
- Milestone create on an existing commit → visible in `refs.json`; duplicate ID rejected.
- Milestone update (name/description) → metadata only; target unchanged.
- Milestone delete → entry removed; commit retained if reachable elsewhere.
- Malformed `refs.json` (truncated, wrong format, missing generation) → `RefsManifestCorrupt`; projections are not used to reconstruct.
- Duplicate branch or milestone entries in a hand-edited manifest → `RefsManifestCorrupt`; no "last one wins".
- Stale projections after a crash → rebuilt; never authority.
- Projection points to a third commit → ignored and rebuilt.
- Generation regression or reuse → `RecoveryConflict`; no silent repair.
- Safety ref present → protects its commit through GC; removal respects the retention window; a safety ref never disappears during a projection rebuild.
- Ref transaction signature missing when signing is enabled → `Unverifiable`; wrong signature → `SignatureInvalid`.

### 15.14.1 Ordering provenance

- A same-anchor insertion produces `origin = SynthesisedConvention`, a non-empty `decisions` vector containing one `OrderDecision` with `reason = "same_anchor_insertion"`, `anchor_prev`/`anchor_next`, the ours and theirs ID subsequences, and `parent_order = "ours_then_theirs"`; `order_decisions_id` is set in the commit payload.
- A non-adjacent-anchor fallback produces a decision with `reason = "nonadjacent_anchor_fallback"`. No ID is ever placed without either user-authored evidence or a recorded decision.
- A result produced solely by user reorders has `origin = UserReorder` and an empty `decisions`; `order_decisions_id` is `null`.
- Persisting the decisions and re-deriving the hash from the stored bytes reproduces the exact `order_decisions_id`; the snapshot hash is unaffected by the presence or contents of the record (snapshot identity is project-content-only).
- A diff that crosses the merge boundary classifies a decision-backed placement as "placed by merge convention", not as "user reordered".
- **Parent-order asymmetry:** merging (ours, theirs) and (theirs, ours) of the same two sequences gives a reproducible result per orientation; the two commitments are related but not identical. The test asserts that both reproduce exactly across repeated runs, that `parent_order` records the orientation, and that the ID sets are equal.
- The record is never an authority: deleting `objects/order-decisions/` does not change the snapshot, and a missing record is reported as missing provenance, not as a reordered project.

### 15.15 GC safety

- GC dry-run reports exactly the objects a real run would delete; the real run matches the report.
- Active lease protects its snapshot/commit; expiry plus grace releases it.
- Pending transaction protects recovery object, staging and ref snapshots.
- `Conflict` and `RecoveryRequired` transactions protect everything indefinitely until explicit resolve/abandon/recovery.
- Committed `CompensatingRollback` and its original protect both records until both are terminal.
- Safety ref protects its target; removing it does not immediately collect the object within the retention window.
- Interrupted GC (kill during delete batch) → repository opens, reachability is unchanged or reduced only by fully deleted objects, and no root becomes dangling.
- GC refuses to run while `RecoveryRequired` is set or the lock cannot be acquired.
- A stale manifest generation during GC → abort, never delete based on a stale plan.
- Reflog and commit-index entries never protect an otherwise unreachable object.

### 15.16 Migration interruption and idempotence

- Kill after each persistent write in the migration (backup, schema rewrite, identity sidecar, ledger, commit rewrite, ref rewrite, manifest publish) → either the original repository or a completed migration, never a half-migrated one.
- Retry after each kill converges to the same generated IDs and the same final hashes.
- Running a completed migration again is a no-op and does not rewrite refs or objects.
- Backup restoration returns the exact original repository.
- Missing/truncated ledger → migration is incomplete; refused as success.
- A migration whose identity coverage is partial must mark the uncovered subsystem as `legacy_boundary`, not claim full lineage.
- Interrupted migration of an empty project and of a 500-clip project both recover.
- Migration never renumbers or reuses a published refs generation.

### 15.17.0 Complex Project Preservation fixture (T3)

A single deterministic fixture exercises every persistent subsystem together, and the full lifecycle:

`Create → Save → Commit → Branch → Edit → Merge → Restore → Restart → Verify`

The fixture contains, at minimum:

- at least 2 sequences, 3 tracks, 12 clips across them;
- clip `trim`, `display` and `transform` properties on every clip;
- at least 2 applied effects per clip in an ordered stack, with distinct parameters;
- keyframe tracks, including duplicate timestamps and a composite track identity;
- masks with stable `MaskPoint` IDs, Bézier handles and matte references;
- transitions with valid `outgoing_clip_id` / `incoming_clip_id` endpoints and handles;
- audio gain, fades (`fadeInMs` / `fadeOutMs` as `Duration`) and supported audio properties;
- captions with word-level data;
- text runs and font references;
- per-clip grading and global grading (`Project.global_grading`);
- `media_assets` dependencies and embedded render-dependency manifest entries;
- `timeline_markers`, folders, uploads with `folder_id` edges, and project metadata;
- persistent work-area marks (`ui.markIn`, `ui.markOut`).

**The journey edits every subsystem on both branches, with a prescribed expected outcome per subsystem.** "Whatever it merges" is not an acceptable assertion: an implementation that conflicts on everything, or that silently merges something it should preserve, must fail this fixture.

| Subsystem | Ours edit | Theirs edit | **Expected outcome** |
|---|---|---|---|
| Track rename | Rename track 1 | Add a clip on track 2 | **Merge clean** — distinct entities/fields; no conflict |
| Clip order | Reorder clips on track 1 | Add a clip at the end of track 2 | **Merge clean** — the added clip is placed; no conflict |
| Effect parameter (same effect) | Change blur radius | Change colour temperature of a *different* effect in the same stack | **Merge clean** — different property paths |
| Effect parameter (same path) | Change blur radius to 10 | Change blur radius to 20 | **Must conflict** — `ModifiedModified` on that path |
| Keyframe (different times) | Move keyframe at t=100 | Move keyframe at t=300 | **Merge clean** |
| Keyframe (same timestamp, duplicate) | Change value of the first of two equal-time keyframes | Change value of the second | **Merge clean** — equal-time order is preserved, identities are distinct |
| Mask point | Move point A | Move point B in the same mask | **Merge clean** — distinct `MaskPoint` IDs |
| Transition endpoint | Retarget `outgoing_clip_id` | Edit the transition's handles | **Merge clean** — different fields; endpoint still resolves |
| Audio fade | Change `fadeInMs` | Change gain | **Merge clean** — different paths; both are clip-local |
| Caption word | Edit word 3 | Edit word 7 of the same cue | **Merge clean** |
| Global grading | Toggle `global_grading.enabled` | Change a per-clip grade | **Merge clean** — different scopes |
| Folder | Rename folder "B-roll" | Move an upload into a *different* folder | **Merge clean** — scalar rename vs `folder_id` edge on a different entity |
| Delete vs edit | Delete clip C | Edit clip C's trim | **Must conflict** — `ModifiedDeleted`; clip C is absent from the partial state |
| `clip.keyframe_ids` (opaque legacy) | Preserve verbatim | Preserve verbatim | **Preserved, not merged** — reported as `UnverifiedLegacyProjection`; never claimed as a semantic merge |
| `clip.details.transition` (residue) | Untouched | Untouched | **Preserved opaque**; deleting the top-level transition deletes the residue, never the reverse |

An implementation that produces a conflict for any row marked **merge clean**, that merges silently for any row marked **must conflict**, or that describes an opaque row as semantically merged fails this fixture. Each row's actual outcome is asserted, not merely recorded.

**Assertions:**

1. No persistent field is silently lost: every registered field present before the journey is present, registered and owned after it; coverage report is zero-unowned.
2. Every relationship is valid: every clip has exactly one `TrackContainsClip` parent; every transition endpoint exists; every `folder_id` resolves or is `null`; every media reference resolves or is `Degraded` with `MissingDependency`.
3. The canonical snapshot identity is correct: same input → same snapshot hash across two processes; the stored content hash verifies.
4. Unsupported and opaque fields are preserved and flagged as such, never dropped, defaulted or clamped.
5. Render dependencies are resolved or explicitly missing: fonts, LUTs, effect implementations and transitions each carry a status; nothing is silently substituted. **Output-verification policy:** the rendered output of the restored project is compared against the commit-time reference under the pinned render manifest — frame/sample equality where the renderer is deterministic, otherwise an explicitly declared per-channel tolerance with machine, GPU/driver and renderer version recorded. A tolerance is a declared property of the test, never a silent default; any difference outside it is reported with the frame, the channel and the magnitude.
6. The project reopens with the expected editing state: persisted work-area marks, track order, effect stack order, duplicate-timestamp keyframe order, and `dirty`/`HEAD` consistency all hold after restart.

**Tier:** T1/T2 sub-fixtures stay small and focused. This fixture runs at T3 only, as the phase acceptance for P0-2 and the adapter phases. It is not the template for unit tests.

### 15.17 Dependency portability

- Missing media → `Degraded` with `MissingDependency`; project opens; export reports the gap.
- Media hash mismatch → `ChecksumMismatch`; never `Resolved`.
- Missing font → `Degraded` with `ImplementationUnavailable`; text still opens; export either refuses or marks the substitution risk.
- Missing LUT → same rule; the renderer never silently uses a default LUT.
- Effect version present but incompatible ABI → `VersionMismatch`; no substitution with a newer implementation.
- Historical effect implementation unavailable → `ImplementationUnavailable`; affected effects marked unavailable.
- Broken external locator → `Missing`; a repo-relative locator resolves first.
- Clean-machine import with all dependencies embedded → resolves and reproduces the recorded reference output.
- Clean-machine import with one external dependency absent → `Degraded`, with the exact missing logical ID listed.
- Package manifest that omits a render dependency used by the snapshot → `RenderDependencyManifestMissing`, not a silent render.
- Tampering with a render-dependency hash → `ChecksumMismatch`.

### 15.18 Concurrency and cross-platform durability

Concurrency:

- Two application instances open the same repository → second gets `RepositoryLocked { holder }`; no data is written.
- Simultaneous commands inside one instance are serialised by the command layer; no interleaved transaction records.
- Lock acquisition race (two processes at the same instant) → exactly one wins; the loser never writes.
- A stale process record with no OS lock → orphan lock file removed on open; a live OS lock is never broken.
- Force-break requires explicit user action and a platform process check; the break is recorded in the reflog.
- Read-only history query during a write → sees either before or after, never a partially published manifest.
- GC racing a commit → GC either sees the new root or aborts; it never deletes a just-written object.
- Command retry after a timeout is idempotent or returns the original transaction result; it never starts a second transaction for the same operation.

Cross-platform durability:

- Windows: atomic replacement uses `ReplaceFile`/`MoveFileEx` semantics as declared; a crash before/after replacement yields before/target.
- Windows: directory metadata durability is explicitly weaker; the integrity report surfaces the platform guarantee.
- Windows: path normalisation, drive letters, UNC paths, symlinks and reparse points are validated by component-aware containment; escape is rejected.
- POSIX: file fsync + rename + directory fsync; kill at each point yields before/target.
- Case-insensitive vs case-sensitive filesystems: ref and object lookup never depends on case folding.
- Long paths and non-ASCII names are accepted or rejected explicitly, never truncated.

### 15.19 Presentation and API contract

- Every Tauri command validates transport input, invokes the domain operation and returns the typed result; the handler contains no merge or repository write logic.
- A DTO omission or wrong field type is a test failure, even when the native operation succeeded.
- History pagination returns stable cursors; no duplicate or skipped commit across pages.
- Operation errors preserve their typed variant across the boundary; no error is flattened to a string.
- Capability-gated actions are absent or disabled in the UI when the native capability is absent; they never invoke a method that returns `Unsupported`.
- No fabricated metadata: missing author, timestamp or message is shown as unknown, not invented.
- Unknown schema data is displayed as unknown/opaque; the UI never renders a default that hides it.
- `RecoveryRequired` is visible and blocks the relevant actions in the UI, matching the native command layer.
- Frontend/native divergence after a failed IPC is detected and surfaced; retry does not duplicate a commit.

### 15.20 Performance, memory, fuzz and the 5,000-element ordering measurement

**Governing rule:** no wall-clock or memory number in §15.20 or §20.8 is a claim until the fixture, machine and measurement procedure are recorded. This section is the claim; the runs are the evidence. Performance and memory (p50/p95 on the fixed reference machine in §20.8):

- Save, merge, restore, project open and startup at 50, 500 and 5,000 clips.
- Peak memory during save, merge and restore, including staging copies.
- History first-page and deep-page latency.
- Diff between adjacent commits.
- GC on 10,000 commits and repository growth per save.
- Large keyframe, mask and caption collections (10,000 points / words) canonicalise and merge within budget.
- Worst-case dependency resolution (many missing externals) does not block opening beyond the declared budget.

**5,000-element ordering measurement (mandatory).** The §15.13 sequence with 40 insertions and 3 reorders runs on the fixed reference machine and records:

- wall-clock p50/p95 per run and the number of runs;
- peak RSS during the merge, including the sparse constraint graph and the priority queue;
- graph size: number of nodes and edges — must be `<= 2(n-1) + a` edges, never quadratic;
- output: ID set, order checksum and number of `OrderDecision` records;
- comparison against the same input with the all-pairs graph disabled, if a legacy implementation is available, or against the analytical bound `O(n log n + a log a)`.

A run that is merely "under a wall-clock budget" without a reported memory figure does not satisfy the test; memory is part of the claim.

**Adversarial insertion patterns (mandatory — the happy path alone does not prove the bound).** The same 5,000-element merge is run under each pattern below, with runtime, peak RSS, graph edge count and output checksum recorded for each:

- all 40 insertions clustered at one anchor (worst case for same-anchor grouping);
- insertions alternating sides at the same anchor;
- insertions all at the head, and all at the tail (anchor = `None` on one side);
- insertions interleaved with deletions of their neighbours (deletion wins; anchors must be recomputed in one pass);
- additions whose anchors are themselves additions in a long chain (transitive resolution depth = `a`), plus one anchor cycle;
- reverse-order insertion (each new ID's anchor is the previous new ID);
- a pattern that would be quadratic if anchor lookup rescanned: insertions at strictly increasing positions with a large sparse tail.

Each pattern asserts the §7.3.1 indexing strategy (one scan per side, one topological pass over the addition-anchor graph, O(1) nested-pair comparison). A super-linear time or memory growth across the patterns fails the test even if each individual run is "fast enough".

> Note: this replaces the earlier §15.13 line which listed time and "no quadratic scan" without a memory figure.

Fuzz (T4, bounded in lower tiers):

- Transaction records: truncated, malformed, duplicated events, unknown event versions.
- Event journal append interruption and replay idempotence; event log/record disagreement.
- `refs.json` parsing: duplicate keys, unknown fields, invalid generation, wrong types.
- Manifest parsing: asset and render-dependency manifests.
- Migration records: truncated ledger, unknown schema version, bad sidecar hash.
- Package manifests: path traversal, absolute paths, hash mismatch.
- Conflict resolutions: malformed payloads, wrong kinds, unknown IDs.
- Object and snapshot parsers: truncated envelopes, bad compression, hash mismatch, oversized input.

---

## 16. Runtime verification checklist

Static reading cannot settle these. Each must be answered before the related phase is declared complete.

| # | Question | Blocks |
|---|---|---|
| 1 | Does the renderer apply `applied_effects` in vector order? | C1 kind, effect merge |
| 2 | Does `track.clip_ids` order affect z-order, selection or hit-testing? | U1 |
| 3 | Does the UI hydrate clips from `clip_ids` or from the clips map? | I4 |
| 4 | Are mask points rendered in array order, and do they retain `id` across edits? | C1, migration |
| 5 | Do caption words rely on array order? | C1, migration |
| 6 | Does the frontend write the project file on branch switch? | I17 |
| 7 | Can two processes open the same project? | Locking |
| 8 | Actual save latency and repo growth at 50/500/5000 clips | Scale gate |
| 9 | Is the asset store base appdata, and does Save As move it? | C7 |
| 10 | Do `merged_clip_data` children ever appear in `Project.clips`? | I4 |
| 11 | Is `clip.source_fps` or media metadata authoritative? | C3 |
| 12 | Are one-way `paired_track_id` references legal? | U4 |
| 13 | Can a track appear in two sequences? | U2 |
| 14 | Can `Project.clips` contain unplaced items? | U3 |
| 15 | What does `clip.keyframe_ids` actually reference — individual keyframes or tracks? | U13, §7.5 |
| 16 | Does any runtime path write `effect_ids`, and in what shape (strings or `{id,kind}`)? | §8.2, C1 |
| 17 | Is `Project.effects` ever read or written outside initialization? | Owner, §9.2 |
| 18 | Who, if anyone, writes `clip.details.transition`? | Transition residue |
| 19 | Do playback, conform and export read `sequence.timebase` or `sequence.fps`? | C3 |
| 20 | Is `details.volume` ever interpreted as decibels anywhere? | §5.12 |
| 21 | Are `Project.uploads` and `Project.folders` written by the native path? | Library adapter |
| 22 | Does `details.opacity` exist in legacy projects and does anything read it? | §5.12 |
| 23 | Does any consumer compare a clip-local duration to a timeline position? | I14 |
| 24 | Do two keyframes at the same timestamp have an order-dependent result? | §5.12, C1 — **VERIFIED yes**: the TS evaluator returns the last keyframe at the exact timestamp (`keyframe-engine.ts:361-367`); the Rust sampler feeds the time-sorted order to the curve evaluator (`keyframes.rs:468+`); `move_keyframe` sorts without replacing (`keyframes.rs:336-344`). Canonicalisation therefore preserves equal-time order. |
| 25 | Are `ui.markIn` / `ui.markOut` the only persistent `Project.ui` fields? | §2.4, §9.2 — **VERIFIED**: work-area marks are user intent (`menu-bar.tsx:966-972`, `control-tools.ts:154-174`); every other `UiState` field is session/view state. |
| 26 | Does any runtime path choose a merge base by generation or commit-ID tie-break? | §9.6 — must be **no**; criss-cross stays disabled until recursive merge-base acceptance tests exist. |
| 27 | Does any code path write `HEAD` or `refs/heads/*` directly instead of `refs.json`? | §10.1, §10.6 — must be **no**; projections are rebuildable and never authority. |
| 28 | Can a `Conflict` transaction lose its staging data to GC or maintenance? | §10.8 — must be **no**; retention lasts until explicit resolve/abandon. |
| 29 | Does any path publish a refs manifest at a generation ≤ the current one, including rollback? | §10.6, §10.8 — must be **no**; rollback is a compensating transaction at the next generation. |
| 30 | Does any path mutate the live store before the working-file rename is durable? | §10.8 — must be **no**; the store is swapped once at step 9b or rebuilt from disk. |
| 31 | Does any post-publication failure return a generic error while leaving the target installed? | §10.8, §15.12 — must be **no**; the result is `Complete`, `Compensate` or `RecoveryRequired`. |
| 32 | Can a `Duration` value reach a position-only operation through conversion, comparison or merge? | §5.4, §C3, I14 — must be **no**; a kind mismatch is rejected before comparison. |
| 33 | Does any ordered-collection merge use index-only reasoning or an arbitrary tie-break? | §7.3.1, §15.13 — must be **no**; anchors, cycle detection and deterministic keys are required. |
| 34 | Does any consumer render an effect/font/LUT without checking the render-dependency manifest? | §C7, §10.10 — must be **no** for a reproducibility claim; missing implementations are reported, never substituted. |
| 35 | Does any lifecycle operation bypass the manifest transaction or write a projection as authority? | §10.1.1, §15.14 — must be **no**. |
| 36 | Does any maintained source or test file exceed 400 physical lines? | §20.2 — must be **no**; CI fails at >400 and warns at 320. |
| 37 | Does any ordered-sequence implementation build an all-pairs precedence graph? | §7.3.1 — must be **no**; adjacent edges only, `O(n log n + a log a)`, `O(n + a)` storage, and §15.13 measures runtime **and** peak memory. |
| 38 | Does any synthetic ordering placement lack an `OrderDecision` record and an `order_decisions_id`? | §7.3.1, §C2 — must be **no**; a `SynthesisedConvention` result must serialise its decisions and never present them as user intent. |
| 39 | Does any code introduce a `parent_id` or a folder→folder edge that the model does not have? | §8.2 — must be **no**; `ProjectFolder` is `{ id, name, created_at }` (**VERIFIED**). |
| 40 | Does any full-lifecycle claim rely on the nine-step scenario alone without the complex-project fixture? | §15.17.1 — must be **no**; phase acceptance requires the Complex Project Preservation journey and its output-verification policy. |

---

## 17. Unresolved decisions

| # | Decision | Default until resolved | Blocks |
|---|---|---|---|
| U1 | Is `track.clip_ids` order semantic? | Treat as ordered; conflict on incompatible reorder | C1, C4 |
| U2 | May one Track belong to multiple Sequences? | Reject multi-parent with `TrackMultiParent` | C4, validator |
| U3 | Can `Project.clips` hold unplaced items? | Require exactly one track | I4 |
| U4 | Is track pairing symmetric? | Do not enforce symmetry | C4 |
| U5 | Do caption words have stable IDs? (Mask points have optional IDs; migration assigns them.) | Caption words assumed unstable; migrate through DAG lineage | Identity |
| U6 | Signing default on or opt-in? | Opt-in; unsigned is `Unsigned`/`IntegrityVerified`, never a failure | C10 |
| U7 | Encryption default and key-loss recovery | Off; document | C10 |
| U8 | Are unrelated histories supported? | Refuse with `UnrelatedHistories` | C5, I13 |
| U9 | Is revert restricted to ancestors of HEAD? | Yes | C6, I18 |
| U10 | Root commit revert policy | Refuse with `CannotRevertRoot` | C6 |
| U11 | Editor-supported frame-rate allowlist | VCS and the project format accept **any** mathematically exact rational rate. Playback, conform and export each declare their own supported allowlist. A representable but unsupported operational rate returns `UnsupportedRate`; the project is never silently converted to another rate. | C3 |
| U12 | Chunk granularity | Per entity (clip/track/sequence) | Scale |
| U13 | Exact semantics of `clip.keyframe_ids` (individual keyframes vs tracks; string vs object shape) | Treat as opaque legacy projection; never authoritative; preserve verbatim | §7.5, coverage |
| U14 | Which identity migration strategy ships: DAG lineage or legacy boundary? | DAG lineage primary; legacy boundary per-subsystem fallback, recorded in `identity_policy` | §6.3, I5 |
| U15 | Where is the trusted pin stored: OS keychain vs external policy file? | OS keychain entry outside the repository; user confirmation on import | §11.3 |
| U16 | Canonical compression for newly written snapshots | `gzip` until measured; identity is compression-independent | §10.2 |
| U17 | Are any `Project.ui` fields versioned? | Only `ui.markIn` / `ui.markOut`; all other `ui.*` transient, `ui.projectId` derived (VERIFIED, §2.4) | §9.2, §7.6, coverage |
| U18 | Is criss-cross merge supported? | No. Unique maximal common ancestor required; `|MCAs| > 1` → `AmbiguousMergeBase`. Enabled only when a recursive merge-base implementation has executable acceptance tests (§9.6) | §9.6, C5, P0 |
| U19 | Where do HEAD and branch refs live authoritatively? | `refs.json` (one file, one rename, monotonic generation). `HEAD` and `refs/heads/*` are rebuildable projections only | §10.1, §10.6, P0-1 |
| U20 | How long does a `Conflict` or `RecoveryRequired` transaction keep its staging data? | Until an explicit user resolve/abandon or successful recovery. Neither status is a cleanup-triggering terminal state; GC skips both | §10.8, §15.8 |
| U21 | Can rollback reuse an earlier refs generation? | No. Rollback publishes a `CompensatingRollback` manifest at the next generation and links the original transaction; generations never decrease or repeat | §10.6, §10.8, §15.8 |
| U22 | Is the native in-memory project authoritative during an operation? | No. It is derived, built off to the side, installed by one atomic swap only after the working file is durable, and rebuilt from disk on restart | §10.8, §15.8 |
| U23 | Are branch names globally unique and case-sensitive? | Yes within one repository; exact-match uniqueness; `HEAD` and whitespace-only names rejected; branch IDs remain the stable key | §10.1.1, P1 |
| U24 | How long is a removed safety ref retained? | The target object stays a root until the explicit retention window (default 30 days) plus grace expires; a pinned safety ref never expires automatically | §10.1.1, §10.9, I8 |
| U25 | Is the render-dependency manifest mandatory for new commits? | Yes from P4 onward. Pre-P4 and legacy snapshots open as `Degraded` with `RenderDependencyManifestMissing` when reproducibility is claimed | §C7, §10.10, P4 |
| U26 | Which files are exempt from the 400-line rule? | Generated, minified, binary, lock and vendor files only. Exemptions are declared in CI configuration with a reason; a handwritten file is never exempt | §20.2 |

---

## 18. Residual risks

1. A user with full local control can decrypt their own project when encryption is enabled.
2. Reverse engineering is cost-raised, not prevented.
3. Criss-cross merge bases are refused (`AmbiguousMergeBase`), not resolved, until a recursive merge-base implementation passes acceptance tests. `dag.rs:154-190` must not author merges.
4. Mask, matte and caption merge remain heuristic in shape; typed `MaskPoint` identity improves masks, but caption words still conflict rather than guess.
5. Nested sequences are unsupported until the editor model has the entity.
6. Determinism holds for content, not for commit IDs across runs.
7. Windows durability is weaker than POSIX; this is surfaced, not hidden.
8. Rollback detection is weak without an external anchor.
9. Unknown JSON keys can only be merged at key granularity until schema coverage grows.
10. Large-project performance targets are unproven until P5 measures them.
11. DAG identity lineage can remain ambiguous for heavily edited or reordered legacy collections. The migration reports these and may demote a subsystem to the explicit legacy boundary; it never guesses.
12. `Project.effects`, `Project.keyframes` and `Project.markers` are legacy/empty in current writers. Ownership is declared, but their real runtime semantics may only be settled by §16 checks 17 and 18.
13. `clip.keyframe_ids` remains opaque until U13; cross-implementation parity cannot be claimed for it.
14. An unsigned repository has integrity but not authenticity. That is a product state, not a defect, and must not block normal operation.
15. Duplicate keyframe timestamps are legal legacy state and are order-sensitive. Merges refuse rather than deduplicate; a future normalising writer must migrate them explicitly.
16. Staging copies double peak disk use for very large projects during a state-changing operation, and a crashed transaction holds that space until a maintenance pass runs. A `Conflict` transaction holds it until user action by design.
17. In-place re-encode of a canonical object is a narrow, lock-held operation with a small crash window; it is supported but not the normal path.
18. `refs.json` is a format change from v1. Until every writer uses it, v1-style direct ref writes can disagree with the manifest; v2 readers ignore the projections and the migrator rewrites the manifest once.
19. Projection files are intentionally allowed to be stale. Tooling that reads `HEAD` or `refs/heads/*` without reading `refs.json` will see stale values after a crash and must not be trusted.
20. Rollback consumes a new refs generation and leaves a compensation record permanently. The generation sequence grows and never shrinks; this is deliberate auditability, not a leak.
21. Rebuilding the native store from disk on restart costs startup time proportional to project size. That cost is preferred over ever treating the store as authority.
22. Same-process failure recovery adds an explicit blocking state. A defect in its retry classification can leave the repository in `RecoveryRequired` until restart; this is safe but temporarily unavailable, and is exercised by §15.12.
23. Render-dependency pinning cannot guarantee byte-identical output across GPU drivers or future hardware even with the same ABI. The claim is limited to the declared renderer determinism; this must be stated in the export result.
24. External (non-embedded) render dependencies can disappear after the commit is written. `ImplementationUnavailable` is detected at open/export, not prevented.
25. The 400-line limit can be satisfied superficially by fragmenting cohesive code. Review must enforce responsibility boundaries, not only line counts.
26. Concurrent commands inside one process depend on a serialisation discipline that is not yet implemented; until P0-3 and its tests pass, multi-command concurrency must not be claimed.
27. This document is large. Splitting chapters into linked domain documents is permitted editorially, but creates a risk of divergence; any split must preserve a single authority per rule and be linked from here.

---

## 19. Appendices

### A. Code anchor index

| Anchor | Meaning |
|---|---|
| `merge.rs:79-80` | Merge seeded from ours |
| `merge.rs:226-228` | Added clip not added to `clip_ids` |
| `merge.rs:313-362` | Only four clip fields merged |
| `merge.rs:386`, `421`, `555` | Silent defaults |
| `merge.rs:545-556` | Keyframe conflict mislabeled |
| `merge.rs:568-582` | Media/marker union only |
| `operations.rs:341-342` | No-LCA fallback to ours |
| `operations.rs:377-390` | Partial resolution still commits |
| `operations.rs:402-463` | Merge without transaction |
| `operations.rs:466-516` | Cherry-pick argument order; error on conflict |
| `operations.rs:519-566` | Revert argument order; no ancestry check |
| `operations.rs:149-158` | Ref updated before transaction commit |
| `transaction.rs:192-198` | Rollback-only recovery |
| `transaction.rs:57-60` | Transaction field names |
| `maintenance.rs:288-292` | GC reads wrong transaction keys |
| `objects.rs:79` | Hardcoded snapshot schema |
| `objects.rs:122-168` | Commit payload and ID |
| `repository.rs:135-139` | Unvalidated object paths |
| `repository.rs:158-163` | No read verification |
| `repository.rs:171` | Pretty commit write |
| `repository.rs:272-279` | Dual ref write |
| `canonical.rs:46-64` | Arrays not canonicalised |
| `lib.rs:74-93` | First-parent-only history |
| `time.rs:149-165` | Unchecked tick casts |
| `state/core.rs:346-380` | Repo dir from project parent |
| `asset_store.rs:17,54,92-112` | Absolute asset paths |
| `model.rs:116` | `clip.track_id` required |
| `model.rs:250,266` | Membership arrays |
| `model.rs:827` | Absolute `native_path` |
| `keyframes.rs:52-83` | Keyframe identity and order; `KeyframeTrack` has no id |
| `model.rs:739-786` | `UploadedFile` (`folder_id`) and flat `ProjectFolder` |
| `model.rs:858-868` | `GlobalGradingState` |
| `model.rs:887-932` | Full `Project` field set, including legacy collections |
| `engine-core/types.ts:508-517` | `MaskPoint` optional id and Bezier handles |
| `media-toolbar.tsx:36-40` | Volume is percent 0–200, unity 100 |
| `transform-tools.ts:32,91-97` | Volume percent; `transform.opacity` canonical |
| `audio-tools.ts:307-325` | Fades are clip-local and bounded by clip duration |
| `keyframe-engine.ts:34-37` | Keyframe time is clip-local milliseconds |
| `commands.ts:224` | `playbackRate` clamp 0.1–4 |
| `project-tools.ts:137` | `effectIds` object-shape mismatch |
| `reducer.ts:1101-1107` | `details.transition` is cleanup-only residue |
| `reduce.rs:624-662` | Native uploads/folders writes and `folder_id` |
| `time.rs:105-126` | `FrameRate { num, den }` |
| `render-graph.ts:303` | Legacy `Project.assets` still read at runtime |

### B. Proposed Rust API surface

```rust
pub trait SubsystemAdapter: Send + Sync {
    fn id(&self) -> SubsystemId;
    fn capabilities(&self) -> CapabilitySet;      // explicit, not inferred from method bodies
    fn schema(&self) -> &'static [PropertySchema];

    fn read(&self, p: &Project)
        -> Result<SubsystemState, AdapterError>;

    fn diff(&self, base: &SubsystemState, target: &SubsystemState)
        -> Result<Vec<Change>, AdapterError>;

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState)
        -> Result<MergeOutcome, AdapterError>;

    /// Computes intended mutations without applying them.
    fn plan_restore(&self, p: &Project, s: &SubsystemState)
        -> Result<RestorePlan, AdapterError>;

    /// Materialises normalized state into a candidate project.
    /// Never mutates the active project.
    fn write(&self, candidate: &mut Project, s: &SubsystemState)
        -> Result<(), AdapterError>;

    fn validate(&self, p: &Project)
        -> Result<Vec<Violation>, AdapterError>;

    fn dependencies(&self, p: &Project)
        -> Result<Vec<Dependency>, AdapterError>;
}
```

**Capability composition (no reflection):**

```rust
bitflags::bitflags! {
    pub struct CapabilitySet: u32 {
        const READ         = 1 << 0;
        const DIFF         = 1 << 1;
        const MERGE        = 1 << 2;
        const RESTORE_PLAN = 1 << 3;
        const WRITE        = 1 << 4;
        const VALIDATE     = 1 << 5;
        const DEPENDENCIES = 1 << 6;
    }
}

pub enum CapabilityTier {
    Full,        // READ | DIFF | MERGE | RESTORE_PLAN | WRITE | VALIDATE | DEPENDENCIES
    Mergeable,   // READ | DIFF | MERGE | VALIDATE
    RestoreOnly, // READ | DIFF | RESTORE_PLAN | WRITE | VALIDATE | DEPENDENCIES
    ReadOnly,    // READ | VALIDATE
}
```

- `RestoreOnly` is for **write-capable but non-mergeable** subsystems: legacy or opaque collections that can be read, diffed, restored and written, but cannot produce a semantic three-way merge. One-sided changes still apply through `plan_restore`; a both-sided change becomes an `UnsupportedSubsystem` conflict, never a silent ours. Branch switch and restore work normally.
- `Mergeable` is read/merge without a write path; `ReadOnly` supports neither write nor merge. A subsystem must not be registered as `Full` if its merge implementation only returns `UnsupportedSubsystem` for every collection.

- `CapabilityTier` is a pure function of `CapabilitySet`.
- The registry validates at startup: every schema path has exactly one owner; every declared capability has a real implementation; no adapter returns an `Unsupported` sentinel to signal a missing capability.
- Unsupported subsystems are not registered for that capability. They are surfaced to the presentation layer as unsupported, not silently handled.
- Compile-time marker traits may be used for generic code, but the registry's explicit set is the runtime authority.
- Adapters are registered statically; no downcasting.

**Merge outcome:**

```rust
pub enum MergeOutcome {
    Merged(SubsystemState),
    Conflicted { state: SubsystemState, conflicts: Vec<MergeConflict> },
}
```

`MergeOutcome` never means "keep ours". An unresolved field is a conflict.

**Write versus restore:**

- `write` materialises a normalized state into a candidate project.
- `plan_restore` computes the intended mutation set (`EntityAdded`, `EntityRemoved`, `FieldChanged` with before/after) without touching the project.
- The engine applies a `RestorePlan` through the same candidate pipeline; restore is not a privileged write path.

**Candidate-project rule (mandatory):**

```
candidate = active_project.clone()
for adapter in affected_adapters:
    adapter.write(&mut candidate, &state)?
validate_whole_project(&candidate)?
hash = canonical_hash(&candidate)?
single commit / swap
```

If any adapter or validation fails, the candidate is discarded and the active project is untouched. No adapter may leave the active project partially modified.

**`AdapterError` is typed**, at minimum:

`MalformedProject`, `UnsupportedSchema`, `InvalidReference`, `UnknownTimebase`, `TemporalOverflow`, `InexactConversion`, `InvariantViolation`, `Internal`. A `Result` is never collapsed into an empty state or a silent default.

### C. Proposed Tauri command surface

Existing (`commands/vcs.rs`): current state, save, graph, list, compare, switch, create branch, restore, preview, historical export, combine, milestones, rollback, recovery. P4/P6 split this file into the `commands/vcs/` modules in §20.3; the existing path is not a licence to keep a monolithic command file.

Add:

```
octavius_vcs_cherry_pick
octavius_vcs_revert
octavius_vcs_resolve_merge
octavius_vcs_delete_branch
octavius_vcs_rename_branch
octavius_vcs_create_milestone
octavius_vcs_update_milestone
octavius_vcs_delete_milestone
octavius_vcs_recovery_status
octavius_vcs_package_project
octavius_vcs_verify_repository
octavius_vcs_list_dependencies
octavius_vcs_list_render_dependencies
```

### D. Error taxonomy

| Error | Meaning |
|---|---|
| `UnrelatedHistories` | No common ancestor |
| `AmbiguousMergeBase` | Multiple maximal ancestors |
| `UnresolvedConflicts` | Merge commit attempted with conflicts |
| `StaleResolution` | Resolution refers to a conflict that no longer exists |
| `UnknownConflict` | Resolution map names a conflict ID that does not exist in this merge |
| `DuplicateConflictResolution` | The resolution map contains the same conflict ID twice |
| `ResolutionKindMismatch` | The resolution variant is not legal for the conflict kind |
| `ResolutionInvalid` | The resolution payload leaves an invalid edge, order or value |
| `TemporalKindMismatch` | A `Duration` was used where a `Position` is required, or vice versa |
| `OutOfRange` | A numeric value violates its declared bounds |
| `InvalidEnumValue` | A value is not a member of the declared enum |
| `MalformedCurve` | Bézier/curve handle count or coordinates are invalid |
| `InvalidTransitionTopology` | Transition endpoints, placement, duration or cycle rule violated |
| `InvalidMaskGeometry` | Mask point count, identity or closure rule violated |
| `DuplicateOrderEntry` | One ordered input contains the same ID twice |
| `OrderInvariantViolation` | The merge result duplicates or loses a surviving ordered ID |
| `RefsManifestCorrupt` | `refs.json` is missing, unparseable or internally inconsistent |
| `RefUpdateOutsideTransaction` | A ref change was attempted outside the manifest transaction |
| `BranchNameExists` | Branch create/rename collided with an existing name |
| `InvalidBranchName` | Branch name is empty, `HEAD`, or contains prohibited characters |
| `BranchNotFound` | Named branch does not exist |
| `CannotDeleteCurrentBranch` | The current branch cannot be deleted |
| `MilestoneNotFound` | Named milestone does not exist |
| `NoHeadCommit` | Operation requires a commit but HEAD is unborn |
| `RecoveryRequired` | A post-publication failure is unresolved; state-changing commands are blocked |
| `RenderDependencyManifestMissing` | Reproducibility was claimed but the commit has no render manifest |
| `VersionMismatch` | A render dependency exists but its version/ABI is not the pinned one |
| `ImplementationUnavailable` | The pinned historical implementation is no longer available |
| `TemporalOverflow` | Temporal arithmetic overflowed while preserving kind/domain |
| `IntegrityViolation` | Hash, id or relationship invalid |
| `UnsupportedRepositoryFeature` | Reader too old |
| `ChecksumMismatch` | Dependency bytes wrong |
| `MissingDependency` | Degraded, not corrupt |
| `TimeOverflow` | Tick conversion overflow |
| `InexactRate` | Rate not representable in ticks |
| `LegacyAmbiguousRate` | `fps` has no exact rational and `timebase` was never persisted |
| `UnsupportedRate` | Exact rate is not supported by the requested renderer/exporter |
| `PathEscape` | Path outside the repository after component-aware containment |
| `BoundedInputExceeded` | Compressed, decompressed, ratio, depth or element cap |
| `RecoveryConflict` | Cannot decide forward/backward |
| `LegacyIdentityAmbiguous` | Multiple candidate parent identities; migration refuses to guess |
| `IdentityLineageConflict` | Merge parents assigned different identities to the same item |
| `LegacyBoundaryMergeUnsupported` | Merge crosses a declared legacy identity boundary |
| `WorkingTreeDirty` | Branch switch or restore requires a clean working project |
| `RepositoryLocked` | OS-level lock is held by another process |
| `UntrustedKey` | Signature is valid but the key has no trust anchor |
| `SignatureInvalid` | Signature bytes do not verify |
| `RollbackSuspected` | Counter or external anchor indicates an older state |

### E. Glossary

- **Canonical bytes** — deterministic serialization used for hashing.
- **Coverage** — registered paths over total observed paths.
- **Degraded** — valid project with missing external dependencies.
- **Fail-closed** — refuse to proceed rather than choose silently.
- **Projection** — derived legacy field.
- **Totality** — every field examined by merge.

### F. Migration runbook (v1 → v2)

1. Acquire the OS repository lock.
2. Back up `.octavius-vcs` to `.octavius-vcs.bak-<timestamp>`.
3. Read all commits and snapshots; build the full commit DAG in deterministic topological order.
4. Run identity lineage (§6.3):
   - assign root identities with deterministic UUIDv5;
   - propagate through children;
   - reconcile merge parents;
   - write `migrations/identity/<commit_id>.json` sidecars;
   - record every ambiguity and lineage conflict.
5. Select and record `identity_policy` (`dag_lineage_v2` or `legacy_boundary_v2`). A fallback is explicit, never silent.
6. Derive `sequence.timebase` where exact; mark `LegacyAmbiguousRate` otherwise. Do not invent a rational.
7. Compute v2 commit payloads; write canonical commit bytes. Legacy commits carry `render_manifest_id = null` unless a reproducible render manifest can be derived without guessing; `null` is recorded as `RenderDependencyManifestMissing` on later reproducibility claims.
8. Recompute snapshot IDs over **uncompressed canonical project bytes**; write envelope v2. Never hash the compressed file and call it the snapshot ID.
9. Write `metadata/commit-index`.
10. Rewrite branch refs, milestones, safety refs and reflogs to v2 IDs in one manifest transaction.
11. Write `repository.json` with `repo_schema: 2`, `identity_policy`, and the identity ledger hash.
12. Write `migrations/schema/v1_to_v2.json` and `migrations/identity/v2.json`.
13. Verify every ref resolves, every snapshot content hash matches, every envelope verifies, and every identity sidecar is accounted for.
14. Release the lock.
15. If any step fails: restore the backup, report, and do not leave a partially upgraded repository.

### G. Change summary v3.0 → v3.1

This appendix records the targeted correction pass. No source was modified. The architecture, contracts, phases and invariants are preserved; only the defects below changed.

| # | Correction | Sections | Classification |
|---|---|---|---|
| 1 | Set merge now uses the base-relative presence truth table; removal vs unchanged deletes; removal vs modification conflicts; both-deleted is explicit | §5.5, §7.4, §C5, §15.6 | PROPOSED algorithm, VERIFIED defect |
| 2 | Historical identity migration is DAG-aware lineage with deterministic UUIDv5 and sidecars; ambiguous lineage is reported; explicit legacy boundary is the fallback | §6.3, §6.4, §15.4, U14 | PROPOSED; model absence VERIFIED |
| 3 | Snapshot content identity is the hash of uncompressed canonical bytes; the storage envelope is separate; `created_at` removed; verification order and compression variants defined | §10.2, §10.3, §15.7 | PROPOSED; v1 ambiguity VERIFIED |
| 4 | I17 now defines branch/HEAD/working/in-memory/dirty/journal consistency and permits a dirty project to differ from HEAD | §10.8, §13 I17, §15.8 | PROPOSED |
| 5 | P0 ships `manifest-lite`; no phase depends on later infrastructure; every phase emits a coverage report | §14.0, §14 P0–P3 | PROPOSED |
| 6 | Full Project subsystem coverage: `effects`, `assets`, `keyframes`, `markers`, `uploads`, `folders`, `fonts`, `global_grading`, `clip.details.transition`; dedicated library adapter | §2.2, §2.4, §8.2, §9.2, §14 P3 | VERIFIED fields, PROPOSED ownership |
| 7 | `KeyframeTrack` identity is `(clip_id, canonical_property_path)`; `effect_ids` is a projection; `keyframe_ids` is opaque legacy | §C4, §7.5, §7.6, U13 | VERIFIED model absence; PROPOSED identity |
| 8 | Property semantics corrected: volume percent 0–200; fade clip-local; keyframe time clip-local; typed `MaskPoint`; real effect-control schema; shared rational `Sequence.timebase` | §C3, §5.12, §8.2, §9.2 | VERIFIED units; PROPOSED schema |
| 9 | Security: six verification statuses, explicit trust pinning, component-aware containment, dual size caps, safe depth enforcement, OS lock authority | §10.7, §11.1–§11.4, §13 I12 | PROPOSED; current gaps VERIFIED |
| 10 | Adapter API returns typed `Result`s; explicit `CapabilitySet`; `plan_restore` vs `write`; candidate-project validation | Appendix B | PROPOSED |

**Compatibility note:** v3.1 changes the meaning of a merge result, the identity of migrated entities, and the snapshot envelope. A repository migrated by a v3.0 prototype must be treated as experimental and re-migrated; v3.0 was never an implementation baseline.

### G.1 Targeted correction passes (v3.1 final)

Applied after the v3.1 review. No source was modified. Scope was restricted to the four P0/P1 corrections plus two recorded verifications.

| # | Correction | Sections | Classification |
|---|---|---|---|
| 1 | Merge accumulates instead of returning on first conflict: `MembershipMergeResult { entities, order, conflicts }`, `EntityMergeResult { entity, conflicts }`, deterministic unique conflict IDs with `occurrence`, conflicted paths absent from partial state, `ModifiedDeleted` entity absent | §7.4, §9.4, §9.5, §C5, P0-1 gate, §15.6 | PROPOSED algorithm; defect VERIFIED in current `merge.rs` |
| 2 | `new_content` identity seed includes `introducing_commit_id` and a deterministic `disambiguator`; inherited entities keep `parent_lineage` IDs; branch-independence test added | §6.3, §6.4, §6.5, §15.4, P1 gate | PROPOSED; collision VERIFIED in the previous seed |
| 3 | `temporal_ordered` is a stable sort by `time` only; equal-time order is semantic and hashed. `(time, id)` retracted | §C1, §5.12, §9.2, §15.10, §16 Q24 | **VERIFIED** evaluator is order-sensitive |
| 4 | Transaction record carries `target_project_staging_ref`, `target_project_hash` and `working_temp_ref`; staging rules, step 7/7b and recovery rules defined | §10.8, §15.8, P0-3 gate | PROPOSED |
| 5 | `Project.ui` is not uniformly transient: `ui.markIn` / `ui.markOut` are persisted and versioned; all other `ui.*` transient; `ui.projectId` derived | §2.4, §9.2, §7.6, §15.9, U17 | **VERIFIED** |
| 6 | Criss-cross merges explicitly disabled; unique maximal common ancestor required; `|MCAs| > 1` → `AmbiguousMergeBase`; `dag.rs:154-190` declared non-conforming; enablement prerequisites listed | §9.6, §4 C5, U18, §18 risk 3 | **VERIFIED** heuristic; PROPOSED policy |
| 7 | `CapabilityTier::RestoreOnly` added for write-capable but non-mergeable subsystems | §C5 / Appendix B | PROPOSED |
| 8 | Compression canonical-representation rules: `canonical_compression` affects new writes only; alternative codecs are non-authoritative cache entries; in-place re-encode only under exclusive lock with temp+rename+manifest update | §10.2, §15.7 | PROPOSED |
| 9 | Typed `Resolution` enum for structural and membership conflicts; kind must match conflict kind | §9.5 | PROPOSED |
| 10 | Runtime checklist, unresolved decisions, residual risks and phase gates updated to match the above | §16–§18, P0-1/P0-3/P1 | PROPOSED |
| 11 | HEAD and all branch refs move to one authoritative `refs.json` manifest, replaced by a single rename with a monotonic generation; `HEAD`/`refs/heads/*` become rebuildable projections | §10.1, §10.6, §10.8, §15.3, U19 | PROPOSED; v1 multi-file write VERIFIED |
| 12 | Exhaustive legal resolution per `ConflictKind`; added `ReferenceResolution`; `OrderAmbiguous` and `DanglingReference` handled; `AmbiguousBase` declared non-resolvable and aborts the merge | §9.4, §9.5 | PROPOSED |
| 13 | Unique maximal common ancestor detection and `AmbiguousMergeBase` / `UnrelatedHistories` refusal moved into the P0-1 work list; P1 only hardens it | §9.6, P0-1, P1 | PROPOSED; consistency fix |
| 14 | `tmp/txn/` added to the target layout; `Conflict` transactions retain staging until explicit resolve/abandon | §10.1, §10.8, §10.9, §15.8, U20 | PROPOSED |
| 15 | Rollback is a `CompensatingRollback` transaction at a new generation; original record preserved and linked; no generation is reused or decreased | §10.6, §10.8, §15.8, U21 | PROPOSED; monotonicity defect VERIFIED |
| 16 | Native-store swap boundary: candidate built/validated off to the side, installed by one atomic swap after the file rename is durable, rebuilt from disk on restart | §10.8, I17, §15.8, U22 | PROPOSED |
| 17 | Temporal semantics use `TemporalKind { Position, Duration, SampleIndex }` × `TimeDomain` × `Unit`; durations and positions are incompatible; mismatch is `TemporalKindMismatch`; per-field declarations and migration mapping added | §5.4, §C3, §5.1, §5.12, I14, §15.10.1 | PROPOSED; type gap VERIFIED |
| 18 | Normative ordered-sequence merge algorithm: classification, deletions, reorder constraints, cycle detection, anchor resolution, same-anchor insertion order, per-addition `OrderAmbiguous`, output invariant and fast paths | §7.3.1, §7.4, §15.13 | PROPOSED |
| 19 | `merge_tree` pseudocode filters the order vector after `unwrap_or(&[])`; filtering the `Option` is explicitly retracted as a defect | §7.4, R30 | PROPOSED; pseudocode defect VERIFIED |
| 20 | Same-process failure after the publication boundary resolves to `Complete`, `Compensate` or `RecoveryRequired`; `RecoveryRequired` blocks state-changing commands and is a first-class persisted state | §10.8, §15.12, I7, I17 | PROPOSED |
| 21 | Complete reference inventory: `refs.json` is the only authority for HEAD, branches, milestones and safety refs; projections are derived; signature coverage, generation and GC rules per class; reflog and commit index are not roots | §10.1, §10.1.1, §C9, I8, §15.14 | PROPOSED |
| 22 | Branch create/rename/delete and milestone create/update/delete allocated to P1 persistence and P4 command exposure, with explicit failure codes and no projection writes | §10.1.1, P1, P4, §15.14 | PROPOSED; lifecycle gaps VERIFIED (D30) |
| 23 | Frame-rate support reconciled: VCS/project accept any exact rational; playback/conform/export declare separate allowlists; unsupported operational rate is `UnsupportedRate`; no silent conversion | §C3, U11 | PROPOSED; contradiction corrected |
| 24 | Render-dependency manifest pins fonts, LUTs, effect/transition implementations, plugins and runtime ABI; embedded/external/built-in transport; missing historical implementation is reported, never substituted | §C7, §10.10, §15.17, P4 | PROPOSED |
| 25 | Migration edge cases made explicit for single-point masks, first/last/adjacent points, identical points, reorder+geometry, duplicate caption words, empty collections and interrupted migration; no false history | §15.4, §15.16, §6.3 | PROPOSED; ambiguity risk retained |
| 26 | Expanded test plan: resolution matrix, same-process recovery, ordered sequences, reference lifecycle, GC safety, migration interruption, dependency portability, concurrency/platform, presentation/API, performance/fuzz | §15.11–§15.20, §13.3 | PROPOSED |
| 27 | Controlled §20 addendum: 400-line file limit (warn 320), module/API/schema/test layout, T0–T4 tiers, test rules, traceability matrix, benchmark methodology and per-phase evidence | §20, §0.4, §16, P0-3/P1/P4/P7 | PROPOSED |
| 28 | Ordered-sequence complexity contradiction: all-pairs graph (`E = n(n-1)/2`) contradicted the 5,000-element bounded-time test | §7.3.1 (R35), §15.20, §20.10 | PROPOSED algorithm; contradiction VERIFIED, now corrected to adjacent edges |
| 29 | Synthetic ordering provenance had no representation | §7.3.1 (R36), §C2 (`order_decisions_id`), §15.14.1, §20.10 | PROPOSED; representation gap VERIFIED, now corrected |
| 30 | 400-line limit had no counting rule | §20.2 (R37), §20.10 | PROPOSED; ambiguity VERIFIED, now corrected |
| 31 | Folder terminology implied a hierarchy that the model does not have | §8.2 (R38), §9.2, §7.3.1, P3, §15.17.1, §20.10 | **VERIFIED** `ProjectFolder` is `{ id, name, created_at }`, no `parent_id` |
| 32 | No whole-project lifecycle fixture | §15.17.1 (R39), §15.2, §20.6, §20.10 | PROPOSED; coverage gap VERIFIED |
| 33 | Cycle handling: Kahn-left nodes were called "on or reachable from a cycle" but only cycle members were omitted, and Step 7 admitted only those — downstream nodes could be emitted before their unresolved predecessor | §7.3.1 (R40), §15.13, §20.11 | PROPOSED; contradiction VERIFIED, now closed by SCC + blocked set |
| 34 | `O(n log n + a log a)` was asserted without an indexing strategy for anchors, transitive additions or nested-pair comparison | §7.3.1 Step 4 (R41), §15.20 adversarial patterns, §20.11 | PROPOSED; gap VERIFIED, now specified as a one-pass strategy |
| 35 | `OrderDecision` canonical sort key `(collection, anchor_prev, anchor_next)` was not unique, yet the record is content-addressed and part of commit identity | §7.3.1 (R42), §15.14.1, §20.11 | PROPOSED; non-uniqueness VERIFIED, now a total key |
| 36 | `TransactionRecord` mixed immutable intent with mutable `status`/`compensated_by_txn_id`, contradicting the append-only event-fold design in the same section | §10.8 (R43), §10.1.1, §15.12, §20.11 | PROPOSED; contradiction VERIFIED, now split into intent / events / derived view |
| 37 | §15.13 did not separate cycle members, downstream-blocked nodes and independent nodes | §15.13 (R44), §20.6, §20.11 | PROPOSED; coverage gap VERIFIED, now closed |
| 38 | Complex-project fixture allowed either a clean merge or a conflict per subsystem, so unnecessary conflicts would pass | §15.17.0 (R45), §20.6, §20.11 | PROPOSED; ambiguity VERIFIED, now prescribed per subsystem |
| 39 | Contents list linked §20 as v1.0 while document control said v1.1 | §0, §20.11 (R46) | Editorial; inconsistency VERIFIED, now v1.2 everywhere |

**Freeze statement:** after this appendix and the §20 addendum, the document is the implementation contract. Further architecture changes require implementation evidence of a genuine contradiction, not a style preference. The addendum may tighten engineering rules without reopening the architecture; it may not silently relax a contract, invariant or gate.

---

## 20. Implementation Quality and Verification Addendum — v1.2

### 20.1 Status and scope

This addendum is a **controlled implementation-quality contract**, not an architecture revision. It does not reopen the frozen v3.1 design. It adds the missing engineering rules that make the design executable:

1. file-size and module-responsibility limits;
2. required Rust, Tauri, schema and test layout;
3. the five-tier test execution strategy;
4. test-case ownership and traceability;
5. the P0 corrections already integrated above (temporal kind, ordered-sequence merge, same-process recovery);
6. expanded operation, migration, concurrency, portability and security test families;
7. performance benchmark methodology;
8. mandatory per-phase evidence.

**The central distinction is unchanged: an approved design is not a working VCS, and a working VCS is not a production-ready VCS.** Completing P0–P3 makes core operations safer and the repository format dependable; it does not prove portability, scale, application integration or production acceptance. See §1.4 and §20.9.

Where this addendum and an earlier section disagree on an engineering rule, this addendum is normative. Where it appears to change the architecture, the architecture wins and the addendum is defective.

### 20.2 File size and module responsibility

| Rule | Requirement |
|---|---|
| Maximum size | **400 physical lines** per maintained handwritten file |
| Warning threshold | **320 lines**; the file is reviewed for a domain split before it grows further |
| Enforcement | Automated CI check; **> 400 fails the build**. The check runs on source and test files |
| Test files | Same 400-line limit; split by behaviour family, not by arbitrary line ranges |
| API files | Request, response and error types live separately from command implementation |
| Schema files | Property definitions and validation rules have one declared owner; no duplicate registry |
| Module responsibility | Exactly one cohesive responsibility per module; the module name states it |
| File splitting | Split by domain responsibility (presence, ordering, resolution, storage, recovery), never by line count alone |
| Shared utilities | Only genuinely shared functionality belongs in a common module; a helper used once stays local |
| Generated files | Generated, minified, binary, lock and vendor files are exempt and are never hand-edited |
| Exemptions | Declared in CI configuration with a reason; handwritten production or test code is never exempt |
| Line counting | **Physical lines**, counted as below |

**Counting rule (normative).** Two agents must measure the same file the same way.

- The count is the number of newline-terminated lines, plus one if the final byte is not a newline (a file with no trailing newline still counts its final line).
- A line counts regardless of content: blank lines, comment-only lines and doc-comment lines all count.
- `CRLF` and `LF` are equivalent; the checker normalises them before counting.
- Macro-expanded code exists only in the compiler's view: it does not add lines to the checked file, but it also does not exempt the handwritten file that invoked the macro. A 401-line handwritten file that uses a macro is 401 lines.
- The checker scans every maintained handwritten production and test file. The scan list is derived from the workspace, not from a hand-maintained list that can drift.
- The checker reports the count per file; at >320 it warns and names the file; at >400 it fails the build and names the file and the count.
- Exemptions are declared in the CI configuration, with a reason, and are limited to generated, minified, binary, lock and vendor files. An exemption without a reason is a failure.

This is a maintainability rule, not a fragmentation target. A cohesive 250-line module is better than five 50-line files that split one concept. A 50-line file containing one trivial wrapper is not automatically compliant.

The specification follows the same principle editorially: chapters may be split into linked domain documents when they become unwieldy, but **no rule may live only in a summary**. The linked document is authoritative for its domain and is referenced from this file.

### 20.3 Required module, API, schema and test structure

The following trees are the required organisation. They are proposals about *layout*, not claims that these files exist today; an implementer may rename a leaf only if the responsibility and the separation remain.

```text
octavius-vcs/
└── src/
    ├── lib.rs
    ├── engine.rs
    ├── error.rs
    │
    ├── identity/
    │   ├── mod.rs
    │   ├── entity_id.rs
    │   └── content_id.rs
    │
    ├── merge/
    │   ├── mod.rs
    │   ├── presence.rs
    │   ├── entity.rs
    │   ├── ordering.rs
    │   ├── conflict.rs
    │   ├── resolution.rs
    │   └── merge_base.rs
    │
    ├── repository/
    │   ├── mod.rs
    │   ├── layout.rs
    │   ├── refs_manifest.rs
    │   ├── branches.rs
    │   └── reflog.rs
    │
    ├── storage/
    │   ├── mod.rs
    │   ├── objects.rs
    │   ├── snapshots.rs
    │   ├── commits.rs
    │   ├── compression.rs
    │   └── verification.rs
    │
    ├── transaction/
    │   ├── mod.rs
    │   ├── record.rs
    │   ├── execute.rs
    │   ├── recovery.rs
    │   └── rollback.rs
    │
    ├── relationships/
    │   ├── mod.rs
    │   ├── edges.rs
    │   ├── ordering.rs
    │   └── validation.rs
    │
    ├── schema/
    │   ├── mod.rs
    │   ├── property.rs
    │   ├── collections.rs
    │   ├── validation.rs
    │   └── manifest.rs
    │
    ├── migration/
    │   ├── mod.rs
    │   ├── identity.rs
    │   ├── schema.rs
    │   └── v1_to_v2.rs
    │
    └── maintenance/
        ├── mod.rs
        ├── gc.rs
        ├── leases.rs
        └── integrity.rs
```

```text
src-tauri/src/commands/
└── vcs/
    ├── mod.rs
    ├── history.rs
    ├── branches.rs
    ├── merge.rs
    ├── restore.rs
    ├── recovery.rs
    ├── maintenance.rs
    └── dependencies.rs
```

```text
octavius-vcs/
└── tests/
    ├── support/
    │   ├── builders.rs
    │   └── repository_fixture.rs
    │
    ├── merge/
    │   ├── presence_matrix.rs
    │   ├── entity_merge.rs
    │   ├── ordering.rs
    │   └── resolution.rs
    │
    ├── storage/
    │   ├── snapshot_identity.rs
    │   ├── object_integrity.rs
    │   └── refs_manifest.rs
    │
    ├── transaction/
    │   ├── commit.rs
    │   ├── recovery.rs
    │   └── rollback.rs
    │
    ├── migration/
    │   ├── schema_upgrade.rs
    │   └── identity_lineage.rs
    │
    └── performance/
        ├── merge_scale.rs
        └── repository_scale.rs
```

**Layer separation (mandatory):**

- **Domain:** VCS entities, invariants, typed IDs and conflict types. No I/O.
- **Application:** merge, restore, commit, branch and milestone orchestration.
- **Storage:** object persistence, repository layout, atomic writes, compression and verification.
- **Schema:** property definitions, versioning, collection kinds, migrations and validation descriptors.
- **API:** Tauri-facing request/response DTOs and error mapping only.
- **Presentation:** history graph, inspector descriptors and UI actions. Display only.
- **Tests:** unit, integration, fixtures and extended verification.

A Tauri command handler must not contain a merge algorithm, a repository write or a recovery decision. It validates transport input, invokes one domain/application operation and maps the typed result. A handler that needs a new repository rule is a layer violation, even if it compiles.

### 20.4 Five-tier test execution strategy

| Tier | Name | Scope | When it runs | Budget |
|---|---|---|---|---|
| **T0** | Immediate checks | Format, lint, compile for the affected crate/target | Before any deeper test, and on every save/commit | Seconds |
| **T1** | Focused unit tests | The affected module and directly dependent rules (presence, resolution validation, identity generation, manifest parsing) | After each relevant change | Seconds |
| **T2** | Subsystem integration | One subsystem end-to-end: merge, storage, transaction recovery, migration, dependency resolution | After a coherent task | Minutes |
| **T3** | Phase acceptance | The complete group required for P0-1, P0-2, P0-3, P1, and later phases | At each phase gate | Bounded, deterministic |
| **T4** | Extended verification | Long property runs, fuzz campaigns, large-project benchmarks, multi-process, full crash/restart | Scheduled and release gates | Hours, not on every change |

**Fast-path rule.** A change to the merge presence algorithm runs, in order: focused presence matrix (T1); directly affected conflict-accumulation tests (T1/T2); relationship-validation tests if membership projection changed (T2); the P0-1 acceptance group at the gate (T3); broader acceptance and extended verification when the phase is ready (T3/T4). It does not immediately run the desktop E2E suite and every benchmark.

**Illustrative focused commands** (the test targets are to be created; these are not claims they exist):

```text
cargo test -p octavius-vcs merge::presence
cargo test -p octavius-vcs merge::resolution
cargo test -p octavius-vcs --test merge_ordering
cargo test -p octavius-vcs --test transaction_recovery
cargo test -p octavius-vcs --test refs_manifest
```

**Tier rules:**

1. Every test belongs to exactly one tier. The tier is recorded beside the test or in the test target name.
2. A slow required test is moved to a slower tier, **never deleted or skipped**. Coverage is not reduced to make the fast tier faster.
3. T0 must fail before T1–T4 are trusted; a compiling but lint-failing change is not a candidate.
4. T3 is the only tier that can satisfy a phase gate. "A broad suite happened to pass" is not a gate.
5. T4 results are recorded with the toolchain, OS, fixture size and seed. A benchmark without

**T4 run rule (deterministic, off the editing loop).** T4 runs at phase gates and in scheduled CI/release verification, not on every small commit. It must be deterministic and reproducible: fixed seeds, fixtures and machine class are recorded with the run and it may not depend on developer-local state or on the order other tests ran. A T4 run may not be started silently during a focused change. that record is anecdotal.
6. The 500-clip / 40-conflict case is an accumulation and performance acceptance test (T3/T4), not the template for every small merge test.
7. Property-test iterations are bounded in T1/T2 and increased in T4; the seed is logged.
8. Failpoints are deterministic and named. Real process-kill tests remain in T3/T4; they are not replaced by failpoints.

### 20.5 Test-writing rules

- Each test verifies **one primary behaviour**; a secondary assertion must not be the only evidence for another invariant.
- Every failure message names the exact violated invariant (`I7`, `I14`, `OrderInvariantViolation`, …).
- Prefer small project builders (`single_clip`, `two_tracks`, `one_mask`) over loading enormous fixtures repeatedly.
- Use parameterised cases for exhaustive tables (presence, resolution, ordering) and report the failing row.
- Use deterministic IDs, timestamps, seeds and conflict ordering. A test that depends on wall-clock time or `HashMap` order is invalid.
- Do not start the desktop application for a unit test. Native domain tests run without Tauri.
- Do not repeat expensive setup when a subsystem-level fixture can be safely reused.
- Assert the negative case as strongly as the positive: an illegal resolution must be rejected for the stated reason, not merely fail somewhere.
- Every branch in the resolution implementation has at least one positive and one negative test.
- Every state-changing operation appears in the transaction/crash matrix, even if it shares a helper with another operation.

### 20.6 Traceability matrix and test ownership

Every requirement has an owner, a fixture and a tier. A requirement without a test is an open gap, not an accepted risk.

| Requirement | Primary fixtures | Tier | Gate |
|---|---|---|---|
| I1 coverage | `coverage_all_fields`, `unregistered_field` | T2/T3 | P0-1 |
| I2 delta accounting | `set_presence_matrix`, `merge_accumulation` | T1/T3 | P0-1 |
| I3 resolution completeness | `resolution_matrix`, `unresolved_39_of_40` | T1/T3 | P0-1 |
| I4 relationship closure | `branch_rename_vs_add`, `dangling_edge` | T2/T3 | P0-2 |
| I5 identity stability | `identity_lineage_insert`, `identity_lineage_merge`, `mask_identity_edges` | T2/T3 | P1 |
| I6 content determinism | `snapshot_identity_variants`, `two_process_hash` | T3 | P1 |
| I7 crash atomicity | `crash_matrix_all_ops`, `same_process_failure` | T3/T4 | P0-3 |
| I8 GC reachability | `gc_roots`, `gc_interrupted`, `safety_ref_retention` | T2/T3 | P1 |
| I9 read integrity | `corrupt_object`, `flip_byte` | T1/T2 | P1 |
| I10 bounded input | `bomb_gzip`, `deep_json_escaped` | T1/T2 | P1 |
| I11 namespace IDs | `traversal_ids`, `wrong_namespace` | T1/T2 | P1 |
| I12 verification status | `unsigned`, `unverifiable`, `signature_invalid`, `rollback_suspected` | T2/T3 | P1 |
| I13 merge base | `criss_cross`, `unrelated_histories` | T1/T2 | P0-1 |
| I14 temporal kind | `temporal_kind_mismatch`, `duration_as_position` | T1/T3 | P0-1/P1 |
| I15 ordered data | `ordered_sequence_matrix`, `keyframe_same_time` | T1/T3 | P0-1 |
| I16 dependency closure | `render_dependency_portable`, `clean_machine` | T2/T3 | P4 |
| I17 working state | `working_state_matrix`, `native_store_boundary`, `same_process_failure` | T3/T4 | P0-3 |
| I18 revert/cherry-pick | `revert_brightness`, `cherry_pick_audio` | T2/T3 | P4 |
| §7.3.1 ordering | `ordering_permutations`, `ordering_cycles`, `ordering_ambiguous`, `ordering_large` | T1/T3 | P0-1 |
| §9.5 resolution | every row of §15.11 | T1/T3 | P0-1 |
| §5.6 schema validation | every row of §15.6.1 | T1/T3 | P1/P3 |
| U11 frame rates | §15.6.2 | T2/T3 | P1/P4 |
| §10.1.1 refs | `refs_lifecycle`, `refs_malformed`, `refs_generation` | T2/T3 | P1 |
| §C7 rendering | `render_dependency_portable`, `effect_impl_missing` | T2/T3 | P4 |
| Platform durability | `windows_replace`, `posix_fsync`, `path_containment` | T3/T4 | P1/P7 |
| Concurrency | `two_instances`, `lock_race`, `read_during_write` | T3/T4 | P0-3/P7 |
| Presentation/API | `dto_contract`, `capability_gate`, `pagination` | T3 | P4/P6 |
| Performance | `save_scale`, `merge_scale`, `startup_memory`, `gc_scale` | T4 | P5/P7 |
| Fuzz | `fuzz_txn`, `fuzz_refs`, `fuzz_resolution`, `fuzz_package` | T4 | P7 |
| §7.3.1 provenance | `ordering_provenance`, `ordering_parent_order`, `order_decisions_id` | T1/T3 | P0-1 |
| §15.20 measurements | `ordering_5000_memory`, `save_scale`, `merge_scale` | T4 | P5/P7 |
| Folder model | `folders_are_flat`, `folder_id_membership` | T1/T2 | P3 |
| Complex Project Preservation | `complex_project_preservation`, `output_tolerance` | T3 | P0-2 / P3 |
| 400-line counting | `line_size_checker`, `macro_generated_lines` | T0 | Every phase |
| §7.3.1 cycle/blocked | `ordering_pure_cycle`, `ordering_cycle_downstream`, `ordering_cycle_independent`, `ordering_two_cycles`, `ordering_blocked_anchor` | T1/T3 | P0-1 |
| §7.3.1 anchor indexing | `ordering_adversarial_patterns` (clustered, alternating, head/tail, delete-interleaved, anchor chains) | T1/T4 | P0-1/P5 |
| Transaction intent/events/view | `txn_intent_immutable`, `txn_event_fold`, `txn_no_status_field` | T1/T3 | P0-3 |

**Rule:** the matrix is updated in the same change that adds or alters a requirement. T4 runs at phase gates and in scheduled CI/release verification only, and every T4 run is deterministic and reproducible (§20.4). A phase report lists any matrix row that is not yet covered, with the reason. An uncovered row is an explicit gap, never a silent pass.

### 20.7 Per-phase evidence and acceptance process

| Level | Required evidence |
|---|---|
| Every implementation task | Changed-file list, physical line counts (flag > 320, fail > 400), focused test commands and results, remaining gaps |
| Every subsystem | Module coverage report (fully/partially/opaque/unsupported), targeted unit and integration tests, no unowned persistent field |
| Every phase | Phase test matrix results, relevant crash/failpoint results, performance results where applicable, unresolved issues, updated traceability rows |
| Production acceptance | Independent audit, full required suites, Windows and POSIX results, scale report, residual-risk sign-off |

**No phase is complete because it compiles or because a broad suite passed.** Its own gate must pass, and the evidence must be reproducible by someone else from the recorded commands.

A phase report must state:

1. what was implemented and what was deliberately not;
2. which invariants and traceability rows are now covered;
3. which crash boundaries were exercised and with what failpoints;
4. which tests ran at which tier, and the exact commands;
5. line counts for new or modified files and any justified near-threshold file;
6. remaining gaps and the phase or risk item that owns each;
7. whether any claim is still PROPOSED rather than VERIFIED.

### 20.8 Performance benchmark methodology

Targets in §10.11 are acceptance thresholds, not measurements. Measurement follows this procedure:

- **Fixed reference machine** recorded by CPU model, core count, RAM, storage class, OS build and filesystem; results from another machine are labelled non-reference.
- **Warm-up** runs are discarded; the measured sample is at least 20 iterations for micro/operation benchmarks and 50 for short operations.
- Report **p50 and p95**, not a single best run. Also record min, max and standard deviation.
- **Fixtures** are the checked-in builders at 1, 50, 500 and 5,000 clips, plus large keyframe/mask/caption collections. The fixture hash and generator seed are recorded.
- **Merge**: measure a clean merge, a 40-conflict accumulation merge, and a reorder-heavy merge separately.
- **Restore/open/startup**: measure cold and warm cache separately; startup includes store rebuild from disk.
- **Save**: measure with unchanged media, changed media references and first save after import.
- **Memory**: record peak RSS during save, merge, restore and GC, including staging copies.
- **Dependency resolution**: measure worst-case missing-external resolution and a fully embedded package.
- **GC**: measure 10,000 commits and interrupted-GC recovery.
- **Regression policy**: a > 20% p95 regression against the previous accepted baseline blocks the phase unless the report explains and accepts it explicitly.
- **No target is claimed met without a recorded run.** "Should be fast" is not a result.

### 20.9 Production readiness is a separate gate

P0–P3 passing does not make the VCS production-ready. At minimum, the following remain outside their scope:

- dependency and rendering portability on a clean machine (§C7, P4);
- history scalability, GC at scale and performance proof (P5);
- application/API integration, capability-gated presentation and no fabricated metadata (P6);
- Windows/POSIX durability results, symlink/reparse-point behaviour and concurrency results;
- independent audit and residual-risk sign-off (P7).

The correct statement after P3 is: **core merge, relationship and crash-safety foundations pass their gates.** The correct statement after P7 is: **the audited scope is production-ready, with the recorded residual risks.** Neither statement may be inferred from the other.

### 20.10 The five pre-implementation clarifications (v1.1)

The final review found five specific defects and ambiguities. They are narrower than the earlier passes and do not reopen the architecture; v3.1 stays frozen and these are recorded as a controlled addendum correction.

| # | Defect | Resolution | Location |
|---|---|---|---|
| 1 | Step 3 built an all-pairs precedence graph (`E = n(n-1)/2`, ~12.5M edges at n=5,000), contradicting §15.13's bounded-time requirement | Constraints are adjacent pairs only (≤ `2(n-1)` edges); Kahn's algorithm with a deterministic priority queue; cycle detection on the sparse graph; target `O(n log n + a log a)`, `O(n + a)` storage. §15.20 now **requires** a measured peak-memory figure, graph size in nodes/edges and edge-count assertion | §7.3.1, §10.1.1 (GC rows), §15.13, §15.20, §16 Q37 |
| 2 | Synthetic ordering provenance was described but `MergeSequenceResult` had no field to hold it | `OrderedSequenceResult { order, conflicts, decisions, origin }` with `OrderDecision` and `OrderOrigin`; carried by `merge_tree`; serialised canonically to `objects/order-decisions/<sha256>.json`; referenced by `order_decisions_id` in the commit payload. Snapshot identity is unaffected (project-content-only). Parent-order asymmetry is documented and tested for reproducibility per orientation | §7.3.1, §7.4, §C2, §10.1, §15.14.1, §16 Q38, §20.6 |
| 3 | The 400-line limit had no counting rule | Blank and comment-only lines count; doc-comments count; macro-expanded code does not exempt the handwritten file; a final line without a newline counts; CRLF and LF are equivalent; the checker scans every maintained handwritten production and test file; exemptions are explicit, auditable and never apply to handwritten code | §20.2 |
| 4 | Folder terminology implied a hierarchy that the model does not have | `ProjectFolder` is `{ id, name, created_at }` with no `parent_id` (**VERIFIED** `model.rs:782-786`). The only library relationship is `UploadedFile.folder_id`, a 0..1 membership edge. No folder→folder edge, no nesting, no "hierarchy edge". "Folder contents" is the `Project.uploads` subsequence ordered by the uploads order, filtered by `folder_id` | §8.2, §9.2, §7.3.1, P3, §15.17.1, §16 Q39, §20.6 |
| 5 | No whole-project lifecycle fixture existed | §15.17.1 adds the T3 Complex Project Preservation fixture (≥2 sequences, 3 tracks, 12 clips, every subsystem), the `Create → Save → Commit → Branch → Edit → Merge → Restore → Restart → Verify` journey, six explicit assertions, and an output-verification policy (equality where deterministic; an explicitly declared tolerance otherwise). T1/T2 fixtures stay small | §15.2, §15.17.1, §16 Q40, §20.6 |

### 20.11 The seven second-review corrections (v1.2)

The second review found seven specific defects — four blockers and three tightenings. They are narrower than the earlier passes and do not reopen the architecture; v3.1 stays frozen and these are recorded as a controlled addendum correction.

| # | Defect | Resolution | Location |
|---|---|---|---|
| 1 | Cycle handling contradicted itself: Kahn-left nodes are in-cycle **or** downstream, but only cycle members were omitted, and Step 7 admitted only those | Cycle members are now identified by **strongly connected components** (SCC size > 1, or a self-loop). A separate **blocked set** is every node transitively reachable from a cycle member. Neither is emitted; both appear in one `OrderConflict` as `cycle_ids` + `deferred_ids`. An `Order` resolution must permute `cycle_ids ∪ deferred_ids` exactly. Step 7 admits both; emitting a blocked node is `OrderInvariantViolation` | §7.3.1, §15.13, §16 Q37 |
| 2 | `O(n log n + a log a)` was asserted without an indexing strategy, so a naive per-addition rescan could be quadratic | One-pass strategy is now normative: `id → index` maps for `B`/`O`/`T`, one merged-common position map, one left-to-right scan per side for anchors, one topological pass over the addition-anchor graph (≤ `2a` edges), O(1) nested-pair comparison via the position map. Rescanning implementations are non-conforming. Adversarial patterns (clustered, alternating, head/tail, delete-interleaved, long anchor chains, reverse-order, sparse-tail) are benchmarked in §15.20 | §7.3.1 Step 4, §15.20, §20.8 |
| 3 | `OrderDecision` canonical ordering `(collection, anchor_prev, anchor_next)` was not unique, yet the record is content-addressed and part of commit identity | Total key: `(collection, anchor_prev_or_empty, anchor_next_or_empty, reason, parent_order, ours_ids, theirs_ids, decision_id)` with `decision_id = SHA-256(canonical bytes of the single decision)`; identical decisions are deduplicated before hashing. Sorting is now deterministic across runs and machines, which is what makes `order_decisions_id` reproducible | §7.3.1, §15.14.1 |
| 4 | `TransactionRecord` carried mutable `status` and `compensated_by_txn_id` while the same section declared the record immutable and status/links as an append-only fold — two authorities for recovery | Split into **immutable `TransactionIntent`** (operation, before/target, staging refs, generations, recovery policy; `compensates_txn_id` only — it is part of intent), **append-only `TransactionEvent`** journal (`Pending`, `Committed`, `RolledBack`, `Conflict`, `RecoveryRequired`, `Resolved`, `Abandoned`, `CompensationStarted`, `CompensationCompleted` with `seq`), and **derived `TransactionView`** = `fold(events, over intent)`. No `status` field exists on disk to half-update; recovery replays intent + events | §10.8, §10.1.1, §15.12 |
| 5 | §15.13 did not distinguish cycle members, downstream-blocked nodes and independent nodes | Separate fixtures: pure cycle; cycle + downstream chain (downstream undisputed order still deferred); cycle + independent component (independent component fully emitted); two disjoint cycles; addition anchored to a blocked node → `OrderAmbiguous`; and an explicit assertion that no `cycle_ids`/`deferred_ids` member appears in `order` | §15.13, §20.6 |
| 6 | The complex-project fixture allowed either outcome per subsystem, so unnecessary conflicts would pass | §15.17.0 now prescribes the outcome per subsystem in a table: disjoint edits **must merge clean**, the same-path effect change and delete-vs-edit **must conflict**, and `clip.keyframe_ids` / `clip.details.transition` **must be preserved opaque, never claimed as semantically merged**. Each row's actual outcome is asserted | §15.17.0, §20.6 |
| 7 | Contents list linked §20 as v1.0 while document control said v1.1 | Header, contents, headings and this section all read **v1.2**; §20.10 remains the record of the v1.1 clarifications and §20.11 of this pass | §0, §20 |

**Why each fix is the small one, not a redesign.** (1) SCC + reachability is the minimal change that makes Step 3 and Step 7 agree; it does not alter the sparse graph, the tie-breaks or the resolution model. (2) The indexing strategy is a *requirement on how* Step 4 is implemented, not a new algorithm; the bound was already claimed, this makes it provable. (3) A total sort key is a serialisation detail; it changes no merge semantics. (4) The intent/events/view split is a representation correction: the fold already existed in prose at §10.8's append-only paragraph — the defect was that the struct contradicted it. (5)–(6) are test-precision fixes. (7) is editorial. None moves a phase, adds a subsystem or changes an invariant.

**P0-1 sequencing (unchanged, now unambiguous).** P0-1 is the first milestone: merge presence, entity/property merging, ordered sequences with this cycle and anchor strategy, conflict accumulation, typed resolution, merge-base refusal, and the initial refs-manifest foundation. It must pass its focused T1/T2 tests and an independent audit before P0-2 begins. The baseline audit (existing modules, files over 400 lines, duplication, test layout, build status) still precedes any code change, and the §20.3 tree remains a target layout, not a claim.

**Counting-rule detail (§20.2 normativity).** The checker computes the number of newline-terminated lines plus one if the final byte is not a newline. It counts every physical line regardless of content, normalises CRLF/LF, and reports a count per file. Macro-expanded code exists only in the compiler's view; it does not add lines to the checked file, and it does not exempt the handwritten file that invoked the macro. Exemptions are declared in the CI configuration with a reason and are limited to generated, minified, binary, lock and vendor files.

**Independent baseline before implementation.** Before any code change, the implementing agent records the actual baseline: existing modules and their responsibilities, files already over 400 lines, duplication, existing test layout and build status. The proposed tree in §20.3 is a target layout, not a claim that it exists. The line-size checker, test-tier organization and traceability matrix are established and verified to work before significant implementation begins.

**Independent audit rule.** The implementing agent does not declare its own phase accepted. A separate review inspects the implementation against the contract (§20.7). P0-1 is the first milestone: a fully tested, independently audited P0-1, not a partially implemented VCS with all seven phases started. T4 runs at phase gates and in scheduled CI/release verification only, and every T4 run is deterministic and reproducible (§20.4).

---

**End of document.**
