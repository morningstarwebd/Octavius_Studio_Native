# Timeline Readiness & Project Media Lifecycle — investigation

Status: **investigation only.** No pipeline code changed by this document.
Companion: [`MEDIA_LIFECYCLE_ARCHITECTURE_AUDIT.md`](MEDIA_LIFECYCLE_ARCHITECTURE_AUDIT.md)
(defect register F1–F13, open preview issues O1–O5).

Focus (authorized order): timeline insertion & editing readiness → Project Media
progressive visibility → F2 media-preparation serialization → F3 copy/link
policy → audio/waveform decoupling.

Method: read the live production paths end-to-end; use the instrumentation that
already exists; record what is **measured**, what is **instrumented but not yet
captured**, and what is still **assumed**.

---

## 1. The pipeline as it exists today

```
picked file
  ├─ desktop drag/drop (File.path present)  ──► octavius_import_media
  │        (commands/media.rs:509)                ├─ is_large_video?  (media.rs:474)
  │                                              │     ≥2 GiB video → prepare_linked_video_import  (LINK, media_ops.rs:251)
  │                                              │     else          → project_ingest_source_timed (COPY, media.rs:302)
  │                                              └─ register_prepared_media → commit ADD_MEDIA_ASSET
  └─ <input type=file> (no path; harness/WebView picker) ──► octavius_ingest_blob_*
           (commands/media.rs:597–765, 1 MiB chunks → temp → ingest copy → probe)

Project Media (media library rows)   ← ADD_MEDIA_ASSET + UploadedFile row
  └─ thumbnail: octavius_extract_thumbnail   (ffmpeg, holds the GLOBAL media slot)
  └─ waveform/audio: octavius_extract_audio  (ffmpeg PCM WAV, holds the GLOBAL media slot)

Timeline insert
  addFileToTimeline / addVideoWithAudioExtraction / placeMediaDrop  (store/upload-store.ts)
    ├─ synchronous local dispatch  → clip VISIBLE + EDITABLE
    ├─ async native mirror (dispatchEditorCommands) → selectClip + seek + refreshNativePreviewNow
    │        → emits `timeline-preview-ready`
    └─ background audio companion (native extractAudio, else web decode) → `timeline-audio-ready`
```

Filed this phase: the user-visible milestones are already split — **insertion is
no longer blocked by the native mirror or by audio extraction** — but the native
import side still has one global serialization point and a size cliff.

---

## 2. Answers to the five questions

### Q1 — Why does inserting media take the time it does?

**Finding.** Insertion itself is now cheap and local-first. The TS store is
mutated synchronously by `dispatchEditorCommands`, so the clip is visible and
editable before the function returns; the native mirror (project/IPC) and preview
reveal run asynchronously (`upload-store.ts:652–696`). The comment records the
defect this replaced: *"Waiting on the native mirror before returning made a
15–20s project/IPC round trip look like a slow clip insertion."* The pre-dispatch
work is range/geometry math (`resolveMediaInsertionRange`, gap search) — O(clips
on the target lane), not I/O.

**Instrumented, not yet captured.** `upload-store.ts` emits
`[timeline-readiness] clip-visible-and-editable` and `… insertion-returned` with
`performance.now()` deltas, and `… native-mirror-ready` / `… audio-ready`. These
are `console.debug`; the app's diagnostic layer runs at **BASIC** level, so they
did not appear in the captured GUI `browserLog` (20 entries total). We therefore
have **no trustworthy insertion-latency number yet** — only the design claim.

**Implication.** The remaining insertion cost is dominated by whatever runs
*before* the synchronous dispatch: nothing heavy, because the probe/ingest
already happened at import. This should be closed by promoting those deltas to
real perf counters (see §4, item 1) before any optimisation work.

### Q2 — When does an imported asset become visible and usable?

**Finding.** Three distinct readiness points, deliberately decoupled:

1. **Row visible** — after `ADD_MEDIA_ASSET` + the `UploadedFile` row. The harness
   measures this end-to-end (`importMs`, blob path, 30 MB `clip663.mp4`):
   **f12a 5754 ms, f12b 6977 ms, f12c 4077 ms**. That is the *blob-chunk* path
   (1 MiB base64 IPC), not the desktop fast path.
2. **Clip visible + editable** — synchronous on insert (Q1).
3. **Pixels / audio** — async: the native mirror + snapshot rebuild + decoder
   open, then `timeline-preview-ready`; audio separately via `timeline-audio-ready`.

**Implication.** Visibility is already progressive by construction. The gap is
*measurement* of points 1 and 3 in the real desktop fast path (the harness cannot
exercise a drag/drop path payload), and the fact that the UI has no explicit
"preparing" state contract beyond the two events.

### Q3 — Which background tasks block insertion or editing?

**Finding.**
- Audio extraction does **not** block insertion: the video clip is placed first
  and the companion is built inside a detached `void (async …)()` IIFE
  (`upload-store.ts:812–825`). Native audio prep is attempted first; the web
  decode fallback has a 25 s watchdog (`:888`).
- **But** the native side still serializes: `octavius_extract_thumbnail`,
  `octavius_extract_audio`, `octavius_import_media` and `octavius_ingest_blob_finish`
  all take the **same** `import_slot` (`state/core.rs:145`; `lock_media_slot`,
  `media.rs:31–48`; taken at `:527`, `:731`, `:808`, `:828`). A 30 s audio
  extraction (`AUDIO_EXTRACT_TIMEOUT`, `media.rs:26`) blocks the next import's
  blob finish (and its own 45 s `MEDIA_SLOT_WAIT`) for up to 30 s.
- `register_prepared_media` also runs `sync_project_assets()` after registration
  (`media.rs:446–456`); measured **300–1300 µs** across the three GUI trials —
  not a bottleneck.
- Audio extraction is deduplicated by `(canonical_path, size, mtime, in, out)`
  (`media.rs:872–924`), so repeated inserts of the same range do not re-run ffmpeg.

**Implication.** Insertion/editing responsiveness is protected; **throughput
across concurrent imports is not.** The blocker is the shared slot, i.e. F2.

### Q4 — Why are media-preparation operations unnecessarily serialized? (F2)

**Finding.** One `Mutex<()>` (`import_slot`) guards four *cost classes*:

| Command | Cost class | Holds slot for |
| --- | --- | --- |
| `octavius_import_media` | disk copy + SHA-256 + ffprobe | seconds–minutes (file size) |
| `octavius_ingest_blob_finish` | disk copy + ffprobe | seconds (staged bytes) |
| `octavius_extract_thumbnail` | one ffmpeg seek/frame | ~bounded 10 s |
| `octavius_extract_audio` | full-clip ffmpeg encode | bounded 30 s |

There is exactly **one** lane, so a light thumbnail for asset B waits behind a
heavy encode for asset A. The slot is also used as a contention probe
(`try_lock` at `media.rs:525`) for the `under_contention` import metric — so it
is doing double duty as a metric signal, not only mutual exclusion.

**Recorded measurement channel (already exists, underused).**
`ImportPerfCtx` (`media.rs:360`) already reports, via
`ImportSample` → `preview_perf::record_import` (`media.rs:408–427`, log
`media_import "import stage timings"`): `dedupe_result`, `under_contention`,
`bytes`, `slot_wait_us`, `hash_us`, `copy_us`, `probe_us`, `commit_us`,
`total_us`. **`slot_wait_us` is the direct F2 signal** — it is exactly the time an
operation lost to the shared lane.

**Caveat (honest):** the GUI harness imports through `setFileInputFiles`, which
yields no `File.path`, so it takes the **blob** path and logs only
`project asset sync`, not `import stage timings`. The F2 `slot_wait_us` metric has
therefore not yet been captured under contention; it must be exercised with two
concurrent native imports.

### Q5 — When should files be copied versus linked, and at what cost? (F3)

**Finding.** The rule is a size cliff, not a policy:

```
is_large_video(path) = is Video && size >= MAX_BLOB_UPLOAD_BYTES  (2 GiB, models.rs:119)
  true  → prepare_linked_video_import   (LINK:  no hash, no copy; probe in place)
  false → project_ingest_source_timed   (COPY:  hash source + copy into project storage + probe)
```

Costs:
- **COPY**: O(size) read+write for the copy **plus** O(size) for the SHA-256 of
  the source (the hash is threaded through, so the stored copy is not hashed
  again). A 1.9 GiB clip is fully duplicated into project storage.
- **LINK**: O(1) bytes, but the project now depends on an external file that can
  be moved/deleted, and there is no content identity (no dedupe across re-imports).
  The edges are validated (`prepare_media_import` bails if a linked asset has no
  video stream, `media_ops.rs:306–308`).

**Implication.** The 2 GiB threshold is arbitrary relative to disk cost and to
the user's intent (some users want a self-contained project; some want to avoid
duplication). It is a real cliff: 1.99 GiB duplicates, 2.01 GiB links.

---

## 3. Cross-cutting: F1 (audio / waveform)

