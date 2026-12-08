# 02 — Project Media Panel Audit

Read-only audit of the Project Media subsystem. No production source was modified.
Evidence below is from static tracing with exact file:line references, the existing
accepted registers, and the runtime import executed in this audit session.

## Executive summary

The Project Media pipeline is functional end-to-end (import, probe, registration,
placement) with no confirmed P0/P1 defect in this pass. Fifteen confirmed P2/P3
defects cluster around three themes: **identity duplication** (one file can end up
with two `MediaAsset` identities and duplicate upload rows), **missing-media
handling** (placement reports success for a file that no longer exists), and
**import lifecycle** (cancellation exists natively but is not wired; some failure
paths leak or block). Several pre-existing register items (F1–F4, F11) remain open.

## Existing implementation (verified)

| Layer | Owner | Key facts |
|---|---|---|
| Panel UI | `panels/project-panel.tsx` (~52 KB) | import via native picker (`pickMedia`) or hidden input; drag payload builder; bins/folders; renders `<video preload="metadata">` thumbnails directly |
| Upload/placement logic | `store/upload-store.ts` (~57 KB) | `handleFileUpload`, `addFileToTimeline`, `addVideoWithAudioExtraction`, `placeMediaDrop` |
| Native media | `apps/desktop/src-tauri/src/commands/media.rs` | `octavius_import_media` (copy or link, SHA-256, ffprobe), blob staging, thumbnail/audio extraction behind one global `import_slot` |
| Rust media ops | `rust/engine/crates/octavius-app/src/media_ops.rs`, `asset_store.rs` | content-addressed stored copies `<hash16>.<ext>`; per-import UUID asset id; media asset registration |
| Reconciliation | `bridge/media-reconciliation.ts` | boot-time adoption of existing assets into upload rows |
| Persistence | `localStorage["acs_project_v1"]` autosave; native project file; hydrate at boot | see document 06 |

Selection paths: `PP:762-785` native picker; `PP:997` input; shared ingest
`US:1229-1401`; placement `US:368-770`, `US:778-1079`, `US:1092-1145`.

## Runtime observation (this audit)

- `octavius_import_media(clip.mp4)` succeeded in 116 ms: probed 2000 ms / 320×240 /
  30 fps, `storage_mode: managed`, content hash `90f1e088…`, stored at
  `…\project-<id>\assets\90f1e0882dcac1fd.mp4`, and registered in `mediaAssets`.
- `uploads` remained empty after the native import. This corroborates the
  identity split: the native command registers only a `MediaAsset`; the TS
  `handleFileUpload` adds the `UploadedFile` row separately (`US:1374`). Any path
  that registers natively without that row (or vice versa) produces the
  duplication classes below.

## Confirmed defects

Severity: P2 significant, P3 improvement. All file:line references are from the
static trace.

| ID | Sev | Defect | Evidence | Proposed minimal fix |
|---|---|---|---|---|
| PM-1 | P2 | `ADD_UPLOAD` not idempotent → duplicate same-id rows (extracted audio companion re-adds an id the native side deduped) | `US:994-1008`; `RMEDIA:1144-1198`; `RED:1890-1891`; `RREDUCE:712-714`; patches diverge `RED:1893-1898` vs `RREDUCE:716-725` | Replace-by-id in both reducers or skip dispatch if id exists |
| PM-2 | P2 | Reconciliation mints a second `MediaAsset` identity for one file (import registers fresh UUID; adoption registers under row id) | `MR:322,366-398`; `ROPS:284,412-414`; stub test `TESTS\media-project-reconciliation.test.ts:44-67` never registers the import id | Let import accept/reuse the row id, or adopt without re-registering |
| PM-3 | P2 | Missing media never validated before placement; success toasted for an unrenderable clip | `US:404-428` (string truthiness only); `PP:787-813`; Rust later returns `path: None` `RSRC:301-309` | Cheap existence check before placement; offline state + refuse/relink |
| PM-4 | P2 | Import cancellation not wired to the panel (native command + client exist, no UI caller; blob streaming not abortable) | `NMC:117-122,179-180`; only caller is a test; `US:1229`; `NI:45-110` | Track in-flight imports, expose Cancel, thread `AbortSignal` |
| PM-5 | P3 | Cancel during media-slot wait is discarded (token cleared after acquiring the slot) | `RMEDIA:654-657,880-882,1089-1094` | Clear token before waiting; re-check after acquisition |
| PM-6 | P3 | Blob staging `.part` file leaks when finish/registration fails | `RMEDIA:817-861` (cleanup only on success at `:860`) | Cleanup guard on every exit path |
| PM-7 | P3 | Reconciliation ignores native outcome of `addMediaAsset` | `MR:366-398` vs checked legs `MR:339-353,431-444` | Capture result; record named skip on false/null |
| PM-8 | P3 | `isInsideProjectAssets` is string-prefix, not path containment (`..` escapes classify as inside) | `MR:188-209` | Lexically normalize before compare |
| PM-9 | P3 | Drag payload fabricates unknown metadata (`duration ?? 5`, `width || 1920`, …) contradicting the documented invariant; guarding test scans only upload-store | `PP:317,359-360,368-369`; `US:223-236`; `TESTS\native-metadata-contract.test.ts:50-73` | Omit unknown fields; consumers apply explicit defaults |
| PM-10 | P3 | Folder grid view drops the metadata display setting | `PP:679` vs `PP:685-695`; `PP:489,570` | Pass `metadata` |
| PM-11 | P3 | Empty state promises file drag-and-drop that does not exist | `PP:1048-1050`; no `onDrop` in `PP` | Implement drop zone or fix copy |
| PM-12 | P3 | `window.prompt` blocks the UI thread for folder creation | `PP:835-841` (bins already use async `promptEditorText` `PP:1117-1125`) | Use `promptEditorText` |
| PM-13 | P3 | Main-thread synchronous media work (per-chunk base64; WAV trim/encode fallback) | `NI:30-38,71-78`; `ME:136-144,338-389` | Worker for base64/encode or native path |
| PM-14 | P3 | Re-importing identical bytes creates duplicate library entries (per-import UUID; no hash lookup) though disk dedupes | `ROPS:284,348-432`; `RSTORE:339-386`; `US:1301-1374` | Reuse existing managed asset by content hash |
| PM-15 | P3 | Native save/open loses license fields (`licenseStatus`/`licenseUrl` exist in TS, absent in Rust model) | `TYPES:78-82` vs `RMODEL:811-851` | Add optional fields to the Rust model (shape-preserving) |

