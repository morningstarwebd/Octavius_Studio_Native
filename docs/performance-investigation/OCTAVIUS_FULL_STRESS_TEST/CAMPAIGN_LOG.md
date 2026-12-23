# Campaign log

Chronological record of executed runs. Each entry is what actually happened -
nothing is rewritten to look better later.

**Date:** 2026-12-23 · **Commit:** `b4e0e5af2` (branch `production-readiness`,
working tree preserved) · **Profile:** debug (see the profile note below)

## Profile note

All runs so far execute the real `Store` reducer, history and persistence in
the **debug** profile. Latencies are therefore debug-profile numbers and are
NOT production performance; correctness findings (state equality, panics,
invariants) do not depend on the profile. A release-profile run of the same
driver is required before any performance number is reported.

## Determinism note

A fixed seed reproduces the sequence of operation kinds and the RNG draws, but
SPLIT mints random UUID piece ids, so the exact clip-id ordering - and with it
the exact op trajectory - can differ between processes. Defect conditions are
therefore reproducible "in kind"; the recorded diffs are from the named runs.

## Runs
| Run ID | Level | Ops | Outcome | Notes |
|---|---|---|---|---|
| OFS-20261223-TIMELINE-L0-01 | L0 (3 tracks / 30 clips) | 40 | FAIL (3 defects) | Oracle v1. 1 ULP redo diff + 2 save/reload mismatches that were the documented media-asset synthesis on load - oracle was over-strict, corrected (not a product defect) |
| OFS-20261223-TIMELINE-L0-02 | L0 | 25 | FAIL (4) | Same two classes; diff evidence added |
| OFS-20261223-TIMELINE-L0-03 | L0 | 25 | FAIL (1) | After the oracle correction: only the 1-ULP redo defect |
| OFS-20261223-TIMELINE-L0-04 | L0 | 1000 | ABORTED | Panic in `roll_edit` (`clamp` min > max) - OFS-D-002, no evidence dir |
| OFS-20261223-TIMELINE-L0-05 | L0 | 1000 | ABORTED | Same panic, traced to op 757 `ROLL`; backtrace captured - OFS-D-002 |
| OFS-20261223-TIMELINE-L0-06 | L0 | 1000 | FAIL (36) | Completed. 36 x OFS-D-001 (1 ULP), 10 save/reload, 61 skipped, 0 panics |
| OFS-20261223-TIMELINE-L1-01 | L1 (6 tracks / 120 clips) | 1000 | FAIL (36) | Completed. 36 x OFS-D-001, 4 reloads, 58 skipped |
| OFS-20261223-TIMELINE-L2-01 | L2 (12 tracks / 480 clips) | 500 | FAIL (18) | Completed. 18 x OFS-D-001, 2 reloads, 36 skipped |
| OFS-20261223-TIMELINE-L3-01 | L3 (24 tracks / 1,920 clips) | 300 | FAIL (13) | Completed. 13 x OFS-D-001, 2 reloads, 20 skipped. Fixture build 1,936 ms, peak ws 97.6 MB |
| OFS-20261223-TIMELINE-L4-01 | L4 (48 tracks / 7,680 clips) | 100 | FAIL (4) | Completed. 4 x OFS-D-001, 2 reloads, 7 skipped. Fixture build 13,322 ms, peak ws 219.6 MB |
| OFS-20261223-TIMELINE-L4-02 | L4 (48 tracks / 7,680 clips), post-determinism-fix | 500 | FAIL (10) | Completed (no panic). 10 x OFS-D-001, 5 reloads, 39 skipped. Fixture build 13,708 ms, peak ws 230.7 MB - sustained editing at L4, still no capacity boundary |
| OFS-20261223-MATH-L0-01 | time-conversion oracle | 9,063 checks | FAIL (377 raw) | Before near-tie classification; all 377 were half-frame boundary cases |
| OFS-20261223-MATH-L0-02 | time-conversion oracle | 9,063 checks | PASS | 0 clear mismatches, 377 near-tie precision cases, 0 from_frames/drift/audio failures - see `07_MATHEMATICAL_VALIDATION/MATH_RESULTS.md` |

Evidence directories: `00_BASELINE/` (L0), `01_TIMELINE_STRESS/` (L1, L2).
Each contains `ops.jsonl` (per-operation record, streamed as the run proceeds so
a panic cannot destroy it) and `summary.json`.

## Memory observations (working set, debug profile)

