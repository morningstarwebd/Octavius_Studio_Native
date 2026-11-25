# A — React timeline & data model at 30-minute scale (source study)

## Purpose

Provide the exact, evidence-backed source model needed to inject a **realistic 1,800,000 ms
project** into `localStorage['acs_project_v1']`, drive a simulated 30-minute edit session through
CDP, and interpret what the React editor and the current GPUI port should show. This is a
read-only study: no source files were modified, no scripts run, nothing committed. It supports the
lead session's CDP run described in `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/DECISIONS.md:18-21`.

## Method (files read)

Storage / schema:
`apps/editor-ui/src/features/editor/layout/editor-storage.ts`,
`apps/editor-ui/src/features/editor/editor.tsx`,
`apps/editor-ui/src/store/{use-scene-store.ts,upload-store.ts}`,
`apps/editor-ui/src/features/editor/engine/engine-core/types/{part_01.ts,part_02.ts,index.ts}`,
`.../engine-core/factories.ts`, `.../engine/keyframe-engine/{index.ts,part_01.ts}`,
`.../engine/selectors/part_01.ts`, `.../engine/time-scale.ts`.

Rendering / interaction:
`apps/editor-ui/src/features/editor/timeline/{timeline.tsx,timeline-geometry-hook.ts,
timeline-tracks-layer.tsx,items/timeline-clip.tsx,items/audio-waveform.tsx,ruler.tsx,playhead.tsx,
timeline-clip-interactions.ts,timeline-drag-session.ts,timeline-constants.ts,snap-time.ts}`,
`.../engine/subsystems/snap-engine.ts`, `.../panels/timeline-markers.tsx`,
`.../bridge/preview-diag.ts`, `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/react_capture.mjs`,
`docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/01_METHODOLOGY.md:49-99`.

GPUI / engine DTO: `apps/native-gpui/src/{bridge.rs,timeline_view.rs,geometry.rs,main.rs}`,
`apps/native-gpui/src/ui/{media_bin_model.rs,timeline_edit_model.rs,panels.rs}`,
`rust/engine/crates/octavius-core/src/model.rs`.

## 1. Persisted project schema (`acs_project_v1`)

The store key is `PROJECT_STORAGE_KEY = "acs_project_v1"` (`editor-storage.ts:8`); save is
`localStorage.setItem(key, JSON.stringify(project))` — a **bare Project with no envelope/schema
version** (`editor-storage.ts:34-40`). Writes are debounced 800 ms, with a hard 5 s ceiling and
flush on `visibilitychange`/`pagehide` (`editor.tsx:177-224`; `editor-storage.ts:9`).
`SET_PLAYHEAD` is excluded from the save subscription (`editor.tsx:196`), so a scrub-only session
does not rewrite storage. `useSceneStore` is a deprecated no-op (`store/use-scene-store.ts:1-17`);
all state lives in `engineStore`.

