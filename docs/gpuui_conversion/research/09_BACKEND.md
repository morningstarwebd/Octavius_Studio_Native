# 09 — BACKEND / BRIDGE CONNECTION (exhaustive functional research)

> Source of truth: current React/TypeScript code under `apps/editor-ui/src`, cross-checked
> against the Rust command handlers under `apps/desktop/src-tauri/src` and
> `rust/engine/crates/octavius-core/src/commands.rs` where a wire name needed verifying.
> This document records **functional architecture**, not pixel geometry. Every string,
> channel name, field name and type below is verbatim from the code.

## Files read in full (this domain)

| # | File (base `apps/editor-ui/src/features/editor/`) |
|---|---|
| 1 | `bridge/dispatch-facade.ts` |
| 2 | `bridge/native-event-bridge.ts` |
| 3 | `bridge/native-authority.ts` |
| 4 | `bridge/native-command-scope.ts` |
| 5 | `engine/engine-provider.tsx` |
| 6 | `engine/engine-core.ts` |
| 7 | `engine/engine-core/commands.ts` (the canonical `EditorCommand` union) |
| 8 | `engine/engine-core/types/{index,part_01,part_02}.ts` (payload model types) |
| 9 | `engine/engine-core/{store,reducer,factories,index}.ts` |
| 10 | `engine/selectors/{index,part_01,part_02}.ts` |
| 11 | `engine/engine-hooks.ts`, `engine/index.ts` |
| 12 | `player/native-transport.ts` (there is no `bridge/native-transport.ts`) |
| 13 | `bridge/native-audio-transport.ts` |
| 14 | `bridge/native-content-driver.ts` (the only `native-content-*.ts`) |
| 15 | `bridge/native-persistence-client.ts` |
| Supporting (read to complete revision/readback/preview/transport story): | `bridge/native-invoke.ts`, `bridge/native-revision-mirror.ts`, `bridge/native-authority-hydrate.ts`, `bridge/native-history-client.ts`, `bridge/native-history-state.ts`, `bridge/native-history-actions.ts`, `bridge/native-readback-client.ts`, `bridge/native-preview-render-client.ts`, `player/native-transport-driver.ts`, `player/native-preview-driver.ts`, `player/native-preview.ts`, `player/native-playhead-anchor.ts`, `player/webgpu-preview-canvas.tsx` |

---

## 1. Big picture — how a click reaches Rust and how pixels/state come back

```
                     WRITE PATH
React component
  └─ useEngineDispatch() / dispatchEditorCommand() / dispatchEditorCommands()
       └─ createEditorDispatcher / createEditorBatchDispatcher  (dispatch-facade.ts)
            1. local: EngineStore.dispatch(command)  → TS reducer → listeners → selectors
            2. native leg (only if isNativeShell() && isNativelyRoutable()):
                 nativeContentRouter.dispatch / batchCommands / * mirrors
                 └─ invokeNative("octavius_dispatch", { command })
                      (window.__TAURI_INTERNALS__.invoke) → Rust store reducer
            3. if reducer declines (false) and command is render-affecting:
                 reconcileNativeDecline() → getProject() → hydrateFromNativeProject()

                     READ / PUSH-BACK PATH
Rust  ──emit──>  octavius://project-changed { revision, changed[] }  → native-revision-mirror
                                                                      → history snapshot refresh
Rust  ──emit──>  octavius://playback-tick / playback-anchor → native-transport / anchor → live playhead
Rust  ──emit──>  octavius://preview-frame (PNG) / WebGPU channel → preview mirror → canvas
UI    ──invoke─> octavius_get_project / octavius_project_hydrate  (explicit gesture-boundary hydrate)
                 └─ engineStore.dispatch({type:"LOAD_PROJECT", payload:{project}}, {skipHistory:true})
                    → resetHistory() → keyframe rehydrate → clock sync → audio stale → history refresh
```

Core invariant (the single most important design rule in this codebase): **Rust is the sole
writer of record inside the native shell.** The TypeScript store still runs on every edit —
but as a *non-undoable optimistic preview* that is superseded by Rust truth at the next
hydrate boundary. Web build (no shell): TS store is the only authority, behavior unchanged.

---

## 2. IPC transport primitives

### 2.1 `bridge/native-event-bridge.ts` — zero-dependency Tauri 2 adapter

Deliberately does **not** import `@tauri-apps/api` (web build must stay dependency-clean and
platform-unaware). It speaks the protocol Tauri injects into the page. Verified against
Tauri 2.11.5.

- `getInternals()` reads `window.__TAURI_INTERNALS__`, checks capability-by-capability:
  `invoke`, `transformCallback`, `unregisterCallback` must all be `function`, else returns `null`.
  This is the definition of "in the shell".
- `isNativeShell(): boolean` → `getInternals() !== null`. Every native surface degrades to a
  no-op / `null` off-shell, which is what keeps the web product frozen.
- `NativeEventEnvelope<T> = { event: string; payload: T; id: number }`.
  Tauri's event script hands the handler `{ event, payload, id }`; the adapter **unwraps
  `.payload`** before calling the caller's handler.
- `listenNativeEvent<T>(event, handler, subscription?)`:
  - registers `internals.transformCallback(...)`,
  - invokes `plugin:event|listen` with payload `{ event, target: { kind: "Any" }, handler: callbackId }`
    (EventTarget is `#[serde(tag="kind")]`; `Any` is the only target that matches a shell-wide `app.emit`),
  - resolves a Rust `eventId: number`, calls `subscription.onReady?.(id)`,
  - returns an **idempotent** `UnlistenFn` that invokes `plugin:event|unlisten` with
    `{ event, eventId: id }` then calls `internals.unregisterCallback(callbackId)`,
  - `subscription.onError?.(error)` on listen failure; handles StrictMode double-mount races
    (`disposed` flag + generation-safe teardown).
  - **No polling, no timers** in this file (contractual: push-only).
- `reportBootReady()` — fire-and-forget `invokeNative<string>("octavius_ping")`; the shell marks
  its `ipc-ready` boot stage and disarms the startup watchdog. Failures logged, never thrown.
- Re-exports `invokeNative`, `DEFAULT_INVOKE_TIMEOUT_MS`, `NativeInvokeOptions` from
  `bridge/native-invoke.ts` (dozens of modules import from here; public surface unchanged).

### 2.2 `bridge/native-invoke.ts` — hang-proof invoke

- `invokeNative<T>(command, args?, options?): Promise<T> | null`.
  - `null` off-shell (no internals) → caller no-ops.
  - calls `internals.invoke<T>(command, args)`.
  - races the promise against a `setTimeout` bound; default `DEFAULT_INVOKE_TIMEOUT_MS = 60_000`
    (per-call `options.timeoutMs`; non-positive disables the bound). A rejected/hung callback
    (WebView reload mid-call) rejects with `Native command "<command>" timed out after <n>ms (the shell may have reloaded mid-call).` — prevents a silent forever-hang.
  - timer lives here (not in the push-only event bridge).

### 2.3 Tauri argument casing

Tauri 2 renames command arguments to **camelCase** by default (`ArgumentCase::Camel`). Rust
`time_ms: f64` is therefore sent as `{ timeMs }`; `assets_dir` as `{ assetsDir }`;
`volume_0_1` as `{ volume01 }`; `range_effects` as `{ rangeEffects }`; etc. Sending snake_case
fails at the boundary. The generic dispatch command takes `{ command }` (Rust param
`command: serde_json::Value`) and the wire payload is the `{ type, payload }` object verbatim —
no wrapper. Command strings are kept as **literals directly inside `invoke(...)` calls** so
`verify/bridge-wiring-gate.mjs` can scan source text for `invoke("<command>")`.

---

## 3. The command model — `EditorCommand` (exact field names & types)