| Run | Fixture ws | Peak ws |
|---|---|---|
| L0 | 6.4 MB | 13.5 MB |
| L1 | 7.9 MB | 20.4 MB |
| L2 | 12.7 MB | 32.6 MB |
| L3 | 28.2 MB | 97.6 MB |
| L4 | 88.7 MB | 219.6 MB |

Not yet a capacity result: no run has reached a resource limit; runs stopped at
their configured op count or on the panic.

## Defects found

- `defects/confirmed/OFS-D-001-history-json-float-roundtrip.md` - undo/redo
  changes f64 values by 1 ULP (root cause proven: serde_json parse is not
  correctly rounded; history snapshots go through JSON strings).
- `defects/confirmed/OFS-D-002-roll-edit-clamp-panic.md` - `roll_edit` panics
  when adjacent clips are shorter than 2x the frame duration.

## Harness

`rust/engine/crates/octavius-app/examples/stress_campaign.rs` - real reducer,
real history, seeded randomized edit sequences, per-op timing, exact undo/redo
round-trip probes, invariant checks, periodic save/reload, streamed JSONL
evidence. Exit code 1 = correctness defect observed.

`--mode math` adds exact-rational oracles for the time-conversion subsystem
(frame->time, accumulation drift, ms->frame ties-to-even, audio sample grid),
also writing structured evidence.

## Infrastructure corrections (after verifier review, 2026-12-23)

- **Deterministic ids:** SPLIT now goes through the production wire command's
  `temporaryIds` field (`SplitTemporaryIds`), removing the only random UUID
  source from the workload. Verified by running the same seed twice and
  comparing every recorded field except latency: `trajectories_equal=True`.
- **Resource sampling:** memory checkpoints and summaries now also record
  process handles and system physical/available memory, alongside working set
  and private bytes.
- **Fixture vs operations:** construction is timed separately (`build_ms`) and
  never mixed into per-operation latency.
- **Release build:** the all-examples release build was stopped before
  completion (no release result exists). A focused optimized target will be
  built only when a performance run is scheduled; no release number is
  claimed.

## Decoder dimension (C) - first runs

Driver: `rust/export/crates/decoder/examples/decode_stress.rs`, exercising the
real `StreamingVideoProvider` (FFmpeg, the decoder used by export and preview).
Each stream is an independent provider with its own child decoder. Debug
profile; correctness PASS in every run (0 decode errors, 0 synthetic frames,
0 PTS regressions, max seek timestamp delta <= one frame).

| Run | Fixture | Streams | Frames/stream | Seeks/stream | Seq p50 / p95 / max | Seek p50 / p95 / max | Wall |
|---|---|---|---|---|---|---|---|
| `OFS-20261223-DECODE-L0-01` | 720p30 long-GOP 10 s | 1 | 120 | 30 | 13.5 / 18.5 / 74.3 ms | 297 / 707 / 981 ms | 15.0 s |
| `OFS-20261223-DECODE-L1-4S` | 720p30 long-GOP 10 s | 4 | 120 | 30 | 30.9 / 64.0 / 402 ms | 959 / 2,940 / 3,448 ms | 46.1 s |
| `OFS-20261223-DECODE-L2-8S` | 720p30 long-GOP 10 s | 8 | 60 | 15 | 39.0 / 142 / 4,395 ms | 2,484 / 3,984 / 4,909 ms | 43.6 s |
| `OFS-20261223-DECODE-L3-12S` | 720p30 long-GOP 10 s | 12 | 30 | 5 | 85.1 / 3,577 / 6,501 ms | 2,790 / 5,371 / 7,549 ms | 45.3 s |
| `OFS-20261223-DECODE-INTRA-4S` | 720p30 intra-only 5 s | 4 | 120 | 30 | 29.6 / 56.9 / 405 ms | 667 / 1,247 / 1,481 ms | 27.3 s |
| `OFS-20261223-DECODE-1080P60-4S` | 1080p60 short-GOP 5 s | 4 | 60 | 15 | 87.4 / 201 / 778 ms | 1,945 / 6,259 / 6,876 ms | 45.5 s |

Initial observations: seek cost dominates and scales sharply with stream count
(297 ms -> 959 ms -> 2,484 ms p50 at 1/4/8 streams); intra-only media roughly
halves seek cost at the same stream count; 1080p60 is several times heavier
than 720p30. At 12 streams the sequential p90 jumps to ~3.6 s (from ~110 ms at
8) - the first sharp degradation cliff observed, consistent with decoder
oversubscription on 4C/8T plus memory pressure. System available RAM during
runs was 1.2-1.9 GB of 8 GB. These are debug-profile numbers, not production
performance.

