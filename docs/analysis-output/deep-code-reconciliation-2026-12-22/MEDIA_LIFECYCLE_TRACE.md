# Media Lifecycle Trace

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Source-read this session unless marked `[package]`.

## 1. Actual media records

`MediaAsset` as read in `octavius-app/src/persistence_ops.rs:140-159`:

```rust
MediaAsset {
    id, name, kind, duration, width, height, fps, probe,
    persist_status, asset_ref, decode_strategy, native_path, source_url,
    provenance, storage_mode, content_hash, size_bytes, source_review,
}
```

Project-level containers (`octavius-core/src/model.rs:1170-1201` `[package]`): `assets: HashMap<String, Value>`, `uploads: Vec<UploadedFile>`, `media_assets: Vec<MediaAsset>`, plus UI `folderVideos`.

The Dec 22 qualification reports `MediaBlob` / `MediaAsset` / `MediaReference` implemented. **Verified here:** `MediaAsset` with `content_hash`, `size_bytes`, `provenance`, `source_review`, `asset_ref`. **Not verified at symbol level:** a separate `MediaBlob` or `MediaReference` type - the physical blob identity may still live in fields of `MediaAsset`/`asset_store`. That is a documentation-vs-source gap, not a defect by itself.

## 2. Full lifecycle trace

| Step | Implementation | Observation |
|---|---|---|
| 1. Media import | `commands/media.rs` → `octavius-app/media_ops.rs:118 import_media_file` | Entry |
| 2. Preparation | `:234 prepare_import_with_provenance` / `:246 ..._timed` | Probe + provenance |
| 3. Upload completion | `:364 commit_import` / `:161 commit_import_as` | Registers the record |
| 4. Metadata creation | Probe fields into `MediaAsset` (`duration`, `width`, `height`, `fps`, `probe`) | `duration` unit ambiguity is the D-22 class |
| 5. Blob storage | `asset_store` (content-addressed store `[package]`) | `content_hash`, `size_bytes` recorded |
| 6. Project reference | `Project.media_assets` / clip `asset_id` | Clips point at asset ids |
| 7. Timeline usage | Clip creation referencing the asset | - |
| 8. Thumbnail/proxy | Thumbnail IPC removed in the cleanup; proxy is library-only (`ProxyBinding` in tests) `[package]` | No end-to-end proxy |
| 9. Relinking | Adoption/relink path `[package]` | Duplicate per adoption/relink (D-25 corrected) |
| 10. Media removal | Only `REMOVE_UPLOAD` exists `[package]` | No remove-media-asset command |
| 11. Save/reopen | `save_project_atomic` prunes dangling clip refs and **synthesizes missing media assets** (`persistence_ops.rs:76-77,86-162`) | The writer repairs the inventory at save - direct evidence the inventory can diverge from clips |
| 12. Garbage collection | `AssetRegistry::unreferenced_assets` has no production caller `[package]` | No GC |

Failed/interrupted import: rollback behaviour is `[package]` - the contract requires no orphan bytes and no partial rows; it has not been re-verified here.

## 3. Authoritative identity

Within the source read: `asset_id` (the `MediaAsset.id`) is the identity clips reference (`clip.asset_id`), and `content_hash` identifies the bytes. Two logical assets can therefore share bytes while keeping distinct records - the property the three-level contract requires - even if the type split is not yet visible in the code I read.

## 4. Do the structures represent separate layers or duplicates?

- `media_assets` - the registry records (logical assets).
- `assets` - a `HashMap<String, Value>`; appears to be a legacy/generic side table `[package]` - **purpose not established**.
- `uploads` - import/session ordering for the UI `[package]`.
- `ui.folderVideos` - presentation/folders.

So: at least one legitimate layer (registry), one presentation layer (UI), and one unexplained container (`assets`). That is a reconciliation item, not a proven duplicate.

## 5. Deletion safety

No deletion command exists, so the "delete media still used elsewhere" hazard is not yet reachable. When it is added it must count references from clips, undo history, VCS snapshots and recovery before freeing a blob - otherwise it becomes a data-loss defect on introduction.

## 6. Smallest changes

1. Add `REMOVE_MEDIA` that declines while references remain; wire `unreferenced_assets` into a GC with a production caller.
2. Make the TS mirror merge full records instead of replacing them (MEDIA-N1).
3. Fix `duration_ms: existing.duration` at `commands/media.rs:1128` (seconds → milliseconds).
4. Eliminate the save-time synthesis by keeping the inventory consistent - synthesis stays as a fail-safe, not the normal path.
5. Reconcile the documented three-level model with the actual type names before claiming it is implemented.

## 7. Unverified

- Exact `MediaBlob`/`MediaReference` symbols.
- Failed-import rollback.
- Whether `assets` is legacy.
- Reopen behaviour with missing files on disk.
