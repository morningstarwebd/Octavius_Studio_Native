# Preview Repair — Performance Benchmark History

Append-only. Measurements from different profiles, hardware, workloads and quality modes are never compared as if equivalent.

## 2026-11-19 — Baseline status

| Field | Value |
|---|---|
| Hardware | NVIDIA GeForce GTX 1650 (610.91, 4096 MiB), Intel UHD secondary, 1536×864 display |
| Release build identity | `D:\octavius-tauri-target\release\octavius-tauri-shell.exe`, rebuilt 2026-11-19 from source with resource telemetry |
| Media | 4K 3840×2160@25, 43.8 s; 720p 720×1280@30, 30.5 s |
| Workloads executed | Release smoke launch only (startup, attach, initial still) |
| Cold/warm | Not measured |
| Sample count | GUI operations: 0 |
| p50/p95/max | **Not available** — packaged GUI matrix blocked |
| CPU/GPU/VRAM/RAM/FFmpeg | Telemetry implemented and unit-verified; no release workload samples exported yet |
| Decoder throughput / coverage | Not measured in release |
| Raster / readback | Startup still observed at 540×960 in smoke log; not a benchmark |
| Before/after | Not applicable — Phase 0 is the baseline |

**Known debug-only evidence (for hypotheses only, never release truth):** 1.6–4.2 s paused still fetch; `held-underrun` with `silent_ms≈750`; restarts 2→9; 4K raster 3840×2160 / 33,177,600 bytes for a small monitor. See `PERFORMANCE_BASELINE_MEASURED_REPORT.md`.

No performance claim can be made until the released GUI matrix runs and produces cold/warm sample counts with p50/p95/max.

## 2026-11-19 — Release-profile 4K baseline (NEW: replaces the "no numbers" status)

**Source:** `docs/30_PREVIEW_PERFORMANCE/evidence/AB4K_COLD_2026-11-19.out/.err` (`ab_4k_live_path`, 5 runs x 20 frames, exit 0, media `303976.mp4` 3840x2160@25/43.8s/224.8MB, edge=960) and `docs/30_PREVIEW_PERFORMANCE/evidence/RELEASE_CDP_4K_2026-11-19.log` (packaged PID 7256, `profile=release`, 43 s playback). All numbers below are release profile; debug-only figures above remain hypotheses only.

| Metric | n | p50 | p95 | max | Condition |
|---|---:|---:|---:|---:|---|
| Cold 4K decode (fresh window) | 8 | ~1,970,000 us | ~2,300,000 us | 2,297,961 us | 5 fresh-process samples + 3 harness cold frames |
| Warm 4K decode | 100 (80 warm) | 737 us | ~1,500 us (warm-only est.) | 1,504 us | harness runs 1-4 |
| Composite (GPU node) | 100 | 4,194 us | 5,969 us | 37,751 us | harness |
| ORPV message copy | 100 | 124 us | 363 us | 508 us | harness (49.4 MiB) |
| Delivery total | 100 | 309 us | 829 us | 1,416 us | harness (100/100 delivered, 0 drops) |
| GPU Media upload | 12 | 58,000 us | 89,000 us | 186,000 us | packaged `NODE_TIMING` |
| GPU execute (full pipeline) | 16 | 71,000 us | 138,000 us | 266,000 us | packaged `PIPELINE_TIMING` |
| Decoder prime (reposition) | 12 | ~330,000 us | ~1,000,000 us | 2,504,141 us | packaged `prime_us` |
| Live tick interval | 35 | 302 ms | 1,414 ms | 3,525 ms | packaged `[TICK]` (target 40 ms) |

**Interpretation:** cold 4K acquisition/seek is 0.74-2.5 s (1000x warm); live playback had `hits=0` over 202 ticks and 13 restarts; compositor/transport/readback are NOT bottlenecks. Unmeasured: interactive request-to-presentation age, per-operation GUI p50/p95, resource-telemetry export for this workload, NVDEC-vs-software 4K A/B. See `PREVIEW_DIAGNOSIS_FINAL_REPORT.md`.

## 2026-11-19 — Phase 2 still-raster before/after (deterministic, release-relevant)

Measured by the pure raster policy plus `raster_size` under the new test `still_raster_scale_uses_contained_delivered_geometry` (no GUI required; geometry is deterministic). 4K canvas 3840x2160, delivered 725x408, RGBA.

| Policy | Raster | RGBA bytes | Source |
|---|---|---:|---|
| Before (cover `max()` + MIN_RASTER_SCALE=0.4 floor) | 3840x2160 | 33,177,600 | E8 baseline measurement; old `state/core.rs:873-876` |
| After (contain `min()`, Delivered) | 725x408 | 1,183,200 | new test assertion |

