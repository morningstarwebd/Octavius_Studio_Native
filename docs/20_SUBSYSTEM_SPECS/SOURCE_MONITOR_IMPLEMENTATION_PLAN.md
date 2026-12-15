# Source Monitor — Implementation Plan for Octavius Studio

**Status:** Plan v2 · Phase 1 implemented 2026-12-15 (independent Rust source session + dual-monitor panel in the top-left position; video transport working at compile/contract level — source audio is Phase 1b, persistence Phase 2, Insert/Overwrite Phase 3) · **Date:** 2026-12-15 · **Amended:** 2026-12-15 per architecture review (dirty-state policy §2.11, binding design §3.4, history semantics §2.10, patching validation §7.4, evidence gate §0/Appendix A, approval conditions §10)
**Scope:** Bring the Premiere Pro Source Monitor workflow into Octavius Studio,
backend in Rust, UI/preview following the existing Program Monitor preview
architecture end to end.
**Rule for this plan:** every persistent property has exactly one owner; the
Source Monitor never copies media files; source state never shares mutable
playback state with the Program Monitor. (Octavius engineering rules §4/§14,
Gravitas invariants 1–6.)

Planning-policy record for this task:

```json
{ "planning": "compact", "context_depth": "dependency",
  "verification_depth": "impact", "delegation": "none",
  "reason_codes": ["multiple-files", "shared-module"] }
```

---

## 0. Basis and evidence quality (read this first)

The Premiere behavior below was cross-checked on 2026-12-15 using the
connected Firecrawl MCP server (`firecrawl-local`):

| Attempt | Result |
|---|---|
| `firecrawl_scrape` of 5 `helpx.adobe.com` pages (overview, In/Out, open/clear clips, source patching, navigate source menu), incl. one `proxy:"stealth"` retry | **Blocked** — Akamai "Access Denied" on every helpx URL. Direct Adobe Help text could **not** be scraped. |
| `firecrawl_search` (3 queries) | **Unavailable** — local server returns `FIRECRAWL_CLOUD is set so that it is not passed on`. Search endpoint disabled by environment config, not fixable from here. |
| Built-in `websearch` (3 queries) | **Unavailable** — HTTP 402. |
| `firecrawl_scrape` DuckDuckGo HTML search pages | **Blocked** — bot challenge. |
| `firecrawl_scrape` PremiumBeat "Pull Selects Faster Than Ever" | **OK** — full text retrieved. Verifies: open-clips dropdown list, `Source Clip: Next/Previous`, `Source Clip: Close All`, per-clip In/Out retained while navigating, Insert/Overwrite focus preference ("Set focus on the Timeline when performing Insert/Overwrite edits" — unchecked ⇒ Source Monitor keeps focus). |
| `firecrawl_scrape` Adobe Community announcement (Audio + Video Waveforms in the Source Monitor) | **OK** — verifies: released in Premiere Pro (Beta), A/V Preview mode toggle in monitor settings, scrub/play with waveform + video together, In/Out and markers work in that mode, multiple audio channels, known Beta perf issue at high channel counts. |
| `firecrawl_scrape` TourBox marker guide | **OK** — verifies: `M` adds marker, markers exist in Source Monitor / Program Monitor / Timeline, Button Editor customization. |

**Consequence — three evidence classes (mandatory reading of this plan):**
every behavioral claim in §2/§7 and Appendix A carries exactly one class:

1. **VERIFIED** — read from accessible evidence in this session (the three
   successful Firecrawl scrapes above; Octavius code read directly).
2. **SUPPLIED-SPEC** — taken from the supplied specification / its helpx
   citations; consistent with the verified sources but **not** re-read from
   Adobe primary text (helpx blocked). These are provisional: re-scrape
   helpx from an unrestricted network (or unset `FIRECRAWL_CLOUD`) and
   promote or correct them **before** the Phase 2/3 behavior lock. Keyboard
   defaults, patching details, subclip and persistence behavior are
   disproportionately in this class — treat their exact forms as open.
3. **OCTAVIUS-DECISION** — choices made for this codebase (e.g. locked-track
   ripple policy §7.2, checkpoint policy §2.11),reaso­ned from Octavius
   invariants, not claimed as Premiere parity.

No SUPPLIED-SPEC row may be cited downstream as "Premiere does X" until
promoted to VERIFIED.

Everything in §1 (Octavius today) was verified by reading the live tree in
this session; file:line evidence is indexed in Appendix B.

---

## 1. Ground truth: what Octavius already has

### 1.1 Preview pipeline (Program Monitor) — REUSE, do not duplicate

- TS surface: `NativePreviewSurface` mounts exactly one
  `WebGPUPreviewCanvas` (`apps/editor-ui/src/features/editor/scene/native-preview-surface.tsx:350`).
- Canvas contract: ORPV v2 frames over Tauri IPC
  (`octavius_preview_attach_stream` → canvas → GPU blit), one-frame
  latest-wins mailbox, WebGPU with WebGL2 fallback
  (`apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:1-48`).
  ORPV header carries `context_kind` (1 Live, 2 PausedStill, 3 CachedPreview,
  4 HistoricalVcs), `context_id`, per-context `generation`, `revision`,
  monotonic `sequence`, `timestamp_us`, `frame_index`
  (`webgpu-preview-canvas.tsx:31-45`).
- **Constraint:** the TS preview authority is singular today —
  `setActiveBinding` / `clearPreviewAuthority` in `preview-context.ts`
  (imported at `webgpu-preview-canvas.tsx:69-80`). Two simultaneously mounted
  monitors require a binding registry keyed by monitor, not one active
  binding. This is Phase 1 work (§8), not a detail to discover mid-build.
- Rust delivery: `apps/desktop/src-tauri/src/frame_stream.rs` +
  `preview_loop/` (`types.rs`, `render.rs`, `delivery.rs`, `governor.rs`,
  `warmer_and_rebuilder.rs`) + `preview_stream`/`preview_render` commands.
  Registered commands include `octavius_preview_attach_stream`,
  `octavius_preview_ack`, `octavius_preview_fetched`, presentation status
  (`apps/desktop/src-tauri/src/app.rs:137-153`).
- Authoritative Program seek path: `seekToTimeMs` (`native-seek.ts:70-80`) =
  dispatch `setPlayhead` → `driveNativeTransport(seek)` → `driveNativeAudio(seek)`.
  **Source seeking must never call this.** Source gets its own
  `seekSourceToTimeMs` that touches only source state (§4.3).

### 1.2 Decoder abstraction — REUSE

- `ner_decoder::FrameProvider` trait (`rust/export/crates/decoder/src/types.rs:799`):
  `get_frame(ms)`, `duration_ms()`, `fps()`, non-blocking
  `try_get_frame` / `try_get_frame_for(consumer, ms)`,
  `prime_for` warmer contract, `set_loop_range` (source-timebase loop hint
  for providers that retain decoded frames).
- `VideoFrame { width, height, data: Vec<u8> RGBA8, pts_ms: f64, synthetic }`
  (`types.rs:10-24`) with explicit payload validation
  (`frame_payload_problem`, `types.rs:65-80`). Note: timestamps are `f64` ms
  already — source PTS handling inherits this; do not claim rational storage
  for source ranges (Octavius §6 honesty rule). Frame-accurate semantics come
  from snapping marks to source frame boundaries at mark time (§5.4).
- Implementations: FFmpeg streaming (`streaming/provider.rs:357`), FFmpeg
  one-shot (`video_provider.rs:924`), GStreamer (`gstreamer_provider.rs:1910`),
  image provider. All behind `Arc<dyn FrameProvider>`; media providers are
  keyed by resolved source in `apps/desktop/src-tauri/src/media_providers/`.
- Canonical format/stream knowledge: `ner_decoder::formats` re-exported by
  `octavius-media` (`crates/octavius-media/src/lib.rs:26-38`); native probe
  result already carries typed streams (`MediaVideoStreamInfo` /
  `MediaAudioStreamInfo` / subtitle, `apps/editor-ui/src/features/editor/media/types.ts:162-202`)
  plus `durationMs`, `frameRate`, `vfr`, rotation, color, diagnostics
  (`types.ts:248-265`). **Source patching reads this existing probe — no new
  probing system.**

### 1.3 Project model — EXTEND additively, never parallel-model

