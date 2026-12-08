# PRA-09 — 34-Clip Preview Scalability Investigation Report

Investigation only. No implementation changes were made. Frozen PRA-08-FU1
work untouched.

## A. Executive findings

- Preview degradation with clip count **could not be cleanly isolated**:
 workload construction by UI automation partially failed (see Limitations),
 and the machine was under heavy concurrent load (647 MB–2.8 GB free RAM
 fluctuating; unrelated user builds running). Within those limits:
- **3-clip baseline (A2 clean run):** loop playback sustained
  2,315 render requests with 0 dropped frames and 7 live-underrun events
  over the measurement window. Per-frame composite p50 ≈ 0.5 ms,
  readback p50 ≈ 1.9 ms, IPC copy p95 ≈ 0.4 ms — presentation path is not
  the bottleneck at this scale.
- **40-clip sequential (B1, target was 34; +6 from resume overshoot):**
 GPU execute p95 114 ms, max 7,959 ms (n=165 `PIPELINE_TIMING` samples in
 shell log); sampler GPU util p95 21% (max 50%), shell WS max 460 MB.
 Sparse "done streamed" lines (69 over ~17 min incl. build/idle) — most
 renders take cache/fast paths whose log lines differ.
- **Layer-count effect: NOT measured.** B2 construction failed (below).
- Dominant observed pathology at *all* scales: frames wait long between
 decode-complete and eval stamps (`frame.decode_to_eval` p50 15.6–18.1 s),
 while GStreamer live windows produced almost no frames
 (`diag.gst.frames_pushed=16` in A v1 session vs 2,121 render requests).
 The preview is mostly **waiting on decode availability / snapshot
 rebuilds**, not compositing or IPC.

## B. Test environment

- CPU Intel i5-10300H (4C/8T), RAM 8,029 MB, GPU GTX 1650 4 GB
  (197 MiB used at idle), C: 3.0 GB / D: 12.1 GB free at preflight.
- Binaries: release `C425F8A42C7251BE8007BD2377B1FE1829482EAA4A554DFE70471E7358123EFB`
  (80,509,952 B) used for all PRA-09 runs; debug
  `F9C70D51BB4C15F4F72968238E843C718B7B646889243807B54D9221B620DDA0` recorded
  but not used for PRA-09 measurements.
- Fresh WebView profiles per workload (`wv2-pra09-a`, `-a2`, `-b1`, `-b1b`,
  `-b2`). Dev server: project-stable `node scripts/dev-stable.js webpack`
  (an earlier hand-started turbopack instance was found wedged and replaced;
  environment issue, not a product defect).
- Fixture media: `verify/parity/media/clip.mp4` (2 s, 320×240, 30 fps).

## C. Workload matrix

| Run | Intended | Actual (verified) | Layers | Notes |
|---|---|---|---|---|
| A v1 | 3 seq V1 | 1 effective clip @~32 s (drops 2–3 rejected overlap) | 1 | Cumulative counters (build+scrub+play) |
| A2 clean | 3 seq V1 | 3 clips @41–47 s (1 drag + 2 dispatch clones) | 1 | Loop play; 41 s black head |
| B1 | 34 seq V1 | 40 clips seq (resume overshoot +6) | 1 | Shell-log + sampler evidence |
| B2 | 17 V1 + 17 V2 | FAILED: ADD_TRACK reported applied but track absent in project; clones to it dropped. Playback = 1 clip | — | Layer effect unmeasured |

## D. Measurement results (selected)

**A v1 cumulative counters** (build+scrub+playback, 286 perf keys dumped):
render_requests=2,121; published=2,236; cache-hit=121; live-underrun=2;
overrun=100; decode_error=0; `render.loop.iteration.p95`=86,772 µs;
`render.frame.total.p95`=80,733 µs; `frame.composite.p50`=4,353 µs;
`frame.ipc_copy.p95`=379 µs; `frame.ring_wait.p50`=29 µs;
`project-clone.max`=83,063 µs; `snapshot.build.max`=1.29 s;
`gst.frames_pushed`=16; `gst.ms_since_last_produce`≈17,762 ms at dump.

