# Media Storage & Project Persistence — Analysis

> Scope: analysis of the **current** system plus future complications for a
> **DB‑projects / OPFS‑media** hosting model. No implementation. Engineered from
> a read of `video-editor/src` (import pipeline, upload store, OPFS media store,
> asset resolver, editor persistence, player clip‑source consumers).

## 0. Executive summary
- Today the app **does persist media originals** to the browser's **OPFS** under a
  content‑addressed `asset://sha256:<hash>` id, and **does persist the project**
  (timeline + all edit data) to **`localStorage`** as JSON on every change.
- The fatal gap: **timeline clips store volatile `blob:` URLs**, not the stable
  `assetRef`. On every page reload the loader **deletes every `blob:`‑based clip**,
  so the timeline comes back empty/corrupt — *even on the same device where the
  media bytes still exist in OPFS*.
- The player never calls `assetResolver`, so `asset://` refs wouldn't play even if stored.
- The `asset://` + resolver design is already scheme‑driven with reserved backends
  (`s3`, `signed-url`, `gdrive`, `dropbox`), so the project JSON is environment‑agnostic.
  For the chosen model (DB projects, OPFS media) we only need to (a) make clips
  reference `assetRef`, (b) resolve at playback, (c) move project JSON from
  `localStorage` to the DB, and (d) build a relink UX for when media isn't present locally.

## 1. Current media import & storage (working)
Flow: `import-pipeline.ts`
1. File validated, probed (container/codec/duration), capability‑checked.
2. `getHasher("sha256").hash(file)` → `createAssetRef("sha256", hash)` →
   `asset://sha256:<hash>` (`assetRef`). (`import-pipeline.ts:249‑255`)
3. `URL.createObjectURL(file)` → volatile `runtimeUrl` (blob:).
4. **Fire‑and‑forget background job** writes the **original bytes** into **OPFS** at
   `acs-media/sha256-<hash>` (`opfs-media-store.ts` `put`). (`import-pipeline.ts:148‑161`, `277‑280`)
5. The `UploadedFile` record gets both `assetRef` (stable) and `objectUrl` (blob, volatile).
   (`upload-store.ts:604‑627`)

Result: media originals are safely on the device, addressed by content hash. Good foundation.

## 2. Current clip → media reference (THE FLAW)
In `upload-store.ts` `addFileToTimeline` (line 355):
```ts
details: { src: upload.objectUrl, ... }   // blob: URL
metadata: { previewUrl: upload.objectUrl } // blob: URL
```
So every clip's `details.src` is a **`blob:` URL**, not the `assetRef`.
(`upload-store.ts:354‑373`)

Consequence: the clip is bound to a URL that is invalid the moment the page reloads
or the object URL is revoked.

## 3. Current project persistence (working, but fragile)
- `editor.tsx` subscribes to engine state and calls `saveProjectToStorage(project)` →
  `localStorage.setItem("acs_project_v1", JSON.stringify(project))` on **every change**.
  (`editor.tsx:173‑179`, `~695‑698`)
- `Project` (`engine-core.ts:30‑64`) serializes: `clips`, `tracks`, `sequences`,
  `uploads`, `mediaAssets`, `fonts`, `effects`, `transitions`, `captions`,
  `keyframes`, `ui`, `background`, etc.
- Non‑serializable runtime refs `playerRef`/`sceneMoveableRef` are silently dropped by
  `JSON.stringify` (functions → omitted). `UploadedFile.file` (a `File`) serializes to
  `{}` — so the actual `File` object is **never persisted**; only OPFS holds the bytes.

### Reload behavior (`loadProjectFromStorage`, `editor.tsx:181‑258`)
- Uploads **with** `assetRef` are kept; their `objectUrl` is later re‑resolved from OPFS
  via `assetResolver.createObjectUrl`. (`editor.tsx:662‑695`)
- **Clips whose `details.src` starts with `blob:` are hard‑deleted.** (`editor.tsx:233‑238`)
  → Because clips store `blob:` URLs (§2), **all clips are deleted on reload.** The
  timeline is corrupted/empty even though the media bytes still exist in OPFS and the
  uploads were restored.
