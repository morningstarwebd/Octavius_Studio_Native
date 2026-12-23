# Performance Root-Cause Register

Consolidated issue register following the Section 16 root-cause format.

---

## Finding ID: PERF-001

**Title:** Exports above 1080p fail post-mux validation because `decode_check_frame` uses the 1080p-capped preview decoder  
**Severity:** P0  
**Evidence:** SOURCE-CONFIRMED + TEST-CONFIRMED (`OFS-D-003`)

- **A. Symptom:** Every export above 1920×1080 (e.g., 1440p, 4K) runs to completion and then fails with `export validation failed: decoded 8294400 bytes, expected ...`, deleting the temp output.
- **B. Reproduction:** Run `export_profile.exe` with `OCTAVIUS_PROFILE_W=2560 OCTAVIUS_PROFILE_H=1440` (recorded in `OFS-D-003`).
- **C. Measurements:** 1440p fails after 5,502 ms (`8294400 != 14745600`); 4K fails after 7,330 ms (`8294400 != 33177600`).
- **D. Causal chain:** `run_export_job` encodes valid 1440p/4K MP4 -> `validate_export_output` verifies container probe dims match -> `decode_check_frame` opens MP4 via `AssetStore::get_provider` -> `StreamingVideoProvider` applies `preview_decode_config()` (`max_edge: 1920`) -> `get_frame` scales output to 1920×1080 (8,294,400 B) -> length check against probed 2560×1440×4 fails.
- **E. Constraint reached:** `PreviewDecodeConfig::default().max_edge = 1920` (`rust/export/crates/decoder/src/types.rs:110`).
- **F. Source-code root cause:** `rust/export/crates/runtime/src/validate.rs:367-396` (`decode_check_frame`) calls `ner_decoder::AssetStore::new(...).get_provider(&key)` without overriding decode box/edge to `(exp.width, exp.height)` or using a full-res canonical/validation decode path.
- **G. Why existing architecture does not prevent it:** `AssetStore::get_provider` assumes preview-capped decode, while `validate.rs` expects full output-resolution RGBA bytes.
- **H. Downstream impact:** 1440p and 4K exports are completely unusable.
- **I. Proposed correction:** In `decode_check_frame`, configure the validation provider with `PreviewDecodeConfig::with_output_box(exp.width, exp.height)` (or `max_edge = exp.width.max(exp.height)`).
- **J. Expected result:** 1440p and 4K exports pass `validate_export_output` and promote valid MP4s.
- **K. Validation:** Re-run `export_profile.exe` at 2560×1440 and 3840×2160 and verify `ffprobe` + exit status.
- **L. Confidence and limitations:** High confidence (source-confirmed). Pre-existing `OFS-D-003` log observed; not re-executed in this session.

---

## Finding ID: PERF-002

**Title:** `roll_edit` panics (`f64::clamp` `min > max`) on adjacent clips shorter than 2 frames  
**Severity:** P0  
**Evidence:** SOURCE-CONFIRMED + RUNTIME-CONFIRMED (`OFS-D-002`)

- **A. Symptom:** Application aborts/panics on ordinary `ROLL` after repeated `SPLIT` edits.
- **B. Reproduction:** Repeatedly `SPLIT` a clip until adjacent clips are < 66.67 ms combined (at 30 fps), then dispatch `ROLL`.
- **C. Measurements:** Panic observed in `OFS-20261223-TIMELINE-L0-05` at op 757 (`min = 5.583, max = -5.583`).
- **D. Causal chain:** `split_clip` allows clips < `sequence_min_clip_ms` -> `roll_edit` computes `min_delta = -(left_dur - min_clip)` and `max_delta = right_dur - min_clip` -> `min_delta > max_delta` -> `delta_ms.clamp(min_delta, max_delta)` panics.
- **E. Constraint reached:** `f64::clamp` precondition `min <= max`.
- **F. Source-code root cause:** `rust/engine/crates/octavius-core/src/timeline_ops.rs:738` (`roll_edit`).
- **G. Why existing architecture does not prevent it:** Reducer (`MIN_CLIP_MS = 100`) and `split_clip` (no minimum) disagree with `timeline_ops` (`sequence_min_clip_ms` = 1 frame).
- **H. Downstream impact:** Unrecoverable crash in desktop app.
- **I. Proposed correction:** Guard `if min_delta > max_delta { return Ok(0.0); }` (or return typed `Err`) before `.clamp()`.
- **J. Expected result:** Zero panics on short-clip `ROLL`.
- **K. Validation:** Unit test rolling two 25 ms clips at 30 fps.
- **L. Confidence and limitations:** 100% source- and crash-confirmed.

