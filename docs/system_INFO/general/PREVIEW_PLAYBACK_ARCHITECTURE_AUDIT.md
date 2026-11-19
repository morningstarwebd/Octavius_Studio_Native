# Preview Playback & Rendering — Architecture Audit

> Audit of the video-editor preview system. Architecture/lifecycle explanation only (no fixes applied).

---

## Part 1 — Playback clock & timing authority

**Two render paths** (selected by `renderer-selector.ts:31` `selectRenderer`):
- **Live path** — Remotion `<Player>` tree, *always mounted at full opacity* (`player.tsx:1707-1714`).
- **Cached path** — a separate baked-blob `<video>` overlay painted *on top* when a segment cache is green (`player.tsx:1736-1827`, `rendererPath` `player.tsx:601-609`).

| Stage | Source of truth | Timing authority | State owner | Rendering owner |
|---|---|---|---|---|
| Play intent | `ui.isPlaying` (`engine-core.ts:1995`) | engine store | engine store | — |
| Live advance | `livePlayerRef.current.play()` (`player.tsx:727-738`) | Remotion frame loop / `<video>` | DOM media | Remotion `<Player>` |
| Cached advance | cached `<video>.play()` (`player.tsx:1367`) | browser media element | DOM media | cached `<video>` |
| Live playhead value | `getLivePlayheadMs()` = decoded `<video>.currentTime` (`media-playhead.ts:27-68`) | **decoded media clock** | `livePlayheadRef`+store (`live-playhead.ts:43`) | — |
| Cached playhead value | rVFC on cached `<video>` (`use-cached-playhead-advance.ts:260-301`) | **presented media frame** | `livePlayheadRef`+store | — |
| Engine store playhead | external writers only (`engine-core.ts:1985`) | *follows* media/rVFC | `engineStore.ui.playheadTime` | — |
| Render frame (live) | `useCurrentFrame()` (`composition.tsx:122-126`) | **Remotion frame clock** | Remotion | Remotion `<Player>` |

Key facts:
1. **What advances playback:** the `ui.isPlaying` flag triggers `play()` on the media (Remotion or cached `<video>`). The engine store has **no internal clock** — `SET_PLAYHEAD` is a passive reducer (`engine-core.ts:1985-1999`).
2. **What advances the playhead:** the **real decoded `<video>.currentTime`** (live: `media-playhead.ts` "Option 1 media authority"; cached: rVFC). Remotion's `useCurrentFrame()` is the *render* frame authority, which is **ahead** of the (throttled ~100ms) engine store playhead (`player.tsx:127`, `live-playhead.ts:24-38`). `use-media-pacing` reads the lagging store playhead (`use-media-pacing.ts:179`).
3. **What advances `<video>.currentTime`:** the browser media element (cached) or Remotion's `<Video>` controller (live) (`video.tsx:846-855`).
4. **Combination with hierarchy:** media clock = timing authority for *position*; Remotion = render authority for *frames*; engine store = follower; rAF = glue only (`playhead-context.tsx:90-141`, `player.tsx:769-816`).
5. **Sync:** `getLivePlayheadMs()` maps `display.from + (currentTime*1000 - trim.from)` (`media-playhead.ts:63-67`) so the playhead follows the *real* decoded media.
6. **Missed frame:** no recovery action — next render derives `timeMs` from new `remotionFrame` (`composition.tsx:126`); detected via `FRAME SKIP` (`composition.tsx:779-786`) and `LivePlayheadProvider` skip counter (`playhead-context.tsx:148-180`).
7. **Decode slower than playback (live, mid-clip):** media-authority design means the playhead *stalls with the media* (`media-playhead.ts:14-22`). At a cut, the seam-hold pauses Remotion (`use-media-pacing.ts:374`) until incoming `readyState>=2 && !seeking`, bounded by `MAX_HOLD_MS=750` fail-open (`use-media-pacing.ts:298-300`).
8. **Render slower than playback:** Remotion re-renders on its own clock; redundant React re-render is gated off during playback (`playhead-context.tsx:138`) — frames are simply dropped.
9. **Browser drops frames:** tracked via `requestVideoFrameCallback` + `getVideoPlaybackQuality()` (`player.tsx:1100-1113`, `1153-1157`); flagged `frozen` when `playheadAdvanced && !presentedAdvanced` (`player.tsx:1170-1171`) → `[Cut:FRAME-PRESENTATION-SNAPSHOT]`. Diagnostic only.
10. **Skip compensation:** **no motion interpolation anywhere.** Skipped frames are compensated by **jumping to the newest frame** (Remotion/media-clock driven). `Hold` happens *only* at deliberate seam/boundary/cached-handoff holds (`video.tsx:670-701`, `use-cached-playhead-advance.ts:129-154`, `player.tsx:1295-1309`).

