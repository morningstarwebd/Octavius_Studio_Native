# 08 — VCS, Connector, Tooling & Declarative Specs

Evidence-first inspection of `D:\Octavius_Studio_Native` (Windows). Source only; every
claim below carries a path and, where useful, a line range. No repository file was
modified. Classification vocabulary follows `AGENTS.md`: **Implemented · Unit-tested ·
Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred ·
Not implemented**.

---

## 1. Scope & coverage ledger

| Area | Files in scope | Read this pass | Coverage / classification |
|---|---|---|---|
| `rust/engine/crates/octavius-vcs/src` | 126 source files | Architecture-level read of 20: `lib.rs`, `canonical.rs`, `objects.rs`, `objects_chunked.rs`, `repository/{mod,objects,reader,refs_manifest}.rs`, `operations/{mod,save,combine,history,branch}.rs`, `merge/mod.rs`, `transaction/{manager,lock,refs_publication}.rs`, `maintenance/{gc,gc_roots,integrity}.rs`, `dag_index.rs`, `adapter/{mod,registry}.rs`, `migration/{mod,v1_to_v2 head}.rs`, `bin/{vcs_cli,scale_bench}.rs` | **Substantially covered** at architecture/integrity level. Not read line-by-line: 40+ adapter/schema/diff/merge submodules, `transaction/recovery.rs` (872 lines), `staging.rs`, `conflict.rs`, `dag.rs`, `delta_apply.rs`, migration body, relationships. |
| `octavius-vcs/tests` | 77 top-level integration test files + 27 nested suite files (`acceptance`, `crash`, `merge`, `relationships`, `schema`, `storage`) | File inventory only; no test run (no long builds) | Presence documented; **pass/fail not re-verified in this pass**. |
| `apps/desktop/src-tauri/src/commands/vcs.rs` | 1 file, 1,077 lines | Fully read | **Covered.** |
| `apps/desktop/src-tauri/src/app.rs` | 1 file | Command registration region read | **Covered** for the VCS surface. |
| `connector/src` | 19 files | 9 read (`index`, `classifier`, `rules`, `package-builder`, `media-map`, `xmeml-writer`, `srt-writer`, `types/manifest`, `types/transfer-plan`) | **Partially covered**; writers and classifier fully read. |
| `connector/tests` + `fixtures` | 6 test files, 2 XML fixtures | 2 test files read (`m1-gate`, `compatibility-matrix`); fixtures not opened | 56 `describe`/`it` blocks counted across the suite. |
| `tools/typography-bench` | ~25 files | `Cargo.toml`, `src/main.rs`, `src/bin/skia_gl.rs` head | Representative; other bins/scripts not read. |
| `tools/text-subtitle-qc` | ~18 files | `text_qc.py` lines 1–160 of 826, `contracts.json` head, `generate-template-spec.ts` head, both probe `main.rs` heads | Representative. |
| `tools/dead-code-removal` | ~9 files | `remove_dead_code.py` lines 1–120 of 286, manifest samples, blocked manifest | Representative. |
| `specs/canonical-text-schema` | ~58 files | `CONTRACT.md`, `gap-audit.md`, `typography-export-plan.md`, `feature-registry.json` head, `canonical.schema.json` head | Core documents read; 17 fixture/golden families and the 24k-line template suite sampled only. |
| `specs/capish-replica` | 4 files | `README.md`, `ARCHITECTURE_AND_MASKING.md` fully | **Covered.** |
| `capabilities/` | `effects.json` | Structure and head read; 10 transition entries counted | **Covered structurally.** |

Unknowns are labelled **UNKNOWN** rather than guessed.

---

## 2. VCS architecture

### 2.1 What it actually is

`octavius-vcs` is a **native, embedded, snapshot-based version-control engine** for one
project directory, not a wrapper around git. The crate doc states the model:
"content-addressed project snapshots, DAG topology, branch lines, semantic timeline
diffing, three-way combine (merge), milestones, transaction safety, and maintenance"
(`rust/engine/crates/octavius-vcs/src/lib.rs:1-5`).

Key properties:

- **Snapshot granularity is the whole Project model**, serialized to canonical JSON.
  A snapshot is identified by `content_sha256`, the SHA-256 of the *uncompressed
  canonical project bytes* (`objects.rs:47-61`).
- **Commits form a DAG** with `parents: Vec<String>`, so merges are multi-parent commits
  (`objects.rs:136-153`; `merge` commits written in `operations/combine.rs:167-292`).
- **Branches, milestones (tags), safety pins and HEAD are all stored in one authoritative
  JSON manifest**, `refs.json` (`repository/refs_manifest.rs:171-183`).
- **Merging is semantic three-way merge at the project-model level**, not textual:
  per-subsystem adapters and field mergers (`merge/mod.rs:67-298`).
- **Every mutation is a journaled transaction** with intent, events, staging and
  compensation (`transaction/manager.rs`).

### 2.2 Layering (module map)