`octavius_extract_audio` (`media.rs:819–1047`) re-encodes the source audio to a
**PCM WAV in a temp file**, then ingests it into project storage — the "double
write" (temp WAV + stored copy) and full-clip PCM the register already measured
at **5.4 s / 242 MiB**. The UI passes the clip's `sourceRange`, so a trimmed
insert already reduces the encode range, but a full-clip video still produces the
whole audio track as PCM. Dedup by source fingerprint prevents repeat work.
Waveform generation reads this full WAV.

---

## 4. Recommended next interventions (ordered, minimal, no scheduler)

1. **Close the measurement gap first (small).** Promote the existing
   `[timeline-readiness]` deltas to real perf counters surfaced through
   `octavius_preview_diag` / the perf snapshot (`clip-visible-and-editable`,
   `insertion-returned`, `native-mirror-ready`, `audio-ready`), and capture
   `slot_wait_us` under **two concurrent native imports**. Optimising insertion or
   the slot before it is visible is speculative.
2. **Split the media slot (F2, medium, narrow).** Keep one **heavy** lane for
   copy/probe (import + blob finish) but give **light ffmpeg** work (thumbnails,
   audio extraction) its own bounded lane, so they stop blocking imports and each
   other. Preserve the `under_contention` signal without overloading mutual
   exclusion.
3. **Replace the copy/link cliff (F3, medium).** Make copy-vs-link an explicit,
   policy-driven decision (e.g. link by default above a small threshold with an
   integrity/liveness check, copy-on-demand), instead of a hard 2 GiB cut.
4. **Decouple audio/waveform (F1, medium).** Extract only the range the timeline
   uses by default, stream temp→store without a second full-file copy, and build
   the waveform from a downsampled sidecar rather than the PCM master.

Explicit non-goals: no task-scheduler framework, no new dependency, no decoder or
preview redesign. Each item is independently shippable and measurable.

---

## 5. What is measured vs assumed (honesty ledger)

| Claim | Status |
| --- | --- |
| Insertion is local-first; native mirror is async | **code-evidenced** (`upload-store.ts:652–696`) |
| Audio extraction does not block insertion | **code-evidenced** (`upload-store.ts:812–825`) |
| Global slot serializes 4 cost classes | **code-evidenced** (`media.rs:527/731/808/828`) |
| Copy/link cliff is 2 GiB | **code-evidenced** (`models.rs:119`, `media.rs:474`) |
| `sync_project_assets` post-import cost | **measured** 300–1300 µs (3 trials) |
| Import end-to-end (blob path, 30 MB) | **measured** 4.1–7.0 s (3 trials) |
| Insertion latency (visible/editable) | **measured** (§6.2): editability 0.2–2.2 ms, sync insert 2.6–6.0 ms, async mirror 46–543 ms |
| F2 `slot_wait_us` under contention | **measured** (§6.1): concurrent import wait ≈ holder's hold; 1.08–1.40 s behind a long audio extraction (5–7× its own work) |
| F1 5.4 s / 242 MiB full-clip WAV | prior audit measurement, not re-run here |
| Extracted WAV bytes ∝ requested range | **measured** (§9.4): 30 s → 5 760 078 B, 10 s → 1 920 078 B (192 000 B/s + 78-byte header) |
| Companion `trim` is media-relative, not source-relative | **measured** (§9.4 GUI full insert; §9.3 unit) — fixed in Item 4A |

Open preview issues O1–O5 (see the audit register) are unchanged and do not block
this track.

---

## 6. Runtime measurements — Item 1 instrumentation slice

Instrumentation added (no pipeline behavior change):

- `apps/desktop/src-tauri/src/media_slot_metrics.rs` — bounded rings + a
  `SlotTimer` RAII (WAIT vs HOLD vs total, `ok`, correlation id) and p50/p95/max
  summaries. 3 unit tests (in-module) pass.
- All four slot holders wrapped with the timer: `octavius_import_media`,
  `octavius_ingest_blob_finish`, `octavius_extract_thumbnail`,
  `octavius_extract_audio`. The mutex, its 45 s budget and the lock scope are
  unchanged.
- New commands: `octavius_media_slot_metrics`, `octavius_timeline_metrics`,
  `octavius_record_timeline_metric`, `octavius_media_slot_metrics_reset`.
- `upload-store.ts` — timeline milestones promoted out of suppressed
  `console.debug` into `console.log` + the native ring.

Harness: `item1-contention.mjs` drives the real shell over raw CDP and uses
**native file-path commands** (`octavius_import_media`), not the blob path.
Workloads: U1 uncontended import; C1 two concurrent imports; C2 a long audio
extraction vs two later imports; C3 a thumbnail vs an import; T1 a real
Project-Media double-click insertion. Three runs (29 MB `clip663.mp4`).

### 6.1 Shared media slot — WAIT vs HOLD (µs; per-run p50, 3 runs)

| Workload | op | wait p50 | hold p50 | wait/hold |
| --- | --- | ---: | ---: | ---: |
| U1 uncontended | import (fresh copy) | 0 | 683 719 | — |
| U1 uncontended | import (dedupe) | 0–2 | 226 354–280 284 | — |
| C1 two imports | import | **215 862** | 216 249 | ~1.0× |
| C1 two imports | import | 226 823 | 221 707 | ~1.0× |
| C1 two imports | import | 217 539 | 215 767 | ~1.0× |
| C2 audio vs import | **audio_extract** | 0 | **1 598 641** | — |
| C2 audio vs import | **audio_extract** | 1 | **1 284 159** | — |
| C2 audio vs import | **audio_extract** | 1 | **1 152 875** | — |
| C2 audio vs import | import | **1 398 698** | 206 492 | **6.8×** |
| C2 audio vs import | import | **1 079 449** | 235 648 | **4.6×** |
| C2 audio vs import | import | **1 153 760** | 205 816 | **5.6×** |
| C3 thumbnail vs import | thumbnail | 0 | 67 815–87 219 | — |
| C3 thumbnail vs import | import | 0–20 598 | 65 883–81 649 | ≤0.3× |

**Finding (material).** On the one lane, a concurrent operation's WAIT is
essentially the current holder's HOLD. Two concurrent imports serialize with a
**~0.22 s** wait (very consistent across runs). While an audio extraction holds
the slot, a concurrent import's wait is **1.08–1.40 s** — **5–7× its own ~0.21 s
of work** (≈82–87 % of its wall time is slot wait). Thumbnail contention is small
(≤0.02 s). Sample counts are small (1–2 per op per run; 3–6 total); the numbers
are reported raw rather than dressed as p95.

### 6.2 Timeline readiness — milestones (µs; 2 runs)

| Stage | run (cold insert) | run (warm insert) |
| --- | ---: | ---: |
| `local-mutation-and-editability` | 2 200 | 200 |
| `native-dispatch-sync` | 1 400 | 1 200 |
| `insertion-returned` (total synchronous) | **6 000** | **2 600** |
| `native-mirror-ready` (async) | 543 100 | 46 100 |
| `preview-reveal` | 546 700 | 48 400 |
| `audio-ready` | 431 500 | 197 200 |

**Finding.** Insertion-to-editable is **2.6–6.0 ms** — the local mutation is
sub-millisecond to ~2 ms and the synchronous IPC dispatch ~1 ms. The async
native mirror is **46 ms (warm) to 543 ms (cold)** and preview reveal adds ~1 ms
on top. Visual readiness is thus **~100× the editability latency**, but it is
**already off the insertion path**, exactly as designed. Insertion latency is
**not** caused by the media slot.

### 6.3 Decision

- The shared media slot **is a material bottleneck** for the
  audio-extraction-vs-import case (and serializes concurrent imports by
  ~0.22 s). Contention is **isolated to the heavy operations** — thumbnail
  contention is negligible, and insertion itself never touches the slot.
- **Item 2 (split the media slot into a heavy copy/probe lane and a separate
  bounded lane for light ffmpeg work) is justified by the evidence**, targeted
  at audio extraction vs import rather than broad concurrency.
- Insertion slowness is unrelated to the slot; any future insertion work should
  target the async native-mirror/snapshot path (46–543 ms), not the mutex.

Instrumentation overhead: the timers add one `Instant::now()` pair and a
`Vec` push per operation (operations are seconds-scale), and the ring is capped
at 512; the read path is off the hot path. No behavioral change.

---

## 7. Item 4 overlap — audio pipeline inspection (no changes made)

Inspected before separating the lane, per the Item 2 brief. This is a
description of the pipeline as it exists, not a proposal to change it.

### 7.1 Full-clip PCM generation

`octavius_extract_audio` (`apps/desktop/src-tauri/src/commands/media.rs`) runs:

```text
ffmpeg -ss <in_ms> -to <out_ms> -i <src> -vn -c:a pcm_s16le -ar 48000 -ac 2 <temp>.wav
```

- Output is **uncompressed 48 kHz stereo PCM** (192 000 B/s ≈ **11.5 MB per
  minute**). The 11-minute `clip663.mp4` produced a **127 155 726-byte**
  (121 MiB) WAV in the Item 1 run.
- The UI passes the clip's `sourceRange`, so a trimmed insert already narrows
  `-ss`/`-to`; a **full-clip** video still produces the entire audio track.
