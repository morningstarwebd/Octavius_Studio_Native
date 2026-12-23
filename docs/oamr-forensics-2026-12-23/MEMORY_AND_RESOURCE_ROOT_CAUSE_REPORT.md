# Memory and Resource Root-Cause Report

**Date:** 2026-12-23  
**Host Constraint:** 7.84 GiB physical RAM; baseline `FreePhysicalMemory` = 2.15–3.74 GiB; GTX 1650 4 GB VRAM.

---

## 1. Resource Authority & Accounting Architecture

The existing OAMR authority lives in `rust/export/crates/protocol/src/resource_pressure.rs` (`SubsystemMemory`, `SubsystemAccounting`, `aggregate_memory_snapshot`, `request_memory_admission`, `enforce_pressure_policy`) wired to OS memory via `apps/desktop/src-tauri/src/resource_governor.rs` (`GlobalMemoryStatusEx` every 500 ms with asymmetric `TierLatch`: 2 samples to rise, 4 to fall).

### Subsystem Budget & Accounting Audit

| Subsystem | Location | Budget | Admission Gate | Eviction / Reclaimer | Accounting Accuracy |
|---|---|---:|---|---|---|
| `FrameCache` | `octavius-playback/src/frame_cache.rs` | 128 MiB / 60 frames | `NonEssential` in `insert()` & `set_encoded()` | FIFO in `evict_if_needed()`; halves under `Critical` | **Accurate** (includes `rgba` + `png` bytes; `accounting.set` in `evict_if_needed` & `clear`) |
| `TemporalFrameCache` | `ner-renderer/src/types.rs:444` | `TEMPORAL_CACHE_BYTE_BUDGET` | `NonEssential` in `put()` | LRU in `evict_if_needed()`; halves under `Critical` | **Accurate**, BUT `get()` (`types.rs:470-478`) **deep-clones `VideoFrame` twice** (once to move to back of `VecDeque`, once to return), and `clear()` is **never called** (`dead_code` warning). |
| `DecodedAudioCache` | `ner-audio/src/lib.rs:60` | 128 MiB | `NonEssential` in `cache_decoded_into` | LRU + registered reclaimer (`1/2` Elevated, `1/4` Critical) | **Accurate** (14/14 `--test-threads=1`), BUT `lookup()` (`lib.rs:92`) **deep-clones `Arc<DecodedAudioData>`** (`(*entry.data).clone()`), duplicating PCM buffers in RAM. |
| `AudioSession` reuse | `octavius-playback/src/audio_session.rs:1739` | `MAX_AUDIO_REUSE_BYTES` | `NonEssential` in `audio_clip_cache_put` | LRU + registered reclaimer | **Accurate** |
| `DecoderMemo` | `ner-decoder/src/streaming/provider.rs` | `DEFAULT_CACHE_BYTES` | Hard-ceiling gate | Owner-side LRU | **Accurate** (tested in `memo_accounting_tests`) |
| `GpuHeldMedia` | `ner-gpu/src/executor/media.rs:634` | 256 MiB / 8 entries | `NonEssential` in `hold_last_good_media` | LRU + halves under `Critical`; recycles unused to pool | **Accurate** (4 bpp RGBA8 / 8 bpp FP16) |
| `GpuTexturePool` | `ner-gpu/src/executor/core.rs:356` | `pool_max_bytes` (halved on IntegratedGpu) | `NonEssential` in `pool_try_insert` | Clears under `Critical`; `Arc::strong_count == 1` | **Accurate** |
| `ReadbackRing` | `ner-gpu/src/readback_ring.rs:54` | 4 slots | `Essential` on `acquire`, `NonEssential` on `push_slot` | Registered reclaimer (`1/2` Elevated, `0` Critical) | **Minor gap:** in-flight acquired buffers are not counted while checked out; only parked slots are counted. |
| `MatteCache` | `ner-mask-intel/src/cache.rs:58` | **NONE (Unbounded)** | **NONE** | **NONE** (only explicit `invalidate_*`) | **Counts bytes, but UNBOUNDED:** `put()` never calls `request_memory_admission` and never evicts by byte budget or pressure tier. |

---

## 2. Confirmed Memory & Allocation Root Causes

1. **`MatteCache` has no byte budget, admission gate, or pressure eviction (`ner-mask-intel/src/cache.rs:124-138`):**
   - `MatteCache::put()` calls `self.add_ref(&frame)` and inserts into `BTreeMap<i64, CacheEntry>` with **zero** call to `request_memory_admission`, **zero** capacity/byte cap, and **zero** response to `ResourcePressureTier::Elevated/Critical`. On long timelines with tracked masks (e.g. 377 masks in `project-4h-v3.json`), `MatteCache` grows monotonically until explicit invalidation or drop.
2. **Per-hit full-frame deep clone in `TemporalFrameCache::get()` (`ner-renderer/src/types.rs:470-478`):**
   - To move an entry to the back of `VecDeque`, `get()` executes `self.entries.push_back(entry.clone())` and returns `Some(entry.1)` — cloning the full `VideoFrame` (`Vec<u8>`) just to drop the temporary copy immediately after, plus returning a second clone. On 1080p RGBA8 (8.3 MB) or 4K (33.2 MB) temporal effects (`echo`, `posterize-time`), this wastes tens of MB of allocator churn per frame.
3. **Full-clip PCM deep clone in `DecodedAudioCache::lookup()` (`ner-audio/src/lib.rs:86-93`):**
   - Stores `Arc<DecodedAudioData>`, yet `lookup()` returns `Some((*entry.data).clone())`, forcing a full heap copy of the entire decoded `Vec<f32>` on every cache hit.
4. **Full `Project` cloning and JSON serialization in `Store` (`octavius-app/src/dispatch.rs:216,450,484` & `octavius-core/src/history.rs:664`):**
   - Non-delta commands and heterogeneous batches clone the entire `Project` (up to 2× in `end_batch`: `batch_before` + `replay`) and serialize it to a JSON string (~3.25 MB on `project-4h-v3.json`; `866 KB` on 2,000 clips in `splitcompare`).
5. **Duplicate `Project` JSON serialization on save (`apps/desktop/src-tauri/src/commands/project.rs:180-183`):**
   - `save_project_to_path_async` calls `save_project_to_file` and then `serde_json::to_string(&project)` again solely to read `.len()`.
6. **Live preview `FrameCache` double-lock & full RGBA `Vec<u8>` clone on cache hit (`apps/desktop/src-tauri/src/preview_loop/render.rs:689-748`):**
   - Locks `state.frame_cache` once to call `contains()`, then locks a second time in `cached_frame_rgba()` to clone the entire `RgbaFrame.rgba` buffer into `RenderedFrame`.
