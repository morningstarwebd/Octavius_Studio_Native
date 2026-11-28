# Export performance and memory report

All numbers in this file are **measured** in this repository; unmeasured claims are explicitly labelled. Build profile and host are recorded for every row. No p50/p95 is reported without at least five completed runs.

## Reproducible harness

```text
# Native runtime, release profile. Profile overrides are required on this host:
# default `lto = "thin"` / `panic = "abort"` hit a rustc metadata/OOM failure.
$env:CARGO_PROFILE_RELEASE_LTO='off'
$env:CARGO_PROFILE_RELEASE_PANIC='unwind'
cargo build --release --manifest-path rust/export/Cargo.toml -j 2 \
  -p ner-runtime --example export_profile

$env:OCTAVIUS_EXPORT_PROFILE='1'
$env:OCTAVIUS_PROFILE_W=1920; $env:OCTAVIUS_PROFILE_H=1080
$env:OCTAVIUS_PROFILE_FPS=30; $env:OCTAVIUS_PROFILE_FRAMES=300
$env:OCTAVIUS_PROFILE_RUNS=5
D:\octavius-tauri-target\release\examples\export_profile.exe
```

`OCTAVIUS_PROFILE_OUT` must be changed between workloads: the harness caches its generated `source.mp4` in that directory, so reusing a directory with a different resolution would silently measure the wrong source.

The harness prints the CPU/GPU/OS/rustc/FFmpeg build, the exact canonical config JSON, wall time per run, aggregated stage timers (total/min/avg/max), integer counters and sampled process working set. Working set is sampled once per second from the OS by a harness-only thread; it is an approximation, not a kernel peak counter, and is labelled as such.

## Baseline (previous session, n = 1 completed run)

Host: Intel i5-10300H, 8 logical cores, 7.8 GB RAM, GTX 1650 + Intel UHD, Windows 11. FFmpeg 9.0.2 (pinned SHA `3256173f3f8bffd7…`). Build: release with `lto=off`, `panic=unwind`, `-j 2`. Workload: 1920×1080 @ 30 fps, 300 frames, H.264/AAC/MP4, CQ quality 70.

| Stage | Total | Share of wall | Avg/frame |
|---|---:|---:|---:|
| `render_eval` | 72,716 ms | 79.6% | 242.4 ms |
| `ffprobe_validate` | 3,579 ms | 3.9% | — |
| `frame_encode_write` | 3,246 ms | 3.6% | 10.8 ms |
| `mux_and_encode` | 1,729 ms | 1.9% | — |
| `audio_mix` | 130 ms | 0.1% | — |
| **wall** | **91,318 ms** | 100% | — |

Run 0 produced a valid 28,325,411-byte MP4. Run 1 aborted with `memory allocation of 8294400 bytes failed`; **only one run completed, so no p50/p95 is claimed from this baseline**.

Attribution caveat: `render_eval` was a single opaque timer in this baseline. It could not distinguish media fetch, effects, compositing, grading, readback or graph construction. That gap is addressed by the current instrumentation below.

## Measured: workload A (n = 5, release)

Same host/profile as the baseline. 1280×720 @ 30 fps, 150 frames, H.264/AAC/MP4; `OCTAVIUS_PROFILE_OUT=…\octavius-profile-720p150`. All five runs produced identical 6,906,197-byte files; FFmpeg default backend; GPU produced 150/150 frames in every run.

| Run | Wall | Sampled peak working set | `media_fetch` | `readback` | `other_and_graph` | `composite` |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 29,915 ms | 219.9 MB | 6,253 ms | 5,013 ms | 5,113 ms | 2,475 ms |
| 1 | 18,251 ms | 217.9 MB | 4,932 ms | 2,837 ms | 2,681 ms | 1,418 ms |
| 2 | 13,037 ms | 291.9 MB | 3,485 ms | 2,151 ms | 2,038 ms | 1,230 ms |
| 3 | 15,579 ms | 329.1 MB | 3,561 ms | 3,085 ms | 2,773 ms | 1,546 ms |
| 4 | 15,393 ms | 374.6 MB | 3,403 ms | 2,093 ms | 2,116 ms | 1,237 ms |

Wall **p50 = 15,579 ms, p95 = 18,251 ms (n=5)**. Run 0 is a cold-cache outlier and is included, not discarded.

Counter `frame.readback_bytes` = 552,960,000 bytes = 150 × 3,686,400 RGBA bytes per run; the counter is per-run because `profile::reset()` runs before each export.

`raster.effects`, `raster.grading` and `raster.transition` are exactly 0 ms: this workload has no effects, grading or transitions, so those zeros are expected, not vacuous evidence.

**Memory signal:** sampled working set rises from ~220 MB to ~375 MB across five in-process exports. This is an observed growth, not a proven leak; a plateau-vs-linear test is required before assigning a cause.

## Measured: workload B (n = 2, release)

1920×1080 @ 30 fps, 300 frames, same host/profile. Both runs produced identical 28,325,411-byte MP4s; GPU produced 300/300 frames per run.

| Run | Wall | Sampled peak working set | `media_fetch` | `readback` | `other_and_graph` | `composite` |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 34,064 ms | 487.8 MB | 7,303 ms | 6,914 ms | 6,419 ms | 4,412 ms |
| 1 | 30,724 ms | 592.1 MB | 7,837 ms | 6,536 ms | 6,038 ms | 4,007 ms |

**n=2 is too small for p50/p95; the harness printed a degenerate p95 below p50 because its nearest-rank index was wrong.** That harness bug was fixed (`(percent*n).div_ceil(100)-1`); the numbers above are raw runs only.

