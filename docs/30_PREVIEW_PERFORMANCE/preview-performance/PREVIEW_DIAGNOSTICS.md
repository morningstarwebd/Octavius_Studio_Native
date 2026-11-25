# Preview Diagnostics — Operator Manual

## 0. Verification addendum — 2026-11-09 (audio engine re-audit)

This operator manual logs the paused-preview chain it was written for. Audio-relevant record as of 2026-11-09:
- The `[PV] audio play issued … ms after intent (buffer load)` line (§1/§3) measures the **legacy render-once `CpalSink` buffer load**, not the native `AudioSession` path. The two recorded occurrences in this repo are **710 ms** (this file, 2026-10) and **8328 ms** (`docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` N27), both from the same 18.22 s fixture, **hardware unrecorded**. No newer measurement exists.
- All measurements in this manual are dated log captures (2026-10-15 era), not current baselines; the video raster numbers (e.g. CPU p95 44.1 ms vs the 33.3 ms budget) were measured on unrecorded hardware and were not re-verified on 2026-11-09.
- Live meter visibility no longer costs a React render: meters write styles imperatively under rAF (`decibel-meter.tsx`), and the analysis drawer taps the native session at **20 Hz** (`TAP_INTERVAL_MS=50`). There is no `octavius://meter*` event — meters poll.
- Underruns on the native session path are zero-filled and counted (`StreamStats.underruns`) but are **never logged or surfaced in this operator manual**, so audio silences will currently present as "plays, just silent" with no console line.

How to watch the paused-preview chain end to end while manually testing, and
how to read the logs to decide what is broken. No guessing: every symptom
below maps to a concrete log sequence.

## 1. Where the two log streams live

| Side | Where to look | Marker | Default visibility |
|---|---|---|---|
| UI (slider, dispatch, scheduler, panels) | Webview devtools console | `[PV]` | ON in the shell |
| Rust (dispatch, render stages, eval, audio) | Terminal running the desktop app | `[NATIVE-PREVIEW]` | ON (`info` fallback; see §2) |

Correlate both sides with **`req=<n>`**: the UI scrubber numbers every frame
request (`nextPreviewRequestId`), sends it as `reqId` with
`octavius_render_frame`, and Rust echoes it in every line for that frame.

## 2. Enabling / muting

**Terminal (Rust).** Default filter is `info,native_preview=info`
(`apps/desktop/src-tauri/src/lib.rs` `run()`), so all lines below print with
no setup. Deep dives:

```powershell
$env:RUST_LOG = "native_preview=debug"   # per-effect timings, eval routing, audio rack
# Run the existing Tauri/desktop development command for this repository.
```

**Devtools console (UI).** `[PV]` lines print by default in the shell. Mute:

```js
globalThis.__OCTAVIUS_NATIVE_DIAG__ = false;   // this session
localStorage["octavius:native-diag"] = "0";    // persisted
```

`[PV]` errors always print, mute or not.

## 4. Phase-2 (2026-10-14) cancellable decode + raster cap + audio cooldown

### New log lines

- `[NATIVE-PREVIEW] ffmpeg.cancelled op=decode path=...` — a newer generation cut the child short (no 15 s park).
- `[NATIVE-PREVIEW] video.stream-cancelled` implied by `preview_cancel_error()` propagation upstream where the cancel sentinel arrives instead of bytes.
- `[NATIVE-PREVIEW] live raster scale now uses need.clamp(0.25,0.5)` for monitors below Half scale.
- `[NATIVE-AUDIO] load failed, cooldown engaged <err>` — failed mix followed by a 2 s cooldown prevents back-to-back 18 s re-mixes.
- Concurrency guard: two simultaneous `play()` calls now share one `octavius_audio_load`; only one mix runs.

### Tests
- `cargo test -p ner-decoder --lib`: 30/30.
- `cargo test -p ner-decoder --test streaming_test`: 19/19.
- `apps/editor-ui` test runner: 3157/3157.

**UI — edit path** (`effect-controls-panel.tsx`, `dispatch-facade.ts`):

```
[PV] adjust clip=<id> brightness=140 kind=brightness.brightness fx=2 (was 1)
[PV] fx-param clip=<id> kind=contrast id=<fxid> radius=8
[PV] fx-remove clip=<id> kind=blur id=<fxid> remaining=1
[PV] dispatch UPDATE_CLIP native=applied
[PV] dispatch APPLY_TRANSITION DECLINED by Rust (reconciling from authoritative truth)   ← warn, then auto-reconcile
[PV] reconcile declined APPLY_TRANSITION: re-reading authoritative project
```

If `adjust`/`fx-param` prints but no `dispatch … applied` follows, the edit
never reached Rust. If `DECLINED` prints, the facade reports it AND
re-reads Rust truth (full hydrate under native authority, preview-only
refresh otherwise) and re-renders — a decline publishes no
`project-changed`, so without this the mirror would diverge forever.
One slider drag = one undo entry on both stacks (gesture batch opens on
slider pointer-down, records on commit; the panel closes it on unmount).

**UI — scheduler** (`native-preview-scrub.ts`, `native-preview-revision.ts`,
`native-preview-driver.ts`):