| Field | Shape | Persistence / load behavior | Evidence |
|---|---|---|---|
| `id`, `name`, `version` | `string,string,number` | spread from parsed object; `version: 1` in empty project | `types/part_01.ts:8-12`; `factories.ts:25-27`; `editor-storage.ts:168-182` |
| `rootSequenceId` | `string` | parsed value or first sequence key; absent/invalid ⇒ **empty project** | `editor-storage.ts:55-62` |
| `sequences` | **`Record<id, Sequence>` (map)** | gate requires truthy; `Sequence{duration(ms),fps,canvas,trackIds,background}`; `duration` is write-once, real end is derived | `types/part_01.ts:126-136`; `editor-storage.ts:52`; `selectors/part_01.ts:388-402` |
| `tracks` | **`Record<id, Track>` (map)** | gate requires truthy; `Track{id,type,group,name,order,locked,muted,hidden,clipIds,format?,pairedTrackId?,solo?,appliedEffects?}` | `types/part_01.ts:138-160`; `editor-storage.ts:52` |
| `clips` | **`Record<id, Clip>` (map)** | gate requires truthy; per-clip source repair below | `types/part_01.ts:175-224`; `editor-storage.ts:76-109` |
| `assets`, `effects`, `transitions`, `captions`, `keyframes`, `markers` | **maps** (`Record<string, unknown>`, `Record<string, Transition>`) | carried through verbatim via spread; not validated on load | `types/part_01.ts:16-21`; `editor-storage.ts:168-182` |
| `ui` | `UIState` | deep-merged with defaults (guides nested 4 levels); `selection`, `playheadTime`, `zoom`, `scrollX/Y`, `markIn/Out`, `activeTool` matter for timeline | `types/part_01.ts:352-419`; `editor-storage.ts:140-178`; `factories.ts:38-118` |
| `uploads` | **`UploadedFile[]` (array)** | filtered: needs `objectUrl`; drops `adjustment`/`colormatte`; drops `blob:` unless `nativePath` | `types/part_01.ts:55-83`; `editor-storage.ts:64-74` |
| `mediaAssets` | **`MediaAsset[]` (array)** | filtered: needs `nativePath \|\| sourceUrl`; rejects `blob:` identity; interface field is **`kind`**, not `type` | `types/part_01.ts:91-109`; `editor-storage.ts:98-105` |
| `folders`, `fonts` | arrays | `fonts` normalized by `normalizePersistedFonts`; `compactFonts` forced undefined | `editor-storage.ts:171-181` |
| `keyframesByClip` | `Record<clipId, Record<property, KeyframeTrack>>` | carried verbatim; `Keyframe.time` is **clip-local ms** | `types/part_01.ts:31`; `keyframe-engine/part_01.ts:46-83` |
| `timelineMarkers` | **`TimelineMarker[]` (array)** | canonical marker source; `{id,timeMs,endTimeMs?,label,color:"color1".."color10",type:"sequence"\|"clip",clipId?,notes?}` | `types/part_01.ts:339-350`; `timeline-markers.tsx:36-47,425-481` |
| `background`, `viewTimeline`, `globalGrading`, `masterVolume` | object/bool/object/number | `masterVolume` defaults to 1 when non-finite | `editor-storage.ts:126-133,179-180`; `factories.ts:129-133` |

Per-clip load repair (all mutate a **candidate clone**, never the raw string): `clip.type` of
`adjustment`/`colormatte` is deleted; `details.src`/`metadata.previewUrl` starting with `blob:` is
dropped unless `assetId` resolves to an upload `nativePath` (`nativeFileUrl`); otherwise kept
(`editor-storage.ts:76-96`). Invalid `display` is rebuilt from `details.duration` seconds × 1000,
then `trim` span, then 5000 ms fallback (`editor-storage.ts:111-131`). `details.volume` in (0,2] is
multiplied by 100 (legacy 0–2 → 0–200); use **100** for unity (`editor-storage.ts:133-138`).
Invalid Lumetri params are replaced and logged (`editor-storage.ts:11-32,26`).

Quirks an injected fixture must respect (also `01_METHODOLOGY.md:85-99`; `react_capture.mjs:40-42`):
1. **Maps vs arrays** — tracks/clips/sequences/effects/keyframes/markers are objects keyed by id;
   uploads/mediaAssets/timelineMarkers/folders/fonts are arrays.
2. **Source tokens** — visual/audio `details.src` must be a non-`blob:` URL (use
   `http://127.0.0.1:3000/__audit/test-video.mp4`); text clips use `details.src: "text://…"` plus
   `details.text`; captions use `"caption://…"` plus `details.words[]`
   (`react_capture.mjs:61-74`).
3. **Blob handling** — `blob:` sources are silently dropped on load; native renderer also refuses
   them (`upload-store.ts:317-326`; `editor-storage.ts:64-105`). Supply `nativePath` and/or
   `sourceUrl` (`D:/media/...`, `http://...`).
4. **Marker shape** — the older capture harness wrote `{time, name, color:"#EF4444"}`; this is
   non-canonical. Use `timeMs`, `label`, `color:"colorN"` and mirror into `markers` map.
