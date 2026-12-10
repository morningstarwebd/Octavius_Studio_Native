# 27 — Reader Lead-Ahead Architecture and Qualification Plan

Status: PLAN ONLY. No implementation in this phase. Evidence basis: Phase A
performance investigation (doc 25, 2026-12-10) on Build 9.3.

## 1. Evidence summary (measured, run 7/8/9)

| Measurement | Value | Source |
|---|---|---|
| Sequential publish decode (median) | 122 ms (~8 frames decoded forward) | `reader: published cached frame to ring … decode_us` |
| Per-frame decode+pipe cost | ~15 ms/frame under load | derived: 122 ms / ~8 frames |
| Continuous decode capacity | ~66 fps sequential | derived: 1000/15 |
| Segment-switch publish (median / max) | 326 ms / 760 ms | low-ordinal publishes after `open()` |
| Reader publish cadence | ~3/s (200 ms gate sleep + decode) | beat timestamps |
| Playback need | 30 fps | timeline |
| Tick skip reuse | 1 of 65 publishes (frame 0, preroll hold) | `cache-skip fired` count |
| Presented @1280×720 | 171 frames / ~16 s ≈ 10.7/s, deadline misses 86 | perf snapshot |
| Presented @640×360 | ~31/s | run 3 perf snapshot |
| Tick render (median, cached window) | 34 ms — still rendering live | `[TICK]` samples |
| GRAPH_EXEC cached window | ~11/s (was ~22/s pre-identity-fix) | log buckets |
| Bake-after-play latency | 279 s for one 60-frame chunk | GStreamer cursor-capacity timeouts, retry cadence ~5 s/frame; artifact content valid (244,552 B vs 292,176 B baseline) |

Root structural facts:

- Reader (`preview_render/reader.rs`) chases `preview_scheduler.desired_index()`:
  wakes ≤5 Hz (gate timeout 200 ms; nothing wakes it on transport change),
  decodes forward to current desired, publishes one frame, sleeps.
- Tick loop (`preview_loop/render.rs:389`) skips live render only when the
  reader marker equals the exact desired frame at check time — a race the
  chase design almost always loses.
- Disk I/O is not dominant post-warm. Decoder startup dominates segment
  switches; sequential decode+pipe dominates steady state.

## 2. Ring semantics constraint (verified in `preview_pipeline/ring.rs`)

- Capacity: 4 slots default, 8 hard max (`ring.rs:12-15`).
- `take_latest()` pops `ready.back()` (newest published) and discards all
  older ready frames (`ring.rs:576-597`). Presentation always shows the
  newest published frame; there is no by-frame-index selection at consume.
- Publish gates: generation fence + within-era revision fence
  (`ring.rs:465-510`).

Consequence: **lead-ahead frames must not be published into the ring before
they are due.** Publishing frame N+5 while the playhead is at N would present
N+5 immediately. The ahead-of-playhead buffer must live outside the ring.

## 3. Proposed architecture (minimal diff: reader thread only)

```
ffmpeg segments ──decode──▶ reader-owned ahead queue ──due?──▶ ring ──▶ presentation
                              (bounded bytes)            │
                              scheduler.desired_index() ─┘ (poll 1–2 ms)
```

1. **Producer loop (reader thread).** Decode sequentially from the current
   chunk toward increasing frame indices into a reader-owned `VecDeque` of
   decoded frames, independent of the 200 ms beat. Each queued frame carries:
   frame_index, generation (captured at decode), revision (captured at
   decode), chunk identity.
2. **Publisher step (same thread).** When the queue head frame_index equals
   (or is ≤) `desired_index()`, publish it to the ring (existing publish
   path, dimension gate, marker set). When head is in the future, short
   sleep (1–2 ms) and re-check. No 200 ms gate sleep on this path.
3. **Bounded queue.** Cap by bytes, not only frames:
   `max_queue_bytes = 192 MiB` (≈52 frames at 1280×720×4; ≈157 frames at
   640×360×4). On allocation admission failure
   (`resource_pressure::request_memory_admission` / `record_allocation_pressure`),
   pause decoding (queue drains to ring, live path covers) — never block,
   never abort. Queue depth and bytes logged at debug for qualification.
4. **Segment pre-open.** When frames remaining in the current segment ≤
   pre-open threshold (start: 20 frames ≈ 300 ms decode runway), spawn the
   next segment's decoder (`SegmentSequentialReader::open`) while continuing
   to decode current tail. At boundary: swap reader, close old child.
   Two children coexist briefly; both are owned and closed by the reader
   thread. Spawn-only cost must be measured (Q1) before fixing threshold.
