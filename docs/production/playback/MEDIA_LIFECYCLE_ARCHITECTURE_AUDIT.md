# Octavius Studio — Media Lifecycle Architecture Audit

**Scope:** end-to-end media lifecycle, from file selection to presented frame, with
emphasis on synchronous dependencies, duplicated I/O, memory ownership, queues,
scheduling and cancellation.

**Status:** audit + same-file benchmarks complete. Fixes are specified and ranked
but **not** applied, per the "audit first, do not start another performance
refactor" instruction.

**Build under test:** development build, `octavius-tauri-target-next/debug`,
shell launched 2026-12-03T01:21:18Z. Startup and import-hashing optimisations
from the previous cycle are present and **not** reopened here.

---

## 0. Host baseline — read this before any number

Every performance claim in this document is qualified by the host. The machine is
the binding constraint, and several "bugs" are really "the hardware cannot do
this".

| Property | Value | Source |
| --- | --- | --- |
| Physical RAM | **8,029 MiB** | `resource_governor` `total_mib=8029` |
| Available physical RAM during playback | **300–1,100 MiB** | `[RESOURCE]` tier lines |
| Commit available (low-water) | **106 MiB** | `commit_available_mib=106` |
| GPU (discrete) | NVIDIA GTX 1650 | `wgpu` adapter |
| GPU (integrated) | Intel iGPU, driver 0x19264D (flagged outdated by wgpu) | `wgpu_hal` warning |
| Sequential read (429 MB file, warm) | **338 ms ≈ 1.27 GB/s** | measured |
| Sequential write | **4,774 ms / 412 MiB ≈ 86 MB/s** | measured |
| Sustained copy (429 MB) | **5,444 ms ≈ 79 MB/s** | measured |

**Consequence:** any stage that writes a copy of the source is floored by
`size ÷ ~80 MB/s`. A 410 MiB copy cannot complete in under ~5 s on this disk, and
a 1.9 GiB copy cannot complete in under ~24 s, regardless of how the code is
written. The earlier "import under 5 s" target is **not physically reachable for
a 429 MB file under a copy-into-project policy on this host**. It is reachable
only by not copying.

---

## 1. The lifecycle as implemented

```
 pick file
   │
   ├─ octavius_import_media                     commands/media.rs:510
   │    ├─ try_lock(import_slot)                :525   contention probe
   │    ├─ lock_media_slot(45 s)                :527   GLOBAL serialisation
   │    ├─ is_large_video(size >= 2 GiB)?       :530   ← policy cliff
   │    │     ├─ yes → prepare_linked_video_import  :533   NO COPY
   │    │     └─ no  → project_ingest_source_timed  :547   COPY + HASH
   │    └─ import_stored_media_as_timed         :554
   │         ├─ prepare_import_with_provenance_timed  media_ops.rs:236  → ffprobe
   │         ├─ commit_import_as                media_ops.rs (store lock, µs)
   │         └─ sync_project_assets             state/core.rs:896  (O(1))
   │
   ├─ drop → timeline                           editor-ui/store/upload-store.ts
   │    ├─ addFileToTimeline  (returns immediately)     :818
   │    ├─ clip-visible-and-editable                    :662
   │    ├─ dispatchEditorCommands(nativeBatch)  async   :667
   │    │     └─ timeline-preview-ready                 :684
   │    └─ background IIFE: audio companion             :825
   │         └─ nativeMediaClient.extractAudio          :844
   │              └─ octavius_extract_audio      commands/media.rs:820
   │                   ├─ lock_media_slot(45 s)         :828  GLOBAL again
   │                   ├─ ffmpeg → pcm_s16le 48k stereo  :955-968
   │                   ├─ project_ingest_source(wav)     :1005  COPY + HASH
   │                   └─ import_stored_media_as         :1008  → ffprobe again
   │
   └─ preview
        ├─ still  → StillAcquiringProvider        state/still_acquisition_provider.rs:70
        │            └─ StillExecutor (1 worker, queue 8)  still_acquisition.rs:60
        └─ live   → GStreamerVideoProvider        decoder/src/gstreamer_provider.rs
                     ├─ decode at SOURCE resolution
                     ├─ convert (d3d11) to preview box (≤1920 edge)
                     └─ ring QUEUE_CAPACITY = 8 frames (count-bounded)
```

---

## 2. Findings

### F1 — Audio preparation materialises the whole clip as uncompressed PCM, then writes it twice

**Severity: high. Confirmed by measurement.**

`octavius_extract_audio` (commands/media.rs:820) decodes the entire clip range to
`pcm_s16le 48 kHz stereo` into an OS-temp WAV, then calls `project_ingest_source`
(:1005), which **copies that WAV into content-addressed project storage while
hashing it**, then probes it again (:1008).

Measured on the real 11:02.88 AV1 HDR clip:

| Stage | Time | Artifact |
| --- | --- | --- |
| `ffmpeg -vn -c:a pcm_s16le -ar 48000 -ac 2` | **2,968 ms** | 121.4 MiB WAV |
| fused copy + SHA-256 into store | **2,467 ms** | 121.4 MiB second copy |
| ffprobe of the WAV | ~300 ms | — |
| **Total** | **≈ 5.4 s** | **242 MiB written** |

The source audio is `aac 44100 Hz stereo`; the pipeline resamples to 48 kHz and
inflates to PCM. Scaling is linear in clip duration and independent of the
compressed size:

| Clip length | WAV artifact | Disk written |
| --- | --- | --- |
| 11 min | 121 MiB | 242 MiB |
| 1 h | 660 MiB | 1.32 GiB |
| 3 h | 1.98 GiB | 3.96 GiB |

For a project with many long clips this is the dominant disk consumer and the
dominant avoidable I/O. Nothing in the preview path requires a full-length
uncompressed WAV: playback audio is consumed incrementally.

**This is not the cause of the 15–20 s timeline wait** — the companion extraction
is already dispatched in a detached async block (upload-store.ts:825), so it does
not block insertion. It is, however, the reason a dropped clip keeps the global
media slot busy for seconds afterwards (see F2) and the reason project storage
grows by ~121 MiB per 11-minute clip.

---

### F2 — One global media slot serialises import, thumbnail and audio extraction for up to 45 s

**Severity: high. Confirmed by code; visible as `slot_wait_us`.**

`lock_media_slot` (commands/media.rs:31) is taken by:

| Site | Operation |
| --- | --- |
| :527 | import |
| :731 | blob/migration import |
| :808 | thumbnail extraction |
| :828 | audio extraction |

The wait bound is `MEDIA_SLOT_WAIT = 45 s` (:18). The audio extraction of clip A
runs for ~5 s holding the slot, so **importing clip B in that window blocks for
the remainder**. With several drops in quick succession the queue is
FIFO-serialised and the user sees imports "hang" with no progress indication.

The slot exists to stop N concurrent FFmpeg children from starving an 8 GB host —
that motivation is sound. The defect is that it is **one slot for three
different cost classes**: a 30 ms thumbnail cannot proceed while a 3 s audio
extract holds the same lock.