- `MediaAsset` (TS `engine-core/types/part_01.ts:91-118`; Rust
  `crates/octavius-core/src/model.rs:985-1029`): `id` (stable), `name`,
  `kind`, `duration`, `width/height/fps`, `probe`, `persistStatus`,
  `assetRef`, `decodeStrategy`, `nativePath`, `sourceUrl`, `provenance`,
  `storageMode` (`managed|linked`, future values preserved verbatim),
  `contentHash`, `sizeBytes`. Asset resolution (contained native asset,
  relink-aware) already exists in `octavius-media::source`
  (`resolve_media_source`, `resolve_clip_media`).
- `Clip` (TS `part_01.ts:188-237`): `assetId`, `display{from,to}` (timeline
  ms), `trim{from,to}` (**source ms range**), `insertionIn/insertionOut`
  (soft recovery bounds, ms source time), `sourceFps`, `sourceDuration`,
  `linkGroupId`, `appliedEffects`. **A timeline clip instance already is the
  "Layer 4" object from the specification.** Source edits create `Clip`s via
  the existing clip factory; no new instance type.
- `TimelineMarker { id, timeMs, endTimeMs?, label, color, type:
  "sequence"|"clip"|"chapter", clipId?, notes? }` (`part_01.ts:354-363`) —
  sequence/clip-instance scoped. It is **not** an asset-scoped source marker;
  reusing it with `assetId` stuffed into `clipId` would corrupt semantics.
  Source markers get their own collection (§5.3).
- `UIState` holds `playheadTime`, `isPlaying`, `playbackRate`, work-area
  `markIn/markOut`, `activeTrackId` (`part_01.ts:365-419`). Work-area marks
  are sequence marks — source In/Out must not reuse these fields.
- VCS ownership today: `MediaAdapter` owns `project.media_assets` with an
  enumerated 14-field scalar list
  (`rust/engine/crates/octavius-vcs/src/adapter/media.rs:35`); merge is
  membership-by-id + per-field presence (`merge/media.rs`, adapter doc
  `media.rs:20-22`). Deleting an asset referenced by a clip fails publication
  (`MEDIA_REFERENCE_DANGLING`, `media.rs:9-10`). `MarkersAdapter` owns only
  `project.timeline_markers`; `project.markers` is explicitly **not** owned
  (dead legacy map) (`adapter/markers.rs:3-14`). Every new persistent field
  below names its owner and requires schema + adapter + merge updates
  **before** it ships — a field with no owner silently takes "ours" in merges,
  which is exactly the failure mode this repo has already burned itself on.

### 1.4 Editing operations — PARTIAL; Insert does not exist

- **Overwrite exists as a drop-resolution planner:**
  `planOverwriteCommands` (`timeline/timeline-overwrite.ts:1-28,43`) — pure
  planner returning `EditorCommand[]`; caller applies locally and mirrors the
  same list to Rust in one batch; Rust mirror exists
  (`resolve_overwrite_clips`, referenced at `reducer.ts:2141-2144`);
  keyframe partitioning around overwritten ranges implemented on both sides
  (`partition_keyframes_around_overwrite`, `timeline-overwrite.ts:51-89`);
  linked extracted-audio companions edited together when ranges match.
- **Insert (ripple-insert edit) does not exist.** No `planInsert*`,
  `insertAtPlayhead`, or `rippleInsert` anywhere under
  `apps/editor-ui/src` (grep, this session). Phase 3 builds it following the
  overwrite planner's TS+Rust-mirror pattern. Ripple-delete planning
  (`engine/ripple-delete/plan.ts`) is precedent for range-removal/shift math
  and transition handling.
- Drag from Project panel to timeline already exists
  (`pointerMediaDragSession`, `buildDragPayload`,
  `panels/project-panel.tsx:410-416`). Double-click currently means
  **Add to timeline** (`onAdd(file)`, `project-panel.tsx:418-421,522-525`) —
  Premiere semantics (open in Source Monitor) require changing this (§6.3).
  Relink already exists (Missing badge + `onRelink`,
  `project-panel.tsx:446-450,476`); find-usages does not.

### 1.5 Layout — Source panel was removed; slot math exists

- `MainWorkspace` top row is Preview | AudioMeters | KeyframePanel;
  bottom row ProjectPanel | Timeline (`layout/editor-areas.tsx:18-25`).
  Comment at `editor-areas.tsx:22-24` states the Preview "spans the width the
  removed Source panel used to occupy" — a Source panel existed and was
  removed; this plan reintroduces it as a first-class resizable panel, not a
  tab hack. Preview `defaultSize` is branched arithmetic on
  audioMeters/keyframePanel visibility (`editor-areas.tsx:69-77`) — adding a
  source panel must extend that math deliberately.
- Panel visibility is a typed record (`panel-visibility-context.tsx:8-19`):
  add `sourceMonitor` there + `ANIMATED` set (`:34-45`). Genie maximize
  infrastructure (`GeniePanel`, `togglePanelAnimated`) already supports
  per-panel financial maximize — reuse for monitor maximize.
- No `source-monitor-*` or `source-control-panel` files exist in the live
  editor-ui tree (glob this session; copies under `graft/` are stale artifacts,
  not live code). Nothing to salvage; build fresh under §6.1 naming.

### 1.6 Audio — project-wide today; single-asset path is the hard part

- `octavius_audio_session_create` builds **one project-wide** session
  (`AudioSession::create_at(&project, …)` decodes every audible clip,
  `commands/audio.rs:195-238`). It cannot audition a single source asset.
- `octavius_audio_session_clip_preview` exists (`commands/audio.rs:614`) —
  per-clip preview machinery to audit in Phase 0.
- Windowed waveform peaks already exist:
  `octavius_audio_waveform_peaks` (`commands/audio.rs:1092-1100`, cached in
  `state.waveform_peaks`). The Phase 4 waveform split view consumes this
  as-is; no new peak pipeline.

### 1.7 Bridge discipline

- New Tauri commands must be entered in `verify/bridge-wiring-allowlist.json`
  **before** wiring (ledger I.10.2: one surface per change, each with a
  contract test; format `reason`/`ledger`/`contractTest`/`wiredOn`).
  Existing preview commands (`app.rs:137-153`) are the template.

---

## 2. Product specification (Premiere-parity behavior)

Frozen behavior; verification marks per Appendix A.

### 2.1 Two-monitor model

- **Source Monitor** reviews one original media asset: independent playhead,
  timecode, duration, In/Out, source markers, playback rate, audio.
- **Program Monitor** shows the active sequence composition (unchanged).
- Opening/scrubbing a source never moves the sequence playhead and never
  modifies the original file. Whether a review action persists (and thus
  makes the project unsaved-changed) is governed by the checkpoint policy
  in §2.11 — scrub/play/switch never write; discrete mark/marker actions
  checkpoint as non-undoable review metadata.

### 2.2 Opening and open-source navigation (P0)

- Open by: double-click Project panel item; drag item onto Source Monitor;
  context menu "Open in Source Monitor"; double-click a timeline clip —
  opens its `assetId` at `clip.trim.from` (Premiere shows a
  sequence-instance entry; Octavius v1 opens the master asset and seeks —
  instance-qualified menu entries are P2, §10).
- Multiple opens accumulate in an **open-sources list**; the monitor header
  dropdown lists them (name + last position). Commands: `Source Clip:
  Previous / Next / First / Last / Close / Close All` (names verified via
  PremiumBeat scrape; Premiere defaults are user-remappable — Octavius binds
  its own defaults, §6.4).
- Switching sources restores each source's last position/In/Out (session
  copy in Phase 1; persisted copy in Phase 2, §5.2).
- Batch loading (drag many items onto the monitor) must work — it is the
  documented selects workflow (PremiumBeat).

### 2.3 Review transport (P0)

- Play/pause, scrub ruler, frame step ±1 (and ±10 with modifier), go to
  start/end, go to In, go to Out.
- J/K/L shuttle: `J` reverse, `K` stop, `L` forward; repeated presses step
  rates (e.g. −1,−2,−4 / 1,2,4; audit against existing timeline shuttle
  conventions in Phase 0 and match them).
- Source timecode display uses **source fps** (probe `frameRate`), format
  `HH:MM:SS:FF`; VFR assets step by actual presentation timestamps and the
  timecode readout still derives from PTS (§5.4).
- Only the focused monitor plays audio/video at a time: starting Source
  playback pauses Program and vice-versa; stopped monitor keeps last frame.
  (Resource policy; both monitors may stay *loaded* simultaneously.)