---

## Finding ID: PERF-003

**Title:** `MatteCache` has no byte budget, admission gate, or pressure-tier eviction  
**Severity:** P0  
**Evidence:** SOURCE-CONFIRMED

- **A. Symptom:** Unbounded RAM growth during sessions with tracked/AI masks.
- **B. Reproduction:** Populate `MatteCache` across long timelines (e.g., 377 masks in `project-4h-v3.json`) without triggering `invalidate_*`.
- **C. Measurements:** Source inspection confirms `retained_bytes` is tracked in `SubsystemMemory::MatteCache`, but `MAX_BYTES` / eviction does not exist.
- **D. Causal chain:** `MatteCache::put` inserts into `BTreeMap<i64, CacheEntry>` -> increments `retained_bytes` -> never checks `request_memory_admission` -> never evicts LRU entries -> holds all matte frames until explicit invalidation or drop.
- **E. Constraint reached:** None enforced (bypassed `DEFAULT_HARD_CEILING_BYTES`).
- **F. Source-code root cause:** `rust/export/crates/mask-intel/src/cache.rs:124-138` (`MatteCache::put`); exempted in `resource_pressure.rs:115-119`.
- **G. Why existing architecture does not prevent it:** Mechanism is absent (`MatteCache` was given accounting in Increment 2E without a budget or eviction loop).
- **H. Downstream impact:** Can exhaust host RAM on 8 GB systems during mask-heavy editing.
- **I. Proposed correction:** Add `byte_budget` + LRU order + `request_memory_admission(..., NonEssential)` + `current_pressure_tier()` scaling inside `MatteCache::put`, matching `FrameCache`/`TemporalFrameCache`.
- **J. Expected result:** `MatteCache` stays bounded under `byte_budget` and sheds 50% under `Critical`.
- **K. Validation:** Accounting & eviction unit test exceeding budget and under `Critical` tier.
- **L. Confidence and limitations:** 100% source-confirmed; runtime growth not benchmarked with live mask inference.

---

## Finding ID: PERF-004

**Title:** Export audio pre-pass decodes and resamples every clip twice (`ClipVoice::new`)  
**Severity:** P1  
**Evidence:** SOURCE-CONFIRMED

- **A. Symptom:** Export `audio_mix` stage pays 2× CPU and disk I/O for every audible clip and blocks before streaming the first audio window.
- **B. Reproduction:** Export any project with audio clips (amplified on 4-hour `project-4h-v3.json` with 768 audio clips).
- **C. Measurements:** `audio_mix` = `92.6 ms` (360p), `127.7 ms` (720p), `218.7 ms` (720p multilayer) for 2–4s synthetic clips; scales linearly with total audio duration.
- **D. Causal chain:** `render_audio_streaming` calls `ClipVoice::new` for every clip -> `ClipVoice::new` opens `DryVoice::new` and drains all samples to count `post_rate_len`, `peak_l/r`, `lufs` -> drops `DryVoice` -> opens a second `DryVoice::new` for `gen_chunk` streaming.
- **E. Constraint reached:** CPU decode/resample throughput.
- **F. Source-code root cause:** `rust/export/crates/audio/src/lib.rs:1337-1404` and `1522-1531` (`ClipVoice::new`).
- **G. Why existing architecture does not prevent it:** Pre-pass unconditionally decodes full audio even when `normalize`/`loudness-normalize` are absent and `post_rate_len` could be streamed or buffered once.
- **H. Downstream impact:** 2× audio decode latency at export start; severe pre-pass stall on 4-hour projects.
- **I. Proposed correction:** Skip peak/LUFS pre-pass when no `normalize`/`loudness-normalize` effect is present (derive `mix_len` from header/stream EOF during streaming), or retain/cache the decoded window when small.
- **J. Expected result:** ~50% reduction in export `audio_mix` CPU/I/O for normal clips.
- **K. Validation:** Compare `audio_mix` wall time before/after on `OFS-20261223-AUDIO-MIX-60S-02` and verify bit-exact WAV output.
- **L. Confidence and limitations:** 100% source-confirmed.