- The encode is bounded by `AUDIO_EXTRACT_TIMEOUT` (30 s) and cancellable via
  the child-wait loop.

### 7.2 Temporary-file writes + content-addressed copy (the "double write")

1. ffmpeg writes `<uuid>.wav` under `%TEMP%/octavius-audio-extract/`.
2. `project_ingest_source` → `ingest_media_file_as_timed` read-streams that WAV
   **once** into a project-local staging file while computing SHA-256, then
   `rename`s it to `<hash16>.wav` in the project `assets/` directory.
3. The temp WAV is deleted immediately after the ingest returns.

So the audio bytes are physically written **twice** (ffmpeg temp + staged copy)
and read once more for hashing (same pass as the staged write). The stored copy
is the canonical `native_path`; the temp file is transient and never registered.

### 7.3 Deduplication

- Fingerprint stored in the asset's `probe.extracted_from`:
  `(canonical_source, source_size, source_mtime_ns, in_ms, out_ms)` plus the
  PCM format fields.
- On a hit the command returns the existing asset **without invoking ffmpeg**
  (the store scan is the only work).
- The check runs before ffmpeg and after the audio lane is held. Because the
  audio lane is a mutex, two identical extractions cannot both miss and
  double-encode: the second sees the first's registered asset.

### 7.4 Waveform dependencies

- Waveform peaks are a **separate** cache (`AppState::waveform_peaks`) built on
  demand by `commands/audio.rs` from the stored audio asset.
- Extraction produces the **whole** stored WAV up front; waveform readiness
  therefore depends on extraction + ingest + registration completing. Range-
  limited extraction would break this dependency (a partial WAV cannot back a
  whole-clip waveform), so it is **not** part of Item 2.

### 7.5 Consequence for Item 4

The lane split does **not** require any change to PCM length, the temp→store
copy, dedupe, or waveform generation. Those remain separately measurable
candidates (see §3 and §4 item 4): range-limited extraction, streaming
temp→store without a second full-file write, and lazy/partial waveforms.

### 7.6 One concurrency hardening required by the split

Before Item 2, the single slot made concurrent ingests impossible. Separating
the lanes makes an audio-extraction ingest and an import ingest overlap. The
staging filename was `pid + SystemTime nanos`; on Windows the clock can return
the same nanosecond to two threads, which would collide on the staging path.
`asset_store::ingest_media_file_as_timed` now appends a process-wide atomic
sequence to the nonce (`next_staging_nonce`), so uniqueness is exact rather
than probabilistic. Covered by
`asset_store::tests::staging_nonces_are_unique_even_within_one_clock_tick`.

---

## 8. Item 2 results — separate bounded audio-extraction lane

Item 2 removes the measured coupling in §6.1 by moving **full audio extraction**
off the heavy copy/probe slot onto its own bounded lane. It is a targeted lane
split, not a scheduler: no queue, no priority policy, no new thread pool.

### 8.1 Implementation (source)

| Piece | Change |
| --- | --- |
| `state/core.rs` | New `audio_extract_lane: Mutex<()>` (bound = **1** extraction) next to the unchanged `import_slot`. New `audio_cancel: AtomicBool` next to `import_cancel`. |
| `commands/media.rs` | `lock_bounded()` factored out of the old slot loop; `lock_media_slot()` (heavy) and `lock_audio_lane()` (audio) both use the same 45 s `MEDIA_SLOT_WAIT` budget and the same typed `media busy: …` error. `octavius_extract_audio` now takes `lock_audio_lane`; `import`, `blob_finish` and `thumbnail` stay on `lock_media_slot`. |
| Cancellation | `octavius_cancel_import` sets **both** tokens. Every operation resets/observes only its own token, so an overlapping import can no longer clear (or be cleared by) an audio extraction's cancel request. `project_ingest_source_with_cancel` / `import_stored_media_as_with_cancel` take the token as a closure. |
| Diagnostics | `OCTAVIUS_AUDIO_LANE=heavy` pins extraction back to the heavy slot **in the same binary**, so the before/after below is a true A/B on identical code. Default (unset) is the audio lane; no production path reads the variable except this check. |
| Staging hardening | See §7.6 (process-wide `next_staging_nonce`). |

The lock scope, the 30 s ffmpeg deadline, the temp-file cleanup, the dedupe
fingerprint and the waveform path are unchanged. Thumbnails deliberately stay on
the heavy lane — §6.1 measured their contention at ≤ 0.02 s, so there is no
evidence to justify moving them.

### 8.2 Tests

| Suite | Result |
| --- | --- |
| `commands::media::media_budget_tests` | **4/4** — incl. `audio_lane_is_bounded_and_independent_of_the_heavy_slot` (held heavy ≠ blocks audio, held audio ≠ blocks heavy, second audio acquire fails with the typed error after honouring its budget) and `explicit_cancel_token_is_honoured_before_ingest` |
| `media_slot_metrics::tests` | **4/4** — incl. `begin_on_records_the_explicit_lane` (A/B label continuity) |
| `asset_store::tests` | incl. `staging_nonces_are_unique_even_within_one_clock_tick` |
| F5 `still_acquisition` | **12/12** |
| F12 `ner-decoder --lib` | **96 passed / 2 ignored** |
| F6 `octavius-gpu` lib + `executor_test` | **17/17 + 51/51** |

These are unit/integration results only. They establish the lane algebra, the
cancel routing and the nonce, **not** that the runtime behaves.

### 8.3 GUI runtime evidence (real shell, native file-path commands)

Harness: `item2-contention.mjs` over raw CDP against the real Tauri shell, same
binary for both arms, fresh WebView2 profile each launch. Workload C2 extracts
the full audio of the 11-minute `clip663.mp4` and then starts two native imports
(`clip.mp4` 2 s, `clip663.mp4` 30 MB) while the encode is in flight.

**A/B, official runs (µs):**

| C2 sample | BEFORE (`-AudioLane heavy`) | AFTER (default) |
| --- | ---: | ---: |
| `audio_extract` WAIT / HOLD | 3 / **1 174 529** | 3 / **1 261 160** |
| import #1 WAIT / HOLD | **968 352** / 65 421 | **0** / 66 443 |
| import #2 WAIT / HOLD | **827 547** / 207 375 | **0** / 239 890 |
| C2 wall | 2 101 ms | 1 911 ms |
| all outcomes `ok` | yes | yes |

A corroborating earlier BEFORE run (`item2-before-1796347859220.json`) showed the
same shape: audio hold 1 635 708 µs, imports waited 1 231 468 / 1 636 385 µs.

**Fresh 8-cycle focused pair** (same script, no prior harness load on the shell):

| | BEFORE (heavy) | AFTER (audio lane) |
| --- | ---: | ---: |
| audio holds (8 cycles) | 1.26–4.82 s | 1.13–1.55 s |
| import wait, every cycle | **0.93–4.62 s** (both imports) | **0 / 0 µs** (every cycle) |
| import hold, every cycle | 65–369 ms | 73–281 ms |
| cycle wall / audio hold | 1.09–1.27× | **1.003–1.006×** |
| all outcomes `ok` | 8/8 | 8/8 |

The wall/hold ratio is the clean derived result: before, the two imports added
**9–27 %** to the audio-extraction critical path; after, they add **~0.5 %**
(≈5 ms) and the encode is the whole critical path. Note the random `in_ms` makes
each cycle's encode a different length, so raw cycle-wall averages are not
comparable — the ratio is.

**Lane bound (2 concurrent extractions):** BEFORE both land on `heavy`, second
waits 1 070 581 µs (bounded); AFTER both land on `audio`, second waits
1 070 163 µs, holds 1 147 559 + 1 063 149 µs, both `ok`. The split **did not
weaken the bound**: still exactly one audio extraction at a time.

**Cancellation:** `octavius_cancel_import` mid-encode → `ffmpeg audio extraction
cancelled`, slot `ok=false`, hold 144 577 µs, `%TEMP%/octavius-audio-extract`
empty afterwards, no stray `ffmpeg`. **Failure:** non-media file → ffmpeg exit
code surfaced, `ok=false`, temp dir empty. Both arms behave identically.

**Timeline/playback (official runs, clip663 inserted via real UI):**

| Stage | BEFORE | AFTER |
| --- | ---: | ---: |
| local editability | 1 500 µs | 1 700 µs |
| native dispatch sync | 1 300 µs | 1 200 µs |
| insertion returned | 5 300 µs | 6 300 µs |
| native mirror ready | 900 ms | 738 ms |
| preview reveal | 903 ms | 741 ms |
| audio ready | 1 762 ms | 1 794 ms |
| playback baseline | 29.19 fps, 0 dropped | 29.33 fps, 0 dropped |
| playback during extraction | 29.05 fps, 0 dropped, 1 underrun | 28.37 fps, 0 dropped, 1 underrun |

Playback differences are inside the noise of a 2–3.5 s window polled at 25 ms;
the single `live-underrun` event appears in **both** arms, so it is not caused by
the lane split. No insertion-stage regression (±1 ms).

