# EO03-TEPA-A — Export Runtime Performance Baseline & Telemetry Report (Parts A–C)

> **Status:** Complete — closed 2026-12-18 (measurement & diagnostic telemetry only; zero optimization or architecture changes). Provenance, corrections and closeout verification: `EO03_TEPA_A_CLOSEOUT_ADDENDUM.md`.
> **Repository state at measurement:** `rename/catalogue-rebrand` (`6e531fa13` + working-tree changes; Part B telemetry edits were committed after the runs as `22620416a`). Closeout tree: `production-readiness` @ `06ff08093`.
> **Evidence roots:**
> - Smoke (`640×360`, 60f): `docs/architecture-replacement-audit/execution-03/tepa-a/smoke-640x360/run.log`
> - Original Baseline (`720p`, 120f, 3 runs): `docs/architecture-replacement-audit/execution-03/tepa-a/baseline-720p/run.log`
> - Controlled Variance (`720p`, 120f, 1 run; host free RAM / settle not recorded in the log): `docs/architecture-replacement-audit/execution-03/tepa-a/variance-720p/run.log`
> - Part C Telemetry (`720p`, 120f, 1 run; host free RAM / settle not recorded in the log): `docs/architecture-replacement-audit/execution-03/tepa-a/part-c-720p/run.log`
>
> **Run-count caveat:** the variance and Part C batches are single runs (n=1). Their values describe one run on this host, not a mean or a guarantee.

---

## 1. Part B Changed Files (Uncommitted, Telemetry-Only)

1. `rust/export/crates/renderer/src/types.rs` — added `pub graph_build_us: u64` to `RasterStageTimings`.
2. `rust/export/crates/renderer/src/pipeline.rs` — populated `gpu_timings.graph_build_us = graph_build_us` while preserving `other_us = nodes.other_us.saturating_add(graph_build_us)`.
3. `rust/export/crates/runtime/src/pipeline.rs` — recorded existing `raster.media_fetch_only`, `raster.media_alloc`, `raster.media_upload`, `raster.graph_build`, `raster.other_nodes`, and added non-overlapping top-level timers for `preflight`, `pipeline_init`, `build_provider_map`, and `begin_stream`.

**Verification:**
- `cargo test --manifest-path rust/export/Cargo.toml -p ner-runtime --lib profile::tests` → **4 passed; 0 failed** (`0.00s`).
- `cargo run --release --manifest-path rust/export/Cargo.toml -p ner-runtime --example export_profile` (`1280×720`, `120` frames, `OCTAVIUS_PROFILE_SETTLE_MS=2000`) → exit `0`, valid `out-0.mp4` (`5,515,886 bytes`, `h264 1280×720 30/1` + `aac`).

---

## 2. Cross-Run Comparison (`1280×720`, 120 Frames, 4.0 s Media)

| Stage / Metric | Baseline Run 0 | Baseline Run 1 | Baseline Run 2 | Variance run (n=1) | **Part C Instrumented** |
|---|---:|---:|---:|---:|---:|
| **`pipeline_total` (ms)** | 9,290.1 | 8,028.0 | 14,474.1 | 7,200.2 | **5,685.5** (`1.42×` RT) |
| **`render_eval` (ms)** | 5,265.4 | 5,300.7 | 10,400.2 | 3,503.6 | **3,280.2** (`27.33 ms/f`) |
| ↳ `raster.media_fetch` (ms) | 1,962.8 | 1,935.2 | 4,672.0 | 1,467.6 | **1,371.2** (`11.43 ms/f`) |
| ↳ `raster.other_and_graph` (ms) | 1,566.4 | 1,597.1 | 3,206.6 | 1,111.8 | **981.7** (`8.18 ms/f`) |
| ↳ `raster.readback` (ms) | 923.8 | 905.6 | 1,343.8 | 461.6 | **515.4** (`4.29 ms/f`) |
| ↳ `raster.composite` (ms) | 787.9 | 840.5 | 1,139.9 | 438.4 | **397.5** (`3.31 ms/f`) |
| **`ffprobe_validate` (ms)** | 829.4 | 1,197.1 | 1,841.4 | 516.3 | **568.3** |
| **`frame_encode_write` (ms)** | 253.0 | 306.1 | 554.7 | 183.4 | **158.6** (`1.32 ms/f`) |
| **`audio_mix` (ms)** | 347.7 | 160.6 | 242.5 | 146.2 | **209.1** |
| **`mux_and_encode` (ms)** | 71.1 | 41.7 | 68.8 | 47.9 | **41.4** |
| **`graph_eval` (ms)** | 8.8 | 9.0 | 21.6 | 11.9 | **4.7** |
| **`atomic_promotion` (ms)** | 0.7 | 7.8 | 0.8 | 1.0 | **0.7** |
| **Peak Working Set (MB)** | 226.1 | 273.4 | 299.5 | 234.9 | **248.4** |

---

## 3. Part C Diagnostic Breakdown (Resolving All 3 Open Questions)

