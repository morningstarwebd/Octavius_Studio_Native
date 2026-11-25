# C — Media import and transport: React ground truth vs GPUI port

Read-only source study. Evidence is `file:line` against the working tree at 2026-11-25.
Scope: how video enters the React editor, how play/pause/seek/loop/step actually work,
what the GPUI port implements, and what a raw-CDP harness can observe/drive.

## 1. Add-video state machine (four entry points)

All four converge on `store/upload-store.ts`. The two terminal functions are
`addFileToTimeline` (`:290-697`) and `addVideoWithAudioExtraction` (`:705-967`),
orchestrated by `placeMediaDrop` (`:976-1016`).

### 1.1 Entry A — file input / upload modal (local file)
- `components/uploads/uploads.tsx:35-40` (select), `:108-129` (hidden `<input id="file-input">` + dashed label), `:46-66` (`handleUpload`).
- `features/editor/media-toolbar.tsx:379-387` (change handler), `:498-506` (`<input id="media-toolbar-file-input">`), `:514-518` (Upload button), `:539-564` (Videos dropdown → "Upload Video").
- Both call `handleFileUpload(files)` → `upload-store.ts:1100-1261`.

`handleFileUpload` is **native-only import**:

| Step | Code | Effect |
|---|---|---|
| Log picked file | `:1121-1129` | `console.debug("[media-debug] import picked file", {name,size,type,lastModified,isNativeShell,directPath})` |
| Fast path | `:1131-1140` | Tauri + on-disk `file.path` → `nativeMediaClient.importMedia(directPath)` (no 1 MiB chunking) |
| Chunk path | `:1141-1146` | `streamFileToNativeStorage(file, file.name)` — 1 MiB chunks to `octavius_ingest_blob_*` |
| Identity | `:1153-1162` | `imported.id` is authoritative; `nativeFileUrl(storedPath)` → `http://asset.localhost/...` (`1181-1182`); display name prefers `source_name` |
| Probe values | `:1163-1170` | duration/width/height/fps/size from Rust ffprobe; `undefined` stays unknown (never fabricated) |
| Mirror rows | `:1199-1234` | `addMediaAssetCmd` + `addUploadCmd` dispatched through facade with the **same id** as the native `MediaAsset` (idempotent mirror, not a duplicate) |
| Log rows | `:1213-1230` | `console.debug("[media-debug] import dispatching rows", {upload,mediaAsset})` |
| Per-file failure | `:1236-1250` | `console.error` + `sonner` toast `Import failed for <name>: <reason>`; batch continues |

After import, `uploads.tsx:53-61` and `media-toolbar.tsx:360-377` generate thumbnails with a detached `<video>` (`URL.createObjectURL`, `currentTime=1`, `canvas.toDataURL`), a **browser-only** path that also works in a static export.

### 1.2 Entry B — drag/drop onto the timeline or Source monitor
- Timeline: `features/editor/timeline/timeline.tsx:463-489` — `handleDrop` → `prepareMediaDrop` (computes `mockUpload`, `effectiveTargetTrackId`, `dropTimeMs`, `sourceRange`) → `placeMediaDrop({upload, targetTrackId, dropTimeMs, range})`. Pointer-driven drags from panels are synthesized into this same HTML5 path (`:491-499`, `:500+`).
- Source monitor: `panels/source-control-panel.tsx:449-547` — drop **only loads the monitor** (`setSourceSrc`, `setSourceName`, `setSourceAssetId`, `setSourceNativePath`, `setSourceMediaType`, `setSourceFps`, clear In/Out); it does **not** insert. Logs `[media-debug] source drop raw payload` (`:457-472`) and `[media-debug] source drop resolved` (`:489-498`). Pointer drags register a synthetic target at `:549-572`.
- `placeMediaDrop` (`upload-store.ts:976-1016`) ensures the upload row exists (`addUploadCmd` if absent, `:999-1002`), logs `[media-debug] placeMediaDrop enter/result` (`:983`, `:1006`), then routes `upload.type === "video"` → `addVideoWithAudioExtraction`, else `addFileToTimeline`.