**Resource comparison (fresh pair, `typeperf` 1 s, external `Get-Process`):**

| Counter | BEFORE | AFTER | Reading |
| --- | ---: | ---: | --- |
| system CPU % avg / max | 39.0 / 70.9 | 32.9 / 41.7 | less total wall time in the same work |
| disk B/s avg / max | 92.5 MB / 223.6 MB | 172.4 MB / 259.9 MB | genuine overlap: copy and encode now run together |
| available MB avg / min | 1 446 / 1 278 | 1 440 / 1 410 | no memory regression; higher floor |
| shell CPU % avg / max | 35.4 / 87.7 | 59.2 / 93.3 | expected from overlap |
| shell WS avg / peak | 185.4 / 189.3 MB | 195.2 / 198.8 MB | flat (~+5 %) |
| shell private avg | 131.4 MB | 129.6 MB | flat |
| ffmpeg peak WS | 21.2 MB | 21.2 MB | identical encode |

Window caveat: the AFTER run's cycles are shorter, so its resource window is
12 s vs 24 s before. That makes the *averages* weighted differently; the
comparison is valid for peaks/regressions, not for "total energy saved".

### 8.4 Acceptance criteria

| # | Criterion | Result |
| --- | --- | --- |
| 1 | Long extraction no longer blocks the heavy import lane | **pass** — import wait 968/827 ms → 0/0 µs; 8/8 focused cycles at 0 |
| 2 | Concurrent import correct | **pass** — all imports/audio `ok`, assets registered, dedupe intact |
| 3 | Concurrency bound documented | **pass** — one extraction at a time (mutex), 45 s typed failure; 2-concurrent runtime test |
| 4 | No starvation / playback regression | **pass at this weight** — 0 dropped frames both arms; CPU/disk increase is the overlap, not a stall; no priority QoS |
| 5 | No temp leaks / asset corruption | **pass** — temp dir 0 after success, cancel and failure; no stray ffmpeg |
| 6 | Item 1 metrics operational | **pass** — timers/report still record all four ops; new `lane` field populated |
| 7 | F5/F6/F12 green | **pass** — 12/12, 17/17 + 51/51, 96/2-ignored |

### 8.5 Limitations (stated, not hidden)

1. **Lock coupling removed, resource coupling not.** Disk and CPU are still
   shared. The AFTER disk rate doubles because the copy and the encode now truly
   overlap; on a saturated disk the import can slow again. There is no I/O
   priority or QoS.
2. **The lane is a mutex, not a scheduler.** A second extraction waits up to
   45 s then fails with a typed error. There is no queue, ordering or fairness
   policy — intentional for Item 2.
3. **Audio extraction is still the long pole.** The split does not shorten the
   encode (1.1–1.6 s for the 11-minute clip); it unbinds it.
4. **Reporting nuance:** `slot_report.per_op` uses each op's *default* lane
   label, so a `-AudioLane heavy` run shows `heavy` only in `slot.raw[].lane`.
   `slot.raw[].lane` is the authoritative per-sample value.
5. **Sample weight:** one machine, 8 focused cycles, 24/12 one-second resource
   samples. No p95 is claimed from these counts; `live-underrun` is a cumulative
   counter (only its final value is comparable), and playback was exercised via
   transport + frame counters, not through an audio output device.
6. The first AFTER focused run was taken on a shell already aged by a prior
   harness (WS 563–618 MB) and showed 4–5 s holds; the fresh pair above is the
   one used. The confound is recorded rather than averaged away.

### 8.6 Should Item 4 be implemented next?

**Yes.** Item 2 makes the audio encode non-blocking, which removes the reason to
avoid it — but the encode itself is still the dominant audio cost, and the
storage is still full-rate PCM: 192 000 B/s ≈ 11.5 MB/min, written twice
(ffmpeg temp → content-addressed copy) and hashed in a third pass, with the
waveform blocked on the whole file.

**Attribution correction.** The **13 WAVs / 1 646 717 814 bytes** in the fresh
AFTER project were generated by the *Item 2 harness* (`item2-focused.mjs`),
which calls `octavius_extract_audio` with a **random `in_ms` and `out_ms: null`**
on every cycle to create distinct contention loads. That is not the product
path: `upload-store.ts` always passes a finite `sourceOutMs`
(`resolveMediaInsertionRange`, default = the full source duration), so a
full-clip insert legitimately stores the entire track once and identical
re-inserts dedupe. The bytes in that project are therefore **not** all
redundant — different source ranges are different audio. Item 4A concerns the
*correctness* of a bounded range, not deleting legitimate ones. See §9.

With the lane split landed, Item 4A (correct range-limited extraction), then
Item 4B (single-pass temp→store) and Item 4C (waveform decoupling) are the next
measurable wins, followed by Item 3 (copy/link policy). F3 was **not**
implemented.

---

## 9. Item 4A results — range-limited extraction, correct timebase

### 9.1 What was already true, and what was actually wrong

The ffmpeg command **already** extracts only the requested window: with
`-ss <in> -to <out>` before `-i`, ffmpeg treats `-to` as an **input** bound
(absolute source time). A direct probe of `-ss 5 -to 10 -i clip663.mp4`
produced exactly **5.000 s**, not 10 s, confirming the semantics. The UI also
always supplies a finite `out` (`resolveMediaInsertionRange` defaults to the
full source duration), so `out_ms: null` is a legacy/diagnostic form, not the
product path.

The real 4A defects were therefore **not** "the encode ignores the range":

1. **The companion clip wrote the source in-point into `trim`.** The WAV is a
   slice starting at `in_ms`, but the audio clip carried
   `trim = { from: sourceInMs, to: sourceOutMs }`. Every consumer interprets
   `trim.from` as an offset into the clip's media:
   - `rust/export/crates/audio/src/lib.rs` (legacy mixer) slices at `trim.from`;
   - `AudioSession::prepare_dry_clip` decodes from `trim.from`;
   - `audio-waveform.tsx` uses `trim.from` as the waveform window start.

   For a trimmed insert (`in_ms > 0`) all three seek `in_ms` **into a file that
   already starts at `in_ms`** → shifted/truncated audio and a blank/short
   waveform. Full-source inserts (`in_ms = 0`) masked the bug.
2. **An explicit empty/reversed range was accepted.** `Some(0)` (and any
   `out <= in`) fell through to "to end", and an empty range could still produce
   a zero-length WAV that entered the asset store.

### 9.2 Implementation

| File | Change |
| --- | --- |
| `apps/editor-ui/src/store/extracted-audio-window.ts` (new) | Pure `resolveExtractedAudioWindow`: display stays aligned to the video; `trim.from = 0`; `trim.to = min(probed WAV duration, display span)`; `sourceDuration` = probed WAV duration; `insertionIn = 0`, `insertionOut = trim.to`. |
| `apps/editor-ui/src/store/upload-store.ts` | The audio companion now takes `display`/`trim`/`sourceDuration`/`insertion*` from that function instead of the source range. The **video** clip keeps its source-time trim (its media is the original file). |
| `apps/desktop/src-tauri/src/commands/media.rs` | `resolve_audio_extract_window`: rejects non-finite values and explicitly empty/reversed windows with `audio extraction range is empty: …`; normalizes a zero start to `None` so byte-identical ranges share one dedupe fingerprint; `has_out` is now `out_ms.is_some()`. Validation runs before any lock. |

Why this shape: `trim` stays one canonical property owned by the clip, now
expressed in the clip's real media timebase. The video and audio clips then
agree on **display** geometry while each trim is relative to its own file —
which is exactly what `computeTrimEdge`'s linked-partner delta and
`silence-apply`'s split arithmetic already assume.

### 9.3 Tests

| Suite | Result |
| --- | --- |
| `tests/extracted-audio-window.test.ts` (new) | **7/7** — full insert unchanged; trimmed insert `trim = 0..30 s` (not `10..40 s`); short/long probed WAV clamping; unprobed fallback; degenerate span; `trim.from` always 0 |
| `tests/native-audio-split-contract.test.ts` | **8/8** — added "companion trim is WAV-relative, never source-relative" |
| `commands::media::media_budget_tests` | **5/5** — new `audio_extract_window_normalizes_and_rejects_empty_ranges` (bounded, zero-start, open-end, empty, reversed, NaN, ∞) |
| `apps/editor-ui` `tsc --noEmit` | exit 0 |
| `apps/editor-ui` full node suite | **3 889 tests, 3 888 pass, 1 fail** — the failure is the pre-existing `webgpu-preview-contract` detach-payload assertion, unmodified in the working tree and unrelated to this change |

The TS tests are behavioral (they call the real function), not source greps,
for the window math; the contract test only pins that the companion uses it.

### 9.4 Runtime evidence (real shell, native file-path commands)

Shell rebuilt (`D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`,
2026-12-04 14:43), UI bundle rebuilt (`apps/editor-ui/out`), fresh WebView2.

**Bounded ranges (`clip663.mp4`, 663 s source):**