Source: `engine/engine-core/commands.ts` (also duplicated verbatim in `engine/engine-core.ts`,
re-exported via `engine-core/index.ts` → `engine-core.ts` → `engine/index.ts`). Shape: frozen
`{ type: string; payload?: ... }`; the **same object** is given to the TS reducer and Rust.
Rust's enum uses `#[serde(rename = "TYPE_STRING")]` per variant, so the `type` string is the
wire discriminant. Payload field names are camelCase on the wire.

### 3.1 Track
| `type` | payload |
|---|---|
| `ADD_TRACK` | `{ track: Track }` |
| `REMOVE_TRACK` | `{ trackId: string }` |
| `UPDATE_TRACK` | `{ trackId: string; locked?: boolean; muted?: boolean; hidden?: boolean; name?: string; order?: number; pairedTrackId?: string; solo?: boolean }` |
| `SET_TRACK_EFFECTS` | `{ trackId: string; effects: AppliedEffect[] }` |
| `INSERT_TRACK_ABOVE` | `{ sourceTrackId: string }` |
| `INSERT_TRACK_BELOW` | `{ sourceTrackId: string }` |
| `CLONE_CLIP_TO_NEW_LANE` | `{ clipId: string; position: "above" \| "below" }` |

### 3.2 Clip CRUD / split / clone / groups / merge
| `type` | payload |
|---|---|
| `ADD_CLIP` | `{ clip: Clip; trackId?: string }` |
| `DELETE_CLIP` | `{ clipIds: string[] }` |
| `MOVE_CLIP` | `{ clipId: string; newStart: number; newTrackId?: string }` |
| `CLEAR_ALL` | `payload?: undefined` |
| `SPLIT_CLIP` | `{ clipId: string; splitTimeMs: number }` |
| `CLONE_CLIP` | `{ clipId: string }` |
| `LINK_CLIPS` | `{ clipIds: string[] }` |
| `UNLINK_CLIPS` | `{ clipIds: string[] }` |
| `MERGE_CLIPS` | `{ clipIds: string[] }` |
| `UNMERGE_CLIP` | `{ clipId: string }` |

### 3.3 Clip properties / trim
| `type` | payload |
|---|---|
| `UPDATE_CLIP` | `{ clipId: string; details?: Record<string, unknown>; transform?: Partial<Transform>; display?: { from?: number; to?: number }; trim?: { from?: number; to?: number }; name?: string; appliedEffects?: AppliedEffect[] }` (plain deep merge, no marker sentinels) |
| `TRIM_CLIP` | `{ clipId: string; display: { from: number; to: number }; trim?: { from: number; to: number } }` |
| `TRIM_CLIP_EDGE` | `{ clipId: string; edge: "left" \| "right"; newTrim: { from: number; to: number }; ripple: boolean; recovery?: "soft" \| "full" }` — reducer clamps to soft/hard bounds, recomputes display, linked-AV sync, ripple shifts downstream clips, shrinks touching transitions |

### 3.4 Effects / transitions
| `type` | payload |
|---|---|
| `APPLY_EFFECT` | `{ clipId: string; effect: AppliedEffect }` |
| `REMOVE_EFFECT` | `{ clipId: string; effectId: string }` |
| `UPDATE_EFFECT` | `{ clipId: string; effectId: string; params: Record<string, unknown> }` |
| `TOGGLE_EFFECT` | `{ clipId: string; effectId: string; enabled: boolean }` |
| `APPLY_TRANSITION` | `{ outgoingClipId: string; incomingClipId: string \| null; kind: string; durationMs: number; transitionId?: string; alignment?: "center"\|"start"\|"end"; easing?: Transition["easing"]; params?: TransitionParams; reverse?: boolean; placement?: TransitionPlacement }` |
| `REMOVE_TRANSITION` | `{ transitionId: string }` |
| `UPDATE_TRANSITION` | `{ transitionId: string; changes: Partial<Pick<Transition, "durationMs"\|"alignment"\|"easing"\|"params"\|"reverse">> }` |

### 3.5 UI / transport state (mirrors into `ui`)
| `type` | payload |
|---|---|
| `SET_SELECTION` | `{ clipIds: string[] }` |
| `SET_PLAYHEAD` | `{ timeMs: number }` |
| `SET_PLAYING` | `{ playing: boolean }` |
| `SET_PLAYBACK_RATE` | `{ rate: number }` |
| `SET_MARK_IN` | `{ timeMs: number \| null }` |
| `SET_MARK_OUT` | `{ timeMs: number \| null }` |
| `CLEAR_MARKS` | `payload: Record<string, never>` |
| `SET_ZOOM` | `{ zoom: number }` |
| `SET_SCROLL` | `{ scrollX?: number; scrollY?: number }` |
| `SET_CANVAS` | `{ width: number; height: number }` |
| `SET_FPS` | `{ fps: number }` |
| `UNDO` | — |
| `REDO` | — |
| `SET_CLIP_LABEL` | `{ clipId: string; label: string \| undefined }` |
| `LOAD_PROJECT` | `{ project: Project }` — **Rust reducer rejects this by design**; full replace is the loader's job, so the UI applies it locally only |

### 3.6 Layout / grading / panel / crop / export / folder / tool
| `type` | payload (abridged to exact field names) |
|---|---|
| `SET_LAYOUT` | `{ activeMenuItem?: string\|null; showMenuItem?: boolean; showControlItem?: boolean; showToolboxItem?: boolean; activeToolboxItem?: string\|null; floatingControl?: string\|null; drawerOpen?: boolean; controItemDrawerOpen?: boolean; typeControlItem?: string; labelControlItem?: string; showVideoScopes?: boolean; workspace?: "edit"\|"color"\|"audio"\|"agenting" }` (note the misspelling `controItemDrawerOpen` is the real field) |
| `SET_GLOBAL_GRADING` | `{ enabled?: boolean; params?: Record<string, unknown> }` |
| `SET_PROJECT_MASTER_VOLUME` | `{ volume: number }` |
| `SET_ROTOSCOPE_PANEL_OPEN` | `{ open: boolean }` |
| `SET_ROTOSCOPE_PANEL_POSITION` | `{ x: number; y: number }` |
| `SET_TEXT_BEHIND_ROTOSCOPE` | `{ enabled: boolean }` |
| `SET_CLIP_ROTOSCOPE_FLAGS` | `{ clipId: string; isRotoscopeSubject?: boolean; rotoscopeSourceTrackId?: string\|null; rotoscopeMatteSetId?: string\|null; rotoscopeMatteVersion?: number\|null; rotoscopeMatteQuality?: "clean"\|"incomplete"\|null }` |
| `SET_AUDIO_GRAPH_PANEL_OPEN` | `{ open: boolean }` |
| `SET_AUDIO_GRAPH_PANEL_POSITION` | `{ x: number; y: number }` |
| `SET_CROP_TARGET` | `{ target: string \| null }` |
| `SET_CROP_AREA` | `{ area: [number, number, number, number] }` |
| `SET_CROP_SRC` | `{ src: string }` |
| `SET_CROP_ELEMENT` | `{ element: string \| null }` |
| `SET_CROP_STATE` | `{ fileLoading?: boolean; step?: number; scale?: number; size?: { width: number; height: number } }` |
| `CLEAR_CROP` | `payload?: undefined` |
| `SET_EXPORT_STATE` | `{ projectId?, exporting?, exportType?: "json"\|"mp4", exportProgress?, exportOutput?: {url,type,path?}\|null, displayProgressModal?, exportStage?, exportDetail?, exportElapsedMs?, exportEstimatedMs?, exportTotalFrames?, exportCurrentFrame? }` |
| `SET_FOLDER_STATE` | `{ valueFolder?: string; folderVideos?: unknown[] }` |
| `SET_TOOL` | `{ tool: "select"\|"trackSelect"\|"rippleEdit"\|"razor"\|"pen"\|"rectangle"\|"hand"\|"text" }` |