---

## Part 2 — Continuous playback (single clip, no cut)

For a single continuous clip the **WebGL transition compositor is NOT mounted** — it only mounts inside a transition overlap (`composition.tsx:1473`, `webgl-transition-compositor.tsx:238`). The off-DOM preload proxy is also irrelevant (it only exists for incoming clips near a boundary, `incoming-preload.ts:126`, `display:none` `:49`).

Three pixel paths, all browser-painted:

- **LIVE (no GPU effects):** `details.src` decode → `<video>` (`RemotionVideo`, `video.tsx:850`) → browser paint. **Owner = the live `<video>` element.** Pushed/event-driven; nothing pulls frame-by-frame.
- **LIVE-GPU (clip has GPU effects, `video.tsx:806`):** `RemotionVideo` `<video>` is covered by a `<canvas data-scope-source="gpu">`. Each rAF: `container.querySelector("video")` (`gpu-video-wrapper.tsx:3230`) → `gl.texImage2D(video)` upload (`gpu-video-wrapper.tsx:3249`) → shader → `drawArrays` (`gpu-video-wrapper.tsx:3596`). **Owner = the GPU canvas** (`preserveDrawingBuffer:true`, `gpu-video-wrapper.tsx:3129`). **Pulled via rAF.**
- **CACHED (baked segment):** separate `<video>` overlay on top (`player.tsx:1749-1818`). **Owner = cached `<video>` overlay.** Pushed by browser; player only nudges `currentTime` when drift > 1 frame (`CachedPlaybackDriver` `player.tsx:211-247`).

Per-frame answers:
- **Pixels from:** browser decode (`video.tsx:850`) / GPU canvas (`gpu-video-wrapper.tsx:3249`) / baked blob (`player.tsx:1746`).
- **Pull or push:** LIVE & CACHED = push (browser paint); LIVE-GPU = pull (rAF re-reads `<video>`).
- **Stale frames survive where:** GPU canvas holds last graded frame ≤ **one rAF** (`preserveDrawingBuffer`, `gpu-video-wrapper.tsx:3129/3645`); and only at *clip ends* the `<video>` is pinned to its last decoded frame (`video.tsx:676-701`); and only at *cached→live handoff* the cached overlay is held up to ~350ms (`player.tsx:1295-1309`, `1583-1590`).
- **Frames can be skipped:** yes (browser decode drop). Recovery = **jump to the newest frame** for the current `currentTime`. **No repeat, no interpolate, no hold** in the live/GPU path.
- **Visible-pixel owner at any instant:** LIVE `<video>`; LIVE-GPU canvas; CACHED cached `<video>` (live tree underneath). Preload proxy never visible; compositor absent.

**Critical for the non-cut question:** during *true* continuous playback (no cut, no cached handoff), the only persistent-stale mechanism is the GPU canvas — at most **one frame** (`preserveDrawingBuffer`). A dropped frame during ordinary playback therefore simply disappears and the next presented frame **jumps to the newest**; the system does **not** repeat the previous frame, does **not** reuse a cached texture, and does **not** leave stale pixels on screen beyond ~1 rAF in GPU mode.

---

## Part 3 — Cut playback (Clip A 0–1846ms → Clip B 1846–9000ms)

Plain cut (no transition): the WebGL compositor does **not** mount (`activeWebGLTransitions` only for `REGISTERED_TRANSITION_KINDS`, `composition.tsx:1232-1281`). Cached-frame handoff does **not** participate (only cached↔live segment swaps, `player.tsx:1551-1597`; `heldEntryRef` is null at a plain live cut, `player.tsx:861-862`).

