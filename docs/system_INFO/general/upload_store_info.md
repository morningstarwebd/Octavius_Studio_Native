That confirms it: **the engine never touches IndexedDB or localStorage**. The store is in-memory only. Now I have the full picture. Here's the answer:

# How the Video Editor Uploads Media

**TL;DR: Nothing is stored in IndexedDB.** The architecture is a two-layer split — **metadata in an in-memory engine store, raw bytes in the browser's OPFS (Origin Private File System)**. There is no copy of the file into the browser's IndexedDB.

## 1. The entry point — `handleFileUpload` in the upload store
`video-editor/src/store/upload-store.ts:576` — every file from the drop zone / file picker flows through this single async function. It does **not** call any storage API itself; it just hands the `File` to the `importPipeline`.

## 2. The `ImportPipeline` (`video-editor/src/features/editor/media/pipeline/import-pipeline.ts`)
The pipeline runs five stages, emitting events on `importEventBus`:
1. **validate** — size/type limits
2. **detect** — sniff container from the file header
3. **probe** — `probeManager.probe(file)` (uses `mediainfo.js` / ffmpeg in `public/ffmpeg/`) to extract duration, fps, codec, dimensions
4. **capability-check** — looks up the decode matrix in `CapabilityRegistry` and picks a `DecodeStrategy` (`native`, `ffmpeg`, `wasm`, or `unsupported`)
5. **register** — hashes the file with SHA-256 to build an `assetRef` (e.g. `asset:sha256-<hex>`), and on success (`plan.action === "accept"`) calls `enqueuePersist` to copy bytes into OPFS

Persistence is **fire-and-forget** (`import-pipeline.ts:277`): `importFile` returns immediately while the write runs in a background job runner. The UI listens on `import:persist-finished` to flip `persistStatus` from `pending` → `persisted` / `skipped` / `failed`.

## 3. Where the bytes actually live — OPFS, not IndexedDB
`video-editor/src/features/editor/media/storage/opfs-media-store.ts`

```ts
const fileName = assetRefFileName(payload.assetRef); // e.g. "sha256-<hash>"
const ok = await opfsMediaStore.put(fileName, payload.file);
```

- Uses the File System Access API: `navigator.storage.getDirectory()` → `getDirectoryHandle("media", { create: true })` → `createWritable()`.
- Filename is **the SHA-256 hash** of the file (dedup is free — re-importing the same file is a no-op write).
- **OPFS, not IndexedDB.** IndexedDB is never used for media. (No grep hit for `indexedDB`/`localStorage`/`idb-keyval` anywhere in `engine/`.)
- Returns `Blob | null` via `getFileHandle().getFile()`. Same class also exposes `has()`, `remove()`, `totalBytes()`, and a `checkSupport()` that gracefully degrades to "skipped" on Firefox/Safari.

## 4. Where the metadata lives — `EngineStore` (in-memory only)
`video-editor/src/features/editor/engine/engine-core.ts:967` — `EngineStore` is a single in-memory Redux-style store. There is no localStorage, no IndexedDB hydration, no `persistEngine` middleware. The `Project` shape (`engine-core.ts:33`) holds:
- `mediaAssets: MediaAsset[]` — id, name, kind, duration, width, height, fps, **plus** the probe result, `assetRef`, `persistStatus`, and `decodeStrategy`
- `uploads: UploadedFile[]` — same plus an `objectUrl` (the live `blob:` URL the timeline plays) and the raw `File` reference
- `clips`, `tracks`, `sequences`, `keyframes`, `captions`, `ui`, etc.

The bytes are **never** in this object. Only the `assetRef` string + the `objectUrl` (which is a `URL.createObjectURL(file)` — also a live in-memory blob ref, not a path) live in the engine state.

## 5. Reading bytes back at runtime — `AssetResolver`
`video-editor/src/features/editor/media/storage/asset-resolver.ts:111` — the `opfsBackend` takes an `asset://sha256-…` ref, looks up the file by hash in OPFS via `opfsMediaStore.get(fileName)`, then calls `URL.createObjectURL(blob)` to hand the decoder a playable URL. The resolver is also a pluggable registry (`assetResolver.registerBackend(...)`), so a future `http://` or `blob:` backend slots in the same way.