### 3.7 Uploads / files / fonts / keyframes / runtime refs / markers / cache / guides / ripple
| `type` | payload |
|---|---|
| `ADD_UPLOAD` | `{ upload: UploadedFile }` |
| `UPDATE_UPLOAD` | `{ id: string; patch: Partial<UploadedFile> }` |
| `REMOVE_UPLOAD` | `{ id: string }` |
| `CLEAR_UPLOADS` | `payload?: undefined` |
| `ADD_FOLDER` | `{ folder: ProjectFolder }` |
| `REMOVE_FOLDER` | `{ id: string }` |
| `RENAME_FOLDER` | `{ id: string; name: string }` |
| `MOVE_FILE_TO_FOLDER` | `{ fileId: string; folderId: string \| null }` |
| `ADD_MEDIA_ASSET` | `{ asset: MediaAsset }` |
| `SET_UPLOAD_MODAL` | `{ show: boolean }` |
| `SET_FONTS` | `{ fonts: FontData[] }` |
| `SET_KEYFRAME_TRACK` | `{ clipId: string; property: string; track: KeyframeTrack }` |
| `REMOVE_KEYFRAME_TRACK` | `{ clipId: string; property: string }` |
| `SET_KEYFRAME_TRACKS` | `{ clipId: string; tracks: Record<string, KeyframeTrack> }` (one undo entry; mirrors Rust `SetKeyframeTracks`) |
| `REMOVE_KEYFRAME_TRACKS` | `{ clipId: string; properties: string[] }` |
| `CLEAR_KEYFRAMES_FOR_CLIP` | `{ clipId: string }` |
| `SET_SCENE_MOVEABLE_REF` | `{ ref: unknown }` — **the only UI/runtime-only command; never sent to Rust** |
| `SET_BACKGROUND` | `{ background: { type: "color" \| "image"; value: string } }` |
| `SET_VIEW_TIMELINE` | `{ visible: boolean }` |
| `ADD_MARKER` | `{ marker: TimelineMarker }` |
| `REMOVE_MARKER` | `{ id: string }` |
| `UPDATE_MARKER` | `{ id: string; updates: Partial<TimelineMarker> }` |
| `MOVE_MARKER` | `{ id: string; timeMs: number }` |
| `CLEAR_MARKERS` | `payload?: undefined` |
| `APPLY_SEGMENT_CACHE` | `{ clipIds: string[]; cacheId: string; compositionHash: string }` |
| `INVALIDATE_SEGMENT_CACHE` | `{ clipIds: string[] }` |
| `SET_GUIDES` | `{ visible?, composition?: Partial<PreviewGuideState["composition"]>, aspectRatio?, safeZone?: { enabled?, presetId?, visibleKinds?, opacity? }, customOverlay? }` (UI-only overlays, never exported) |
| `RIPPLE_DELETE` | `{ regions: { from: number; to: number }[]; scope: { mode: "all-unlocked" } \| { mode: "selected-tracks"; trackIds: string[] }; preserveLinkedSync?: boolean }` |
| `RESOLVE_OVERWRITE` | `{ clipIds: string[] }` |

`SET_PLAYER_REF` was **removed** (Phase 3, Remotion player gone); the native playback clock owns time, mirrored into `ui.playheadTime`.

### 3.8 Wire-model types (payload inner shapes — exact fields)
- `Project`: `id, name, version, rootSequenceId, sequences: Record<string, Sequence>, tracks: Record<string, Track>, clips: Record<string, Clip>, assets, effects, transitions: Record<string, Transition>, captions, keyframes, markers, ui: UIState, uploads: UploadedFile[], folders: ProjectFolder[], mediaAssets: MediaAsset[], showUploadModal, fonts: FontData[], keyframesByClip: Record<string, Record<string, KeyframeTrack>>, sceneMoveableRef: unknown, background, viewTimeline, timelineMarkers: TimelineMarker[], globalGrading: GlobalGradingState, masterVolume?: number`.
- `Track`: `id, type:"video"|"audio"|"text"|"caption"|"overlay"|"motion-graphic", group:"subtitle"|"text"|"video"|"audio", name, order, locked, muted, hidden, clipIds: string[], format?: "stereo"|"mono"|"adaptive"|"5.1", pairedTrackId?, solo?, appliedEffects?: AppliedEffect[]`.
- `Clip`: `id, type:"video"|"audio"|"image"|"text"|"caption"|"transition"|"shape"|"overlay"|"colormatte"|"adjustment"|"motion-graphic", trackId, assetId?, name, display:{from,to}, trim:{from,to}, transform: Transform, details: Record<string, unknown>, appliedEffects: AppliedEffect[], effectIds: string[], keyframeIds: string[], metadata?,` plus rotoscope flags `isRotoscopeSubject?, rotoscopeSourceTrackId?, rotoscopeMatteSetId?, rotoscopeMatteVersion?, rotoscopeMatteQuality?: "clean"|"incomplete"`, `linkGroupId?, sourceFps?, sourceDuration?, insertionIn?, insertionOut?, label?, isMerged?, mergedClipData?: Clip[]`.
- `Transform`: `x, y, scaleX, scaleY, rotate, opacity (0–1, the single canonical opacity slot — never `details.opacity`), flipX, flipY, anchorX, anchorY`.
- `Transition`: `id, kind, outgoingClipId, incomingClipId: string|null, placement:"IN"|"OUT"|"BETWEEN", durationMs, alignment:"center"|"start"|"end", easing:"linear"|"ease-in"|"ease-out"|"ease-in-out"|"ease-in-out-cubic", params, reverse, handles:{leftAvailableMs,rightAvailableMs,warning}`.
- `AppliedEffect`: `{ id, kind, params: Record<string, unknown>, enabled }`.
- `Mask`: `id, name, enabled, type:"oval"|"rectangle"|"custom", shape:"circle"|"ellipse"|"rect"|"polygon", centerX, centerY, radiusX, radiusY, x, y, width, height, cornerRadius, points: MaskPoint[], closed, rotation?, feather, opacity, expansion, inverted, combine?: MaskCombineMode ("none"|"add"|"subtract"|"intersect"|"lighten"|"darken"|"difference"; absent=lighten), pathKeyframes?, promptPoints?, matteSetId?, matteVersion?, matteAssetId?, maskAssetId?, mattePtsUs?, matteTimeDomain?:"clip"|"source"|"timeline", matteWidth?, matteHeight?, matteFormat?:"r8"|"r16f", matteAlpha?:"coverage"|"inverted", missingMatte?:"fail"|"transparent"|"opaque"`.
- `TimelineMarker`: `id, timeMs, endTimeMs?, label, color:"color1".."color10", type:"sequence"|"clip", clipId?, notes?`.
- `UIState`: `selection: string[], activeTrackId?, playheadTime, isPlaying, playbackRate, markIn: number|null, markOut: number|null, zoom, scrollX, scrollY, timelineVisible, activeMenuItem, showMenuItem, showControlItem, showToolboxItem, activeToolboxItem, floatingControl, drawerOpen, controItemDrawerOpen, typeControlItem, labelControlItem, cropTarget, cropArea, cropSrc, cropElement, cropFileLoading, cropStep, cropScale, cropSize, projectId, exporting, exportType, exportProgress, exportOutput, displayProgressModal, exportStage, exportDetail, exportElapsedMs, exportEstimatedMs, exportTotalFrames, exportCurrentFrame, valueFolder, folderVideos, activeTool, showVideoScopes, workspace, rotoscopePanelOpen, sendTextBehindRotoscopeSubject, rotoscopePanelPosition?, audioGraphPanelOpen, audioGraphPanelPosition?, guides: PreviewGuideState`.
- IDs: `nanoid()` (crypto.randomUUID→21 hex chars, else `id_<ts>_<counter>_<rand>`); effect IDs `newEffectId(kind)` → `effect_${kind}_${nanoid()}`.