- **Outgoing A selected active** via `filter-active-clips.ts:79-135` (`display.from - 0.5 <= t < display.to + holdExtend + 0.5`). A is flagged in `boundaryHoldClipIds` as the outgoing end of a same-track plain cut (`composition.tsx:382-400`, `BOUNDARY_HOLD_FRAMES=6` → ~200ms).
- **Incoming B selected active** at `t ≥ B.from - ε`; A stays active to `2046ms` via `holdExtend`.
- **Real B `<video>` mounts at the cut frame** (`base-sequence.tsx:94-110`, `key={item.id}`). **A does NOT unmount at the cut** — its `<Sequence>` is extended by `boundaryHoldFrames` (`base-sequence.tsx:48`) and stays mounted until render ≈2046ms.
- **Proxy participates** ~1s before cut, off-DOM, warm, only as the `proxyReady` signal (`incoming-preload.ts:34-73`, released 1500ms after cut).
- **Seam-hold (use-media-pacing):** PRE-SEAM (`playhead<cutFrom`) release = `proxyReady` only (`use-media-pacing.ts:346-348`) → normally **no hold** (proxy warm). POST-SEAM = `realReady || proxyReady` → still **no hold** while proxy warm. It engages mainly on replay/cold-mount/proxy-absent (pauses Remotion, `use-media-pacing.ts:374`, releases on `realReady`/`proxyReady`/failOpen 750ms).
- **video.tsx pins A to its last source frame** during the hold (`video.tsx:670-701`, guard `if (el.readyState >= 1)` at `:682`).

**Frame-by-frame (fps 30, cut frame ≈55):**

| Frame | Active clips | A `<video>` | B `<video>` | Z-order | Painted |
|---|---|---|---|---|---|
| cut-2 (~1780) | A | painting | not mounted; proxy warm | A | A normal |
| cut-1 (~1813) | A | painting | not mounted; proxy warm | A | A normal |
| cut (~1846) | A+B | mounted, pinned last frame (`video.tsx:687`) | just mounted, `seeking`, `rs≈1-2`, `vw` maybe 0 | **A on top** (`z+50`, `composition.tsx:1572`) | **A's last frame** covers B |
| cut+1 (~1879) | A+B | pinned last frame, on top | decoding behind A | A on top | A's last frame |
| cut+2 (~1913) | A+B | pinned, on top | decoded, behind A | A on top | A's last frame |
| … | … | … | … | … | … |
| **cut+6 (~2046)** | **B only** | **A unmounts** (`video.tsx:707-714`) | revealed — but B's `currentTime` is already **~200ms into B** | B | **B mid-clip** |

**The structural consequence:** A is held on top for a *fixed* 200ms regardless of when B is actually ready. When A unmounts at `cut+200ms`, the Remotion playhead is already 200ms into B, so **B's first ~6 frames are skipped on reveal** → that is the dominant "frame jump" (symptom 3) and A's held last frame is the "previous-frame" cover (symptom 1). The seam-hold only freezes the playhead if it engages (cold proxy); with a warm proxy it does **not** freeze, and the playhead advances continuously while A covers.

---

## Part 4 — Rendering ownership & where pixels go wrong

| System | Owns pixels when | Stale/leak/early/overlap location |
|---|---|---|
| Live `<video>` | plain live clip | browser-native; drops → jump to newest |
| GPU canvas | clip w/ GPU effects | `preserveDrawingBuffer` holds last grade ≤1 rAF (`gpu-video-wrapper.tsx:3129`); cleanup doesn't clear buffer (`gpu-video-wrapper.tsx:3674-3678`) |
| Cached `<video>` overlay | baked segment active | held on top up to 350ms at handoff (`player.tsx:1295-1309`) |
| Boundary pin | outgoing clip at cut | `<video>` pinned to last frame (`video.tsx:670-701`) |
| WebGL texture | transition only | `texA/texB` swap (`webgl-transition-compositor.tsx:1756-1877`), absent for plain cut |
| Preload proxy | never | off-DOM `display:none` (`incoming-preload.ts:49`) |