**A2 clean playback delta** (30 s loop play): render_requests Δ=2,315,
completed Δ=2,307, dropped=0, live-underrun Δ=7, decode_error=0.
Absolute gauges at end: composite p50 540 µs, readback p50 1,858 µs,
iteration p95 260 ms (includes idle waits — not pure cost),
decode_to_eval p95 18.1 s (stamp-join metric; see Limitations).

**B1 shell log** (release, 40 clips): `gpu_execute_ms` p50=5, p95=114,
max=7,959 (n=165). Sampler: GPU util p95 21%/max 50%, GPU mem max 370 MB,
shell WS max 460 MB, CPU ≤11.8% of 8 threads.

**Scrub:** cold seeks showed Buffering states; captured PV ages were
30–677 ms on captured lines, but most seek invokes produced no captured
PV lines (console capture loss + invoke latency under load made exact
time-to-correct-frame distributions unreliable — flagged inconclusive).

## E. Bottleneck attribution

1. **Decode availability / frame-source split (primary, confidence: medium).**
   Evidence: gst live windows produced 16 frames vs 2,121 render requests
   (A v1); `decode_to_eval` p50 15.6 s (A v1) / p95 18.1 s (A2). Frames are
   apparently decoded via the cancellable fetch path and/or held in decoder
   buffers far ahead of eval. The stamp-join metric can inflate under
   looping (stale joins across loop iterations), so magnitude is uncertain,
   but the gst-production near-zero count is a hard counter.
   Scales with: not yet isolated (present at 1–3 clips already).
2. **Snapshot rebuild per render (secondary, confidence: medium).**
   `project-clone` count 1,448 in A v1 (p50 1.7 ms, max 83 ms);
   snapshot build max 1.29 s (first-frame). Per-render project clone +
   snapshot build is a recurring CPU cost on the render loop.
3. **GPU execute outliers (minor, confidence: low-medium).** p95 114 ms,
   max 7.9 s in B1 log; p50 only 5 ms — outliers likely warmup/contention,
   not steady-state compositing cost. Composite itself is sub-ms p50.
4. **IPC / presentation ring: not a bottleneck** (copy p95 0.38 ms,
   gate p95 0.32 ms, ring_wait p50 0.03 ms).
5. **CPU/RAM saturation: not observed** (CPU ≤15% total, WS ≤460 MB);
   stalls are waits, amplified by machine load from concurrent processes
   (FreeMB swung 647–2,832 during runs).

## F. Corrective plan (not implemented)

1. **Decode-source attribution instrumentation** (smallest first step):
   count frames by source (gst live window vs fetch path) and expose
   per-frame decode-wait (decode_complete − request) percentiles in the
   perf snapshot. Files: `preview_loop/perf.rs`, `preview_pipeline/render.rs`.
   Expected outcome: definitive split of decode-availability vs throughput.
2. **Snapshot reuse by revision**: verify whether render loop rebuilds
   snapshot per frame despite unchanged revision; if so, cache by
   (generation, revision) with clone only on change.
   Files: `preview_loop/render.rs`, `preview_pipeline/snapshot.rs`.
   Regression risk: stale snapshot serving (existing stale-serv counters
   must stay 0-growth); test: existing preview_pipeline tests + scrub
   correctness spot-check.
3. **Live-window production fix** (only after (1) identifies why gst
   windows produce ~0 frames during playback): likely in
   `state/media` decode providers / warmer interaction.
4. **Fixture**: build B2 via verified project-file construction (write
   project JSON with 17+17 layered clips, load via project load command)
   instead of UI drags; verify clip/track counts from `get_project`
   before measuring.

Runtime acceptance for any fix: A/B delta harness rerun (3 vs 34 seq vs
17+17 layered, same media), thresholds on iteration p95,
decode_to_eval p50 (<100 ms), live-underrun count, and time-to-correct-
frame after cold seek — all measured on an unloaded machine.

## G. Limitations

- B2 layer isolation failed (automation); layer-count effect unmeasured.
- B1 = 40 clips not 34 (resume overshoot); A v1 = 1 effective clip.
- Scrub time-to-correct-frame: capture loss + invoke latency under load;
  distributions inconclusive.
- `decode_to_eval` joins stamps by frame index and inflates under looping
  and sparse decode production; treat magnitude with caution.