---

## 4. Dispatch pipeline — `dispatch-facade.ts` (Lock 1: THE single dispatch boundary)

Public entry points:

| Export | Signature / role |
|---|---|
| `createEditorDispatcher(dispatchLocal, deps?)` | returns `(command, opts?) => Promise<boolean \| null>` |
| `dispatchEditorCommand` | module-level, bound to `engineStore.dispatch`; for AI tools / drop handlers that can't use hooks |
| `createEditorBatchDispatcher(dispatchLocal, deps?)` | returns `(commands, opts?) => Promise<boolean \| null>`; one user intent = one undo entry |
| `dispatchEditorCommands` | module-level batch over `engineStore` |
| `isRenderAffectingCommand(cmd)` | `!HARMLESS_DECLINE_TYPES.has(cmd.type)` |
| `FacadeDispatchOpts` | `{ skipHistory?: boolean; onNativeError?: (error: unknown) => void }` |
| `FacadeDeps` | `{ isShell, isAuthority, router, reportError, reconcileDecline? }` (injectable seams) |

`useEngineDispatch()` (engine-provider.tsx) builds `createEditorDispatcher(store.dispatch)`
once per store and returns a **void-returning** `(command, opts?)` so 60+ fire-and-forget call
sites (incl. `Draggable onStop`) keep compiling. The facade promise never rejects (failures
resolve `null` via the reporter). Callers needing the native outcome import the facade/
`mirrorCommandToNative` directly.

Single-command algorithm (order is load-bearing):
1. **Preview guard**: if `isBlockedDuringPreview(command.type)` → report `editing is disabled during historical preview: ${command.type}` and resolve `false`.
2. **Local leg first, synchronously**: `dispatchLocal(command, { skipHistory })`. Under native
   authority `localSkipHistory = true` **unconditionally** (force, not `??`) so Rust is the only
   undo authority; otherwise `opts?.skipHistory ?? false`.
3. **Scope guard**: `if (!isNativelyRoutable(command)) return null` (UI-only command stops here).
4. **Shell guard**: `if (!deps.isShell()) return null`.
5. **Native leg**: `router.dispatch(command)` → `Promise<boolean|null>`:
   - `true` applied, `false` reducer declined as no-op, `null` no shell / failed.
   - If `false` and render-affecting → report `native declined ${command.type} (reducer returned false)`, log `dispatch ${command.type} DECLINED by Rust (reconciling from authoritative truth)`, call `reconcileDecline(command.type)` (dynamic import of `native-authority-hydrate.reconcileNativeDecline`, avoiding a static hydrate→facade cycle).
   - Otherwise log `dispatch ${command.type} native=${result === null ? "n/a" : result ? "applied" : "declined-noop"}`.
   - Rejections → `onNativeError?.(error)` or `console.error("[dispatch-facade] native dispatch failed", error)`, resolve `null`.

`HARMLESS_DECLINE_TYPES` (declines are silent, no reconcile):
`SET_PLAYHEAD`, `SET_SELECTION`, `SET_ZOOM`, `SET_SCROLL`, `SET_PANEL`, `SET_MARKERS`, `UNDO`, `REDO`.
(Note `SET_PANEL` / `SET_MARKERS` also appear in Rust's preview-allow list but are not in the
current TS union — historical leftovers.)

Batch algorithm (`mirrorOrderedBatch`):
- Apply every command locally, in order, synchronously (same skipHistory rule).
- Filter to routable commands; `null` if none routable or off-shell.
- Prefer `router.batchCommands(commands)` (native `batch_begin` → sequential `octavius_dispatch` → `batch_end`; on decline/error `batch_cancel {restore:true}`).
- Fallback: `batchBegin()` → sequential `router.dispatch()` → `batchEnd()`; any `false` or throw → `cancel(true)` (native snapshot rollback), report `native declined ... (reducer returned false)`, reconcile, resolve `null`.
- Rationale in code: native reducer declines `ADD_CLIP` whose track doesn't exist yet, so ordering +
  one undo entry matter (media drop = create lane then clip).

---

## 5. Authority rules — `bridge/native-authority.ts` (Lock 2)

- `AuthorityMode = "mirror" | "native-authority"`.
- `NATIVE_AUTHORITY_DEFAULT: AuthorityMode = "native-authority"` (single flip point).
- `getAuthorityMode(): AuthorityMode` → `mirror` outside the shell unconditionally. In shell,
  reads environment **once**: `window.__octaviusNativeAuthority: boolean` takes precedence; else URL
  query flag `NATIVE_AUTHORITY_QUERY_FLAG = "nativeAuthority"` with values `1|true` → native-authority, `0|false` → mirror; else the build default.
- `isNativeAuthority()` → `getAuthorityMode() === "native-authority"`.
- `hasAuthorityOverride()` → shell && an override was in effect (reported, never silent).
- Test hooks: `__setAuthorityModeForTests(mode|null)`, `__isAuthorityPinnedForTests()`.

Consequences in the facade: local leg `skipHistory=true` under authority; under `mirror` the TS
reducer is a real co-writer. Native history depth = 120 (`octavius-core/history.rs`); web cap
`MAX_HISTORY = 10` (`engine-core/types/part_02.ts`). `engineStore.resetHistory()` drops both TS
stacks after native hydrates (undo/redo/paste/open) so a later local undo can't restore state
neither store owns. `engineStore.undo()/redo()/resetHistory()` all return early when `isPreviewModeActive()`.

---

## 6. Which commands cross the boundary — `bridge/native-command-scope.ts`

- `NATIVE_UI_ONLY_COMMANDS: readonly UiOnlyCommand[]` = exactly one entry:
  `{ type: "SET_SCENE_MOVEABLE_REF", reason: "Payload is the live scene-moveable instance (a drag/gesture controller ref) … runtime state, not project state." }`.
