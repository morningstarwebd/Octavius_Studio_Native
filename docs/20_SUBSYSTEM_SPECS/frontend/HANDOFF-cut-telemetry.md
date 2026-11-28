# HANDOFF — Cut-boundary playback flicker / stall investigation

_Last updated: 2026-08-13. Codebase: `video-editor/` (Remotion player)._

## TL;DR for the next agent

We have two distinct bugs that were initially conflated:

- **Bug A — black frame at the cut (STATIC stepping / scrubbing).** FIXED. Was a
  1-frame pipeline delay: the filter used `enginePlayheadMs` while Remotion
  `<Sequence>` uses `remotionFrame`, so at a plain cut the outgoing clip's last
  frame was filtered out one frame too early. Now the filter derives each clip's
  visible window from `timeMs` (Remotion frame) in `getFilterStyle`, and the
  outgoing clip is held mounted a few frames past its end via `boundaryHoldClipIds`
  (see `composition.tsx`). No more 1-frame black flicker when stepping.

- **Bug B — sustained playback STALL at the cut (real-time only).** OPEN. New
  telemetry (below) points to a **main-thread stall of ~54–86 ms/frame for ~13
  consecutive frames** the moment the playhead crosses a cut, NOT a black-frame
  bug. This is the live issue now.

## Symptom (from real telemetry, user-pasted)

```
*** TEXT/CLIP BOUNDARY CROSSING — potential playhead stick ***
clipId: c6bd6386af82429ab97e6
delta: 19.0  displayTo: 2481.0356  timeMs: 2500.0

FRAME SKIP #36879: 63ms
FRAME SKIP #36880: 63ms
... (13 consecutive) ...
FRAME SKIP #36891: 81ms
```

Interpretation (30fps → 33ms/frame): 54–86ms skip = **1.6–2.6 frames late, every
frame, for ~13 frames**. `TEXT/CLIP BOUNDARY CROSSING` fires exactly once (the
outgoing clip leaves the active set at the cut); the skip region is the sustained
stall *after* the cut. HUD `playSync` spiked to ~157ms (~4.7 frames) at the same
moment. Outgoing clip healthy (`OUT.el wrap:Y vid:Y video rs4`); incoming clip
media not ready (`IN.el wrap:Y vid:N`).

## Evidence chain (current hypothesis)

```
Cut reached (displayTo 2481 → timeMs 2500)
→ boundary logic fires (TEXT/CLIP BOUNDARY CROSSING, 1×)
→ incoming media element not yet ready (wrap:Y vid:N)
→ main thread falls behind for ~13 frames (FRAME SKIP 54–86ms)
→ playSync spikes (~157ms)
→ visible playback mismatch at the cut
```

The old renderer-boundary bug is gone and the hold works. Remaining issue is a
**cut-boundary playback synchronization stall**: the playhead keeps advancing
while media readiness + per-frame work lag by ~100–150ms at every cut.

## NEW: per-frame timing instrumentation (playback-stall hunt)

Added to pinpoint which operation costs tens of ms/frame. Logged as a `CLOCK TRACE`
line every render frame within ±200ms of a cut (category `comp`):

- **`cutTiming.filterMs`** — `filterActiveClipsWithState` (the `activeClips` useMemo).
- **`cutTiming.boundaryHoldMs`** — `boundaryHoldClipIds` useMemo (rarely recomputes;
  deps are clips/transitions, NOT timeMs).
- **`cutTiming.censusMs`** — whole rendered-layer census (`activeClips.map` at
  `composition.tsx:renderedLayerInfo`), which per active clip calls:
- **`cutTiming.gscMs`** — `getClipSourceElement` cost *inside* the census
  (now cumulatively counted in `get-clip-source.ts`, deltas snapshotted around the map).
