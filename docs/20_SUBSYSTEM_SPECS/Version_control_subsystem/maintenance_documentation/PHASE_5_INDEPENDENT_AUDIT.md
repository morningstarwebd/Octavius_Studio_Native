# Octavius Studio VCS — Phase 5 (Storage and Scale) — Independent Audit

**Date:** 2026-11-09 · **HEAD:** `189f806e36f6b8b1659f32c3699ac0224753dc97` · **Auditor:** independent Phase 5 auditor (did NOT implement Phase 3/4/5) · **Mandate:** verify against source; do not fix; do not expand scope; single output file (this document).

**Verdict: PASS WITH ADVISORIES.** No CRITICAL and no HIGH findings. The fail-closed core (chunked-reconstruction hash verification, interrupted-write semantics, GC roots and pre-deletion aborts, DAG-index rebuild fail-closed on missing parents, dry-run zero-deletion) is implemented and exercised by passing tests, and this session re-measured the full suite and benchmarks with matching results. Three MEDIUM findings (GC ancestry trusts a derived, under-validated index; chunk-sweep validation runs after earlier deletions; a repaired GC test never runs for lack of `#[test]`) and several LOW/INFO advisories are listed below. **Acceptance is NOT granted here — acceptance remains the directive session's recorded decision.**

Nothing in this document is an acceptance statement. Implementation is uncommitted (`git diff --cached --stat` empty; nothing staged/committed/pushed; confirmed this session).

---

## 1. Verification matrix (evidence = source reads + commands run this session)