| Layer | Modules | Role |
|---|---|---|
| Canonical identity | `canonical.rs` | Strip transient UI state, sort JSON keys, SHA-256 (`canonical.rs:16-92`). |
| Objects | `objects.rs`, `objects_chunked.rs` | Snapshot/commit/summary envelopes, compression, chunked snapshots. |
| Repository | `repository/*` | On-disk layout, refs manifest, object read/write, reflog, milestones, safety pins, path hardening. |
| DAG | `dag.rs`, `dag_index.rs` | Ancestors, merge base, graph view; persisted derived index. |
| Subsystems | `adapter/*`, `schema/*` | 17 registered adapters with capability flags and schema-path ownership. |
| Diff / merge / relationships | `diff/*`, `merge/*`, `relationships/*` | Semantic diff, three-way merge, conflict typing, referential closure. |
| Transactions | `transaction/*` | Intent/journal/staging/publication/recovery/CAS/locks. |
| Operations | `operations/*` | Save, branch, switch, restore, rollback, combine, revert, cherry-pick, render manifest. |
| Maintenance | `maintenance/*` | GC with roots, integrity, leases. |
| Migration | `migration/*` | v1→v2 repo schema migration with crash recovery. |
| Facade | `lib.rs` (`VcsEngine`) | The desktop/Tauri entry point (`lib.rs:113-437`). |

### 2.3 Storage format

Repository root: `<project_dir>/.octavius-vcs` (`repository/mod.rs:22`, `VCS_DIR`).

| Path | Content | Evidence |
|---|---|---|
| `repository.json` | `RepoMetadata { project_id, repo_schema_version, created_at, application_version }` | `repository/mod.rs:46-52, 212-220` |
| `refs.json` | Authoritative `RefsManifest`: `format`, `schema_version`, `generation`, `head {branch, detached_commit}`, `branches`, `branch_meta`, `milestones`, `milestone_meta`, `safety`, `updated_by_txn` | `refs_manifest.rs:171-183` |
| `HEAD`, `refs/heads/<id>`, `refs/heads/<id>.meta.json`, `refs/milestones/*`, `refs/safety/*` | Rebuildable **projections** rewritten from `refs.json` | `refs_manifest.rs:476-563` |
| `objects/snapshots/<2>/<62>.snap` | Legacy single-payload snapshot envelope (`format`, `schema_version`, `compression`, `uncompressed_bytes`, `content_sha256`, `payload`) | `objects.rs:47-61`; `repository/objects.rs:11-14` |
| `objects/snapshot-manifests/<hash>.json` | Chunked snapshot manifest, one chunk per top-level project key | `objects_chunked.rs:26-59` |
| `objects/chunks/<2>/<62>.chunk` | Gzip-compressed JSON chunk | `objects_chunked.rs:56-59, 142-171` |
| `objects/commits/<2>/<62>.json` | Canonical `CommitPayload` bytes; file name is the payload hash | `repository/objects.rs:16-19, 39-46` |
| `metadata/summaries/<2>/<62>.json` | `CommitSummary` (sequence number, branch id, parents, diff summary) | `repository/objects.rs:21-24, 52-59` |
| `thumbnails/<commit_id>.jpg` | Optional version thumbnail (validated 64-hex id) | `repository/mod.rs:615-627` |
| `transactions/<txn_id>.json` | Transaction intent | `transaction/intent.rs:38-40` |
| `transactions/<txn_id>.events.jsonl` | Append-only journal | `transaction/event.rs:86` |
| `tmp/txn/<txn_id>/project.json` | Staged target bytes | `operations/mod.rs:227-244` |
| `leases/`, `reflog/heads`, `lock` | Object leases, reflog, OS lock file | `maintenance/lease.rs`; `repository/reflog.rs`; `transaction/lock.rs:12` |

Working file (the editable project) is `<project_dir>/<project_id>.octavius`
(`lib.rs:155`, `operations/save.rs:194`).

### 2.4 Identity and integrity model

- **Snapshot identity**: `content_sha256` = SHA-256 over canonical JSON. Canonicalization
  round-trips through `octavius_format::decode` when valid, strips transient UI state
  (playhead, zoom, selection, export modal), sorts all object keys, then hashes
  (`canonical.rs:68-85`). Editing state (work-area marks) is deliberately *not* stripped
  (`canonical.rs:234-246`).
- **Commit identity**: SHA-256 over the canonical `CommitPayload`, which deliberately
  excludes branch id, sequence number and self id (`objects.rs:134-168`). Sequence and
  branch live in the summary and are re-attached on read (`repository/reader.rs:221-265`).
- **Read verification**: every commit/snapshot read recomputes SHA-256 and compares;
  bounded compressed (64 MiB) and decompressed (256 MiB) limits; path containment plus
  symlink/reparse-point rejection (`repository/reader.rs:17-19, 74-178, 221-303`).
- **Durable writes**: `octavius_format::atomic_write` writes a temp file in the target
  directory, `sync_all()`, then atomic rename with Windows retry, plus best-effort
  directory fsync (`rust/engine/crates/octavius-format/src/atomic.rs:18-109`).
- **Refs publication**: whole-manifest atomic replace with **generation + canonical-hash
  compare-and-swap** against the before image (`refs_manifest.rs:393-438`), preceded by a
  journaled `RefsBeforeEvidence` and `RefsTransitionPrepared` target-image record
  (`refs_publication.rs:211-314`). Recovery classifies `NotPublished` / `Published` /
  `Inconsistent` from those durable images only (`refs_publication.rs:340-380`).