### 1.3 Entry C — URL (Pexels / synthesized remote links)
- `features/editor/menu-item/videos.tsx:50-69` — card click `handleAddVideo` builds an `UploadedFile` with `objectUrl/src = video_files[0].link`, `filePath = src`, `duration = metadata.duration ?? 5`, `width ?? 1920`, `height ?? 1080`, then `addVideoWithAudioExtraction`. Draggable card payload at `:108-122`; same data on click at `:123-142`.
- `hooks/use-pexels-videos.ts:101-211` — `fetch("/api/pexels-videos?...&per_page=15")`; 5-minute **module-level** popular-video cache (`:54-75`, `:161-211`); no localStorage.
- Analogous URL synthesis: `menu-item/images.tsx:50`, `menu-item/audios.tsx:99`, `menu-item/elements.tsx:63,79`, `ai/tools/timeline-tools.ts:33-37`.

### 1.4 Entry D — media search import (research card)
- `features/media-search/components/MediaResultCard.tsx:49-108` — `POST /api/research/download` → blob → `new File([blob], name, ...)` → optional `showSaveFilePicker` native save (`:74-93`) → **always** `handleFileUpload([file])` (`:95`), then `toast.success("Imported …")`. Preview `<video controls muted>` at `:160-172` with `toast.error("Preview failed to load")`.

### 1.5 `addFileToTimeline` — exact sequence (`upload-store.ts:290-697`)
1. `console.log("[addFileToTimeline] upload: …")` (`:300`).
2. Duration: `knownDurationSec` (`:197-200`); still types (image/adjustment/colormatte, `:209-211`) default `STILL_IMAGE_DEFAULT_DURATION_SEC = 5` (`:194`); video/audio with unknown duration → fail `"Media duration is unknown …"` (`:306-315`).
3. Source: `preferredMediaSrc({nativePath, objectUrl})` — native asset URL wins over blob (`:324`); `console.debug("[media-debug] addFileToTimeline source resolution", …)` (`:328-336`); rewrite local `upload.objectUrl` to native URL (`:340-342`); no playable source → fail `"Media file missing — please re-import."` (`:343-348`).
4. First video sets project: `setCanvas(w,h)` only when both dimensions measured; `setFps(fps)` only when measured (`:357-371`) — unknown never stamped as 1920×1080@30.
5. Range: `resolveMediaInsertionRange(durationMs, range)` (`:169-185`, `:373-375`), read `state.ui.playheadTime` (`:376`).
6. Type/track mapping (`:379-416`): audio→audio lane, image/video/adjustment/colormatte→video lane. Target track (`:422-479`): validate group via `validateFileTypeForTrack` (`:140-154`), gap-fit `dropTimeMs` (`:442-472`) or append at max finite `display.to` (`:473-478`). No target (`:481-544`): choose empty/lowest-end lane or create `Vn`/`An` (`createdNewTrack`, `:534-544`).
7. Finite-timing invariants (`:546-554`); build `Clip` (`:556-611`) with `display`, `trim`, identity transform, `details.src`, `details.nativePath`, `width/height ?? 0`, `volume:100`, `playbackRate:1`, `audioSourceType:"standalone"` for audio, measured-or-undefined `sourceFps`, metadata. `console.debug("[media-debug] addFileToTimeline placing clip", …)` (`:614-630`).
8. **One ordered native batch** `nativeBatch = [addTrack?, addClip]` awaited via `dispatchEditorCommands` (`:631-634`) — guarantees the Rust reducer sees the lane before the clip.
9. Extend sequence duration via **local** `LOAD_PROJECT` dispatch, deliberately not facade-routed (Rust `ADD_CLIP` already extends duration; a mirrored LOAD_PROJECT would be declined and rehydrate/revert) (`:636-674`).
10. `selectClip` (`:676`) + `SET_PLAYHEAD` to clip start (`:683-684`); if paused, `driveNativeTransport(seek)`, `driveNativeAudio(seek)`, `refreshNativePreviewNow()` (`:690-694`). Return `{success, error, clipId}` (`:696`).