### 2.4 In/Out selection (P0)

- `I` sets In at playhead, `O` sets Out; handles drag independently; whole
  range drags together; `Shift+I`/`Shift+O` go to In/Out; clear-selection
  command clears both (Premiere clears individually too — support both).
- Invariant: `0 ≤ In < Out ≤ duration` (frame-snapped, §5.4); invalid marks
  are rejected with a typed error surfaced in UI, never clamped silently
  into a different edit than the user made… except snapping to the nearest
  source frame boundary, which *is* the documented frame-accurate behavior.
- Selected duration readout; loop playback over selection optional (drives
  `FrameProvider::set_loop_range`, §4.2).

### 2.5 Source markers (P1)

- `M` adds marker at playhead (verified). Marker: id, assetId, positionMs,
  optional endMs, name/comment, color (reuse `MarkerColor` palette),
  createdAt. Asset-scoped: visible in Source Monitor ruler for that asset
  regardless of which sequence uses it; distinct from sequence markers.
- Go to next/previous marker (`Shift+M` family — audit Premiere default in
  Phase 0; Octavius binding must not collide with timeline marker nav).
- Search across project source markers ships in Phase 4 (§8).

### 2.6 Source patching + track targeting (P0, Phase 3)

- Two independent decisions (verified concept; Adobe text UNVERIFIED-SCRAPE):
  **source streams** (which video/audio streams of the asset participate,
  from probe `streams[]`) and **destination tracks** (targeted V/A lanes).
- Defaults: first video stream enabled → targeted video track (first
  unlocked video track at-or-after `UIState.activeTrackId`, else first
  unlocked); each audio stream → targeted audio track. User can disable
  streams (e.g. ignore boom mic A2) and repoint destinations.
- Locked destination track ⇒ operation fails closed with a surfaced error;
  nothing is committed (candidate-project rule, §7.3).
- Patching is session UI state (not persisted in v1; Premiere persists per
  project — revisit if users ask; persisting requires an owner, §5.5).

### 2.7 Insert / Overwrite / drag streams (P0, Phase 3)

- `,` = Insert (ripple), `.` = Overwrite at sequence playhead onto targeted
  tracks (Premiere defaults; remappable). After edit, **Source Monitor keeps
  focus and selection** (verified preference behavior; Octavius default:
  keep focus, add pref later if needed).
- Drag handles: video-only filmstrip handle and audio-only waveform handle
  on the Source Monitor (Premiere pattern). Drop lane type must match
  content (video payload onto audio lane ⇒ reject with hint, no commit).
- Drag whole monitor swaps both streams per patching.
- Both operations are **one undoable transaction** through the existing
  batch/dispatch path (§7.3).

### 2.8 Audio-only and split waveform (P1, Phase 4)

- Audio-only assets: waveform presentation (no blank video canvas), same
  transport/In/Out/markers.
- Video+audio split view (verified released Premiere Beta feature): video
  on top, waveform strip below, shared scrubber/In/Out/markers; toggle in
  monitor settings; multi-channel mixes down to the existing peaks window.
  This is Phase 4, not Phase 1 — it depends on peaks plumbing (§1.6).

### 2.9 Display controls (P2, deferred list §10)

Fit/magnification, playback vs paused resolution, overlays (source TC, clip
name TC burn-in), Export Frame, Comparison/RGBA/multicam modes, Button
Editor toolbar customization. Deferred except Fit (Phase 1, cheap CSS/canvas
geometry) and Export Frame via Rust still render (Phase 5; note
`snapshot-capture.ts:83` deliberately does not sample the WebGPU canvas —
source Export Frame must rasterize in Rust at source time, not readback).

### 2.10 History semantics (invariant — four distinct systems)

| System | Definition | Lifetime | Owner |
|---|---|---|---|
| **Open Sources** | Ordered list of assets currently loaded for navigation in the Source Monitor (active index + per-source session copies of position/In/Out) | Session only; never persisted, never in project file | Source session store (§6.2) |
| **Recent Sources** | Project-level list of recently reviewed assets, derived by projecting persisted per-asset review metadata (§5.2) — not a separate collection | Persisted (as review metadata) | `MediaAdapter` record fields (§5.1); `SourceReviewAdapter` does **not** own it |
| **Source Review History** | Per-asset review information: last position, In/Out, review count, last-opened stamp; **plus** asset-scoped source markers | Persisted; survives close/reopen | `MediaAsset.sourceReview` (§5.1); `SourceReviewAdapter` for markers (§5.3) |
| **Timeline Undo/Redo** | Reverses actual editing operations only (Insert, Overwrite, trim, move, delete, effects…) | Existing engine history | Unchanged |

Invariants:
- Opening a source, scrubbing, playing, pausing, and switching between
  open sources create **zero** timeline undo entries and zero project
  writes (§2.11).
- Review-metadata writes (In/Out checkpoint, marker add/move/delete,
  subclip create) are dispatched as **non-undoable** commands: TS
  `dispatch(..., {skipHistory:true})` (local leg only — facade still
  routes to Rust, `dispatch-facade.ts:256-258`; store gate at
  `engine-core/store.ts:373-377`) **and** classified non-undoable in Rust
  `reducer::is_undoable` (`crates/octavius-core/src/reducer/helpers.rs:123`;
  history push no-ops for non-undoable at `history.rs:565-569`). Both legs
  are required; either alone leaves a way for Undo to walk review state
  or for review writes to vanish.
- Undo/redo never restores, moves, or clears source review state;
  review writes never enter, truncate, or clear the redo stack.

### 2.11 Dirty-state and checkpoint policy (resolves the §2.1/§5.1 contradiction)

Octavius has **no explicit project dirty flag** in editor-ui (verified:
no `isDirty` in `apps/editor-ui/src` this session); "unsaved-changed" is
state divergence from the saved file. The policy therefore controls
*when review state is allowed to diverge*:

| Event | Writes persisted state? | Undo entry? | Mechanism |
|---|---|---|---|
| Open source, scrub, play/pause, shuttle, frame-step | **No** — session copy only | No | Source session store (§6.2); Rust clock only |
| Switch/close source | Session copy retained in open list; **no** project write at switch time | No | §6.2 (persistence happens at checkpoint events below, incl. project save) |
| Set/clear In or Out (`I`/`O`, ruler drag end) | **Yes** — checkpoint `sourceReview.inMs/outMs` | **No** | Non-undoable dispatch (§2.10) on discrete action end, not per-drag-frame |
| Add/move/delete source marker | **Yes** | **No** | Non-undoable dispatch; markers are review data, not timeline edits |
| Create/delete subclip | **Yes** | **No** (v1 decision: subclips are review organization; if users expect undo, revisit — OCTAVIUS-DECISION) | Non-undoable dispatch |
| Insert/Overwrite/drag-edit into timeline | Yes (timeline) | **Yes — exactly one entry** per operation | Existing batch path (§7.3) |
| Project save | Flushes any un-checkpointed session review copies (`lastPositionMs` etc.) with the save | No extra entry | Save path (§5.1 write path) |

Rules: (a) continuous gestures (scrub, drag-in-progress) never dispatch;
only discrete action completion checkpoints. (b) A checkpoint makes the
project unsaved-changed **by design** — that is the honest cost of
persisted marks, paid once per discrete action, never per frame.
(c) `reviewCount`/`lastOpenedAtMs` update only at checkpoint/save time,
never on open (opening must stay write-free). (d) If a checkpoint dispatch
fails in Rust, the session copy is kept and the failure surfaced —
silent divergence between session and persisted review state is forbidden.

---

## 3. Architecture decisions (frozen)

1. **Reuse the decoder stack.** Source decode goes through
   `ner_decoder::FrameProvider` instances keyed by resolved asset path —
   the same providers `media_providers/` already builds for timeline clips.
   No browser `<video>` element for source playback in the desktop shell
   (the grid-item `<video preload>` thumbnails in `project-panel.tsx:546`
   are thumbnails only and stay as-is).
2. **Reuse ORPV v2 transport, add one context kind.** Source frames ride the
   same `FrameStream` machinery with `context_kind = 5 (SourceLive)` +
   `6 (SourcePausedStill)` (final numbering against `preview_identity.rs`
   in `ner-protocol` at Phase 0 — parsers are strict-v2; unknown kinds must
   be skipped-not-painted by the Program canvas and vice-versa). If the
   protocol crate cannot extend without breaking strict parsers, fallback:
   separate attach namespace with its own header version (Phase 0 gate).
