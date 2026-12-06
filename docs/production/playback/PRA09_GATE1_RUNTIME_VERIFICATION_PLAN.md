# PRA-09 Gate 1 — Runtime Verification Plan

Status: PLAN ONLY. No code changes. Runtime verification executes after
Gate 1 acceptance, on a machine state suitable for controlled measurement
(current load at plan time: 835 MB free, user applications active — Gate 2
conditions do not yet hold; Gate 1 runtime verification should also wait
for a quieter window so distributions are interpretable).

Prerequisite build: rebuild the debug shell with Gate 1 code
(`cargo build -j 1`, `RUST_MIN_STACK=16777216`, `LIBCLANG_PATH` as before);
record new binary size/SHA-256. No further code changes without separate
approval if a defect is exposed.

## 1. Exercises per source path (real desktop shell, fresh profile)

Fixture: verified 34-clip project via `octavius_project_hydrate`
(17 V1 + 17 V2 overlapping, `clip.mp4`), plus the media still in library.

| Path | Exercise | Required proof the path actually occurred |
|---|---|---|
| GstLive | Steady playback from 0 (fast peek path) ≥60 s | `frame.source.gst_live.presented` delta > 0 AND `decode_to_eval.gst_live` populated |
| Fetch | Playback/scrub through transformed/effected region forcing generic render (e.g. add a Transform via UI, or multi-layer overlap where fast path refuses), plus paused stills | `frame.source.fetch.presented` delta > 0 AND `frame.fetch_wait.*` populated |
| CacheHit | Scrub 20 s → 5 s → 20 s (warm revisit) | `frame.source.cache_hit.presented` delta > 0 **agreeing with** independent `render-loop.cache-hit` counter delta > 0 (attempted revisit alone is not proof) |
| Unknown | First frames after launch before any decode stamp; optionally a mismatched-fps source | `frame.source.unknown.presented` delta > 0 early, then decays as paths stamp; Unknown frames carry zero decode-latency samples |

## 2. Counter cross-checks

Snapshot `octavius_perf_snapshot` before/after each exercise; retain both.
All deltas below are over the **same snapshot interval** [before, after]
and the same cumulative counter scope.

- **Exact invariant:** Σ per-source presented deltas ==
  `frame.presented` delta over the identical interval. Any mismatch
  fails verification (no tolerance).
- **Distribution-window qualification (explicit):** latency
  distributions (`decode_to_eval.gst_live`, `fetch_wait`) are computed
  over the accumulator's last 120 samples only. Latency sample count is
  therefore **not** expected to equal presented count, cumulative or
  per-source. CacheHit frames contribute zero decode-latency samples;
  Unknown frames contribute zero (they have no joined stamp by
  construction) and must never inherit another source's timestamp.
- Fetch presented frames contribute **zero** samples to
  `decode_to_eval.gst_live`.
- Transport-frames comparison (presented delta vs playhead delta × fps,
  ±5%) is a sanity check only — presentation can legitimately lag or
  repeat frames; it is not a correctness invariant.
- PV console `done` counts cross-checked against presented deltas.

## 3. Generation-staleness check (identity-based, not percentile-based)

A low p95 alone does not prove staleness safety (stale attribution could
hide in the tail or be misclassified Unknown). Required evidence:

- Seek storm: 20 rapid seeks alternating 5 s/25 s while paused, then play.
- **Identity proof:** after the final seek, the first GstLive-presented
  frame's joined stamp must satisfy `decode_complete_at >= seek_epoch`
  (stamp produced after the generation change), equivalently its
  `decode_to_eval` sample ≤ time since that seek. Any GstLive sample
  with `decode_to_eval` greater than the time since the last generation
  change is a stale-attribution failure, regardless of percentiles.
- Mechanism evidence cited alongside: invalidation on tick-generation
  change + consume-once seq (code paths in `preview_loop/render.rs` /
  `perf.rs`), so the runtime check verifies the mechanism, not just
  aggregate outcomes.
- Unknown presented may rise transiently right after seeks (honest
  unclassified), but must not remain permanently elevated: GstLive
  presented resumes accumulating within seconds post-storm.

## 4. Evidence retained

- Perf snapshots (full key dump) before/after each exercise: JSON.
- Shell stdout log slice (RUST_LOG/tracing lines with timestamps) for
  the playback window; PV console capture file.
- OS sampler CSV (shell CPU/WS, GPU util/mem, free RAM) for the run.
- Binary SHA-256, profile dir, project verify counts (`get_project`:
  17+17), machine load preflight (FreeMB, top processes).
- Gate 2 harness (`pra09fu2.mjs`) reused unchanged for seek phases
  where applicable; cold settle ≥45 s.

## Pass criteria (Gate 1 closure)

1. All four source classes exercised with presented delta > 0 **and**
   independent counter agreement where available (CacheHit must agree
   with `render-loop.cache-hit`; Unknown may be early-frames only).
2. Per-source presented deltas sum **exactly** to total presented delta
   over identical snapshot intervals (no tolerance; the ±5% transport
   comparison is sanity-only).
3. GstLive decode_to_eval p95 < 1 s steady-state (artifact resolved).
4. No stale-generation attribution: post-seek GstLive samples satisfy
   stamp-after-seek identity (§3), not merely percentile bounds.
5. Cache hits counted with zero decode-latency samples; Unknown frames
   carry zero decode-latency samples and never inherit a timestamp.
   Latency sample counts are NOT expected to equal presented counts
   (120-sample distribution window — stated in all reporting).
6. Fetch_wait reported as upper-bound decode latency (includes
   eval/composite/readback) — never relabeled as pure decode time.

## Execution hold

Approved for execution only under quiet-machine conditions. At approval
time the machine had 835 MB free with user applications active — do not
run yet, and do not kill/close user processes to manufacture quiet.
Rebuild (record hash) → verify 17+17 via `octavius_get_project` →
capture evidence per §4. Any criterion failure: stop, defect report +
separate correction proposal; no patching during verification.

Any failure: stop, report defect, propose correction separately.
No Gate 2 execution under this plan.