### 1.6 `addVideoWithAudioExtraction` — exact sequence (`upload-store.ts:705-967`)
1. Measured duration required (`:718-727`); resolve range + `preferredMediaSrc` (`:728-732`); logs `[audio-split] Starting audio extraction for:` (`:734`) and `[media-debug] audio-split enter` (`:736-748`); no URL → fail (`:749-751`).
2. **Place video first, extract in background** (`:763-769`): awaits `addFileToTimeline` so the drop is never dead for seconds; returns `{videoClipId, audioClipId: null}` (`:966`).
3. Fire-and-forget IIFE (`:775-964`): native `nativeMediaClient.extractAudio(nativeSourcePath, sourceInMs, sourceOutMs)` if shell + path (`:783-818`) → asset URL + nativePath; failure warns `[audio-split] Native audio extraction failed; falling back to web audio decode` (`:813`).
4. Web fallback `extractAudioOnly(sourceUrl, inSec, outSec)` with **25 s watchdog** (`:820-838`); timeout/failure warns `"— video clip stays audible"` (`:839-849`). `adoptExtractedAudioUrl` (`:241-279`) refuses non-native shell (`:252-255`) — a web-only companion is deliberately not created; ingest failure logs error (`:854-858`).
5. Re-read store; if video clip was deleted during extraction, skip companion (`:871-876`). Mute video via `UPDATE_CLIP details.volume:0` (`:878-881`).
6. `ensurePairedAudioTrack` (`:886`, impl `:1024-1092`): pairs by stable `pairedTrackId`, reuses an unpaired `An`, else creates it and sets both directions; logs `[ensurePairedAudioTrack] …` (`:1028,1031,1076`).
7. Mirror wav `MediaAsset` + `UploadedFile` rows into TS store (`:893-918`), build companion clip `audioSourceType:"extracted"`, `nativePath` always present, same display window, `assetId = extracted wav id` (`:920-959`); `addClip` + `linkClips([videoId,audioId])` (`:961-963`).

### 1.7 Store mutations and localStorage effects
- Engine store (`engineStore`, pure React engine) receives: `setCanvas`, `setFps`, `addUpload`, `addMediaAsset`, `addTrack`, `addClip`, `selectClip`, `SET_PLAYHEAD`, `UPDATE_CLIP`, `UPDATE_TRACK`, `linkClips`, `setPlaying`, `setVolume`; facade `dispatchEditorCommand(s)` mirrors them to authoritative Rust when the shell exists.
- localStorage: project autosave key `acs_project_v1`, debounce `800 ms` (`features/editor/layout/editor-storage.ts:8-9`, `saveProjectToStorage` `:34-40`). Reload (`loadProjectFromStorage` `:42-189`) drops blob-only uploads/clips (`:64-95`), rewrites blob `src`/`previewUrl` from `nativePath` via `nativeFileUrl` (`:84-90`), filters blob assets (`:98-105`), normalizes effects/timing/volume. Native-persistence client records that autosave stays localStorage (`bridge/native-persistence-client.ts:22-26`).
- Pexels/MediaResultCard never write localStorage directly; their engine-store rows land in the debounced `acs_project_v1` autosave. Other localStorage keys are unrelated flags (`octavius:perf-mode`, `octavius:native-diag`, `octavius.exportBackend`, `octavius.presentationTrace`, preview-quality, effect clipboard).

## 2. Transport state machines

