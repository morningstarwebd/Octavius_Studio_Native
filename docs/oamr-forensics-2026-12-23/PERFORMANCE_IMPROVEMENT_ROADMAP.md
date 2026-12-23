# Performance Improvement Roadmap

Prioritised corrections derived strictly from proven root causes within existing OAMR components (no parallel architecture).

---

## Priority 0 — Correctness & Resource Safety

### 1. Fix >1080p Export Validation Failure (`PERF-001` / `OFS-D-003`)
- **Component:** `rust/export/crates/runtime/src/validate.rs` (`decode_check_frame`)
- **Root Cause Addressed:** `decode_check_frame` opens the exported MP4 with `AssetStore::new(...).get_provider(&key)`, which defaults to `preview_decode_config()` (`max_edge: 1920`), scaling 1440p/4K frames down to 1080p and failing the byte-length check.
- **Proposed Change:** Configure the validation provider with `PreviewDecodeConfig::with_output_box(exp.width, exp.height)` (or `max_edge = exp.width.max(exp.height)`).
- **Expected Impact:** Unblocks 1440p and 4K exports.
- **Dependencies / Risks:** None; low risk (confined to post-mux validation).
- **Acceptance Criteria:** `export_profile.exe` at `2560x1440` and `3840x2160` passes `validate_export_output` and `ffprobe` confirms matching stream dimensions.

### 2. Fix `roll_edit` Clamp Panic (`PERF-002` / `OFS-D-002`)
- **Component:** `rust/engine/crates/octavius-core/src/timeline_ops.rs` (`roll_edit`)
- **Root Cause Addressed:** `delta_ms.clamp(min_delta, max_delta)` panics when `left_dur + right_dur < 2 * min_clip`.
- **Proposed Change:** Check `if min_delta > max_delta { return Ok(0.0); }` before clamping, and align minimum clip duration across `split_clip` and `roll_edit`.
- **Expected Impact:** Eliminates application crash on short-clip roll edits.
- **Dependencies / Risks:** None.
- **Acceptance Criteria:** Unit test rolling two adjacent 25 ms clips at 30 fps returns cleanly without panic.

### 3. Add Byte Budget & Pressure Eviction to `MatteCache` (`PERF-003`)
- **Component:** `rust/export/crates/mask-intel/src/cache.rs` (`MatteCache`)
- **Root Cause Addressed:** `MatteCache::put` tracks `retained_bytes` but has no byte budget, no `request_memory_admission`, and no LRU/pressure eviction.
- **Proposed Change:** Add `byte_budget`, LRU queue, `request_memory_admission("matte_cache_insert", ..., NonEssential)`, and `current_pressure_tier()` halving under `Critical` inside `MatteCache::put()`.
- **Expected Impact:** Prevents unbounded RAM growth during mask-heavy 4-hour editing on 8 GB hosts.
- **Dependencies / Risks:** None.
- **Acceptance Criteria:** Unit tests confirm `MatteCache` stays within `byte_budget` and evicts 50% under `Critical` pressure.

---

## Priority 1 — Major Performance Bottlenecks

### 4. Eliminate Duplicate Audio Decoding in Export Pre-Pass (`PERF-004`)
- **Component:** `rust/export/crates/audio/src/lib.rs` (`ClipVoice::new`, `render_audio_streaming`)
- **Root Cause Addressed:** `ClipVoice::new` decodes and resamples 100% of every audible clip in a pre-pass solely for length/peak/LUFS, then opens a second `DryVoice` to decode it all again.
- **Proposed Change:** Skip the full-sample pre-pass when no `normalize`/`loudness-normalize` effect is active (derive `mix_len` from trim/container duration and EOF during streaming).
- **Expected Impact:** ~50% reduction in export audio decode CPU and disk I/O.
- **Dependencies / Risks:** Must preserve exact `mix_len` and `AudioClipFailure` semantics when a clip ends early or has no audio stream.
- **Acceptance Criteria:** `audio_mix` time drops ~40–50% on `OFS-20261223-AUDIO-MIX-60S-02` with bit-identical `.wav` output.

### 5. Eliminate Full-Project JSON Snapshots & `OFS-D-001` Float Drift (`PERF-005`)
- **Component:** `rust/engine/crates/octavius-core/src/history.rs`, `octavius-app/src/dispatch.rs`
- **Root Cause Addressed:** Unhandled commands and heterogeneous batches clone `Project` up to 2× and serialize ~3.25 MB JSON strings (without `float_roundtrip`).
- **Proposed Change:** (a) Enable `serde_json` `float_roundtrip` feature (eliminating `OFS-D-001`), (b) add `ClipEdit` / structural delta inverses for `ApplyEffect`, `RemoveEffect`, `ToggleEffect`, `SetKeyframeTrack`, `RollClip`, `SlipClip`, `SlideClip`, and (c) avoid eager `batch_before = project.clone()` when all commands in a batch are delta-captured.
- **Expected Impact:** 10–100× faster non-clip edits on 4-hour projects (`~100 ms -> ~1 ms`) and 0 ULP undo/redo drift.
- **Dependencies / Risks:** Undo/redo parity tests must verify exact `Project` equality.
- **Acceptance Criteria:** `stress_campaign` on `project-4h-v3.json` reports 0 `OFS-D-001` diffs and `< 5 ms` p50 across all edit types.