3. **Separate Rust session, mirroring `preview_loop` structure.** New shell
   module `source_monitor/` (§4.1) — shell-owned playback state is the
   existing precedent (`preview_loop`, `frame_stream.rs`); engine crates
   stay free of Tauri/session concerns.
4. **Per-monitor canvas bindings — full independence, not just a prop.**
   Generalize `preview-context.ts` from a single active binding to a
   registry keyed by monitor id (`"program" | "source"`);
   `WebGPUPreviewCanvas` takes an explicit `binding` prop. Each monitor
   independently owns: frame identity (context_id), generation counter,
   playback clock, seek requests, frame-delivery attachment,
   ack/fetched accounting, and stale-frame rejection (generation +
   sequence checks at delivery *and* canvas admission). Hard invariant:
   **the Program Monitor must never paint a Source frame** (and vice
   versa), including during rapid source switching — enforced by
   context-kind separation (§3.2) plus per-binding admission gates, and
   proven by dedicated contract tests (§9): cross-kind paint attempts,
   stale-generation drops, independent ack accounting, and rapid-switch
   (`open` ×20) frame-identity assertions. Program behavior must be
   bit-identical when no source monitor is mounted (regression-tested);
   **Program non-regression is a non-negotiable Phase 1 gate** — if the
   registry generalization cannot be proven behavior-neutral for Program,
   Phase 1 stops and re-plans rather than destabilizing playback/seek/
   delivery/export.
5. **Source clock is Rust-owned, TS-mirrored.** Position/rate/playing live
   in the Rust source session (like the Program transport); TS holds a
   mirror for readout + ruler. TS never advances source time by timer.
6. **Editing decisions in TS planners, persistence via candidate gate.**
   Insert/Overwrite planners are pure TS functions returning
   `EditorCommand[]` (overwrite precedent); Rust mirrors planning
   (`timeline_ops`) so both stores agree; publication goes through
   `octavius_dispatch` batch → candidate validation → publish.
7. **Markers/subclips/recent are new owned collections** (§5), each with a
   named VCS adapter owner before first write. No stuffing into
   `Clip.details`, `Project.markers` (dead), or `UIState` fields owned
   elsewhere.
8. **No new dependencies.** No Python, no Playwright, no browser automation
   (Octavius §2). Media work uses existing `ner-decoder`, `octavius-media`,
   `octavius-playback`, `octavius-core`, `octavius-vcs`.

---

## 4. Rust backend design

### 4.1 Module map (shell, mirroring preview_loop precedent)

```
apps/desktop/src-tauri/src/
  source_monitor/
    mod.rs          — state types, AppState slot registration
    session.rs      — SourceSession: asset, provider, clock, generation
    clock.rs        — pure transport math (position advance, shuttle rates,
                      loop clamp, frame stepping) + unit tests
    delivery.rs     — frame pump: provider -> ORPV SourceLive/SourcePausedStill
                      frames into the source FrameStream binding
    commands.rs     — octavius_source_* Tauri commands (thin)
    dto.rs          — serde DTOs (open result, status, stream info)
```

State lives beside preview state in `AppState` (`state/`):
`source_monitor: Mutex<SourceMonitorState>` where state holds
`HashMap<SessionId, SourceSession>` (cap: **1 active decode session +
retained review states**; retaining N decoders for every open source is a
memory/perf trap — switching sources tears down and rebuilds the provider
session, restoring position from review state. Premiere keeps the list,
not N live decoders.)

### 4.2 Session lifecycle

`open(asset_id)`:
1. Resolve `asset_id → path` via `octavius-media::resolve_media_source`
   (contained/managed/linked rules; relink metadata from `asset_ref`/
   `native_path`). Missing file ⇒ typed `SourceError::MediaOffline`
   (DTO `availability: "offline"`); UI shows offline slate + Relink action.
   **Never** substitute another file.
2. Obtain/create `FrameProvider` via existing `media_providers` keyed by
   resolved path (consumer key `{src}\u{1}source:{session}` so source
   windows never alias a timeline clip's window — the
   `try_get_frame_for` contract exists precisely for this, `types.rs:860-871`).
3. Bump generation (invalidates queued/in-flight frames from the previous
   asset — the rapid-click-through-20-clips race), flush pump queue.
4. Seed clock: restored position/In/Out come from the **TS review state**
   sent in the open request (Rust session is stateless about decisions;
   project persistence is TS→Rust dispatch, §5) — or from persisted fields
   Rust reads via `octavius_get_project` snapshot. Phase 0 picks one; the
   contract is: exactly one source of truth, the other is a cache.
5. `set_loop_range(Some((in,out)))` when loop enabled (provider retention).
6. First valid frame must be delivered before `open` resolves success
   (paused still at restored position); failure ⇒ typed error, previous
   source remains displayed (do not blank the monitor on a bad open).

`seek(position_ms)`: set clock position, bump per-seek sequence, pump
requests frame at PTS; frames whose `generation != current` or
`sequence < last-seek-sequence` are dropped at delivery *and* at canvas
admission (defense in depth, mirroring mailbox latest-wins).

`close(session_id)` / `close_all`: stop pump, release provider consumer
key, dispose audio (§4.4). Closing the last source leaves the monitor in
its explicit empty state (no stale frame painted).

### 4.3 Clock and shuttle

Pure math in `clock.rs`, unit-tested without decoders:

- `advance(now, rate)` with rate ∈ {−4,−2,−1,−0.5,0,0.5,1,2,4,…} (lock list
  in Phase 0 against timeline shuttle).
- Loop: if loop enabled and position crosses Out ⇒ wrap to In (use provider
  loop-range retention); loop disabled ⇒ stop at 0/duration.
- Frame step: `step(frames)` converts via source fps (provider `fps()` /
  probe `frameRate`); for VFR, step requests `pts ± frames/fps` and the
  *delivered frame's actual `pts_ms`* becomes the new position (truth from
  the frame, not from the request).
- End/stop semantics mirror Program transport (`octavius_playback_stop`
  parity): pause-then-step stays paused on a still.

### 4.4 Audio

Highest-risk item (§10). Design:

- New **single-asset** source audio path in `octavius-playback`
  (`SourceAudioSession`): decode selected audio stream(s) of one asset to
  the existing PCM ring/sink machinery used by `AudioSession`, keyed by
  source session id. The project-wide `AudioSession::create_at` is
  explicitly **not** reused for sources.
- Phase 0 spike (gate for Phase 1 audio): audit
  `octavius_audio_session_clip_preview` (`commands/audio.rs:614`) —
  if its per-clip decode+play path generalizes to per-asset, reuse it;
  else build `SourceAudioSession` from the same primitives.
- Device exclusivity: source audio owns the output device only while the
  Source Monitor is focused+playing; starting Program playback stops
  source audio (and vice-versa). Scrub-audio follows the existing native
  preview scrub behavior if the spike shows it comes free; otherwise
  scrubbing is silent in v1 (documented limitation, not silent failure).
- Closing/switching source flushes source audio immediately (no bleed from
  previous asset — generation-gate audio identically to video frames).

### 4.5 Tauri command contract (new namespace `octavius_source_*`)

Each command: allowlist entry + contract test (existing
`apps/editor-ui/tests/*-contract.test.ts` pattern) landing **with** the
command, one surface per change where feasible.

| Command | Args (DTO) | Returns | Notes |
|---|---|---|---|
| `octavius_source_open` | `{assetId, restore?: {positionMs,inMs,outMs}}` | `SourceOpenResult` (§8 Phase 1) | Creates/replaces active decode session |
| `octavius_source_close` | `{sessionId}` | `()` | |
| `octavius_source_play` | `{sessionId, rate}` | `SourceClockSnapshot` | rate incl. negative (shuttle) |
| `octavius_source_pause` | `{sessionId}` | `SourceClockSnapshot` | |
| `octavius_source_seek` | `{sessionId, positionMs}` | `SourceClockSnapshot` | the only seek; never Program path |
| `octavius_source_step_frame` | `{sessionId, frames}` | `SourceClockSnapshot` | |
| `octavius_source_set_loop` | `{sessionId, enabled, inMs?, outMs?}` | `()` | → `set_loop_range` |
| `octavius_source_attach_stream` | `{sessionId}` | stream handle | mirrors preview attach |
| `octavius_source_detach_stream` | `{sessionId}` | `()` | |
| `octavius_source_ack` / `_fetched` | frame accounting | `()` | mirrors `frame_stream.rs` accounting |
| `octavius_source_status` | `{sessionId}` | `SourceStatus` (clock, provider, stall summary, availability) | diagnostics parity |