### 2.1 Program monitor (React) — `scene/preview-transport.tsx`
- State read from engine store: `ui.playheadTime`, `ui.isPlaying`, `selectFps`; `totalMs = naturalEndMs>0 ? naturalEndMs : duration>0 ? duration : 10000`, `safeFps = fps>0 ? fps : 30` (`:82-94`). Store playhead is written at ~10 Hz by `live-playhead.ts` by design (`:17-21`).
- **Play/Pause** (`:269-287`): if native not driving, `dispatch(setPlaying(!isPlaying))`; always `driveNativeTransport({type:"toggle", currentlyPlaying:isPlaying})` + `driveNativeAudio(isPlaying ? pause : play)`.
- **Step** (`:158-171`): `frame = Math.round((playheadMs/1000)*safeFps)`, `next = max(0, frame+dir)`, dispatch `setPlayhead((next/safeFps)*1000)`, `driveNativeTransport({type:"stepFrames",frames:dir})`, audio `seek`, `notePreviewTransport("step", …)`.
- **Seek** (`:100-156`): pointerdown `beginNativeSeek()` (captures resume state), `msFromPointer = clamp((x-left)/width,0,1)*totalMs`; `seekToMs` dispatches `setPlayhead` (`skipHistory` when native driving), `driveNativeTransport({type:"seek", timeMs:t, origin:"seekBarDrag"})`, audio `seek`, `noteNativeSeek`; pointerup `finishNativeSeek()` → conditional `play`.
- DOM: 2 px progress track + 6 px playhead (`:226-255`); buttons `title="Step back 1 frame" / "Play"|"Pause" / "Step forward 1 frame"` (`:261-295`); Radix volume `min=0 max=200 step=1` (`:317-330`); `formatTimecode` readout (`:336-339`). There is **no loop control** in this strip.

### 2.2 Native transport driver (React) — `player/native-transport-driver.ts`
- Router command literals (`:143-210`, camelCase args): `octavius_playback_play|pause|seek|step_frame|stop|set_rate|set_loop|get_transport|sync_from_store`; toggle selects pause/play; `setLoop` is **transport-local, never mirrored into the project** (`:116-117`); step frames issues one `step_frame` per frame (`:169-180`).
- `applyNativeTransport` (`:264-349`): sequence monotonic guard (`:274-295`) with loop-wrap exception (`|last-out|<50 && |next-in|<50`); event ticks suppressed during a native seek session (`:268-271`); `pvLog("transport applied src=… seq=… playing=… playhead=…ms")` on transitions (`:314-318`); adopts anchor, sets authority latch from `t.playing`, pushes playhead, dispatches `setPlaying` only on change (`:339-341`).
- `driveNativeTransport` (`:423-526`): historical-preview gate (`:437-450`); shell-only `pvLog("transport intent=… rev=… installed=…")` (`:456-468`); preroll `nativePlayPending` latch (`:477-491`); `recordExecution("timeline.transport","native",…)` then `adoptResponse` revises to `"typescript"` on null/failure (`:379,388`); failures `console.error("[octavius] native transport command failed; staying on the web path", err)` (`:528-530`).
- Cadence: native clock installed via `installNativeTransport()` + rAF `installNativeAnchor()` / `installNativePlayheadClock()` (`:583-600`); web store writes ~10 Hz; all off-shell methods resolve `null`, installer is a no-op outside Tauri (`:585`).