## Decoder cliff characterization (2026-12-23)

Driver extended with a 100 ms process-tree sampler (per-process CPU, threads,
working set, private bytes, child process count, system available memory), a
system-wide CPU counter, provider stall summaries and a seek gate that releases
all streams into the seek phase together. Same media (720p30 long-GOP), 60
frames per stream, seed 12648430.

**Workload A - continuous concurrent decoding, no seeks**

| Streams | Seq p50 | p90 | p95 | p99 | Aggregate FPS | Wall |
|---|---|---|---|---|---|---|
| 8 | 33.5 ms | 81.3 ms | 114 ms | 491 ms | 44.6 | 10.8 s |
| 10 | 43.3 ms | 137 ms | 176 ms | 713 ms | 51.8 | 11.6 s |
| 12 | 52.7 ms | 195 ms | 314 ms | 3,574 ms | **25.8** | **27.9 s** |
| 12, `OCTAVIUS_CPU_DECODE_THREADS=1` | 39.6 ms | 185 ms | 3,023 ms | 3,844 ms | 26.1 | 27.6 s |

**Workload B - same, plus 15 seeks per stream**

| Streams | Seek p50 | p95 | Aggregate FPS | Wall |
|---|---|---|---|---|
| 8 | 3.89 s | 6.21 s | 8.65 | 69.4 s |
| 10 | 2.88 s | 7.18 s | 3.75 | 199.8 s |
| 12 | 3.45 s | 5.02 s | 12.46 | 72.2 s |
| 12, staggered seeks | 3.09 s | 4.88 s | 9.68 | 93.0 s |

Findings with evidence:

- **The cliff is concurrency-driven, not seek-driven:** it appears in workload
  A with zero seeks (12 streams: aggregate FPS 51.8 -> 25.8, wall 2.4x). Seeks
  add a large separate cost: with seeks, aggregate FPS is 3.75-12.5 and seek
  p50 is ~3-4 s versus 297 ms for a single stream.
- **CPU is saturated in every run** (system busy 99.7-100%), already at 8
  streams; aggregate FPS still rises 8 -> 10, so saturation alone does not
  define the cliff.
- **Memory pressure is present but not proven causal:** system available
  memory fell to 422-702 MB during runs; no allocation failure was observed.
- **FFmpeg decoder-thread configuration is not supported as the primary
  cause:** forcing `OCTAVIUS_CPU_DECODE_THREADS=1` left the 12-stream cliff
  essentially unchanged (FPS 26.1 vs 25.8).
- Per-process sample (B12): the harness process itself held 40 threads, 736 MB
  working set and 70.1 s CPU over 72.2 s wall; each of the 12 `ffmpeg.exe`
  children held ~34-35 threads, ~83-107 MB and ~3.5-4.6 s CPU.
- **No single root cause is proven.** The evidence is consistent with CPU
  oversubscription plus memory pressure interacting at 12 decoders; it does
  not distinguish their contributions.
- **Recovery:** a 1-stream run immediately afterwards returned to baseline
  (seq p50 13.5 ms, p95 24.9 ms, aggregate 20.9 FPS on 60 frames, system CPU
  71.7%), so throughput recovers once streams close.

Practical capacity so far (debug profile): 10 simultaneous 720p30 decoders
sustained; 12 is the first throughput collapse. This is not the maximum -
intermediate values (11) and other media are untested.

## Rendering / export dimension (B/H) - first release-profile runs

Driver: existing real export harness `ner-runtime --example export_profile`
(runs the actual `run_export_job` pipeline: render -> encode -> mux -> probe),
built as a focused release target. 30 fps, H.264/AAC/MP4, synthetic testsrc2
source generated at the requested resolution.

| Run | Resolution | Frames | Runs | Result |
|---|---|---|---|---|
| `OFS-20261223-RENDER-640P-30F` | 640x360 | 30 | 1 | PASS 3,090 ms, 377,045 B |
| `OFS-20261223-RENDER-720P-60F-2R` | 1280x720 | 60 | 2 | PASS 5,481 / 4,999 ms |
| `OFS-20261223-RENDER-1080P-30F-2R` | 1920x1080 | 30 | 2 | PASS 3,860 / 2,801 ms |
| `OFS-20261223-RENDER-1440P-10F-CLEAN` | 2560x1440 | 10 | 1 | **FAILED - 1080p output** |
| `OFS-20261223-RENDER-4K-10F-CLEAN` | 3840x2160 | 10 | 1 | **FAILED - 1080p output** |
| `OFS-20261223-RENDER-1080P-10F-CLEAN` | 1920x1080 | 10 | 1 | PASS 4,638 ms |