- Perf counters are cumulative per session; v1 A run mixed build/scrub/play.
- Machine load from concurrent user processes (incl. an unrelated rustc
  build) confounds absolute timings; relative A/B comparisons within the
  same session setup are the reliable signal.
- No release-vs-debug separation needed: all PRA-09 runs used release.

## Follow-up (gate decision: pass 1 complete, acceptance pending)

Evidence added after the gate review; same rules (no implementation).

**Q1 — Exact 34-clip multi-layer fixture: SOLVED via hydrate.**
UI-drag and per-clip `ADD_CLIP` dispatch construction both failed
(dual-store revert race: native-store dispatches applied momentarily,
then TS store sync overwrote them; ADD_TRACK reported applied then
vanished). Constructing the full project JSON and calling
`octavius_project_hydrate` once worked atomically: verified via
`octavius_get_project` — V1=17 clips, V2=17 clips (same 0–34 s ranges,
fully overlapping), +1 kept A1 audio companion = 35 total, tracks
V1(order0)/V2(order1)/A1(order2). This is now the reliable fixture path.

**Q2 — Frame source split: partially resolved.**
Counter deltas (A2 clean playback): 2,315 render requests with
`gst.frames_pushed` near-zero in A v1 (16 total) — most frames are served
by the cancellable fetch/decode path and cache, not GStreamer live
windows. `decode_to_eval` stamp joins (p50 15.6 s) inflate under looping
and sparse decode production and must not be read as pure wait time.
Reliable waiting evidence: live-underrun events (A2 Δ=7, A v1=2) and
PV scrub ages (30–677 ms captured). A per-frame source/wait attribution
still needs the instrumentation proposed in §F(1).

**Q3 — 7.9 s GPU outlier: explained.** It is the cold ATTACH render
(frame=1710, `reason=attach`): SolidColor node 2,102 ms + Transform
4,533 ms + Media fetch 493 ms + graph build 211 ms ≈ 7,959 ms, first
execution shader/texture warmup, superseded mid-render. Not steady-state
playback cost. The only other >500 ms sample (1,549 ms) is likewise early.