- **Chunked snapshots**: chunks fsynced before the manifest; reconstruction re-verifies
  every chunk hash and the final canonical hash; any drift refuses the read
  (`objects_chunked.rs:1-18, 175-256`).

### 2.5 Concurrency

- **Cross-process authority is an OS exclusive lock** on `.octavius-vcs/lock`
  (`share_mode(0)` on Windows, `flock(LOCK_EX|LOCK_NB)` elsewhere). Timestamp-based
  stale-lock breaking is explicitly prohibited (`transaction/lock.rs:1-98`).
- The lock is **non-reentrant**; operations that re-enter a lock path drop it first
  (e.g. restore with `create_new_version` drops before the forward save,
  `operations/history.rs:26-44`).
- **In-process serialization**: a static `BEGIN_GUARD` mutex around "no unresolved
  transaction" + intent creation (`transaction/manager.rs:23-26, 230-237`) and a
  per-repository-root mutex around refs CAS load+rename (`refs_manifest.rs:11-17,
  409-413`).
- **One unresolved transaction at a time**: new mutations call
  `check_no_unresolved_transaction`, which rejects even `Pending`
  (`transaction/manager.rs:204-222`); GC uses the looser
  `check_recovery_required` so it can pin active work (`maintenance/gc.rs:53-56`).

### 2.6 Transactions and crash recovery

Every mutation follows: `begin` (intent + `Pending` event + before-image refs evidence
+ before-image working-file staging) → work (write snapshot/commit/summary, stage target,
publish refs, materialize working file) → `commit` (append `Committed`). On failure,
`compensation_error` restores refs and working state; if compensation fails, it appends
`RecoveryRequired` and blocks the repo (`operations/mod.rs:40-158`).

Post-publication failures are explicitly **not** compensated: projection-sync loss,
lost `RefsPublished` breadcrumb and lost `Committed` event all mark the repo blocked
instead of rolling back a durable publication (`operations/mod.rs:60-113`;
`refs_publication.rs:272-313`).

On open, `VcsEngine::open_or_init` runs `recover_interrupted_transactions` and refuses to
expose the repository if recovery fails (`lib.rs:127-142`;
`transaction/manager.rs:554-595`). Recovery uses the inventory (foldable views vs corrupt
entries) so one corrupt journal cannot hide healthy transactions; corrupt entries then
block the repository (`transaction/manager.rs:99-175`).

### 2.7 Operations

| Operation | Semantics | Evidence |
|---|---|---|
| Save version | Canonicalize → validate gate → dedup vs HEAD → transaction → chunked snapshot (legacy fallback) → diff summary → commit object + summary → stage → publish branch head → materialize working file → commit txn | `operations/save.rs:22-219` |
| Create branch | Validates base commit is 64-hex and readable, then transaction-backed manifest publication | `operations/branch.rs:12-55` |
| Switch branch | Dirty-working-tree guard, target decode + publication gate, then staged working-file swap + HEAD publication | `operations/branch.rs:57-165` |
| Restore | `create_new_version=true` appends a forward save (`"Restored from Version N"`); `false` performs an in-place restore with staged publication and post-restore hash verification | `operations/history.rs:21-95` |
| Rollback | Ancestor (or rollback-pin ancestry) guard, dirty guard, safety pin + branch head in one manifest publication, reflog, staged working-file swap | `operations/history.rs:97-284` |
| Combine (merge) | Unique merge base → three-way merge → clean: write 2-parent merge commit; conflicted: return typed conflicts or apply resolutions | `operations/combine.rs:35-165` |
| Revert / cherry-pick | Append-only delta commits with typed conflicts and staleness guards | `operations/delta_apply.rs` (exported at `operations/mod.rs:15`) |
| Preview | Read snapshot only; never moves HEAD | `lib.rs:299-303` |
| Milestones | Create/delete/update/unprotect, protected tags enforced | `repository/milestones.rs`; `lib.rs:353-387` |

### 2.8 Merge engine

Three-way merge covers: root scalars, sequences (including fps+timebase as one atomic
rate), tracks, clips, media assets, timeline and source markers, work-area marks,
transitions, folders/uploads, fonts, effects, captions, keyframes (including composite
`(clip_id, property_path)` tracks), markers, background and global grading
(`merge/mod.rs:81-298`). Conflicts are typed (`MergeConflict` with
`ConflictKind`/`ConflictSide`) and sorted deterministically (`merge/conflict.rs`;
`merge/mod.rs:290`). Resolution is validated for completeness and scope support;
unsupported scopes fail closed rather than silently merging (`merge/mod.rs:300-348`).

`find_unique_merge_base` refuses ambiguous merge bases and unrelated histories
(`operations/combine.rs:77-99`).

### 2.9 Subsystem adapters

`create_core_subsystem_registry()` registers exactly 17 adapters: Project, Sequence,
Track, Clip, ClipTransform, Effect, Keyframe, Mask, Transition, Audio, Caption, Text,
ColorGrading, Media, Marker, Font, Library (`adapter/mod.rs:82-107`). The registry:

- rejects duplicate subsystem ids and duplicate schema-path ownership (`adapter/registry.rs:73-99`);
- enforces capability flags per operation (`READ`, `DIFF`, `MERGE`, `RESTORE_PLAN`,
  `WRITE`, `VALIDATE`, `DEPENDENCIES`) (`adapter/registry.rs:120-207`);
