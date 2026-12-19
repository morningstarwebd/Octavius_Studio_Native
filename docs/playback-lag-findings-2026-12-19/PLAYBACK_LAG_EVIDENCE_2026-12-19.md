# Playback Lag During Media Preparation - Evidence Report

- **Date:** 2026-12-19
- **Branch / HEAD:** `production-readiness` / `5bb509712` (no commits made; all work is in the working tree)
- **Status:** evidence gathered; diagnostic instrumentation implemented and awaiting one representative session
- **Related:** `docs/PLAYBACK_LAG_DURING_MEDIA_PREPARATION.md` (the original observation note)

No Git history operations were performed. All numbers below are measured, not estimated,
except where explicitly marked as a hypothesis.

## 1. Test media

| Property | Value |
|---|---|
| File | `2c4ac02f19439ff0.mp4` (project asset) |
| Size | 415,651,198 bytes (396 MB) |
| Video | H.264, 1920x1080, 1630.64 s |
| Audio | AAC, 44.1 kHz, 2 channels, 1630.754 s (27 min 10.75 s) |
| Machine | 8 GB RAM, 4-core class |

## 2. Standalone measurements (same file, same machine, app's exact command)

The app extracts audio with:
`ffmpeg -i <src> -vn -c:a pcm_s16le -ar 48000 -ac 2 <staging.wav>`

| Operation | Measured |
|---|---|
| ffprobe metadata | 1.40 s |
| Full audio extraction, cold cache (27 min AAC to 299 MB WAV) | 2.64 s (~617x realtime) |
| Decode only, no disk write | 1.46 s |
| Second extraction, warm cache | 1.55 s |
| SHA-256 of the 299 MB WAV (hash/publish upper bound) | 2.19 s |

**Conclusion:** raw audio extraction is not the bottleneck.

## 3. In-app session evidence (real app run, 2.3 min, 627 presented frames)

Session log: `app-manual-checkpoint4.log` (07:05 local; log timestamps are UTC).
The in-app `audio_extract` slot sample is not logged (slot metrics live only in memory),
but the surrounding timeline is fully recorded:

| Stage | Time (UTC) | Cost |
|---|---|---|
| GPU device warm-up | 01:35:46.57 - 01:35:48.24 | 1.62 s device + 47 ms precompile |
| ffmpeg probe + probe-color + probe-last-pts on the 396 MB file | 01:35:52.97 - 01:35:54.21 | 1.24 s (3 probes) |
| Font store (997 fonts) + project snapshot | 01:35:54.74 - 01:35:54.75 | snapshot 1.78 s |
| Memory pressure Critical window | 01:35:57.60 - 01:36:02.13 | 4.5 s at 464 MB available |
| Surface creation (wgpu present-mode warnings) | 01:36:02.48 - 01:36:03.74 | ~1.3 s |
| Stream attached (project ready to play) | 01:36:03.94 | 17.4 s after warm start |
| Preroll promoted | 01:36:04.47 | 505 ms |
| GStreamer decoder elements (hw H.264 + sw AAC) | 01:36:05.81 | 1.75 s after demux start |
| First native frame presented | 01:36:06.27 | 2.2 s after attach |
| Audio session created (27-min audio loaded) | 01:36:08.41 | 4.3 s after demux start |
| Video fetch during edit (two attempts) | 01:37:42 - 01:37:53 | 5.18 s and 5.00 s (both failed) |

### Playback health in the same session

| Counter | Value |
|---|---|
| Presented frames | 627 |
| `underruns` (62 supply lines) | 0 |
| `dropped` (626 counters) | 0 |
| `coalesced` | 0 |
| A/V realignments | 2 (`clock_drift_ms = -2496.7` at 01:36:10, `-3421.1` at 01:36:21) |
| A/V recoveries | 1 (`clock-recovery` at 01:36:16) |
| Still-acquisition failures | 5 (each ~5.0-5.2 s, blank-texture fallback) |

## 4. Read-only source investigation

### 4.1 The five-second failures - confirmed mechanism

1. `STILL_DECODE_TIMEOUT = 5 s` (`state/still_acquisition_types.rs:20`) is the per-attempt still deadline.
2. `decode_still_for` (`gstreamer_provider.rs:2146`) polls the decoder window queue every 2 ms until that deadline. On expiry it returns `anyhow!("GStreamer still decode timed out")` - or a distinct error for window-dead / ended / cancel.
3. The still worker (`state/still_acquisition.rs:157-164`) collapses **every** decode error to `StillError::DecodeFailed`, discarding the reason.
4. The GPU media node logs `decoded=false error=still acquisition rejected: DecodeFailed fallback=create_blank_texture` and the editor shows a blank frame.