### 2.3 Source monitor (React) — `panels/source-control-panel.tsx`
Independent `HTMLMediaElement`, **not** the engine transport. `DEFAULT_FPS = 30` (`:39`), `totalFrames = floor(duration*sourceFps)` (`:121`), `hasSource = !!sourceSrc && totalFrames>0` (`:126`).
- **rAF tick** (`:155-171`): while `playing`, if `inFrame<outFrame && currentTime >= outFrame/fps` → `currentTime = inFrame/fps` (In/Out loop); `syncMediaPosition` updates labels/playhead only when frame changes (`showFrameAt`, `:135-144`); `requestAnimationFrame`, `cancelAnimationFrame` on cleanup.
- **Play/Pause** (`:195-233`): `playMedia` swallows `AbortError` (`:195-202`); `handlePause` sets `playing=false` + sync (`:204-207`); `handleEnded` pauses then loops if In/Out set (`:209-216`); `togglePlay` pauses if playing, else snaps to In when outside range then plays (`:218-233`).
- **Step** (`:235-245`): always pause; `frame = floor(currentTime*fps + 1e-7)`; `currentTime = clamp((frame+direction)/fps, 0, duration)`.
- **In/Out** (`:247-258`): `setIn`/`setOut` use `floor(currentTime*fps+1e-7)`; `clearInOut` nulls both. **Seek** (`:260-295`): scrubber click/drag `frame = floor(pct*totalFrames)`, `goToFrame` sets `currentTime = frame/fps`.
- **Insert** (`:297-371`): builds ms range from In/Out, uses `extractAudioOnly`/`extractVideoOnly` when cross-type, synthesizes `UploadedFile`, calls `placeMediaDrop({upload, range})`, `toast.error` on failure.
- **Keyboard** (`:574-608`): only when `sourceSrc && selectedPanel==="source"` and focus not in input/textarea; `i`,`o`,`Space`,`ArrowLeft`,`ArrowRight`.
- **Media-element event logging** (`:57-88`, wired `:656-669` and `:695-708`): `[media-debug] source-video|source-audio <event>` with `srcAttr`, `currentSrc`, `scheme`, `networkState` (0 EMPTY/1 IDLE/2 LOADING/3 NO_SOURCE), `readyState` (0–4), `errorCode`, `errorName` (1 ABORTED/2 NETWORK/3 DECODE/4 SRC_NOT_SUPPORTED), `errorMessage`, `duration`, `videoWidth/Height` for `loadstart, loadedmetadata, loadeddata, canplay, canplaythrough, stalled, suspend, abort, emptied, error`. Also `[media-debug] source state` effect (`:182-193`).

### 2.4 GPUI implementation
- `apps/native-gpui/src/backend/mod.rs`: `import_media_file` (`:38-91`) calls `media_ops::import_media_file_as` then mirrors an `UploadedFile` with `object_url = ""`, `native_path = Some(path)`, same id, `add_upload` dispatch; returns `ImportedMedia` (missing dims default 1920×1080, fps 0 — `:85-89`). `source_at_playhead` (`:106-152`) resolves `details.src` (non-blob) → `media_assets.native_path` → `uploads.native_path`; source time = `playhead - display.from + trim.from`; still key = `{clip.id}:{round(time_ms/100)}`. Save/load `:155-166`.
- `bridge/backend.rs`: `prompt_and_import_media` (`:54-92`) uses native `cx.prompt_for_paths`, loops `import_media_file`, sets `notice = "Imported <name>"`; no blob chunking, no Pexels, no OS drag/drop pipeline.
- `bridge.rs`: `EngineBridge` mirrors `playhead_ms`/`playing` from the Store (`:32-44`, `:134-140`); `timecode` falls back to 30 fps (`:48-57`); `set_playhead`→`SetPlayhead`, `set_playing`→`SetPlaying` (`:92-98`); `drop_media`→`commit_external_drop` (`:104-123`) — one typed operation owns lane creation/selection/playhead/history, **no audio extraction or linking**.
- `transport.rs`: 50 seek segments / 40 volume segments (`:17-18`); `short_time` MM:SS (`:20-24`); play/prev/next/mute/volume/zoom controls (`:192-288`); click toggles `SetPlaying` (`:88-94`), step via `step_target_ms` (`:116-122`), seek via `seek_target_ms(normalised,total)` (`:168-180`). No loop/rate/In-Out.
- `ui/program_transport_model.rs`: `DEFAULT_FPS=30`, `FALLBACK_TOTAL_MS=10000` (`:7-8`); `natural_end_ms` rounds max `display.to` (`:13-24`); `total_ms` precedence mirrors React (`:44-57`); `safe_fps` from sequence (`:59-70`); `step_target_ms` frame-snapped with `round` (`:77-83`); `audible_targets` redirects extraction-muted videos to companion (`:85-124`); volume 0–200 (`:9-10`, `:138-146`).
- `ui/source_monitor.rs`: `SourceAction` enum (`:17-26`); `apply_source_action` rebuilds DTO from engine truth (`:35-111`) — marks are panel-local media time gated by clip id (`:43-76`), Prev/Next dispatch `SetPlayhead` with `±frame_step_ms` (`:77-84`), TogglePlay `SetPlaying` (`:85`), Insert → `drop_media(intent)` (`:86-102`), ToggleMute only flips a panel flag (`:103-108`). Render chrome/buttons `:145-242`. No media element, no media event logs, no rAF loop, no file drop.
- `ui/shortcut_model.rs`: 8 combos (`:12-21`); `space`→`SetPlaying(!playing)`, `c`→`SplitClip` (`:29-51`). No `I`/`O` or arrow-step shortcuts.
- `shell.rs`: playback ticker (`:135-171`) is a **100 ms background timer**: if `is_playing`, `playhead += elapsed_ms`, wraps to 0 at max `display.to`, dispatches `SetPlayhead`; `refresh_preview` every tick keyed by clip+100 ms bucket. Store-owned `SetPlaying` is the only play state.

