# 05 — Benchmark

## 1. Why a new benchmark was needed

The repository's existing benchmark suite (`docs/70_ULTIMATE_STRESS_TEST/06_BENCHMARK/`) measures **UI** work — e.g. `W7_captions_render.md` measures rendering 900 subtitle cues in the editor (p95 4.2 ms at 900 cues). It does **not** measure the two native engines. No criterion benchmarks exist for either crate.

So two small, reproducible harnesses were added:

| Harness | File | Measures |
|---|---|---|
| Caption pipeline | `rust/engine/crates/octavius-captions/examples/text_pipeline_bench.rs` | `run_pipeline` end-to-end on a synthetic WAV with a supplied transcript |
| Clipping analysis | `rust/engine/crates/octavius-clipping/examples/analysis_bench.rs` | `pipeline::run` analysis + ranking on synthetic timed sentences |

Both are **additive example files**; no production code was changed.

---

## 2. Method (follows the repository's own `06_BENCHMARK/METHOD.md`)

- **Build:** debug first, then release; rows kept separate.
- **Warmup:** 3 iterations before measuring (recorded).
- **Repetitions:** n = 7 per workload (≥5 required; ≥20 recommended for caption/effect/seek UI work, which this is not).
- **Distribution:** raw arrays sorted; report min, p50, p95, p99, max, mean — mean alone is never used.
- **Isolation:** each workload runs in its own process invocation; no import/render phases attributed to analysis.
- **Clock:** `std::time::Instant`, wall-clock for a synchronous pure-computation stage (no animation/tracing instrumentation involved).
- **Environment recorded on the same line:** see below.
- **Determinism:** synthetic sine-wave audio and synthetic transcripts; no random input, no model, no network.

### Environment (same for every row)
Intel i5-10300H @ 2.50 GHz, 4 cores / 8 logical processors, 7.84 GB RAM, Windows 11, **Defender real-time protection ON** (no exclusion), ffmpeg 8.1.2 present, rustc/cargo 1.97.1.

### Reproduction commands
```
cargo run --manifest-path rust/engine/Cargo.toml -p octavius-captions --example text_pipeline_bench
cargo run --manifest-path rust/engine/Cargo.toml -p octavius-clipping --example analysis_bench
cargo run --release --manifest-path rust/engine/Cargo.toml -p octavius-captions --example text_pipeline_bench
cargo run --release --manifest-path rust/engine/Cargo.toml -p octavius-clipping --example analysis_bench
```

---

## 3. Raw results

### 3.1 Caption pipeline — debug profile

| Workload | segments | n | warmup | min ms | p50 ms | p95 ms | p99 ms | max ms | mean ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `captions_30s_audio` | 1 | 7 | 3 | 369.810 | 378.780 | 451.503 | 451.503 | 451.503 | 396.598 |
| `captions_120s_audio` | 1 | 7 | 3 | 1451.453 | 1503.266 | 1674.383 | 1674.383 | 1674.383 | 1532.402 |

### 3.2 Caption pipeline — release profile

| Workload | segments | n | warmup | min ms | p50 ms | p95 ms | p99 ms | max ms | mean ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `captions_30s_audio` | 1 | 7 | 3 | 18.044 | 22.418 | 27.212 | 27.212 | 27.212 | 22.494 |
| `captions_120s_audio` | 1 | 7 | 3 | 73.103 | 81.225 | 98.107 | 98.107 | 98.107 | 82.658 |

`segments = 1` is expected: all supplied transcript lines are identical, so the merge stage's case-insensitive overlap dedup collapses them. The benchmark measures the pipeline, not transcript variety.

### 3.3 Clipping analysis — debug profile

| Workload | candidates | n | warmup | min ms | p50 ms | p95 ms | p99 ms | max ms | mean ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `clipping_4_sentences_50s` | 2 | 7 | 3 | 0.864 | 0.901 | 0.997 | 0.997 | 0.997 | 0.911 |
| `clipping_48_sentences_600s` | 20 | 7 | 3 | 8.396 | 9.282 | 10.950 | 10.950 | 10.950 | 9.560 |

### 3.4 Clipping analysis — release profile

| Workload | candidates | n | warmup | min ms | p50 ms | p95 ms | p99 ms | max ms | mean ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `clipping_4_sentences_50s` | 2 | 7 | 3 | 0.195 | 0.302 | 0.321 | 0.321 | 0.321 | 0.277 |
| `clipping_48_sentences_600s` | 20 | 7 | 3 | 2.082 | 2.391 | 3.088 | 3.088 | 3.088 | 2.420 |

### 3.5 Other measured numbers (different method — do not merge)

| Item | Result | Source |
|---|---|---|
| Real ffmpeg 3-range concat render of a 5 s synthetic video | **2.87 s** for the one test, including ffprobe verification | `render_ffmpeg.rs` test run |
| Editor rendering 900 subtitle cues | p50 1.8 ms, p95 4.2 ms, mean 2.3 ms (debug, 900 cues) | existing `W7_captions_render.md` |

---

## 4. Interpretation

1. **Clipping analysis is cheap.** Even 48 sentences / 600 s of source takes ~2.4 ms p50 in release and produces the full 20-candidate set. The pipeline is not the bottleneck.
2. **Caption analysis scales roughly with audio duration.** 30 s → 120 s (4×) costs ~22 ms → ~81 ms p50 in release (~3.6×), dominated by per-chunk FFT quality estimation and text processing. In debug it is ~16× slower — never ship a debug build for this work.
3. **Debug vs release matters hugely** (caption 30 s: 378.8 ms → 22.4 ms p50, ~17×). The editor's native shell is normally release-built; debug numbers are diagnostic only.
4. **The real cost is elsewhere.** These numbers exclude:
   - Whisper.cpp transcription (CPU-bound, depends on model size; Quality ~1.08 GB vs Lite ~190 MB);
   - ffmpeg audio extraction and rendering of up to 20 MP4s (the render leg alone was ~2.87 s for **one** 3-range clip in debug);
   - model download (network, up to ~1 GB), which is one-time and user-triggered;
   - React rendering of the results gallery.
   A realistic 20-clip job will be dominated by 1 × ASR + 20 × ffmpeg renders, not by the ~2.4 ms analysis.
5. **Up-front rendering is the obvious optimisation target.** All ≤20 candidates are rendered before the user selects any (`render.rs:111-132`, `IMPLEMENTATION_REPORT.md:31`). Preview proxies or rendering only selected candidates could cut that cost substantially — but it changes the product behaviour (the results dialog currently shows real playable MP4s), so it needs an explicit decision.

---

## 5. Caveats

- n = 7 is a small sample; p95/p99 here are effectively "max of 7", not stable tail estimates. Treat them as sanity bounds, not SLA numbers.
- Synthetic inputs do not represent messy real transcripts (long words, repeated filler, code-switching, very long single sentences). Real data may change candidate counts and therefore ranking cost.
- The benchmark does not exercise the Tauri shell, the React UI, or a packaged build.
- Defender was active and no exclusion was used, matching the repository's prior benchmark context. Numbers on a different machine are not comparable without recording the same fields.
- No budget/threshold exists for these new workloads. Do not compare them to `specs/canonical-text-schema/perf-budgets.json` (text evaluator only) or the UI budgets in `docs/70_ULTIMATE_STRESS_TEST/06_BENCHMARK/BUDGETS.md`.