- implements the **Candidate-Project Rule**: clone active project, apply writes in
  `write_order`, re-validate, return candidate (`adapter/registry.rs:209-259`);
- produces a deterministic coverage report (`adapter/registry.rs:272-330`).

The publication gate runs the finite-number check, relationship closure and all adapter
validators before any transaction begins (`operations/mod.rs:366-393`).

### 2.10 Maintenance

- **Integrity** (`maintenance/integrity.rs:19-144`): iterates commit objects, legacy
  snapshots and snapshot manifests; verifies hashes; checks branch and milestone heads
  point at known commits.
- **GC** (`maintenance/gc.rs:48-252`): acquires the repo lock; roots are branch heads +
  ancestors, detached HEAD, milestones, safety refs (manifest and projections), active
  leases and active transactions (`maintenance/gc_roots.rs:24-120+`). Any unreadable
  root/manifest aborts **before** deletion. Sweep order is manifests → legacy snapshots
  → commits → chunks; chunks are collected last against surviving manifests. Dry-run
  lists up to 128 candidates.

### 2.11 Performance on large projects

- Persisted **DAG index** (`objects/dag-index.json`) accelerates ancestry and paging;
  it is always re-validated against refs and rebuilt on any mismatch
  (`dag_index.rs:1-15, 101-132, 197-277`).
- **Chunked snapshots** store one content-addressed chunk per top-level project key, so
  unchanged subsystems are shared across versions (`objects_chunked.rs:1-18`).
- **Scale benchmark harness** exists for 50/500/5,000 clips, measuring save, load, cold
  reopen, ancestors, merge base, history page, branch switch, merge and GC dry-run
  (`bin/scale_bench.rs:1-14, 98-224`). It is explicitly "NOT a performance acceptance
  test". **No committed results were found in scope (UNKNOWN actual numbers).**
- `list_versions` walks first-parent history linearly reading each commit and summary
  (`lib.rs:200-227`); `history_page` uses the index instead (`lib.rs:236-250`), so the
  paginated UI path scales better than the full-list path.

### 2.12 Command surface (Tauri)

34 VCS commands are registered in the single source-of-truth macro
(`apps/desktop/src-tauri/src/app.rs:15-70`); `vcs.rs` implements 31 of them and
`historical_preview.rs` implements `octavius_vcs_preview_{begin,frame,end}`
(`apps/desktop/src-tauri/src/historical_preview.rs:205-229`).

| Command | Exposes | Evidence |
|---|---|---|
| `octavius_vcs_current_state` | branch, HEAD summary, dirty flag (`revision != saved_revision`), paths | `commands/vcs.rs:98-131` |
| `octavius_vcs_save_version` | Saves version, then persists user file; distinguishes "version saved but file write failed" | `commands/vcs.rs:135-204` |
| `octavius_vcs_get_graph` / `list_versions` | DAG view / first-parent list | `commands/vcs.rs:208-222` |
| `octavius_vcs_compare_versions` | Commit↔commit, or in-memory project↔commit | `commands/vcs.rs:226-246` |
| `octavius_vcs_switch_branch` | Dirty guard, then switch + hydrate; `None` for empty branch | `commands/vcs.rs:250-302` |
| `octavius_vcs_create_branch` | Name/from/color | `commands/vcs.rs:306-319` |
| `octavius_vcs_restore_version` | Restore (in place or forward) + hydrate | `commands/vcs.rs:323-344` |
| `octavius_vcs_preview_version` | Read-only snapshot → JSON | `commands/vcs.rs:348-357` |
| `octavius_vcs_historical_export` | Queues a native export from a historical snapshot without touching live state | `commands/vcs.rs:362-418` |
| `octavius_vcs_combine_branches` | **Requires** `expected_head_commit_id` (stale-head rejection) | `commands/vcs.rs:427-476` |
| `octavius_vcs_create/delete/list/update/unprotect_milestone` | Tag management | `commands/vcs.rs:480-510, 837-842, 913-940` |
| `octavius_vcs_rollback_branch` | Rollback + hydrate | `commands/vcs.rs:514-534` |
| `octavius_vcs_scan_recovery` / `recover_candidate` / `discard_recovery_candidate` / `trigger_recovery_snapshot` | Crash-recovery session handling with debounce (5 s) and max wait (30 s) | `commands/vcs.rs:538-665` |
| `octavius_vcs_revert_commit` / `cherry_pick` | Typed `Published`/`Conflict` responses | `commands/vcs.rs:805-833` |
| `octavius_vcs_render_dependency_manifest` / `verify_render_dependencies` | Deterministic render manifest and filesystem/hash verification | `commands/vcs.rs:847-894` |
| `octavius_vcs_history_page` | Paginated DAG-index history | `commands/vcs.rs:899-909` |
| `octavius_vcs_verify_integrity` / `garbage_collect` | Maintenance | `commands/vcs.rs:944-962` |
| `octavius_vcs_list_blocking_transactions` / `abandon_conflict` / `resolve_conflict` | Blocked-repository recovery UX | `commands/vcs.rs:966-1038` |