## 3. Observable signals for a raw-CDP harness

Console (`Runtime.consoleAPICalled` / `Log.entryAdded`):
`[addFileToTimeline] upload: …`, `[addFileToTimeline] creating new track: …`,
`[media-debug] addFileToTimeline source resolution`, `… placing clip`,
`[media-debug] import picked file`, `… import dispatching rows`,
`[media-debug] placeMediaDrop enter|result`, `[media-debug] audio-split enter`,
`[audio-split] Starting audio extraction for: …`, `[audio-split] Native audio extraction failed; falling back to web audio decode`,
`[audio-split] Audio extraction timed out|failed — video clip stays audible`,
`[audio-split] native ingest of extracted audio failed …`,
`[audio-split] video clip no longer exists — skipping audio companion`,
`[ensurePairedAudioTrack] …`, `[media-debug] source state`,
`[media-debug] source drop raw payload|resolved`,
`[media-debug] source-video|source-audio <event>` (full lifecycle list above),
`Source playback failed <AbortError excluded>`, `[octavius] native transport command failed …`,
`pvLog` lines `transport intent=…` / `transport applied …` (shell only), sonner toasts on failure/import.

DOM / CDP handles (selector-agnostic where noted):
`input#file-input`, `input#media-toolbar-file-input` (`DOM.setFileInputFiles` — no OS picker needed);
button `title="Upload Media"` / `"Videos"` / `"Upload Video"`;
`div[data-media-drop-zone="source"]`; `<video>`/`<audio>` inside it (inspect `currentSrc`, `networkState`, `readyState`, `error`, `paused`, `currentTime`, `muted` via `Runtime.evaluate`);
source buttons `title="Set In Point (I)"`, `"Previous Frame (Left)"`, `"Play/Pause (Space)"`, `"Next Frame (Right)"`, `"Set Out Point (O)"`, `"Extract audio only"`, `"Extract video only"`, `Mute (Source)`;
scrubber `div.h-6.rounded-full` inside Source panel, `.studio-timecode` spans, `Frame n / total` span;
program strip buttons `title="Step back 1 frame"` / `"Play"|"Pause"` / `"Step forward 1 frame"`, 2 px progress track, Radix slider `[role=slider]` for volume;
media toolbar button `title="Volume …"` → `div[data-volume-popover][role=slider]` (aria-valuenow 0–200);
Pexels `Input[placeholder="Search videos..."]`, "Load more", result thumbnail with hover `PlusIcon`; MediaResultCard buttons `Preview|Open|Import`.
localStorage: `Runtime.evaluate("localStorage.getItem('acs_project_v1')")` to diff clips/tracks/uploads/playhead.

## 4. Step-by-step raw-CDP interaction script (selector-agnostic where needed)

Prereq: static server on `127.0.0.1:3000`, Chromium CDP on `127.0.0.1:9222`, per `behavioral/README.md:20-24`.