`SourceOpenResult { sessionId, assetId, availability: "online"|"offline",
durationMs, fps, width?, height?, streams: [{index,kind,codec,channels?,
sampleRate?, width?, height?, default?}], generation, clock }` — stream
shape mirrors probe `MediaStreamInfo` fields (§1.2) so patching UI and
probe disagree nowhere.

### 4.6 What Rust does NOT own

In/Out decisions, markers, subclips, recent-source records, patching,
insert/overwrite planning UI. Rust owns: decode, clock, frame delivery,
source audio, availability. This split keeps the candidate-project gate
as the single publication path for decisions (Octavius §5/§14).

---

## 5. Data model and persistence

All additions are **additive and optional** (backward compatible per
Octavius §9): old projects load with defaults; new fields absent ⇒
`None`/empty; forward-compat preserved verbatim by serde defaults.
Canonical timestamp honesty: all source ranges store **ms as `f64`**
(consistent with `Clip.trim`), frame-snapped at write time (§5.4).
`SequenceTimebase {num,den}` remains the only rational-time claim.

### 5.1 `MediaAsset.source_review` (extend MediaAdapter-owned record)

```ts
sourceReview?: {
  lastPositionMs?: number;
  inMs?: number; outMs?: number;
  lastOpenedAtMs?: number;   // wall clock — UI metadata only,
                             // EXCLUDED from any canonical identity
  reviewCount?: number;
}
```

Owner: `MediaAdapter` (`project.media_assets[]`). Required accompanying
changes: `MEDIA_SCHEMA` paths, `SCALAR_FIELDS` in `adapter/media.rs:35`,
`merge/media.rs` presence-merge per field, TS `MediaAsset` type
(`part_01.ts:91`), Rust `MediaAsset` (`model.rs:985`), serialization
parity tests both sides. This is the *only* persisted per-asset review
state; open-sources list stays ephemeral (§2.10).

**Owner decision record (single authoritative owner — approval condition):**

| Persisted review property | Sole owner | Write path |
|---|---|---|
| `mediaAssets[].sourceReview.*` (position checkpoint, In/Out, count, stamps) | `MediaAdapter` | Non-undoable dispatch at §2.11 checkpoint events only |
| `project.sourceMarkers.*` | `SourceReviewAdapter` (new, §5.3) | Non-undoable dispatch |
| `project.subclips.*` | `SourceReviewAdapter` (new, §5.3) | Non-undoable dispatch |
| Open-sources list, active index, patching, ruler zoom | nobody (never persisted) | Session store only (§5.5) |

The TS session store (§6.2) is a **cache**, never a second owner: every
persisted field above has exactly one canonical home, and the session
copy is reconciled from it on open/restore. Any future proposal to persist
a session field requires naming its owner in this table first.

### 5.2 Recent sources — derived, not stored twice

Recent list = projection over `media_assets[].source_review`
(`lastOpenedAtMs` present), sorted desc, capped (e.g. 25), filtered to
assets still in project. **No separate collection** — one owner, no drift.
Review count/position restore comes from the same record. Premiere's
separate Recent Sources UI (Phase 2) renders this projection in the
Source dropdown's second section.

### 5.3 New collections (new adapter)

```ts
interface SourceMarker {
  id: string; assetId: string;
  positionMs: number; endMs?: number;
  name?: string; comment?: string;
  color: MarkerColor; createdAtMs: number; // UI metadata
}
interface Subclip {
  id: string; assetId: string; name: string;
  inMs: number; outMs: number; createdAtMs: number;
}
Project.sourceMarkers?: SourceMarker[];  // absent ⇒ []
Project.subclips?: Subclip[];            // absent ⇒ []
```

Owner: **new `SourceReviewAdapter`** (`SubsystemId::SOURCE_REVIEW` or next
free id — Phase 0 confirms against registry rules: unique id, non-overlapping
paths `project.source_markers.*`, `project.subclips.*`). Must implement
all adapter duties (schema/read/diff/merge/restore/write/validate) +
central-engine merge participation + publication-gate validation
(marker/subclip `assetId` must reference a live asset ⇒ `Error` blocks
publication, mirroring `MEDIA_REFERENCE_DANGLING`). Registering a
capability the adapter does not implement is forbidden (Octavius §7) —
capabilities start minimal and honest.

Subclip semantics: virtual project item referencing `(assetId, inMs,
outMs)`; appears in Project panel as a media-like item; opens in Source
Monitor with its range loaded; inserts like a source selection. No media
file is ever duplicated (§5.6).

### 5.4 Time conversion boundaries (explicit, per Octavius §8)

- Mark set at playhead `p` (ms, from delivered frame `pts_ms`):
  `frame = round(p * fps / 1000)`; stored `ms = frame * 1000 / fps`.
  For VFR assets the delivered frame's `pts_ms` is stored directly (snap
  = identity) and `frameRate` is used only for step sizing.
- Insert/Overwrite conversion: source range `[inMs,outMs)` →
  `Clip.trim = {from: inMs, to: outMs}`, `display` duration =
  `outMs − inMs` timeline ms (sequence conforms via existing
  `sourceFps`/`sourceDuration`/timebase machinery — do not invent a second
  conform path). One-frame edits stay distinguishable (no zero-duration
  clips; planner rejects `outMs<=inMs`).
- Never mix domains: source ms, timeline ms, and (audio) samples meet only
  at named conversion functions in `source-monitor-model.ts` (TS) /
  `clock.rs` (Rust), each unit-tested.

### 5.5 Session-only state (never persisted in v1)

Open-sources list+order, active source index, patching selections,
ruler zoom/scroll, shuttle rate, focused monitor, loop toggle. Persisting
any of these later requires naming an owner first (§5.3 pattern).

### 5.6 Storage guarantees

Originals untouched; managed/linked semantics unchanged
(`storageMode`); thumbnails/waveform peaks remain rebuildable cache
(existing `waveform_peaks` cache); proxies: **no proxy field exists**
(`adapter/media.rs:12`) — proxy linking is explicitly deferred (§10),
design placeholder only: future `MediaAsset.proxyRef` owned by
MediaAdapter. Self-contained project packaging (Collect/Archive) is out
of scope for Source Monitor phases.

---

## 6. Frontend design

### 6.1 Files (each ≤320 lines per Octavius §3; split by responsibility)

```
apps/editor-ui/src/features/editor/panels/source-monitor/
  SourceMonitor.tsx          — assembly: header + viewport + ruler + controls
  SourceMonitorHeader.tsx    — title, source dropdown, drag handles, settings
  SourceMonitorViewport.tsx  — WebGPUPreviewCanvas(binding="source") / audio-only / offline / empty states
  SourceMonitorRuler.tsx     — mini ruler: playhead, In/Out range, markers, zoom
  SourceMonitorControls.tsx  — transport + mark + Insert/Overwrite buttons
  SourceWaveform.tsx         — split waveform strip (Phase 4)
  SourcePatchingPanel.tsx    — stream→track matrix (Phase 3)
  source-monitor-store.ts    — ephemeral session store (open list, active, clocks mirror)
  source-monitor-model.ts    — pure: timecode fmt, frame snap, range math, shuttle tables
  source-monitor-actions.ts  — open/close/seek/play wrappers -> octavius_source_*
  source-monitor-input.ts    — focus-scoped keyboard (JKL/I/O/M/,/.)
  source-monitor-edit.ts     — build Insert/Overwrite requests (Phase 3; calls planners §7)
```

State pattern follows existing stores (`store/upload-store.ts` shape:
callbacks over the engine store). The source store is **separate** from
`engineStore` Project state: ephemeral session fields never dispatch
project commands; persisted fields (§5) dispatch through normal commands
(`ADD_MEDIA_ASSET` update path / new commands for markers+subclips with
Rust mirror reducers).

### 6.2 Store shape (ephemeral)

```ts
interface SourceMonitorState {
  openSources: { assetId: string; sessionId?: string;
                 positionMs: number; inMs?: number; outMs?: number;
                 rate: number; playing: boolean; generation: number }[];
  activeIndex: number;
  focusedMonitor: "source" | "program";
  patching: SourcePatching; loopSelection: boolean;
  rulerZoom: number; rulerScrollMs: number;
}
```

