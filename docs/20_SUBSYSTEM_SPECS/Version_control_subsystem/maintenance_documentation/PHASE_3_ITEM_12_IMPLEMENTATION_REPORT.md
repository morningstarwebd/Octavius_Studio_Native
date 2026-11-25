# Octavius Studio VCS — Phase 3, Item 12: Media — Implementation Report

**Date:** 2026-11-09 · **Scope:** Media asset registry (`project.media_assets`) — identity, ingested metadata, content references. Authorized by the user 2026-11-09 (acceptance record) with the ownership boundary fixed there.
**Status:** IMPLEMENTED; **NOT independently audited** (Item 12 audit runs next). Acceptance remains the user's call. HEAD `189f806e`; uncommitted.

---

## 1. Accepted ownership boundary (honored)

| Concern | Owner | Status |
|---|---|---|
| Asset records — membership, `id`, ingested metadata, content references (`asset_ref`, `native_path`, `source_url`, `provenance.*`) | **MediaAdapter** | NEW (Item 12) |
| `clip.asset_id` (clip→asset reference) | **ClipAdapter** | untouched; never read or written by MediaAdapter (verified: no `clip` reads in adapter) |
| `project.uploads` (`UploadedFile`, asset staging) | un-owned | → Item 15 Library |
| `project.assets` (legacy asset registry bag) | un-owned | Item 16/15 per checklist |
| Proxy/derived resources | **not in the project model** — no proxy field exists | NOT invented (documented, by design) |
| Relinking | not an entity — `asset_ref`/`native_path` metadata edits ARE the relink semantics | documented, no separate operation invented |
| Media hash verification / portability manifests | not implemented (hashes preserved verbatim, never validated) | deferred with Item 15 |
| Missing/offline resources | represented as-is: `persistStatus` ∈ {pending|persisted|failed|skipped} + `asset_ref`/`provenance.sha256` identity; no new field invented | documented |

## 2. What was built

**`MediaAdapter`** (id `media`, 14 owned paths) registered as the **14th** canonical adapter:

- Collection: `project.media_assets` (presence/Set membership keyed on `id`, deterministic **id-sorted** output — VCS canonical serialization requires array order stability).
- Scalars (11): `name, kind, duration, width, height, fps, persist_status, asset_ref, decode_strategy, native_path, source_url` — presence merge, typed conflicts at `media_asset.<field>`.
- Opaque bags (2): `probe`, `provenance` — presence merge at sub-key granularity via the shared matrix (`merge_optional_json_bag`); `provenance` re-deserializes with a fail-closed fallback that keeps ours and raises a typed `ScalarDivergence` if the merged object can't round-trip (adversarial content).

**Gate validation (Error, publication blocked):**
`MEDIA_ID_EMPTY` · `MEDIA_ID_DUPLICATE` · `MEDIA_KIND_INVALID` (kind ∉ {video|image|audio}) · `MEDIA_DURATION_INVALID` (non-finite/<0) · `MEDIA_DIMENSIONS_INVALID` (width/height = 0) · `MEDIA_FPS_INVALID` (non-finite/≤ 0) · `MEDIA_PERSIST_STATUS_INVALID` (not in TS union pending/persisted/failed/skipped) · `MEDIA_DECODE_STRATEGY_INVALID` (not in TS union browser/native/transcode/unsupported) · `MEDIA_PROVENANCE_SHA256_INVALID` (provenance.sha256 not 64 lowercase hex) · `MEDIA_REFERENCE_DANGLING` (**clip→asset reference must resolve** — deleting an asset while clips use it is now impossible at publication).

**Merge determinism fix:** `merge/mod.rs` now emits media_assets in id-sorted order (previously `HashMap::into_values()` — randomized per process; latent non-determinism for snapshot content identity). Output order is part of VCS byte identity.

**Fixture repair (no gate weakening):** the vanilla test fixture referenced two assets from clips but only registered one; three hand-built test projects similarly referenced absent assets. **The gate now (correctly) rejects dangling clip→asset references**, so those fixtures were completed with the missing asset registrations (`fixtures.rs`, `e2e_lifecycle_test.rs`, `lifecycle_rejection_test.rs`, `merge_publication_validation_test.rs`, `maintenance/mod.rs`) instead of weakening the gate.

## 3. Files created / modified

### New
| File | Lines | Responsibility |
|---|---|---|
| `schema/media_schema.rs` | ~185 | `MEDIA_SCHEMA` — 14 descriptors |
| `merge/media.rs` | ~120 | `merge_media_assets` — membership + per-field merge + id-order |
| `adapter/media.rs` | ~240 | `MediaAdapter` — contract; gate validator; `write_order = 10` |
| `tests/media_adapter_test.rs` | ~215 | 11 tests: ownership, read order, gate rules, merge semantics, ordering determinism, plan_restore, candidate rollback |
| `tests/durability_item12_test.rs` | ~160 | subprocess sha256 proofs: reopen byte-identity, branch-merge/restore lifecycle, rejected-candidate preservation |