Confirmed defect `OFS-D-003`: every export above 1080p produces exactly a
1920x1080 RGBA stream and fails mux validation. Root cause not determined.
Earlier 1440p/4K runs that reused a stale 640x360 source are superseded by
the CLEAN runs (source regenerated per case). The audio warning in every run
("No audio tracks found" for the video clip) is a fixture property of the
silent synthetic source, not a product failure - the output still carries an
AAC stream.

## Media bit-depth preservation - first runs

Driver `bitdepth_probe` (real streaming provider, canonical vs legacy transport,
distinct-level oracle). 10-bit FFV1 and 10-bit HEVC decode to **Rgba16 with 881
and 799 distinct green levels**; the legacy 8-bit transport caps at 256; the
8-bit control gives 220 on both. No silent 8-bit reduction observed on the
canonical path. Details: `11_MEDIA_BITDEPTH/MEDIA_BITDEPTH_RESULTS.md`.
A single-frame fixture produced post-EOS canonical errors; retested with
60-frame media and superseded - not a defect.

## Four-hour cinematic production project - first executed run

`OFS-20261223-CINEMATIC-4H-01` (`--mode cinematic --hours 4 --scale 1 --ops 300
--check-every 1 --reload-every 100`, debug profile). Built through the shipped
commands, then edited through the real reducer/history.

Project: **4.00 h timeline (end exactly 14,400,000 ms)**, 16 tracks (8 video /
6 audio / 2 caption), 48 five-minute scenes, 2,640 clips (912 video, 768
audio, 960 caption), mixed source frame rates (23.976-120), speed/reverse
details, 1,760 effects, 528 keyframe tracks, 377 masks (all accepted), 15
transitions. Construction 46.7 s; memory 70.6 MB after build, 145.6 MB peak.

Editing phase: 300 operations, all probed for exact undo/redo. Per-command
median latency at this scale (debug): MOVE 1.1 ms, SPLIT 1.2 ms, TRIM_EDGE
1.2 ms, TRANSFORM 1.4 ms, DELETE 1.1 ms - versus ADD_EFFECT 102 ms, KEYFRAMES
96 ms, ROLL 110 ms, SLIP 120 ms, TOGGLE_EFFECT 143 ms, REMOVE_EFFECT 152 ms.
The 100x gap between simple clip edits and history-heavy commands at this
project size is the first real editing bottleneck observation.

9 failures, all `OFS-D-001` (1 ULP). No new defect class, no panic.

This qualifies the four-hour **timeline construction and editing** workload
only. Four-hour playback/processing and four-hour render/export are NOT yet
executed - they require the integrated production pipeline and are the next
milestone.

## Four-hour project through the real render path (media-bound)

`OFS-20261223-CINEMATIC-PIPELINE-05`: `project-4h-v3.json` (3,248,252 bytes,
2,640 clips, 16 tracks, end 14,400,000 ms) loaded with the production reader
(`octavius_format::decode`) and rendered at four timestamps spread across the
timeline by `octavius_playback::scene::rendering::render_monitor_with_providers`
- the same renderer the preview uses - with 16 genuine `StreamingVideoProvider`
decoders bound to real 720p30 H.264 media.

| Timestamp | Active clips at t | Result | Non-black px | Render |
|---|---|---|---|---|
| 1,800,000 ms | 10 (5 video, 3 audio, 2 caption) | rendered | 777,600 | 1,601 ms |
| 5,400,000 ms | 10 (5/3/2) | rendered | 777,600 | 1,625 ms |
| 9,000,000 ms | 10 (5/3/2) | rendered | 777,600 | 1,649 ms |
| 12,600,000 ms | 10 (5/3/2) | rendered | 777,600 | 1,742 ms |

p50 1,649 ms per composed 1080p frame (debug profile) - i.e. the four-hour
project can be evaluated and rendered, but this density costs ~1.6 s/frame in
debug, far below real time. This is a throughput observation, not a claimed
maximum.