Reduction: 28x fewer raster bytes for the same delivered geometry. This is a deterministic geometry result, not a presentation-timing claim. Physical import/presentation timing and GPU upload before/after remain **NOT MEASURED** (packaged GUI acceptance excluded by directive); the contributing GPU Media upload (58 ms p50) was measured on the old raster path and is expected to fall with the smaller upload but is not claimed as measured here.

## 2026-11-19 — Live decoder window coverage: before/after (release harness)

| Workload | Hits/misses | Hit rate | Restarts | First frame | Coverage |
|---|---|---:|---:|---:|---|
| Before, 3840px uncapped edge | 0 / 150 | 0.0% | 1 | never (6 s) | n=0 |
| After, 3840 requested -> 1920 live cap | 104 / 150 | 69.3% | 1 | 1.77 s | 235 ms p50 |
| Warm-up only (post first frame) | 105 / 105 | 100% | 0 new | — | 240 ms |

Harness: `OCTAVIUS_AB_MEDIA=303976.mp4 OCTAVIUS_AB_DURATION_MS=6000 OCTAVIUS_AB_EDGE=3840 cargo test --manifest-path rust/export/Cargo.toml --release -p ner-decoder --test live_coverage_4k -- --ignored --nocapture`. The 45 misses are confined to the first 1.77 s cold spawn; no kill/respawn cycle occurred (restarts=1 = the single initial open). Physical presentation remains NOT MEASURED (GUI excluded).

## 2026-11-19 — 4K software vs NVDEC A/B (release, n=5 cold-start)

Identical 4K source (303976.mp4), 1920px edge, same seek positions/frame count/cold-warm conditions. Hardware opt-in via `OCTAVIUS_PREVIEW_HWACCEL=cuda`. `ab_4k_live_path` (40 frames) and `live_coverage_4k` (n=5 first-frame) run sequentially.

| Metric | Software | CUDA | Verdict |
|---|---:|---:|---|
| Cold first-frame p50 (n=5) | 1,161,532 us | 1,044,405 us | CUDA ~10% faster |
| Cold first-frame p95 (n=5) | 1,333,036 us | 1,121,839 us | CUDA ~16% faster |
| Warm decode p50 (n=40) | 2,241 us | 2,441 us | CUDA slightly slower |
| Cold decode p95 (n=40) | 1,677,279 us | 1,690,732 us | no reliable difference |
| Composite p50 (n=40) | 46,413 us | 47,221 us | neutral |
| Frames delivered | 40/40 | 40/40 | neutral |

**Decision:** no default policy change. The cold-start benefit is modest (~10–16%), warm decode is neutral-to-slightly-worse, and the live path requires an HW→CPU download that the source documents can dominate the pipeline. Root-cause repair (1920 cap + forward coverage) already removed the 0-hit failure, so NVDEC is not needed to Fix the confirmed defect. Software stays default; `OCTAVIUS_PREVIEW_HWACCEL=cuda` remains an opt-in. CPU/GPU video-decode utilisation and process count were NOT MEASURED (external counter unavailable, GUI excluded); fallback frequency under stress NOT MEASURED.

## 2026-11-19 — Sustained 4K live-decoder stability verification (62 s, release)

Harness: `rust/export/crates/decoder/tests/live_coverage_4k_sustain.rs`, `OCTAVIUS_AB_MEDIA=303976.mp4 OCTAVIUS_AB_EDGE=1920 OCTAVIUS_PREVIEW_PERF=1`, `cargo test --manifest-path rust/export/Cargo.toml --release -p ner-decoder --test live_coverage_4k_sustain -- --ignored --nocapture`. Wall 62.01 s. Phases: monotonic 0→43.8 s; loop/EOF wrap; backward seek 40 s→5 s; 4 forward seeks (25/43/3/40 s, crossing the 480-frame boundary); pause 2 s + resume; pad to 62 s.

| Metric | Value |
|---|---|
| Total ticks / hits / misses | 1451 / 1157 / 294 (79.7% overall) |
| Phase 1 monotonic (0→43.8 s) | 1095 ticks / 1040 hits / 55 misses (95.0%; 46 of 55 are cold-start) |
| Miss reasons | buffer-empty 235, stream-not-covering 12 (all others 0) |
| Decoder restarts / live windows / deferrals / recycled | 9 / 1 / 0 / 0 |
| Spawn events | 8 over 62 s including seeks (no feedback loop) |
| Cold first frame | 1,845,140 us; cold misses 46 |
| Warm peek cost | p50 12 us, p95 76 us, max 4,858 us |
| Tick interval | p50 40,074 us, p95 43,025 us, max 101,382 us |
| Buffer coverage | p50 240 ms, p95 280 ms, max 280 ms |
| PTS errors (\|pts−target\|>0.5 frame) | **0**; max returned PTS 43,480 ms < 43,800 ms source |
| Backward-seek phase hits | 113 (no stale frame served) |
| External process/memory samples | ffmpeg=1 throughout (0 only after exit); test WS 68.9–69.0 MB stable |