### Modified
| File | Change |
|---|---|
| `schema/mod.rs` | `pub mod media_schema;` |
| `schema/project_schema.rs` | descriptor annotated (manifest-lite, advisory) |
| `merge/json_object.rs` | `merge_optional_json_bag` — presence merge for optional opaque bags (typed conflicts; delete-vs-modify keeps modifier; both-addition divergence typed) |
| `merge/mod.rs` | `pub mod media;` media merge routed to `media::merge_media_assets` with id-sorted output; unused MediaAsset import dropped |
| `adapter/types.rs` | `MEDIA: "media"` (pre-existing const reused; duplicate removed) |
| `adapter/mod.rs` | MediaAdapter registered 14th; exports; doc |
| `lib.rs` | `MediaAdapter` re-export |
| 9 adapter test files | registry count 13 → 14; id list gains `media` |
| `fixtures.rs` | second asset record (`asset-broll-city`) registered — the fixture's own referenced asset; `decode_strategy` corrected to TS union (`native`); broll sha256 corrected to 64 hex |
| `e2e_lifecycle_test.rs`, `lifecycle_rejection_test.rs`, `merge_publication_validation_test.rs` | projects now register referenced assets (gate compliant) |
| `maintenance/mod.rs` | GC test project registers the critical asset it references (was dangling) |

## 4. Tests & exact results

| Command | Exit | Result |
|---|---|---|
| `cargo test -p octavius-vcs --test media_adapter_test --test durability_item12_test` | 0 | **11 + 4 passed; 0 failed** |
| `cargo test -p octavius-vcs -p octavius-core -p octavius-format` | 0 | **594 passed; 0 failed** (vcs 363, core 219, format 12); no regressions |
| `python check_line_limits.py` | 0 | 173 scanned; 164 compliant; **9 warnings** (new: `merge_publication_validation_test.rs` 332 after asset registration; fixture counterparts untouched); **0 violations** |

## 5. Known limitations (honest)

1. **Not independently audited yet.** `PHASE_3_ITEM_12_INDEPENDENT_AUDIT.md` (next step after this report).
2. `licenseStatus`/`licenseUrl` exist on TS `MediaAsset` but **not** in the native model — by design (not invented); recorded as a parity gap decision if the team wants those fields; until then they are dropped by the native writer, same as other TS-only fields ruled out of scope.
3. `probe`/`provenance` sub-key divergence fails closed **into conflicts**, not auto-merge (by overlay-presence policy; deliberate — consistent with items 9/11).
4. Media *content* is never touched: relinking a clip to a different asset is a clip edit (ClipAdapter); the asset registry re-indexes are never auto-applied.
5. Durability hashes cover `media_assets` entities, not the whole project (consistent with items 9–11 methodology).
6. Gate checks `sha256` format (64 lowerhex) but never the file's actual bytes — verification is out of the engine's scope.

## 7. Verification gap closure (2026-11-09, later same day)

Two gaps required by the user's conditional acceptance were closed:

**Gap A — six uncovered merge presence-matrix cells** (new file `tests/media_merge_test.rs`): identical-both-additions merge once; divergent-both-additions typed conflict (`media_asset.name`, ours kept in pending candidate); one-sided delete honored; delete-vs-modify → `ModifiedDeleted` conflict with the contested asset omitted from the merged candidate (publication blocked) in BOTH directions; independent metadata edits both survive; same-field divergence → typed conflict, ours kept.

**Gap B — production candidate deletion pipeline** (new file `tests/media_deletion_pipeline_test.rs`): valid project → candidate deletes `asset-broll-city` with clips still referencing → `save_candidate_version` fails closed (error message names `MEDIA_REFERENCE_DANGLING`); branch HEAD unmoved; no commit created; fresh-process reopen confirms byte-identical assets + clip references; positive counterpart (after removing references, deletion succeeds and interview-raw survives).

Post-closure measurements: **603/0**; line scan **175/166/9 warnings/0 violations**; HEAD `189f806e`; nothing staged/committed/pushed. Independent narrow re-audit: **PASS WITH ADVISORIES** (`PHASE_3_ITEM_12_REAUDIT.md`). Implementation attribution notes corrected; two compiler warnings in the new test files removed; rejection-path assertion strengthened to pin the exact rule id.

## 6. Git state

HEAD `189f806e`; uncommitted (working tree carries Phase 3 items 3–12); nothing staged, committed, pushed.