- **Previous frame leaks:** GPU canvas final grade until unmount (`gpu-video-wrapper.tsx:3674`); `video.tsx:654-655` extends `<video>` end so last frame covers the gap.
- **Future frame appears early:** GPU rAF re-reads `<video>` with no seam gate (`gpu-video-wrapper.tsx:3230-3249`) — a seek shows the future frame instantly (browser-native).
- **Two frames overlap:** live tree (opacity 1, `player.tsx:1711`) **and** cached overlay (opacity 1, `player.tsx:1814`) both paint during `holdCachedFrame`; also `<video>` + canvas coexist in GPU mode.

---

## Part 5 — Symptom → location map

**Cut-time (seam/boundary/merge) class**

1. **Previous-frame flash** — `composition.tsx:1570-1572` (A `z+50` for 200ms), `video.tsx:670-701` (pin), `filter-active-clips.ts:93-94`+`composition.tsx:402` (A active 200ms past end). *High.*
2. **Next-frame flash** — `composition.tsx:1570` A **not** in `boundaryHoldClipIds` (different track / gap>1.5 frames / A is a merge 2nd-half) → no z-bump → B paints over (`composition.tsx:393`, `1529-1534`). *High.* Also `video.tsx:682` guard skip if A drops to `rs=0`. *Medium.*
3. **Frame jump** — `composition.tsx:402` fixed 200ms hold + `composition.tsx:1571-1572`; B revealed at `cut+200ms` already 200ms in → first ~6 frames skipped. *High.*
4. **Brief overlap** — `composition.tsx:1571-1572` z-math vs `trackOrderMap` (`composition.tsx:1117-1132`); if B on a higher track, B z exceeds A z+50. *High for cross-track cuts.*
5. **Non-cut overlap** — `boundaryHoldClipIds` only excludes *registered* transitions (`composition.tsx:372-380`); non-registered transition leaves A+B both active; or adjacent same-track clips that *fail* to merge (`composition.tsx:1645-1702`) stay both mounted. *Structural.*

**Normal-playback (no seam) class**

6. **Random one-frame glitch** — cut-time: `composition.tsx:538` `emptyWindow` (B mounted but `rs<2`/`vw=0` and A's pin fails/past 2046) → black frame; `use-media-pacing.ts:346-348` post-seam `proxyReady` release into cold real element. Normal: `composition.tsx:779-786`/`:910-987` decode hiccup during steady playback.
7. **Frame skips during normal playback** — `composition.tsx:779-786` `FRAME SKIP` (`|frameDelta|>1.5`), `MEDIA MONITOR` `frozen` (`composition.tsx:954-984`); browser drop → jump to newest. *High. Not cut logic.*
8. **Perfect then glitchy (loop degradation)** — `player.tsx:1112-1133` rVFC chain keeps firing on the old incoming `<video>` after `nearCut` flips false (`rvfcActive 0→55→108`); `get-clip-source.ts:36-68` `_vidMountedAt` **never pruned** across loops (identity grows each loop = the "Issue 2" leak); `mediaMaxLag`/`playbackSyncMax` widen per loop. *High.*

---

## Two-class distinction (summary)

- **Cut-time class:** decode-readiness race at the seam — `use-media-pacing.ts:346-348` POST-SEAM release = `realReady || proxyReady`, so a warm proxy releases the cut while the real `.video` is at `readyState:0 / videoWidth:0` (`[Cut:FRAME-WINDOW]` offset +1: `incomingCurrentTimeMs:null`). The `[Cut:ROOT-CAUSE-SNAPSHOT]` shows `realReadyState:0, videoWidth:0, sourcesReady:false` at the cut. The fixed 200ms `boundaryHoldFrames` (`composition.tsx:402`) then skips B's first ~6 frames on reveal (frame jump), with A's pinned last frame as the previous-frame cover. This matches `mergedInternalBoundary:false` (a genuine seam, not a merge seam).
- **Normal-playback class:** the *only* persistent-stale mechanism during true continuous playback is the GPU canvas (`preserveDrawingBuffer`, ≤1 frame) and the cached-handoff hold (≤350ms). Dropped frames otherwise **jump to the newest** (no hold, no cached-texture reuse, no multi-frame stale). A *genuinely persistent* non-cut glitch most plausibly comes from the **loop-degradation path** — the rVFC chain (`player.tsx:1112-1133`) and the un-pruned `_vidMountedAt` registry (`get-clip-source.ts:36-68`) — a separate bug class from the seam decode race.

No files were modified during this audit.