## Suspected (not confirmed)

- Web build media import may be broken: `US:1265-1275` always calls native ingest off the direct-path branch and `NI:60-66` throws off-shell; `PP:737-740` still claims a blob+OPFS web pipeline that no longer exists. **P1 if the web build is still supported**; needs a product decision.
- Stale `nativePath` suppresses recovery: `RSRC:301-310` returns before trying `src` or the assets-dir fallback (`RSRC:334-347`).
- Reconciliation runs only at boot, not after File→Open (`ED:145-154` vs `navbar.tsx:216-236`).
- OPFS legacy bytes never deleted after successful migration (`NMIG:101-125`; `OPS:85-93` unused `remove`).
- Agent-mirrored rows render blank grid previews (`objectUrl: ""`, `MW:615-637` vs `PP:531-538`).
- Fire-and-forget mirror dispatches can fail without user-visible error (`US:1351,1374`).
- Unknown future `storage_mode` values are dropped by reconciliation's ternary (`MR:386-390`) despite documented lossless preservation (`TYPES:109-113`).
- Concurrent `handleFileUpload` calls have no in-flight guard; a third large import can hit the 45 s slot timeout (`RMEDIA:18,44-51`).

## Existing register items still open (referenced, not re-derived)

From `docs/production/playback/MEDIA_LIFECYCLE_ARCHITECTURE_AUDIT.md`: F1 (full-clip PCM
audio, 5.4 s / 242 MiB), F2 (one global media slot, measured 1.08–1.40 s wait),
F3 (2 GiB copy/link cliff), F4 (probe after copy), F7 (decode at source resolution),
F8 (frame-count ring), F9 (no editing proxy), F10 (sync transport holds the store mutex),
F11 (import reports completion before bytes are durable), F13 (snapshot rebuild changes
provider key). F5 partially fixed, F6 and F12 fixed.

## Test inventory (all green in the 4154-test suite)

`panels-parity`, `menu-adoption`, `menu-adoption-surfaces`, `engine-upload`,
`native-media-client-contract`, `native-asset-ingest-contract`,
`media-project-reconciliation`, `media-reconciliation-idempotency`,
`media-workflow`, `media-format-support`, `media-drop-contract`,
`pointer-media-drag`, `asset-ref`, `native-audio-split-contract`,
`native-metadata-contract`, `native-migration-authority-contract`,
`source-monitor-edit-contract`, `timeline-drop-placement`.

Coverage gaps: the reconciliation test uses a stub client that never registers the
imported UUID, so PM-2 is invisible to it; `native-metadata-contract` scans only
`upload-store.ts`, so PM-9 is invisible; duplicate-id behavior is untested for
`ADD_UPLOAD`.

## Acceptance assessment

- Import/load/organize/persist/reopen/recover: **WORKING WITH LIMITATIONS**.
  Import is asynchronous at the native layer and does not block the UI thread for
  the heavy work; identity duplication, missing-media handling and cancellation
  wiring fall short of production quality.
- No data-loss defect was confirmed in the media library itself; PM-1/PM-2 can
  produce duplicate/conflicting rows that later operations may address by the
  wrong id, so they are the highest-priority media fixes.