- `isNativeUiOnly(cmd)` / `isNativelyRoutable(cmd)` (inverse) / `nativeUiOnlyCommandTypes()`.
- Consulted **twice**: early-out in the facade and a structural guard in the content router
  (so call sites importing the router directly — timeline paste, menu paste, keyframe store —
  can't leak it). Routing it previously produced serde `invalid command: unknown variant SET_PLAYER_REF` (now removed).
- A command that merely lacks a Rust handler is a *native gap*, not UI-only — it belongs in Rust's enum.
- Contract test `tests/native-command-scope-contract.test.ts` derives the set from `engine-core.ts` + Rust `commands.rs`.

---

## 7. The actual mutation surface — `bridge/native-content-driver.ts`

`createNativeContentRouter(nativeInvoke)` returns `NativeContentRouter`. All invokes are
serialized through a promise queue (`enqueue`) so ordering is deterministic; `invoke()` wraps
`nativeInvoke` and converts `null` → resolved `null`. Exported singleton:
`nativeContentRouter = createNativeContentRouter(invokeNative)`.
Also `mirrorCommandToNative(command, onError?)` (legacy helper, reports to
`console.error("[native-content-driver] native dispatch failed", error)` if no handler).

Exact commands and wire args:

| Router method | IPC command | args | resolves |
|---|---|---|---|
| `dispatch(command)` | `octavius_dispatch` | `{ command }` (`{type,payload}` verbatim) | `boolean \| null` |
| `batchCommands(commands)` | `octavius_batch_begin`, then N× `octavius_dispatch`, then `octavius_batch_end`; on failure `octavius_batch_cancel` `{ restore: true }` | — | `boolean \| null` |
| `batchBegin()` / `batchEnd()` | `octavius_batch_begin` / `octavius_batch_end` | — | `null` |
| `batchCancel(restore)` | `octavius_batch_cancel` | `{ restore }` | `null` |
| `copyToClipboard(clipIds)` | `octavius_clipboard_copy` | `{ clipIds: string[] }` | `boolean \| null` |
| `pasteFromClipboard(playheadMs)` | `octavius_clipboard_paste` | `{ playheadMs: number }` | `boolean \| null` (Rust mints authoritative ids; caller hydrates) |
| `keyframeAdd(a)` | `octavius_keyframe_add` | `{ clipId, property, timeMs, value, interpolation, keyframeId }` (optional fields sent as explicit `null`) | `boolean \| null` |
| `keyframeUpdate(a)` | `octavius_keyframe_update` | `{ clipId, property, keyframeId, value, interpolation }` | `boolean \| null` |
| `keyframeRemove(a)` | `octavius_keyframe_remove` | `{ clipId, property, keyframeId }` | `boolean \| null` |
| `keyframeMove(a)` | `octavius_keyframe_move` | `{ clipId, property, keyframeId, timeMs }` | `boolean \| null` |
| `maskAdd(a)` | `octavius_mask_add` | `{ clipId, mask, effectId }` (`effectId ?? null` selects clip bag) | `boolean \| null` |
| `maskUpdate(a)` | `octavius_mask_update` | `{ clipId, maskId, mask, effectId }` | `boolean \| null` |
| `maskRemove(a)` | `octavius_mask_remove` | `{ clipId, maskId, effectId }` | `boolean \| null` |

Rust side (verified): `#[tauri::command] octavius_dispatch(app, state, command: serde_json::Value) -> Result<bool, String>`.
It deserializes `EditorCommand`, checks historical-preview read-only (allow-list
`SET_SELECTION, SET_ZOOM, SET_SCROLL, SET_PANEL, SET_MARKERS`), calls `store.dispatch(cmd)`,
and — for transport mirrors `SetPlayhead | SetPlaying | SetPlaybackRate` — mirrors truth into
the playback engine. It does **not** publish `octavius://project-changed` or invalidate the
frame cache for transport-only mirrors. `false` = reducer decline, not IPC failure.

Rust enum has native-only variants not present in the TS union (reached via dedicated commands,
not generic dispatch): `OVERWRITE_CLIP, ROLL_CLIP, SLIP_CLIP, SLIDE_CLIP, COPY_SELECTION,
PASTE_AT_PLAYHEAD, CUT_SELECTION, KEYFRAME_ADD/UPDATE/REMOVE/MOVE, MASK_ADD/UPDATE/REMOVE,
MASK_ASSET_CREATE/UPDATE/DELETE/DUPLICATE/LINK/UNLINK, EFFECT_COPY/COPY_ALL/PASTE, SHAPE_ADD`.

---

## 8. Revision / sequence guards (exact)

Three independent monotonic counters fence stale work:

1. **Project revision** — event `octavius://project-changed` payload `{ revision: number; changed: string[] }` (Rust `ProjectChanged { revision: u64, changed: Vec<String> }`, serde fields verbatim; emitted via `app.emit("octavius://project-changed", …)`, best-effort).
   - `native-revision-mirror.ts`: `installNativeRevisionMirror()` subscribes; ignores `payload.revision <= lastSeenRevision` (stale/non-advancing); stores `lastSeenRevision` and normalised slices; notifies `subscribeNativeProjectChanged` listeners; calls `refreshNativeHistoryState()`.
   - `normaliseSlices(changed)`: non-array or empty → `[WHOLE_PROJECT_SLICE]` where `WHOLE_PROJECT_SLICE = "project"` (never claims "nothing changed"). `lastChangeWasWholeProject()` / `lastChangeTouchedSlice(slice)` for selective hydration.
   - `refreshNativeHistoryState()` does `Promise.all([octavius_undo_redo_state, octavius_store_revision])` → `NativeHistorySnapshot { canUndo, canRedo, revision }`.
   - `octavius_store_revision(): number` is the cheap drift probe; Rust doc: "larger value means `octavius_get_project` will return something new."
   - Declines publish **no** `project-changed` → hence `reconcileNativeDecline()` explicitly re-reads `getProject()`.
2. **Transport sequence** — `NativePlaybackTransport.sequence` / anchor `sequence` (monotonic transition seq from Rust).
   - `applyNativeTransport()`: drops snapshots with `sequence < appliedTransportSequence`; same-sequence samples must be playhead-monotonic while playing (loop-wrap `loop_out → loop_in` within 50 ms is the one allowed decrease); event ticks suppressed while a native seek session is active (`isNativeSeekSuppressing()`); same-sequence `playing` re-dispatch skipped to avoid waking 100+ subscribers.
   - `native-playhead-anchor.ts::setAnchor()`: drops anchors with older `sequence` than stored; equal sequences refresh baseline. Derives continuous playhead: `current = anchor_playhead_ms + (performance.now() - anchorReceivedAt) * rate` (rate 0 when paused). `adoptTransportAnchor()` lets command responses/ticks seed it.
3. **Preview generation / ring identity** — `NativePreviewImage { frame_index?, transport_sequence?, ring_sequence?, generation?, timestamp_us?, revision? }`. `installNativePreview()` uses a `generation` counter to retire stale callbacks across teardown/reinstall (destructive-delivery guard); `publishNativePreviewImage()` drops frames when `!installed`; webgpu canvas fences frames by `(context_id, sequence)` and acks with `octavius_preview_ack`.

---

## 9. State read-back into selectors

- `engineStore` singleton (`engine-core/store.ts`), exposed as `window.__engineStore`.
  - `getState(): Project`, `subscribe(listener, opts?: SubscribeOptions)` with `name` and `skipPlayhead?: boolean`, `dispatch(command, {skipHistory?})`, `beginBatch/endBatch/cancelBatch/captureForBatch`, `undo/redo`, `resetHistory`, `getRecentHistory(limit)`, `canUndo/canRedo`.
  - `notify(command)` calls every listener with `(state, command)`; `SET_PLAYHEAD` only wakes listeners that didn't opt out via `skipPlayhead`.
  - History: `SnapshotHistoryEntry` (full `before` Project) or `ParamDiffHistoryEntry { kind:"param_diff", clipId, effectId, beforeParams, afterParams }`; `UPDATE_EFFECT` uses the compact diff. History excluded for `SET_EXPORT_STATE | SET_SELECTION | SET_PLAYHEAD` and anything with `skipHistory`/inside a batch.
  - `EDIT_MUTATION_COMMANDS` (types/part_02): `SPLIT_CLIP, TRIM_CLIP, TRIM_CLIP_EDGE, MOVE_CLIP, CLONE_CLIP, CLONE_CLIP_TO_NEW_LANE, DELETE_CLIP, ADD_CLIP, UPDATE_CLIP, LINK_CLIPS, UNLINK_CLIPS, MERGE_CLIPS, UNMERGE_CLIP, ADD_TRACK, REMOVE_TRACK, UPDATE_TRACK, SET_TRACK_EFFECTS, SET_PROJECT_MASTER_VOLUME, INSERT_TRACK_ABOVE, INSERT_TRACK_BELOW, APPLY_TRANSITION, REMOVE_TRANSITION, APPLY_EFFECT, REMOVE_EFFECT, TOGGLE_EFFECT, RIPPLE_DELETE, UNDO, REDO, LOAD_PROJECT` (used for media warm-up and play-start stabilization gate).
- React binding:
  - `engine/engine-hooks.ts::useEngineState()` uses `useSyncExternalStore(subscribe, getSnapshot, getServerSnapshot)`; many slice hooks (`useEngineSelection`, `useEngineClips`, `useLayoutState`, `useCropState`, `useDownloadState`, `useUploads`, `useKeyframesByClip`, …) are `useMemo` over the whole state.
  - `engine/engine-provider.tsx::useEngineSelector(selector, {skipPlayhead?})` is the preferred fine-grained path: subscribes with a selector ref, `shallowEqual` gating, default `skipPlayhead = true` (playhead-dependent selectors like `selectPlayheadTime` pass `false`). `useEnginePlayhead()` passes `{skipPlayhead:false}`.
  - `useCanUndo/useCanRedo` (engine-hooks.ts): in shell read `getNativeHistorySnapshot().canUndo/canRedo` and subscribe to `subscribeNativeHistoryState` + local store; off-shell read `engineStore.canUndo/canRedo`.
- Selectors (`engine/selectors/part_01.ts` + `part_02.ts`, exported via `engine/index.ts`) are pure `Project → value` functions: `selectAllClips` (memoized, sorted by `display.from`, excludes `type === "transition"`), `selectClipsMap`, `selectActiveClip` (exactly one selected id), `selectClipAtPlayhead` (latest `from` wins, id tie-break, memoized on `(clips identity, time)`), `selectSelectedClips`, `selectAudibleVolumeTargets`, `isSelfAudioMuted`, `selectClipsAtPlayhead`, `selectClipById`, `selectTrackClips`, `selectOrderedTracks` (root sequence `trackIds`, grouped by `GROUP_ORDER {video:0,audio:1,text:2,subtitle:3}`), `selectTrackById`, `selectTrackForClip`, `selectTimelineGroups`, `selectTracksByGroup`, `selectPairedAudioTrack` (via `pairedTrackId`), `selectTrackMatrix`, `selectSequenceTracks`, `selectRootSequence`, `selectDuration` (max `display.to`, fallback 10000 — matches Rust), `selectFps` (default 30), `selectCanvasSize` (default 1920×1080), `selectSelection`, `selectPlayheadTime` (`ui.playheadTime ?? 0`), `selectZoom` (default 1/300), `selectScroll`, `selectIsSingleSelection`, `selectHasSelection`, `selectClipCount`, `selectIsEmpty`, `selectNaturalEndMs`, `selectTransitions`, `selectTransitionForClips`, `selectTransitionsForClip`, `selectTransitionAtTime`, `selectSelectedTransition`, plus crop/download/folder/upload/font/keyframe/runtime-ref/marker/Lumetri/rotoscope/audio-graph selectors.
- **Hydration** (`bridge/native-authority-hydrate.ts::hydrateFromNativeProject(project)`) — exact 7-step sequence:
  1. `engineStore.dispatch({type:"LOAD_PROJECT", payload:{project}}, {skipHistory:true})` (Rust rejects LoadProject; local only).
  2. `engineStore.resetHistory()`.
  3. `hydrateFromProject(project.keyframesByClip)` (keyframe mirror).
  4. `syncStoreTruthToNativeClock()` (octavius_playback_sync_from_store).
  5. `markNativeAudioStale()`.
  6. `await refreshNativeHistoryState()`.
  7. dynamic-import `scheduleMattePreviewStage("hydrate")` (fire-and-forget).
- `reconcileNativeDecline(commandType)`: off-authority → just `refreshNativePreviewNow({hardCancel:false, reason:"manual"})`; under authority → `nativePersistenceClient.getProject()` → `hydrateFromNativeProject()` → refresh preview; failures reported `console.error("[native-reconcile] declined-command reconcile failed", error)`.

---

## 10. Transport commands

### 10.1 Playback driver — `player/native-transport-driver.ts`
`createNativeTransportRouter(invoke)` → `nativeTransportRouter`; all resolve `null` off-shell; commands (return `NativePlaybackTransport | null`):

| Router method | IPC command | args |
|---|---|---|
| `play()` | `octavius_playback_play` | — |
| `pause()` | `octavius_playback_pause` | — |
| `toggle(currentlyPlaying)` | `octavius_playback_pause` / `octavius_playback_play` | — |
| `seek(timeMs, origin?)` | `octavius_playback_seek` | `{ timeMs }` or `{ timeMs, origin }`; `origin: NativeSeekOrigin = "ruler"\|"rulerClick"\|"rulerDrag"\|"playheadDrag"\|"seekBarDrag"\|"timelineRuler"\|"timelineClick"\|"unknown"` |
| `stepFrames(frames)` | `octavius_playback_step_frame` (×N) | `{ direction: -1\|1 }` |
| `stop()` | `octavius_playback_stop` | — |
| `setRate(rate)` | `octavius_playback_set_rate` | `{ rate }` (clamped 0.1–4 natively) |
| `setLoop(enabled,inMs,outMs)` | `octavius_playback_set_loop` | `{ enabled, inMs, outMs }` |
| `getTransport()` | `octavius_playback_get_transport` | — |
| `syncFromStore(playheadMs,playing,rate)` | `octavius_playback_sync_from_store` | `{ playheadMs, playing, rate }` |

`driveNativeTransport(intent)` is the single high-level entry (`play|pause|toggle|seek|stepFrames|rate|loop`); historical preview routes to `applyHistoricalTransportIntent()` so no live clock write occurs. `applyNativeTransport(t, source)` adopts returned tick/response as authority (sequence guards above), calls `adoptTransportAnchor`, `setNativePlayheadAuthority(t.playing)`, `pushNativePlayhead(t.playhead_ms)`, dispatches `setPlaying()` on transitions, and `noteNativePreviewTransport()`. Seek-session helpers: `beginNativeSeek/noteNativeSeek/finishNativeSeek/isNativeSeeking`.

### 10.2 Audio session — `bridge/native-audio-transport.ts`
`createNativeAudioTransport(invoke)` → `nativeAudioTransport`; typed errors via `fromNativeRejection` (keeps `unsupported:` codes). Commands (all `octavius_audio_*`):

`session_create({assetsDir, followTransport})`→`{clipCount,durationMs}`; `session_play({followTransport})`; `session_pause()`; `session_seek({timeMs})`; `session_playhead()`→number; `session_is_active()`→bool; `session_is_playing()`→bool; `session_set_effect_param({clipId,effectId,param,value})` (numeric only; else `unsupported:non-numeric-param`); `session_set_clip_volume({clipId,volumePct})`; `session_set_volume({volume01})`; `session_set_clip_keyframes({clipId,tracks})` (complete map: `effect.{effectId}.{param}`, `volume`, `playbackRate`, `timeRemap`; `{}` clears); `session_set_clip_pan({clipId,pan})`; `session_set_track_effect_param({trackId,effectId,param,value})`; `session_track_tap({trackId})`→`NativeTrackTap`; `session_set_clip_range_effects({clipId,rangeEffects})` (complete array, never merged); `session_tap({frames,columns,fftSize})`→`NativeSessionTap`; `session_stats()`→`NativeSessionStats {underrunAutopaused?,deviceStatus?,underruns?,rerendersInFlight?,activeEffects?}`; `effect_curve({kind,params,xMin,xMax,points})`→`[number,number][]`; `session_clip_preview({clipId,effect,columns})`→`NativeClipPreview`; `session_dispose()`.

---

## 11. Persistence — `bridge/native-persistence-client.ts`

`createNativePersistenceClient(invoke)` → `nativePersistenceClient`. Exact commands:

| Method | IPC command | args | result |
|---|---|---|---|
| `pickProjectPath(kind)` | `octavius_pick_project_file` | `{ kind: "save"\|"open" }` | `string \| null` (null = cancelled) |
| `saveProject(path)` | `octavius_project_save` | `{ path }` | `NativeProjectIo { path: string; bytes: number } \| null` |
| `loadProject(path)` | `octavius_project_load` | `{ path }` | `NativeProjectJson (Record<string, unknown>) \| null` |
| `newProject(name?)` | `octavius_new_project` | `{ name: name ?? null }` | project JSON \( null |
| `getProject()` | `octavius_get_project` | — | project JSON \( null (hydration / verification source) |
| `hydrateProject(project)` | `octavius_project_hydrate` | `{ project }` | project Rust actually stored \( null; rejects loudly on shape mismatch |

Authority rules documented in the module: Save persists the **native** store (not a TS merge —
TS-only edits are migration debt); Open hydrates TS locally via `LOAD_PROJECT` (Rust rejects
`LoadProject`); Boot hydrates native from the restored TS project via `octavius_project_hydrate`
(otherwise shell shows empty project / black preview after reload); autosave stays localStorage.
Rejections propagate (Lock 7), off-shell `null`.

History client (`bridge/native-history-client.ts`): `octavius_undo()`, `octavius_redo()` →
`boolean|null` (false = empty stack); `octavius_undo_redo_state()` → wire `{can_undo, can_redo}` mapped to `{canUndo, canRedo}`; `octavius_store_revision()` → number.
`native-history-actions.ts::performUndo/performRedo` implement: `undo/redo()` → `null` → local `engineStore.undo()/redo()` + `syncStoreTruthToNativeClock()`; `false` → nothing; `true` → `getProject()` → `hydrateFromNativeProject()`.

---

## 12. How video frames reach the preview

There are **two parallel native pixel paths** plus a readback tap:

**A. PNG event fallback / mirror — `player/native-preview.ts` + `native-preview-driver.ts`**
- Event `octavius://preview-frame` (`NATIVE_PREVIEW_FRAME_EVENT`), emitted by Rust while
  `preview.enabled && transport.playing`, payload `NativePreviewFrame extends NativePreviewImage`:
  `{ transport: NativePlaybackTransport, width, height, png_base64 (bare base64, no data: prefix), skipped_sources?: string[], revision?, frame_index?, transport_sequence?, ring_sequence?, generation?, timestamp_us? }`.
  Field lists pinned by `NATIVE_PREVIEW_FRAME_FIELDS` / `NATIVE_PREVIEW_IMAGE_FIELDS`.
- `installNativePreview()` subscribes with a generation guard; `publishNativePreviewImage()`
  is the single writer for both sources; newest-wins coalescing flushed ≤ once per `requestAnimationFrame`.
- `nativePreviewDataUrl(image)` adds `data:image/png;base64,` **once** (WeakMap memoized) for `<img>` paint.
- `setNativePreviewGate(open)` (Native OFF clears `latest` immediately), `getVisibleNativePreviewImage()`, `getPreviewSurfaceState()` → `"live"|"waiting"|"off"|"no-shell"|"failed"` (liveness via `PREVIEW_LIVENESS_MS`).
- Write commands (`nativePreviewRouter`): `octavius_preview_config({enabled,width,height})` → `{enabled,width,height}` (width/height 0 = derive from sequence canvas; clamped in Rust; `previewRequested` starts `true`; epoch guard for out-of-order replies); `octavius_render_frame({timeMs,width,height,reqId?,reason?,stillQuality?})` → `NativeRenderedFrame {width,height,png_base64,skipped_sources?,revision?}` (paused scrub/seek path, called by `native-preview-scrub.ts`).

**B. WebGPU zero-copy stream — `player/webgpu-preview-canvas.tsx`**
- `octavius_preview_attach_stream({ channel: "__CHANNEL__:<callbackId>" })` → `PreviewStreamBinding` (the only active-context authority); frames arrive via `transformCallback` with a structured `message` parsed by `parseFrame()`; identity `{context_id, sequence, frame_index, …}` fenced by `evaluateFrame()`; `r.upload(w,h,pixels,computeBlitUniforms(...))`; after successful upload `octavius_preview_ack({contextId, sequence})` → verdict `{valid_for_current_asset, valid_for_current_request, monitor_presentation: "never-received"|"waiting"|"displaying"|"obsolete"|"failed"}`; teardown `octavius_preview_detach_stream({})`. Related: `octavius_preview_surface_status/attach/set_bounds/set_visible/detach/geometry_proof` (`native-preview-surface-host.ts`), event `octavius://preview-surface-state`.

**C. Pixel readback for scopes/AI/eyedropper — `bridge/native-readback-client.ts`**
- `octavius_preview_readback()` → `NativePreviewReadback {sequence,timestamp_us,generation,revision,context_id,context_kind,width,height,stride,pixel_format,rgba_base64}` (read of newest delivered frame; consumers record `sequence` to prove "scopes frame N == monitor frame N"). Also `octavius_preview_diagnostics()`, `octavius_audio_diagnose()` → `AudioSourceReport[]`, `octavius_preview_decode_diagnosis({enabled})`, `octavius_preview_diag()` → `{counters,events}`.
- `bridge/native-preview-render-client.ts`: `octavius_preview_render_set_enabled({enabled})`, `octavius_preview_render_generate(...)`, `octavius_preview_render_cancel({jobId})`, `octavius_preview_render_status()`, `octavius_preview_render_clear()`; status event `octavius://preview-render-status`.

---

## 13. Complete channel / command inventory

### Native IPC commands invoked from editor-ui (exact literals)
`octavius_ping`; `plugin:event|listen`; `plugin:event|unlisten`;
`octavius_dispatch`, `octavius_batch_begin`, `octavius_batch_end`, `octavius_batch_cancel`, `octavius_clipboard_copy`, `octavius_clipboard_paste`, `octavius_keyframe_add`, `octavius_keyframe_update`, `octavius_keyframe_remove`, `octavius_keyframe_move`, `octavius_mask_add`, `octavius_mask_update`, `octavius_mask_remove`;
`octavius_undo`, `octavius_redo`, `octavius_undo_redo_state`, `octavius_store_revision`;
`octavius_pick_project_file`, `octavius_project_save`, `octavius_project_load`, `octavius_new_project`, `octavius_get_project`, `octavius_project_hydrate`;
`octavius_playback_play`, `octavius_playback_pause`, `octavius_playback_seek`, `octavius_playback_step_frame`, `octavius_playback_stop`, `octavius_playback_set_rate`, `octavius_playback_set_loop`, `octavius_playback_get_transport`, `octavius_playback_sync_from_store`;
`octavius_preview_config`, `octavius_render_frame`, `octavius_preview_attach_stream`, `octavius_preview_ack`, `octavius_preview_detach_stream`, `octavius_preview_readback`, `octavius_preview_diagnostics`, `octavius_preview_diag`, `octavius_preview_decode_diagnosis`, `octavius_audio_diagnose`, `octavius_preview_render_set_enabled`, `octavius_preview_render_generate`, `octavius_preview_render_cancel`, `octavius_preview_render_status`, `octavius_preview_render_clear`, `octavius_preview_surface_status`, `octavius_preview_surface_attach`, `octavius_preview_surface_set_bounds`, `octavius_preview_surface_set_visible`, `octavius_preview_surface_detach`, `octavius_preview_surface_geometry_proof`;
`octavius_audio_session_create/play/pause/seek/playhead/is_active/is_playing/set_effect_param/set_clip_volume/set_volume/set_clip_keyframes/set_clip_pan/set_track_effect_param/track_tap/set_clip_range_effects/tap/stats/clip_preview/dispose`, `octavius_audio_effect_curve`;
`octavius_audio_waveform_bytes`, `octavius_audio_analyze`, `octavius_compute_scopes`;
`octavius_drop_media`, `octavius_pick_media`, `octavius_probe_media`, `octavius_import_media`, `octavius_cancel_import`, `octavius_get_media`, `octavius_extract_thumbnail`, `octavius_extract_audio`, `octavius_assets_init`, `octavius_ingest_blob_start/chunk/abort/finish`, `octavius_track_mask`, `octavius_mask_segment_frame`, `octavius_mask_track_sequence`, `octavius_matte_stage_begin/append/finish/abort`, `octavius_matte_preview_sync`, `octavius_export_start/save/cancel`, `octavius_export_save`, `octavius_vcs_*` (see `native-vcs-client.ts`), `octavius_recording_*`, `octavius_browser_*`, `octavius_ai_*`, `octavius_preview_perf_snapshot/export/reset`, `octavius_system_telemetry`, `octavius_track_forward_selection`.

### Native events listened to (exact literals)
`octavius://playback-tick`, `octavius://playback-anchor`, `octavius://project-changed`, `octavius://preview-frame`, `octavius://preview-surface-state`, `octavius://preview-render-status`, `octavius://export-progress`, `octavius://export-done`, `octavius://vcs-changed`, `octavius://mask-track-progress`, `octavius://recording-state`, `octavius://browser-event`, `octavius://browser-host-state`, `octavius://browser-tab-event`.

---

## 14. UI action → command → backend effect (mapping table)

"Local" = TS reducer applies synchronously first (always). "Native" = mirrored via `octavius_dispatch`
unless noted. Under native authority the local leg is preview-only; Rust history is authoritative.

| UI action (representative) | EditorCommand / API | Native transport / channel | Backend effect |
|---|---|---|---|
| Select clip(s) | `SET_SELECTION {clipIds}` | `octavius_dispatch` (harmless decline) | mirror to `Project.ui.selection`; no project-changed for harmless decline path |
| Scrub / drag playhead | `SET_PLAYHEAD {timeMs}` | `octavius_dispatch` (harmless decline) + `octavius_playback_seek {timeMs,origin?}` / `octavius_playback_sync_from_store` | store mirror + native clock seek; playback engine advances playhead; no cache flush on transport mirror |
| Play / pause / toggle | `SET_PLAYING {playing}` | `octavius_playback_play/pause`; tick events | native transport owns clock; `applyNativeTransport` pushes playhead to store; `octavius://playback-tick` + `playback-anchor` |
| Speed / loop | `SET_PLAYBACK_RATE`, mark in/out | `octavius_playback_set_rate {rate}`, `octavius_playback_set_loop {enabled,inMs,outMs}` | transport-local; never a content mutation |
| Add / remove / update track | `ADD_TRACK`, `REMOVE_TRACK`, `UPDATE_TRACK`, `SET_TRACK_EFFECTS`, `INSERT_TRACK_ABOVE/BELOW` | `octavius_dispatch` | Rust reducer mutates `Project.tracks` + root sequence `trackIds`; `project-changed {revision,changed:["tracks"]}` |
| Import media / drop on timeline | `ADD_UPLOAD`, `ADD_MEDIA_ASSET`, batch `ADD_TRACK`+`ADD_CLIP` | `octavius_drop_media`, `octavius_pick_media`/`probe`/`import` + batched `octavius_dispatch` | native ingest + store mutation in one undo batch; native timeline learns new lane before clip (ordering guard) |
| Add / delete / move / split / clone clip | `ADD_CLIP`, `DELETE_CLIP`, `MOVE_CLIP`, `SPLIT_CLIP`, `CLONE_CLIP` | `octavius_dispatch` | Rust reducer mutates `Project.clips` + track `clipIds`; revision advances; frame cache invalidated |
| Trim (drag handle / edge / ripple) | `TRIM_CLIP`, `TRIM_CLIP_EDGE`, `RIPPLE_DELETE` | `octavius_dispatch` | clamp/recover/ripple/shrink-transitions in Rust reducer |
| Link / unlink / merge | `LINK_CLIPS`, `UNLINK_CLIPS`, `MERGE_CLIPS`, `UNMERGE_CLIP` | `octavius_dispatch` | group/compound state in native store |
| Effect add/remove/update/toggle | `APPLY_EFFECT`, `REMOVE_EFFECT`, `UPDATE_EFFECT`, `TOGGLE_EFFECT` | `octavius_dispatch`; live param also `octavius_audio_session_set_effect_param` / `set_track_effect_param` | native project effects updated; native audio rack live-updated (no rebuild) |
| Transition apply/remove/update | `APPLY_TRANSITION`, `REMOVE_TRANSITION`, `UPDATE_TRANSITION` | `octavius_dispatch` | Rust creates transition with handles/overlap validation; native renderer composites it |
| Mask add/update/remove | `SET_*` via keyframe tracks, plus router mirrors | `octavius_mask_add/update/remove {clipId,maskId?,mask,effectId?}` | native per-effect/clip mask bag updated; matte frames staged via `octavius_matte_stage_*` |
| Keyframe edits | `SET_KEYFRAME_TRACK(S)`, `REMOVE_KEYFRAME_TRACK(S)`, `CLEAR_KEYFRAMES_FOR_CLIP` | `octavius_keyframe_add/update/remove/move {clipId,property,keyframeId?,timeMs?,value?,interpolation?}` | native per-key mirrors; audio automation replaced via `octavius_audio_session_set_clip_keyframes` |
| Copy / paste | local clipboard + router | `octavius_clipboard_copy {clipIds}`, `octavius_clipboard_paste {playheadMs}` | Rust clipboard authority mints ids at playhead; caller hydrates via `getProject` + `LOAD_PROJECT` |
| Undo / redo | `UNDO`/`REDO` (TS) OR native history | `octavius_undo`/`octavius_redo` → `octavius_get_project` → `LOAD_PROJECT`+`resetHistory` | Rust history (120 deep) is authority; local stacks cleared |
| Open / Save / New | `LOAD_PROJECT` (local only) | `octavius_pick_project_file`, `octavius_project_load/save`, `octavius_new_project`, `octavius_project_hydrate` | native file I/O; Save writes native store; Open hydrates local; boot hydrate pushes restored TS project into native |
| Zoom / scroll / panel / layout / crop / guides / tool | `SET_ZOOM`, `SET_SCROLL`, `SET_LAYOUT`, `SET_CROP_*`, `SET_GUIDES`, `SET_TOOL` | `octavius_dispatch` (mostly harmless declines; guides never exported) | view state mirrored where representable; strict UI state stays local |
| Global grading / master volume | `SET_GLOBAL_GRADING`, `SET_PROJECT_MASTER_VOLUME` | `octavius_dispatch`; master also `octavius_audio_session_set_volume {volume01}` | native project + live audio mix gain |
| Scene moveable ref | `SET_SCENE_MOVEABLE_REF {ref}` | **none** — UI-only, filtered by command-scope in facade + router | stored only in TS store (live JS reference) |
| Preview enable / resize / scrub frame | — | `octavius_preview_config {enabled,width,height}`, `octavius_render_frame {timeMs,...}` | Rust render loop streams `octavius://preview-frame` PNG / WebGPU frames; on-demand still render while paused |
| Scopes / eyedropper / AI vision | — | `octavius_preview_readback` (base64 RGBA) / `octavius_compute_scopes` | analyse exact delivered frame (record `sequence` for correlation) |
| Export | `SET_EXPORT_STATE` | `octavius_export_start {…}`, events `octavius://export-progress`, `octavius://export-done`, `octavius_export_save` | native encoder; progress/result pushed by events into export store state |

---

## 15. Error / degraded-mode rules (Lock 7: explicit degraded, never silent)

- Off-shell: every surface returns `null` / no-op; web build untouched.
- Native failures: never swallowed — `onNativeError` → `console.error("… failed", error)`; facade promise resolves `null`, never rejects through `useEngineDispatch`.
- Reducer decline (`false`) on a render-affecting command → error report + active reconciliation from authoritative Rust truth (because declines emit no event). Harmless declines stay quiet.
- Batch failure/decline → `octavius_batch_cancel {restore: true}` rolls back native snapshot; local optimistic legs reconciled.
- Timeout: `invokeNative` rejects after 60 s default so a reloaded callback can't wedge the UI.
- Stale work fenced by monotonic revision / transport sequence / preview generation + `installed` + StrictMode generation counters.
- Historical preview is read-only at both layers: TS `isBlockedDuringPreview(command.type)`; Rust `octavius_dispatch` allow-list (`SET_SELECTION, SET_ZOOM, SET_SCROLL, SET_PANEL, SET_MARKERS`) returns `false` for everything else.
- Readiness: `reportBootReady()` → `octavius_ping` disarms the shell's startup watchdog.