So the logged `DecodeFailed` is mostly a **timeout**, not a proven decode error.
Immediately before the first timeout burst, the decoder rebuilt its window and produced
a first frame in 547 ms - the window works, but the still's `take_for_leased` never
matched the requested `source_ms` within 5 s. Why is not visible without instrumentation.

### 4.2 Memory pressure

- The governor (`resource_governor.rs`) reads machine headroom every 500 ms and does not attribute memory to subsystems. `tracked_mib` is only 3-18 MB (the editor's own tracked caches), while the machine dropped to 438 MB available - the Critical windows are **system-wide**.
- Known bounded consumers (static): audio session retained windows (96 MiB default), waveform cache (64 MiB at 8 GB), decoder GStreamer windows, preview ring, WebView2 processes, GStreamer runtime.
- Four Critical windows totalling **24 s** in 2.3 min (4.5, 2.1, 13.9, 3.5 s).

### 4.3 Audio-session initialization

`octavius_audio_session_create` (`commands/audio.rs:195`) runs `AudioSession::create_at`
on a blocking worker. Static breakdown (`octavius-playback/src/audio_session.rs:1921+`):
resolve clip sources -> prepare one priority window of PCM synchronously ->
build mixer/ring -> start background prep under the byte budget -> install.
The 4.3 s is confirmed but not split per phase.

### 4.4 A/V clock synchronization

`drift_action` (`playback_clock.rs:454`) reserves audio mastery for small `Trim`
drift; the observed -2.5 s / -3.4 s events were `Reseek` corrections, plus one
`Recover` when no valid sample existed. The correction mechanism works as
designed; the origin of the initial multi-second gap is unproven.

### 4.5 Waveform generation

Call sites are `ner_audio::analysis::waveform` via the scopes / waveform cache.
No timing instrumentation existed - not measurable from the session.

### 4.6 Pre-bake

The bake worker exists (`preview_render/worker.rs`: queue -> snapshot -> render ->
encode -> artifact, with staleness checks and deferral to live playback), but
nothing bake-related ran in the session - no runtime evidence.

## 5. Confirmed defects vs hypotheses

| Item | Status |
|---|---|
| Still timeout at 5 s then blank-texture fallback | **Confirmed** |
| Timeout reason discarded (`DecodeFailed` for all causes) | **Confirmed** (diagnostic defect) |
| A/V reseeks with 2.5-3.4 s drift | **Confirmed** |
| Memory pressure reaching Critical (24 s / 2.3 min) | **Confirmed** |
| Audio session init 4.3 s | **Confirmed cost**; breakdown missing |
| Memory pressure causing the still timeouts | **Hypothesis** |
| Audio late-install causing the initial drift | **Hypothesis** |
| Waveform cost | **Unmeasured** |
| Pre-bake behaviour | **Unmeasured** |

## 6. Diagnostic instrumentation (implemented, awaiting a session)

Seven temporary, behavior-neutral probes were added:

1. Still timeout detail: queue depth, window epoch, lease, requested vs newest PTS, miss reason.
2. Process-level memory snapshot at every pressure-tier transition (own working set/private commit, decoder children, system headroom).
3. Audio-session phase timers in the shell (resolve / create / rate / install).
4. Inner audio-session phase split (synchronous window prep / assembly / finish), reported on stderr.
5. A/V clock first-sample edge plus enriched realign lines with `audio_ms` and `t_us`.
6. Waveform peak-request duration with cache state and cache bytes.
7. Bake chunk lifecycle line with terminal outcome and duration.
8. Still submit/decode trace correlated by `request_id`.

Baseline for the overhead comparison (pre-instrumentation session):
17.4 s to stream attach, 4.3 s audio session, five 5 s still timeouts,
-2.5 / -3.4 s drift, 24 s at Critical, 627 presented frames.

## 7. Instrumented session results (2026-12-19 16:29:35 - 16:31:58)

Session: play/pause cycles, clip import to timeline, rapid playhead dragging, audio
extraction + waveform, UI reload. No bake/export was run. Log:
`app-20261219-162935.log` (+ `.err.log`).

### 7.1 Still acquisition (4 requests)

| Outcome | Count | Duration |
|---|---|---|
| Success | 1 | 5.00 s (borderline) |
| Timeout | 2 | 6.07 s each |
| Cancelled | 1 | 3.98 s |

Exact timeout detail (both occurrences identical):

- `source_ms=0.0`, `frame_duration=40.0` (25 fps), `wait_ms=5000`
- `window_epoch=1`, `lease=0`, `buffered=8`
- `oldest_ms=Some(40.0)`, `newest_ms=320.0`, `miss="no-frame"`

**Cause:** the queue held 8 frames spanning 40-320 ms, but the request was for
0 ms and the selection rule only serves frames with `pts_ms <= target`. Every
buffered frame was in the future, so no frame could ever match and the poll loop
ran to its deadline. The ~1 s above the 5 s wait is window setup (`ensure_window`).
The worker still reports these as `DecodeFailed`, and the GPU falls back to a
blank texture.

### 7.2 Memory at pressure transitions

One transition only (Normal -> Elevated at 10:59:54): process working set
276 MiB, private 269 MiB, decoder children 0, system available 1113 MiB.
**No Critical windows in this session.** WebView2 processes are not enumerated
as children of the app, so their memory is still unattributed.

### 7.3 Audio-session phases (4 creations)

| Phase | Measured |
|---|---|
| resolve | 1.4 - 1.9 ms |
| create (blocking `AudioSession::create_at`) | 2.38 - 3.52 s |
| set rate | ~0 - 2.4 ms |
| install | 1.4 - 5.5 ms |
| total | 2.38 - 3.53 s |

Inner split (`audio.session.inner`, stderr): `prep_us` 2.37 - 3.50 s dominates;
assembly 0.2 - 0.6 ms; finish 0.4 - 1.3 ms. `clips=2`, `pending=0`,
`session_pcm_bytes=7,680,000` (7.3 MiB). The cost is the synchronous priority-window
PCM preparation, paid again on every session create.

### 7.4 Waveform generation

| Case | Duration |
|---|---|
| First full-length window (generated) | **11.21 s** |
| Same window, cached | 10.3 ms |

Cache after generation: 8,367,346 bytes, 1 entry. Waveform generation is a
first-order cost, not a minor one.

### 7.5 A/V clock startup timeline

| Event | Time | video_ms | audio_ms | drift_ms |
|---|---|---|---|---|
| First audio session created | 11:00:20.14 | - | - | - |
| First clock sample + realign | 11:00:22.05 | 5019.5 | 3138.8 | **-1880.6** |
| Realign (rapid drag) | 11:01:19.45 | 328614.7 | 326863.3 | **-1751.4** |
| Realign (rapid drag) | 11:01:53.88 | 595724.9 | 594375.8 | **-1349.2** |

Between realignments the drift stayed within about +/-16 ms, so the clock is
healthy during steady playback; the large corrections occur at startup and
during rapid playhead dragging. The first-sample probe fired 26 times because
it re-arms whenever a tick has no sample; harmless, but noisy.

### 7.6 Pre-bake lifecycle

0 bake chunks this session (no bake/export was triggered). The static rule
remains: the bake worker yields to live playback (`is_interactive`). No runtime
evidence was added.

### 7.7 Instrumentation overhead vs baseline

| Metric | 07:05 baseline | 16:29 instrumented |
|---|---|---|
| Warm start -> stream attached | 17.4 s | 7.1 s |
| Audio session | 4.3 s | 2.4 - 3.5 s |
| Still timeouts (~5 s) | 5 | 2 (+1 cancelled) |
| Largest A/V realign | -2496 / -3421 ms | -1881 / -1751 / -1349 ms |
| Time at Critical memory | 24 s | 0 s |
| Presented frames | 627 | 1716 |
| Present elapsed p50 / p95 | ~4 - 6 ms | 4.26 / 8.30 ms |
| Audio underruns / dropped frames | 0 / 0 | 0 / 0 |

The sessions had different actions, so this is indicative, not a controlled A/B.
There is no overhead signal: present timing and playback health are unchanged,
and the probes produced ~66 lines total.

## 8. Limitations

- Bake/export and pre-bake behaviour remain unmeasured (not exercised).
- WebView2 process memory is not attributed (not a child process of the app).
- The A/V drift origin and the memory-pressure causality remain unproven.
- Physical Win32/WebView presentation cannot be verified from a log alone.