Cold acquisition is measured separately from steady state: after the 1.85 s cold window, monotonic playback was 1040/1049 (99.1%). The 9 restarts are attributable to the explicit seeks/loop wrap, not a monotonic feedback loop (live_windows stayed 1, deferrals/recycled 0).

## 2026-11-19 — Final benchmark reconciliation (61 s run at b2ac49210)

No benchmark was rerun. Reconciliation is derived from the saved output (`sustain2.out`) and the source counters; the repair (`a2c8780b6`) is unchanged.

### Miss accounting: 294 total = 247 ring-observed + 47 ring-evicted (NOT a new category)

Two DIFFERENT accounting sources were compared in the earlier entry:
- `TOTAL misses=294` is the harness's own lifetime `Stats.misses`, incremented on every `try_get_frame_for` returning `None`. It equals the provider's lifetime `StreamDiagnostics.try_misses=294` — authoritative.
- `miss reasons {buffer-empty:235, stream-not-covering:12} = 247` is derived from `perf().decode_samples()`, a BOUNDED overwrite-oldest ring of `DECODE_RING_CAPACITY=1024`. It also receives `prime` samples from the warmer (4 per 25 ms tick) and `spawn` samples. It is a rolling last-1024-sample view, NOT a lifetime ledger.
- The 47 difference (294-247) = peek-miss samples evicted from that ring before the snapshot. CONFIRMED mechanism: ring truncation, not an unclassified miss reason. No new category is invented.
- INFERRED (not directly measured): the evicted 47 are almost certainly the cold-start misses, since the harness recorded `cold_misses=46` before the first usable frame and the earliest samples are evicted first (46 vs 47).
- NOT MEASURED: exact per-reason split of those 47. The lifetime per-reason counters `DecodeCounters.miss_buffer_empty / miss_not_covering / miss_dead_tail` were not printed by the harness. Recorded as unresolved rather than assumed.

### Restart/spawn terminology: 9 total stream OPENs = 1 initial + 8 respawns

- `StreamDiagnostics.restarts` (the printed `restarts=9`) is `StreamingVideoProvider.stream_restarts()`, i.e. the provider's `restarts` AtomicU64. Source comment (process.rs): "counts every spawn, including the first." So 9 = TOTAL STREAM OPENS, not 9 respawns.
- Per v13 Phase 1, `perf().decoder_opened()` is called on every open; `perf().decoder_restarted()` only when `prior_restarts>0`. Therefore the 9 opens = 1 `Initial` + 8 `Respawn`. The global `decoder_restarts` counter would read 8; `open_initial=1` and the respawn-cause counters sum to 8.
- `spawn events=8` is the count of `event_kind=="spawn"` samples in the same bounded ring. The FIRST spawn's sample (at t≈0) was evicted, so 8 retained samples are the 8 respawns. The two numbers (9 opens, 8 spawn samples) are NOT expected to match: one is a lifetime counter, the other a truncated ring view.

Corrected statement: "9 total stream opens (1 initial + 8 respawns over 62 s including explicit seeks); 8 spawn samples retained in the bounded ring." The earlier wording "9 restarts vs 8 spawn events" used imprecise terminology; this entry supersedes it without altering historical numbers.

## 2026-11-19 — Phase 4 cancellation/reaping evidence (no GUI)

The six-invariant suite provides deterministic lifecycle evidence (no multi-second wall waits required):
- **Single-flight:** `peak_active == 1` under A→B→C supersession and under a flood of up to 24 queued requests; `peak_pending <= STILL_QUEUE_CAPACITY(8)`.
- **Cancellation timestamps:** for a cancelled private decode, `cancel_requested_us`, `cancel_observed_us`, `child_terminated_us`, `child_reaped_us`, `worker_released_us` all non-zero and ordered; `cancel_to_worker_release_us < CANCEL_TO_RELEASE_BOUND(3 s)`.
- **Reaping/quarantine:** a child that ignores termination past the (test-shortened) bound yields `Quarantined`, `worker_quarantined_us > 0`, `StillAcquisitionUnavailable` on `recover()` while the old worker is unfinished, and a fresh worker only after confirmed finish.
- **Real ffmpeg child:** direct `run_ffmpeg_bounded` cancel records all three timeline stamps in 0.20 s.
- **Priority:** `parked_for_live > 0` while the live-underrun gate is active; still resumes on release.

No release A/B of Phase 4 against the old blocking path was run (packaged GUI excluded); timing claims are limited to the deterministic harness. Perf artifact now carries `still_cancel_to_release_us`, `still_child_reaped_us`, `still_delivered`, `still_quarantined` (schema 3).
