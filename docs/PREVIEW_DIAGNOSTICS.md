# Preview Diagnostics — Operator Manual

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

## 3. Line catalog (exact shapes)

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
[PV] transport playing seq=42 playhead=2500ms (stream owns pixels, scrub idle)
[PV] transport intent=seek timeMs=3000 rev=<build> installed=true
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
lost — check the Rust side for `req=`. Drag intermediates render at the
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
not by absence in the log.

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
[DECODE] attempt=1/3 path=... target_ms=9076.60 frame_too_small: 0 bytes (expected 307200)
[DECODE] path=... target_ms=9076.60 near_end=true — all 3 attempts failed, hold-last-frame step 1/6 at 9043.27
[DECODE] path=... hold-last-frame step 1 at 9043.27ms SUCCEEDED — holding last frame
[DECODE] path=... target_ms=9076.60 output-seek fallback failed: status=... bytes=0 (expected 307200)
[DECODE] path=... target_ms=9076.60 (duration=9.11s) — all decode strategies failed, failing the frame (no gray fallback)
[DECODE] frame=73 clip=<id> synthetic fallback pixels rejected src=... local_time_ms=9076.60
video.decode-output-seek            ← debug: recovered via the input-seek-free rung
video.decode-last-frame             ← debug: held an earlier real frame (requested + held timestamps logged)
video.stream-read-timeout           ← warn: without an in-tolerance frame (5s normally, 800ms in the source-boundary dead-zone)
video.stream-dead-zone-short-timeout ← debug: wait episode bounded to 800ms near the container end
```

A failed decode is now an **error on every path** (`Ok(gray)` was retired):
the still path reports `fetch FAILED`, playback keeps the last valid frame,
export fails loudly instead of baking in black. `frame_too_small` on all three
seeks means the source has nothing decodable there — usually a nominal
duration past the real last frame, or a container whose demuxer drops the
video stream on input seeks (the output-seek rung recovers that case).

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
[NATIVE-PREVIEW][TRANSPORT] play playhead=2450.00ms seq=42 gen=90
[NATIVE-PREVIEW][TRANSPORT] pause playhead=2510.00ms seq=43 gen=91
[NATIVE-PREVIEW][TRANSPORT] seek requested=3000ms landed=3000ms playing=false gen=89
[NATIVE-PREVIEW][TRANSPORT] step dir=1 landed=3033.3ms gen=90
```

`requested` vs `landed` proves playhead sync (clamping is visible, not
silent). Compare `landed` with the UI `transport … playhead=` line — they
must agree. Every play/pause/seek/step prints exactly one line: a pressed
button with no matching line means the command never reached Rust (check
the UI `transport intent=` line and any dispatch error).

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
[NATIVE-PREVIEW][RENDER] no snapshot available (monitor keeps last frame)
[NATIVE-PREVIEW][RENDER] live decode holding (monitor keeps last frame)
```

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
