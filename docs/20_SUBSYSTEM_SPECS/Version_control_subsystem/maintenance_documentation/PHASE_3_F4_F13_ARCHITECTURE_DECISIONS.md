# Phase 3 — F-4 and F-13 Architecture Decisions

**Date:** 2026-11-09 · **Scope:** F-4 (adapter `merge()`/`plan_restore()` production status) and F-13/A3 (write_order-10 tier crowding). Raised by the 2026-11-09 consolidated audit of Items 9/10/11 and by the user's conditional acceptance review.
**Git state:** HEAD `189f806e`; nothing staged, committed, or pushed.

---

## F-13 / A3 — write_order-10 tier (user directive: resolve before Item 12)

**Measured membership (9 adapters):** audio, clip-transform, caption, color-grading, effect, keyframe, mask, transition, text.

**Question posed:** is within-tier ordering semantically load-bearing (an adapter's write assumes another tier-10 adapter already wrote), or is it irrelevant?

**Analysis (measured against `fn write()` bodies in `src/adapter/*.rs`, 2026-11-09):**

| Adapter | Candidate refs | Reads tier-10 peer output? | Notes |
|---|---|---|---|
| audio | `clips` | no | writes only `clip.details.fadeInMs/fadeOutMs` (own) |
| clip-transform | `clips` | no | writes only `clip.transform.*` (own) |
| caption | `captions` | no | writes only `project.captions` (own) |
| color-grading | `global_grading` | no | writes only `project.global_grading.*` (own) |
| effect | `clips`, `effects` | no | writes only `clip.applied_effects.*` + `project.effects` (own) |
| keyframe | `clips`, `keyframes`, `keyframes_by_clip` | no | writes `clip.keyframe_ids` (own) + `project.keyframes*`; **reads only clip existence** — clips come from the pre-existing candidate (ClipAdapter runs at `write_order = 1`), never produced by a tier-10 peer |
| mask | `clips` | no | writes only `clip.details.masks.*` / rotoscope (own) |
| transition | `clips`, `transitions` | no | writes only `project.transitions` + legacy `clip.details.transition` (own); clip reads are existence preconditions, typed `InvalidReference` failure otherwise |
| text | `clips` | no | writes only `clip.details.text/fontFamily/fontUrl` (own) |

**Guards in place:**
1. `SubsystemRegistry::validate_registry` (registry.rs) rejects `DuplicateSchemaPath` at build — no two adapters in any tier share an owned path. Build fails closed instead of silently letting one overwrite another.
2. `write_candidate` (registry.rs) sorts by `write_order` ascending; ties keep registration order (stable). Tier-10 relative order is therefore deterministic but semantically irrelevant.
3. The single canonical registration site is `create_core_subsystem_registry()`.

**Decision: within-tier-10 ordering is semantically irrelevant — documented invariant, not re-tiered.**

Enforced invariant: **a `write_order` value conveys no cross-adapter data dependency.** Dependency ordering is expressed structurally (lower tiers create clips; presence-merge handles divergent semantics; `dependencies()` captures declared requirements where required), never by relative order within tier 10.

**Re-open trigger:** if any adapter is ever added (or changed) so it reads a tier-10 peer's uncommitted write output, this invariant ends — that adapter must then declare the dependency (e.g. move to a higher tier or add a `dependencies()` edge) and this document must be amended before the change merges. The gate will not catch it (there is no cross-read linter); it is a review obligation.

**Status: RESOLVED (documented invariant); A3 CLOSED 2026-11-09 by user acceptance — conditional closure.** User ruled: tier may remain unchanged; accept documented invariant. **A3 must be reopened if a future adapter: (i) reads another adapter's `write()` output; (ii) writes a path owned by another adapter; (iii) introduces an ordering-sensitive reconstruction; (iv) adds a cross-adapter dependency making registration order observable; the invariant must be tested when such a change is introduced.** This is a conditional architectural closure, not a claim that ordering can never matter.

**Original analysis (retained for history):**

---

## F-4 — adapter `merge()` / `plan_restore()` are NOT on the production path

**Measured:** production merge/combine executes the central whole-project merger (`three_way_merge` / `resolve_merge_conflicts` in `merge/mod.rs`), which calls the shared presence kernels directly (`merge_scalar`, `merge_json_object`, `merge_keyed_map`, `merge_composite_keyframe_tracks`, `grading::merge_global_grading`). The adapter-level `SubsystemAdapter::merge()` implementations are dispatched **nowhere** in production. `VcsEngine::save_version` / `combine_branches` / `restore_version` do not enumerate adapters for merging. Adapter `plan_restore()` has **no production caller** — the engine implements save/merge/restore transactionally without it.

**Today this is safe** because capabilities are declared, write/validate paths do run through the registry (every publication path is gated adapter-`validate()`), and the contract is exercised by contract tests. It is *not* a defect in behavior. It **is** a documentation lie risk: capabilities advertise `MERGE` / `RESTORE_PLAN` as if dispatched in production.

**Status: F-4 — RESOLVED by user decision (Option A, 2026-11-09).** User ruled: retain and document as contract-only. Conditions recorded in `PHASE_3_ITEMS_9_10_11_ACCEPTANCE_RECORD.md` §F-4: (1) not production dispatch paths; (2) central merge engine is the production merge authority; (3) immutable snapshot restoration is the production restoration mechanism; (4) capability declarations are not proof of registry dispatch into production. No production wiring without a separate design.

**Original decision record (retained for history): three options were**

| Option | Effect | Trade-off |
|---|---|---|
| A. Keep as contract-only | Formally document `merge()`/`plan_restore()` as test/interop contract surface; add a capability-level doc note; no behavioral change. Registry keeps capabilities as-is. | Honest today; capability list remains aspirational for merge/restore-plan. Lowest risk. |
| B. Wire production dispatch | Route production merge/restore-plan through the registry (`registry.merge_all_candidate`-style dispatch), retiring duplicate logic in `merge/mod.rs`. | Single authority; removes the drift risk permanently; large change; would need its own acceptance cycle and audit. Not bundlable into this remediation gate. |
| C. Deprecate the capabilities | Remove/narrow advertised `MERGE`/`RESTORE_PLAN` from `CapabilitySet::adapter_capabilities(...)`; adapters keep the methods but the capability model stops claiming them. | Smallest honest surface; but breaks nothing in tests that assert `CapabilitySet::all()`; any UI/agent tooling reading capabilities loses the signal. |

**Recommended:** Option A this phase (documentation-only, no code/behavior change); evaluate B as an isolated architectural item with its own audit before Phase 3 closes. Recorded below as the decision request.

**Code today (unchanged):** adapter `merge()` implementations and `plan_restore()` keep their fail-closed, contract-tested behavior. Nobody is asked to believe they are production-wired.

**Status: F-4 remains open as an architecture decision — user's call. Not closed by this remediation.**

---

## F-12 — project-scope `DanglingReference` (and relationship-scope resolution generally)

**Status: OPEN BY DESIGN — user ruling 2026-11-09.** Explicitly unsupported; fails closed until separately designed. Rationale recorded: relationship conflicts can affect multiple entities simultaneously; adding a `KeepTheirs` arm without defining consequences for related clips, tracks, keyframes, transitions and derived projections could introduce a new integrity problem.

**Required for any future design (user's list):**
- Which entities are affected by each relationship conflict.
- How dependent entities are reconstructed.
- How authoritative and derived projections are reconciled.
- How deletion and resurrection are handled.
- How the resolved candidate is validated before publication.

**Current behavior (by design):** relationship-scope conflicts that carry no applicable resolution arm are rejected — `combine_branches` publishes nothing, branch HEAD and working state are preserved (test-pinned). F-12 remains visible here so it is never quietly promoted into an implementation assumption.

## Fail-closed resolution behavior — product-visible, accepted

**Status: ACCEPTED with recorded UX requirement (2026-11-09).** User-facing behavior must (1) identify the unsupported resolution, (2) explain that no merge was published, (3) preserve project + refs, (4) return to the conflict-resolution workspace, (5) avoid losing the user's other valid choices. Additionally, **error specificity** (e.g. `UnsupportedResolutionScope` with conflict id and path) must be preserved in application-facing diagnostics when that integration is addressed (currently `combine.rs` maps resolve failure → generic `CombineResult::Conflict`; re-audit F-10).

## Cross-references

- `PHASE_3_ITEMS_9_10_11_CONSOLIDATED_INDEPENDENT_AUDIT.md` — findings F-4, F-13/A3 (and post-audit addendum recording the remediation of F-1/F-2/F-3).
- Duplicate schema path rejection: `src/adapter/registry.rs` line ~83 (`RegistryError::DuplicateSchemaPath`); stable tier sort: line ~236–242.
- Working-tree state: all Phase 3 Items 3–11 work, plus this remediation, remains **uncommitted**; HEAD `189f806e`.

---

## Phase 4 + Phase 5 architecture decisions (2026-11-09)

### A-1 — Revert/cherry-pick are deltas via merge, not snapshot replacement (D-1)

- The revert delta applies 	hree_way_merge(base=commit, ours=HEAD, theirs=first_parent(commit)); cherry-pick applies 	hree_way_merge(base=first_parent(commit), ours=HEAD, theirs=commit). Merge commits operate on first parent (git -m 1 semantics, documented uniformly).
- Root commits refused for both (no indeterminate base). Cherry-pick refuses already-incorporated sources (ancestry guard; InvalidInput). Revert requires reachability from the active branch head.
- Resolution maps shared with combine; unsupported scopes return an InvalidData error carrying "Resolution failed (nothing published): …UnsupportedResolutionScope…" (specificity preserved; refs/working state preserved).
- Single-parent append-only commits (TransactionType::RevertCommit / CherryPick); the blind estore_version-as-revert design was removed.

### A-2 — Combine merge base must be the unique maximal common ancestor (R4 closed)

ind_unique_merge_base (MCA computation) replaces ind_merge_base(...).unwrap_or(ours_head); ambiguous bases and unrelated histories fail closed pre-transaction with typed InvalidInput — no arbitrary tie-breaks, no silent self-base merge.

### A-3 — Render dependency manifest is derived, not stored (D-4.3a)

- uild_render_manifest is a pure function of project + engine ABI; rebuilt on demand (cannot drift); commits do NOT stamp ender_manifest_id (field remains reserved).
- Coverage limited to what the native render path demonstrably loads: media_asset (recorded sha256 provenance), upload, font, mask_segmentation_runtime (SAM2, required only with rotoscope/mask state), render_abi (export-snapshot:2 == SNAPSHOT_VERSION of ner_protocol::snapshot).
- **LUTs not manifested** — no LUT engine exists anywhere in this codebase; effect/transition resources not manifested — built-in static families. Invented semantics rejected with documentation.
- Verification: FS-verified existence + hash check where provenance recorded; URL entries reported skipped_non_file (never fetched offline); missing/mismatch → explicit report, never substitution.

### A-4 — Combined resolution failure is a published-nothing error with specificity (D-4.4a)

combine_branches (and both delta ops) return Err(InvalidData) with the ResolutionError Display verbatim — recovering the directive's "unsupported conflict scopes must be clearly identified" without changing the nothing-published invariant. E2E contracts updated. Everything pre-existing keeps its behavior unchanged except this fail-closed improvement.

### A-5 — Chunked snapshots with legacy fallback authoritative-first (D-5.1a)

- Chunk boundaries = top-level project keys (no rolling-hash CDC this phase); chunk identity = sha256 of chunk bytes; manifest identity = snapshot hash (commit references unchanged); byte-identical reconstruction gate mandatory or fall back to legacy single-payload write.
- Writer order: chunks (fsync) → manifest last (fsync). Reconstruction is verified to the byte; legacy objects remain readable forever; no migration ever performed; interrupted write = no manifest = reader fails closed and the normal save still succeeds afterwards.
- Dedup measured: 481 KB (50 clips) → 580 KB (500) → 797 KB (5,000); object file count drops at scale (149 files @5k vs 253 @50/500).

### A-6 — The DAG index is a derived, validated cache — never an authority (D-5.2a)

Persisted dag-index.json; validated at load (format/schema magic, count == on-disk object set, strict key/seq order, every ref head present — branches, detached HEAD, milestones, safety refs — and parent-existence). Any violation triggers transparent rebuild; rebuild itself is fail-closed (unreadable object or missing parent → hard error). history_page() is deterministic (first-parent chain; seq DESC, commit_id ASC); ncestors() matches the in-memory DAG exactly.

### A-7 — GC is conservative by construction and fails closed (D-5.3a)

- Roots: branch heads, detached HEAD, milestones, safety refs, active leases, active transactions (+ ancestor closure with fail-closed ancestry expansion).
- Surviving-manifest validation runs BEFORE any deletion; the chunk sweep uses exactly that precomputed validated set; sweep order manifests → snapshots → commits → chunks; dry-run lists ≤128 <kind>:<id> candidates and deletes nothing; expired-lease files pruned only in live runs; everything else (chunks shared with surviving snapshots, milestone/safety/transaction-pinned objects) is never collected.
- A partially-read DAG never reclassifies live history: any read error or missing-parent reference aborts the pass before a single deletion.

### A-8 — Manifest-lite remains advisory/non-authoritative (carried)

No synchronization check performed between project_schema.rs manifest-lite values and the authoritative adapter schemas (deliberate decision from Item 12/13 era; recorded). Phases 4/5 did not change this posture.

### A-9 — Tier-10 membership now 13 adapters; invariant intact through Phase 5

(F-13 / A3) media, markers, fonts, library joined at tier 10 during Phase 3. Invariant holds: no same-tier adapter reads a peer's uncommitted write() output in its own write(). Phase 4/5 added no ownership changes.

### A-10 — Fail-closed behavior and the unsupported-scope problem, unchanged and now enforced at the engine level (D-4.4b)

Resolution of track/clip Item-16 scalar paths returns UnsupportedResolutionScope; relationship-scope resolution stays unsupported by design (F-12). Editor must surface native error specificity — combine now carries it.

### A-11 — Op-specific storage decisions
- ender_manifest_id on commits remains unstamped (derived manifest; reserved, not adopted).
- estore_version with create_new_version re-saves through normal chunked save; no special path needed.
- Chunk format v1 with manifest schema 1; no other object versions changed.

## Cross-references

- Implementation reports + independent audit addenda: PHASE_4_IMPLEMENTATION_REPORT.md, PHASE_4_INDEPENDENT_AUDIT.md, PHASE_4_ACCEPTANCE_RECORD.md; PHASE_5_1_CHUNKED_SNAPSHOTS_DESIGN.md, PHASE_5_IMPLEMENTATION_REPORT.md, PHASE_5_INDEPENDENT_AUDIT.md, PHASE_5_ACCEPTANCE_RECORD.md, PHASE_5_BENCHMARK_RECORD.md.
- Phase 0→3 history: see the preceding sections of this ledger.