Error taxonomy is stable and string/category based: `stale_head`, `conflict_rejected`,
`invalid_operation`, `not_found`, `internal`, plus `concurrent_cas`, `working_tree_dirty`,
`branch_mismatch`, `permission_denied`, `recovery_required`, `conflict_blocking`
(`commands/vcs.rs:667-736`).

Desktop integration details:

- VCS can be compiled out: `ensure_vcs_engine` returns "Octavius built-in VCS is
  disabled in this build" when `VCS_ENABLED` is false
  (`apps/desktop/src-tauri/src/state/core.rs:572-575`).
- Project file persistence is a single choke point using `atomic_write`
  (`commands/vcs.rs:76-94`). Several commands deliberately persist **before** hydrating
  live state (RS-2/RS-3/RS-4 comments at `commands/vcs.rs:148-152, 178-190, 276-290,
  564-583, 984-999, 1020-1029`).

### 2.13 Failure modes (evidence-backed)

| Failure | Behaviour | Evidence |
|---|---|---|
| Working tree dirty | Switch/rollback refused; desktop switch also refuses on in-memory revision mismatch | `operations/branch.rs:64-83`; `operations/history.rs:168-179`; `commands/vcs.rs:258-268` |
| Stale HEAD during combine | `WouldBlock` → `stale_head`, nothing mutated | `operations/combine.rs:55-64`; `commands/vcs.rs:687-726` |
| Ambiguous/unrelated merge base | Refused, no arbitrary tie-break | `operations/combine.rs:77-99` |
| Refs CAS race | `RefsManifestCasMismatch` → `concurrent_cas` | `refs_manifest.rs:393-438` |
| Crash mid-publication | Recovery classifies from durable before/target evidence; `Inconsistent` is never auto-"fixed" | `refs_publication.rs:340-380` |
| Corrupt journal | Blocks mutations and open until repaired | `transaction/manager.rs:150-175, 581-592` |
| Metadata present, refs missing | `MissingRefsManifest`, refuse open | `repository/mod.rs:169-185` |
| Prior-use evidence, metadata missing | `DataLossPrecondition`, refuse init | `repository/mod.rs:81-105, 115-164` |
| Incomplete migration | Refuse open until recovery | `repository/mod.rs:237-244` |

---

## 3. Connector pipeline

### 3.1 What it is

`@octavius/connector` is a standalone TypeScript library (private, MIT, ESM) that turns
an **ExportSnapshot** from Octavius Studio into an interchange package for **Premiere
Pro** and **DaVinci Resolve**: FCP7 XML (`project.xml`), SRT captions, and an
authoritative `manifest.json`. It "never imports from video-editor" and does no I/O
itself (`connector/README.md:1-25`; `connector/src/index.ts:1-13`;
`connector/package.json:2-5`).

It is wired into the product: `apps/editor-ui` depends on
`"@octavius/connector": "link:../../connector"` (`apps/editor-ui/package.json:60`), and the
editor adapter calls it for export (`apps/editor-ui/src/features/editor/interchange/adapter.ts`).
The Rust runtime side also implements connector package/bake jobs
(`rust/export/crates/runtime/src/package_job.rs`; protocol constants
`CONNECTOR_PACKAGE_SUBMIT` / `CONNECTOR_BAKE_SUBMIT` at
`rust/export/crates/protocol/src/lib.rs:33-34`).

### 3.2 Pipeline

```
ExportSnapshot
  → classify()            TransferPlan (every object gets exactly one decision)
  → buildBakeGroups()     overlap-merged render groups
  → buildXmeml()          project.xml (FCP7 XML v5)
  → buildSrt()            captions.srt (caption clips only)
  → buildManifest()       manifest.json (audit layer)
  → buildPackage()        in-memory file map + manifest + summary
  → adapter.ts            runtime package (media/baked) or client-side ZIP fallback
```

Evidence: `classifier.ts:36-111`; `package-builder.ts:42-92`; `adapter.ts:75-201`.

### 3.3 Classification rules

Every object receives exactly one of `NATIVE | TRANSLATE | BAKE | MANUAL`, with a
machine reason, human detail and confidence; `assertPlanCoverage` enforces the
invariant and throws on violation (`connector/src/utils/validation.ts`, invoked at
`classifier.ts:109`).

| Rule | Decision | Evidence |
|---|---|---|
| Caption clip | `BAKE` (CLIP_BAKE, alpha) + `TextPlan{representation:"both"}` (SRT + visual) | `classifier.ts:129-157` |
| Text / motion-graphic | `BAKE` (CLIP_BAKE, alpha), `representation:"baked"` | `classifier.ts:159-186` |
| Shape, colormatte, adjustment, overlay | `BAKE` (OVERLAY_BAKE for adjustment/colormatte, else CLIP_BAKE) | `classifier.ts:188-212`; `rules.ts:35-43` |
| Custom or feathered mask | `BAKE` (OVERLAY_BAKE) | `classifier.ts:214-236`; `rules.ts:45-58` |
| Time-remap keyframes | `MANUAL` + warning | `classifier.ts:238-256`; `rules.ts:71-85` |
| Non-translatable enabled effect | `BAKE` | `classifier.ts:258-284` |
| Bezier/ease keyframes | warning `BEZIER_LINEARIZED`, still transfer | `classifier.ts:286-300` |
| Transform or translatable effect | `TRANSLATE` | `classifier.ts:303-326` |
| Plain cut | `NATIVE` | `classifier.ts:328-337` |
| Translatable transition family/kind | `TRANSLATE` → Cross Dissolve | `classifier.ts:340-366`; `rules.ts:21-32` |
| Shader/custom transition | `BAKE` (TRANSITION_BAKE, alpha) | `classifier.ts:368-413` |