### 3.1 Inside `raster.media_fetch` (`1,371.2 ms` = `11.43 ms/frame`)
| Sub-stage | Total (ms) | Avg (ms/f) | Share of `media_fetch` | What It Measures |
|---|---:|---:|---:|---|
| **`raster.media_fetch_only`** | **1,041.2** | 8.68 | **75.9%** | `StreamingVideoProvider::get_frame` (FFmpeg decode + pipe read + RGBA8 copy) |
| **`raster.media_upload`** | **211.7** | 1.76 | **15.4%** | CPU→GPU `wgpu::Queue::write_texture` |
| **`raster.media_alloc`** | **13.6** | 0.11 | **1.0%** | GPU texture allocation / pool pop |
| *Media-node wrapper/sync* | *104.7* | *0.87* | *7.6%* | Remainder inside `RenderNode::Media` |

**Confirmed:** Decode/pipe retrieval (`media_fetch_only`) dominates `media_fetch` (`5×` larger than GPU upload, `76×` larger than texture allocation).

### 3.2 Inside `raster.other_and_graph` (`981.7 ms` = `8.18 ms/frame`)
| Sub-stage | Total (ms) | Avg (ms/f) | Share of `other_and_graph` | What It Measures |
|---|---:|---:|---:|---|
| **`raster.other_nodes`** | **978.8** | 8.16 | **99.7%** | `Transform` / `Copy` / `Output` GPU node execution |
| **`raster.graph_build`** | **2.9** | 0.02 | **0.3%** | `RenderGraphBuilder` construction |

**Confirmed:** `RenderGraphBuilder` overhead is negligible (`2.9 ms`); `99.7%` of `other_and_graph` is GPU node execution (`Transform`/`Output`/`Copy`).

### 3.3 Startup / Init Breakdown & `pipeline_total` Reconciliation
| Top-Level Stage | Part C (ms) | Share of `pipeline_total` |
|---|---:|---:|
| `render_eval` | 3,280.2 | 57.7% |
| **`pipeline_init`** (`RenderPipeline::with_backend`) | **1,005.6** | **17.7%** |
| `ffprobe_validate` | 568.3 | 10.0% |
| `audio_mix` | 209.1 | 3.7% |
| `frame_encode_write` | 158.6 | 2.8% |
| **`build_provider_map`** (`AssetStore::open_provider`) | **129.3** | **2.3%** |
| `mux_and_encode` | 41.4 | 0.7% |
| **`begin_stream`** (FFmpeg encoder spawn) | **6.2** | **0.1%** |
| `graph_eval` | 4.7 | 0.1% |
| `atomic_promotion` | 0.7 | <0.1% |
| **`preflight`** | **0.1** | <0.1% |
| **Sum of instrumented top-level stages** | **5,404.2** | **95.1%** |
| *Remaining uninstrumented gap* | *281.3* | *4.9%* |
| **`pipeline_total`** | **5,685.5** | **100.0%** |

---

## 4. Confirmed Findings vs. Unresolved Hypotheses & Next Decision

### Confirmed Findings
1. **Decode/pipe (`media_fetch_only`, `1,041.2 ms`)** is the #1 per-frame runtime cost, followed by **non-composite GPU node execution (`other_nodes`, `978.8 ms`)**, **GPU→CPU readback (`readback`, `515.4 ms`, `421.9 MiB`)**, and **compositing (`composite`, `397.5 ms`)**.
2. **Cold `SharedGpuDevice` init (`pipeline_init`, `1,005.6 ms`) + `ffprobe_validate` (`568.3 ms`)** account for `~1.57 s` of fixed per-job cost (`27.7%` of a 4-second export).
3. **`preflight` (`0.1 ms`), `graph_eval` (`4.7 ms`), `raster.graph_build` (`2.9 ms`), `raster.media_alloc` (`13.6 ms`), and `begin_stream` (`6.2 ms`)** are **not** bottlenecks.
4. **Instrumentation cost is not established by these timings** *(corrected 2026-12-18)*: Part C is a single run and the baseline spread is 8.0–14.5 s, so the fact that Part C ran faster cannot bound instrumentation overhead. What the evidence does establish is **output neutrality**: every exported file across baseline, variance, Part C, EO07 and EO10 is byte-identical (`658addaba89cc57777225e6980911764dfc3c8877dc589102b53fce4fa72b44f`). See `EO03_TEPA_A_CLOSEOUT_ADDENDUM.md` §2–§3.

### Unresolved Hypotheses (Outside TEPA-A Scope)
- Whether GStreamer export decode (`TQ-01`) or persistent libav (`TQ-02`) beats `StreamingVideoProvider` on `media_fetch_only` (`1,041.2 ms`).
- Which specific node inside `raster.other_nodes` (`Transform` vs `Output` vs `wgpu` queue sync) accounts for the `978.8 ms`.

### Recommended Next Engineering Decision
1. **Close EO03-TEPA-A** with this evidence package.
2. Under **EO07 / EO10**, run an A/B decode comparison (`TQ-01` GStreamer vs `TQ-02` libav vs `StreamingVideoProvider`) targeting `media_fetch_only` (`1,041 ms`), and inspect `Transform`/`Output` node cost inside `raster.other_nodes` (`979 ms`).