Per-source review copies live here while open. Persistence follows the
checkpoint policy (§2.11), not switch/close: continuous gestures update
only the session copy; discrete actions (In/Out set/clear at action end,
marker add/move/delete) dispatch non-undoable checkpoint writes to
`sourceReview`/marker collections; un-checkpointed session copies
(position) flush at project save. Switch/close never write and never
discard the session copy (switching back within the session restores it
exactly). Checkpoint failure (Rust rejects) ⇒ surface error, keep session
copy, mark the source's review state as diverged in UI (never lose the
mark silently, never pretend it saved).

### 6.3 Layout and Project panel integration

- `PanelVisibility.sourceMonitor` (default `true`; `ANIMATED` includes it).
- `editor-areas.tsx`: inside the preview `ResizablePanel`, nest a horizontal
  group `[SourceMonitor | Scene]` when visible (default 50/50, min sizes
  via existing `useMinSizePx`); extend the existing `defaultSize` branching
  (`:69-77`) explicitly and unit-cover the arithmetic in a layout test.
  Maximize via existing `GeniePanel`/`togglePanelAnimated`. Below a width
  threshold (container query on the monitor row, not window width): tab
  switcher Source/Program — both canvases stay mounted, hidden one
  `display:none` (WebGPU context churn on workspace switch is a known
  defect class in this repo; do not recreate it).
- Project panel: double-click ⇒ **Open in Source Monitor** (replace
  `onAdd`); context menu keeps explicit "Add to timeline", gains "Open in
  Source Monitor" + (Phase 4) "Find usages…". Drag payload dropped onto
  Source Monitor viewport ⇒ open; onto timeline ⇒ existing behavior.
  Timeline clip double-click ⇒ open asset at `trim.from` (audit current
  clip dblclick path in Phase 0).

### 6.4 Keyboard

Focus-scoped (`source-monitor-input.ts`): active only when Source Monitor
is the focused panel and no text input is focused. Bindings: J/K/L shuttle,
←/→ frame step (Shift = ×10), I/O marks, Shift+I/O go-to, Home/End,
M marker, Shift+M next marker, `,` Insert, `.` Overwrite (Phase 3),
PageUp/PageDown prev/next source (PremiumBeat-verified mapping suggestion;
final table locked in Phase 0 against the existing editor shortcut map —
timeline already uses JKL for Program; the focus rule decides routing,
documented in-code, no global capture).

### 6.5 Visual design

Follow the existing graphite/violet panel system (see `project-panel.tsx`
tokens: 11px labels, `border-border`, violet `#8B78D6` selection at
`project-panel.tsx:435`). No gradients/glow/colored tiles; ≤8px radius;
In/Out range fill uses the accent at low alpha; markers reuse
`MarkerColor`. This is a function panel, not a feature card.

---

## 7. Editing operations

### 7.1 Clip factory (shared extraction, Phase 3 prerequisite)

Extract/reuse the existing add-media-to-timeline factory (today behind
Project panel `onAdd`) into a pure builder:
`buildClipFromAsset(asset, {inMs,outMs,streamMask}) → Clip` with
`trim={inMs,outMs}`, `insertionIn/Out=inMs/outMs`,
`sourceFps=asset.fps ?? probe.frameRate`, `sourceDuration=asset.duration`,
linked `linkGroupId` when video+audio both placed. Source edits and
Project-panel adds must produce identical clip shapes (one factory).

### 7.2 Planners (TS pure + Rust mirror, overwrite precedent)

- **Overwrite-from-source (Phase 3):** generalize
  `planOverwriteCommands` core (same-lane head/tail/inside resolution +
  keyframe partitioning + linked-companion rule) to take an explicit
  target range `[playheadMs, playheadMs+duration)` on destination tracks
  instead of a dropped clip's range. Rust mirror:
  `resolve_overwrite_clips` equivalent in `octavius-core` timeline ops.
  Parity tests: identical command lists TS vs Rust on shared fixtures
  (existing pattern for drop-overwrite).
- **Insert (new, Phase 3):** `planInsertCommands(project, request)`:
  validate (asset online, range, dest tracks unlocked, stream↔lane type
  match) → ripple-shift all unlocked-track clips with `display.from >=
  insertAt` (linked groups together; transitions per ripple-delete
  policy: shrink/remove with existing rules, keyframe partitioning by
  the same helpers) → place new clip(s) at `insertAt`.
  **Locked-track ripple policy (OCTAVIUS-DECISION; Premiere parity
  UNVERIFIED-SCRAPE — confirm in Phase 0, re-decide if Premiere differs):**
  (1) a *targeted* destination track that is locked rejects the whole
  operation with a typed error and zero commands — never a partial edit;
  (2) a *non-targeted* locked track never shifts (locked means never
  modified, matching existing timeline invariants); clips downstream of
  `insertAt` on that track stay, and the planner result enumerates every
  such unshifted locked track so the UI can surface the consequence —
  desync between rippled and locked tracks is reported, never silent;
  (3) a linked group (video+audio companions) shifts only if **all**
  member tracks are unlocked; a partially-locked group stays whole and
  is enumerated like (2). Because new clips land only on targeted
  tracks, no overlap is ever created on a locked track by construction.
- Both planners are pure (no store access beyond the project snapshot),
  returning `{commands} | {error: TypedEditError}`. UI surfaces the error;
  no partial application exists by construction.

### 7.3 Transaction semantics

One `octavius_batch_begin/end` (existing commands, `app.rs:107-110`) or
single dispatch list mirroring `octavius_dispatch`, applied to local store
then Rust candidate; publication gate validates (relationship closure +
adapter validation incl. new SourceReview checks) before anything hits
disk. Undo = existing engine undo (one stop). Selection/In-Out in Source
Monitor unchanged after commit (verified Premiere behavior: pull many
selects without reopening).

### 7.4 Patching resolution

`resolvePatching(patching, project) → {video?: {streamIndex,trackId},
audio: [{streamIndex,trackId}]} | error` — pure, in
`source-monitor-model.ts`, unit-tested incl. locked-track, missing-lane,
audio-only-asset, video-only-asset cases.

**Independent per-stream validation (approval condition):** stream
selection and destination selection are validated *independently per
enabled stream* — enabling/disabling one stream never alters another
stream's resolution, and any subset is legal (e.g. V1 + A1 + A3 of a
V+3A asset, destinations V2/A2/A4). Validation matrix, applied to every
enabled stream before any command is built:

| Check (per enabled stream) | Failure |
|---|---|
| Stream index exists in probe `streams[]` with matching kind | Typed `PatchingError::UnknownStream` — whole op rejected |
| Destination track exists and lane type matches stream kind | `PatchingError::LaneTypeMismatch` — whole op rejected |
| Destination track unlocked | `PatchingError::TrackLocked` — whole op rejected, zero commands |
| Destination track not already claimed by another enabled stream in same op | `PatchingError::DuplicateDestination` — whole op rejected |

Atomicity: resolution is all-or-nothing — the operation either commits
every resolved stream in one transaction (§7.3) or none, with the first
failing check reported. Partial edits from patching are impossible by
construction. Disabled streams are not validated and never placed.

---

## 8. Phased implementation plan

Each phase closes against its own acceptance gate before the next starts
(Octavius §17). Verification is tiered (§11.5): `cargo check` per edit →
targeted tests → affected crate suite → workspace suite only at
handover. Line limit ≤320/file enforced per file as created.

### Phase 0 — Audits & protocol spike (no feature code)

Deliverables: spike notes appended to this doc (§10 questions answered).

1. `preview_identity.rs` (ner-protocol): can `context_kind` 5/6 be added
   without breaking strict-v2 painters? Decide §3.2 fallback if not.
2. `preview-context.ts` binding generalization design (registry keyed by
   monitor; Program regression risk).
3. Editor keyboard map audit (timeline JKL, marker nav) → lock source
   binding table; locate clip double-click path.
4. Clip factory extraction point (`onAdd` call chain) identified.
5. `octavius_audio_session_clip_preview` audit → source-audio reuse vs new
   `SourceAudioSession` decision (§4.4).
6. `pointerMediaDragSession` drop-target API audit (open-on-drop hook).
7. VCS: `SubsystemId` next free id; MEDIA_SCHEMA extension points;
   merge test fixtures for new fields.