Translatable effects are a fixed allowlist: brightness, contrast, brightness-contrast,
saturation, blur, gaussian-blur, crop, volume, audio-volume (`rules.ts:7-18`).

### 3.4 Writers / outputs

- **xmeml** (`writers/xmeml-writer.ts`): FCP7 XML v5 with `sequence`, video/audio groups,
  ordered tracks, `clipitem`s with `start/end/in/out`, `file` + `pathurl`, `sourcetrack`,
  A/V `link` blocks using per-mediatype 1-based track indices, `transitionitem` Cross
  Dissolve, Motion/Opacity/effect filters, NTSC-aware timebase (`xmeml-writer.ts:24-211`).
  Limitations stated in code: keyframes are **not** emitted in V1
  (`xmeml-writer.ts:279-283`); clips on deleted tracks silently fall back to the first
  video track (`xmeml-writer.ts:62-70`).
- **SRT** (`writers/srt-writer.ts`): caption clips only, sorted by time, `formatSrtTime`.
  A `wordLevel` option is declared but ignored (`srt-writer.ts:11-16`).
- **Manifest** (`types/manifest.ts`): `connector.manifest/1` with connector/snapshot
  identity, timeline facts, deduplicated media entries (`mediaId`, `packagePath`),
  bake entries, per-object transfer decisions, text plans, warnings, summary, and
  reserved import/export slots (`manifest.ts:10-90`).
- **Media map** (`package/media-map.ts`): SHA-256 identity is canonical; package path is
  always `media/<hash8>_<sanitized basename>`, deduplicated per media id
  (`media-map.ts:1-49`).

### 3.5 Transfer plan and packaging

`TransferPlan` is the conceptual centre: destination, timeline facts, decisions,
convenience id lists, bake groups with `[from,to)` windows and handles (default 24),
text plans, warnings and counters (`types/transfer-plan.ts:71-104`).

`buildPackage` emits `project.xml` + `manifest.json` (+ `captions.srt` when non-empty)
and a stable root name; media and baked entries are declared but their bytes are fetched
by the caller (`package-builder.ts:42-92`). The editor adapter then either:

1. stages assets through the native runtime, submits bake jobs (ProRes 4444 alpha,
   pruned snapshots), submits a runtime package job and downloads the ZIP
   (`adapter.ts:93-150, 154-187`), or
2. falls back to a client-side JSZip containing only XML/SRT/manifest/README
   (`adapter.ts:42-73, 189-200`).

### 3.6 Compatibility matrix

The "M5" suite encodes 5 archetypes × 2 NLEs: simple cuts native, transforms translate
to Motion/Opacity, text/caption bake + dual SRT, dissolve translate vs shader transition
bake, translatable vs baked effects (`connector/tests/compatibility-matrix.test.ts:27-113`).
The "M1 gate" suite asserts NTSC timebase mapping (23.976→24, 29.97→30, 59.94→60, all
`ntsc TRUE`), ms→frame rounding, source/timeline in/out, track ordering, A/V link
namespaces, flip/transform parameters, transition placement, sanitized path URLs,
`pathurl == manifest.packagePath` invariant, and structural compatibility against
`fixtures/premiere-reference.xml` / `resolve-reference.xml`
(`connector/tests/m1-gate.test.ts:23-255`).

These are **contract tests over generated XML**, not real imports into Premiere or
Resolve. Real-NLE import verification is **UNKNOWN / not evidenced in this scope**.

---

## 4. Tools inventory

| Tool | What it does | Product or dev? | Evidence |
|---|---|---|---|
| `tools/typography-bench` | Isolated typography qualification prototype: equivalent-workload paint benchmark (tiny-skia vs ab_glyph), Devanagari variable-font coverage, gradients, strokes/glow, animated 60-frame loop; also Skia GL/WGPU harnesses and Python image-diff scripts | **Dev tooling** ("NOT production code", own workspace, pinned offline crates) | `tools/typography-bench/src/main.rs:1-3`; `Cargo.toml`; `src/bin/skia_gl.rs:1-3` |
| `tools/text-subtitle-qc` | External QC/tracking harness for the Text/Subtitle workstream: slice scope validation, structural contract checks, TS test orchestration, append-only JSONL evidence ledger, generated track report; plus two Rust probe crates (native render probe, export fidelity probe) and the caption-template-suite generator | **Dev/QA tooling**; Python explicitly "never product runtime" | `tools/text-subtitle-qc/text_qc.py:1-24`; `contracts.json` `rules.pythonRole`; `txt030-native-probe/src/main.rs:1-13`; `txt031-export-probe/src/main.rs:1-8`; `generate-template-spec.ts:1-29` |
| `tools/dead-code-removal` | Strict manifest-driven dead-code **quarantine** (never hard delete): dry-run default, `--apply --confirm <token>`, SHA-256 re-verification of all targets before moving, importer-checked TS candidates, restore from move log; phase manifests and phase-2 edit scripts | **Dev tooling** | `tools/dead-code-removal/remove_dead_code.py:1-13, 24-87`; `manifest-phase1.jsonl` (5,093 lines); `manifest-phase1.jsonl.blocked.json` |