## 6. Why two paths (`objectUrl` + `assetRef`)?
Right after import, `UploadedFile.objectUrl` is the **original `File`'s** blob URL — instant playback, no copy yet. Once the background OPFS write finishes, that becomes a durable ref. On project reload, the engine's `mediaAssets[*].assetRef` is resolved back through `AssetResolver` → `opfsBackend.get()` → fresh `blob:` URL.

## Technologies / modules in play
| Concern | Module | What it does |
|---|---|---|
| Drop/picker UI handler | `src/store/upload-store.ts:576` `handleFileUpload` | Entry point, dispatches `MediaAsset` + `UploadedFile` to `engineStore` |
| Stage orchestrator | `src/features/editor/media/pipeline/import-pipeline.ts` `ImportPipelineImpl` | validate → detect → probe → capability → register → persist |
| Event bus | `importEventBus` (same dir) | `import:started/progress/probe-finished/metadata-ready/persist-finished/completed/failed` |
| Probe (metadata extraction) | `src/features/editor/media/probe/` (`probeManager` — `mediainfo.js` over `public/ffmpeg/ffmpeg-core.js` + WebCodecs) | Duration, fps, codec, container |
| Decode strategy | `src/features/editor/media/capabilities/strategy.ts` + `getBrowserDecodeMatrix()` | Picks native / ffmpeg / wasm / unsupported |
| Background job runner | `backgroundJobs.submit("persist", …)` | Decouples registration from byte write |
| **OPFS byte store** | `src/features/editor/media/storage/opfs-media-store.ts` (`OpfsMediaStore`, `opfsMediaStore`) | **The only place media bytes are written** |
| AssetRef scheme | `src/features/editor/media/storage/asset-ref.ts` (`parseAssetRef`, `assetRefFileName`) | `asset:sha256-<hex>` ↔ `sha256-<hex>.bin` filename |
| Runtime ref → blob | `src/features/editor/media/storage/asset-resolver.ts` (`AssetResolver`, `opfsBackend`, `assetResolver`) | Resolves `asset://…` to a fresh `blob:` URL via OPFS |
| Hashing | `getHasher("sha256").hash(file)` (WASM `hash-wasm` in `node_modules`) | Dedup + filename |
| State store | `src/features/editor/engine/engine-core.ts` `EngineStore`, `Project` | In-memory only; subscribes via `useSyncExternalStore` |
| Store binding | `src/store/upload-store.ts:54` `useUploadStoreWithActions` | Hooks that wrap `engineStore.dispatch` calls |
| Hashing dependency | `hash-wasm` (WASM SHA-256) | Produces the assetRef key |

### What is *not* used
- **No IndexedDB** for media (or anything else) — zero grep hits in `engine/`
- **No localStorage / sessionStorage** — zero grep hits
- **No service-worker caching** for media
- **No S3 / presigned upload path in the live code** — `src/utils/upload-service.ts:19` `processFileUpload` (axios + `/api/uploads/presign`) is a **legacy/parallel** path that the active `handleFileUpload` does not call; it's the only place a remote upload would happen, and it's not wired into the current store flow
- **No file path** is stored — `filePath: "local/<ts>_<name>"` in `UploadedFile` is a fake display string (`upload-store.ts:611`), not a real filesystem path; the original `File` is held by reference and via the OPFS copy

### Net answer to your question
You are **copying the bytes — but into OPFS, not IndexedDB** — and keeping the SHA-256 key as the durable reference. The `engineStore` only holds metadata (`assetRef` string + the live `objectUrl`), never the file blob. This is the modern, larger-quota replacement for IndexedDB blob storage: OPFS is designed for exactly this (much higher quota, real `File`/`Blob` handles, no base64 serialization cost).

🌱 graft saved ~1,853,484 tokens this turn (6 calls)