5. **Derived duration** — set both `sequences[seq].duration` and clip `display.to` to 1,800,000;
   React actually reads the max `display.to` (`selectors/part_01.ts:388-402`).

## 2. Time / playhead model

- Single unit is **milliseconds**; `frame = (ms/1000)*fps` (`engine/time-scale.ts:7-16`).
  `DEFAULT_FPS = 30` (`:18`); sequence `fps` overrides it (`selectFps`, `selectors/part_01.ts:404-407`).
- `zoom` is "pixels per 100 ms": `pixelsPerMs = zoom/10` (`time-scale.ts:144-146`), bounds
  `0.01..100` (`:158-160`), `fitZoom(1,800,000) = 2000/(100*1800) ≈ 0.0111` (`:185-190`).
  Default `zoom: 0.1` ⇒ 0.01 px/ms ⇒ 10 px/s (`factories.ts:45`; `geometry.rs:29-30`).
- `msToDisplayTime` formats `MM:SS.FF` (`:208-214`); ruler uses `formatTimecode` (`ruler.tsx:4,157`).
- Playhead is `ui.playheadTime` (ms), clamped to `min(seq.duration, max clip.display.to)`
  (`factories.ts:176-190`). Ruler seek reads `scrollLeft + clientX`, clamps with
  `max(seqDuration, naturalEndMs)` and dispatches `setPlayhead` (`ruler.tsx:245-264`).
- A 30-min project is therefore **not** special: `duration: 1,800,000`, clips at ms offsets,
  playhead e.g. `900,000`. Frames at 30 fps = 54,000 total; `msToFrame(1,800,000,30) = 54,000`.

## 3. Timeline rendering at scale

- Canvas width: `timelineWidth = max(maxTime*pixelsPerMs, 1000)` where
  `maxTime = max(naturalEndMs | sequenceDuration | 10000, 10000)`
  (`timeline-geometry-hook.ts:116-124`), applied at `timeline.tsx:659`. At default zoom this is
  **18,000 px** for 30 min. Track rows and group separators come from `getTrackGroups`
  (`timeline-tracks-layer.tsx:141-221`; separator height 4 px, `timeline-drop-helpers.ts`).
- **No clip virtualization**: `clips.map(...)` renders every clip into the single scroll surface
  (`timeline-tracks-layer.tsx:240-306`). Left/width are `display.from*pixelsPerMs` and
  `(display.to-display.from)*pixelsPerMs` rounded to 2 decimals (`:247-251`). Each clip is a
  `React.memo` component taking only primitives (`items/timeline-clip.tsx:8-18,107-194`), so a drag
  repaints only the dragged + snap-boundary clips — but all clips still exist in the DOM.
  Audio clips mount an SVG waveform (`items/audio-waveform.tsx:294-302`).
- Ruler **is** viewport-bounded: a `<canvas>` redrawn only across visible seconds using
  `pickNiceInterval(pixelsPerSecond, 7|72)` (`ruler.tsx:87-184,114-115`), rAF-throttled scroll sync
  (`:238`). Marker pins are all rendered for `0..duration` without viewport culling
  (`timeline-markers.tsx:425-481`); marker x = `timeMs*pixelsPerMs` (`:474`).
- Playhead position is written **imperatively** from a store subscription, not by React re-render
  (`playhead.tsx:50-52,109-121`); drag + ruler scrubbing are rAF-throttled and emit native seek
  (`:152-163`; `ruler.tsx:274-291`).
- Drag: 3 px deadzone, magnetic snap (`MAGNETIC_THRESHOLD_PX = 20`, lock 2 px, unlock 6 px —
  `snap-engine.ts:18-24`), 40 px edge auto-scroll at 18 px/frame (`timeline-drag-session.ts:47-49,
  230-254`), rAF-coalesced local writes (`:136-213`), one `endBatch` + overwrite resolution on
  release (`:307-397`), Escape restores the pre-drag snapshot (`:297-305`).
  Trim: `startClipTrimDrag` from 1.5 px handles (`timeline-clip-interactions.ts:330-337`;
  `items/timeline-clip.tsx:154-167`). Razor snaps cut to integer frames using sequence fps
  (`timeline-clip-interactions.ts:228-290`). Drop-time snap scans **all clips** (`snap-time.ts:13-59`).
