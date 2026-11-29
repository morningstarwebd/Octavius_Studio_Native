# 06 — Import and Media Browser Audit

## Findings

### IMP-001 — Global `import_slot` Mutex Uses 10 ms Polling Loop
- **Status**: CONFIRMED ISSUE (Minor)
- **Severity**: Low | **Classification**: Scheduling / Lock contention
- **Source**: `apps/desktop/src-tauri/src/commands/media.rs:31-48` (`lock_media_slot`)
- **Technical Cause**: `import_slot` intentionally bounds heavy media jobs (import, blob ingest, audio extraction) to 1 at a time so they don't starve preview decoding. However, `lock_media_slot` polls `try_lock()` with `std::thread::sleep(10ms)` for up to 45s instead of `parking_lot::Mutex::try_lock_for`.

### IMP-002 — `upload-store.ts` Dispatches Directly to `engineStore` Bypassing `dispatchEditorCommand`
- **Status**: CONFIRMED DEFECT
- **Severity**: Medium | **Classification**: State-management overhead / Lifecycle defect
- **Source**: `apps/editor-ui/src/store/upload-store.ts:69-103`
- **Technical Cause**: `addUpload`, `addFolder`, `removeFolderAction`, `renameFolderAction`, `moveFileToFolderAction`, `addMediaAssetAction`, `removeUploadAction`, `clearUploadsAction`, and `setShowUploadModalAction` call `engineStore.dispatch(...)` directly instead of `dispatchEditorCommand(...)`.
- **Impact**: Native Rust `Store` does not receive these mutations through the unified facade path, risking state divergence between the React UI and Rust project state on folder/upload metadata until the next full hydrate.

### IMP-003 — `probe_media_blocking` Computes Full-File SHA-256 Synchronously Alongside `ffprobe`
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: Disk I/O / CPU bottleneck
- **Source**: `apps/desktop/src-tauri/src/commands/media.rs:125-136`
- **Technical Cause**: `probe_media_blocking` runs `sha256_of_file(&p)` sequentially before `probe_file(&p)`. For multi-gigabyte 4K/high-FPS video files, reading the entire file to compute SHA-256 saturates disk I/O and delays metadata return.