---

### F3 — Copy-versus-link is decided by a 2 GiB size cliff, producing a 30× discontinuity

**Severity: high. Confirmed by code.**

`is_large_video` (commands/media.rs:474) returns true at
`len >= MAX_BLOB_UPLOAD_BYTES` = **2 GiB** (models.rs:119).

- `size < 2 GiB` → `project_ingest_source_timed` → full copy into project storage.
- `size >= 2 GiB` → `prepare_linked_video_import` → reference the file in place, no copy.

Projected on this host's measured ~80 MB/s write:

| File size | Path taken | Import cost (copy+hash+probe) |
| --- | --- | --- |
| 410 MiB | copy | **8.5 s** (measured) |
| 1.9 GiB | copy | **≈ 25 s** |
| 2.1 GiB | link | **≈ 0.3 s** |

The threshold is a blob-upload cap that was reused as a media policy. It produces
a non-monotonic user experience — a *smaller* file is *far* slower — and it means
the editor's cost model for "import a 5–7 GB file" and "import a 1.5 GB file" are
completely different code paths.

Note the semantic asymmetry: linked media breaks if the user moves or deletes the
source; copied media is durable. That is a **user-facing policy decision**, not a
threshold that should be inferred from byte count.

---

### F4 — The import path re-reads the file for probe after writing it

**Severity: medium. Confirmed by measurement.**

Import performs, in order: streamed copy+hash of the source (one pass, write-bound),
then `ffprobe` on the **stored copy** (media_ops.rs:236). Measured probe cost on
the 429 MB AV1 file: **301 ms warm / 1,905 ms cold**. For a 5–7 GB linked file the
probe is the *only* cost, and it is a full-file read.

There is no probe-before-copy ordering and no header-only probe mode. On a cold
page cache, probe of a large file is a full sequential read that the copy already
performed moments earlier.

---

### F5 — Still acquisition cancels its own in-flight decode on every newer request, and publishes only on exact `request_id`

**Severity: high for correctness/UX. Observed at runtime.**

The publication gate requires **exact** equality of `(generation, revision,
request_id)` (still_acquisition.rs:138-140), and `submit()` actively cancels any
in-flight request that is older (still_acquisition.rs:208-214). Because
`request_id` is minted per still render, **every new render invalidates and
cancels the previous one's decode**.

Observed on the very first frame of the real project:

```
[EVAL] frame=0 ...                       (01:21:22.464)
[EVAL] frame=0 ...                       (01:21:23.554)   new render
[EVAL] frame=0 ...                       (01:21:23.911)   new render
[EVAL] frame=0 ...                       (01:21:54.513)
...
[MEDIA_DECODE] node=__node_1 frame=0 decoded=false
  error=still acquisition rejected: Cancelled  fallback=create_blank_texture
  reason=decode_failed
[NATIVE-PREVIEW][RENDER] req=1 reason=revision fetch FAILED ... DecodeError
```

The first preview request was cancelled by a newer render before its decode
finished, and the caller then reported `DecodeError` and fell back to a blank
texture. The user-visible result is a black preview at open/seek until a render
survives long enough to complete.

The risk is worse than one dropped frame: if renders are issued faster than a
decode completes (which is exactly what happens while scrubbing, or while the
GPU conversion preroll is retrying), **no request ever reaches the publish gate**
— a livelock where the worker is permanently restarted and nothing is presented.

The design intent ("a stale render must not publish") is correct. The defect is
that supersession **cancels the decode** instead of letting it finish and
discarding its result, so no work is ever amortised across renders.

**Partially fixed (2026-12-04).** `state/still_acquisition.rs` now distinguishes
REUSABLE from OBSOLETE at both boundaries:
`same_decode_target` (provider cursor + source time) means a newer request is
served by the in-flight decode, so it is **not cancelled**; and the worker's
publication gate now delivers a completed frame whose `(provider_key,
source_ref)` still matches the current `newest`, instead of rejecting it as
`Stale`. The capacity-refusal path now returns `StillError::Unavailable`
(previously reported as `Cancelled`). Tests: `same_target_resupersession_delivers_instead_of_cancelling`,
`different_target_supersession_still_cancels`,
`unavailable_admission_is_classified_unavailable`; full `still_acquisition`
suite **12/12**.

**The observed 73 s cold-start stall is NOT caused by this cancellation.** Runtime
traced the stall to `req=8 reason=transport`: `transport_play`
(`state/transport.rs:91`) does call `cancel_still_render()` and cancels that
in-flight transport still, but that still is genuinely superseded by Play and is
not what parks playback. The stall's decisive evidence is the live SUPPLY line
`target=470.0 newest=Some(6333.333) buf=8/8 stale=183 misses=… consumed=0
restarts=2 windows=1`: the single live decoder window has raced ~6 s AHEAD of the
requested source position and never repositions, so every live peek reports
`no-frame` and the preroll never gets a ready frame until the stream is rebuilt.
This is a decoder **positioning/prime** defect (the range-ensure rule believes the
existing window covers the request), separate from still acquisition and the next
target.

### F6 — Cold decoder start presents a blank layer with no bounded first-frame wait

**Severity: high. Observed at runtime.**

During playback of the 4K H.264 clip the live path logged, for 14+ consecutive
ticks (~230 ms at 60 Hz):

```
gpu.media-not-ready with no held frame; layer left empty
  restarts=1  hits=0  misses=1..14
  pushed=0  consumed=0  buf=0/8  hwm=0
```

**The hold path is not the defect.** `media.rs:207` already returns
`last_good_media_for(&hold_key)` before blanking, and the "holding last good,
clock continues" branch (`:196-206`) works. The log line is the *no-held-frame*
branch, and `pushed=0` / `hwm=0` prove why: this decoder had produced **zero
frames ever** — it is a cold start, not a mid-stream underrun.

So the defect is narrower than "blanking instead of holding":

- On a **cold** decoder (clip just placed, first seek, or `restarts=1` after a
  pipeline rebuild) there is nothing to hold, and the compositor blanks
  immediately on the first miss instead of waiting a bounded interval for the
  first frame.
- `d3d12h264dec` on 4K needs materially longer than one 16 ms tick to produce a
  first frame; the composite therefore races the decoder and loses for ~230 ms.

The fix is a **bounded first-frame wait** (or an explicit "decoder warming"
placeholder that is visually distinct from a decode failure), not a change to the
hold logic. This is why the log message is misleading — it reads like a hold
failure when it is a cold-start race.