- Observability signals: `[PV] ruler release origin=… resume=…` (`ruler.tsx:344`;
  `preview-diag.ts:73-84`), `[media-debug] placeMediaDrop enter/result`
  (`upload-store.ts:983-1014`), `[addFileToTimeline] upload: …` (`upload-store.ts:300`),
  `[Editor] Fixed invalid Lumetri…` / `Invalid project in storage…` (`editor-storage.ts:26,60,186`),
  and DOM hooks `[data-timeline-content]`, `[data-track-id]`, `.clip`, `[role=tab]`
  (`timeline.tsx:659`; `timeline-tracks-layer.tsx:213`; `items/timeline-clip.tsx:109`;
  `react_capture.mjs:130-138`). **No `data-clip-id` exists in either source or built export** —
  the harness's `[data-clip-id]` query (`react_capture.mjs:135`) returns an empty list; use `.clip`.

## 4. Recommended 30-minute fixture (safe to inject)

Inject the object below as `JSON.stringify(j)` into `acs_project_v1`, then **reload**
(`01_METHODOLOGY.md:56`). Counts: **8 tracks, 230 clips, 12 markers, ~130 effect instances,
~150 keyframes, 8 transitions, 8 uploads / 8 mediaAssets**. All times are ms; last clip ends at
1,800,000 so `selectDuration` and `clampPlayheadToContent` both report 30:00.

| Entity | Count / ids | Placement (ms) | Notes |
|---|---|---|---|
| `sequences.seq_main` | 1 | `duration:1800000`, `fps:30`, `canvas:1080×1920`, `trackIds:[v1..v4,a1,a2,t1,s1]` | `background:{type:"color",value:"#000000"}` |
| tracks `v1..v4` | 4 video, `group:"video"`, `order:0..3` | — | `v1.pairedTrackId="a1"`, `v2.pairedTrackId="a2"` |
| tracks `a1`,`a2` | 2 audio, `group:"audio"`, `order:4,5` | — | `format:"stereo"`, `solo:false`, `appliedEffects:[]` |
| `t1`, `s1` | text (`group:"text"`, order 6), caption (`group:"subtitle"`, order 7) | — | full `Track` shape per §1 |
| `c_v1_00..59` (V1) | 60 video clips | `from=i*30000`, `to=from+30000` | `trim` 0..30000, `assetId` rotates across 5 video uploads, `sourceFps:30` |
| `c_v2_00..29` (V2) | 30 video clips | `from=10000+j*60000`, `to=from+40000` | 4 group separators expected in DOM |
| `c_v3_00..19` (V3) | 20 video clips | `from=j*90000`, `to=from+60000` | — |
| `c_v4_00..09` (V4) | 10 video clips | `from=j*180000`, `to=from+100000` | — |
| `c_a1_00..59` (A1) | 60 audio clips | same as V1 | `linkGroupId:"lg_i"` with matching V1 clip; `details.volume:100` |
| `c_a2_00..14` (A2) | 15 audio clips | `from=j*120000`, `to=from+120000` | music bed, no link group |
| `c_t_00..09` (T1) | 10 text clips | `from=[0,180000,360000,…,1620000]`, `to=from+5000` | `details.src:"text://Title N"`, `details.text`, `fontSize:80` |
| `c_s_00..24` (S1) | 25 caption clips | `from=k*72000`, `to=from+4000` | `details.src:"caption://demo"`, `details.words[]` (7 words as in `react_capture.mjs:73`) |
| markers `m_00..m_11` | 12 | `[0,60000,180000,300000,480000,600000,780000,900000,1080000,1260000,1500000,1740000]` | `label`, `color:"color1".."color10"`, `type:"sequence"`; one with `endTimeMs`, one with `clipId`; mirror into `markers` map |
| effects | 3 on `c_v1_00..39` (120 instances) + 10 single on V2 | `appliedEffects:[{id:"effect_lumetri-color_…",kind:"lumetri-color",enabled:true,params:{'basicCorrection.enabled':true,'basicCorrection.light.exposure':0.4,'basicCorrection.light.contrast':8,'creative.intensity':100,'vignette.amount':-8}}, {kind:"gaussian-blur",params:{blurriness:4,…}}, {kind:"crop",params:{left:0,top:0,right:0,bottom:0}}]` | params from `react_capture.mjs:66-68`; `effectIds` mirrors ids; 2 tracks get 1 track-level `appliedEffects` each |
| keyframes | 30 tracks × 5 = 150 | `keyframesByClip[c_v1_i].opacity = {property:"opacity",defaultValue:1,keyframes:[{id,time:0\|7500\|15000\|22500\|29999,value:0\|0.25\|1\|0.5\|0,interpolation:"linear"|\"bezier\",handles:{in:[0,0],out:[0.3,0.3]}}]}` | clip-local ms; `clip.keyframeIds=["opacity"]`; mirror `project.keyframes["<clip>.opacity"]` |
| transitions | 8 | `{id,kind:"cross-dissolve",outgoingClipId:c_v1_i,incomingClipId:c_v1_(i+1),placement:"BETWEEN",durationMs:500,alignment:"center",easing:"ease-in-out",params:{},reverse:false,handles:{leftAvailableMs:30000,rightAvailableMs:30000,warning:false}}` on cut points 30..240 s | `types/part_01.ts:246-263` |
| `ui` | 1 | `selection:["c_v1_30"]`, `playheadTime:900000`, `zoom:0.1`, `scrollX:9000`, `scrollY:0`, `markIn:null`, `markOut:null`, `activeTool:"select"`, `isPlaying:false` | `900000*0.01=9000` px; ruler/label stay aligned |
| uploads / mediaAssets | 8 each | ids `u_v1..u_v5`, `u_a1..u_a3` | `objectUrl:"http://127.0.0.1:3000/__audit/test-video.mp4"`, `nativePath:"D:/media/<name>"`, `duration` in **seconds**, `status:"completed"`, `progress:100`, `type` on uploads, **`kind`** on mediaAssets |

