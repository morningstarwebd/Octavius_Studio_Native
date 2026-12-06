# PRA-09 Gate 1 — Decode-Source Instrumentation Proposal

Status: PROPOSAL ONLY. No code changes made. Awaiting explicit approval.
Scope: measurement-only instrumentation to establish per-frame source
(GStreamer live window vs fetch/decode vs cache) and waiting-time
attribution. No behavior, policy, scheduling, or decoding changes.

## Defect in current instrumentation (why attribution is impossible today)

`FrameTimings.decode_complete_at` is a **single global slot**
(`LAST_DECODE_COMPLETE` in `rust/export/crates/protocol/src/perf.rs`):
`note_decode_complete()` stamps "most recent decode, any frame";
`note_frame_eval_start(frame, gen)` seeds that frame's record with
whatever the global slot holds; `take_frame_timings` backfills from the
same slot. Consequences:

- A frame evaluated seconds after an unrelated decode inherits that
  stamp → spurious `decode_to_eval` values (observed p50 15.6 s).
- Only the GStreamer provider stamps decode completion
  (`gstreamer_provider.rs:1025`, the sole `note_decode_complete()` call
  site). Fetch-path frames never stamp — they inherit stale gst stamps
  or none. Source split is therefore unknowable from current counters.

## Proposed changes (measurement only)

1. **`protocol/src/perf.rs`** — add `source: FrameSource` to
   `FrameTimings` (`GstLive | Fetch | CacheHit | Unknown`, Copy,
   default Unknown). Replace the global slot with keyed stamps:
   `note_decode_complete_for(frame_index, generation, source)` upserts
   into the existing 256-slot timing table (same lock already used by
   begin/update/take). Remove global-slot seeding/backfill.
   Keep `note_decode_complete()` as a deprecated shim mapping to
   (0, 0, GstLive) only if external callers remain — expected: update
   the single call site instead and delete the shim.
2. **`decoder/src/gstreamer_provider.rs:1025`** — stamp keyed completion
   with the frame's index/generation + `GstLive` at the existing site.
3. **`preview_pipeline/render.rs`** (fetch paths) — stamp keyed decode
   completion with `Fetch` at fetch-return sites inside
   `render_frame_fast` / `render_frame_cancellable`, where the decoded
   frame index is known.
4. **`preview_loop/render.rs`** (eval sites, lines ~881/~989 + cache-serve
   branch) — pass through the frame's source at `note_frame_eval_start`
   (cache-serve tags `CacheHit`).
5. **`preview_loop/perf.rs`** — split `frame.decode_to_eval` distribution
   by source (`frame.decode_to_eval.{gst,fetch,cache}.p50/p95/max_us`)
   and add presented counts `frame.source.{gst,fetch,cache}`.
   Accumulator stores the enum alongside existing stamps (no new lock).

## Behavioral impact

- No decision reads these stamps (existing measurement-only contract in
  `perf.rs` header preserved and extended).
- Cost: one extra fixed-table lock acquisition per decoded frame on the
  decoder thread (table find is O(256) worst-case, same pattern as
  existing begin/update); enum copy per record. No allocation in any
  record path (fixed slots).
- Callback/audio paths untouched. Frame selection, lead, ring, cache
  policies untouched.

## Tests proposed

- `perf.rs` unit: keyed stamps do not cross-join (decode frame A, eval
  frame B → B has no decode stamp); source survives take(); superseded
  generation records cannot leak stamps (existing table tests extended).
- `preview_loop/perf.rs` unit: per-source distributions sum to presented
  counts; unknown-source frames counted separately.
- Runtime acceptance: FU2-style run (34-clip verified fixture) reporting
  per-source presented counts + decode_to_eval p50/p95 per source during
  cold seek and playback phases.

## Files touched (if approved)

- `rust/export/crates/protocol/src/perf.rs`
- `rust/export/crates/decoder/src/gstreamer_provider.rs` (1 call site)
- `apps/desktop/src-tauri/src/preview_pipeline/render.rs`
- `apps/desktop/src-tauri/src/preview_loop/render.rs`
- `apps/desktop/src-tauri/src/preview_loop/perf.rs`

## Gate 2 readiness note

Controlled cold-vs-warm rerun requires an unloaded machine. At proposal
time: 852 MB free RAM with user applications active (Brave ×4 ≈1.4 GB,
opencode, Memory Compression 943 MB) — rerun now would not be controlled.
The FU2 harness (`pra09fu2.mjs`) is ready; cold settle should be raised
to ≥45 s based on the pass-1 observation.