- `mediaAssets` entries with `blob:` URLs are also filtered out.

## 4. Derived / regenerable data (not a corruption risk)
These are never part of the project JSON's "truth" and can be rebuilt from the source:
- **Timeline filmstrip thumbnails**: generated from source frames, cached in‑memory
  (`thumbnail-cache.ts`, `timeline/items/video.ts`). Lost on reload, regenerated on demand.
- **Uploads‑panel thumbnail**: a blob URL generated at import (cosmetic only; lost
  cross‑session, regenerable).
- **Preview/segment cache & proxies**: stored in **IndexedDB** (`render/preview-cache/idb`),
  keyed per clip/time‑range, regenerable.
- **Audio waveform PCM**: stored in **OPFS** (`audio-engine.ts`), regenerable from source.

None of these need to live in the DB.

## 5. Fonts
Referenced via **external https URLs** (`imagekit.io` CDN in `data/font-definitions.ts`,
`data/fonts.ts`). These work cross‑device today. Custom user‑uploaded fonts (if any)
would need their own handling (store as `assetRef` or URL).

## 6. Exact corruption mechanism today
> User imports `clip.mp4` → bytes hashed → `asset://sha256:abc` → original written to
> OPFS → clip created with `details.src = blob:…uuid`.
> Autosave writes JSON (clip.src = `blob:…uuid`) to localStorage.
> User refreshes → loader sees `blob:` → **deletes the clip** → timeline empty. OPFS
> still has `sha256:abc` but nothing references it correctly.

So the "project corrupts when files are missing" problem the user fears **already
happens locally on every refresh** — it is not merely a future hosting risk.

## 7. Target model: DB projects + OPFS media
What changes vs today:
- **Project JSON** moves from `localStorage` to **the backend DB** (`/api/projects` …).
  Contains **no media bytes**, only `asset://` refs + all edit data.
- **Media bytes stay in the user's OPFS** (per browser‑profile + origin).
- Clips must reference `assetRef` so the JSON is stable and portable as data.

### What this buys / costs
- ✅ Project data portable across devices (open on phone = see timeline/text/captions;
  media shows "offline").
- ✅ No large media in the DB or bandwidth.
- ⚠️ A project is only **playable/exportable where its media lives** (the importing
  device/browser). Elsewhere it loads but media is "missing" → relink by re‑import
  (same file ⇒ same `assetRef` ⇒ auto‑relink, because hashing is deterministic).
- ⚠️ OPFS is **per browser‑profile**, so even "same device, different browser" = media missing.

## 8. What is needed (gaps to close) — analysis, not steps
**G1. Clips must store `assetRef`.** `addFileToTimeline` should set
`details.src = upload.assetRef ?? upload.objectUrl` (and `metadata.assetRef`).
Today it stores the blob URL.

**G2. Playback must resolve `asset://`.** A single `resolveClipSource(src) → Promise<string|null>`
(cache by ref, pull bytes from OPFS via `assetResolver`) must feed `video.tsx`,
`image.tsx`, `audio.tsx`, the WebGL transition compositor, `incoming-preload`, and
`audio-data`. None of these call `assetResolver` today.

**G3. Stop deleting clips on reload.** `loadProjectFromStorage` should keep `assetRef`
clips; only flag clips with *no* resolvable reference as "missing/relink" instead of
deleting them.

**G4. Persist‑pending safety.** Media is written to OPFS by an async fire‑and‑forget job.
If the tab closes before it finishes, the clip would reference media that doesn't exist.
Need to track `persistStatus` and prevent "save project" (or warn) until persistence completes.

**G5. Sanitize the DB payload.** Strip volatile/unserializable fields before saving:
`objectUrl` (blob), `UploadedFile.file`, `playerRef`, `sceneMoveableRef`. Keep lightweight
upload metadata (assetRef, fileName, duration, width, height, type) so the uploads panel
can show names + offline state cross‑device.