| Request | Stored WAV | Probed duration | Cold wall | Media rows added | Temp files after |
| --- | ---: | ---: | ---: | ---: | ---: |
| `in=60 s, out=90 s` | **5 760 078 B** | 30 000 ms | 1 193 ms | +1 | 0 |
| `in=120 s, out=130 s` | **1 920 078 B** | 10 000 ms | 163 ms | +1 | 0 |

Bytes are exactly **192 000 B/s + a 78-byte WAV header**: 5 760 000 = 30 × 192 000;
1 920 000 = 10 × 192 000. The range, not the source length, determines the file.

**Dedupe / distinctness:**

- Identical repeat `(60 s, 90 s)` → same asset id, **6 ms**, **+0** media rows,
  no second ffmpeg run (cold was 1 193 ms). Duplicate extraction operations: 0.
- A different range `(120 s, 130 s)` → a different asset id (correct: different
  audio content is legitimately a different asset).

**Range validation:**

| Request | Result |
| --- | --- |
| `in=10 s, out=10 s` | typed error `audio extraction range is empty: in_ms=10000.000 out_ms=10000.000`, no asset |
| `in=30 s, out=10 s` | same typed error, no asset |
| `in=0.5 s, out=null` (`clip.mp4`) | **1 500 ms / 288 078 B** — open-ended form still works (`in` → end) |

**Waveform on the 30 s asset (`octavius_audio_waveform_peaks`, 64 buckets):**

| Window start | Buckets | Non-zero buckets | Decode |
| --- | ---: | ---: | ---: |
| `0 s` (new mapping) | **64** | **64** | 205 ms (first, generated) |
| `60 s` (old source-time trim) | **0** | **0** | 5 ms (cache hit) |

This is the bug made visible: with the old companion trim, the waveform asked a
30 s file to start at 60 s and drew nothing.

**GUI drop (full-source `clip663.mp4` through the real media row):**

| Field | Video clip | Audio companion |
| --- | --- | --- |
| `display` | `{0, 663000}` | `{0, 663000}` |
| `trim` | `{0, 663000}` | `{0, 663000}` (WAV-relative) |
| `sourceDuration` | 663 s | 663 s (probed WAV) |
| `insertionIn` | 0 | 0 |
| `volume` | 0 (muted) | 100 |
| `linkGroupId` | same | same |

Companion appeared **4 166 ms** after the drop. Milestones: editability 2.4 ms,
sync dispatch 1.9 ms, insertion returned **9.1 ms**, native mirror 1.783 s,
preview reveal 1.787 s, audio-ready **3.254 s**. All six GUI checks passed
(`trim.from === 0`, trim matches display span, source is the WAV duration,
`insertionIn === 0`, display aligned to video, video muted).

### 9.5 The six requested outcomes

| # | Outcome | Result |
| --- | --- | --- |
| 1 | WAV bytes per source / per clip range | **192 000 B/s exactly**, proportional to `out - in`; 30 s → 5.76 MB, 10 s → 1.92 MB |
| 2 | Duplicate extraction operations | **0** for an identical range (same id, 6 ms, +0 rows) |
| 3 | Temp + persistent bytes written | temp **0** after every run; one content-addressed copy per distinct range (5.76 MB / 1.92 MB) |
| 4 | Audio extraction duration | 30 s → **1 193 ms** cold / 163 ms for 10 s; dedupe 6 ms |
| 5 | Time until waveform visible | first 64-bucket window **205 ms** after the asset exists; later windows **5 ms** cached. End-to-end "audio-ready" after a drop was 3.254 s (extraction + ingest + probe + mirror) |
| 6 | Audio sync / playback correctness | companion `trim 0..span`, display aligned to video, linked group intact; mixer/AudioSession/waveform all read the same asset-relative window. **No hardware A/V measurement** (null sink) — see limitations |

### 9.6 Limitations

1. **The trimmed-insert GUI path is now verified (§9.8)**, with one unresolved
   placement anomaly recorded there. The full-source drop alone would only
   prove no regression (`in = 0` coincides with the old behaviour); the
   `10 s → 20 s` source-range drop is what exercises the new timebase.
2. **No audio-device A/V sync measurement.** The sink is `NullSink` headless;
   correctness here means "all consumers read the same window", not "the
   speaker output matched the video".
3. **`recovery: "full"` can still expand the video past the audio epoch.**
   Soft bounds (`insertionIn/Out`) keep the linked pair aligned; the explicit
   "full" recovery clamp can reveal video before the extracted audio starts
   (the audio then clamps at 0). Re-extracting on expansion is the correct
   future behaviour, not part of 4A.
4. **Auto-cut analysis starts at asset zero.** `measureClipSpeechWindows`
   analyzes the whole stored asset; for the companion's initial window that is
   correct, but a post-insert trim needs an explicit analysis offset.
5. **Disk/CPU coupling is unchanged** (Item 2 §8.5) and the encode itself is
   still the long pole.

### 9.7 4B / 4C investigation (not implemented)

**4B — single-pass storage.** Before 4B, ffmpeg wrote a temp WAV, then
`project_ingest_source_with_cancel` read it once into a project staging file
while hashing, then renamed. That is one full **extra write** per asset
(5.76 MB for 30 s; ~127 MB for a full 11-minute track). 4B points ffmpeg's
output at the staging path directly and hashes the staged bytes before the
rename, preserving content-addressed naming, hash-before-publish, cancel
cleanup, and the "temp never registered" invariant. The saving is **one
full-file write per extraction** (the avoided temp→staging copy, i.e. ≈the
file size in avoided shell-side writes) — **not** 50 % of total system I/O:
the ffmpeg child still writes the file once and the shell still reads it once
to hash. Implemented and audited; see §10 and §11.

**4C — waveform decoupling.** The waveform command decodes the whole stored WAV
once into a fine envelope (`decode_file_to_waveform`) and caches it; the first
window on a 30 s asset took 205 ms and scales with file length (the known
254 MB/663 s case previously aborted at a 128 MiB cap before the bounded
decode). Progressive availability requires generating peaks during
extraction/ingest or streaming the decode; it is independent of 4A and was not
changed. Note: the 4A waveform window is now correct, so 4C is purely a latency
problem, not a correctness one.

**Observation for 4B/4C:** the dedupe fingerprint compares requested
`in_ms`/`out_ms` as floats, so `60000` and `60000.0001` are different keys even
though the bytes are identical. Canonicalizing the window (e.g. rounding to a
source-frame/sample grid) belongs with 4B.

### 9.8 Manual trimmed-insert verification through the real UI

Gesture chain (no direct app-module calls):

1. `clip663.mp4` in the Project panel → **pointer drag** to the Source monitor.
2. Source transport: seek 10 s, **Mark In**; seek 20 s, **Mark Out**
   (`00:00:10:00` / `00:00:20:00`).
3. Source picture → **pointer drag** onto a real timeline track lane.

The Source monitor's drag payload carries `sourceInMs`/`sourceOutMs`;
`prepareMediaDrop` forwards it as the insertion range. Out = 20 s at 30 fps is
inclusive of frame N, so the selected window is **10.000–20.033 s** (10.033 s).

| # | Check | Result |
| --- | --- | --- |
| 1 | Select a source range with `in > 0` and finite `out` | **pass** — 10 s / 20 s |
| 2 | Drag the selection into the real timeline | **pass** — real lane drop |
| 3 | Companion `trim.from = 0` | **pass** — `0` |
| 4 | `trim.to` = WAV duration bounded by display span | **pass** — `10033` ms, `sourceDuration 10.033` |
| 5 | Waveform populated and aligned | **pass** — see below |
| 6 | Play / seek across the range | **pass** — 2.2 s window: 63 frames published, 0 dropped, `playing=1`; seek to the tail clamps at `10033` |
| 7 | Save / reopen keeps alignment | **pass** — serialize → disk → parse (see caveat) |

Video clip for the same gesture: `display {0, 10033.33}`, `trim {10000,
20033.33}`, `sourceDuration 663` — the source timebase is untouched.

**Waveform alignment (native peaks, 64 buckets):**

| Requested window | Returned `startSec` | Returned `endSec` | Buckets | Non-zero |
| --- | ---: | ---: | ---: | ---: |
| `0 … 10.033 s` (new, WAV-relative) | 0 | **10.033** | 64 | **64** |
| `10 … 20.033 s` (old source-time trim) | 10 | **10.033** | 64 | 64 (last 33 ms only) |
| `20 … 30.033 s` (beyond the asset) | 20 | 10.033 | 0 | 0 |

The old trim asks a 10.033 s file to start at 10 s, so it exposes only the final
33 ms; on the 30 s asset it returned **0 buckets**. The new window covers the
whole file.

**Save/reopen caveat.** A fresh project has no retained save path and
`octavius_project_save` is dialog-backed (single-use capability), so the native
Save-As dialog was not automated. The check exercised the same persistence
boundary without the dialog: `octavius_get_project` → JSON written to disk →
read back → `octavius_project_hydrate` (which runs `load_project_from_value`,
the parser used by file load). Audio trim, display, `sourceDuration`, link
group and video trim were **identical** afterwards and the WAV still existed.

