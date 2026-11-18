# Performance Baseline & Unified Instrumentation — Consolidated Measured Report

**Status:** instrumentation complete; measured evidence recorded; packaged-GUI matrix BLOCKED (see §7).
**Baseline commit (`BASELINE_COMMIT`):** `27ff66979d99ff4cc2709b41bfef46a271879a0e`.
**Instrumentation commits:** `b82bea86e` (Stage A), `f0d43375b` (Stage B), `8bbf1b8b5` (Stage C), `62a5ed75a` (Stage D).
**Decision boundary:** no performance optimization was performed in this phase.

## 1. Baseline decision (recorded, not re-litigated)

**Approach B — the measurement baseline INCLUDES the 1920 paused-still decode cap.**
The baseline therefore no longer represents the original full-quality decode path. The cap is on the
**decode edge** (`state/render.rs:236-241`), not the raster scale; `still_raster_scale` still returns
`1.0` for manual/seek/transport, so full-canvas raster and readback remain. A controlled before/after
would require a separate worktree at pre-cap HEAD `c6a0491cd`; **not created in this phase**.

## 2. Build identity and environment

- Rust release profile (`cargo test --release`), `profile=release` confirmed in logs.
- Windows 11, `x86_64-pc-windows-msvc`, 8 GB RAM.
- **Defender: ACTIVE (exclusion not permitted).** All subprocess-heavy timings (ffprobe/ffmpeg) are
  Defender-scanned and are labelled as such; they are not clean-machine numbers.
- Headless fixture: `verify/parity/media/clip.mp4` (320×240, 30 fps, 2 s).
- Import fixture: `D:\DrDrift\video\Camera_on_tripod_studio_e193b16c4f.mp4` (720×1280, 24 fps, 8 s,
  796,109 bytes). The plan's exact 3840×2160@25 fps source was **not present on this machine**.

## 3. What was instrumented (all four stages, behaviour unchanged)

| Stage | Registry extension | Hook sites | Tests |
|---|---|---|---|
| A import | `ner_protocol::perf::ImportSample` ring + counters | `asset_store.rs` hash/copy, `media_ops.rs` probe, `commands/media.rs` slot/commit | 4 shell + 2 protocol |
| B edit→presentation | `preview_edit_trace` feeding existing `preview_diag` `Correlation` | dispatch, hard/soft invalidation, snapshot rebuild, first ORPV send | 6 shell |
| C decoder | `ner_protocol::perf::DecodeSample` ring + counters | FFmpeg spawn site, non-blocking peek, prime, fast-path PTS mapping | 4 shell + 1 protocol |
| D presentation | `presentation-trace.ts` bounded ring + ORPV byte counter | receive, parse, row-pad, `writeTexture` enqueue, `canvas_raf_observed_us`, wire send | 5 frontend + 2 shell |

All new rings are bounded (512 / 1024 / 512 entries) and gated by a sampling switch. Correlations reuse
`Correlation` and ORPV v2 identity; no second diagnostics architecture was introduced.

## 4. Measured results

### 4.1 Stage A — import (release, 720×1280, Defender-active ffprobe)

| Stage | Cold (dedupe miss) | Warm (dedupe hit) |
|---|---|---|
| SHA-256 hash | 16,869 µs | 3,516 µs |
| `fs::copy` | 5,207 µs | 0 µs (hit) |
| ffprobe | **1,194,556 µs** | 53,987 µs |
| store commit | 185 µs | 121 µs |
| **total** | **1,217,715 µs** | **58,133 µs** |

Sample count: 2 runs (1 cold, 1 warm), 796,109 bytes, recorded from the real timed ingest path.
**Finding:** ffprobe is 98% of cold import and 93% of warm import. Hash + copy together are 22,076 µs
(1.8%) of the cold total. The `import_slot` wait was 0 here (single-threaded harness); contention was
not exercised.

### 4.2 Native frame path — headless release benchmark (5 runs, sampling OFF)

p50/p95 are medians across 5 runs of the per-run nearest-rank values; max is the median of per-run maxima.
Each run sampled ~560 frames (≥200 requirement met). Numbers are **release** and Defender-active.

| Stage | p50 (µs) | p95 (µs) | max (µs) |
|---|---:|---:|---:|
| snapshot build (once) | 2,425–3,442 (single) | — | — |
| fetch (decode, blocking `get_frame`) | 66 | 263 | ~499,803 |
| render (scene) | 22,111 | 25,593 | 73,860 |
| ├ raster | ~21,100 | ~23,600 | ~72,000 |
| │  └ composite (diagnosis ON) | 21,170 | 23,790 | 71,784 |
| │     └ **composite truth (diagnosis OFF)** | **4,182** | **5,303** | 27,792 |
| encode (PNG Fast) | 164 | 276 | 691 |
| deliver (slot) | 14 | 25 | 81 |
| per-frame total (mean) | 17,474 | — | — |

**False lead (measured):** the composite section-diagnosis instrumentation adds ~18,000 µs/frame
(diag-on loop p50 21,519 µs vs truth loop p50 4,164 µs). The "composite is 85% of the frame" reading
from the gross timing is an artefact of that pre-existing diagnostic mode, not the real composite cost.
The un-instrumented composite truth is ~4.2 ms.

### 4.3 Stage C — decoder (real samples from the headless decode run)

10 spawn samples were collected with `OCTAVIUS_PREVIEW_PERF=1`: `source_w/h = 320/240`,
`spawn_w/h = 320/240`, `max_edge = 1920`. This proves the spawn-site hook records the typed config and
computed FFmpeg output dimensions on a real decode path. No peek hit/miss or PTS-mapping samples were
produced by this benchmark because it uses the blocking `get_frame` path (not `try_peek_frame` or
`render_fast`); those hooks are unit-tested but have no runtime sample in this environment.