8. Editor-ui test runner command confirmed from `apps/editor-ui/package.json`.
9. **Dirty/undo audit — pre-resolved 2026-12-15 (review amendment):**
   non-undoable review writes use TS `skipHistory` + Rust
   `is_undoable=false` classification (§2.10/§2.11 mechanisms verified in
   code this session). Phase 0 confirms the Rust command-enum additions
   for review writes land in `is_undoable` as non-undoable, with a test.
10. **Locked-track ripple policy sign-off:** §7.2 policy (targeted-locked
    rejects; non-targeted locked never shifts, enumerated; partial
    linked groups stay whole) confirmed against existing timeline lock
    invariants before the Insert planner is written; Premiere-parity
    check of the same question recorded if helpx becomes reachable.
11. **Source-audio spike acceptance criteria (written before the spike):**
    single-asset decode+play without building a project session; stop/
    flush on switch within one generation tick; no bleed after close;
    device handoff with Program playback. Spike passes/fails against
    these, recorded — not judged ad hoc.
12. **Phase 0 acceptance-test list (deliverable, before feature code):**
    enumerated contract tests for §3.4 binding independence (cross-kind
    paint rejection, stale-generation drop, independent ack accounting,
    rapid-switch identity), dirty-policy tests (§2.11 table rows),
    patching validation matrix tests (§7.4), and the Program regression
    suite selection that gates Phase 1. Tests are written/listed here
    first; implementation phases may not begin until this list exists.

**Gate:** written answers; any "no" above re-plans its phase before code.

### Phase 1 — Independent source playback foundation (P0 substratum)

Rust: `source_monitor/` module (§4.1) — session, clock (pure+tested),
delivery pump to source binding, commands `open/close/play/pause/seek/
step/set_loop/attach/detach/ack/fetched/status` each with allowlist entry
+ contract test. Provider via `media_providers` consumer-key isolation.
Offline asset ⇒ typed availability, no crash, no frame.

TS: panel shell in layout (§6.3), `WebGPUPreviewCanvas` binding prop +
context registry (§3.4), store/actions/model (§6.1–6.2), viewport states
(empty/loading/offline/playing/paused), Fit scaling, header dropdown +
open-list navigation (Previous/Next/First/Last/Close/Close All), Project
panel double-click/context-menu open (§6.3). Playback **muted until Phase 1
audio gate** — if §4.4 spike says reuse is cheap it lands here, else video-
only with an explicit "audio in Phase 1b" note in-panel (never silent).

**Acceptance:**
- Source seek/play/step never changes Program frame identity or timeline
  playhead (automated: frame `context_kind`+`generation` assertions in
  contract test; manual protocol recorded).
- Rapid open-switch ×20 never paints a previous asset's frame (generation
  drop proven in Rust unit test with fake provider).
- Program Monitor regression suite green with source panel mounted closed.
- Audio (if gated in): source play audible, Program play pauses source
  audio, switch flushes audio (no bleed).

### Phase 2 — Selection & review persistence (P0/P1)

In/Out marks + ruler (zoom, scrub, drag handles/range, go-to, clear),
JKL shuttle + keyboard (§6.4), loop-over-selection via `set_loop_range`,
source markers CRUD (`M`, ruler click, next/prev), persistence:
`MediaAsset.sourceReview` (§5.1, full adapter/schema/merge stack),
SourceMarker collection + `SourceReviewAdapter` (§5.3), recent-sources
projection in dropdown (§5.2), restore-on-switch/reopen. Commands for
marker/subclip writes go through normal dispatch + Rust mirrors.

**Acceptance:** kill+restart project ⇒ positions/marks/markers restored;
old-format project (pre-feature fixture) loads unchanged; merge of two
branches editing different assets' sourceReview merges cleanly, same
asset conflicts explicitly (no silent ours); planner/model unit tests for
snap/range/shuttle tables.

### Phase 3 — Professional editing integration (P0)

Clip factory (§7.1); Overwrite-from-source (generalized planner + Rust
mirror, §7.2); **Insert planner from scratch** (TS+Rust, §7.2); patching
UI + resolution (§7.4); drag video-only/audio-only handles; `,`/`.` keys;
focus-retention after edit; locked-track fail-closed errors.

**Acceptance (each undoable in one step, verified end-to-end):**
insert shifts downstream on unlocked tracks only; overwrite splits/trims
neighbors exactly like drop-overwrite fixtures; linked A/V companions stay
in sync; keyframes partition identically TS vs Rust on shared fixtures;
locked destination ⇒ zero commands applied + surfaced error; original
file mtime/hash unchanged after any edit (test asserts).

### Phase 4 — Media intelligence (P1)

Split waveform view (§2.8, consumes `octavius_audio_waveform_peaks`);
audio-only presentation; subclips (create from selection `Ctrl/Cmd+U`
Premiere convention — Phase 0 confirms no collision; Project panel items;
open/insert like selections); find-usages (asset → sequences/clips/
positions, double-click navigates timeline — pure query over project);
marker search across assets (name/comment/color, jump-to-source);
proxy **design only** (field + attach flow documented; no encode pipeline
in this phase).

**Acceptance:** multi-channel asset waveform renders windowed peaks
without full-file decode; subclip survives save/merge/reopen; find-usages
lists exactly the clip instances referencing the asset across sequences.

### Phase 5 — Advanced monitor (P2, only on demand)

Metadata overlays (burned-in via Rust rasterizer, not canvas readback),
Export Frame (Rust still at source PTS), playback/paused resolution
policies, Comparison/RGBA/multicam display modes, Button Editor.
Each item its own mini-plan; none may destabilize Phases 1–4.

---

## 9. Testing strategy (per Octavius §11, tiered per §11.5)

| Level | What | Where |
|---|---|---|
| Unit (Rust) | clock math, shuttle tables, loop wrap, generation-drop pump, frame-step PTS truth | `source_monitor/clock.rs` tests; fake `FrameProvider` pump tests (precedent `mask_tracking.rs` test providers) |
| Unit (TS) | timecode format, frame snap (CFR/VFR), range math, patching resolution, planner outputs | `apps/editor-ui/tests/source-monitor-model.test.ts` (naming follows existing `*-contract.test.ts` suite) |
| Contract | each `octavius_source_*` command: DTO shapes, error taxonomy, allowlist entry present | `apps/editor-ui/tests/source-monitor-bridge-contract.test.ts` |
| Planner parity | Insert/Overwrite fixtures produce identical results TS vs Rust incl. keyframe partitioning | shared fixtures, both suites |
| Persistence | old project fixture loads; new fields round-trip; adapter merge presence; publication-gate rejection on dangling marker assetId | `octavius-vcs` tests |
| Negative | offline asset open; locked-track insert; invalid range (`out<=in`); rapid-switch stale frames; close-last-source | each phase gate above |
| E2E (manual protocol, recorded) | selects workflow: batch-open 5 assets → mark → insert ×3 → overwrite ×1 → undo ×2 → save → reopen fresh → verify marks/markers/clips | phase-gate checklist in PR description |

**Program Monitor non-regression (non-negotiable gate):** the existing
Program preview contract suite (`webgpu-preview-contract.test.ts` and
preview_loop Rust tests) must pass unchanged at every phase boundary;
any failure attributable to Source Monitor work blocks the phase, full
stop. New binding contract tests (§3.4): Program canvas rejects
Source-kind frames, Source canvas rejects Program-kind frames,
stale-generation frames dropped on both bindings, ack/fetched counters
independent per binding, rapid open-switch ×20 paints only current-asset
frames on Source and current-sequence frames on Program. Dirty-policy
tests assert each §2.11 table row (scrub ⇒ zero project writes and zero
history entries; In-set ⇒ one non-undoable checkpoint; Insert ⇒ exactly
one undo entry). Patching tests assert each §7.4 matrix row rejects with
zero commands applied.

Not claimed by tests: physical scanout truth, power-loss durability of new
fields beyond existing atomic-publication guarantees (Octavius §10
distinction applies unchanged).

---

## 10. Risks, open questions, deferred

**Risks**
1. **Audio (§4.4)** — project-wide session assumption may not generalize;
   Phase 0 spike is the mitigation. Worst case Phase 1 ships video-only
   with in-panel notice and Phase 1b lands audio before Phase 3 edits
   (editing decisions must not depend on auditioning silently).