**Placement anomaly (recorded, not attributed to 4A).** An earlier attempt used
the same gesture at 60 s/90 s after the timeline had been scrolled far from the
origin; both clips came back with `trim == display` and the companion was
full-source. That output cannot be produced by `resolveExtractedAudioWindow`
(it always writes `trim.from = 0`), and it affected the **video** clip equally,
so it is a placement/drop-target path issue, not the 4A window math. It did not
reproduce in the two controlled lane drops above. Next placement/track work
should reproduce it with a scroll offset; it is not a reason to change the
storage path, and it is not closed by this section.

**Verdict:** 4A acceptance is met on the real UI path (all seven checks). The
remaining item is the separate scroll/drop placement anomaly above; 4B can
proceed independently.

---

## 10. Item 4B results — single-pass audio storage

### 10.1 Objective

Remove the redundant full-file write on the audio-extraction path:

```text
before:  ffmpeg -> %TEMP%/octavius-audio-extract/<uuid>.wav
         -> read temp + write project staging copy -> rename to <hash16>.wav
after:   ffmpeg -> project staging .ingest-<pid>-<nonce>.wav
         -> read staging once (hash) -> rename to <hash16>.wav
```

### 10.2 Implementation

| File | Change |
| --- | --- |
| `rust/engine/crates/octavius-app/src/asset_store.rs` | New `allocate_ingest_staging` (unique, hidden, requested extension), `hash_staged_file` (streaming hash with a per-chunk cancel poll), and `publish_staged_file_timed` (hash → content-addressed dest → dedupe by hash+size → rename). New `AssetStoreError::Cancelled`. |
| `apps/desktop/src-tauri/src/commands/media.rs` | `octavius_extract_audio` no longer creates `%TEMP%/octavius-audio-extract` or a temp WAV; ffmpeg writes the staging file directly. Failure/cancel paths delete the staging file; publication hashes and renames in place. |
| `commands/media.rs` (subtask) | `canonical_audio_ms` + `audio_fingerprint_matches`: the window and its fingerprint are quantised to the millisecond grid ffmpeg actually encodes, and a `0`/absent start are equivalent so legacy `in_ms: 0.0` fingerprints still dedupe. |

The heavy `octavius_import_media` / blob-finish ingest paths are unchanged —
they copy an existing user file and have no temp to remove.

### 10.3 Invariants

| Invariant | Where |
| --- | --- |
| Hash-before-publish | `publish_staged_file_timed` renames only after the full read |
| No partial asset visible | staging is `.ingest-*`; never registered; renamed atomically |
| Cancel during encode + verification | child-wait token; `hash_staged_file` polls between chunks; pre-rename check |
| Failure leaves nothing | every error/cancel path `remove_file(&staging)` |
| Concurrent staging collision | `next_staging_nonce` (pid + atomic sequence) |
| Identical request → same asset | fingerprint dedupe + content-addressed rename |
| 4A window/trim contract | untouched; `resolve_audio_extract_window` runs first |
| Existing references/playback | `native_path` still `<hash16>.wav`; registration unchanged |

### 10.4 Tests

| Suite | Result |
| --- | --- |
| `octavius-app::asset_store` lib (incl. 4 new: alloc uniqueness, dedupe+rename, cancel cleanup, truncated restage) | **13 passed / 1 ignored** |
| shell `commands::media::media_budget_tests` (incl. new `canonical_audio_ms_…`, `fingerprint_matching_…`) | **7 passed / 0 failed** |
| `apps/editor-ui` `tsc --noEmit` | exit 0 |
| `apps/editor-ui` window + split tests | **15/15** |

### 10.5 A/B runtime (fresh project per binary, real shell)

Shell-process `Win32_Process` `WriteTransferCount`/`ReadTransferCount` delta
around each `octavius_extract_audio`, plus the observed presence of the legacy
temp WAV during the operation. Idle baseline (1.5 s): 4A ≈448/896 B, 4B ≈336/672 B.

| Case | 4A shell write | 4B shell write | 4A shell read | 4B shell read | 4A temp seen | 4B temp seen | 4A wall | 4B wall |
| --- | ---: | ---: | ---: | ---: | :---: | :---: | ---: | ---: |
| range 60–90 s (5 760 078 B) | 5 760 848 | **882** | 5 762 680 | 5 762 904 | yes | **no** | 300 ms | 202 ms |
| full source (127 296 078 B) | 127 296 849 | **771** | 127 298 685 | 127 298 685 | yes | **no** | 1 182 ms | 1 044 ms |
| dedupe repeat | ~0 | ~0 | ~0 | ~0 | no | no | 11 ms | 11 ms |

`float-noise` (`in=60000.0001, out=90000.0001`, same bytes as `60000/90000`):

| | 4A | 4B |
| --- | --- | --- |
| asset id | **different** (`f94d87bc…`) | **same** as `60000/90000` (`e1453540…`) |
| shell write / temp | 5 760 848 B / temp seen | 882 B / no temp |

Stored bytes: range 5 760 078, full 127 296 078, open-ended 288 078 — unchanged
by 4B. Cleanup after success, cancel and failure: **0** `.ingest-*` husks,
temp WAV count **0**, no stray `ffmpeg`; the project ended with exactly the
three distinct WAVs.

**What the numbers mean, stated narrowly:** 4B removes **one full-file write**
per extraction (the temp→staging copy): the shell's write bytes fell from
≈file-size to idle noise. The ffmpeg child still writes the file once in both
builds, and the shell still reads it once to hash, so the *read* is unchanged
and total extraction writes fall from ≈2× to ≈1× the file size — not "half of
all system I/O".

**Wall time is not claimed as an improvement.** A read-only audit re-ran the
A/B and the direction was mixed (range 258→670 ms, full 3269→2608 ms,
open-ended 152→268 ms); these are single samples dominated by ffmpeg and disk
cold-start. The **write reduction is the reproducible result**; the earlier
single-run wall-time percentages are withdrawn.

### 10.6 Limitations

1. `WriteTransferCount` is a kernel transfer-byte counter (logical, not physical
   sectors) and includes idle noise; the child ffmpeg writes are **inferred**,
   not measured (they are equal in both builds).
2. Wall times are single runs per case; no distribution.
3. The canonical-range change is a dedupe improvement, not a byte-path change;
   old fractional fingerprints keep matching, but a request on a *different* ms
   still extracts (correct — the bytes differ).
4. 4C (waveform latency), F3 (copy/link), the §9.8 placement anomaly and resource
   coordination remain outside this slice.
5. Handled cancel/failure leave no staging file, but a **hard process kill** is
   not an in-process error path. That case is closed by §11 (kill-on-close job
   object + boot sweep); the evidence is process termination, not physical
   power loss.

---

## 11. Item 4B production hardening (closure)

A read-only audit of §10 found four gaps the original report did not disclose.
This pass closes them without changing the accepted core (redundant-write
elimination, hash-before-publish and range/timebase compatibility are unchanged).

### 11.1 Changes

| # | Gap | Fix |
| --- | --- | --- |
| A | A hard-killed shell left ffmpeg running, which finished an orphaned `.ingest-*` | `process_lifecycle::assign_kill_on_close` puts every bounded ffmpeg child in a `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` job on Windows; `sweep_all_project_staging` reclaims dead-owner staging at boot behind a pid-liveness guard |
| B | "Cancel during hashing" was claimed but only tested when cancelled before the first chunk | `hash_staged_file` polls per chunk; new `publish_cancels_mid_hash_and_removes_staging` cancels after the first 1 MiB chunk and asserts cleanup |
| C | Dedupe trusted an existing destination by size alone | `destination_matches` hashes the existing file and compares to the staged hash; applied to both `publish_staged_file_timed` and `ingest_media_file_as_timed` |
| D | `asset_store.rs` was 840 lines against the 400-line ceiling | split, no behavior change: `asset_store.rs` (396), `asset_store/staging.rs` (292, includes the sweep), `asset_store/tests.rs` (374) |
| E | Unsupported wall-time %, the stale 50 % estimate, and the harness `videoMuted` field | corrected in §9.7/§10.5; the GUI harness now reads `clip.details.volume` |

Files: `rust/engine/crates/octavius-app/src/asset_store.rs`,
`.../asset_store/staging.rs`, `.../asset_store/tests.rs`,
`apps/desktop/src-tauri/src/process_lifecycle.rs` (new),
`apps/desktop/src-tauri/src/lib.rs`, `apps/desktop/src-tauri/src/commands/media.rs`.

### 11.2 Evidence

Tests (re-run on the hardened tree): `octavius-app::asset_store`
**18 passed / 0 failed / 1 ignored** (incl. mid-hash cancel, same-size-corrupt
destination on both paths, sweep live/self/dead classification, missing-dir
no-op); shell `media_budget_tests` **7 passed / 0 failed**; `editor-ui` `tsc`
exit 0; frontend window+split **15/15**.

Real forced termination (full-source extraction; kill the shell ~450 ms in):

| Observation | Result |
| --- | --- |
| ffmpeg processes after kill (max over 3 s) | **0** — child died with the shell (job object) |
| staging left by the crash | partial `.ingest-8304-…wav`, **71 827 456 B** (< 127 296 078 B full) |
| next boot sweep | `removed=1 kept_live=0 kept_self=0 skipped=127 failed=0`; husk **gone** |