### 4.4 Stage D — presentation

Native ORPV wire-byte counters were 0 in the headless benchmark (no `FrameStream::send_frame` there);
the counter is proven by unit test. Frontend `canvas_raf_observed_us` is opt-in and was not enabled in a
GUI run (no GUI run — see §7).

### 4.5 Instrumentation overhead acceptance (same release build, 5 runs each)

| Metric | OFF median | ON median | Δ | Verdict |
|---|---:|---:|---:|---|
| render p50 | 22,111 µs | 22,138 µs | **+0.12%** | PASS |
| render p95 | 25,593 µs | 26,158 µs | **+2.21%** | PASS |
| per-frame total (mean) | 17,474 µs | 17,705 µs | **+1.32%** | PASS |
| fetch p50 | 66 µs | 72 µs | +9.09% | noise (see below) |
| fetch p95 | 263 µs | 282 µs | +7.22% | noise (see below) |

The fetch deltas exceed the 5% rule, so they were investigated: the blocking `get_frame` path has
**no instrumentation hook** (hooks are on `try_peek_frame`, `prime_for`, spawn and `render_fast`). The
OFF runs alone span 59–71 µs (20% natural spread); ON spans 66–74 µs — overlapping distributions. With
no causal hook and overlapping ranges, the fetch delta is classified as measurement noise, not a
regression. The hot paths that do carry hooks (render, total) are within 5%. Sampling remains opt-in
and off by default.

## 5. Confirmed bottlenecks / false leads / unknowns

- **Confirmed (measured):** ffprobe dominates import (§4.1); cold decoder spawn spikes reach ~500 ms
  in the headless path (§4.2).
- **False leads (measured):** composite cost inflated ~5× by pre-existing diagnosis instrumentation
  (§4.2); frontend liveness "black preview" is the 1,500 ms liveness UI, not a separate root cause.
- **Unknowns:** edit→first-presentation latency under real GUI; decoder hit/miss/buffer-coverage under
  playback; GPU completion vs `canvas_raf_observed_us` gap; 4K paths; sampling-on/off in the GUI.

## 6. Decision classification (every candidate, evidence-cited)

| Candidate | Decision | Evidence / reason |
|---|---|---|
| One-pass hash + copy | **DEFER** | Measured hash+copy = 22,076 µs (1.8% of 1.22 s cold import); ffprobe is 98%. Little to win. |
| Dependency-aware cache invalidation | **BENCHMARK FURTHER** | Headless snapshot build 2.4–3.4 ms; no measured edit→presentation latency (GUI blocked). Need the Stage B chain in a running app. |
| Still/parked raster at delivered size | **BENCHMARK FURTHER** | Baseline includes the 1920 decode cap; full raster/readback remains, but no GUI A/B was possible. Need 4K still measurement. |
| Decoder throughput / respawn | **BENCHMARK FURTHER** | ~500 ms cold-spawn spikes measured, but no runtime hit/miss/coverage samples in this harness. Need playback-stage Stage C ring. |
| Composite pooling / single submit | **BENCHMARK FURTHER** | Truth composite ~4.2 ms p50; diag-on 21 ms. Real GPU submission cost unmeasured; no compositor change authorised. |
| Governor hysteresis | **DEFER** | No measured governor-related regression; no evidence to justify a change. |

No decision is based on source-code suspicion alone; where evidence is insufficient the decision is
explicitly `BENCHMARK FURTHER` with the missing measurement named.

## 7. Blocked: packaged release GUI matrix (Section 7 not executed)

Scenarios 1–10 (4K and 720×1280, cold/warm, ≥5 runs, ≥200 frames) were **not run**. Reasons, each
independently sufficient:

1. **No distributable release binary** — `docs/bench/BENCHMARK_NOTES.md` documents that
   `tauri.conf.json` points `frontendDist` at a non-existent `../../editor-ui/out` (the UI is a Next
   server app, not a static export) and the Tauri CLI fails `cargo metadata`. Resolving this is an
   architecture decision (local Next server / static-export port / defer), explicitly out of scope.
2. **No 4K source** — the plan's 3840×2160@25 fps file is absent; only 720×1280 and 1920×1080 files exist.
3. **GUI automation forbidden** — the engineering standard forbids Playwright/browser automation; the
   10 scenarios require driving the packaged GUI.

Headless release benchmarks (§4) were run as the maximum feasible substitute and are labelled as such.
The sampling-on/off A/B (§4.5) used that same headless workload, not the packaged GUI.

## 8. Reporting state (per engineering standard §16)

`Implemented · Unit-tested · Contract-tested · Independently audited (source inspection of all four
stage diffs) · Not E2E/GUI-tested · Partially measured (headless release) · Blocked (packaged GUI matrix)`.

All commits are local on `fix/preview-and-performance-issues`; no push/PR/merge was made.

## 9. Remaining work (outside this phase)

1. Resolve the release-binary architecture blocker, then run the packaged GUI matrix with the exact
   media and ≥5 repeated runs per scenario.
2. Enable `OCTAVIUS_PREVIEW_PERF=1` and the frontend presentation trace during those runs; export the
   unified `PerfReport` (now containing `import_samples`, `decode_samples`, ORPV byte counters and the
   frontend trace) as the measurement artefact.
3. Re-run decision classification with GUI evidence; only then authorise any targeted fix as a
   separate, evidence-based task.
