# Octavius Studio VCS — Phase 3, Item 15: Library folders/uploads — Implementation Report

**Date:** 2026-11-09 · **Status:** Implemented + verified; independent audit follows. Acceptance remains the directive session's recorded decision per the execution directive. HEAD `189f806e`; uncommitted.

## 1. Ownership boundary (inspected first)

- **Stable identities:** folder `id` (`ProjectFolder`) and upload `id` (`UploadedFile`). No file-path or size identity is used — ids are VCS-stable.
- **Project-owned collections:** `project.folders` + `project.uploads` owned by the new `LibraryAdapter` ("library" id, 17th canonical adapter). Nothing else touches them.
- **External/bundled/derived classification:**
  - Uploaded files = **project-owned records referencing external resource locations** (`file_path`, `object_url`, `native_path`, `source_url`). **Bytes are NOT stored in commit snapshots** — record is the VCS authority over identity + location + provenance; byte archive is a product decision handled at restore/render time (Item 5.3 manifest consumes `dependencies()`).
  - Bundled fonts (Inter, JetBrains Mono) resolve in-process without registry entries (bundled.ts); custom faces live in `project.fonts` (FontAdapter, Item 14) — no duplication.
  - `probe` metadata (`probe` JSON) = **derived** from analysis at import time; stored opaque, presence-merged, never parsed by the merge engine.
- **Duplication avoidance:** `asset_ref` → `Project.media_assets` (MediaAdapter-owned) is recorded as a dependency (`DependencyKind::MediaAsset`), never duplicated as ownership. Font bytes/font registry = FontAdapter's scope.
- **Deletion semantics:** NEVER silently reparents/cascades. Deleting a folder with live uploads fails publication twice over (relationships arm `UploadBelongsToFolder` fires first; adapter-level `LIBRARY_FOLDER_REFERENCE_DANGLING` is defense in depth). Deleting uploads is a clean membership delete; live uploads block.
- **Missing resources:** publication gate checks shape + reference closure only; URL/path liveness is NOT fetched. Availability is a render/restore-time concern (Phase 4.3 dependency manifest).
- **Conflict resolution:** `folder`/`upload` entity arms in `resolve_scope.rs` (whole-entity replace/remove + `folder.name` / `upload.file_name` scalar arms); nested paths fail closed, consistent with media/markers/fonts boundaries.
- **Legacy `project.assets` map** — NOT owned here (legacy reserved collection; Item 16 classification).

## 2. What was built

**`LibraryAdapter`** (id `library`, 25 owned paths): `project.folders`, `project.uploads` + `folder.{name, created_at}` + `upload.{file_name, file_path, file_size, content_type, type, object_url, status, progress, created_at, duration, width, height, fps, color, folder_id, probe, persist_status, asset_ref, decode_strategy, native_path, source_url}`.

- Merge (`merge/library.rs`): membership presence keyed on id; per-field presence merge with typed conflicts; delete-vs-modify → entity-level `ModifiedDeleted`, contested entity omitted; output canonical by id. Replaces two opaque fail-closed whole-vec merges.
- Gate validation (Error): `LIBRARY_FOLDER_ID_EMPTY`, `LIBRARY_FOLDER_DUPLICATE`, `LIBRARY_FOLDER_NAME_EMPTY`, `LIBRARY_UPLOAD_ID_EMPTY`, `LIBRARY_UPLOAD_DUPLICATE`, `LIBRARY_UPLOAD_PROGRESS_INVALID` (non-finite/<0), `LIBRARY_FOLDER_REFERENCE_DANGLING`, `LIBRARY_ASSET_REFERENCE_DANGLING`.
- Resolver arms `folder`/`upload` (+ one flat scalar arm each). Dead whole-bag arms `project.folders`/`project.uploads` removed; header comment updated.
- `dependencies()`: one `Custom("upload")` per upload (path_or_uri = native_path | file_path | object_url fallback) + one `MediaAsset` per upload with `asset_ref`.
- Registry pins 16→17 across all 10 adapter test files; `LIBRARY_SCHEMA`; manifest-lite annotated (PartiallySupported; authoritative descriptor here).

## 3. Files created / modified

### New
`schema/library_schema.rs` (~95), `merge/library.rs` (~125), `adapter/library.rs` (~300), `tests/library_adapter_test.rs` (~200), `tests/durability_item15_test.rs` (~140)

### Modified
`schema/mod.rs`, `adapter/types.rs` (LIBRARY const), `adapter/mod.rs` (17th registration + export), `lib.rs`, `merge/mod.rs` (typed library merge route; uploads whole-vec opaque line removed), `merge/resolve_scope.rs` (folder/upload arms; dead whole-bag arms removed; imports), `schema/project_schema.rs`, 10 adapter test files (registry pins 16→17)

## 4. Tests & exact results

| Command | Result |
|---|---|
| `cargo test -p octavius-vcs --test library_adapter_test --test durability_item15_test --test resolution_scope_test` | **21 passed / 0 failed** |

Full-suite measurement at the Phase 3 gate.

## 5. Known limitations (honest)

1. Independent audit runs next. Not remediated/accepted yet.
2. Gate never fetches resource liveness; asset_ref existence is checked; path/URL liveness deferred to render manifest.
3. `probe` is opaque JSON presence-merged — no deep merge/content validation.
4. `object_url` holds a FS path natively (TS: blob object URL); no scheme validation is imposed.
5. Uploaded bytes are not archived by the VCS (documented decision; product may revisit with a dedicated upload archive — that would be a new phase, not Item 15).

## 6. Git state

HEAD `189f806e`; uncommitted; nothing staged, committed, pushed; maintenance docs uncommitted.