1. `Target.createTarget` fresh page → attach; `Page.enable`, `Runtime.enable`, `Log.enable`; collect console+exceptions into an event array; navigate to `http://127.0.0.1:3000/`, wait for `.studio-panel`/`data-media-drop-zone="source"`.
2. Seed fixture: write a known small MP4 under `%TEMP%` (no scripts — use a pre-existing fixture such as `behavioral/tools/fixture-30min.mjs` output if present).
3. File-input path: `DOM.getDocument` → `DOM.querySelector` for `input#media-toolbar-file-input` → `DOM.setFileInputFiles({files:[absPath], nodeId})`. Expect `[media-debug] import picked file`; in a static export expect **no** uploaded row and a toast error (see §5).
4. Alternatively Source path: `Runtime.evaluate` construct a `File`/`DataTransfer` from a fetched blob and dispatch `dragover`/`drop` on `div[data-media-drop-zone="source"]`; or use `Input.dispatchDragEvent`. Expect `[media-debug] source drop raw payload` + `… resolved`, then `<video>`/`<audio>` present and `[media-debug] source-video loadedmetadata`.
5. Seek/In/Out/transport: click source buttons by `title`; capture `console.debug` frame labels and `element.currentTime` before/after; press `KeyI`,`KeyO`,`Space`,`ArrowLeft`,`ArrowRight` via `Input.dispatchKeyEvent` after focusing a non-input element.
6. Play loop: click `Play/Pause (Space)` → poll `Runtime.evaluate` on `<video>.paused/currentTime` at ~60 ms for 1 s → assert In/Out wrap (`currentTime` resets to `inFrame/fps`); click again → assert `paused === true`.
7. Insert: click `Extract audio only`/`Extract video only` or the full insert button; expect `[media-debug] placeMediaDrop enter/result`, `[addFileToTimeline] …`, a new clip in `localStorage.acs_project_v1`, and (shell only) `[audio-split] …` + paired lane.
8. Program transport: click program `Play`/`Pause`/step buttons; read `localStorage.acs_project_v1.ui.playheadTime`/`isPlaying` and the timecode text before/after; drag the 2 px progress track with `Input.dispatchMouseEvent` (down/move/up) and verify playhead clamps to `totalMs`.
9. Persist: wait ≥800 ms, re-read `acs_project_v1`, snapshot clips/tracks/uploads; then `Page.reload` and verify the same clip ids survive (blob-only rows are dropped by `editor-storage.ts:64-95`).

## 5. Static-export limits (no backend / no native IPC)

- `isNativeShell()` is false: `installNativeTransportDriver()` returns a no-op (`native-transport-driver.ts:585`), every router method resolves `null`, so no Rust clock, no native preview frames, no native audio sink; program play/pause still works through engine-store dispatch.
- File-input import fails: `handleFileUpload` calls `streamFileToNativeStorage` (`:1141-1146`), which needs `invoke` absent; files are not registered (`Import failed …` toast). Pexels `/api/pexels-videos` and research `/api/research/download` return 404 on a static server, so entries C and D cannot produce clips unless those APIs are stubbed.
- `adoptExtractedAudioUrl` throws `"Extracted audio requires the native shell"` (`upload-store.ts:252-255`); even when web decode succeeds, no audio companion is created — the video clip intentionally stays audible (`:755-766`, `:854-858`).
- What **is** drivable: Source monitor file drop (blob URL), media element playback/In-Out/step/scrub, `extractVideoThumbnail`, program store transport, volume sliders, and localStorage autosave/`acs_project_v1` reload — all observable via CDP console/DOM/storage.

## 6. React → GPUI gap table