2. **Protocol extension (§3.2)** — strict-v2 parsers; Phase 0 gate decides
   context-kind vs namespace split.
3. **Two canvases** — GPU memory + the known workspace-switch context-churn
   defect class; both monitors stay mounted (§6.3).
4. **Merge ownership** — new fields without adapter+merge work silently
   lose edits on branch merge (this repo's known R-class hazards). §5
   stack is mandatory, not paperwork.

**Approval conditions — pre-implementation gates (2026-12-15 review):**

- [x] **Resolve the project dirty-state contradiction** — §2.11 checkpoint
  policy (scrub/open/switch never write; discrete mark/marker actions
  checkpoint once, non-undoable). Mechanisms verified in code:
  TS `skipHistory` (`engine-core/store.ts:327,373-377`), facade routes to
  Rust regardless (`bridge/dispatch-facade.ts:256-258`), Rust
  `is_undoable` classification (`reducer/helpers.rs:123`).
- [x] **One authoritative owner for source review persistence** — §5.1
  owner decision record (`MediaAdapter` for `sourceReview.*`,
  `SourceReviewAdapter` for markers/subclips; session store is cache only).
- [x] **Two-monitor preview binding design** — §3.4 full-independence
  requirements + §9 contract tests; implementation still gated by
  Phase 0 item 2 and the Phase 1 Program non-regression gate.
- [x] **Source history / recent-source semantics** — §2.10 four-system
  definitions with no-undo-entry invariants for review activity.
- [ ] **Validate source audio independently of project-wide audio** —
  Phase 0 item 11 spike with pre-written acceptance criteria. OPEN until
  spike recorded.
- [ ] **Verify currently-unverified Premiere behaviors** — §0/App-A
  evidence gate. OPEN until helpx is reachable and `U` rows are
  promoted/corrected; no `U` row locks behavior before then.
- [x] **Insert ripple behavior around locked tracks** — decided in §7.2
  as OCTAVIUS-DECISION (targeted-locked rejects; non-targeted locked
  never shifts and is enumerated; partial linked groups stay whole);
  Phase 0 item 10 sign-off against lock invariants remains.
- [ ] **Phase 0 acceptance tests established before feature code** —
  Phase 0 item 12 deliverable. OPEN until the test list exists.

Implementation is approved to begin at Phase 0 only. Phases 1+ remain
gated on the open items above plus each phase's own acceptance criteria;
Program Monitor non-regression is a non-negotiable gate at every phase.

**Open questions (Phase 0)**
- Instance-qualified Source menu entries (sequence name + clip + timeline
  start) — v1 opens master asset; confirm acceptable.
- Persist patching? (Premiere does; v1 session-only.)
- Shuttle rate ladder vs existing timeline ladder.
- Audio-only asset in Program-oriented drag (drop on timeline creates
  audio clip — existing factory path handles; confirm in Phase 0).

**Deferred (explicit non-goals for Phases 0–4)**
Multicam source viewing, RGBA/alpha + comparison display modes, VR,
proxy encode pipeline (design placeholder §5.6), Collect/Archive project
packaging, source playback at simultaneous-both-monitors (focused-only
policy §2.3 stands), relink *search* upgrades (existing relink suffices).

---

## Appendix A — Premiere behavior verification matrix

Evidence classes (§0): `V` = **VERIFIED** (Firecrawl scrape this session)
· `U` = **SUPPLIED-SPEC** (supplied spec / helpx citations, **not**
re-scraped — helpx blocked; provisional until promoted) · `P` = partial
(row decomposes into V + U parts, noted per row). **OCTAVIUS-DECISION**
rows are not Premiere claims at all and are labeled as such where they
occur in §2/§7 (checkpoint policy §2.11, locked-track ripple §7.2,
subclip undoability §2.11). Evidence gate: no `U` row may be treated as
verified Premiere behavior in implementation until re-scraped/promoted;
until then its exact form (especially shortcuts A9/A20, patching A11,
subclips A12, persistence A13/A19) stays open in Phase 0.

| # | Behavior | Mark | Source |
|---|---|---|---|
| A1 | Source vs Program monitor roles | U | helpx overview (supplied) |
| A2 | Open via dblclick/drag/timeline-clip dblclick; multi-open dropdown list | V | PremiumBeat (dropdown list, batch drag) |
| A3 | Source Clip: Previous/Next/First/Last/Close/Close All | V (Next/Prev/CloseAll) · U (First/Last/Close) | PremiumBeat + supplied helpx |
| A4 | Independent ruler/playhead/timecode/duration; zoom | U | supplied helpx |
| A5 | J/K/L shuttle, repeated press = faster; frame step | U | supplied helpx |
| A6 | I/O marks; move independently/together; go-to/clear | U | supplied helpx |
| A7 | `M` marker; marker types; source vs sequence markers | V (`M`, three surfaces) · U (types) | TourBox + supplied helpx |
| A8 | Drag video-only / audio-only handles | U | supplied helpx |
| A9 | Insert (`,`) vs Overwrite (`.`); ripple vs replace | V (keys+feature existence via focus pref) · U (semantics detail) | PremiumBeat + supplied |
| A10 | Focus-after-edit preference | V | PremiumBeat |
| A11 | Source patching vs track targeting separation | U | supplied helpx |
| A12 | Subclips as virtual ranges | U | supplied helpx |
| A13 | No physical file duplication on open/insert; project vs cache storage | U | supplied helpx (CFA/PEK) |
| A14 | Proxies linked to originals | U | supplied helpx |
| A15 | Find clips in sequences | U | supplied helpx |
| A16 | Relink offline media (identity preserved) | U (Premiere) · **exists in Octavius** | supplied helpx · §1.4 |
| A17 | Audio+Video waveform split in Source Monitor (Beta, toggle, markers, multichannel) | V | Adobe Community announcement scrape |
| A18 | Display modes/overlays/Export Frame/Button Editor | P (`M` via Button Editor V) · U (rest) | TourBox + supplied |
| A19 | History panel is session-based, distinct from source history | U | supplied helpx |
| A20 | `Ctrl/Cmd+U` create subclip | U | supplied spec |

## Appendix B — Repo evidence index (read this session)

- Preview surface/canvas/ORPV: `webgpu-preview-canvas.tsx:1-48`;
  `native-preview-surface.tsx:350`; `native-seek.ts:70-80` (authoritative
  seek, Program-only).
- Commands registered: `apps/desktop/src-tauri/src/app.rs:107-153`
  (batch, playback, preview lifecycle, audio session, waveform peaks).
- Decoder trait/frames: `rust/export/crates/decoder/src/types.rs:10-24,65-80,799-871`;
  providers `video_provider.rs:924`, `gstreamer_provider.rs:1910`,
  `streaming/provider.rs:357`.
- Probe/streams: `media/types.ts:162-202,248-265`; `octavius-media/src/lib.rs:26-38`.
- Model: `part_01.ts:91-118` (MediaAsset), `:188-237` (Clip), `:354-363`
  (TimelineMarker), `:365-419` (UIState); `octavius-core/src/model.rs:985-1029`.
- Adapters: `octavius-vcs/src/adapter/media.rs:1-22,35,57` (ownership,
  dangling-ref gate, scalar list); `adapter/markers.rs:3-14` (timeline_markers
  owned, project.markers dead).
- Editing: `timeline/timeline-overwrite.ts:1-28,51-89`;
  `engine-core/reducer.ts:2141-2144` (Rust mirror); no Insert planner
  (grep `planInsert|insertAtPlayhead|rippleInsert` → 0 hits); ripple-delete
  precedent `engine/ripple-delete/plan.ts`.
- Layout/panels: `layout/editor-areas.tsx:18-25,69-77` (removed Source
  panel comment, size math); `panel-visibility-context.tsx:8-45`;
  `panels/project-panel.tsx:410-425,446-450,522-525` (drag payload,
  Missing/relink, dblclick=onAdd).
- Audio: `commands/audio.rs:195-238` (project-wide session),
  `:614` (clip preview), `:1092-1100` (windowed peaks).
- Bridge discipline: `verify/bridge-wiring-allowlist.json` (one surface
  per change + contract test).

## Appendix C — What this plan deliberately does not do

No mockup-driven UI (§0 of the originating request correction), no new
playback engine, no media copying, no Python services, no speculative
abstractions ahead of Phase 0 answers. Implementation begins at Phase 0;
each phase's gate is evidence (test output + recorded manual protocol),
not compilation.