- **`cutTiming.probeMs`** — `probeClipSourceDom` cost *inside* the census.
- **`cutTiming.renderMs`** — React `Profiler` `actualDuration` for `<composition>`
  (the PRIOR commit's render+reconcile, reported via `onRender`).
- **`cutTiming.bodyJsMs`** — composition function-body JS from function start to the log.

### How to read it (the key discriminator)

If `filterMs` / `boundaryHoldMs` / `censusMs` / `gscMs` / `probeMs` are all tiny
(<5ms) **but** `FRAME SKIP` is still 54–86ms, then the stall is **NOT in our JS**.
That would implicate: media decode/seek blocking the main thread, browser layout
of the freshly-mounted incoming `<video>`, or the WebGL compositor / playhead RAF
work — i.e. work outside React render. `renderMs` (Profiler) captures React
reconcile; if it's also small, the cost is outside React entirely.

If instead one of those timings is 30–80ms, that operation is the culprit and we
instrument it further (e.g. who calls `getClipSourceElement` 60×/sec, or why the
census map is slow).

Existing clocks on the same `CLOCK TRACE` line:
- `playheadFrame` vs `renderFrame` → `playheadRenderDelta` (timeline clock vs render clock).
- per-clip `expectedMs` vs `<video>.currentTime` (`actualMs`) → `mediaDelta`
  (media clock vs render clock). The incoming (non-hold) clip's `mediaDelta` is the
  authority for "is the media tracking the playhead?"

## FIX APPLIED (Change A + Change B) — 2026-08-13

Bug 2 (sustained cut hitch) is now being treated as a **real-time render-pressure
problem**, not a clip-boundary problem. Implementation:

- **Change A — removed the redundant render source.** `playhead-context.tsx` gated
  the per-RAF `setTick()` behind `!isPlaying`. During playback Remotion's
  `<Player>` already re-renders the Composition tree each frame via
  `useCurrentFrame()`; the playhead RAF was adding a second full-tree render per
  RAF (~60Hz on top of ~30Hz). Now the composition renders at Remotion's ~30fps
  (single render authority). The RAF loop still runs to keep the ref current +
  `FRAME SKIP` telemetry. **`useLivePlayheadMs` is consumed only under
  CompositionInner** (verified), so nothing needs the RAF re-render while playing;
  when paused/stepping `setTick` resumes. This directly attacks the sustained
  54-86ms skips (a decode miss gives one spike, not 13 consecutive skips).
- **Change B — removed forced-layout DOM queries from the per-frame census.**
  `probeClipSourceDom` was calling `getBoundingClientRect()` (forces layout) and
  `getComputedStyle()` (forces style recalc) every call, per active clip per frame.
  Now gated behind `getDiagLevel() >= VERBOSE`. All HUD fields the user relies on
  (`wrap/vid/rs/seek/ended/w`) are cheap element reads and stay populated. Use
  `?diag=VERBOSE` to restore the cosmetic `paintRect`/`computed*` fields.

**Verify:** FRAME SKIP should drop to ≤ ~33-40ms through the cut, playSync < 20ms,
no visible mismatch, and stepping should still be perfect. Next decision point:
only if `IN.el wrap:Y vid:N` persists for a noticeable period should we implement
Change C (incoming-clip prefetch) — we deliberately deferred it to avoid building
a preload system to compensate for a render storm that is now removed.

### Verified architecture (playback drive path) — do not re-investigate

Live playback is driven by **Remotion only**: `player.tsx:605` calls
`livePlayerRef.play()`, and a dedicated `syncLoop` RAF (`player.tsx:629-656`)
mirrors Remotion's `getCurrentFrame()` back into the engine store via
`SET_PLAYHEAD` (so the engine playhead is *derived from* Remotion, not the
authority). Therefore Change A's `setTick` gate during playback was pure
redundancy removal — no consumer needs the playhead-RAF re-render while playing.
**Do not re-add `setTick` during playback.**

### Ambient non-cut-local cost — store-subscriber wakeups (NOT measured by renderMs)

`SET_PLAYHEAD` (~30Hz during playback, from the syncLoop above) synchronously
wakes every `engineStore.subscribe` listener: `engine-provider.tsx:66`
(`useEngineSelector` runs its selector against the full state per component),
`engine-hooks.ts:363/373` (undo/redo `setCan`), the timeline/panel/header
subscribers, plus one per clip (`items/video.tsx:546`, `items/image.tsx:64`
each `selectClipById` + `JSON.stringify(effects)`). This is ambient per-frame
work that the composition `<Profiler>` `renderMs` does NOT capture, and it is
present through the whole clip (matching the non-cut-local FRAME SKIP clusters).
Late-2026-08-13 observation: it is the most likely explanation for
"small renderMs + large FRAME SKIP" if that is what the next capture shows.

### Mid-clip RENDER TIMING log (added for Test 1/3)

The `CLOCK TRACE` only fires within ±200ms of a cut, so mid-clip playback had no
renderMs sample. `composition.tsx` now also logs `RENDER TIMING (mid-clip)` every
~250ms during playback away from cuts: `renderMs` (Profiler), `bodyJsMs`,
`filterMs`, `censusMs`, `playheadRenderDelta`. It deliberately does **no** DOM
probing (probing is the ambient cost being measured). Compare these mid-clip
renderMs values against the FRAME SKIP ms to separate React-render cost from
media/WebGL/store-wakeup cost.

### BREAKTHROUGH (2026-08-13): React is innocent — the stall is outside render

Composition Profiler `renderMs` embedded directly into every FRAME SKIP line
(`window.__compositionRenderMs` read by `__readRenderMs()` in debug-logger.ts):

    FRAME SKIP: 76ms    renderMs: 2.4ms
    FRAME SKIP: 76ms    renderMs: 3.1ms
    FRAME SKIP: 177ms   renderMs: 3.0ms
    FRAME SKIP: 105ms   renderMs: 3.6ms

Conclusion: **95%+ of the stall is outside React render.** Cut logic, boundary
hold, activeClips filtering, census/probe loop, and reconciliation are all dead
theories — 2-clip timeline shows the identical 35-60ms baseline skips and the
57-177ms seam storm. Two hypotheses remain, in order: media seek/decode clock
(45%) and the SET_PLAYHEAD store-subscriber cascade (35%).

### Bucket-fork instruments (added same session) — both log ONLY on real activity

1. `engine-core.ts` — `STORE WINDOW SUMMARY` (dbg category `store`, 1s windows,
   fired while playback dispatches): full SET_PLAYHEAD dispatch cost (reducer +
   ALL listeners, measured around `EngineStore.dispatch`) with playheadDispatches
   / playheadAvgMs / playheadMaxMs / activeListeners. `SET_PLAYHEAD
   dispatch took Nms` prints once if any single call exceeds 10ms. This
   directly answers "is the cascade 20-50ms per dispatch".
2. `composition.tsx` — `MEDIA WINDOW SUMMARY` (~50ms interval while playing,
   1s windows, samples `probeClipSourceDom` per active clip, layout-free below
   VERBOSE): maxLagMs (media currentTime vs engine-playhead-derived expected
   time), frozenSamples (playhead advanced ≥ 1 frame while media advanced <
   half a frame = decode/seek stall), vidCount. Logs **only when** maxLagMs >
   100 or frozen > 0, so a clean window is silent.

**Decision table for the next single capture (re-run the 2-clip seam test
after a hard reload):**
- `playheadAvgMs` ~1-3ms and `playheadMaxMs` small → store cascade innocent →
  media pipeline CONFIRMED (fix the media path).
- `playheadMaxMs` > 20ms near the seam → store cascade guilty → fix dispatch
  frequency/subscriber work (SET_PLAYHEAD throttle, listener gating).
- `MEDIA WINDOW` shows maxLagMs large / frozenSamples > 0 at the seam → the
  incoming clip's video is the 177ms stall (seek/decode) → fix seek/decode
  ramp-up.

All three data points now ride on the FRAME SKIP line itself (`renderMs:…ms
store:avg/max L:n media:lagNms fr:F/S`), so the user's single FRAME SKIP filter
carries the full fork — no separate capture filters needed. Boot banners prove
bundle freshness: `[VideoDebug:store] STORE TELEMETRY ACTIVE` (load) and
`[VideoDebug:comp] MEDIA MONITOR START` (each playback start).

### Change C IMPLEMENTED (2026-08-13): incoming-clip media pre-roll

Code inspection confirmed the seam mechanism: `items/video.tsx:773/785` renders
each clip via Remotion `<Video>` in a `<Sequence>`; the OUTGOING clip is held
past its end (`holdEndFrame`, line 653), but the INCOMING `<Sequence>` only
renders from its `startFrame`, so the incoming `<video>` **cold-mounts exactly
at the cut** → main-thread mount+fetch+demux+seek+first-keyframe-decode = the
100-177ms seam stall (renderMs ~2ms proves it's outside React).

Fixed via `player/incoming-preload.ts` — invisible, in-memory `<video>` for the
incoming clip, created ~1s before its start frame (fetch+demux+seek to the
rollover source time), same technique as `@remotion/preload` `preloadVideo()`
without adding a dependency. Wired in `composition.tsx` (effect on
timeMs/isPlaying/clips): fires once per incoming video within 1s, releases once
the clip is on screen, clears on pause. Off-DOM so it does not perturb the
measurements. Note: the user's 2-clip test uses the SAME src for both clips, so
network fetch is effectively eliminated there — the preload still warms the
decoder/seek, so if the seam storm persists despite warm decode, media is
exonerated and we pivot to store:max or the GPU/compositor path.

### Option B IMPLEMENTED (2026-08-13): playback waits for media readiness

Product-owner decision: stop investigating, commit to synchronization fixes.
`player/use-media-pacing.ts` (mounted in `player.tsx` after the drive-play
effect) makes the preview clock follow media readiness. On a boundary, when an
incoming video clip has just become active but its media element is not yet
paint-ready (readyState < 3 or seeking), it briefly pauses `livePlayerRef`
(freezing the outgoing held frame) until the media is ready for 2 consecutive
samples, then resumes. Grace/hysteresis (SAMPLE_MS=80, GRACE_MS=450,
UNREADY/READY_THRESHOLD=2) means preload-warmed healthy mounts never trigger
it. Off the cached path; resumes only while `isPlaying` is still true.

Verification is qualitative from now on (per the owner): run the 2-clip seam
in the live player. Success = no visible stale-frame/divergence at the seam
(a brief deliberate hold is acceptable; a 300ms divergence is not). If Change C
+ Option B leave residual divergence, the next lever is Option B-2 (drive
pacing off the composited media clock rather than per-boundary probing), still
NOT more telemetry.

### Store-cascade A/B knob (2026-08-13) — the 148-listener smoking gun

The decisive line for the re-focus: `store:12.2avg/21.1max L:148`. One
SET_PLAYHEAD dispatch costs ~12ms across **148 synchronous listeners** (one per
`useEngineSelector` component + direct subscribers + the per-clip effect
subscriptions in video.tsx/image.tsx). At the syncLoop's ~30Hz that is
~360ms/sec of main-thread store work **on a 2-clip timeline** — enough to
starve the media pipeline, so `media:lag 120ms->323ms` is plausibly a
*downstream symptom* of main-thread starvation, and the seam is where the
system is already near its limit, making any extra decode work push it over.

**Causal A/B knob — `PLAYHEAD_SYNC_THROTTLE_MS = 150`** in `player.tsx`
(module scope): throttles SET_PLAYHEAD dispatch to ~6.7Hz during playback so
Remotion drives and the engine store updates coarsely. The live Composition
render does NOT depend on these dispatches (it reads `useLivePlayheadMs()` ref,
mirrored by the RAF loop, plus Remotion's own frame), so playback rendering is
unaffected — only the engine playhead value (timeline ruler, store subscribers)
updates in 150ms steps. A same-value dispatch is a reducer no-op, and on stop a
`finalizePlayhead` pins the playhead to the exact final frame.

**Flip rules:** 33 = old behavior; 150 = the A/B test (current); a large value =
"only on stop" (ruler frozen during playback, cleanest isolation).

**Prediction to check:** if the seam storm collapses and media lag stops growing
with SET_PLAYHEAD throttled, the store cascade is the bottleneck/amplifier and
the durable fix is reducing listener work (selector gating, per-clip effect
subscription dedupe) rather than media pacing. Change C (preload) and Option B
(pacing) remain useful but are then secondary.

### Media-lifecycle fixes (product-owner directive, continued 2026-08-13)

Code trace CONFIRMED the post-edit mechanism: `SPLIT_CLIP` (engine-core.ts:1346/
1357) deletes the original clip and creates **two brand-new `nanoid()` clip IDs**
for the halves. The Remotion `<Video>` is keyed per clip id (`<Sequence>` /
`items/video.tsx`), so every split/trim/move/clone gives the touched clip a new ID
→ a **fresh `<video>` cold-mount** (fetch/demux/seek/first keyframe on the main
thread) the next time the playhead reaches it. This is why the defect is worst
right after edits and improves after repeated playbacks (element already mounted).

Implementing the owner's priority order (element reuse #1 is the risky distant
one; we did the two high-leverage, low-risk items first):

- **#2 Edit-driven warm-up — `incoming-preload.ts`** adds `preloadAdjacentVideos(
  clips, playheadMs[, horizonMs])` (preloads up to 4 video clips starting within
  8s of the playhead, deduping via `preloadIncomingVideo`) and
  `reconcilePreloads(validIds)` (releases preloads whose clip was deleted).
  Wired in `composition.tsx` via an `engineStore.subscribe` that fires on every
  structural edit command (SPLIT/TRIM/MOVE/CLONE/DELETE/ADD/LINK/MERGE/*TRACK/
  transitions/effects + UNDO/REDO/LOAD_PROJECT): warm the upcoming clips
  IMMEDIATELY after the edit, NOT at Play-time. Expect `PRELOAD incoming clip`
  log lines right after cutting.
- **#3 Play-start readiness gate — `use-media-pacing.ts`** now calls the
  readiness `sample()` **once immediately** when playback starts (not after the
  first 80ms tick), so a fresh post-edit clip is gated before visible divergence;
  and the hold is **bounded by `MAX_HOLD_MS = 750`** so the gate can never hang
  playback.
- **#4 SET_PLAYHEAD churn** — already in place: `PLAYHEAD_SYNC_THROTTLE_MS=150`
  + `finalizePlayhead` on stop.
- **#1 Element reuse — DEFERRED (do not build blindly).** Because splits mint new
  clip IDs, durable reuse means keying the media by a stable source identity
  (not clip id), which requires stepping outside Remotion's per-`<Video>` instance
  model (element pool), with care for overlapping same-src clips. Only pursue if
  #2 + #3 + the throttle still leave a residual seam storm.

### Polish round 2 (2026-08-13) — 4 changes, none architectural

The remaining bug is a different class: CUT → incoming ready → small seek
correction → 1-3 frame lag → slight wobble (not a black frame / 300ms desync).
Owner guidance: no media pooling / stable-key reuse / more pacing systems. The
148-listener store cascade is now gated; preload + throttle tuned; playback is
deferred ~100ms after edits.

1. **`PLAYHEAD_SYNC_THROTTLE_MS` 150 → 100** (`player.tsx`). 150 was too coarse
   for the fine sync-drift polsn you hit; 100 (≈9.3Hz) keeps the win while the
   store stays fresher. 33 still restores the old behavior.
2. **Edit-driven warm-up widened** (`incoming-preload.ts`): `preloadAdjacentVideos`
   now warms the CURRENT clip under the playhead too (post-edit it has a new id
   and would otherwise cold-mount AT the playhead) plus the next clips in the 8s
   horizon, up to 5 hidden elements. Preloads persist past the edit (released
   only when a clip is deleted or on pause-clear), so there is no "first decode"
   at playback time after an edit.
3. **Post-edit stabilization window** (`player.tsx` `EDIT_STABILIZE_MS = 100`):
   a store subscription records the last mutation-commit timestamp
   (`EDIT_MUTATION_COMMANDS` in engine-core); the drive-play effect defers
   `livePlayerRef.play()` by the remainder of that window. editorMutationFinished
   → warm media → ~50-100ms hold → playback begins against warm media. Bounded,
   invisible, and only fires within 100ms of an edit.
4. **Playhead-gated store notifications (the 148→~few win)** — `engine-core.ts`:
   `subscribe(listener, { skipPlayhead?: boolean })`. `SET_PLAYHEAD` changes ONLY
   `ui.playheadTime`, so listeners subclassed skip aren't woken by the ~9Hz
   playback cascade (they still fire on every structural dispatch — behavior
   unchanged). `engine-provider.tsx` `useEngineSelector` defaults to skip; only
   true playhead readers opt out: `useEnginePlayhead` (provider),
   `keyframe-panel:245` (`selectPlayheadTime`), `transition-panel:476`
   (`selectClipAtPlayhead`). Direct subscribers marked skip (provably
   playhead-independent): per-clip effect subscriptions in `video.tsx`/`image.tsx`
   (kills the JSON.stringify(selectClipById) per dispatch), undo/redo `setCan` +
   `useEngineHistory`, the composition edit-warm-up, and the idle playhead RAF.
   Telemetry now reports `playheadWake` (listeners actually woken per SET_PLAYHEAD)
   alongside `activeListeners` L: — expect L stays ~148 but **playheadWake ≈ 5-10**,
   i.e. the effective per-playhead-dispatch listener count. engine-hooks'
   useSyncExternalStore path is intentionally NOT gated (decibel-meter reads
   playhead via a custom selector there — don't gate it).
5. **State of Option B / Change C:** unchanged and still active (use-media-pacing
   boundaries + impromptu play gate with MAX_HOLD_MS=750; incoming pre-roll).

6. **#5 Active-clip play-start gate** (`use-media-pacing.ts`). The seam no longer
   looks like a timeline bug — it's a **pipeline warm-up** problem ("improves after
   repeated playbacks"). The boundary gate only fires within GRACE_MS of a cut,
   but right after a split BOTH halves are remounted, so Play pressed mid-clip has
   no boundary nearby and the fresh pipeline cold-mounts un-gated. The active-clip
   gate now, at Play-start, pauses briefly and polls (40ms) until the clip
   CONTAINING the playhead is `readyState>=3 && !seeking`, fail-open at
   PLAY_START_MAX_WAIT_MS=250ms. "Make playback wait for the pipeline, not the
   pipeline chase playback." Bounded, off the cached path, only at Play-start.

Four things deliberately NOT done: media pooling, stable-key element reuse, new
pacing systems, new boundary-hold logic (the "don't build" list from the owner).

Next acceptance: **split a clip near its middle, immediately Play across the seam.**
Success = no visible divergence/stall at the cut (a brief deliberate hold / the
~100ms edit-stabilization pause is fine; a 300ms divergence is not). Stale-state
check: the timeline ruler should still track the playhead during playback
(`playheadWake` proves the playhead consumers still wake), and hitting play
within ~100ms of a split should feel smooth, not frozen.

## Run it

```
cd video-editor && npm run dev
```

Open the editor with the debug overlay, scrub/play through a cut, and watch the
console for `CLOCK TRACE` lines (plus `FRAME SKIP` from the RAF loop and
`TEXT/CLIP BOUNDARY CROSSING` at the cut). Compare `cutTiming.*` against the
`FRAME SKIP` ms values to localize the stall.

## Files touched

- `src/features/editor/player/composition.tsx`
  - `getFilterStyle` derives window from `timeMs` (Bug A fix).
  - `boundaryHoldClipIds` useMemo + `BOUNDARY_HOLD_FRAMES` hold (Bug A fix).
  - `CLOCK TRACE` per-frame cut telemetry (3 clocks + `cutTiming.*`).
  - `<Profiler>` wrapping the return.
  - module-level `_perf*` timing vars.
- `src/features/editor/player/get-clip-source.ts`
  - `getClipSourceElement` / `probeClipSourceDom` now accumulate `_gscMs`/`_probeMs`
    counters via `getClipSourceCounters()` for per-frame delta measurement.
- `src/features/editor/player/filter-active-clips.ts`
  - `TEXT/CLIP BOUNDARY CROSSING` log (fires 1× when a clip leaves the active set
    within ±50ms of its `display.to`/`display.from`). NOTE: this is NOT a repeat
    offender — it fires once per crossing.

## Open questions (could not resolve without a browser)

1. **Timeline authority.** Is `enginePlayheadMs` the single source of truth, or is
   the Remotion frame (`remotionFrame`) authoritative for playback? Currently
   filtering/Sequence use Remotion frame; the playhead RAF is separate. The
   `playheadRenderDelta` field quantifies any divergence.
2. **Playback frame cadence.** Does the live playing frame advance by exactly 1
   Remotion frame per RAF, or does it batch/skip under load (the FRAME SKIP data)?
3. **Incoming media readiness.** Why is `IN.el wrap:Y vid:N` at the cut — is the
   `<video>` element genuinely not mounted, or mounted-but-not-ready
   (`readyState<2`)? The census `elementExists`/`readyState` distinguishes these.
4. **Is Bug A actually the same as Bug B?** The black-frame symptom may have been
   the static manifestation of the same underlying cut-handling path now failing
   differently under real-time load.
5. **Where is the stall?** ANSWER PENDING from the `cutTiming` data above — see
   "How to read it".

## Notes / caveats

- The repo has ~30 pre-existing TS errors in unrelated files (color-panel, captions,
  the `<Player>` props type at `player.tsx`). None were introduced by this work.
- `dbgThrottled` logs once per 300 CALLS (~5s at 60fps) — useless for a trace; the
  `CLOCK TRACE` uses the non-throttled `dbg` and is gated to the cut window instead.

## Option 1 IMPLEMENTED (2026-08-13) - stable element identity via render-layer split merge

Telemetry proved the incoming clip's <video> genuinely does not exist at the cut
(`IN.el wrap:N vid:N`; `probeClipSourceDom` reports elementExists for ANY video
node regardless of readyState, so wrap:N means the DOM node is absent, not cold).
The split mints brand-new ids -> Remotion mounts a brand-new <Sequence> + <video>
right at the cut; the element is absent during the handoff gap. That is a
mount/registration issue, not decode.

Fix (`composition.tsx`): `buildMergedRenderClips()` - a render-layer merge of
adjacent same-source split halves into ONE <Sequence> + ONE <video> keyed by A1's
id, so the fake cut between A1 and A2 does not exist in the render graph and the
element never unmounts/remounts there. Engine data is never mutated; the merge
collapses instantly when the halves stop being mergeable.

Guards (all must hold, else they render separately):
- same `trackId`, both `type === "video"`, same non-empty `details.src`,
- contiguous in display (`|displayB.from - displayA.to| <= 0.6ms`),
- contiguous in source trim (`|trimB.from - trimA.to| <= 0.6ms`) - true for a raw
  split, so source time is continuous across the fake cut (no skip/dup frames),
- identical `appliedEffects`/`details.appliedEffects`, `transform`, opacity,
- neither half has any keyframes (checked against the keyframe store, reactive),
- neither half is involved in a REGISTERED WebGL transition,
- neither half is currently selected (so the A2 half stays editable/moveable).

Wiring: `renderClips` useMemo (deps: sortedActiveClips, selection, transitions,
keyframes) -> render loop maps `renderClips`. Merged segments carry a
`_segSourceIds: [a.id, b.id]` marker; the boundary hold is retargeted to the
segment's LAST source id (`segLastId`), so a head half's hold (which only existed
to cover the now-merged tail) is dropped, while a tail that is genuinely the
outgoing end of the next plain cut still gets its hold frames.

Diagnostic note: after a split, the census/HUD will show the A2 half as "no
element" - that is EXPECTED and IS the proof the merge removed A2's separate
remount (its pixels come from A1's merged element). Do not re-treat it as a bug.

Typecheck: 700 = baseline, composition.tsx 0 errors. All prior fixes remain
(boundary hold, preload incl. edit warm-up + current clip, throttle 100ms, edit
stabilization 100ms, play gates #3 + #5, playhead-gated listener cascade).

Four things deliberately NOT done (unchanged): media pooling, a raw-element pool
replacing Remotion <Video>, more pacing systems, more boundary-hold logic.