| Behavior | React truth (evidence) | GPUI port (evidence) | Gap |
|---|---|---|---|
| Native file import | `upload-store.ts:1100-1261` (direct path or 1 MiB streaming, ffprobe, one id in both stores) | `bridge/backend.rs:54-92`, `backend/mod.rs:38-91` (native picker + in-process import) | **Partial** — picker works, no chunked webview ingest, no `source_name` display nuance in bin |
| Drag/drop placement with drop time + track validation | `timeline.tsx:463-489`, `upload-store.ts:422-478` (gap-fit, `validateFileTypeForTrack`) | `bridge.rs:104-123` + `commit_external_drop`; `ui/panels.rs:277-292` builds `DropIntent` with `drop_time_ms: None` | **Divergent** — no CDP-equivalent gap-fit drop; GPUI uses typed whole-drop op |
| Pexels / URL insert | `videos.tsx:50-69`, `use-pexels-videos.ts:101-211` | no API hook / URL import anywhere in `apps/native-gpui/src` | **Not implemented** |
| Media-search research import | `MediaResultCard.tsx:49-108` | none | **Not implemented** |
| Video + extracted-audio companion, mute video, `linkClips`, paired `An` lane | `upload-store.ts:705-967`, `1024-1092` | `commit_external_drop` only (`bridge.rs:104-123`); no extraction/link path in `native-gpui/src` | **Not implemented** — biggest behavioral gap |
| Source monitor media element + rAF In/Out loop | `source-control-panel.tsx:57-88,155-171,204-216` | `ui/source_monitor.rs:35-111,145-242` (no element, no events, no rAF) | **Not implemented** — marks are panel-local, no playback loop |
| Source file drop into monitor | `source-control-panel.tsx:449-547` | none in `source_monitor.rs` | **Not implemented** |
| Frame step semantics | Source `floor(t*fps+1e-7)` (`source-control-panel.tsx:240`); Program `round(t*fps)` (`preview-transport.tsx:160`) | Program `round` (`program_transport_model.rs:78-83`); Source `playhead ± 1000/fps` (`source_monitor.rs:77-84`) | **Divergent** — GPUI source step is not frame-snapped; two React conventions collapsed into one |
| Play ticker / cadence | rAF anchor + ~10 Hz store writes (`native-transport-driver.ts:583-600`, `preview-transport.tsx:17-21`) | 100 ms wall-clock timer (`shell.rs:135-171`) | **Divergent** — GPUI advances by elapsed ms, wraps at end, no rAF |
| Loop / rate / stop / seek origin | `native-transport-driver.ts:116-125,189-209,423-526` | no commands beyond `SetPlayhead`/`SetPlaying` (`bridge.rs:92-98`) | **Not implemented** |
| Sequence/timecode timebase | measured fps or fallback 30 (`upload-store.ts:357-371`, `preview-transport.tsx:94`) | `timecode` fallback 30 (`bridge.rs:48-57`), `safe_fps` from sequence (`program_transport_model.rs:59-70`) | **Matched** (with fallback parity) |
| In/Out keyboard `i`/`o`, arrows | `source-control-panel.tsx:574-608`, UX doc `UX_AND_INTERACTIONS.md:88` | registry has only `space`/`c`/undo/redo (`shortcut_model.rs:12-21`) | **Not implemented** |
| Observable console/DOM signals | full `[media-debug]` + media lifecycle logging (§3) | no CDP surface; GPUI native logs/toasts via `notice` (`bridge/backend.rs:12-19`) | **Different observability model** — harness cannot reuse React assertions |
| localStorage autosave | `acs_project_v1`, 800 ms (`editor-storage.ts:8-9,34-40`) | native file save/load (`bridge/backend.rs:116-205`) | **Divergent** — different persistence authority |

Status legend: Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented. This is a read-only source study: **no tests were run, no code changed, no audit claimed** beyond source inspection.

## 7. Summary

- React import funnels four entry points into `handleFileUpload`/`placeMediaDrop`, then `addFileToTimeline`, with video routed through background audio extraction and track pairing.
- Program transport is store/Rust-clock driven (play/pause/frame-step/seek/loop/rate), while the Source monitor owns a separate HTML media element with its own rAF In/Out loop and full lifecycle logging.
- GPUI has typed `SetPlayhead`/`SetPlaying` and a 100 ms wall-clock ticker plus matched duration/fps/volume models, but no extraction, Pexels/research import, Source media element, loop/rate, or CDP-observable DOM.
- The largest behavioral gaps are audio-companion creation/linking, source-monitor playback and In/Out looping, and frame-step semantics (GPUI source step is not frame-snapped).
- A static export can drive Source file-drop, media playback/In-Out/step, program store transport and localStorage, but cannot drive native import, extraction/adoption, or the Rust transport clock.