Expected DOM at 1600×900, default zoom: 8 `[data-track-id]` lanes, 3 separators, 230 `.clip`
roots, ~460 trim-handle divs (2 per clip, select tool, width≥8 px), ~230 label divs, ~75 audio
waveform SVGs; `[data-timeline-content]` width ≈ **18,000 px**, ruler canvas ≈ viewport width,
12 marker pins only inside `[0,duration]`. `data-clip-id` count = 0 (documented quirk).

## 5. Interaction → expected observation

| Action (real CDP event) | React observation to capture | Signal / evidence |
|---|---|---|
| Inject fixture + reload | 230 `.clip`, 8 lanes, ruler label at 15:00 when scrolled to 9,000 px; no load-error log | `react_capture.mjs:168-172`; `editor-storage.ts:59-62,186` |
| Zoom out (Fit / zoom to 0.011) | content width → ~2,000 px; ruler tick spacing recomputed by `pickNiceInterval` | `time-scale.ts:185-190`; `ruler.tsx:114-115` |
| Ruler click at 15:00 | `ui.playheadTime` ≈ 900,000 (poll `acs_project_v1` after 800 ms); `[PV] ruler release origin=rulerClick resume=false` | `ruler.tsx:245-264,340-344` |
| Playhead drag | head `left` moves imperatively; one seek per frame; no React re-render storm | `playhead.tsx:109-121,152-163` |
| Select clip `c_v1_30` | border `rgba(230,230,236,.85)`, z-index 5; `ui.selection` persisted | `items/timeline-clip.tsx:121-134`; `timeline-clip-interactions.ts:115-128` |
| Drag `c_v1_31` +200 px | clip `left` advances ≈ `200/0.01 = 20,000` ms, snaps within 20 px of neighbours; linked A1 clip moves too; one native batch on release | `timeline-drag-session.ts:171-213,374-397`; `snap-engine.ts:18-24` |
| Escape mid-drag | clip returns to original `left`, no storage write | `timeline-drag-session.ts:297-305` |
| Trim handle drag (right) | `display.to` changes; `trim.to` follows; no overlap穿 | `items/timeline-clip.tsx:162-165`; `timeline-clip-interactions.ts:330-337` |
| Razor click on V1 clip at 15:00 | split at `msToFrame` integer frame; clip count 231 | `timeline-clip-interactions.ts:141-148,228-290` |
| Marker `m_07` double-click | Editor dialog with `timeMs:900000`; drag advances `timeMs` by `dx/pixelsPerMs` | `timeline-markers.tsx:104-140,142-155,246-252` |
| Audio scrub (rAF storm) | ≤1 `setPlayhead` + native seek per frame; no long task >50 ms from React | `ruler.tsx:274-291`; `playhead.tsx:152-163` |