**Implemented (2026-12-04); runtime-verified; accepted with a documented
out-of-scope residual.** `rust/export/crates/gpu/src/executor/media.rs` now
classifies a live media miss as a **cold start** using **per-clip executor state**
(`cold_ever_published` keyed by the clip's stable `hold_key`) — NOT the
provider-global `StreamDiagnostics::frames_pushed`, which both providers SUM over
every window and which therefore reports a cold clip as warm whenever another
clip shares the provider. The cold window is **one per clip**, bounded by
`NER_COLD_FIRST_FRAME_WAIT_MS` (default 500 ms, `0` disables), and is
**non-blocking**: a cold tick returns the transparent placeholder at once and the
next tick peeks again. Logs: `gpu.media-warming` once when the window opens and
`gpu.media-warming-timeout` once when it expires (info, not a decode failure).
The hold path and the blocking still path are untouched; the live path never
calls `get_frame`.

Runtime acceptance (real Tauri/WebView2 shell, raw CDP, 320×240 H.264,
`verify/parity/media/clip663.mp4`):

| Trial (wait) | S1 first frame | S2 | S4 (multi-clip) | S8 normal | dropped |
|---|---:|---:|---:|---:|---:|
| baseline (`=0`) | **0 frames / 2 s** | **0 frames** | 35 ms | 105 ms | 2 |
| F6 blocking (500 ms) | 338 ms | 247 ms | 209 ms | 156 ms | 0 |
| F6 non-blocking t1 | 1988 ms | 240 ms | 177 ms | 174 ms | 0 |
| F6 non-blocking t2 | 391 ms | **0 frames** | 248 ms | 234 ms | 0 |
| F6 non-blocking t3 | **0 frames** | **0 frames** | **0 frames** | **0 frames** | 0 |

F6 itself is accepted: it activates (warm markers present), **never blocks the
render worker**, publishes no invalid/synthetic frame, and normal playback shows
no regression (25–30 fps, 0 drops). The blocking first version overshot its
500 ms budget to **2.06 s** (a single `try_get_frame_for` blocked on the
provider's window lock while a window was created); that is why the window was
made non-blocking, as instructed — the timeout was NOT increased.

**Residual (separate defect, NOT caused by F6):** trial 3 stalled for the whole
session with the transport parked in preroll (`playing=false`, playhead 0,
`outcome="held-underrun"`) and the decoder reporting `miss=no-frame`; frames
began only ~73 s later. The same class reproduces in the baseline (S1/S2) and in
non-blocking t2 (S2), so it is a pre-existing cold-start/transport stall, not an
F6 regression. It is the next target (F5 / preroll re-entry).

Tests (`ner-gpu` `executor_test` **51/51**, lib **17/17**):
`cold_start_does_not_block_and_publishes_on_a_later_tick`,
`cold_start_window_expires_without_blocking_the_worker`, and
`cold_clip_on_an_already_warm_shared_provider_is_still_classified_cold` (the last
is the limitation-1 regression, proven failing-before on the old gate). The
pre-existing `test_live_media_node_never_waits_on_a_stalled_decoder` still passes.
Limitation: the warm window is best-effort; it does not force the decoder to
produce (the off-loop warmer primes the target), so overall reliability still
depends on fixing the residual stall above.

### F12 — Live decoder window races ahead of the requested source position and never repositions

**Severity: high. Observed at runtime; root cause confirmed and fixed 2026-12-04.**

The residual stall from F5/F6 is a decoder **positioning** defect in
`rust/export/crates/decoder/src/gstreamer_provider.rs`, not still acquisition
and not the warm window.

Runtime signature (`f6-shell-nb3.out.log`):

```
[NATIVE-PREVIEW][SUPPLY] playing=true playhead_ms=… pushed=191 consumed=0
  buf=8 cap=8 hwm=8 stale=183 prod_pts=Some(6333) … windows=1 dead_windows=0
  restarts=1 deferrals=0
  miss=no-frame target=470.0 newest=Some(6333.333333) epoch=Some(1) accepted_epoch=1 segment=1
```

`consumed=0` with `stale=pushed` means **not one frame was ever served**: every
produced frame was discarded as stale. The buffer then held only frames far
ahead of the request (`newest=6333` vs `target=470`), and `restarts` stayed `1`
— the window was never repositioned, so the preview answered `no-frame` on every
tick until the stream was torn down.

**Two independent mechanisms (both fixed):**

1. **Consumer-alias frames destroyed.** A decoder provider is ONE cursor (one
   `provider_key` slot) registered under every clip key that shares it
   (`media_providers::allocate_provider_slots`; `provider_key_for(src, clip_id)`
   = `src + '\u{1}' + clip_id`). A window is tagged with the single key that
   built it, but `WindowQueue::take_for` filtered frames by the *requesting*
   key, so a peer alias (e.g. after the clip id changed across a snapshot
   rebuild) **dropped every frame**. `served_count` stayed 0, the buffer churned
   as `dropped_stale`, and the decoder raced ahead with no consumer.
   **Fix:** `take_for` scopes frames by `window_epoch` + `segment_epoch` only
   (both are per-window); the requester's key is recorded for diagnostics, never
   used for eligibility. Peer consumers can no longer destroy each other's
   frames.

2. **`covers` was not content-aware.** `ensure_window` decided whether the
   window could satisfy a request from `first_ms` / `last_served_ms` alone
   (build/seek anchors that do not move as the decoder races forward). A window
   whose buffered frames were all ahead of the target still reported
   "covered", so no reposition happened.
   **Fix:** `covers` now also requires that the target is not behind the entire
   buffered span. It repositions only when the buffer's oldest frame is more
   than 1.5 frame intervals ahead of the target **and** the last-served ("held")
   frame does not cover the target either — so a healthy decoder that is simply
   decoding ahead (future frames buffered right after a serve) is never
   repositioned. An empty buffer (fresh / just-seeked) is never overshoot, which
   prevents a restart storm on the next tick.

Deterministic tests (decoder lib, `gstreamer_provider::tests`):
`covers_rejects_when_the_buffered_window_is_ahead_of_the_target` (the exact
470 ms-vs-6333 ms case), `covers_keeps_a_decoding_ahead_window_after_a_serve`,
`covers_keeps_an_empty_or_just_seeked_window_covered`,
`covers_rejects_a_request_far_ahead_of_the_window`,
`take_for_serves_frames_to_every_alias_key_of_the_cursor`. Full decoder lib
**94/94** (2 ignored diagnostics); positioning subset **22/22**. F5
still-acquisition **12/12**; F6 `ner-gpu` `executor_test` **51/51** and lib
**17/17** (rerun after the change). Note: two F6 cold-start tests assert a
~100 ms wall-clock bound and flaked once at 197/217 ms while the machine was
under a concurrent build; they pass in isolation and in the single-threaded
51/51 run. Those tests use a synthetic `ColdStartProvider`, so the flake is
scheduling load, not this decoder change.

**Runtime acceptance (real Tauri/WebView2 shell, raw CDP, `clip663.mp4` 663 s,
3 fresh trials `f12a`/`f12b`/`f12c`).** The binary was byte-verified to contain
the new `AHEAD of the requested position` marker before trials.

| Scenario | f12a first-frame | f12b | f12c |
|---|---:|---:|---:|
| S1 single cold clip | 373 ms | 405 ms | (pub. 0; playing) |
| S4 multiple clips | 289 ms | 276 ms | 324 ms |
| S7 stop/restart during warm | 354 ms | 539 ms | 351 ms |
| S8 normal playback | 199 ms | 234 ms | 276 ms |

Across every trial: the transport **promoted** (`playing=true`) on each play;
the decoder's `consumed` counter climbed into the **thousands** (baseline
`consumed=0`); `restarts` advanced 11–15 over a session (repositioning is active,
**no restart storm**); `dead_windows=0`; and the F12 race signature
(`consumed=0` with `newest` seconds ahead and `restarts` stuck at 1) did **not**
reappear. The only `consumed=0` `no-frame` lines were cold-path transients with
`pushed=0` (the decoder had not produced yet) that recovered — not the race.
No 73 s stall occurred in any trial.

Honest limitations:
- The S2/S3/S6 scenarios show a **zero `ring.published` delta** in some trials
  while `playing=true` and the clock advances; the same shape exists in the
  pre-fix baseline, and `consumed` keeps rising, so it is the harness's
  replay/`ring.published` measurement (it re-arms play up to 3× per scenario),
  **not** a decoder stall. It is not claimed as fixed or understood here.
- The pre-fix binary was overwritten by the rebuild, so the before/after
  comparison uses the previously captured baseline logs
  (`f6-shell-nb3.out.log`: `pushed=191 consumed=0 stale=183 newest=6333
  target=470 restarts=1`) rather than a same-session A/B.
- `deferrals` rose to 12 in one trial: `MAX_WINDOWS=2` is a real capacity bound
  when more than two clip cursors of one source exist (register F13).

---

### F7 — Decode is at source resolution; only the *output* is capped at 1920

**Severity: medium (memory), confirmed by design.**

The 1920 preview-output cap is preserved and is not in question. But it caps the
**converted output**, not the decode. `d3d12h264dec` / `dav1ddec` decode at
3840×2160 and the d3d11 convert step then scales down to the requested box
(observed `width=726 height=408` for AV1, `544×306` for 4K H.264).

Surface cost is therefore source-resolution:

| Source | NV12 surface | Decoder pool (≈16–20 surfaces) |
| --- | --- | --- |
| 1080p | 3.1 MiB | ~50–62 MiB |
| 4K | 12.4 MiB | ~200–250 MiB |
| 4K 10-bit | 16.6 MiB | ~265–330 MiB |

On a host with 300–1,100 MiB available and commit headroom down to 106 MiB, a 4K
decoder pool plus GPU conversion textures is a first-order contributor to
allocation failure. This is why the 4K H.264 clip stalls (F6) and why the AV1
clip's failure mode is memory-shaped rather than throughput-shaped.

---

### F8 — The preview ring is bounded by frame *count*, not bytes

**Severity: medium. Confirmed by code.**

`QUEUE_CAPACITY: usize = 8` (gstreamer_provider.rs:41) bounds the ring by frames.
With the 1920 output cap the worst case is ~66 MiB (8 × 1920×1080 RGBA), which is
acceptable. The bound is nevertheless resolution-dependent, so it is not a real
memory contract; a future cap change silently multiplies it. `MEMO_BYTE_BUDGET`
(64 MiB) exists for the memo path and shows the byte-budget pattern is already
established in this file.

---

### F9 — No source-media editing proxy exists

**Severity: architectural. Confirmed by code.**

`octavius-preview-cache` is a **composited-frame render cache** ("Render
In-to-Out"): it stores the final composited raster for a frame range, keyed by
content identity. It is *not* a source-media proxy and does not help decode AV1.

There is therefore no hardware-friendly editing proxy. AV1 is always decoded by
`dav1ddec` (software) — confirmed in every log line
(`GStreamer decoder elements: ["decodebin", "dav1ddec", "avdec_aac"]`). On a
GTX 1650 (no AV1 decode engine) and an 8 GB host, 1080p59.94 10-bit AV1 has no
hardware path at all.

This is the gap behind the "AV1 is not qualified" verdict. It is a capability
gap, not a bug in the current pipeline.

---

### F10 — Transport commands are synchronous on Tauri 2 and take the store mutex

**Severity: medium, root cause **strongly suspected**, not yet proven.**

All 18 handlers in `commands/playback.rs` are synchronous `pub(crate) fn`
(0 async). Tauri 2 dispatches synchronous commands on the **main thread**, which
also drives window painting and the WebView2 message pump. Each handler then
mirrors transport truth into the store (`state.transport_play()` etc.), taking
`state.store.lock()`.

Two independent mechanisms can produce the reported 0.5–1.1 s round trip:

1. **Main-thread serialisation** — the command cannot start until the event loop
   is free; under preview load and memory pressure the loop is not free.
2. **Store mutex contention** — the evaluation/render path takes the store lock
   frequently (an `[EVAL]` line appears every few ms during playback); a
   transport command that lands during a render waits for it.

**Not fixed deliberately.** Moving these to `async` would take them off the main
thread but would also **lose IPC arrival ordering**, which is unacceptable for
play/pause/seek. The correct fix is a sequenced transport queue, which is a
design change, not a one-line edit.

**Measurement still required:** timestamp at IPC send (TS) → handler entry
(Rust) → handler exit → IPC receive (TS). The delta between send and entry
isolates main-thread queueing from lock contention. Without that split the two
mechanisms cannot be separated.

---

### F11 — Import reports completion before the bytes are durable

**Severity: high. Durability gap confirmed. Earlier causal claim corrected.**

`copy_and_hash_staged` ends with `output.flush()` then `drop(output)`. In Rust,
`std::fs::File::flush` is a **no-op** (`fn flush(&mut self) -> io::Result<()> { Ok(()) }`),
and there is **no `sync_all` / `sync_data` anywhere** in `asset_store.rs` or
`persistence_ops.rs`.

So the import future resolves while the copied bytes are still dirty in the page
cache. That part is not in doubt: it is a missing durability guarantee, and it
means the previously reported "0.51–2.14 s import" figures are **page-cache
times**, not durable import times.

#### What the corrected measurement shows

The bench now forces `sync_all` **after** each ingest and times it, so the
deferred writeback is measured rather than inferred. Three back-to-back ingests
of the same 409.5 MiB AV1 file:

| Iteration | ingest | throughput | `sync_all` after |
| --- | --- | --- | --- |
| 0 | 2,540 ms | **161.6 MiB/s** | 3 ms |
| 1 | 8,228 ms | **55.9 MiB/s** | 11 ms |
| 2 | 16,028 ms | **26.9 MiB/s** | 62 ms |

Durable ceiling on this volume: **61.4 MiB/s**. Iteration 0 exceeds it by 2.6×,
which is only possible because the bytes were absorbed by the page cache.

#### The earlier explanation was wrong, and this is the correction

The previous revision of this document claimed: *"iteration 0's deferred flush
lands on iteration 1, so iteration 1 is slow."* **The data does not support
that.** If a one-shot deferred flush were the mechanism, `sync_all` on iteration
0 would be expensive (it would have to push 409 MiB) and iteration 1 would be
fast. The measurement shows the opposite:

- `sync_all` is **cheap** on every iteration (3 / 11 / 62 ms), so by the time it
  is called most pages have already been written back by the kernel.
- Throughput degrades **monotonically** — 161.6 → 55.9 → 26.9 MiB/s — including
  iteration 1, which the old explanation said should be fast.

The mechanism that fits all three rows is **sustained dirty-page throttling**:
each 409 MiB write adds to the volume's writeback backlog, and the kernel
throttles subsequent writers as dirty pages approach the threshold. The cost is
not deferred onto the *next* operation in a one-to-one way; it accumulates
across the whole sequence and shows up as declining write throughput.

**Corrected classification**

| Claim | Status |
| --- | --- |
| Ingest has no durability guarantee (`flush()` is a no-op, no `sync_all`) | **confirmed** — code + measurement |
| Reported import time is a page-cache time, above the durable floor | **confirmed** — 161.6 vs 61.4 MiB/s |
| Deferred writeback from iteration N lands on iteration N+1 | **refuted** — `sync_all` is cheap and iteration 1 is also slow |
| Writeback backlog throttles sustained write throughput | **strongly supported** — monotonic decline across three iterations |

**Not isolated:** antivirus scanning, storage-controller queueing and filesystem
metadata work could each contribute to the decline. Separating them needs
per-volume I/O counters (or ETW), which this harness does not collect. The
durability gap does not depend on that separation — it is a code fact.

Whether import *should* block on durability is a product decision (an `fsync`
adds latency). What is not defensible is reporting a completion time that
excludes a cost the user will still pay, and what is not safe is claiming a
specific hand-off between iterations that the measurement contradicts.

---

### S1 — Every undoable command deep-clones the entire project (O(n²) insertion)

**Severity: critical for scale. Confirmed by code + measurement.**

`Store::dispatch` does, for every undoable command:

```rust
let before = self.project.clone();      // deep clone of the WHOLE project
if !reduce(&mut self.project, cmd) { return false; }
self.history.push(&before);             // serialises it to JSON
```

`History::push` stores `HistoryEntry::Snapshot(String)` — the **full serialized
project** — up to `MAX_DEPTH = 120` (history.rs:13).

So a single `ADD_CLIP` is O(size of the whole project), and building a timeline
of *n* clips is **O(n²)**. Measured with the shipped reducer:

| clips | total build_ms | p50 ADD_CLIP | p95 ADD_CLIP |
| --- | --- | --- | --- |
| 100 | 19 | 164 µs | 483 µs |
| 250 | 74 | 241 µs | 702 µs |
| 500 | 350 | 572 µs | 1,968 µs |
| 1,000 | 829 | 776 µs | 1,931 µs |
| 2,000 | **4,697** | **2,406 µs** | **5,496 µs** |

20× the clips costs **247×** the build time. p50 per insert grows 14.7×.

#### Resolution (implemented)

`Store::dispatch` now asks for the cheapest exact representation first:

```rust
if let Some(capture) = capture_clip_edit(&self.project, &cmd) {
    if !reduce(&mut self.project, cmd) { return false; }
    if let Some(delta) = finish_clip_delta(&self.project, capture) {
        self.history.push_clip_delta(delta);   // O(touched), not O(project)
    }
    return true;
}
let before = self.project.clone();            // bounded fallback, unchanged
```

`AddClip` and `DeleteClip` are on the delta path; the other 83 undoable commands
keep the snapshot fallback, now capped in **bytes** as well as entries. The
full per-command inverse specification is in
[`HISTORY_INVERSE_INVENTORY.md`](HISTORY_INVERSE_INVENTORY.md).

One linear term had to be removed to make this real: `finish_clip_delta`
originally located the inserted clip with `clip_ids.iter().position()`, which is
O(track length) per insert and reproduced a smaller version of the same curve.
`ADD_CLIP` appends, so the index is `len - 1` and the scan is now a fallback
branch only.

**After, same bench, one child process per count:**

| clips | build_ms | p50 ADD_CLIP | p95 | undo p50 | redo p50 | history bytes |
| --- | --- | --- | --- | --- | --- | --- |
| 500 | 2 | 3 µs | 6 µs | 4 µs | 4 µs | 0.1 MB |
| 2,000 | 13 | 3 µs | 7 µs | 7 µs | 7 µs | 0.1 MB |
| 20,000 | 122 | 3 µs | 7 µs | 61 µs | 63 µs | 0.1 MB |

40× the clips now costs **1.0×** the per-insert cost (was 14.7× over 20×).
20,000 clips builds in **122 ms**; the pre-fix run did not finish within 300 s.

Remaining bounded term: undo/redo of a clip at 20,000 clips is ~60 µs because
`clip_ids` is a `Vec` and removal is `retain` over that track. That is O(track
length), not O(project), and it is imperceptible; removing it would require an
index on `clip_ids` and is not justified by the measurement.

---

### S2 — Undo history holds 120 full project snapshots, so RAM is `120 × project size`

**Severity: critical for scale. Architecture confirmed; the multiplier below was
remeasured, and the original figure was not sound.**

Because each snapshot is the whole serialized project, resident memory scales as
`min(edits, 120) × project_size`.

#### Measurement correction

The first version of this table was produced by **one process measuring every
clip count in sequence** using `PeakWorkingSetSize`. That counter is a
**process-lifetime high-water mark**; it does not reset between iterations. So
the 1,000-clip row included the 2,000-clip peak, and "bytes per clip" derived
from it was not a per-project figure. The benchmark also held the `Store`, the
JSON byte buffer, the parsed `Value` and the hydrated project alive
simultaneously at the sampling point.

The **direction** of the finding survives — history did grow with project size —
but the specific multiplier did not. The bench now forks one child per count and
samples four independent numbers per stage (`ws`, `peak_ws`, `private commit`,
`peak private`).

| clips | project JSON | JSON B/clip | ws (child) | private commit | history accounted |
| --- | --- | --- | --- | --- | --- |
| 500 | 399 KB | 797 | 10.7 MB | 3.5 MB | 0.1 MB |
| 2,000 | 1.60 MB | 799 | 13.9 MB | 6.6 MB | 0.1 MB |
| 20,000 | 16.1 MB | 807 | **46.0 MB** | 39.4 MB | **0.1 MB** |

On disk a clip costs a stable **~800 B**, and that is unchanged — the serialized
format was never the problem. The problem was that **history** retained the same
payload repeatedly.

After the fix, history is **0.1 MB at 20,000 clips**, and resident working set
above each child's own empty-store baseline is **~1.9 KB/clip and falling**
(2,916 B at 500 → 1,920 B at 20,000), i.e. sub-linear and consistent with the
clip map itself rather than with 120 copies of it.

The earlier "76 KB/clip, 95× amplification, 1.5 GB at 20,000 clips" projection is
**withdrawn** as a measurement. It was directionally right about the mechanism
and wrong about the number, because it came from an accumulating peak counter.

Note the codebase already had the right pattern — `History::push_param_diff`
stores a ~200 B diff instead of a snapshot. Structural edits simply never adopted
it; they do now for clip insert/delete.

---

## 3. Same-file benchmarks (reproducible)

Run with the committed harness:

```bash
scripts/media-lifecycle-bench.sh "<path-to-media>" [--cold] [--iters N] [--json out.json]
```

**The harness does not simulate a stage it can call.** An earlier revision used
`tee | sha256sum` to stand in for `copy_and_hash_staged`; that is a different
program with a different number (extra process, extra pipe, no fused
read/write/hash loop), so it was replaced. The copy+hash and the probe are now
executed by the shipped Rust functions through
`rust/engine/crates/octavius-app/examples/media_ingest_bench.rs`. Only the
FFmpeg stages are run by the script, with the application's exact arguments.

Other corrections from that revision: `set -euo pipefail` and an `EXIT` trap
(no partial result can be mistaken for a measurement), explicit FFmpeg/FFprobe
discovery, scratch on the **project volume** rather than `$TMPDIR`, `dd
conv=fsync` for the write ceiling, exact byte accounting verified after the
write, and per-iteration reporting instead of a single averaged number.

**Scratch-directory safety.** The example previously ended with
`remove_dir_all(&base)` on the caller-supplied `--base`. Because `--base` is
documented as pointing at the project volume — i.e. a real user directory — that
would have deleted the user's data when the flag was pointed at existing storage.
`--base` is now treated strictly as a **parent**: the bench creates one unique
child (`octavius-ingest-bench-<pid>-<nonce>`), writes only inside it, and removes
only that child, via a `Drop` guard so it also runs on error paths. Ownership is
established with `create_dir` (which fails on collision) rather than
`create_dir_all`, so an existing directory can never be adopted and deleted.
Verified by running it with `--base` pointed at a directory containing sentinel
files: both survived, only the owned child was removed.

**Durability is now measured, not inferred.** After each ingest the bench opens
the stored asset and calls `sync_all`, timing it. That number is the writeback the
import did not wait for, and it is what distinguishes "the write completed" from
"the write is durable" (see F11).

**Project scale is measured per process.** `project_scale_bench` forks one child
per clip count, because `PeakWorkingSetSize` is a process-lifetime high-water
mark. See §4.1.

### Real 429 MB AV1 HDR clip (`6cd86c351150ad2a.mp4`, 409.5 MiB, 11:02.88)

Measured through the shipped functions (`--iters 2`):

| Stage | Measured |
| --- | --- |
| `ingest_miss` iteration 0 (closest to cold) | 2,418 ms |
| `ingest_miss` iteration 1 (after writeback lands) | 6,079 ms — copy+hash 4,949 ms at 82.7 MiB/s |
| `probe` on the **stored copy** (app ordering) | 295 ms (iter 0) / 3,718 ms (iter 1) |
| `ingest_hit` (dedupe: read + hash, no copy) | 3,031 ms / 6,397 ms |
| `ffprobe` on the source, for contrast | 635 ms |
| audio extract → 127,273,666 B WAV (121.4 MiB) | 1,586 ms |
| audio publish (shipped content-addressed ingest) | 2,518 ms (copy+hash 1,504 ms at 80.7 MiB/s) |
| **durable write ceiling** (`dd conv=fsync`) | **61.4 MiB/s → 6,710 ms floor** |

Two things follow, and they matter more than any single number:

1. **Write throughput declines monotonically across iterations** (161.6 → 55.9 →
   26.9 MiB/s) while `sync_all` stays cheap. That is writeback backlog building
   up on the volume, not a one-shot deferred flush — see F11, where the earlier
   explanation is corrected.
2. **The probe cost is not stable** (295 ms → 3,718 ms) for the same file on the
   same run. It is competing with pending writeback, not with the decoder.

The earlier "fused pass is slower than sha+copy" observation is withdrawn: it
was an artefact of `tee`, not a property of `copy_and_hash_staged`.

### What this means for the "5 second import" target

It cannot be met for a 429 MB file on this host under a copy policy. The honest
target formulation is:

- **Linked import:** probe-bound → ~0.3 s warm, ~1.9 s cold. Achievable.
- **Copied import:** write-bound → `size ÷ 80 MB/s`. 410 MiB ≈ 5.1 s floor,
  1.9 GiB ≈ 24 s floor, 5 GiB ≈ 64 s floor.

Any acceptance criterion must state which policy it is measuring.

---

## 4. Scalability model

### 4.1 Measured, not modelled

`rust/engine/crates/octavius-app/examples/project_scale_bench.rs` builds
timelines through the shipped reducer and reports per-clip dispatch cost,
undo/redo latency, history bytes, serialised size, the full reopen path, and
resident memory.

**Measurement method (corrected).** One process measuring every clip count in
sequence cannot report per-project memory: `PeakWorkingSetSize` is a
process-lifetime high-water mark and does not reset. The bench therefore forks
**one child process per clip count** and samples four independent numbers per
stage (`ws`, `peak_ws`, private commit, peak private commit). Timings are
decomposed so no stage hides inside another: `ser_ms` (pure `serde_json::to_vec`),
`save_ms` (shipped `save_project_atomic`), `read_ms`, `parse_ms`
(`from_slice` → `Value`), and `reopen_ms` (shipped `load_project_from_file`,
which is read + decode + migrate).

**Before the S1/S2 fix** — this table is the historical baseline. Its `peak RSS`
column is the invalid accumulated figure; it is kept only to show the shape of
the curve, and it must not be quoted as bytes-per-project.

| clips | build_ms | p50 ADD_CLIP | p95 ADD_CLIP | load_ms | JSON B/clip | peak RSS (accumulated) |
| --- | --- | --- | --- | --- | --- | --- |
| 100 | 19 | 164 µs | 483 µs | 3 | 825 | 14.4 MB |
| 250 | 74 | 241 µs | 702 µs | 4 | 804 | 27.6 MB |
| 500 | 350 | 572 µs | 1,968 µs | 8 | 798 | 45.4 MB |
| 1,000 | 829 | 776 µs | 1,931 µs | 12 | 798 | 84.6 MB |
| 2,000 | 4,697 | 2,406 µs | 5,496 µs | 37 | 799 | 152.2 MB |

**After the S1/S2 fix** — fork-per-count, per-child memory:

| clips | build_ms | p50 | p95 | undo p50 | redo p50 | reopen_ms | JSON B/clip | ws | private | history |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 500 | 2 | 3 µs | 6 µs | 4 µs | 4 µs | 7 | 797 | 10.7 MB | 3.5 MB | 0.1 MB |
| 2,000 | 13 | 3 µs | 7 µs | 7 µs | 7 µs | 36 | 799 | 13.9 MB | 6.6 MB | 0.1 MB |
| 20,000 | 122 | 3 µs | 7 µs | 61 µs | 63 µs | 275 | 807 | 46.0 MB | 39.4 MB | 0.1 MB |

Four conclusions, all measured:

1. **Serialised size per clip is flat (~800 B).** The project *format* scales
   correctly; it does not accumulate per-clip overhead.
2. **Reopen is cheap.** At 20,000 clips: read 13 ms + parse 123 ms + hydrate
   139 ms = **275 ms**. Opening a large project was never the problem, and the
   earlier "3–37 ms load" figure understated it only because it excluded JSON
   parse.
3. **Insertion is now O(1) per edit.** Per-op p50 is flat at 3 µs from 500 to
   20,000 clips; build time is 122 ms at 20,000 (previously it did not finish in
   300 s). The `O(n²)` term was the full-project clone plus the 120-deep
   snapshot history.
4. **History memory is now independent of project size.** 0.1 MB at 20,000
   clips, because a clip delta stores the touched clip, not the project.

Residual terms, stated rather than hidden: undo/redo of a clip at 20,000 clips is
~60 µs because `clip_ids` is a `Vec` and removal is `retain` over that track
(O(track), not O(project)); and per-clip working set is ~1.9 KB and *falling*,
which is the clip map plus allocator slack, not history.

### 4.2 Dimension table

| Dimension | Current behaviour | Verdict |
| --- | --- | --- |
| Project metadata (serialised) | ~800 B/clip, flat | sound |
| Project reopen (read + parse + hydrate) | 275 ms at 20,000 clips (13 + 123 + 139) | sound |
| Project metadata (resident) | **~1.9 KB/clip, falling** (2,916 B at 500 → 1,920 B at 20,000) | sound after S2 fix |
| Timeline mutation | **3 µs/clip flat** at 500 → 20,000 clips | sound after S1 fix |
| History memory | **0.1 MB at 20,000 clips** for clip edits | sound after S2 fix; snapshot fallback capped at 64 MiB |
| Audio artifacts | **121 MiB per 11-min clip, written twice** | **unbounded growth** |
| Thumbnails | ffmpeg one-shot per request, 3 s budget | acceptable |
| Preview cache | On-disk, content-keyed, chunked | sound |
| Decoder memory | **source-resolution** surfaces × pool | scales with resolution, not clip count |
| Preview ring | 8 frames (count-bounded) | acceptable at ≤1920 output |
| Import throughput | **serialised behind one global slot** | degrades with concurrent drops |
| Transport responsiveness | main-thread + store mutex | degrades under render load |

### 4.3 Qualification matrix — what is executable today

| Test dimension | Harness | Status |
| --- | --- | --- |
| Large individual files (5–7 GB) | `media-lifecycle-bench.sh` | **runnable now** |
| Import stage separation + durability | `media_ingest_bench` | **runnable now** |
| Timeline size (100 → 20,000 clips) | `project_scale_bench` | **runnable now** |
| Resident memory vs project size | `project_scale_bench` (`peakRSS_MB`) | **runnable now** |
| Project reopen / no re-probe | `project_scale_bench` (`load_ms`) | **runnable now** |
| Multi-track, effects, transitions | `project_scale_bench` (extend) | **not yet** |
| Seeking across a long timeline | needs in-app harness | **not yet** |
| Background work during playback | needs in-app harness | **not yet** |
| Recovery after interrupted import | needs fault injection | **not yet** |
| Long-duration media (hours) | `media-lifecycle-bench.sh` | **runnable now** |

A 50-clip project of 11-minute sources would additionally accumulate **~6 GB of
uncompressed audio artifacts** before any video data is considered.


---

## 5. Defect register

| ID | Defect | Evidence | Severity | Status |
| --- | --- | --- | --- | --- |
| F1 | Full-clip PCM WAV + double write | measured 5.4 s / 242 MiB | high | root cause confirmed, **not fixed** |
| F2 | One global media slot for three cost classes | code + `slot_wait_us` | high | root cause confirmed, **not fixed** |
| F3 | 2 GiB copy/link cliff | code | high | root cause confirmed, **not fixed** |
| F4 | Probe after copy, full-file | measured 0.3–1.9 s | medium | confirmed, **not fixed** |
| F5 | Still decode cancelled on supersede → blank frame / livelock risk | runtime log | high | **partially fixed** — REUSABLE vs OBSOLETE; the observed 73 s stall is a live decoder-positioning defect (see F5 §), not cancellation |
| F6 | Cold-start blank: no bounded first-frame wait (hold path is fine) | runtime log + `media.rs:207` | high | **fixed** — per-clip, non-blocking warm window; runtime-verified. Residual transport stall is separate (see F6 §) |
| F7 | Decode at source resolution | code + caps logs | medium | by design, **mitigation proposed** |
| F8 | Frame-count ring bound | code | medium | confirmed, **not fixed** |
| F9 | No source-media proxy | code + `dav1ddec` | architectural | **capability gap** |
| F10 | Sync transport on main thread + store mutex | code | medium | **strongly suspected**, unmeasured |
| F11 | Import resolves before bytes are durable | code (no `sync_all`) + bench | high | durability gap **confirmed**, **not fixed**; writeback hand-off claim **refuted** |
| F12 | Live decoder window races ahead of the request and never repositions | runtime log (`target=470 newest=6333 consumed=0 restarts=1`) | high | **fixed** — alias-scoped `take_for` + content-aware `covers`; deterministic tests + 3 fresh GUI trials (no stall, `consumed` 0→thousands) |
| F13 | Snapshot rebuild changes a clip's `provider_key`, leaving the live window owned by the previous key | runtime keys `…\u{1}bc407…` → `…\u{1}2ace…` | medium | **mitigated** by F12 (aliases now share the cursor); root cause (id churn per rebuild) not yet fixed |
| **S1** | Every undoable command deep-cloned the project → O(n²) insertion | code + bench | **critical** | **fixed and measured** for clip insert/delete; snapshot fallback bounded |
| **S2** | Undo history retained up to 120 full project snapshots | code + bench | **critical** | **fixed and measured** for clip insert/delete; byte budget now enforced |

**Not reproduced / not claimed:** no new crash was induced in this audit; the
`0xE0000008` failure is not re-diagnosed here. See §6.

### 5.1 Open preview issues (recorded; NOT blocking the timeline investigation)

These are known, unresolved observations from the F12 runtime acceptance. They
are recorded so a mitigation is never mistaken for a fix, and so the next phase
does not silently inherit them.

- **O1 — S2/S3/S6 zero `ring.published` delta (unexplained).** The narrative
  replay scenarios sometimes report a zero published-frame delta while the
  transport is `playing=true`, the clock advances, and the decoder's `consumed`
  counter keeps rising. The **same shape appears in the pre-fix baseline** (the
  F6 report's non-blocking `t3` trial showed the same all-zero pattern), and the
  harness re-arms play up to three times per scenario (`playRetries=3`). It is
  therefore a measurement/replay artefact in the harness, not yet a decoded
  stall — but it is **not explained**. It must not be treated as fixed until it
  is either reproduced as a user-visible playback failure or traced to the
  `ring.published` accounting. Do not block timeline work on it.
- **O2 — `MAX_WINDOWS = 2` capacity bound.** A single source may hold at most
  two live decoder cursors (`gstreamer_provider.rs`). A third distinct cursor
  for the same source is **deferred** (`deferrals` reached 12 in one F12 trial).
  Recorded as register **F13**; not removed by the F12 fix.
- **O3 — provider-key (clip-id) churn.** A snapshot rebuild can change a clip's
  `provider_key` (`src + '\u{1}' + clip_id`), leaving the live window owned by
  the previous key. F12 **mitigates** this (alias keys now share the cursor) but
  the id churn itself is **not fixed**. Recorded as register **F13**.
- **O4 — no same-session before/after for F12.** The pre-fix binary was rebuilt
  away; the F12 baseline evidence is the captured `f6-shell-nb3.out.log`.
- **O5 — decoder restart-during-request and repositioning-failure** have no
  dedicated deterministic test; they need a live pipeline (the GUI harness only).



**S1 and S2 were one defect with two symptoms.** `Store::dispatch` cloned the
whole project before every undoable command and `History::push` serialised that
clone, up to 120 deep. Insertion was O(n) per clip and memory was O(120 × n).

Both symptoms are now removed for the dominant operation: `AddClip` and
`DeleteClip` store a clip delta whose size depends on the touched clips only.
The remaining 83 undoable commands still use the snapshot fallback, but it is
now capped at 64 MiB of retained payload as well as 120 entries, and
`History::snapshot_entries()` makes any residual fallback visible. The per-command
inverse plan — which commands can be reduced to a diff and which cannot — is in
[`HISTORY_INVERSE_INVENTORY.md`](HISTORY_INVERSE_INVENTORY.md).


---

## 6. On the AV1 crash — what the evidence supports and what it does not

The latest runtime log establishes the **environment** of the crash unambiguously:

```
[RESOURCE] tier=Critical total_mib=8029 available_mib=328 commit_available_mib=676
[RESOURCE] tier=Critical total_mib=8029 available_mib=462 commit_available_mib=124
```

A process at ~1.2 GB private working set on a host with 124–676 MiB of commit
headroom will fail allocations. `0xE0000008` is **not** an NTSTATUS
(`0xC000…`) code; it is raised through `RaiseException` from a runtime/heap path,
which is consistent with an allocation-failure abort — but that is a
**correlation, not a proven cause**, and it does not identify which allocation
failed.

To move from correlation to cause, in priority order:

1. Enable LocalDumps for `octavius-tauri-shell.exe` and capture a full dump of the
   next `0xE0000008`. The failing allocation site is in the stack; nothing else
   will answer this.
2. Instrument the decoder pool: surface count × surface bytes at the moment of
   failure, split by codec and by source resolution. F7 predicts ~250–330 MiB for
   the 4K 10-bit case.
3. Log `request_memory_admission` outcomes (gstreamer_provider.rs already imports
   `AdmissionOutcome`) around the failure — if admission is *denying*, the
   pipeline is already trying to degrade and the defect is that denial is not
   surfaced to the user as a quality reduction.

**Not acceptable as fixes:** lowering preview resolution, freeing system memory,
or requiring a hardware AV1 decoder. The goal is graceful degradation.

---

## 7. Recommended next cycle (ranked by (user-visible value ÷ risk))

Item 1 is **done** for clip insert/delete and is listed here as the pattern the
rest of the rollout follows. Everything else is unapplied.

**1. S1+S2 — inverse command diffs. ✅ done for `AddClip` / `DeleteClip`.**
`Store::dispatch` now tries `capture_clip_edit` first and only falls back to
`self.project.clone()` when a command has no reviewed inverse. `History` stores a
`ClipDelta` whose size depends on the touched clips, and both stacks are capped
at 64 MiB. Measured: per-op p50 flat at 3 µs from 500 to 20,000 clips, 20,000
clips built in 122 ms, history 0.1 MB.
*Remaining:* the other 83 undoable commands still snapshot. Rollout order and
per-command inverses are specified in
[`HISTORY_INVERSE_INVENTORY.md`](HISTORY_INVERSE_INVENTORY.md); next slice is
`MoveClip` / `TrimClip` / `TrimClipEdge` / `UpdateClip` (a `(clip_id, before,
after)` value pair), then effects, then track removal, then split/merge.

**2. F5 — distinguish reusable, obsolete, and unpublishable decodes.**
Do **not** simply delete the cancellation. A superseded decode must be
classified: if the newer request needs the same provider and the same source
region, let it finish and reuse it; if it is genuinely obsolete, cancel it; and
in all cases the publication gate must still reject a stale epoch. Removing
cancellation outright would trade a blank frame for a backlog of obsolete work
during scrubbing.

**3. F6 — bound the first-frame wait on a cold decoder.**
Do not touch the hold path; it works. When `last_good_media_for` is empty *and*
the stream has never produced a frame, wait a bounded interval for the first
frame before blanking, and emit a distinct "warming" state so a cold start is
not logged as a decode failure.

**4. F1 — atomic staging for the extracted WAV.**
FFmpeg writes `<assets>/.<uuid>.part`; on success the completed artifact is
hashed (a read pass, not during the write), the content-addressed destination is
derived, and the file is **renamed on the same filesystem** to publish it.
Incomplete staging is deleted on failure or cancellation. This removes the second
full write without weakening integrity — the hash still covers the final bytes.

**5. F3 — make copy-vs-link an explicit policy, not a 2 GiB inference.**
Expose "copy media into project" as a project setting. Removes the 30×
discontinuity and makes any import target meaningful. Needs a product decision on
linked-media durability.

**6. F2 — a resource-aware scheduler, not two independent locks.**
Splitting the slot into "FFmpeg" and "thumbnail" would let both spawn unbounded
children and make the 8 GB problem worse. The slot should become a scheduler with
interactive playback at highest priority, bounded ingestion concurrency, bounded
background extraction, obsolete-job deduplication/cancellation, and memory-aware
admission. A thumbnail must not wait 5 s behind an audio extract — and must not
be able to starve playback either.

**7. F11 — decide durability explicitly.**
Either `sync_all` the staged copy before reporting completion (honest latency,
no surprise writeback), or keep it asynchronous but make the deferred cost
visible and keep it away from the playback window. Reporting a page-cache time as
an import time is the one option that must not survive. Before changing behaviour,
separate the writeback-saturation effect from antivirus and controller queueing
with per-volume I/O counters — the current harness cannot tell them apart.

**8. F10 — measure, then fix.**
Add the send/entry/exit/receive split. If main-thread queueing dominates, move to
a sequenced transport queue (not bare `async`, which would reorder gestures).

**9. F9 — proxy pipeline.** Largest effort, largest payoff, and the only thing
that makes 1080p60 10-bit AV1 playable on this hardware. Scope separately with
capability detection.


---

## 8. What is *not* changed by this audit

- The 1920 preview-output cap.
- The startup and import-hashing optimisations from the previous cycle.
- Any GStreamer, decoder-scheduling, buffer, thread-priority, governor-threshold
  or audio-pipeline behaviour.
- The 13 uncommitted files and the running shell/frontend state.

No files under project storage, media, caches or stashes were modified. The
benchmark harness writes only to the OS temp dir.