`skipped=127` are content-addressed assets across all projects; the sweep never
touches them. Live-owner preservation is covered by the unit test
(`kept_live=1`), since a deterministic two-process race is not reproducible in a
single run.

Real UI regression (pointer drag, Mark In 60 s / Out 90 s → lane):
`trim {0→30033}`, video `trim {60000→90033.33}`, waveform 64/64 vs 0, reopen
identical — and the corrected `videoMuted` check now reports `true`.

### 11.3 Remaining limitations

1. Crash evidence is **process termination**, not physical power loss: a power
   cut can leave a husk that the next boot sweeps, but no fsync/durability
   guarantee is claimed for staged bytes.
2. Boot recovery treats an unopenable pid as gone; a same-user access-denied
   edge could (rarely) delete a live owner's staging. Our own children are
   openable, so this is theoretical.
3. If a dead pid is reused by another live process before the sweep, the husk
   survives until the next boot (retried).
4. Destination-integrity verification now reads the existing file on a dedupe
   hit, so dedupe is no longer purely metadata. This is deliberate (correctness)
   and within the same order as the hash pass ingest already performs.

---

## 12. Item 4C — windowed waveform generation

### 12.1 Objective and defect

The first waveform for a *range* must not require decoding the whole file. The
old `octavius_audio_waveform_peaks` did exactly that: on any cache miss it called
`decode_file_to_waveform`, which walks the entire file in 32 s windows, and only
then sliced the requested window out of the cached whole-file envelope. A 40 s
window of a 663 s track therefore paid for 663 s of decode.

### 12.2 Implementation

| File | Change |
| --- | --- |
| `rust/export/crates/audio/src/analysis/mod.rs` | New `decode_range_to_waveform(path, start_sec, end_sec, buckets_per_sec, cancel)`: decodes only the requested span in ≤32 s windows, folds each window straight to buckets, polls `cancel` between windows. Returns the level, sample rate and actual start. The proven whole-file `decode_file_to_waveform` is untouched. |
| `apps/desktop/src-tauri/src/commands/audio.rs` | Cache is now per **window**: key = asset identity + size + mtime + canonical window ms. On a miss it decodes only that window; the cached level covers only the window and is re-bucketed for any zoom. Added `wav_duration_secs` (header parse). Added per-window generation cancellation. |
| `apps/desktop/src-tauri/src/state/core.rs` | `waveform_generation: Mutex<HashMap<key, Arc<AtomicU64>>>` — a newer request for the same window bumps the generation and cancels the in-flight decode between windows. |
| `apps/desktop/src-tauri/src/tests/audio_waveform_tests.rs` | Updated for the window-scoped cache entry. |

No timeline UI change. The existing client/contract is unchanged.

### 12.3 Invariants

- **Bounded memory:** peak decode memory is one ≤32 s window, independent of file
  length and of the requested span's position.
- **Correct timebase:** `start_sec`/`end_sec` come from the decoded window; the
  WAV-relative behavior from 4A is unchanged.
- **Stable repeats:** the window key is canonicalised to whole milliseconds, so a
  repeated render hits the same entry and returns the same buckets.
- **Cancellation:** polled between windows; only a newer request for the *same*
  window supersedes an in-flight one, so independent clips never cancel each other.
- **No interference:** waveform decode runs on `spawn_blocking` and shares no
  lock with playback or extraction (the cache/ generation locks are never held
  across the decode).

### 12.4 Tests

| Suite | Result |
| --- | --- |
| `ner-audio` `analysis_pipeline_test` (incl. 3 new: oracle equivalence, bounded span, mid-range cancel) | **13 passed / 0 failed** |
| shell `waveform` filter (audio_waveform_tests + path isolation) | **4 passed / 0 failed** |
| shell `media_budget_tests` (4B regression) | **7 passed / 0 failed** |
| desktop `cargo build` | exit 0 |

### 12.5 Measured (real shell, same 663 s / 127 296 078 B fixture, fresh project, 1200 buckets)

Old = preserved 4A binary (`sha 6410BE6FE6E78707…`, pre-4C whole-file path);
new = the 4C build. Latency around one `octavius_audio_waveform_peaks` call.

| Request | Old (whole-file) | New (windowed) | Cache |
| --- | ---: | ---: | --- |
| full `0–663 s` | 6 703 ms | 4 434 ms | generated |
| **window `10–50 s`** | **4 376 ms** | **278 ms** | generated |
| window `10–50 s` repeat | 18 ms | 19 ms | hit |
| window `10–50 s`, 2400 buckets | 30 ms | 32 ms | hit |

The window request is **~15.7× faster** because it decodes 40 s instead of 663 s.
Peaks are identical (window first-bucket peak `0.08844264`, full `0.09286782` in
both builds), so this is a latency change, not a waveform change. The full-file
request still scans the file (inherent to exact per-bucket peaks); its 6 703 →
4 434 ms difference is single-sample variation, not a claimed speedup.

### 12.6 Limitations

1. **Single samples**, taken under visible system memory pressure (resource
   governor logged `Critical`/`Elevated`). The window-vs-full ratio is large and
   consistent with the work removed; the absolute numbers are not a benchmark.
2. **Full-length requests still decode the whole file.** A request whose window is
   the entire clip has no smaller range to decode; making *that* first paint
   earlier needs progressive UI streaming (request a viewport, fill as segments
   arrive) — deferred as a UI change.