The earlier 91.3 s baseline with an opaque 72.7 s `render_eval` is retained above. The current 31–34 s runs are **not proof of an optimization**: no renderer logic changed between them, but host load, fixture cache state and FFmpeg/Defender scanning can differ. The defensible statement is that the new stage breakdown accounts for ~25 s of the ~31–34 s wall in raster work, led by media fetch, readback and graph/other.

## Current instrumentation (implemented)

`ner-runtime/src/profile.rs` now accumulates:

- stage timers: `pipeline_total`, `audio_mix`, `graph_eval`, `render_eval`, `frame_encode_write`, `mux_and_encode`, `ffprobe_validate`, `atomic_promotion`;
- renderer sub-stages reported by `RenderPipeline::render_frame_timed`: `raster.media_fetch`, `raster.effects`, `raster.composite`, `raster.grading`, `raster.transition`, `raster.readback`, `raster.other_and_graph`;
- counters: `backend.gpu_frames`, `backend.cpu_frames`, `frame.readback_bytes`;
- min/avg/max/total for every stage.

Profiling remains opt-in (`OCTAVIUS_EXPORT_PROFILE`); with it unset, guards store no `Instant` and record functions return after one atomic load.

## Memory ownership findings

- MP4 exports do **not** accumulate frames: `rust/export/crates/runtime/src/pipeline.rs:596-616` creates `ner_muxer::StreamHandle`; each rendered frame is written straight to FFmpeg stdin, and `finish()` performs the atomic rename. `VideoEncoder`'s `Vec<EncodedChunk>` is only used for picture sequences.
- The 8,294,400-byte failed allocation is exactly one 1920×1080 RGBA frame. GPU readback allocates a fresh `Vec` per frame (`rust/export/crates/renderer/src/pipeline.rs:1167`); the allocator high-water mark plus OS pressure is the leading hypothesis, not full-project frame retention. A bounded readback buffer pool would require an executor API change and has not been introduced speculatively.
- Sampled working set per run is the evidence used to test repeated-export growth.

## Measured: repeated-export memory plateau (n = 10, release)

1280×720, 30 fps, 60 frames, ten exports in one process with a 500 ms settle before each run (`OCTAVIUS_PROFILE_SETTLE_MS=500`). Ten identical 2,714,621-byte files were produced; no OOM.

| Run | Baseline working set before run | Sampled peak during run | Wall |
|---:|---:|---:|---:|
| 0 | 9.1 MB | 261.2 MB | 14,254 ms |
| 1 | 37.0 MB | 250.3 MB | 6,701 ms |
| 2 | 105.8 MB | 282.7 MB | 6,971 ms |
| 3 | 114.3 MB | 191.0 MB | 6,185 ms |
| 4 | 120.0 MB | 294.4 MB | 6,973 ms |
| 5 | 151.9 MB | 319.3 MB | 8,287 ms |
| 6 | 173.7 MB | 317.6 MB | 5,356 ms |
| 7 | 115.6 MB | 310.2 MB | 6,267 ms |
| 8 | 149.4 MB | 252.4 MB | 10,523 ms |
| 9 | 114.0 MB | 247.3 MB | 4,097 ms |

Wall min 4,097 ms, **p50 6,701 ms**, **p95 14,254 ms**, max 14,254 ms (n=10).

**Memory verdict:** the baseline rises during warmup (9→174 MB) and then oscillates between ~114 and ~174 MB; it does **not** grow linearly with export count. Peaks stay in a 191–319 MB band. This is evidence of *bounded* memory across repeated in-process exports, not of a leak. The earlier 2.5 GB figure described `VideoEncoder`'s picture-sequence fallback, not the measured MP4 streaming path. The 8.3 MB OOM on the old 1080p second run is attributed to allocator/OS high-water pressure in that host state, not to retained frame vectors.

## Bottleneck decisions (measured)

At 1080p/300 the raster work is distributed rather than concentrated: media fetch 7.3–7.8 s, readback 6.5–6.9 s, graph/other 6.0–6.4 s, composite 4.0–4.4 s per export. No single stage exceeds 40% of wall.

- **Media fetch (largest measured stage):** providers are already opened once per job (`provider_map.rs:125-163`), so the cost is per-frame decode/seek in the FFmpeg provider. Switching to sequential decode changes frame-addressing semantics and needs its own correctness gate. **Deferred with reason.**
- **GPU readback:** ~8.3 MB is allocated and copied per 1080p frame. Reusing the buffer requires changing `execute_with_textures` / `RenderedFrame` ownership across `ner-gpu` and `ner-renderer`. No measured allocation failure at current frame counts after the streaming fix; **deferred with reason**, pending the repeated-export plateau evidence.
- **Graph/other and composite:** already produced by shared renderer timings; any pass merging would risk changing alpha, blend and effect ordering. With no effect/transition workload measured, there is no evidence to justify it. **Deferred with reason.**

No renderer optimization was applied in this phase: doing so without a controlled before/after on an identical workload would be speculative and could silently change pixels.

## Benchmark workloads

| Workload | Configuration | Purpose |
|---|---|---|
| A — basic | 1280×720, 30 fps, 150 frames, one video layer | fast repeatability, p50/p95 |
| B — typical | 1920×1080, 30 fps, 300 frames, H.264/AAC | comparison with baseline |
| D — memory stress | repeated runs in one process / repeated processes | growth and cleanup |

GPU-heavy multi-effect workloads and native-vs-FFmpeg matched-quality A/B are **not yet measured** in this programme.