**G6. Account/auth** so projects are scoped per user (the DB needs an owner id).

**G7. Relink UX** — "media offline / re‑import" badges and a re‑import flow that
auto‑relinks via content‑hash matching.

**G8. Lazy resolution** — resolve a clip's media only when near the playhead / in view,
instead of fetching everything at open (matters when many assets are referenced).

## 9. Complications & risks
- **C1. OPFS quota.** Per‑origin storage is finite (browser‑dependent, often a large
  fraction of disk but not guaranteed). Many large videos can exhaust it. Need orphan
  cleanup and the ability to "release" media.
- **C2. OPFS availability.** Not present in all environments (some webviews, older
  Safari). `asset-resolver` already returns `"unsupported"`; the UI must surface
  "media can't be persisted in this browser."
- **C3. `localStorage` quota (current).** ~5 MB; large projects with many clips can
  exceed it and the autosave silently fails (caught). Moving to DB removes this limit
  but G5 sanitization is required.
- **C4. Serialization hazards.** Any circular reference in `Project` throws in
  `JSON.stringify` and silently breaks autosave. Sanitization (G5) is mandatory before DB writes.
- **C5. Cross‑browser/device media absence** is *expected* in this model — must be
  designed as a first‑class "missing media" state, not an error.
- **C6. Content‑hash dedup** is generally good (identical files share one blob) but means
  two different files with identical bytes collide intentionally (fine); re‑importing an
  *edited* file yields a new hash (correct, separate asset).
- **C7. Concurrency/versioning.** Autosave + multi‑device opens ⇒ last‑write‑wins or
  version conflicts. Start with simple save/load + a `version` field; revisit CRDT/locking later.
- **C8. Export.** Client‑side `ffmpeg.wasm` export needs media locally → works on the
  source device; if server‑side rendering is ever added, media must be uploaded then
  (out of scope for OPFS‑only model).
- **C9. Privacy.** Media staying on the user device is a privacy win; note it in consent
  copy. If server export/render is added later, that changes.
- **C10. Fonts/custom assets.** External CDN fonts work cross‑device; user‑uploaded
  fonts/overlays would need `assetRef` treatment too.

## 10. Open decisions to record
- Confirm "DB projects + OPFS media" (no server media) is the permanent model, or a
  stepping stone to S3 later (the resolver already supports it).
- Autosave to DB vs explicit "Save" button (or both).
- Whether to keep a `localStorage` mirror as offline cache in addition to DB.
- Account model: anonymous‑with‑device‑id vs full auth.

## 11. Key file references
| Concern | File | Notes |
| --- | --- | --- |
| Import → hash → `assetRef` | `src/features/editor/media/pipeline/import-pipeline.ts` | sha256, OPFS persist job |
| OPFS media store | `src/features/editor/media/storage/opfs-media-store.ts` | `acs-media/<algo>-<hash>` |
| Asset ref scheme | `src/features/editor/media/storage/asset-ref.ts` | `asset://sha256:<hash>` |
| Resolver (pluggable backends) | `src/features/editor/media/storage/asset-resolver.ts` | opfs; reserved s3/signed-url/gdrive/dropbox |
| Clip created with blob src | `src/store/upload-store.ts` | `addFileToTimeline` line 355 |
| Project autosave | `src/features/editor/editor.tsx` | `saveProjectToStorage` (localStorage) |
| Project reload + clip deletion | `src/features/editor/editor.tsx` | `loadProjectFromStorage` 181‑258 |
| Project shape | `src/features/editor/engine/engine-core.ts` | `Project` interface 30‑64 |
| Clip src consumed at playback | `src/features/editor/player/items/{video,image,audio}.tsx`, `webgl-transition-compositor.tsx`, `incoming-preload.ts`, `lib/audio-data.ts` | no `assetResolver` call today |
| Derived caches | `src/features/editor/render/preview-cache/idb`, `audio-engine.ts`, `thumbnail-cache.ts` | regenerable |