Generator gap found and fixed on the way: runs `...-PIPELINE-01..04` rendered
empty frames because generated clips lacked `details.src` (the renderer
resolves video media through it) and the project had no media-asset records.
Those runs are recorded as generator gaps, not product defects.

Still not executed: full-timeline render (432,000 frames at 30 fps), multitrack
audio mix of the four-hour project, caption text rendering verification, and an
integrated export of the cinematic project.

## Continuous cinematic processing (2026-12-23)

Reusing `project-4h-v3.json` (never regenerated). Driver extended with
continuous frame processing, bounded audio mixing, and a pixel-differential
ablation oracle.

**Continuous processing** (`OFS-20261223-CONTINUOUS-30F-01`): 30 consecutive
timeline frames at 30 fps starting at 1,800,000 ms, 16 real decoders:
30/30 rendered, 0 empty, 0 duplicate, in-order. avg 1,284 ms/frame ->
**0.78 frames/s** (p50 1,245 ms, p95 2,058 ms, max 2,265 ms). Working set grew
24.5 MB -> 415.5 MB over 30 frames - growth to investigate in the memory
workstream (cache vs leak not yet distinguished).

**Audio mixing** (production `render_project_audio`, bounded windows of the
four-hour project, never the full mix):

| Run | Window | Audio clips | Stereo frames | Time | Real-time factor | Peak / RMS |
|---|---|---|---|---|---|---|
| `...-AUDIO-MIX-10S-01` | 0-10 s | 3 | 480,000 | 61.2 ms | 163x | 0.1875 / 0.1127 |
| `...-AUDIO-MIX-60S-02` | 300-360 s | 6 | 2,640,000 | 152.1 ms | 395x | 0.1625 / 0.0474 |

The first 60 s attempt failed **correctly**: an audio clip carried a "brightness"
video effect and the mixer refused with `audio effect 'brightness' has no native
implementation ... export refused rather than silently dropping the effect`
(fail-closed behaviour confirmed; the fixture was at fault and was corrected).

**Effect/mask execution ablation** (`...-ABLATE-EFFECTS-01`,
`...-ABLATE-MASKS-01`): rendering the same frame with all effects removed from
880 clips, and separately with masks removed from 377 clips, produced
**0 differing bytes** in both cases - the effect and mask records are INERT in
this render path. Root cause not determined: it is either that this path does
not execute clip effects/masks, or that the fixture's effect params / mask
schema are not renderable. Not classified as a product defect until isolated.

**Text rendering:** `cargo test -p ner-evaluation --lib text_renderer` ->
**82 passed, 0 failed**. The typography e2e test in `rust/export/tests` does NOT
compile (`missing field pixel_aspect` in `ExportSnapshot`) - stale test
infrastructure, pre-existing, so no project-level caption render is claimed.

## Renderer feature-execution probe (minimal deterministic fixture)

Driver: `renderer_probe` - the saved four-hour project reduced to one track and
one clip, no fixture noise. Each row changes exactly one feature and compares
the rendered pixels.

**On a media clip (real decoder bound):**

| Feature | Differing bytes | Verdict |
|---|---|---|
| transform opacity 0.5 | 1,465,612 | EXECUTED |
| brightness 150% | 1,205,566 | EXECUTED |
| contrast 150% | 1,365,346 | EXECUTED |
| mask left half | 1,602,700 | EXECUTED |
| keyframed opacity @1500 vs @500 | 6,675 | EXECUTED |

**On a procedural colormatte solid:**

| Feature | Differing bytes | Verdict |
|---|---|---|
| transform opacity 0.5 | 2,073,600 | EXECUTED |
| brightness 150% | 0 | INERT |
| contrast 150% | 0 | INERT |
| mask left half | 1,814,400 | EXECUTED |
| keyframed opacity @1500 vs @500 | 0 | INERT |

Conclusions (proven): the effect chain, masks and keyframe evaluation execute
for media clips in the production render path. For procedural solids, effects
and keyframed opacity are inert while masks and transform opacity apply - a
preview/export consistency question, not yet classified as a defect.

The earlier four-hour ablation ("features INERT", 0 differing bytes) is
superseded for media clips by this probe. Its zero result is consistent with
the sampled timestamps not having an effect-bearing clip active (a sampling
artifact), but that is not yet confirmed - a targeted timestamp probe remains
open. The ablation follow-up at t=0 again showed 0 differing bytes with 880
effect-bearing clips touched project-wide.