---

## Finding ID: PERF-005

**Title:** Non-delta edits and heterogeneous batches trigger full `Project` clones & JSON-string snapshots (~100–250× slower + 1-ULP float drift `OFS-D-001`)  
**Severity:** P1  
**Evidence:** SOURCE-CONFIRMED + MEASURED (`project_scale_bench`, `OFS-20261223-CINEMATIC-4H-01`)

- **A. Symptom:** `ADD_EFFECT`, `KEYFRAMES`, `ROLL`, `SLIP`, `SLIDE`, and mixed batches (`split+move`) stall for 56–292 ms on 2,000–2,640 clips and introduce 1-ULP `f64` drift on undo/redo.
- **B. Reproduction:** `project_scale_bench.exe --mode splitcompare --counts 2000` and `OFS-20261223-CINEMATIC-4H-01`.
- **C. Measurements:** `split -> compact delta` = `4,345 us` / `2,494 B` / `317 us` undo; `split+move -> snapshot` = `56,389 us` (13×) / `866,240 B` (347×) / `79,745 us` undo (251×). On 4h project: `ADD_EFFECT` p50 = `102.2 ms` vs `MOVE` p50 = `1.14 ms`.
- **D. Causal chain:** `Store::begin_batch` clones full `Project` -> `end_batch` clones `before` again for replay verification (`replay == self.project`) -> heterogeneous/unhandled commands fall back to `History::push(&before)` (`serde_json::to_string`) -> `History::restore` parses JSON without `float_roundtrip`.
- **E. Constraint reached:** Single-threaded CPU serialization & memory bandwidth.
- **F. Source-code root cause:** `rust/engine/crates/octavius-app/src/dispatch.rs:216-220, 448-570` and `rust/engine/crates/octavius-core/src/history.rs:663-666, 712-720`.
- **G. Why existing architecture does not prevent it:** `capture_clip_edit` / `merge_clip_edits` only cover a subset of commands and `begin_batch` eagerly clones `Project`.
- **H. Downstream impact:** UI/store stalls on effect/keyframe/roll/batch edits in long projects; exact-undo contract violation (`OFS-D-001`).
- **I. Proposed correction:** Enable `serde_json` `float_roundtrip` (or store typed `Project` clones / structural deltas for `Keyframes`, `EffectAdd/Remove/Toggle`, `Roll/Slip/Slide`) and make `begin_batch` lazy or delta-first without double-cloning `Project`.
- **J. Expected result:** 10–100× faster non-clip edits and 0 ULP undo/redo diffs.
- **K. Validation:** Re-run `project_scale_bench --mode splitcompare` and `stress_campaign` on `project-4h-v3.json`.
- **L. Confidence and limitations:** 100% source- and benchmark-confirmed.

---

## Finding ID: PERF-006

**Title:** Multi-stream software FFmpeg decode hits 4C/8T CPU & pipe cliff at 12 streams  
**Severity:** P1  
**Evidence:** SOURCE-CONFIRMED + MEASURED (`OFS-20261223-DECODE-L3-12S`)