| # | Check | Evidence (file:line) | Result |
|---|---|---|---|
| A1 | Writer order chunks(fsync) → manifest(fsync) LAST | `src/objects_chunked.rs:155-170` (chunks written 155-162; manifest written 164-169 via `octavius_format::atomic_write` which does `sync_all` + atomic rename; `octavius-format/src/atomic.rs:45-74`) | ✅ PASS |
| A2 | Chunk reuse (unchanged sections never rewritten) | `objects_chunked.rs:157-159` `if path.exists() { continue }`; manifest skip-if-exists `:167-169` | ✅ PASS |
| A3 | Reconstruction self-verifies fully-hashed bytes | `build_chunked` 88-95 (rebuilt bytes must hash to the snapshot id); `read_chunked_snapshot` reassembles 235-243 and requires `sha256 == hash` `:237` else `IntegrityViolation`; per-chunk verify 212-218; size match 219-224; total match 228-233; sorted entries 200-204; schema/format/identity 187-199 | ✅ PASS |
| A4 | Bounded reads / bomb limits | `MAX_MANIFEST_BYTES = 4 MiB` `:28`, bounded `read_bounded_file` `:183`; `MAX_CHUNK_COMPRESSED_BYTES = 64 MiB` `:29`, chunk read `:210`, `decompress_bounded` `:211` | ✅ PASS |
| A5 | Chunked fallback to legacy on chunked-write failure (save) | `operations/save.rs:73-89` (`eprintln!` + legacy `SnapshotObject::new` + `repo.write_snapshot`) | ✅ PASS |
| A6 | Chunked fallback to legacy on chunked-write failure (combine / delta_apply) | `operations/combine.rs:199-215`; `operations/delta_apply.rs:255-271` | ✅ PASS |
| A7 | No production snapshot writer bypasses CAS/gate | Gate-then-transaction-then-write in save.rs:36-89, combine.rs:180-215, delta_apply.rs:233-271 (`validate_publication_gate` first). Other writers are migration (`migration/v1_to_v2.rs:163`) and tests only (`generation_invariants_test.rs:89`, `validation_boundaries.rs:144`) | ✅ PASS (migration pre-existing, by design) |
| A8 | Chunked reads on restore/preview/e2e/journey paths | Single funnel `read_snapshot_object` (`repository/reader.rs:267-303`), chunked-first 269-271; `preview_and_restore_read_chunked_storage` passes; `e2e_lifecycle_test`, `user_journey_e2e`, `e2e` and save-lifecycle paths pass (all exercised via chunked reads) | ✅ PASS |
| A9 | Synthetic in-memory `SnapshotObject` (call sites unchanged) | `objects_chunked.rs:245-255` | ✅ PASS |
| A10 | Legacy `.snap` fallthrough retained | `reader.rs:272-303` legacy path after chunked miss | ✅ PASS |
| A11 | `verify_integrity` understands manifests/chunks | `maintenance/integrity.rs:93-117` (2b block; `repo.read_snapshot` hash round-trip) | ✅ PASS |
| A12 | GC understands manifests/chunks (chunk anchor = surviving manifests) | `maintenance/gc.rs:100-122` (manifests), `:184-215` (chunks), `collect_all_referenced_chunks` `:242-256` | ✅ PASS (see M-2) |
| B1 | Manifest tamper test passes | `tests/chunked_snapshot_test.rs` `manifest_tampering_fails_closed` — ran ok | ✅ PASS |
| B2 | Missing chunk test passes | `missing_chunk_fails_closed_with_typed_error` — ran ok | ✅ PASS |
| B3 | Interrupted write fail-closed test passes | `interrupted_chunked_write_is_fail_closed_until_manifest_completes` — ran ok (chunks-only write → typed error; subsequent normal save succeeds) | ✅ PASS |
| B4 | input_hardening retargeted to manifest AND chunk | `tests/input_hardening_test.rs:52-80` truncates manifest → err; truncates one chunk → err; restores → ok. 10/10 tests ok | ✅ PASS |
| C1 | Dedup evidence (sub-linear growth) | Fresh measurement this session (bin output): repo 481,515 B/253 files (50) → 580,372 B/253 files (500) → **798,396 B/149 files (5,000)**; snapshot bytes 55,250 → 479,201 → 4,754,638 (linear in project size); repo growth 50→5,000 is +66% while project is +8,600%. `objects/chunks` fanout layout confirmed in source (`objects_chunked.rs:56-59`) and exercised by chunked tests (`chunked_save_avoids_rewriting_unchanged_sections`, asserts >5 chunks and delta ≤ 3 on a one-clip edit — passed) | ✅ PASS |
| C2 | GC collects orphan chunks, keeps referenced chunks | `gc.rs:184-215` re-scans manifests after the manifest sweep; chunks kept iff referenced by a surviving manifest; test `gc_collects_orphan_chunks_but_keeps_reachable_sections` asserts `pruned_chunks >= 1` and v1 survives (gc_scale_test.rs:219) — passed | ✅ PASS |
| D1 | DAG index validation rules at load | `src/dag_index.rs:181-244`: format magic `:187`, schema `:190`, count==entries==on_disk `:193,196-213`, strictly-(seq,id)-sorted (non-strict `<=`, `:240-243`), every ref head present — branches `:217-223`, detached HEAD `:224-229`, milestones `:230-234`, safety refs `:235-239`; size cap 64 MiB `:24` | ✅ PASS (see M-1, L-3 for gaps) |
| D2 | Rebuild fail-closed (missing parent aborts) | `rebuild_dag_index` parent-existence loop `dag_index.rs:142-154`; unreadable object aborts `:129-131`; test `missing_parent_blocks_index_rebuild` passed; `corrupted_index_is_rebuilt_never_trusted` passed (garbage/schema bump/missing ref head → rebuilt) | ✅ PASS |
| D3 | History page deterministic order | `history_page` first-parent + sort (seq DESC, commit_id ASC) `dag_index.rs:71-92`; test `history_page_is_stable_and_paginates` passed ("newest first", byte-stable, unknown anchor → empty page) | ✅ PASS |
| D4 | ancestors == CommitDag sets | Test `index_ancestors_agrees_with_engine_dag` (compares `all_ancestors` vs `CommitDagIndex::ancestors`) — passed | ✅ PASS |
| D5 | Engine APIs exposed | `lib.rs:164-183` `dag_index()` / `history_page()`; re-exported `lib.rs:35` | ✅ PASS |
| D6 | GC ancestry consumes the validated index | `maintenance/gc_roots.rs:33-34` (`load_dag_index`); all expansion `:37-114` via `expand_with_ancestors` → immutable index ancestors `:142-152`; merge MCA keeps its own path (no `dag_index` references under `src/merge/`) | ✅ PASS |
| E1 | Roots coverage: branches / detached / milestones / safety (manifest + rollback projection dir) / active leases (commit+snapshot pins) / active transaction views | `gc_roots.rs:37-57` (branches, detached, milestones, safety manifest), `:60-73` (safety projection dir), `:75-99` (leases, expiry by `expires_at`), `:101-114` (transaction active views: before/target heads + `target_project_hash` snapshot pin) | ✅ PASS (see M-4) |
| E2 | Reachable-commit read failure aborts before any deletion | `gc_roots.rs:117-132` — every reachable commit re-read via `repo.read_commit`; any error → Err; GC sweep begins only after `collect_roots` returns (gc.rs:56-57). Missing parent → `load_dag_index` errors → roots fail → no deletions | ✅ PASS (see M-2 for the post-deletion re-scan gap) |
| E3 | Dry-run lists ≤128 `<kind>:<id>` candidates and deletes nothing (incl. expired leases) | `WOULD_PRUNE_CAP = 128` (`gc.rs:29`, `:84-88`); `would_prune` format `<kind>:<id>`; deletions gated on `!dry_run` everywhere (`:116,144,174,206`); lease pruning additionally gated `:218`; test `dry_run_lists_candidates_and_deletes_nothing` passed | ✅ PASS (see L-1 for chunk under-report) |
| E4 | Chunk sweep only against surviving manifests | `gc.rs:184-215` + `collect_all_referenced_chunks:242-256` (union over manifests present at sweep time, fail-closed on unreadable survivor) | ✅ PASS (ordering caveat M-2) |
| E5 | Idempotency | Second pass prunes 0 — test `gc_is_idempotent_on_repeat_runs` passed | ✅ PASS |
| E6 | Concurrency (cross-process lock; GC rejected while child holds lock) | Test bin `cross_process_lock_test` ran **4/4 ok**, incl. `test_cross_process_gc_rejected_while_child_holds_lock` | ✅ PASS |
| F1 | `scale_bench` compiles and runs as a bin | `src/bin/scale_bench.rs` (265 lines); built release in 49 s; run this session: `cargo run --release --bin scale_bench -- "50,500,5000"` | ✅ PASS |
| F2 | Current measured numbers (this session, release, Windows, Instant; n=15 ≤500 clips, n=7 at 5,000; GC n=2–3; reopens n=3) | See §4 for full table | ✅ MEASURED |
| G1 | Registry still 17 adapters, panic-on-collision | `adapter/mod.rs:81-107` (17 distinct adapters, `register(...).expect(...)` at `:102-104`); ownership uniqueness fail-closed at `adapter/registry.rs:73-99`; production gate `validate_all` is on every save (`operations/mod.rs:115-135`) | ✅ PASS |
| G2 | 120 schema-owned paths, 0 collisions | Statically re-counted this session (adapter-owned statics: inline 29 + schema/* 91 = **120**). Registration panics on `DuplicateSchemaPath`/`DuplicateAdapter` (`registry.rs:75-89`); full suite runs the registry on every save — 0 collisions | ✅ PASS |
| G3 | Tier-10 = 13 adapters | `write_order` = 10 in exactly audio/caption/clip_transform/color_grading/effect/fonts/keyframe/library/markers/mask/media/text/transition (13); tier 0: clip/project/sequence/track; `traits.rs:163` default unused | ✅ PASS |
| G4 | F-4: no production callers of adapter `merge`/`plan_restore` | Grep across `src/{operations,maintenance,repository,merge,migration}` + top-level: **zero** hits (only `src/adapter/*` definitions and tests call them) | ✅ PASS (holds) |
| G5 | F-12: restore arms fail-closed; nothing new added by Phase 5 | Phase 5 adds no adapter code and no restore arm (new files: `objects_chunked.rs`, `dag_index.rs`, `maintenance/gc_roots.rs`, `bin/scale_bench.rs` only). Suite's restore tests all pass | ✅ PASS (holds) |
| G6 | Revert/cherry-pick/manifest/Tauri command surface intact | `operations/mod.rs:8` re-exports `cherry_pick_commit`/`revert_commit`/`DeltaResult`; render manifest surface intact (`build_render_manifest` etc.); `apps/desktop/src-tauri/src/commands/vcs.rs` diff deletes exactly 1 comment line, otherwise additive; `app.rs` +5 additive; `delta_apply_test`, `e2e_lifecycle_test` pass | ✅ PASS |
| G7 | `storage_integration_test` repair = new fixtures writing correct-sha commits, not a semantic change | `tests/storage/reference_lifecycle.rs:247-259` (`write_test_commit`, id = `sha256_hex(payload)`); no GC/reader/library behavior changed for it; pre-existing `{}`-fixtures remain only in non-GC safety-ref tests (`:167-198`, GC not involved). **Caveat:** the GC test that uses the repaired fixtures never runs — see M-3 | ✅ PASS with M-3 |
| H1 | Full suite measurement (fresh) | `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format` — summed: **70 test binaries, 692 passed / 0 failed** | ✅ PASS (expected 692/0 — exact match) |
| H2 | Line limits (fresh) | `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs` → **203 scanned / 190 compliant / 13 warnings / 0 violations** (exact list §6) | ✅ PASS (expected 203/190/13/0) |
| H3 | HEAD / git state | `git rev-parse HEAD` → `189f806e36f6b8b1659f32c3699ac0224753dc97`; `git diff --cached --stat` → **empty**; untracked Phase 3–5 docs; nothing staged | ✅ PASS |
| H4 | Advisory warnings in new tests | `gc_scale_test.rs:4` unused import `RepoLock` (also `:11` dead fn `head_id`); `chunked_snapshot_test.rs` unused imports; `reference_lifecycle.rs:243` dead `repo_root` — see L-2 | ⚠ cosmetic |
| I1 | PHASE_5_1 design doc vs source | Chunk path, manifest `required` field, error-type name, `count ≥ 1`, chunk-layout: **4 mismatches** — see L-4 | ⚠ doc stale |
| I2 | PHASE_5_BENCHMARK_RECORD vs re-measurement | Corroborated within noise (e.g. save p50 64.2 vs 60.3 / 114.4 vs 114.0 / 933.7 vs 918.7; repo/snapshot bytes near-identical); record honestly disclaims targets/hardware scope | ✅ PASS |
| I3 | Master checklist / INDEX not yet updated | VCS_MASTER_IMPLEMENTATION_CHECKLIST.md:272-278 Phase 5 boxes unchecked; Phase 5 docs not cross-linked in INDEX_AND_HANDOVER.md. Per mandate: directive session's next step — noted, not blocking | ⚠ noted |

---

## 2. What was measured / re-run vs what was read

Re-measured (fresh, this session): full suite (692/0), line-limit scan, `cargo run --release --bin scale_bench -- "50,500,5000"` (full JSON in §4), 17-adapter registry membership (static + suite behavior), 120 schema-path ownership (static recount), tier-10 membership (static), F-4 (grep), cross-process lock tests (4/4), HEAD and index emptiness.

Read only (not independently re-derived): semantic equivalence of reconstruction vs `canonicalize_project` beyond the hash-equality gate (equality is enforced, definition trusted); Phase 3/4 unrefactored internals (merge/presence logic); tamper-resistance of chunks under fault injection (crash tests pre-existing; accepted as evidence as before).

---

## 3. Findings

### CRITICAL
None.

### HIGH
None.

### MEDIUM

**M-1 — GC ancestry trusts the derived index without parent-existence validation.**
`src/dag_index.rs:181-244` (`parse_and_validate`) checks format/schema/count/sortedness/ref-heads but **never verifies that every entry's `parents` exist in the index's id set**. Rebuild (`:142-154`) fails closed on missing parents, but a load that returns Ok — e.g. a single-bit corruption or local edit that keeps JSON valid, length under 64 MiB, entries sorted, ref-heads present, and `count == on_disk` — is accepted, and `GC` computes a silently wrong (too small) ancestor set from it (`gc_roots.rs:142-152`). Step-7 `read_commit` (`gc_roots.rs:117-132`) cannot detect this, so a **false-positive reachability** outcome (unreachable-but-live commit/snapshot/chunk deletion in a live GC run, past grace) is achievable in principle. Precondition: write access to `objects/dag-index.json` with format/schema/count preservation, or undetected bit-flip in a `parents` array. Cheap remedy exists (validate every parent id against the entry set on load → rebuild), but **this auditor fixes nothing**; recorded as advisory. Not HIGH only because exploitation/corruption is narrowly constrained; the design's own fail-closed promise argues it deserves priority treatment.

**M-2 — Chunk re-scan validation runs after the earlier sweeps have already deleted files.**
In a live run, 8a (manifests), 8b (legacy snapshots), 8c (commits) delete first (`gc.rs:100-182`); the fail-closed re-scan of surviving manifests (`collect_all_referenced_chunks`, `:187`, `:242-256`) happens only at 8d. If a *surviving* (reachable) manifest is unreadable, GC returns `Err` — after having already deleted other objects (manifests/snapshots/commits past grace). That contradicts the documented contract "any unreadable or missing object aborts the pass BEFORE any deletion happens" (`gc.rs:1-6`, `gc_roots.rs:1-8`) for the manifest class. Deleted objects are still unreachable candidates past grace, so integrity of live data is not shown to be at risk here — but the pass can end in a hard error with partial deletions already performed and no `would_prune` report. Availability/incident-handling concern; contract violation.

**M-3 — The `storage_integration_test` fixture repair is never executed; its GC-semantics test is inert.**
`tests/storage/reference_lifecycle.rs:261` — `test_gc_milestone_reachability_protected_and_unprotected_across_reopen` has **no `#[test]` attribute** and is never run; the repaired self-hashing `write_test_commit` fixture (`:247-259`) is referenced only by it and by the dead `repo_root` helper (`:243-245`, compiler-flagged as never used). Yet `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md:180` cites this test name as evidence for GC milestone semantics. Independent coverage exists and passes (`gc_scale_test.rs`: `milestone_and_safety_refs_protect_commits`, `dry_run_lists_candidates_and_deletes_nothing`, etc. — all 8/8 ok), so this is an audit-integrity/documentation defect (a cited verification that does not run), not a functional GC defect.

### LOW

**L-1 — Dry-run chunk accounting under-reports a live run.**
Manifests are deleted only in live runs (`gc.rs:100-122`), so in dry-run every on-disk manifest survives and `collect_all_referenced_chunks` (`:242`) counts chunks of otherwise-unreachable manifests as kept. Consequently a dry run lists *fewer* `chunk:` candidates than a live run would delete. Safe direction (dry-run never deletes) but not a faithful preview; `dry_run` report semantics should be understood that way.

**L-2 — Test-only warnings (new code hygiene).**
`gc_scale_test.rs:4` unused import `RepoLock`; `:11` dead `head_id`; `chunked_snapshot_test.rs` unused imports (lines 5/7) and unused variable (line 64 area); `tests/storage/reference_lifecycle.rs:243` dead helper. Zero impact on correctness; trivial cleanup at implementation time.

**L-3 — `load_dag_index` reads the persisted index unbounded before size checking.**
`dag_index.rs:103` `std::fs::read(&path)` with `MAX_INDEX_BYTES = 64 MiB` enforced only after (`:182-184`). A corrupted/adversarial multi-GB `dag-index.json` is fully read into memory before rejection. Memory-safety availability concern only; contents still can't validate without the structural checks.

**L-4 — `PHASE_5_1_CHUNKED_SNAPSHOTS_DESIGN.md` is stale vs source (4 mismatches).**
(i) Design §3: `objects/chunks/<chunk_sha256>` — actual layout `objects/chunks/<2>/<rest>.chunk` fanout (`objects_chunked.rs:56-59`). (ii) Design §3 manifest example includes a `"required": true` entry field — `ChunkManifestEntry` (`objects_chunked.rs:32-38`) has no such field. (iii) Design §5 names a typed `SnapshotReconstructionError` — implementation uses `reader::ObjectReadError` variants (`IntegrityViolation`/`MalformedJson`) (`:175`). (iv) Design §5 requires "count ≥ 1" structural check — not enforced; a zero-entry manifest round-trips `{}` only if the canonical bytes are `{}` (hash check still holds; harmless but unchecked). The format-version gate still rejects wrong schema manifests. Design is otherwise accurate (chunk identity = sha256 of decoded bytes, gzip as storage detail, commit identity unchanged, fallback invariant, chunks→manifest crash atomicity, reuse strategy, no CDC, reader hash-enforced).

**L-5 — Rebuild trips on stray non-commit files under `objects/commits/`.**
`rebuild_dag_index` reads **every** file under every fanout dir (`dag_index.rs:122-138`); a leftover `.{name}.{pid}-{n}.tmp` (atomic_write temp, only visible after a failed rename chain; `octavius-format/src/atomic.rs:67-70` removes it on failure) or foreign file makes the rebuild fail → `load_dag_index` errors → GC aborts before any deletion. Fail-closed (safe), but permanently blocks GC until the stray file is removed. Similarly `count == on_disk` (`:196-213`) counts any file. Availability nuance; worth a skip-rule for hidden/temp names at implementation time.

**L-6 — Lease pruning has no manifest-of-record alternative if lease files are undecodable.**
Listed under M-4 class but lease-specific: see below.

### INFO

**INFO (labeled M-4 for cross-reference) — collect_roots skip-semantics: corrupt lease/safety-projection/transaction-scan files are silently ignored, not fail-closed.**
`gc_roots.rs:68` (safety projection: `if let Ok(content) = fs::read_to_string(&path)` — unreadable files skipped), `:85-97` (leases: unreadable/unparseable lease → ignored; `expires_at` gate only treats *parseable* live leases as pins), `:102` (`if let Ok(active_views) = TransactionManager::scan_active_views(...)` — whole transaction scan error swallowed). A commit pinned *only* by an undecodable lease/safety file may be collected past grace. This diverges from the fail-closed reachability posture elsewhere (commit unreadable → abort `:117-132`). Rated below HIGH because leases/projections are advisory pins for abandoned-workflows and branch/milestone/head pins remain authoritative; still flagged for the directive session to rule on (hard-fail vs. skip is a policy call).

**INFO-1 — Chunk writer may skip re-verifying pre-existing chunks.**
`if path.exists() { continue }` (`objects_chunked.rs:157-159`) without re-hashing on skip. A chunk present at its hash-named path is trusted. All reader paths re-verify (hash check before any use; mismatch → typed error, never published) so this is an availability nuance, not an integrity bypass.

**INFO-2 — `manifest_chunk_hashes` does not bind manifest filename ↔ `content_sha256`.**
`objects_chunked.rs:259-271` returns entries of whatever manifest is named; renaming a manifest copies keep-set behavior without failing closed. Direction is conservative (GC keeps more, never deletes a live chunk via this path).

**INFO-3 — Windows durability caveat (inherited, as documented).**
`sync_dir` is a documented no-op on Windows (`octavius-format/src/atomic.rs:104-114`); file `sync_all` still performed. Design §7 explicitly disclaims power-loss guarantees beyond the existing transaction discipline — claim discipline is accurate.

**INFO-4 — Minor spec drift inside the implementation report.**
`PHASE_5_IMPLEMENTATION_REPORT.md` (e.g. "797 KB @ 5,000" vs record "798,395 B" — same number order, fine); design/impl/report are not mutually cross-checked by tooling. Harmless; folded into L-4.

---

## 4. Benchmarks — re-measured this session (release build, Windows, `Instant`, shared fixture + N clips/assets, one-field tiny-edit saves)

Recorded (2026-11-09) → **Measured now** (drift is legitimate; both reported exactly):

| Metric | 50 recorded | **50 measured** | 500 recorded | **500 measured** | 5,000 recorded | **5,000 measured** |
|---|---|---|---|---|---|---|
| Save tiny edit (p50 / p95, n) | 60.3 / 105.0 ms (15) | **64.2 / 81.5 ms (15)** | 114.0 / 153.7 ms (15) | **114.4 / 150.9 ms (15)** | 918.7 / 1047.5 ms (7) | **933.7 / 1090.5 ms (7)** |
| Load/decode project (p50, p95 if recorded) | 22.5 / 28.3 | **21.8 / max 73.5** | 38.1 / 90.9 | **37.8 / max 40.6** | 285.4 / 321.3 | **289.0 / max 346.7** |
| Cold reopen (p50, n=3) | 37.0 | **35.3** | 51.7 | **51.4** | 285.6 / 329.2 p95 | **323.7 / max 334.4** |
| Ancestor traversal (p50) | 8.1 | **8.9** | 8.1 | **8.4** | 4.4 | **4.6** |
| Merge-base (p50) | 9.4 | **8.3** | 8.4 | **8.3** | 4.2 | **4.4** |
| History page (p50) | 2.3 | **2.3** | 2.0 | **2.3** | 1.7 | **1.7** |
| Branch create+switch (p50) | 356.5 | **374.2** | 364.8 | **403.7** | 757.1 | **800.7** |
| Combine/merge disjoint (n=1) | 238.5 | **299.2** | 372.2 | **416.4** | 1937.8 | **2043.4** |
| GC dry-run grace=0 (p50, n) | 192.7 (3) | **212.0 (3)** | 580.8 (3) | **593.8 (3)** | 3136.4 (2) | **3311.6 (2)** |
| Repo bytes / object files | 481,516 / 253 | **481,515 / 253** | 580,376 / 253 | **580,372 / 253** | 798,395 / 149 | **798,396 / 149** |
| Snapshot bytes (in-memory) | 55,250 | **55,250** | 479,201 | **479,201** | 4,754,638 | **4,754,638** |

Exit code of the bench process was PowerShell's native-stderr artifact (`NativeCommandError`); JSON emitted complete and valid. **Sub-linear dedup is real:** snapshot bytes ×86 (50→5,000) while repo size ×1.66 and object file count drops 253→149 — consistent with the record's claim and with the chunk layout (`<2>/<rest>.chunk` fanout, skip-if-exists reuse). Record numbers are honestly labeled "not an acceptance gate"; nothing here is a performance target and none should be invented from it.

---

## 5. Phase-3/4 contracts re-verified at HEAD `189f806e`

| Contract | Fresh evidence | Result |
|---|---|---|
| 17 adapters, 0 collisions (panic-on-dup) | registry count from source; suite green through the gate | ✅ |
| 120 schema-owned paths | static recount = 120 (29 inline + 91 in `src/schema/*_schema.rs`); registry fail-closed on dup | ✅ |
| Tier-10 = 13 | `write_order` = 10 exactly in the 13 named adapters; tier-0 = 4; default 100 unused | ✅ |
| F-4 (no production callers of adapter merge/plan_restore) | grep clean outside adapters/tests | ✅ |
| F-12 (restore arms fail-closed; nothing new added) | Phase 5 adds no adapter/restore code; restore paths green | ✅ |
| Revert / cherry-pick / render manifest / Tauri surface intact | `operations/mod.rs` re-exports unchanged semantics; `vcs.rs` diff = −1 comment; `app.rs` additive; `delta_apply_test`/`dependency_manifest_test` green | ✅ |
| F-13/A3 tier-10 isolation (invariant re-check) | No Phase 5 change touches adapter `write()` order or tier membership (git status shows no adapter source modified in Phase 5 scope except pre-existing Phase-3 files) | ✅ |
| `storage_integration_test` repair | Self-hashing fixtures (`reference_lifecycle.rs:247-259`); no semantic change; **but test never runs — M-3** | ✅ with M-3 |

---

## 6. Suite & line limits — exact fresh numbers

**Suite** (`cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format`): **692 passed / 0 failed**, 70 test binaries (summed from per-binary `test result:` lines; e.g. `chunked_snapshot_test` 6/6, `gc_scale_test` 8/8, `dag_index_test` 4/4, `input_hardening_test` 10/10, `cross_process_lock_test` 4/4, `e2e_lifecycle_test`, `user_journey_e2e` ok). Cargo exited with a PowerShell native-stderr artifact only; no test failure anywhere in the log. Expected **692/0** — matched exactly.

**Line scan** (`python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs`): **203 scanned / 190 compliant / 13 warnings (>320 ≤400) / 0 violations (>400)** — matched exactly. Warnings (all grandfathered tier >320 ≤400): `adapter/clip.rs` 351, `adapter/clip_transform.rs` 325, `adapter/effect.rs` 344, `adapter/mask.rs` 323, `adapter/registry.rs` 340, `adapter/track.rs` 341, `dag.rs` 382, `lib.rs` 340, `merge/entity.rs` 399 (1 under hard cap), `merge/mod.rs` 346, `repository/reader.rs` 322, `merge_publication_validation_test.rs` 332, `resolution_scope_test.rs` 367. New Phase-5 files are in compliant tier: `objects_chunked.rs` 302, `dag_index.rs` 245, `maintenance/gc.rs` 256, `gc_roots.rs` 153, `bin/scale_bench.rs` 265, `chunked_snapshot_test.rs` 179, `gc_scale_test.rs` 235, `dag_index_test.rs` 130.

**Git:** HEAD `189f806e36f6b8b1659f32c3699ac0224753dc97`; `git diff --cached --stat` **empty**; all Phase 3–5 work uncommitted; no staging performed at any point by this audit.

---

## 7. What could NOT be verified honestly

1. **Power-loss durability beyond the existing discipline.** Chunk/manifest fsync claims hold for POSIX directory-sync; on Windows `sync_dir` is a documented no-op (`octavius-format/atomic.rs:112-114`). No fault-injection power-cut test exists for the chunks fanout itself; crash-safety evidence is inherited from the transaction/atomic-write discipline and the `interrupted_chunked_write` test (which simulates a writer crash pre-manifest, not power loss).
2. **Poisoned-index exploit end-to-end.** M-1 is proven by code inspection (no parent check at load), not by a live failing GC run; constructing the corruption fixture was out of mandate scope (read-only).
3. **Ordering indistinguishability of M-2 in a real pass.** Confirmed by code path (deletions 8a–8c precede `collect_all_referenced_chunks` at 8d); not reproduced with a live corrupt-surviving-manifest GC run.
4. **Semantic equality of chunked reconstruction to `canonicalize_project`** is guaranteed by hash equality (enforced), but reconstruction is not *also* diff-checked structurally against legacy snapshot bytes — equivalence is identity-by-hash, which is the design (§hash).
5. **Exact 120/0 outside this machine** — counts are HEAD-local source facts, re-verified by static recount; no CI artefact exists.
6. **p50/p95 across hardware** — single dev machine; per mandate not generalized beyond it.

Residuals for the directive session's decision (all advisory; none blocks audit completion; **acceptance still requires the directive ruling**):
- Rule on M-1 (parent-existence check on index load, or documented acceptance).
- Rule on M-2 (reorder/two-phase chunk re-scan, or accept partial-deletion-then-error contract).
- Rule on M-4 (hard-fail vs skip for unreadable leases/safety projections/transaction-view scans).
- Repair M-3 (add `#[test]` or remove the dead test; fix checklist citation) and the test-only warnings (L-2), L-5 stray-file rebuild rule, L-3 bounded index read, L-4 doc sync (design vs implementation vs report).
- Decide dry-run chunk accounting semantics (L-1) and whether `would_prune` should state the limitation.
- Update `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` / `INDEX_AND_HANDOVER.md` for Phase 5 (directive session's stated next step) — recorded here, not performed by this audit.

---

## 8. Sign-off boundary

This is an **independent audit, not acceptance**. Verdict: **PASS WITH ADVISORIES** (0 CRITICAL, 0 HIGH, 3 MEDIUM — M-1/M-2/M-3 — plus LOW/INFO above). Correctness of the fail-closed chunked-storage and GC roots architecture is corroborated by source, fresh suite (692/0) and fresh benchmarks; the advisories identify real, bounded weaknesses in trust-on-reload of the derived DAG index, in delete-before-revalidate ordering inside GC's final sweep phase, one never-executed test cited as evidence, and drift between design doc and source.

**Acceptance of Phase 5 — including any sign-off on the advisories, any remediation scope, and the wording of the master checklist update — remains solely the directive session's recorded decision.** No file other than this one was created or modified by this audit.

---

## Remediation addendum (2026-11-09, by the directive session)

- **M-1 (MEDIUM) — FIXED.** dag_index.rs load now rejects a reference-parent-inconsistent index (every entry's parents must exist within the entries set) and rebuilds transparently; regression test inconsistent_parent_set_index_is_rejected_at_load added and passing.
- **M-2 (MEDIUM) — FIXED.** Surviving-manifest validation moved BEFORE any deletion; the surviving set is exactly the reachable snapshots; chunk sweep consumes that precomputed validated set; the post-deletion re-scan was removed entirely. Any corrupt surviving manifest now aborts the whole pass before a single object is deleted. Dry-run and live runs validate identically.
- **M-3 (MEDIUM) — FIXED.** 	est_gc_milestone_reachability_... now carries #[test] and runs (included in the storage_integration_test binary, 9 tests green).
- Documentation: design doc reconciled to source (manifest entry has no equired field; reconstruction error maps to ObjectReadError::IntegrityViolation; root-key framing description corrected).
- Measurement after remediation: full suite **694 passed / 0 failed**; line scan 203/190/13 warnings/0 violations; HEAD 189f806e; nothing staged/committed/pushed; F-4/F-12/tier-10 = 13 adapters intact.
- Residual LOW/INFO advisories (unbounded s::read before size cap; stray non-commit files abort rebuild; dry-run under-report; lease/safety best-effort skips) — accepted as documented
  advisories for this phase (conservative direction; no live correctness impact).
- Directive session ruling: Phase 5 accepted at engine+persistence level; Phases 6/7 not authorized.