Notable tooling facts:

- The typography bench is not part of the product build (own `[workspace]`,
  `Cargo.toml:1-2`), uses raw Win32/WGL FFI for the GL harness (Windows-only), and reads
  editor fonts from the repo by relative path.
- The text QC harness maintains per-slice verification dimensions
  (`source`, `unit`, `contract`, `runtime`, `visual`); a slice closes only when every
  applicable dimension's latest record is `pass` (`text_qc.py:47-93`).
- The dead-code manifests are point-in-time snapshots with hashes; the blocked manifest
  lists TS candidates that still have test importers (e.g. `browser-agent/grouping.ts`,
  `bridge/native-cache-client.ts`) and therefore must not be moved.

---

## 5. Specs & capabilities

### 5.1 `specs/canonical-text-schema` (declares)

- **The single source of truth for text evaluation**: both the TypeScript and Rust
  evaluators are independent implementations that must serialize identical Canonical
  JSON; renderers consume only the resolved form (`canonical.schema.json:1-8`).
- Three JSON Schemas (draft-07): `canonical.schema.json` (layout + typography + words),
  `canonical-typography.schema.json`, `canonical-word.schema.json`; schema versioning
  policy is major = breaking, minor = additive, patch = docs/tests
  (`canonical.schema.json:26-48`).
- **Feature registry**: every editor key must be registered before it is rendered or
  evaluated; unregistered keys must fail validators, never be silently ignored
  (`feature-registry.json:1-4`).
- **Container contract (F3)**: glyph paint is materialized on every word; box/background
  is word-scoped only when genuinely word-scoped (`CONTRACT.md:31-99`, status CLOSED).
- **17 fixture/golden families** (animation, color-opacity, composite, effects, layout,
  state, typography, word-level) plus a 24,432-line caption-template suite and
  performance budgets.
- **Gap audit**: capability matrix per technology, baseline failures, F3 closure with
  final parity claimed at 71/71 fixtures and 30/30 templates
  (`gap-audit.md:5-19, 61-81`). The document is internally inconsistent: a later
  "Full-suite final state" section still reports "a single open contract decision
  (F3, 18 samples)" (`gap-audit.md:113-118`), contradicting the certified section
  (`gap-audit.md:108-112`). Treat the stale section as a documentation defect.
- **Export plan**: approved technology pipeline, phases and verification strategy
  (`typography-export-plan.md:1-135`).

### 5.2 `specs/capish-replica` (declares)

A reverse-engineered competitive blueprint of Capish Studio (`capish.in/editor`):
tech stack (React/Vite, Supabase, WebCodecs via mediabunny, MediaPipe selfie
segmentation, RNNoise), asset origins, preset counts (72 templates, 31 in / 47 out
transitions, 7 3D presets, 4 video effects, 72 SFX, 3 music tracks, 8 audio presets,
4 voice profiles), the exact 7-layer preview compositing stack, masking pipeline,
performance tricks and an export/timeline overview
(`specs/capish-replica/README.md:1-53`; `ARCHITECTURE_AND_MASKING.md:7-75`). It also
contains `presets-catalog.json` and `caption-motion-schema.json` (full JSON Schema for
caption templates, motion FX, transitions, 3D transforms and audio/voice settings).
This is **reference research**, not a product component.

### 5.3 `capabilities/effects.json` (declares)

Version-1 capability table with **10 transitions** (CrossDissolve, Fade,
AdditiveDissolve, NonAdditiveDissolve, FilmDissolve, …), each declaring execution
(`CpuAndGpu`), profile, alpha mode, mask/keyframe support, preview/export availability,
fallback and cacheability (`capabilities/effects.json:1-60`). It is a generated source:
consumers are `apps/editor-ui/src/features/editor/capabilities/generated.ts` and
`rust/export/crates/preflight/src/capability/generated.rs`, both marked `@generated`.
Notable: the file declares transitions only in the entries observed; whether effects
entries exist elsewhere in the file is **UNKNOWN** (only the head was read, and the
parsed top-level property list showed `version` and `transitions`).

---

## 6. Defects / stubs / risks