- **A. Symptom:** Sequential decode p95 jumps 25× (`142 ms` → `3,577 ms`) and seek p50 reaches `2,790 ms` (max `7,549 ms`) at 12 concurrent 720p streams.
- **B. Reproduction:** `decode_stress.rs` with 12 streams on 720p30 long-GOP (`OFS-20261223-DECODE-L3-12S`).
- **C. Measurements:** 1s/4s/8s/12s seq p95 = `18.5 / 64.0 / 142 / 3,577 ms`.
- **D. Causal chain:** `choose_source_decode_policy` forces CPU software decode (`hwaccel: None`) -> 12 `ffmpeg.exe` children × 2 threads = 24+ decoder threads + 12 `swscale` + 12 stdout pipes on 4C/8T -> OS scheduler thrashing + Windows memory compression (`1.2-1.9 GB` free).
- **E. Constraint reached:** 4C/8T CPU oversubscription and pipe/memory bandwidth (`global_live_stream_ceiling(Normal) = 16` exceeds safe 4C/8T capacity).
- **F. Source-code root cause:** `rust/export/crates/decoder/src/types.rs:514-551` (`choose_source_decode_policy`) and `rust/export/crates/decoder/src/streaming/types.rs:549-558` (`global_live_stream_ceiling`).
- **G. Why existing architecture does not prevent it:** `global_live_stream_ceiling` is hardcoded to `16` regardless of CPU core count, and `ffmpeg.exe` child stdout transport prevents zero-copy HW decode.
- **H. Downstream impact:** Multi-track playback stalls and holds last-good frames when >8 streams are active.
- **I. Proposed correction:** Scale `global_live_stream_ceiling` by `MachineProfile::detect().logical_cores` (e.g., `<= 8` on 4C/8T under `Normal`) and investigate in-process `libav`/D3D11VA or GStreamer NVDEC GPU-resident surfaces for >4 streams.
- **J. Expected result:** Eliminates 12-stream cliff; bounds CPU oversubscription.
- **K. Validation:** Re-run `decode_stress.rs` at 8 and 12 streams.
- **L. Confidence and limitations:** 100% source- and stress-confirmed.

---

## Finding ID: PERF-007

**Title:** Synchronous per-frame export loop & CPU↔GPU transfers limit 720p multilayer export to 24.7 fps  
**Severity:** P1  
**Evidence:** SOURCE-CONFIRMED + MEASURED (`export_profile.exe` release)

- **A. Symptom:** 1280×720 2-layer export with 10-bit FFV1 + effects + grading averages `40.47 ms/frame` in release mode (slower than real-time).
- **B. Reproduction:** `export_profile.exe` with `OCTAVIUS_PROFILE_W=1280 H=720 MULTILAYER=1`.
- **C. Measurements:** `render_eval = 40.47 ms/f`: `media_upload` = `7.98 ms` + `readback` = `5.71 ms` (`13.69 ms` = 33.8% in CPU↔GPU copy), `composite` = `8.86 ms`, `media_fetch_only` = `5.57 ms`.
- **D. Causal chain:** `run_export_job` loops `0..total_frames` synchronously -> `RenderGraphExecutor::execute` runs `execute_to_texture` then `readback_texture` (`map_async` + `Maintain::Poll` sleep backoff) -> `handle.write_frame` -> next frame starts only after previous frame is written to FFmpeg stdin.
- **E. Constraint reached:** Synchronous CPU-GPU-Muxer serialization.
- **F. Source-code root cause:** `rust/export/crates/runtime/src/pipeline.rs:816-964` and `rust/export/crates/gpu/src/executor/passes.rs:898-1020`.
- **G. Why existing architecture does not prevent it:** `ReadbackRing` reuses buffers, but `readback_texture` blocks the producer thread until the GPU finishes before frame `N+1` can begin decoding/uploading.
- **H. Downstream impact:** 4-hour 720p/1080p export throughput is gated by serial frame latency rather than pipelined throughput.
- **I. Proposed correction:** Pipeline export with a bounded 2-frame ring (decode/upload frame `N+1` while GPU executes/reads back frame `N` and muxer encodes frame `N-1`) and reuse `SharedGpuDevice` across jobs.
- **J. Expected result:** Overlaps decode, GPU render, readback, and encode, improving export throughput by ~1.5–2×.
- **K. Validation:** Re-run `export_profile.exe` 720p multilayer and compare `pipeline_total` and `render_eval`.
- **L. Confidence and limitations:** High confidence (measured in release profile).