**Q4 — Scrub/cold-seek latency: bounded but poor under load.**
FU2 cold seek to 20 s (overlap region): first correct frame (#600)
completed ~41 s after seek issue (still in flight at the 20 s snapshot;
invoke latency included). Warm-seek latency could not be cleanly
separated (the cold frame completed inside the warm window). Earlier
A/B runs captured PV ages of 30–677 ms for completed scrub requests.
Interpretation: cold seeks into unprepared overlapping regions are
multi-second to tens-of-seconds on this loaded 8 GB machine; warm
revisits are sub-second when the frame cache holds the frame.

**Repository reconciliation (98 → 128 dirty during pass 1):** concurrent
external work in the same tree (AI gateway, VCS commands/tests, new
TS features/tests, one deleted caption-backend file) — verified by
status listing. PRA-09 itself modified zero tracked files (harnesses in
%TEMP%, evidence in D:\octavius-tauri-target\, this doc + FU addendum
sections only). FU sampler: shell CPU ≤8.2% of 8 threads, WS ≤347 MB,
GPU util p95 3% — the shell is waiting, not saturating.

## Gate decision (pass 1 + follow-up)

**Investigation substantially complete; acceptance pending. Corrective
implementation NOT authorized.** Frozen findings:

- Q1 fixture construction: resolved (hydrate + `get_project` verification).
- Q3 GPU outlier: resolved (cold attach warmup; steady-state GPU execute
  p50 3–5 ms, p95 99–114 ms — p95 cause unestablished, attention retained).
- Repository preservation: confirmed (zero PRA-09 tracked-file changes).

Outstanding evidence gates (no optimization authorized meanwhile):

1. **Decode-source attribution** — per-frame source and waiting-time
   attribution. Any production-code instrumentation needs prior approval
   of files + behavioral impact.
2. **Controlled seek/playback rerun on an unloaded machine** — clean
   cold-vs-warm seek separation. The ~41 s cold-seek observation stands
   as a serious observed failure but is not a clean acceptance benchmark
   (concurrent load; shell itself was waiting, not saturated: CPU ≤8.2%,
   WS ≤347 MB, GPU p95 3%).

Separately tracked defect (not a preview-performance issue): the
dual-store sync race where native-store `octavius_dispatch` additions
(ADD_CLIP/ADD_TRACK) are overwritten by TypeScript store synchronization.
Hydrate-and-verify is the controlled-fixture workaround; the sync defect
itself is recorded here for the project-state workstream.

## H. Preservation confirmation

- Preflight: branch `gstreamer` @ `494c3d7`, 98 dirty entries.
- Final: 128 dirty entries — increase is concurrent external activity
  observed during the investigation (unrelated rustc/cargo build in the
  same tree) plus this report; no PRA-09 code changes were made to the
  repo (harnesses/sampler live in %TEMP%; evidence JSON/logs in
  `D:\octavius-tauri-target\`).
- No commits, pushes, resets, cleans, stashes, or branch switches by me.
  No user processes killed (only my own shell/dev-server instances and
  their orphaned WebView2 children were started/stopped).
- PRA-08-FU1 frozen work untouched.

## §F item 3 acceptance record (2026-12-08)

Final state of the consumer-changing window reassignment, measured after the
reader-state handshake was implemented (`ReaderState` with explicit
`Producing/Blocked/Parked/Handover/Closing`, access lease, CAS
`Parked → Handover`, rebuild fallback on seek failure).

**Executables.** Candidate `5861F456CE80E5AB62E7D5BB4C0A112201303AF47E71CD85CDD549B04620C700`.
The recorded baseline `5721D6A6…` no longer exists on disk and its exact source
state was never captured; the comparison used a reconstructed behavioral control
`A7D8AD7453A467B5F8E4572A66D933D03708B80EB9E6F96881E84536FC97BAC6` (same HEAD,
same decoder sources, `try_claim_handover` forced to `false`). This is a
controlled substitute, not the original baseline.

**Fixture.** Reconstructed to the Q1 definition (17+17 layered `clip.mp4` clips,
V1/V2, 30 fps, 320×240) and validated via `octavius_get_project` before
measuring: 34 clips, 17 per video track, one source. The original saved
fixture was unavailable.

**Counterbalanced A/B (20 s playback, fresh shell per run).** Control → candidate:
rebuilds 3 → 0, FPS 26.1 → 30.6, render underruns 110 → 39, capacity deferrals
27 → 1, published frames 522 → 612. Candidate → control: rebuilds 0 → 4, FPS
30.4 → 26.7, underruns 37 → 74, deferrals 0 → 6, published 608 → 534. Direction
was identical in both orders; peak working set (533–610 MB) showed no
consistent difference, and memory pressure on this machine makes absolute FPS
values unreliable. The shell diagnostics exporter does not surface
`reassigned_windows/parked_windows/blocked_windows`; rebuild avoidance is
inferred from `recycled_windows = 0` plus the integration test's direct
assertions (`reassigned_windows` +1 with `recycled_windows` unchanged).

**Tests.** Decoder integration file (software decode, serial): **10 passed,
0 failed, 1 ignored**, three consecutive runs. Library suite: **105 passed,
0 failed, 2 ignored**. `two_consumers_keep_independent_positions` was
corrected, not weakened: its ±100 ms first-served-frame assertion contradicted
the documented peek late-fallback (`take_for_inner`) for a single-keyframe
source; it now asserts the actual contract (never a future frame, both
consumers served, serving one does not starve the other, two live windows,
8+8 capacity).

**Multi-source.** `clip663.mp4` alongside `clip.mp4`: decoder-level test passes
(both sources open, isolation, EOS recovery, bounded shutdown); shell playback
ran 21.6 s with no window error.

**Separate qualification (not attributed to reassignment).** Teardown of a
blocked hardware-decoded window crashes intermittently in the GStreamer
D3D12 path (`0xC0000005`/`0xC0000374`, device-removed `0x887a0006`); clean under
software decode, and independently documented pre-existing at HEAD. The
diagnostic test is `#[ignore]`d with that policy; decoder selection in
production was not changed. The software-decode result does not establish that
hardware-decoder shutdown is production-safe.

**Verdict.** The reassignment change passed its targeted performance
comparison: rebuild avoidance and throughput improvement were demonstrated in
both orders, multi-source isolation at decoder level, no window errors. Item 3
remains **partially accepted** at gate level because the comparison baseline and
fixture were reconstructed and the hardware-decoder teardown qualification is
unresolved.