| # | Severity | Defect | Evidence |
|---|---|---|---|
| 1 | Medium (latent) | `CompressionCodec::Zstd` is not zstd: both compression and decompression route to gzip. A genuinely zstd-encoded object would be unreadable, and the enum claims support it does not have. | `objects.rs:26-45`; `repository/reader.rs:180-219` |
| 2 | Low | `CommitObject::create` computes the id with `unwrap_or_default()`: a serialization failure silently yields an empty commit id instead of an error. | `objects.rs:213` |
| 3 | Medium | `verify_integrity` does not verify commit→snapshot references, summaries, `refs.json` generation/hash, or the transaction journal, although the Tauri command doc says it verifies "object, reference, and transaction journal integrity". | `maintenance/integrity.rs:19-144` vs `commands/vcs.rs:942-949` |
| 4 | Medium | GC counts objects as `pruned_*` and ignores `remove_file` errors (`let _ =`), so the report can claim deletions that failed. | `maintenance/gc.rs:127, 155, 185, 220` |
| 5 | Low | `vcs_cli` hardcodes a machine-specific project directory and project id. | `bin/vcs_cli.rs:17-18` |
| 6 | Low/design | Save deduplicates only against the current HEAD; identical content saved after an intervening commit creates a new commit (snapshot bytes are still deduplicated at object level). | `operations/save.rs:72-85` |
| 7 | Low | Switching to a branch with no commit returns `None`; the desktop command then leaves the previous branch's content in the user working file without persisting anything. The in-memory project is also not replaced. | `commands/vcs.rs:297-300`; `operations/branch.rs:132-148` |
| 8 | Low (docs) | `gap-audit.md` simultaneously claims F3 closed/71-of-71 and F3 open with 18 samples. | `gap-audit.md:61-81` vs `113-118` |
| 9 | Low | Connector README advertises "word-level timings" for SRT, but the writer's `wordLevel` option is unused and cues are per caption clip. | `connector/README.md:22`; `connector/src/writers/srt-writer.ts:11-16` |
| 10 | Known limitation | xmeml V1 does not emit keyframes; static filter values only. | `connector/src/writers/xmeml-writer.ts:279-283` |
| 11 | Low | `hasComplexTransform` is a stub that always returns false. | `connector/src/classifier/rules.ts:60-69` |
| 12 | Medium (product UX) | Client-side ZIP fallback contains no media or baked files, so baked text/effects arrive as missing media in the NLE until runtime packaging/baking succeeds. This is disclosed in the generated README.txt. | `apps/editor-ui/.../interchange/adapter.ts:42-73, 189-200` |
| 13 | Low | `connector/dist` build output is present in the tree alongside `src` (checked-in artifacts). | `connector/dist/**` |
| 14 | Low | Typography bench is Windows-only (raw Win32/WGL FFI) and path-dependent on the repo layout; fine for a dev tool, not portable. | `tools/typography-bench/src/bin/skia_gl.rs:1-16` |
| 15 | Info | `octavius-vcs` repo schema is initialized as version 1 (`repo_schema_version: 1`) while a v1→v2 migration runner targets version 2. Which version fresh repos are expected to end at is a product decision not resolved in source alone. | `repository/mod.rs:212-217`; `migration/v1_to_v2.rs:34-48` |

---

## 7. Test evidence (what exists, not what passed)

| Suite | Evidence | Classification |
|---|---|---|
| `octavius-vcs` unit + integration | 627 `#[test]` attributes across the crate; 77 top-level integration test files and 27 nested suite files covering acceptance, crash/concurrency/recovery matrix, merge matrices, relationships, schema temporal validation, storage refs lifecycle | **Integration-tested in source**; results not re-run here |
| Desktop VCS bridge | `apps/desktop/src-tauri/src/tests/vcs_command_path_tests.rs` exercises restore, combine stale-head, rollback dirty guard, recovery candidate validation, revert/cherry-pick, switch dirty guard, save failure contracts, resolve/abandon conflict | **Integration-tested in source** |
| IPC boundary | `tests/ipc_boundary_tests.rs` verifies registered command surface and argument validation | **Contract-tested** |
| Connector | 6 test files, 56 cases: classifier, bake helpers, manifest, xmeml, compatibility matrix, M1 gate | **Contract-tested** (generated XML, not real NLE import) |
| Text QC harness | `contracts.json` declares 7 slices TXT-000…TXT-007; `last-test-TXT-00x.json` artifacts exist; ledger/report live under `docs/text-subtitle-workstream/` | **Harness-implemented**; pass/fail not re-verified |
| Typography bench | No assertions; prints a JSON report | **Not a test** (qualification prototype) |

Nothing in this pass executed tests or builds, by mission constraint. Claims like
"71/71 parity" come from specification documents, not from this inspection.

---

## 8. Open questions

1. **Scale numbers**: `scale_bench` exists, but no committed results were found in the
   inspected scope. What are the measured save/load/merge times at 5,000 clips?
2. **Zstd intent**: is true zstd support planned (the enum and docs imply it), or should
   the variant be removed?
3. **Repo schema target**: fresh repositories initialize at schema 1 while the migration
   targets 2. When is v2 expected to become the default, and does the desktop ever call
   `migrate_v1_to_v2`? (The command surface does not expose migration.)
4. **Empty-branch switch**: should switching to a commit-less branch clear the working
   file and hydrate an empty project instead of returning `None`?
5. **Real-NLE compatibility**: the connector's compatibility is asserted against
   generated XML and reference fixtures. Has a real Premiere/Resolve import been
   verified for the current writer output? (The M1 gate only simulates it.)
6. **Connector in the shipped product**: the editor adapter and Rust runtime package job
   exist, but whether the runtime `package.submit`/`bake.submit` path is enabled by
   default in the shipped desktop build is **UNKNOWN** from this scope.
7. **Integrity contract**: should `verify_integrity` be extended to commit→snapshot
   edges and transaction journals to match its Tauri documentation?
8. **VCS default**: `VCS_ENABLED` is a compile-time switch. Which shipped targets have it
   on?