5. **Revision invariant (correctness-critical).** Stamp each frame with the
   snapshot revision at DECODE time. At publish, if decode revision ≠
   current snapshot revision, drop the frame and flush the queue
   (reposition under new table). This deliberately narrows the existing
   publish-time stamping rule for ahead frames: pre-edit pixels must never
   publish under a post-edit revision. Undo case loses reuse (re-decode)
   but can never show wrong pixels — safe direction.
6. **Seek / loop / edit repositioning.** Desired discontinuity (backward
   jump, forward jump beyond queue tail, generation change, revision
   change): flush queue, reposition reader to the chunk containing desired
   (existing restart/open logic), resume producer. Forward jump within the
   same segment: decode-forward via `frame_at` as today.
7. **Pause/stop.** Pause: publisher stops (head > frozen desired), producer
   may keep filling to cap then blocks on cap (no spin). Resume continues
   if generation/revision still match; otherwise flush per (5)/(6).
   Stop flag checked per decoded frame and per publisher iteration.
   Blocked pipe read worst case: one frame read; child killed on drop.
8. **P0 alloc fix (bundled, independent).** `reader.rs:90`
   `vec![0u8; frame_bytes]` → `try_reserve_exact` + resize/record pressure,
   error → `PreviewError::DecoderFailed` (reader clears skip marker, live
   owns frame). Same defect class as the two fixed sites
   (`preview_loop/render.rs:1398`, `commands/preview.rs:754`).

Non-goals: no cache identity changes, no tick-loop redesign (existing skip
check at `render.rs:389` stays), no ring capacity/semantics changes, no
export changes, no API work.

## 4. Qualification sequence (measurement gates before each next step)

| Step | Work | Gate evidence |
|---|---|---|
| Q0 | P0 fallible `read_frame_bytes` + existing reader tests | crate tests pass; pressure path returns Err (code-reviewed; fault injection optional) |
| Q1 | Baseline harness on current build (exists: qual7/qual8 drives + trace logs) | decode_us p50/p95, switch-stall gaps at chunk boundaries, spawn-only cost sample |
| Q2 | Producer+publisher loop behind existing `enabled` gate (reader.rs only) | trace: queue depth samples, publish cadence ≥25/s in cached window, zero 200 ms beat artifacts |
| Q3 | Bounded-queue sizing sweep (32/52/96 frames @720p) | presented/s, shell working set, pressure events per depth; choose smallest depth sustaining gate |
| Q4 | Segment pre-open | publish gap at chunk boundaries ≤ 2 frames missed (tick outcomes), switch decode_us p95 down vs 326 ms median baseline |
| Q5 | Correctness suite: edit-during-play, seek storm (×8), loop wrap, pause/resume, close-during-decode ×3, dimension-refusal config (640), restart persistence | zero stale publishes (rev stamps in trace), frame identity == desired at presentation, close ≤2 s / 9 phases, no orphan ffmpeg after exit |
| Q6 | Sustained-rate attempt @1280×720, 30 s continuous, cached range | presented ≥28/s sustained; if unattainable on this 8 GB loaded box, record attainable rate + limiting stage (tick render vs present tap vs decode) — gate is evidence, not a forced pass |
| Q7 | A/V drift measurement (needs audio-clock evidence path first: log audio sink presentation position vs video frame pts at debug) | drift ms over 60 s across audio-clip range; reported value, target <33 ms |

Abort/stability recheck (P5 from Phase A prioritization) folds into Q5/Q6:
memory pressure events counted, zero aborts, close-during-decode clean.

## 5. Risks and open questions to resolve during Q1–Q2

- Ring `take_latest` discards older ready frames: publisher must not let
  ahead frames plus tick frames interleave wrongly — tick publishes live
  frame N into ring while reader queue holds N (same frame). Marker/skip
  check happens before tick render; if tick already rendered N, reader
  publish of N must lose gracefully (existing newest-wins + generation
  fence). Verify no double-present artifacts in trace.
- Decode CPU contention on 8 GB loaded box: ahead-decode steady state needs
  ~30 fps × 15 ms ≈ 45% of one core; tick frees its render budget as skip
  hits rise. Measure both stages simultaneously (Q2 trace already logs both).
- ffmpeg child lifecycle on cancel/exit: verify no orphan processes after
  close and after kill-switch stop; consider Job Object assignment only if
  orphans observed.
- Pause generation semantics: confirm whether pause bumps
  `preview_generation`; determines queue retention across pause (step 7).
- Queue stamp rule change (5) interacts with undo-reuse expectations:
  acceptable loss (re-decode), must be reflected in reader module docs.

## 6. Rollback

Feature stays behind the existing preview-render `enabled` flag. Disabling
cache render returns playback to live-only (current behavior). No persisted
format changes; no migration. Identity/schema unchanged (v2).

## 7. Out of scope for this plan

Mixed-format matrix, settings-change qualification, API product decision,
TS-armed UI close validation, export pipeline — tracked separately in
docs 25/26.