```
[PV] revision [clips] rev=119 → interactive refresh (leading edge)
[PV] revision [clips] rev=120 → interactive refresh (burst)
[PV] revision [clips] reset final refresh in 120ms
[PV] revision-throttle skipped 37 intermediate/duplicate revision(s) in the last second (throttle window)
[PV] revision debounce fired → final full-quality refresh (rev=121)
[PV] revision debounce skipped (rev=121 already rendered)
[PV] req=12 rev=<build> reason=drag request t=2450ms
[PV] reason=drag coalesced t=2480ms (dropped intermediate t=2450ms)
[PV] reason=drag cancel-in-flight fired for t=2480ms      ← seeks only; revisions never print this
[PV] reason=revision dedup-skipped t=2450ms rev=121 (already rendered while idle)
[PV] req=12 reason=drag superseded (newer request won)
[PV] req=12 reason=drag stale-dropped (epoch 8→9) age=210ms
[PV] req=12 reason=drag FAILED age=340ms <error>          ← always followed by onRequestFailed → retry scheduler
[PV] failure-retry armed for reason=drag (fires in 250ms if idle)
[PV] failure-retry firing (reason=drag)
[PV] req=13 reason=drag done age=340ms projrev=121 640x360 skipped=0 PUBLISHED
[PV] req=13 reason=drag done age=340ms projrev=121 640x360 skipped=0 suppressed (playing took over)
[PV] ipc render_frame timeMs=2450 0x0 req=13 reason=drag
[PV] transport paused seq=41 playhead=2450ms → on-demand request
[PV] transport paused seq=41 dedup-skipped (already requested for this transition)
[PV] transport playing seq=42 playhead=2500ms (stream owns pixels, scrub idle)
[PV] transport intent=seek timeMs=3000 rev=<build> installed=true
[PV] audio pause issued (cancels any play waiting on a buffer load)
[PV] audio play dropped (stale: pause/stop landed during buffer load)
[PV] audio play issued 710ms after intent (buffer load)
```