3. **Runtime cancellation not cleanly demonstrated.** The decode loop's
   between-window cancel is unit-tested (`range_waveform_decode_is_cancellable_between_windows`);
   the two-identical-request harness did not overlap (the first request finished
   before the second began under this machine's load). Cancellation wiring is
   source-inspected, not runtime-measured.
4. **Peak memory not instrumented** in this run. The `log_memory_boundary` hooks
   are in place; the bound is by construction (one ≤32 s window), not measured.
5. `durationSecs` now comes from the WAV header (`~663.000`) instead of the
   envelope estimate (`~663.064`); the UI does not consume this field.
6. Playback frame delivery and CPU/disk contention were **not** measured; the
   design keeps decode on `spawn_blocking` with no shared lock, but that is a
   design argument, not evidence.

### 12.7 Verification addendum (supersedes 12.6 items 3, 4 and 6)

The focused acceptance checks requested after the 4C review were run against the
same 4C binary. §14 records them. In summary: runtime cancellation **was**
demonstrated (12.6 #3), peak memory was **measured** (12.6 #4), and playback
frame delivery during a cold full-length decode **was** measured (12.6 #6). The
implementation itself is unchanged.

---

## 13. Revised media workload specification (governing)

The earlier 5–7 GB / short-form assumption is withdrawn. It understated the
product's target, so **the 62.5 % readiness estimate must not be read as
readiness for these tiers**, and no tier below has been validated.

### 13.1 Tiers

| Tier | Target | Meaning |
| --- | --- | --- |
| Standard production | **30–40 GB** per individual source | one large raw file imported, indexed, previewed, scrubbed and edited without loading it into memory |
| Large project | **200–300 GB** aggregate Project Media | hundreds of gigabytes of footage, audio and stills managed in one project |
| Stress | **500 GB+** library | indexing, browsing, cache management, reopen and concurrent background work at larger aggregate size |

These are engineering acceptance targets, not current claims.

### 13.2 Four things that must have independent lifecycles

1. **Media catalogue** — metadata, paths, identities, durations, codecs, stream
   info, relationships. Opening a project restores this without rescanning
   media.
2. **Original media** — stays on disk; large sources are not copied or loaded
   unnecessarily.
3. **Derived media** — thumbnails, waveform peaks, proxies; managed, evictable,
   persistent where appropriate.
4. **Runtime working set** — only active decode buffers, preview frames, audio
   buffers and required metadata occupy memory.

A 300 GB library must not require 300 GB of RAM, and opening Project Media must
not require processing every asset fully.

### 13.3 What this changes for Item 4C

- The **32 s decode window is an internal processing bound, not a maximum
  supported duration.** A 2-hour source is inside scope (§14.5).
- A **full-length** waveform request must not retain all decoded PCM. The
  current cache holds a *fine level* (256 buckets/s, 16 B/bucket ≈ 29.5 MB for a
  2-hour window), not PCM; that is bounded per entry but see §14.6(1).
- Concurrency of decoders must be limited while multiple long assets are open.
- Previously generated windows must be reusable, and a superseded request must
  release its work promptly (§14.3 measures this).

### 13.4 Hardware constraint

Target dev machine: **8 GB RAM, GTX 1650**. Consequences: bounded memory;
backpressure between background workers; limited concurrent decoding;
disk-backed caches; incremental indexing; no unnecessary media duplication;
playback priority over non-urgent background preparation. Increasing thread
counts is not an accepted answer.

### 13.5 Roadmap (revised)

1. **4C verification** — closed by §14 (three focused checks).
2. **F3 storage policy** — remove the 2 GiB copy/link threshold cliff so a
   30–40 GB source is not copied.
3. **Project Media scalability** — incremental indexing, persistent metadata,
   lazy thumbnails, large-library browsing. The §9.8 drop-placement anomaly
   remains open and belongs with this timeline/Project Media work.
4. **Resource coordination** — memory budgets, worker limits, cancellation,
   backpressure, playback priority.
5. **Large-media export** — no whole-stream accumulation.
6. **Full-scale acceptance** — 40 GB file, 300 GB project, then 500 GB+ stress.

---

## 14. Item 4C focused verification results

**Verdict: all three gates pass.** Evidence below was produced with real pointer
input and real commands against the 4C shell; no app module was called directly
to simulate the UI, and nothing here reopens 4A or 4B.

### 14.1 Method

- Harness drives the running app over the WebView2 DevTools protocol. Timeline
  gestures are synthetic OS-level mouse events (`mousePressed` / `mouseMoved` /
  `mouseReleased`), so the UI's own drop pipeline runs.
- Fixtures: `verify/parity/media/clip663.mp4` (663 s, 30 MB A/V) and a generated
  **7200 s / 16 kHz / mono / PCM** WAV (230 400 078 B). The 16 kHz mono choice
  keeps the fixture small on a box with little free space; it does not change the
  window-arithmetic being tested.
- Memories are the shell's own telemetry (`working_set_bytes`); the build reports
  `private_bytes = 0`, so **working set is the figure quoted**.
- Frame delivery uses `resources.frames_rendered` / `frames_observed`.
  `frames_presented` is 0 in this build, so presented-rate is not available.
- The machine is an 8 GB / GTX 1650 dev box. Single runs, no benchmark claim.

### 14.2 V1 — real UI consumption: **PASS**

Two independent runs, both through the normal workflow (import → Source monitor →
mark In/Out → drag to timeline lane):

| Measurement | Run A (In 60 s / Out 90 s) | Run B (In 360 s / Out 390 s) |
| --- | ---: | ---: |
| First waveform visible after mouseup | (harness defect, not measured) | **1 007 ms** |
| Companion audio present after mouseup | 319 ms (timed from the drag helper's return, not mouseup) | 1 005 ms |
| Rendered waveform SVG | 114 649-char path, 300 × 35 px | 114 635-char path, 300 × 35 px |
| Probe of the widget's **exact** window | **17 ms, `hit`**, 300 buckets | **10 ms, `hit`**, 300 buckets |
| Immediate repeat of that window | — | **9 ms, `hit`** |
| Control: same span, start 9 s instead | 231 ms, `generated` | 177 ms, `generated` |
| Buckets match rendered width (≈300) | yes | yes |

Run B used a trim whose extracted audio had never existed in that project
(`companionIsNewFile: true`), so the cache key could not have been populated by
an earlier clip. A `hit` on exactly the widget's window, with a control request
still cold, shows the widget itself generated and consumed that window; the SVG
path is what it rendered from the returned buckets.

**What this proves:** the existing widget displays the correct requested window
through the normal UI, with no UI or contract change.

**What it does not prove:** the widget's own IPC call could not be recorded,
because the app binds `invoke` when its module loads and a runtime patch is
bypassed. The identity of the request is established by the cache-key
corroboration, not by intercepting the call. Also, the insert flow always
produces a **WAV-relative 30 s companion**, so the widget's window starts at 0 s;
a non-zero *start* is proven at command level in §14.5, not through the widget.

### 14.3 V2 — cancellation of superseded requests: **PASS**

Two identical cold requests for the same window, 15–30 ms apart, so the second
must supersede the first. Cancellation is keyed **per window**, so only a newer
request for the *same* window cancels an in-flight decode.

| Measurement | Run 1 (48 kHz stereo 2 h) | Run 2 (16 kHz mono 2 h, 7 190 s) |
| --- | ---: | ---: |
| Supersede gap (request A → B) | 18.3 ms | 30.3 ms |
| First request outcome | rejected: `waveform decode failed: waveform decode cancelled` | same rejection |
| Cancel observed after supersede | 1 078.9 ms | **75.5 ms** |
| Second request outcome | completed, 44 721.8 ms | completed, **9 994 ms** |
| Repeat after completion | 60 ms, `hit` | 49 ms, `hit` |

"Cancel observed" is when the cancelled promise settled — i.e. when the decoder
noticed the generation bump at the next ≤32 s window boundary. It is not the
instant the flag was set, and it is bounded by one window of decode, which is the
designed behaviour. Run 1's larger figure is the same 48 kHz stereo file that
took 44.7 s end-to-end.

**What this proves:** an obsolete window request is actually cancelled and
releases its work promptly, and the newest request completes and is then served
from cache.

### 14.4 V3 — resource contention during generation: **PASS**

Frame delivery is compared across playback windows on one clip, with playback
confirmed to be *advancing* before any window is measured (a preview render can
gate `play`; an earlier attempt measured four empty windows because of exactly
that race).

| Window (8 s each) | Frames/s | Dropped | Audio underruns |
| --- | ---: | ---: | ---: |
| Warm baseline B1 | 27.19 | 0 | 0 |
| Warm baseline B2 | **28.14** | 0 | 0 |
| During a **25.3 s cold full-length decode** (0–7 182 s) | **27.32** | 0 | 2 |
| After the decode | 26.68 | 0 | 2 |

- During/warm-baseline frame-delivery ratio: **0.97**; after/warm: 0.95. The
  difference is within single-run variation; there is no collapse and **no
  dropped, superseded or coalesced frames**.
- Peak shell working set during the decode: **288.2 MB**; minimum system
  available memory: **621.5 MB**.
- A second run fired **three concurrent** cold full-length decodes (≈19.7 s
  each) during playback: frame delivery stayed at 29–52 fps with **0 drops and 0
  underruns**, peak working set 426.7 MB. Its baseline window started 9 frames
  into the ring, so its rate is not a fair baseline — quoted only for the
  no-collapse observation.
- The `deadline_miss_rate_milli` field is cumulative over the retained ring, so
  it cannot be compared between windows; it is not used for the verdict.

**What this proves:** waveform generation alongside playback does not starve the
preview within measurement noise, and memory stays bounded (≈290 MB with one
7200 s decode in flight).

### 14.5 V4 — two-hour recording, 40 s window at 7 000 s: **PASS**

| Measurement | Value |
| --- | ---: |
| Request latency (40 s at 7 000 s, 1200 buckets) | **83 ms** |
| Decoded span | **40.00 s** (640 000 frames @ 16 kHz) |
| Source duration | 7 200 s (returned from the WAV header) |
| Buckets returned / non-silent | 1 199 / 1 199 |
| First-bucket peak | 0.1249733 |

A window 97 % of the way into a 2-hour file is served in 83 ms and decodes only
the 40 s asked for. This is the position-independence claim: cost tracks the
requested span, not the file length or the offset.

### 14.6 Findings outside the three gates (recorded, not fixed)

1. **The waveform cache has no byte bound or eviction.** `waveform_peaks` is an
   unbounded `HashMap`; entries are only ever inserted. One full-length 2-hour
   window retains ~1.84 M fine buckets (16 B each, ≈29.5 MB). The response's
   `level.frames` field is *source sample frames* (115.2 M), not buckets — do not
   read it as cache size. This belongs to the resource-coordination slice
   (§13.5 #4), not to 4C acceptance.
2. **A preview render in flight gates transport `play`.** Two harness runs saw
   `play` return without starting (playhead static, 0 frames). Retrying once the
   render completed worked. This is a real coordination edge worth a look in
   §13.5 #4.
3. **`play` returns the pre-play transport.** `octavius_playback_play` returned
   `playing: false` / old playhead while the following read showed `playing: true`
   and an advancing playhead. Callers that trust the return value will mis-read
   playback state.
4. **`frames_presented` is 0** while `frames_rendered` advances, so
   "presented" is not a usable delivery signal in this build.

### 14.7 Honest limits of this verification

- The long fixture is **16 kHz mono 230 MB**, not a 30–40 GB camera original;
  no 200–300 GB project or 500 GB+ library exists on this machine. **None of the
  §13 tiers is validated.**
- Numbers are single runs on an 8 GB box with a GTX 1650 and no isolated
  benchmark harness; they are acceptance evidence, not performance claims.
- The UI evidence covers a 30 s WAV-relative window (the insert flow's output).
  Long-span and non-zero-start behaviour is proven at command level only.
- Frame delivery is the render loop's rate on a ~28 fps clip, not a promise of
  60 fps playback on large media.

### 14.8 Artifacts

| Artifact | Path |
| --- | --- |
| Run 2 (V4, V2, first V3) | `D:/octavius-temp/item4c-out/verify2.json` |
| Run 6 (warm-baseline V3, cold 7 182 s decode) | `D:/octavius-temp/item4c-out/verify6.json` |
| V1 real-UI run (drop → visible, cache proof) | `D:/octavius-temp/item4c-out/v1-only.json` |
| Harnesses | `%TEMP%/opencode/item4c-verify2.mjs`, `item4c-verify6.mjs`, `item4c-v1-only.mjs` |