## 6. React → GPUI gap table (30-minute project)

| Concern | React (source of truth) | GPUI current state | Gap / impact |
|---|---|---|---|
| Load the same project | `loadProjectFromStorage()` parses `acs_project_v1` at boot (`editor-storage.ts:42-189`) | `EngineBridge::new` only makes `Store::new("Untitled")` or a demo fixture from env; `main.rs:95-96` only applies verify flags | **No path to inject/load an arbitrary 30-min project into GPUI.** Session cannot be reproduced natively. |
| Timeline duration | derived from max clip `display.to` (`selectors/part_01.ts:388-402`) | `TOTAL_MS: f64 = 10_000.0` hardcoded header (`timeline_view.rs:18,340`); `RULER_GROUPS=20` ⇒ fixed 200 s content (`:24,625,435-464`) | Clips past 200 s sit outside the 2,000 px scroll width; at default zoom 30 min needs 18,000 px. Header always shows 00:00:10:00. |
| Zoom range | `0.01..100`, `fitZoom(1,800,000)≈0.0111` (`time-scale.ts:158-190`) | `zoom:u32=100`, steps 25, cycle 25→200 (`timeline_view.rs:102,348-351`); pps = `10*(zoom/100)` (`geometry.rs:30`) | **Cannot zoom out far enough** to fit 30 min (min pps 2.5 ⇒ 4,500 px minimum, still >viewport and ruler capped at 200 s). |
| Timebase | `selectFps` from sequence (`selectors/part_01.ts:404-407`); timecode per fps | `DISPLAY_FPS=30` hardcoded (`timeline_view.rs:19,49-61`); `bridge.rs:48-57` accepts fps but caller passes 30 | Divergent timecodes for non-30 fps 30-min projects. |
| Clip rendering | all clips in DOM but `React.memo` primitive props; left/width ms×ppm (`timeline-tracks-layer.tsx:241-306`) | loops `track.clip_ids`, absolute `left=(from/1000)*pps`, `w=max((to-from)/1000*pps,14)` (`timeline_view.rs:530-607`) | Same lack of virtualization; GPUI builds an element per clip/tree per render and calls `project_snapshot()` (full clone) every frame (`bridge.rs:157-159`). |
| Markers | 12 SVG pins + drag/dialog (`timeline-markers.tsx:425-481`) | marker button is decorative (`timeline_view.rs:363-390`); no marker layer found | Markers from fixture are invisible in GPUI. |
| Effects / keyframes / waveforms | effects on clip, keyframe strip, audio SVG | clip shows name + two trim-handle divs only (`timeline_view.rs:542-605`); keyframes/effects are consumed in right-sidebar models (`keyframes_model.rs:248`, `effect_controls_model.rs:160`), not timeline | Editor's applied-effects/kf/waveform evidence absent on the timeline surface. |
| Drag / trim / snap | rAF coalescing, magnetic snap, edge scroll, one batch commit, Escape cancels (`timeline-drag-session.ts:136-397`) | trim handles have hover cursor only; no drag handlers; snap button decorative; selection dispatch only (`:567-604`) | 30-min editing gestures cannot be driven natively. |
| Split model | razor snaps to integer frames at sequence fps (`timeline-clip-interactions.ts:228-290`) | `edit_command(Split, selection.first(), playhead_ms)` uses raw ms, no frame snap (`timeline_edit_model.rs:32-35`) | Frame-off-by-one at 30 min; selection only first clip. |
| Media bin | uploads filtered by `nativePath`/non-`blob:` (`editor-storage.ts:64-74`) | `AssetRowDto::from_upload` mirrors it and filters `blob:` (`media_bin_model.rs:84-109`); `seed_verify_assets` only 3 assets (`panels.rs:368-399`) | Contract exists for 8 assets; no harness feeds them. |
| Project DTO completeness | `Project` has all fields | Rust `Project` mirrors TS field-for-field (`model.rs:949-998`; `UiState:517-539`, `Clip:112-175`, `TimelineMarker:471-488`) | DTO is **not** the bottleneck; the GPUI view/hydrator is. |