Scheduling policy: the first edit of a burst renders immediately (leading
edge, never cancelling in-flight work); rapid follow-ups render at most
every 40 ms and only for newer revisions; the trailing timer renders the
final state unless its revision already rendered. Identical
(playhead, revision, output size) requests while idle are dedup-skipped.
Read `age=` as UI-to-pixels latency and `projrev=` as the project revision
the delivered pixels were rendered from — compare it with the overlay's
decoded revision (the `<img>` reports `frame.revision` on load) to prove
which slider value actually reached the screen, not just that the renderer
ran. `stale-dropped`/`superseded` during a
drag are normal (latest wins); a final `done … PUBLISHED` must always follow
the last slider value. If the last value has no `done` line, the request was
lost — check the Rust side for `req=`. A pause lands twice (the command
response, then the clock's own final tick with the same sequence): the second
is `dedup-skipped`, so one pause renders exactly one still — a pause followed
by `superseded` + a second `request` for the same position is the old
double-render signature, fixed. Resume keeps the last frame (no clear):
the first live publication replaces it, so a slow stream start shows the
paused frame, never black. A UI `play` intent defers behind the native audio
buffer render; a `pause`/`stop` during that window arms the stale-play guard:
the late play is `dropped` and the sink never re-arms — audio over a paused
timeline with no `audio play dropped` line means the play arrived by another
route (check the Rust `[AUDIO] play received` line and its
`transport_playing=`). Drag intermediates render at the
display need down to a 0.25 floor (a 224×399 monitor renders 224×399, not
288×512); the trailing revision refresh restores Full. A `FAILED` line arms one retry (250 ms,
same-playhead reasons only, idle-only, 5 s cooldown so permanent failures
cannot loop); seeks/transports never retry a potentially stale position.

**UI — transitions** (`transition-panel.tsx`, `adopted-transition-panel.tsx`):

```
[PV] transition-apply kind=wipe target=<clip> type=video track=<t> place=auto (active=<id>:audio playhead=<id>:video)
[PV] transition-stored kind=wipe out=<a> in=<b> placement=BETWEEN dur=500ms
[PV] transition-rejected kind=wipe out=<a> in=<b> reason=reducer-declined (handles/overlap/visual-target?)
[PV] adopted-apply donor=linear_wipe host=wipe status=partial target=<clip> type=video ...
[PV] adopted-stored donor=... / adopted-rejected donor=... (same shape)
```

`target=… type=audio` must never appear: the guard picks the playhead video
clip instead, or prints nothing and waits for "Select a video clip".

Durations below 0.5 ms are rejected by the reducer like zero (float dust —
a 0.004 ms "transition" would otherwise format as `duration_ms=0.00` on a
zero-width Shortened window). A stored zero/dust transition is skipped
natively with `[NATIVE-PREVIEW][TRANSITION] … SKIPPED duration_ms=<exact>`:
delete it and re-create with a real duration; the reducer will no longer
store one.

The representative `[TRANSITION]` eval line carries
`left_handle=… right_handle=… eff_handles=(a,b)` plus `rw=(start..end
rw_dur=… rw_status=…)`. Read them together: `eff_handles` is the UNCAPPED
per-side source availability (a zero raw handle falls back to the outgoing
clip's full display duration — e.g. `(9109.10,9109.10)` for a 9109 ms clip),
and `rw_dur=min(requested, a, b)` is the usable window. `eff_handles=
(9109.10,9109.10)` with `rw_dur=500` and `rw_status=Renderable` is the
correct butt-joined shape, not a failure. The line prints only for sampled
frames (`frame_idx == 0 || frame_idx % 68 == 0`), so a missing midpoint line
proves nothing — verify the blend by scrubbing through the window on screen,
not by absence in the log. Frames strictly INSIDE the blend
(`0 < progress < 1`) additionally log unconditionally (~15 frames × 3 lines
per 500 ms pass): the main line plus the outgoing/incoming opacity lines give
IDs, progress, and blend weights at start, midpoint, and end.

**Rust — dispatch** (`lib.rs` `octavius_dispatch`, `dispatch_content`):

```
[NATIVE-PREVIEW][DISPATCH] UPDATE_CLIP via=dispatch applied rev=118->119 changed=["clips"]
[NATIVE-PREVIEW][DISPATCH] APPLY_TRANSITION via=dispatch DECLINED rev=119 changed=["transitions"]
```

`DECLINED` (warn) is the "UI accepted 140 but native said no" proof. Match
the command type against the UI `dispatch …` line.

**Rust — render** (`lib.rs` `render_frame_png`):

```
[NATIVE-PREVIEW][RENDER] req=13 reason=drag request t=2450ms out=640x360 gen=88 rev=119 qbase=half
[NATIVE-PREVIEW][RENDER] req=13 reason=drag superseded pre-render (generation moved during snapshot build)
[NATIVE-PREVIEW][RENDER] req=13 reason=drag superseded mid-render (cancel flag observed)
[NATIVE-PREVIEW][RENDER] req=13 reason=drag superseded post-render (generation moved during raster)
[NATIVE-PREVIEW][RENDER] req=13 reason=drag render FAILED: [CPU] Unsupported effect 'compressor'. Preflight bug.
[NATIVE-PREVIEW][RENDER] req=13 reason=drag fetch FAILED: clip=c1 src=file:///a.mp4 t=2500.00ms DecodeError
[NATIVE-PREVIEW][RENDER] req=13 reason=drag done frame=#73 total=212.4ms snap=3.1 eval=12.0 decode=140.2 fx=40.5 comp=8.1 grade=0.0 scale=2.4 png=6.1 raster=360x640 out=224x399 png=281KB skipped=0 [] fetchstat=[file:///a.mp4:calls=2 hits=1 covered=1 respawns=0 timeouts=0 fallbacks=0 spawn=0ms kill=0ms wait=0ms max=71ms] path=.sync
```

Cache key: `req` request ID, `t` timeline ms, `out` **delivered** size (=
preview viewport, not the canvas), `raster` the internal raster the renderer
actually used (preview quality × canvas — NOT always the canvas size),
`qbase` the quality tier the request mapped to (`half` for throttled slider
intermediates, `full` for the trailing full-quality refresh — `rust/half` on
systems with a GPU fast path), `path` where the pixels were produced
(`.sync` = CPU software rasterizer for animations/video,
`.cache` = a cached pre-rasterized frame shortcut,
`.video` / `.async-stream` = the GPU fast path, `null` = no source found and
the lookup fell through), and `frame=` the monotonic frame number through that
path. Cache `null` for a video clip means the cloud/remote frame cache has not
yet been decoded locally — look for the GPU video transport lines before
concluding it does not exist.interleaved

Stage key: `snap` snapshot build, `eval` scene evaluation, `decode` source
fetch, `fx` pixel effects, `comp` compositing, `grade` global grading,
`scale` output resize, `png` encode. The largest stage is the bottleneck —
no profiler needed for the first answer. `raster=` vs `out=` explains "tiny
preview, why slow". `qbase=half` is EXPECTED mid-slider: a full-canvas
interactive render cannot track a drag, so gesture intermediates render at
half raster and the trailing refresh re-renders full quality. When the
monitor is much smaller than the canvas the drag raster follows the display
need below Half (down to the 0.4 floor) — effect + composite cost scale with
raster pixels, then the result is downscaled anyway. `raster=` well
above `out=` with `qbase=full` is the case worth investigating. `clips=e/v/r`
is clip coverage: evaluated / evaluator-visible (audio excluded — kept for
the mixer, never painted) / reached a compositing branch. `v=0 r=0` on a gap
is normal; `v>0 r=0` fires a `BLACK-FRAME` warning (same `req=`) naming the
timeline position and PNG size — correlate with `fetch FAILED` / `[DECODE]`
above for the stage that lost the frame. `skipped=[...]`
names clips that rendered black by name: a non-empty list with no error is the
false-green case. `png=` size × frame
rate bounds the IPC cost. `fetch FAILED:` means a present provider could not
produce the primary frame (clip + source + timestamp included) — the still
fails instead of publishing black, the UI keeps its last frame, and the next
request recovers. A decode that exhausted every ffmpeg strategy now surfaces
here as `fetch FAILED ... DecodeError` instead of a near-black gray frame.
`fetchstat=[...]` attributes THIS request's decode time per
touched source: `calls/hits/covered/respawns/timeouts/fallbacks` separate the
healthy case (hits/covered) from stream respawns (coverage), timeouts
(starvation) and fallbacks (one-shot decode), with `spawn/kill/wait/max` wall
times — read this before blaming GPU effects for a slow frame.

Cache: cancellation is now **two-tier**. A content edit (any slider tick,
`UPDATE_EFFECT`) invalidates the snapshot and wakes workers but does NOT
abort the in-flight still: it renders its immutable snapshot and its result
is discarded at publish time. Only an explicit transition (play/pause/seek,
project replace) bumps the generation and aborts. So a busy drag shows
`superseded (newer request won)` on the UI side ONLY for the final
intermediate — a long run of `cancel-in-flight` or `superseded` lines is
itself a bug to report.

**Rust — decode / providers** (info for failures, `native_preview=debug` for traces):

```
[NATIVE-PREVIEW][BUILD] shell v0.1.0 profile=debug
[DECODE] attempt=1/3 path=... target_ms=9076.60 frame_too_small: 0 bytes (expected 307200)
[DECODE] path=... target_ms=9076.60 near_end=true — all 3 attempts failed, hold-last-frame step 1/6 at 9043.27
[DECODE] path=... hold-last-frame step 1 at 9043.27ms SUCCEEDED — holding last frame
[DECODE] path=... target_ms=9076.60 output-seek fallback failed: status=... bytes=0 (expected 307200)
[DECODE] path=... target_ms=9076.60 (duration=9.11s) — all decode strategies failed, failing the frame (no gray fallback)
[DECODE] frame=73 clip=<id> synthetic fallback pixels rejected src=... local_time_ms=9076.60
video.decode-output-seek            ← debug: recovered via the input-seek-free rung
video.decode-last-frame             ← debug: held an earlier real frame (requested + held timestamps logged)
video.stream-read-timeout           ← warn: without an in-tolerance frame (5s normally, 800ms in the source-boundary dead-zone)
video.stream-stall-no-arrival         ← warn: the child pushed NOTHING for 1.5s (stalled, not slow) — killed early instead of parking the full 5s; the outer timeout still bounds slow-but-moving streams
video.tail-known-dead-skipping-ladder ← debug: request at/above a memorized dead tail stepped back one frame BEFORE the 3-attempt ladder (loop/scrub repeats of a dead tail pay one direct decode, not three guaranteed failures)
video.stream-dead-zone-short-timeout ← debug: wait episode bounded to 800ms near the container end
```

A failed decode is now an **error on every path** (`Ok(gray)` was retired):
the still path reports `fetch FAILED`, playback keeps the last valid frame,
export fails loudly instead of baking in black. `frame_too_small` on all three
seeks means the source has nothing decodable there — usually a nominal
duration past the real last frame, or a container whose demuxer drops the
video stream on input seeks (the output-seek rung recovers that case). A
mid-clip child that goes silent (no frames, no EOF) trips
`video.stream-stall-no-arrival` after 1.5 s without a single push and is
killed + single-frame-fallbacked — it no longer parks the full 5 s. A
hold-last rescue inside the last ~7 frames memorizes the dead tail, so the
next request there skips the ladder (`video.tail-known-dead-skipping-ladder`);
mid-clip transients are never memorized. The `[BUILD]` banner at the top of
every log names the binary (version + debug/release) — never compare debug
timings against release expectations.

**Rust — eval / renderer / audio** (debug, or info for first-seen events):

```
[NATIVE-PREVIEW][EVAL] clip=<id> audio kinds kept for the mixer (not pixels): ["compressor", "pitch-shift"]
[NATIVE-PREVIEW][TRANSITION] transition=<id> kind=wipe SKIPPED (non-visual outgoing clip "a-1")
[NATIVE-PREVIEW][FX] frame=73 clip=<id> kind=contrast took=38.2ms masks=0        ← needs native_preview=debug
[NATIVE-PREVIEW][AUDIO] clip=<id> rack processing kinds=["compressor"]          ← needs native_preview=debug
```

If `compressor` ever appears in a `FAILED: [CPU] Unsupported effect` line,
effect-domain routing regressed. If it appears in `[EVAL] … kept for the
mixer` and the frame still renders, routing works.

**Rust — transport** (`lib.rs`):

```
[NATIVE-PREVIEW][TRANSPORT] play playhead=2450.00ms seq=42 gen=90 audio_active=true audio_playing=true audio_playhead=2450.1ms
[NATIVE-PREVIEW][TRANSPORT] pause playhead=2510.00ms seq=43 gen=91 audio_parked=true
[NATIVE-PREVIEW][AUDIO] play received transport_playing=true audio_playing=true
[NATIVE-PREVIEW][AUDIO] pause received audio_parked=true
[NATIVE-PREVIEW][TRANSPORT] seek origin=rulerClick requested=3000ms landed=3000ms playing=false was_playing=true audio_parked=true gen=89
[NATIVE-PREVIEW][TRANSPORT] step dir=1 landed=3033.3ms gen=90
```

`requested` vs `landed` proves playhead sync (clamping is visible, not
silent). `origin=` names the gesture (`rulerClick`, `rulerDrag`,
`playheadDrag`, `seekBarDrag`, `timelineRuler`, `unknown` for legacy
callers) — a "click stopped playback" report must show `origin=rulerClick`
followed by a `play` line; a pause with no following play, or a second
`seek` after the play, is the stale-seek signature. Compare `landed` with
the UI `transport … playhead=` line — they must agree. Every play/pause/seek/step prints exactly one line: a pressed
button with no matching line means the command never reached Rust (check
the UI `transport intent=` line and any dispatch error). `audio_parked=false`
on a pause line is a warn AND names the layer that lied — the sink did not
park. An `[AUDIO] play received` with `transport_playing=false` is the
stale-play signature (see below): the UI driver should have dropped it, and
the line is the receipt that proves the command arrived anyway.

**UI — transport outcome** (`native-transport-driver.ts`):

```
[PV] transport applied src=command seq=43 playing=false playhead=2510ms
```

The `intent=` line (same module) records what was ASKED; this records what
LANDED. Both must appear for every gesture, and `playing=` here must match
the Rust `play`/`pause` line above. Prints on transitions only (ticks share
a sequence), so steady playback is quiet. "Button says paused, playhead
keeps moving" localizes here: `intent=pause` with no `applied … playing=false`
means the pause never landed (invoke failed, driver not installed); `applied …
playing=false` with a still-moving playhead means the anchor/rAF derivation
kept a stale playing anchor (check the anchor lines, then `octavius_playback_tick`
callers — the UI-driven manual tick must not advance a paused clock).

**Rust — live worker issues** (`lib.rs` render worker; first + every 60th):

```
[NATIVE-PREVIEW][RENDER] live render FAILED: <error> (monitor keeps last frame)
[NATIVE-PREVIEW][RENDER] live fetch FAILED: clip=<id> src=<file> t=100.00ms DecodeError (keeping last frame)
[NATIVE-PREVIEW][RENDER] live BLACK-FRAME evaluated-visible but rendered=0 (published anyway; correlate fetch/[EVAL_DATA] lines)
[NATIVE-PREVIEW][RENDER] live overrun frame=#412 budget=33ms gov=1 total=412.3ms queue=1.5 snap=2.1 eval=9.4 decode=251.0 fx=18.2 trans=121.5 comp=8.1 grade=0.0 readback=3.1 scale=3.1 loop=7.0 raster=720x1280 out=224x399 clips=3/2/2
[NATIVE-PREVIEW][RENDER] no snapshot available (monitor keeps last frame)
[NATIVE-PREVIEW][RENDER] live decode holding (monitor keeps last frame)
```

The `live overrun` line is the playback-cost signal: it prints at info
level only for over-budget iterations (steady frames stay quiet), with the
same stage key as the still `done` line plus `loop=` (iteration wall beyond
the render pass — sample, cache, publish) and `gov=` (governor multiplier).
New spans since the Phase-2 instrumentation: `queue=` (desired-publish →
worker pickup; large queue + small total is scheduler contention, not render
cost), `trans=` (GPU Transition-node span — the overlap's own cost,
separate from `comp=`), and `readback=` (GPU→CPU readback every GPU frame
pays). On the GPU path `decode=` is the Media-node span including provider
wait — a `decode=0.0` with a large total is no longer possible; if you see
one, the timings plumbing regressed.
Compare `raster=` vs `out=` here first: a canvas-sized raster for a tiny
monitor is the first cost to attack. `decode=` near the total means source
fetch (not pixels) dominates — check `fetchstat=` on the still path and the
`[DECODE]` lines before blaming effects. `trans=` near the total inside an
overlap means one media leg starved the transition — check both clips'
fetch lines, not the blend math.

The on-demand still path always failed loudly on unreadable media; the live
worker used to swallow the same failures silently — a stalled decode could
publish black (fetch FAILED) or park the monitor (render FAILED, holds)
while the clock advanced, with no info-level trace. Now the first and every
60th consecutive issue warn, and a ~1 s hold streak infos (then every ~5 s).
Any publication resets the streak. Persistent `live fetch FAILED` with a
`DecodeError`/`SizeMismatch` names the exact clip/src/time to fix or relink;
persistent `live decode holding` names the playhead the decoder is stuck at.

**Stream revision.** The live `octavius://preview-frame` payload now carries
`revision` (the worker's snapshot revision, `0` from older shells). The PNG
fallback heartbeat therefore logs `projrev=<n>` during playback too, and the
overlay decodes it — a frozen playback frame stays attributable to its
project state. The WebView2 shared-buffer path posts raw RGBA with no
metadata channel, so per-frame revision there is still unavailable: when the
shared canvas owns the monitor, expect heartbeats but no per-frame revision
(an explicit gap, not a bug).

## 4. Scenario playbook

For each scenario: do the action, then read the logs top-to-bottom.

1. **Quick-adjust slider (blur/brightness/contrast/saturation).** Drag, then
   release. Expect: `adjust` per tick → `dispatch UPDATE_CLIP applied` per
   tick → `interactive refresh (leading edge)` on the first edit →
   throttled `interactive refresh (burst)` lines (≤ ~25/s) →
   `req=… reason=drag … PUBLISHED` lines → one final `reason=revision … done
   PUBLISHED`. One drag = one undo entry (batch opens on slider
   pointer-down, records on commit). The last `done` age is the
   slider-to-pixels latency.
   Broken: ticks print but no `dispatch applied` (UI-only failure); `dispatch
   applied` but no `req=` (scheduler starvation — look for endless
   `superseded`/`stale-dropped` with no final `done`); `req=` but Rust
   `render FAILED` (renderer failure with the exact stage/kind); `fetch
   FAILED` (unreadable media with clip/src/time — fix or relink the file,
   the next request recovers).
2. **Multiple / adopted effects.** Change one adopted effect's parameter.
   Expect `fx-param kind=<adopted-kind>` → applied → `req=` → Rust `done`
   with `fx=<n>ms`. If `fx=` dominates `total=`, that kernel is the CPU
   cost (run `native_preview=debug` for per-kind `[FX]` timings).
3. **Existing transitions.** Apply at a cut. Expect `transition-apply` with a
   video target → `transition-stored` → scrub to the middle → Rust `done`
   frames. A dissolve with no dedicated output still prints the stored line;
   visual correctness is judged on screen, not in logs.
4. **Adopted transitions (ready/partial only).** Same as 3 with
   `adopted-apply`/`adopted-stored`. `pending-kernel` rows are disabled by
   construction — clicking one must print nothing and change nothing.
5. **Audio effect on a video clip (`compressor`, `pitch-shift`).** Expect UI
   `fx-param` → applied → Rust `[EVAL] … kept for the mixer` (once per kind)
   → `done` with no `FAILED`. Then check sound on export. Any `[CPU]
   Unsupported effect 'compressor'` line = routing regression.
6. **Playhead click / seek / step.** Expect UI `transport intent=seek
   timeMs=` → Rust `[TRANSPORT] seek requested= landed=` (equal unless
   clamped) → `req=… reason=transport … PUBLISHED`. Mismatch between UI
   playhead and `landed` = sync bug; `PUBLISHED` missing = stale/superseded
   handling bug (which boundary is named in the Rust line).
7. **Time remap / reverse / Frame Blend.** Scrub the clip start/middle/end.
   Expect valid `done` frames at all three; no `skipped=[<this clip>]`.
   Reverse start must not seek the exclusive trim end (fixed); a black first
   frame with `skipped` naming the clip = source-time regression. With
   `native_preview=debug`, `[FX]` shows blend cost; a missing neighbour
   never blacks the primary (by construction — report if seen).
8. **CPU vs memory.** Read any `done` line: the largest of
   `decode/fx/comp` is the bottleneck; `raster=` far above `out=` means
   over-rasterization; `png=` KB × request rate is the IPC load. For OS CPU%/RSS
   use Task Manager side by side — the logs attribute *where* time goes, the
   OS shows *how much* machine it costs.
9. **Undo after a drag.** Expect one undo step restoring the pre-drag value,
   followed by `revision … done PUBLISHED` showing the old pixels. (Single
   undo entry per drag is implemented in the UI batching; verify by counting
   undo presses, not logs.)
10. **Export MP4.** Export, then inspect video (effects visible), audio
    (audible, in sync), duration. Logs prove the preview path; only the file
    proves the export path.

## 5. Capturing the overflow backtrace

If `preview render task failed: attempt to multiply with overflow` appears:

```powershell
$env:RUST_BACKTRACE = "full"
# Run the existing Tauri/desktop development command for this repository.
```

Reproduce with the smallest project/action, note the `req=`/`reason=` from
the lines above the panic, and read the backtrace top frames: the function +
line + inputs are the cause. The `request t=` / `out=` / `raster=` values on
the `request` line are the dimension context. Add a regression test with
those inputs before fixing. If it cannot be reproduced, record the exact
project, clip, effects, playhead, and the surrounding log block — do not
claim the fix.

## 6. Proof these lines are real

- Rust: `preview_diag_lines_are_emitted_not_dummy` (`lib.rs` tests) installs
  a capture subscriber, drives the real `render_frame_png`, and asserts the
  `req=`/`reason=`/`request`/`done` bytes exist. Run:
  `cargo test -p octavius-tauri-shell --lib preview_diag` (run from
  `apps/desktop/src-tauri`).
- UI: `tests/preview-diag-contract.test.ts` captures `console`, asserts the
  `[PV]` tag, mute paths, per-request `reqId`/`reason` threading, and that
  default `renderFrame` args stay byte-identical. Run:
  `node --import tsx --test tests/preview-diag-contract.test.ts`.
- Scheduler: `tests/native-preview-revision-contract.test.ts` (leading edge,
  burst cost, same-rev dedup, unknown-rev fallback, failure retry) and
  `tests/native-preview-scrub-contract.test.ts` (coalescing, dedup key incl.
  output size, failure handoff, stale rejection).
- Recovery: `tests/native-gesture-batch-contract.test.ts` (one-drag-one-entry
  + panel wiring pin), `tests/native-authority-hydrate-contract.test.ts`
  (decline reconcile order/failure/mirror-mode),
  `tests/editor-dispatch-facade-contract.test.ts` (reconcile on decline).
- Rust: `preview_diag_lines_are_emitted_not_dummy`,
  `still_fetch_verdict_fails_loudly_only_on_unreadable_media`,
  `still_stall_attribution_reports_only_touched_providers` (`lib.rs` tests);
  `test_failed_primary_fetch_is_recorded_not_silent`,
  `test_missing_provider_is_recorded_as_no_provider`,
  `test_failed_optional_neighbour_leaves_the_primary_untouched` (renderer).
- Static pins: `native-src-and-executed-pass-parity.test.ts` requires every
  native hop to log via `pvLog` behind `isNativeShell()`; the driver
  contract pins the `octavius_render_frame` literals and arg names.

## 7. Phase-3 GPU preview backend (2026-10-15)

The live preview now renders through the existing GPU-capable `RenderPipeline`
(wgpu) instead of stopping at the CPU `TimelineRenderer`. Same
`EvaluationEngine::evaluate` output — the evaluated frame is reused; only the
renderer behind it changed, and only where it pays for itself.

### Backend selection (explicit, per context)

| Context | Construction | Policy |
|---|---|---|
| Live render worker (`render_worker_main`) | `PreviewRenderContext::new_live_preview()` | `OCTAVIUS_PREVIEW_BACKEND` (default **auto**) |
| Paused stills (`paused_preview_context`), one-shot renders, export harnesses, tests | `PreviewRenderContext::new()` | **disabled** — never probes for an adapter |

`OCTAVIUS_PREVIEW_BACKEND` = `cpu` / `off` / `0` forces the CPU path;
`gpu` / `auto` / `1` opts in; unset keeps the context's own default.

Initialization is **lazy and once per context** (first rendered frame), so a
context that renders once never owns a device. Raster-size and font changes
*reseat* the pipeline in place (`set_size` / `set_font_store`) — the wgpu
device is never rebuilt per frame.

### Proof of GPU execution (do not accept less)

1. `[NATIVE-PREVIEW] render backend path=gpu policy=auto gpu_init_us=... gpu_ready=true`
   — emitted once, on the first frame and after every flip
   (`preview_pipeline::render_frame_cancellable`).
2. `path=cpu|gpu` on **every** `[NATIVE-PREVIEW][RENDER] ... done`/`overrun`
   summary line — the backend that produced *that* frame, from
   `RenderPipeline::last_backend()`, which reports `cpu` when the executor
   fell back for the frame. Adapter detection is not evidence; this is.
3. `render.frames.gpu` / `render.frames.cpu` in `octavius_perf_snapshot` —
   session share, so a GPU session that silently degrades shows up without
   reading logs.
4. `[PIPELINE] GPU initialized: <adapter> (<device type>)` from the renderer
   crate identifies the adapter.

Force-off switch: `OCTAVIUS_PREVIEW_BACKEND=cpu` (then line 1 reports
`path=cpu policy=disabled` and no probe happens at all).

### Cancellation / ordering guarantees on the GPU path

- `RenderPipeline::render_frame_cancellable` seats the preview's generation
  flag on the CPU fallback *and* skips the GPU submission when the flag is
  already set; it re-checks after the render and **drops the pixels** — an
  older render can never publish over a newer one after a seek.
- Deep waits (ffmpeg decode inside the executor) stop through the provider
  registry's cancel flag, which the shell already installs per generation.
- Queued wgpu work is not recalled; the boundary check is the cheapest
  available cancellation. CPU fallback is preserved for every failure mode
  (policy, no adapter, per-frame executor error).

### Known gaps (honest list)

- **Stays CPU by design:** the paused-still path. Its fail-loudly fetch verdict
  is fed by the CPU renderer's per-clip `FrameFetchFailure` records, which the
  GPU executor does not produce (it holds last-good media and logs
  `[MEDIA_DECODE] ... fallback=` instead).
- **Black-frame coverage:** on the GPU path `rendered_clips` means "the graph
  executed for these visible clips". Per-layer losses are attributed by the
  `[MEDIA_DECODE]` error lines, not by the `visible > 0 && rendered == 0`
  warning.
- **Additive-dissolve parity:** the render-graph builder reads
  `transition_opacity` but not `EvaluatedClip.additive_blend`, so CPU composites
  the incoming layer additively while the GPU composites source-over. Pixel
  difference is nil over black and grows when something sits beneath the layer.
  `transition_parity_18` reports backend parity as *non-fatal* (`GPU_FATAL=false`).
  Until it is closed, `OCTAVIUS_PREVIEW_BACKEND=cpu` selects the CPU look.
- **Fast path is its own renderer:** frames served by `render_frame_fast`
  report `path=cpu` (they are not the GPU path and not `TimelineRenderer`).

### Measurements

Both harnesses report nearest-rank p50/p95/max with the same definition as
`octavius_perf_snapshot`.

- Release per-stage split over a live fixture (decode / eval / raster →
  media, effects, composite, grading / scale / PNG encode / delivery):
  `cargo test --release -p octavius-tauri-shell --lib measure_ -- --nocapture`
  (from `apps/desktop/src-tauri`). 599 frames @320×240, no effects:
  `fetch(decode) p95=114µs` (cold spawn max 144.5 ms), `eval p95=21µs`,
  `raster p95=23.7 ms` — of which the interleaved diagnosis-on frames are
  ~17.7 ms of timer overhead; the untimed truth frames put composite at
  `p95=5.0 ms`. `encode(png) p95=269µs`, `deliver p95=23µs`,
  `per-frame total mean=16.7 ms`.
- CPU vs GPU preview raster percentiles on an effect-bearing fixture
  (1280×720 canvas, 4 effects, delivered 640×360, `--release`, n=19 steady
  frames, warm-up frame excluded and reported separately):
  `cargo test --release -p octavius-playback --test preview_backend_bench -- --nocapture`
  (from `rust/engine`). Measured 2026-10-15:

  | stage | CPU p50 / p95 | GPU p50 / p95 |
  |---|---|---|
  | eval | 70µs / 127µs | 49µs / 113µs |
  | raster | 40.0 ms / **44.1 ms (OVER 33.3 ms)** | 10.4 ms / **14.6 ms (fits)** |
  | scale | 0.73 ms / 1.55 ms | 0.75 ms / 1.16 ms |
  | total | 41.1 ms / 46.1 ms | 11.3 ms / 15.7 ms |

  Steady-state raster p95 speedup **3.03×**; one-time GPU init 452 ms
  (1.26 s cold) plus a one-off warm-up frame (raster 16.7 ms, total 470 ms
  including shader/PSO compilation). CPU vs GPU last-frame mean absolute
  pixel difference on this fixture: **0.00** (byte-identical).

### Tests added for this phase

- `rust/export/crates/renderer/tests/pipeline_backend_test.rs` —
  `render_frame_cancellable` returns `Ok(None)` for pre-set and mid-session
  supersede flags; `set_size` reseats geometry; forced/auto/required backend
  selection reports the backend honestly.
- `scene.rs` tests — `gpu_policy_disabled_never_attempts_gpu_initialization`,
  `auto_gpu_policy_initializes_once_and_reports_the_backend_that_rendered`,
  `cancelled_request_returns_no_frame_without_touching_the_gpu`,
  `superseded_render_is_dropped_after_a_successful_frame`,
  `backend_changed_reports_only_flips`, `gpu_backend_env_values_map_to_policies`.
- `preview_pipeline` — `stage_summary_reports_the_backend_that_rendered`;
  `preview_diag_lines_are_emitted_not_dummy` now also pins `path=cpu` on the
  still path.
- `evaluation_test.rs` — `test_transition_progress_outside_active_interval_clamps_and_never_stamps`
  (progress clamps to 0 before / 1 after the window; no kind/pair/role stamping
  outside it; opacity stays in `[0,1]`).

## 8. Phase-4 transport / tail / warm / drag fixes (2026-10-15)

### Transport atomicity (P1)

- `transport_seek` / `transport_step_frame` are atomic across both engines:
  a seek that interrupts playback now parks the audio sink in the same op
  that pauses the video clock, mirrors `SetPlaying(false)` into the store,
  and bumps the preview generation. Seek-while-paused moves both cursors
  and arms nothing.
- The seek log line carries `was_playing` + `audio_parked`; a seek that
  was supposed to park the sink but did not logs
  `[TRANSPORT] seek did NOT park the audio sink (still armed)` — the same
  tripwire the pause path already had.

### Source-tail fast path (P2)

- `video.decode-tail-fastpath` (requested/clamped/skipped_rungs): a request
  inside the container's trailing dead zone runs ONE direct seek, then the
  hold-last step-back. Rungs 2-3 and the decode-from-zero last resort are
  skipped there — they decode forward into the same dead tail.
- Known-dead streaming tails skip the spawn+wait episode outright
  (`video.tail-known-dead-skipping-ladder` at step-back, `tail_skips` in
  `DecodeStallSummary`, `tailskips=` in the shell `fetchstat` detail).
  First tail touch still pays one bounded wait + one step-back decode; the
  memo absorbs every repeat.
- One-shot providers answer `stall_summary()` once tail traffic exists
  (`calls` = tail requests, `fallbacks` = tail resolves, rest zero — no
  streaming leg); `None` before that, preserving the no-data contract.
- `preview_ring.publish-stale-generation-dropped`
  (stale_generation/newest_generation): a render superseded between the
  pre-publish check and publish is rejected at the ring — an obsolete
  frame can never overwrite a newer seek/transition frame. Live-loop
  counters: `render-loop.stale-published-dropped` (expected during seeks),
  never the render-error counter.

### Async GPU warm (P3)

- `[GPU] warm start (async project-prepare, off the Play path)` →
  `[GPU] warm done (device_us / precompile_us / published)`: device
  readiness and base-pipeline precompile are timed SEPARATELY. Kicked from
  project new/load/hydrate and preview-enable; no-op when warm or
  `OCTAVIUS_PREVIEW_BACKEND=cpu`. Publication is set-if-empty — concurrent
  kicks cannot mint a second device. Effect/transition shaders still compile
  on first use (need real media graphs); the base composite/output
  pipelines move off the Play path.

### Drag gesture (P4)

- Drag ticks issue rev-less `reason=drag` renders (newest-wins, single in
  flight); the trailing `reason=revision` full refresh defers while a
  gesture is open (`revision debounce deferred (gesture active...)`) and
  fires exactly once after release. One drag = one undo entry on both
  stacks (gesture batch from slider pointer-down to value commit).