### 6. Pipeline Export Frame Loop & Reuse `SharedGpuDevice` (`PERF-007`)
- **Component:** `rust/export/crates/runtime/src/pipeline.rs`, `ner-gpu/src/executor/passes.rs`
- **Root Cause Addressed:** Export executes decode, GPU render, synchronous readback, and muxer write sequentially per frame, and creates a new `wgpu` device per job (`649–1,535 ms`).
- **Proposed Change:** Overlap frame `N+1` decode/upload with frame `N` GPU execution/readback and frame `N-1` muxer write (bounded 2-frame ring), and accept an optional `SharedGpuDevice` in `PipelineInput`. Fix `POLL_BACKOFF` modulo wrap at attempt 32 in `readback_texture`.
- **Expected Impact:** 1.5–2× higher 720p/1080p export throughput; eliminates ~0.7–1.5 s cold GPU init per job.
- **Dependencies / Risks:** Requires careful cancellation/backpressure handling on the 2-frame ring.
- **Acceptance Criteria:** 720p multilayer `export_profile.exe` achieves `< 28 ms/frame` (`> 35 fps`) and eliminates `pipeline_init` on warm runs.

### 7. Adapt `global_live_stream_ceiling` to CPU Cores (`PERF-006`)
- **Component:** `rust/export/crates/decoder/src/streaming/types.rs` (`global_live_stream_ceiling`)
- **Root Cause Addressed:** Hardcoded ceiling of 16 concurrent `ffmpeg.exe` processes oversubscribes 4C/8T CPUs at 12 streams (`seq p95 = 3,577 ms`).
- **Proposed Change:** Scale `global_live_stream_ceiling` using `MachineProfile::detect().logical_cores` (cap at `cores` / `8` on 4C/8T under `Normal`) and investigate zero-copy GPU decode surfaces for >4 streams.
- **Expected Impact:** Prevents the 12-stream CPU/paging cliff on 4C/8T hosts.
- **Dependencies / Risks:** Streams above the ceiling defer cleanly via `CAPACITY_EXHAUSTED` (already handled).
- **Acceptance Criteria:** `decode_stress.rs` at 12 streams on 4C/8T maintains bounded `seq p95` without thrashing.

---

## Priority 2 — Inefficiencies & Hot-Path Overhead

### 8. Replace `collect_skipped` `O(N)` Scan & Double `FrameCache` Lock (`PERF-008`)
- **Component:** `apps/desktop/src-tauri/src/preview_pipeline/render.rs`, `preview_loop/render.rs`
- **Root Cause Addressed:** `collect_skipped` scans all 2,640 clips on every frame; `FrameCache` locks twice and clones `Vec<u8>` on hit.
- **Proposed Change:** Precompute unrenderable clip intervals per `RenderSnapshot` and merge `contains` + `get` into one lock returning shared `Arc<[u8]>`.
- **Expected Impact:** `O(1)`/`O(log N)` per-frame skip check; removes redundant multi-MB copy per cache hit.
- **Acceptance Criteria:** Preview tick overhead stays `< 0.5 ms` on `project-4h-v3.json` cache hits.

### 9. Eliminate Deep Clones in `TemporalFrameCache::get` & `DecodedAudioCache::lookup` (`PERF-009`)
- **Component:** `rust/export/crates/renderer/src/types.rs`, `rust/export/crates/audio/src/lib.rs`
- **Root Cause Addressed:** `TemporalFrameCache::get` clones `VideoFrame` twice; `DecodedAudioCache::lookup` clones `Arc<DecodedAudioData>`.
- **Proposed Change:** Store `Arc<VideoFrame>` in `TemporalFrameCache` (rotate `VecDeque` without cloning payload) and return `Arc<DecodedAudioData>` from `DecodedAudioCache::lookup`.
- **Expected Impact:** Zero payload heap copies on temporal and audio cache hits.
- **Acceptance Criteria:** Unit benchmarks confirm zero `Vec` allocations on cache hits.

### 10. Remove Redundant Save Serialization & Native `localStorage` Dump (`PERF-010`)
- **Component:** `apps/desktop/src-tauri/src/commands/project.rs`, `apps/editor-ui/src/features/editor/layout/editor-storage.ts`
- **Root Cause Addressed:** `save_project_to_path_async` serializes `Project` twice; UI `persistProject` writes 3.25 MB JSON to `localStorage` synchronously.
- **Proposed Change:** Use `std::fs::metadata(&path_for_io).map(|m| m.len() as usize)` in Rust save; skip `localStorage` full-project serialization in native desktop mode.
- **Expected Impact:** 50% faster save; eliminates UI autosave jank on 4-hour projects.
- **Acceptance Criteria:** `octavius_project_save` performs 1 serialization; UI thread shows 0 `localStorage.setItem` stalls.

---

## Priority 3 — Test Hygiene

### 11. Serialize `ner-audio` Global-Cache Tests (`PERF-011`)
- **Component:** `rust/export/crates/audio/src/lib.rs` (`#[cfg(test)]`)
- **Root Cause Addressed:** 3 tests mutate `DECODED_AUDIO_CACHE` concurrently.
- **Proposed Change:** Guard `DECODED_AUDIO_CACHE`-mutating tests with a `#[cfg(test)]` `Mutex<()>` or test local instances.
- **Acceptance Criteria:** `cargo test -p ner-audio --lib` passes 144/144 with default parallel test runner.