---

## Finding ID: PERF-008

**Title:** Live preview loop performs per-frame `O(N)` clip scan in `collect_skipped` and double-locks/clones `FrameCache`  
**Severity:** P2  
**Evidence:** SOURCE-CONFIRMED

- **A. Symptom:** Live preview tick overhead scales linearly with total project clip count even on `FrameCache` hits.
- **B. Reproduction:** Play or scrub a 2,640-clip timeline (`project-4h-v3.json`).
- **C. Measurements:** `collect_skipped` iterates all `snapshot.project.clips.values()` on every tick; `FrameCache` locks twice and clones `Vec<u8>` on hit.
- **D. Causal chain:** `render_worker_main` checks `cache.contains` (lock #1) -> calls `cached_frame_rgba` (lock #2 + full RGBA clone) -> calls `collect_skipped(s, time_ms)` -> iterates all 2,640 clips in `HashMap`.
- **E. Constraint reached:** Per-frame CPU budget (`33.3 ms` @ 30 fps).
- **F. Source-code root cause:** `apps/desktop/src-tauri/src/preview_loop/render.rs:689-759` and `apps/desktop/src-tauri/src/preview_pipeline/render.rs:602-627`.
- **G. Why existing architecture does not prevent it:** `ner-evaluation` uses `TimelineIntervalIndex`, but `collect_skipped` in the shell bypasses it and scans `snapshot.project.clips` directly.
- **H. Downstream impact:** Unnecessary per-frame CPU work and heap allocation on large projects.
- **I. Proposed correction:** Precompute unrenderable clip intervals at `RenderSnapshot` build time (or query `TimelineIntervalIndex`), and combine `FrameCache::contains` + `get` into a single lock returning `Arc<[u8]>` / shared buffer.
- **J. Expected result:** `collect_skipped` becomes `O(log N + K)` or `O(1)`; cache hit drops one mutex acquisition and one multi-MB copy.
- **K. Validation:** Profile `render_worker_main` tick overhead on `project-4h-v3.json`.
- **L. Confidence and limitations:** Source-confirmed; live Tauri desktop loop not executed in this read-only run.

---

## Finding ID: PERF-009

**Title:** `TemporalFrameCache::get()` and `DecodedAudioCache::lookup()` perform redundant full-buffer deep clones  
**Severity:** P2  
**Evidence:** SOURCE-CONFIRMED

- **A. Symptom:** Every `TemporalFrameCache` hit allocates and copies a full `VideoFrame` twice (immediately dropping one), and every `DecodedAudioCache` hit deep-clones the entire decoded audio `Vec<f32>`.
- **B. Reproduction:** Render clips with `echo` / `posterize-time` / frame-blend, or hit `DecodedAudioCache` across clips sharing an audio file.
- **C. Measurements:** Source inspection (`renderer/src/types.rs:475-477` and `audio/src/lib.rs:92`).
- **D. Causal chain:** `TemporalFrameCache::get` does `self.entries.push_back(entry.clone()); Some(entry.1)` -> clones `VideoFrame` (`Vec<u8>`) unnecessarily to rotate `VecDeque`. `DecodedAudioCache::lookup` stores `Arc<DecodedAudioData>` but returns `Some((*entry.data).clone())`.
- **E. Constraint reached:** Heap allocator & memory bandwidth.
- **F. Source-code root cause:** `rust/export/crates/renderer/src/types.rs:470-478` and `rust/export/crates/audio/src/lib.rs:86-93`.
- **G. Why existing architecture does not prevent it:** Accounting was added around `Vec<u8>` / `Arc<DecodedAudioData>` without changing return types to `Arc`.
- **H. Downstream impact:** Unnecessary multi-MB allocations and memcpy traffic on cache hits.
- **I. Proposed correction:** Store `Arc<VideoFrame>` in `TemporalFrameCache` (or rotate without cloning) and return `Arc<DecodedAudioData>` from `DecodedAudioCache::lookup()`.
- **J. Expected result:** Zero buffer copies on cache hits.
- **K. Validation:** Verify `cache_hit` allocation count drops to 0 in unit/micro-benchmarks.
- **L. Confidence and limitations:** 100% source-confirmed.

---

## Finding ID: PERF-010

**Title:** Duplicate `Project` JSON serialization on save (`commands/project.rs`) and synchronous UI `localStorage` autosave (`editor-storage.ts`)  
**Severity:** P2  
**Evidence:** SOURCE-CONFIRMED

- **A. Symptom:** Saving a 4-hour project serializes 3.25 MB of JSON twice in Rust; UI autosave blocks the main thread serializing 3.25 MB to `localStorage`.
- **B. Reproduction:** Save or auto-save `project-4h-v3.json`.
- **C. Measurements:** `project_scale_bench` shows `ser_ms = 57 ms` at 2,000 clips (debug); `project-4h-v3.json` is `3,248,252` bytes.
- **D. Causal chain:** `save_project_to_path_async` calls `save_project_to_file` then `serde_json::to_string(&project).map(|s| s.len())` (`commands/project.rs:180-183`). UI `persistProject` calls `localStorage.setItem(..., JSON.stringify(project))` (`editor-storage.ts:119`).
- **E. Constraint reached:** CPU serialization & `localStorage` 5–10 MB quota.
- **F. Source-code root cause:** `apps/desktop/src-tauri/src/commands/project.rs:182` and `apps/editor-ui/src/features/editor/layout/editor-storage.ts:119`.
- **G. Why existing architecture does not prevent it:** Save command did not stat the written file; UI autosave duplicates native persistence.
- **H. Downstream impact:** Redundant latency spikes on save and UI main-thread jank.
- **I. Proposed correction:** Read `std::fs::metadata(&path_for_io).map(|m| m.len() as usize)` in `save_project_to_path_async`; disable or offload `localStorage` full-project JSON dump when running in native Tauri shell.
- **J. Expected result:** Eliminates 50% of save serialization CPU/RAM and removes UI autosave main-thread stall.
- **K. Validation:** Measure `octavius_project_save` latency and UI frame times on `project-4h-v3.json`.
- **L. Confidence and limitations:** 100% source-confirmed.

---

## Finding ID: PERF-011

**Title:** `ner-audio` cache unit tests race on process-global `DECODED_AUDIO_CACHE` when run in parallel  
**Severity:** P3 (Test Hygiene)  
**Evidence:** TEST-CONFIRMED

- **A. Symptom:** `cargo test -p ner-audio --lib` fails 3 cache tests intermittently when run with default parallel threads, but passes 14/14 with `--test-threads=1`.
- **B. Reproduction:** `cargo test --manifest-path rust/export/Cargo.toml -p ner-audio --lib`.
- **C. Measurements:** Parallel: 141 passed, 3 failed (`PoisonError` / `1200 != 0` / `0 != 1`). Serial (`--test-threads=1`): 14/14 passed in 0.02s.
- **D. Causal chain:** Tests mutate the process-global `DECODED_AUDIO_CACHE` static concurrently without a test-level mutex.
- **E. Constraint reached:** Shared mutable static across parallel test threads.
- **F. Source-code root cause:** `rust/export/crates/audio/src/lib.rs:3460, 4809, 4842`.
- **G. Why existing architecture does not prevent it:** Production `DECODED_AUDIO_CACHE` is a `LazyLock<Mutex<...>>` singleton, and tests lacked a `#[cfg(test)]` serialization guard.
- **H. Downstream impact:** False-negative CI/local test failures.
- **I. Proposed correction:** Add a `static TEST_CACHE_LOCK: Mutex<()>` in `#[cfg(test)]` or test against local `DecodedAudioCache` instances.
- **J. Expected result:** `cargo test -p ner-audio --lib` passes 144/144 reliably in parallel.
- **K. Validation:** Run `cargo test -p ner-audio --lib` 5× consecutively.
- **L. Confidence and limitations:** 100% test-confirmed.