## 7. Performance risks & in-browser measurement

Risks: (a) 230 clip roots + ~900 child nodes are all laid out on an 18,000 px surface
(`timeline-tracks-layer.tsx:240-306`); (b) `snapTimeMs` and `snapEngine.magneticSnap` scan every
clip per drop/move (`snap-time.ts:21-38`; `snap-engine.ts`); (c) marker layer renders all markers
with no viewport culling (`timeline-markers.tsx:470-481`); (d) audio waveform SVG per audio clip
(`items/audio-waveform.tsx:294-302`); (e) 800 ms debounced `JSON.stringify(project)` on every
mutation (`editor.tsx:183-205`) serializes the whole 30-min project on the UI thread;
(f) GPUI additionally deep-clones the whole project each render (`bridge.rs:157-159`).

Measure from the lead CDP session (raw CDP only; no Playwright):
- `Performance.enable` + `Performance.getMetrics`, and a `PerformanceObserver` for `longtask`
  (`entryType:'longtask'`, `duration > 50 ms`) started **before** injection/reload.
- rAF sampling loop in page scope recording frame deltas → FPS p50/p95 and longest frame during
  drag/scrub; correlate with `[PV]` console lines captured via `Runtime.consoleAPICalled`.
- DOM counts: `document.querySelectorAll('.clip').length`,
  `[data-track-id]`, `[data-timeline-content]` width, `document.querySelectorAll('*').length`.
- `Runtime.evaluate` reading back `JSON.parse(localStorage.acs_project_v1)` after the 800 ms
  debounce to confirm `ui.playheadTime` / `display` values actually persisted.
- `Performance.getMetrics` `JSHeapUsedSize` before/after repeated scrubs; report as measured,
  with `apps/editor-ui/out` + viewport + DPR recorded. Treat suspiciously clean zeros as defects.

## 8. Open questions

1. Does the shipped `apps/editor-ui/out` mount the same `React.memo` clip component as source?
   `[data-clip-id]` is absent in both (`react_capture.mjs:135` returns empty), so the harness must
   confirm `.clip` counts against the live build.
2. How is `acs_project_v1` supposed to reach the GPUI `Store`? Is a loader/DTO command planned, or
   is parity currently only capture-based (`OCTAVIUS_GPUI_VERIFY`, `main.rs:95-96`)?
3. Should `timelineMarkers` (array) and legacy `markers` (map) both be written, or does the built
   export read only one? Source marker hook uses `timelineMarkers` (`timeline-markers.tsx:526`).
4. Is `ui.scrollX` actually restored from storage into scroll position, or must the CDP driver set
   `scrollLeft` explicitly after reload?
5. At 30 min and zoom 0.1 the 18,000 px canvas is ~2× Chromium's practical layer width; confirm
   whether clipped clips still fire pointer events or need scroll-to-position before gestures.
6. Does `normalizePersistedFonts`/`normalizeAdjustmentEffects` reject any of the proposed effect
   param blobs on load? Verify against the `[Editor] Fixed invalid Lumetri…` log after injection.
