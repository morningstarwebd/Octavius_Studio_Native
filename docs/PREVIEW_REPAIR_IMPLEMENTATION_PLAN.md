# Octavius Studio — Preview Repair Implementation Plan

**Status:** Approved with corrections. Planning artifact only — no source code has been changed by this document.
**Baseline HEAD at writing:** `4045c02b9` (working tree clean, branch `fix/preview-and-performance-issues`).
**Supersedes:** the feature-oriented proposals for proxy media, decoder-lifecycle rebuild, frontend transport rewrite, and GPU zero-copy. Those are explicitly **rejected as part of this repair** (§3).
**Companion evidence:** `PERFORMANCE_BASELINE_MEASURED_REPORT.md`, `RUNTIME_720P_PANEL_RESIZE_OBSERVATION.md`, `PACKAGING_BUILD_HANDOFF.md`.

---

## 0. How to read this document / evidence states

Every statement in this plan is labelled with one of the repository's eight evidence states:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

At the time of writing:

- All **runtime symptom numbers** below are **measured** but from `profile=debug` with the Stage A–D sampling rings **disabled**.
- All **source conclusions** are **source-inspected** only.
- **No fix in Phases 1–5 is implemented, unit-tested, integration-tested, or audited.**
- The release artifact is **built** and smoke-launched, but the packaged acceptance matrix has **not** been run with sampling enabled.

Rule that resolves the sequencing inconsistency raised in review:

> **Phase 1 is instrumentation-only and may be implemented immediately because it changes no playback behavior. No performance optimization (Phases 2–5) may begin before the Phase 0 release baseline exists and passes its gate.**

---

## 1. Correctness guardrails (non-negotiable)

1. Preserve the current working implementation. No speculative rewrites.
2. Preserve export independence. Export builds its own `AssetStore`/provider map from original media (`rust/export/crates/runtime/src/job.rs:428-452`, `provider_map.rs:1-26`); it has zero references to preview caches/scheduler/sink. No change in this plan may alter that.
3. Preserve architecture: one HTML canvas, ORPV v2 `FrameStream`, WebGPU primary/WebGL2 fallback, existing Rust compositor/effects/masks/transitions/export.
4. No per-frame synchronous hot-path logging. Reuse bounded rings/counters only (`perf.rs`, `perf_import.rs`, `perf_decoder.rs`, `preview_diag.rs`, `preview_edit_trace.rs`, `presentation-trace.ts`). Do not add a parallel diagnostics architecture.
5. No behavior change from instrumentation. Phase 1 must leave restart counts, timing and delivery identical.
6. One logical change per commit. Tiered verification: `cargo check` → targeted test binary → affected crate suite → workspace at acceptance → independent audit.
7. Files stay ≤320 lines (hard limit >400). One module = one responsibility.
8. No push, PR, or merge without explicit approval. All commits stay local.
9. Never trade correctness for speed. Never clear the last valid frame to make a state transition "clean".

---

## 2. Confirmed evidence register — the errors we are having

All numbers are verbatim from logs. Build is **dev shell / `profile=debug`** unless stated.

| ID | Symptom | Measured evidence | Source mechanism | Status |
|---|---|---|---|---|
| E1 | No preview 1–2 s after import | `fetch_us=2,833,497 / 4,206,679 / 2,239,168 µs`, tagged `PAUSED still (a blocking decode is expected here)` | `get_frame` is synchronous (`decoder/src/types.rs:428-441`); one-shot ffmpeg spawn per miss (`video_provider.rs:450-469,501-506`); synchronous poll loop (`ffmpeg.rs:75-92`) | Unresolved → Phases 1, 4 |
| E2 | First play stalls 4–7 s then runs at lower FPS | `play armed 16:42:03.84` → `fetch_us=4,206,679`; tick intervals 91–301 ms vs 40 ms budget | Cold still fetch on generation change; live path then underruns | Unresolved → Phases 1, 3, 4 |
| E3 | Play/pause repeat → 4–5 s nothing, black screen | Repeated `held-underrun`, `video.stream-stall-no-arrival silent_ms≈750` | `provider.rs:474-491`, `preview_loop/render.rs:880-913` | Unresolved → Phases 1, 3, 5 |
| E4 | Seek / ruler click → black screen | `fetch_us=1,899,483 / 1,760,500 µs`, supersession `req=17 … superseded post-render` | Cold blocking still; supersession discards in-flight work (`render.rs:1063-1088`) | Unresolved → Phases 1, 2, 4, 5 |
| E5 | Second 720×1280 clip jittery/laggy | Frames published `720x1280 age=509ms / 996ms`; `arrived=21 delivered=21`, no errors | Timing, not transport failure | Unresolved → Phases 0, 3, 5 |
| E6 | Panel expand + play/pause → lag increases, then no preview | Long tasks `count=18–25`, `totalMs=2916/4223/3322/2524`; `preview_config resize 252x449`; `workerState=waiting`, `workerMsSinceProgress=5518`, `ringDepth=1`, `streamSent=0` | **Frontend main thread** + possible worker park; code already throttles playhead (`live-playhead.ts:36-47,57-71`) | Unresolved → Phase 0 attribution + Phase 5 |
| E7 | 21× `Couldn't find callback id` warnings at play/pause and resize | Clustered at 00:21:30 and 00:21:49 | Documented Tauri `core.js` reload artifact; 60 s invoke bound + generation fencing already exist (`native-invoke.ts:14-21,67-90`) | Symptom to correlate, not proven defect |
| E8 | 1920 cap does not reduce still cost | Decode `1920x1080 bytes=8,294,400`; raster `3840x2160 rgba_bytes=33,177,600` | Cap on decode edge only (`state/render.rs:236-241`); still raster hardwired Full (`state/core.rs:873-876`) | **Confirmed defect** → Phase 2 |
| E9 | Repeated decoder restarts | `restarts=2,3,4,6,7,9` in ~10 s | Single `AtomicU64` with no cause (`streaming/types.rs:231`, `process.rs:177-187`) | Unattributed → Phase 1 |
| E10 | Live frames published at render rate, not 40 ms cadence | `outcome="published"` at 170–300 ms intervals | No deadline drop by deliberate choice (`preview_loop/render.rs:1090-1102`) | Investigate → Phase 5 |
| — | `present_interval_ms` ~1000–1600 ms (one 66115 ms) | Log throttle, **not** a frame-presentation gap | Once-per-second presentation log | Already understood; must never be used as latency |

### Retracted / resolved false leads (do not reopen)

| Item | Resolution |
|---|---|
| "240 ms time-mapping mismatch" | Retracted; time mapping is correct. |
| "Copy/hash algorithm is the import bottleneck" | `DEFER`: hash+copy 22,076 µs ≈1.8 % of 1.22 s cold import; ffprobe ≈98 %. |
| "Debug compositor `comp=118–167 ms` is release truth" | Retracted: release truth composite ≈4.2 ms; diag-on inflates to ≈21 ms. |
| "4K source absent" | Resolved: 3840×2160@25 fps, 43.8 s located and imported. |
| "Persistent decoder must be built" | Existing streaming provider already keeps ffmpeg alive (`streaming/process.rs:61-64,121-139,167-169`). |
| "Frame cache must be built" | Already exists (frame cache, snapshot cache, segment cache, FastPathCache — §3). |
| "Playback-quality UI must be built" | Exists as Perf/Balanced/Quality/Full caps (`preview-quality.ts:37-45`); effect on **still raster** is the gap. |
| "Frontend transport/React rewrite needed" | Refuted by source: ref-based playhead, 100 ms throttle, gated logging (§3). |

---

## 3. Verified existing infrastructure (do not duplicate)

| Capability | Evidence | Consequence for this repair |
|---|---|---|
| Persistent streaming decoder | `decoder/src/streaming/process.rs:61-64,121-139,167-169`; max 2 windows (`types.rs:321-324`) | Do not rebuild decoder lifecycle. |
| Bounded prefetch, 8 frames | `decoder/src/streaming/types.rs:11-13`; backpressure condvar `process.rs:297-305` | Tune by coverage/memory, not a blind frame-count increase (Phase 3). |
| Frame-index caches | one-shot `DEFAULT_CACHE_SIZE=32` (`video_provider.rs:22-23,67`); GPU last-good LRU 8 / 256 MB (`gpu/src/resource_budget.rs:26,32`) | Reuse; do not add a new cache system. |
| Render caches (4 layers) | RGBA frame cache (`octavius-playback/src/frame_cache.rs:60-84,135,331-336`); snapshot cache stale-while-revalidate (`preview_pipeline/snapshot.rs:171-180,199-205,307-309`); segment cache with `dependency_hash` (`preview_render/worker.rs:236-266`); `FastPathCache` (`preview_loop/render.rs:224-234`) | Invalidation stays as-is; no DAG rewrite. |
| Quality controls | `PreviewQuality` Full/Half/Quarter (`preview_pipeline/settings.rs:14-42`); UI caps 960/1280/1920/null (`player/preview-quality.ts:37-45`, `scene/preview-quality-control.tsx:3-10`); governor ladder `[1.0,0.75,0.55,0.4]` (`preview_loop/governor.rs:3-9`) | Phase 2 makes these affect still raster. |
| Clock + pacing | 8 ms desired-frame publish (`playback_clock.rs:33-53,150-158,274`); audio-master 20 ms drift (`playback_clock.rs:389-405`); newest-wins ring cap 4/max 8 (`preview_pipeline/ring.rs:7-15`) | Phase 5 completes policy, does not rebuild scheduler. |
| Frontend throttling/retention | 100 ms store throttle + `skipPlayhead` (`live-playhead.ts:36-47,57-71`, `store.ts:209-241,333-345`); gated logs (`preview-diag.ts:74-84,98-111`); last frame retained, resize redraws (`webgpu-preview-canvas.tsx:239-244`; `preview-blit-renderers.ts:446-454`) | No React rewrite; Phase 5 only makes retention observable. |
| Instrumentation | `perf.rs` (4096-frame ring, 12 stages, verdict classifier), `perf_import.rs` (512), `perf_decoder.rs` (1024), `preview_diag.rs` (256 events), `preview_edit_trace.rs`, `presentation-trace.ts` (512, 5 events) | All new metrics must be added here. |
| Export independence | `runtime/src/job.rs:428-452`, `provider_map.rs:1-26`, `validate.rs:197-219` | Verify unchanged at every acceptance gate. |

### Explicit non-goals for this repair

- Proxy media engine (TS generator deleted as dead code: `DEAD_CODE_REMOVAL_REPORT.md:49`; no model fields: `PHASE_3_ITEM_12_IMPLEMENTATION_REPORT.md:16-17`).
- GPU-resident / zero-copy (documented infeasible on wgpu 0.19 safe API + WebView2: `PREVIEW_PHASE3_GPU_RESIDENT_REPORT.md:3-4,22-38,46-57,94`).
- Frontend transport/React state rewrite.
- Decoder lifecycle redesign.
- Compositor pooling/single-submit, governor hysteresis.
- Any change to export, timeline FPS, project data, or VCS state.

---

## 4. Playback-performance contract (required final metrics)

**Principle: measure actual presentation, not how many frames the native renderer produced.** A renderer can report 30 FPS internally while the Program Monitor visibly updates irregularly.

| Metric | Existing source (reuse) | New work if needed | Caveat |
|---|---|---|---|
| Presented FPS | `PresentationSample` commits / wall time; `PerfCounters.frames_presented`, `orpv_frames` (`perf.rs:273-331`) | Derive counter in `preview_perf.rs::export_report` | `gpu_complete_us` stays 0; rAF observation is a **proxy**, not physical display proof (`presentation-trace.ts:10-13`) |
| Dropped FPS | `frame_dropped()`, `diag.sink_throttled`, `PreviewSinkOutcome::DroppedCongested` | Phase 5 deadline-drop counter | Must not include supersession drops in the same bucket |
| Decoder buffer coverage | `DecodeSample.buffer_coverage_ms`, `buffer_earliest_ms`, `buffer_latest_ms`, `buffer_depth` (`perf_decoder.rs:24-69`) | None | Already sampled, not yet used as a control |
| Decoder restarts + causes | `perf().decoder_restarted()`, `DecodeSample.restart_count` | **Phase 1** `respawn_cause` | Cancellation is not a failure |
| Render duration p50/p95 | `PerfReport.stages`, `StageStats.p50_us`/`p95_us` (`perf.rs:210-236,441-479`), `classify()` | None | Separate cold vs warm runs |
| Frame presentation interval p50/p95 | `PresentationSample.canvas_raf_observed_us` deltas | Compute in report | **`present_interval_ms` in logs is a 1 s throttle, not a frame gap — never use it** |
| Stale-frame count | `diag.render_reject_stale_generation/revision`, `noteFrameRejectedStale` (`preview-context.ts:166-174`), `frames_superseded` | None | Distinguish stale from cancelled |
| Main-thread long tasks | Long Tasks API + perf-probe span attribution (`render/diagnostics.ts:672-695`) | Chrome Performance recording | Bursts must be attributed to handlers, not counted only |
| Audio/video drift | `playback_clock.rs:389-405` (20 ms threshold) | Add integer-microsecond drift sample to perf registry | Audio is never re-seeked for drift |

Report format: p50, p95, max, sample count; cold and warm runs separated; ≥5 runs per scenario where practical. If a scenario cannot complete, record the exact blocker — never substitute a headless benchmark.

---

## 5. Execution sequence (approved, with corrections applied)

1. **Phase 0 — Release baseline** (mandatory gate).
   - Phase 1 instrumentation may be written during Phase 0 because it is behavior-neutral, but **no optimization starts before the gate passes**.
2. **Phase 1 — Restart-cause attribution** (instrumentation only).
3. **Phase 2 — Still raster correction** (highest-confidence fix).
4. **Phase 3 — Coverage-driven bounded prefetch** (conditional on Phase 1 evidence).
5. **Phase 4 — Asynchronous, generation-safe still acquisition** (conditional; highest risk).
6. **Phase 5 — Monitor presentation reliability + frame-deadline policy**.

---

## Phase 0 — Release baseline

**Goal:** replace debug evidence with release-profile measurements and answer the central question:

> When the Program Monitor goes black, is the correct frame **not produced**, **not delivered**, or **delivered but not displayed**?

### Steps

- [ ] Record git HEAD, working tree status, release profile + compiler config, GPU backend/adapter, active diagnostic settings, HMR state, media properties, preview-panel dimensions.
- [ ] Use the same release binary and workload for every comparison.
- [ ] Launch with `OCTAVIUS_PREVIEW_PERF=1`.
- [ ] In the webview console enable `localStorage.setItem("octavius.presentationTrace", "1")`.
- [ ] Use `window.__octaviusPresentationTrace.dump()` after each scenario.
- [ ] Export the unified report with `octavius_preview_perf_export`.
- [ ] Take a Chrome/Edge Performance recording for the 720p play/pause + resize sequence and identify the **longest tasks and their call stacks**.

Build commands already verified (from `docs/PACKAGING_BUILD_HANDOFF.md`):

```powershell
pnpm --dir apps/editor-ui build:tauri
$env:PATH = "C:\Users\jishu\.cargo\bin;" + $env:PATH; pnpm --dir apps/desktop tauri build
```

Known artifacts: `D:\octavius-tauri-target\release\octavius-tauri-shell.exe`, plus MSI and NSIS bundles under `D:\octavius-tauri-target\release\bundle\`.

### Test matrix

**A. 720p (≥5 runs):**
- [ ] Play 10 s → pause → resume → repeated play/pause.
- [ ] Resize panel while paused.
- [ ] Resize panel while playing (double-click expand).
- [ ] Repeated ruler scrubbing.

**B. 4K (≥5 runs):**
- [ ] Import → add to timeline → wait for initial preview.
- [ ] Play → pause → seek to several in-range positions.
- [ ] Ruler scrubbing.
- [ ] Resize Program Monitor.

### Correlation checklist per black-screen event

- [ ] Native produced: `requested_pts_ms`, `returned_pts_ms`, `returned_bytes`, ORPV frame identity, `[PRESENT]` log.
- [ ] Native worker: running/parked state, ring depth, frames sent.
- [ ] Tauri delivery: callback id, send/receive counts, `diag.sink_shared_ok/err`.
- [ ] Frontend: `PresentationSample.receive_us/parse_us/enqueue_us/canvas_raf_observed_us`, `evaluateFrame()` accept/reject, status (`webgpu-preview-state.ts:13-21`).
- [ ] Canvas: last valid frame identity before and after; whether it stays displayed.
- [ ] Raster: requested dimensions, actual raster dimensions, readback bytes/duration.
- [ ] Long tasks with handler attribution.

### Phase 0 gate (all must hold)

- [ ] Release binary used; no debug-only numbers quoted as release truth.
- [ ] All nine contract metrics captured or explicitly marked as a blocker.
- [ ] Four resize hypotheses distinguishable: reconfigure/reattach; expected park with missing still request; lost/invalid callback; main-thread blockage.
- [ ] Reported cold vs warm separately.

**Commit boundary:** none (measurement only), or one evidence-doc commit.

---

## Phase 1 — Restart-cause attribution (instrumentation only)

**Corrections applied:** A (explicit spawn/decision file scope), B (integer positions, five distinct causes, cancellation is not failure).

### File scope (explicit — includes the actual decision and spawn sites)

- [ ] `rust/export/crates/protocol/src/perf_decoder.rs` — schema fields.
- [ ] `rust/export/crates/decoder/src/streaming/types.rs` — cause type, counters, `FORWARD_DISCARD_MAX_FRAMES` (`types.rs:17`), live-window data.
- [ ] `rust/export/crates/decoder/src/streaming/windows.rs` — `ensure_live_shared` decision logic (`:336-546`), spawn call (`:523`), `shared_covers` (`:645-656`).
- [ ] **`rust/export/crates/decoder/src/streaming/process.rs`** — `spawn_stream` (`:61-64`), seek args (`:121-139`), child spawn (`:167-169`), **restart counter increment (`:177-187`)**, `kill_stream` (`:205-222`).
- [ ] `rust/export/crates/decoder/src/streaming/tail.rs` — `prime_for_consumer` (`:133-156`).
- [ ] `rust/export/crates/decoder/src/streaming/provider.rs` — stall/fallback decision (`:474-491,541-576`).

The cause must be attached **at the decision point** and carried through to `spawn_stream`; recording it after the child is already running loses the reason.

### Data model (deterministic, no floating-point serialization)

```rust
/// Deterministic source-time identity. tick = round(ms * fps / 1000).
pub type SourceTick = i64;
/// Integer microseconds. Never f64 in a serialized sample.
pub type Micros = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RespawnCause {
    /// First live window for this provider. Not a failure.
    InitialCreation,
    /// Explicit seek / playhead jump.
    RequestedSeek {
        from_tick: SourceTick,
        to_tick: SourceTick,
        generation: u64,
    },
    /// Buffer ran dry: no arrival for silent_us while underrunning.
    BufferStarved {
        silent_us: Micros,
        underruns: u32,
        coverage_us: Micros,
    },
    /// Current window can no longer cover the target; forward discard too large.
    StaleWindow {
        coverage_us: Micros,
        to_tick: SourceTick,
        discarded_frames: u32,
    },
    /// Child exited unexpectedly.
    DeadProcess { exit_code: Option<i32> },
}
```

Add to `DecodeSample` (backward-compatible additive fields):

```rust
pub respawn_cause: Option<RespawnCause>,
pub target_tick: SourceTick,
pub target_us: Micros,
```

Cancellation/supersession policy:

- [ ] Ordinary cancellation/supersession is recorded in the existing `diag.render_superseded` / `frames_superseded` counters.
- [ ] It is **not** a `RespawnCause` and **not** a decoder failure.
- [ ] `InitialCreation`, `RequestedSeek`, `StaleWindow`, `BufferStarved`, `DeadProcess` are mutually distinguishable.

### Behavior-neutrality requirements

- [ ] No change to when `ensure_live_shared` spawns or kills.
- [ ] No change to `PREFETCH_CAP`, timeout values, or stream count.
- [ ] Restart counts before/after instrumentation are identical in the same workload.
- [ ] No new per-frame logging; only the existing bounded 1024-ring and existing counters.

### Test cases

- [ ] Each of the five causes produced by a forced scenario and read back from the ring.
- [ ] Integer tick/us round-trip through serde with no non-finite values.
- [ ] Cancellation produces no `RespawnCause` and does not increment failure counters.
- [ ] Cause survives from decision point → `spawn_stream` → counter increment.
- [ ] Ring overflow behaviour unchanged.
- [ ] Targeted `decoder` test binary → full `decoder` crate suite.
- [ ] Independent source inspection: "can a restart be mislabelled or lost before spawn?"

**Commit boundary:** one instrumentation commit. **Gate:** Phase 0 release baseline exists before any analysis of restart causes is used to authorize Phase 3.

---

## Phase 2 — Still raster correction (highest-confidence fix)

**Correction applied:** obey actual preview geometry **and existing quality settings**; preserve an explicit high-quality inspection path.

### Current defect

`apps/desktop/src-tauri/src/state/core.rs:873-876`:

```rust
_ => {
    let quality = PreviewQuality::Full;
    quality.scale().max(need).clamp(MIN_RASTER_SCALE, 1.0)
}
```

`need` is already `max(out/canvas).min(1.0)` (`:862-864`), so `Full.scale()=1.0` makes every final still rasterize at the full canvas — 3840×2160 / 33,177,600 bytes for a 725×408 monitor (725×408×4 ≈ 1,183,200 bytes, a ~28× reduction). The code comment at `:866-869` already acknowledges that Full raster holds the first frame hostage to 4K decode.

### Proposed change

```rust
_ => {
    // NEW: final stills rasterize at the delivered geometry. The delivered
    // size already reflects the preview-quality cap and the monitor rect;
    // rasterizing larger is invisible work. Explicit "inspect" keeps Full
    // for fidelity checks.
    if reason == Some("inspect") {
        PreviewQuality::Full.scale()
    } else {
        need.clamp(MIN_RASTER_SCALE, 1.0)
    }
}
```

- [ ] Do **not** change the `drag`/`attach` branch (`:870-872`).
- [ ] Do **not** change the decode edge (`state/render.rs:236-241`) or `still_raster_scale` signature.
- [ ] Do **not** change `MIN_RASTER_SCALE` / `DRAG_MIN_RASTER_SCALE`.
- [ ] Ensure the "inspect" reason is wired from the UI/command that requests paused high-quality inspection; if no such reason exists, add it as an explicit parameter rather than overloading `reason` strings.
- [ ] Aspect ratio preserved by `raster_size` (`octavius-playback/src/scene/rendering.rs:167-174`).
- [ ] Effects, masks, transforms, colour processing, transitions unchanged — only raster dimensions differ.

### Test cases

- [ ] 4K canvas (3840×2160), delivered 725×408 → raster ≈725×408; `rgba_bytes` drops from 33,177,600 to ≈1,183,200.
- [ ] 720×1280 canvas, delivered 252×449 → raster ≈252×449.
- [ ] `reason="inspect"` → raster 3840×2160 (Full preserved).
- [ ] `reason="drag"|"attach"` → unchanged from current behaviour.
- [ ] Aspect ratio correct for portrait and landscape sources.
- [ ] Visual parity (effects/masks/transforms/colour) against current Full raster at same delivered size.
- [ ] Export output byte-identical for the same project (export independence check).
- [ ] Targeted state/render tests → affected crate suite → independent audit of raster call sites.

**Commit boundary:** one policy commit. **Gate:** Phase 0 release baseline exists.

---

## Phase 3 — Coverage-driven bounded prefetch (conditional)

**Correction applied:** decoder gets its **own** memory ceiling; coverage driven by measured throughput, source dimensions and playback FPS. The 256 MB GPU budget is not reused.

### Gate

Only proceed if Phase 1 release evidence shows `BufferStarved` respawns dominate and buffer coverage is below the frame deadline.

### Current state

`decoder/src/streaming/types.rs:11-13`:

```rust
/// Prefetched frames held ahead of consumption. Shallow on purpose (see
/// module docs): 8 frames ≈ 8× `w*h*4` bytes (2.4 MB at 320×240).
pub(crate) const PREFETCH_CAP: usize = 8;
```

Backpressure is the condvar at `streaming/process.rs:297-305`. Coverage is sampled only (`windows.rs:49-56`, `perf_decoder.rs:39-42`).

### Proposed bounds (provisional values — set from release evidence)

```rust
// NEW: decoder-owned pool. Deliberately NOT the 256 MB GPU cache budget.
pub const DECODER_FRAME_BUDGET_BYTES: usize = 64 * 1024 * 1024;
pub const DECODER_MIN_COVERAGE_US: i64 = 120_000; // 3 frames @25 fps
pub const DECODER_MAX_COVERAGE_US: i64 = 800_000; // 20 frames @25 fps
```

Cap computation:

```
bytes_per_frame = source_w * source_h * 4
max_frames_by_memory = DECODER_FRAME_BUDGET_BYTES / bytes_per_frame
target_coverage_us  = clamp(measured_decode_us_per_frame * frames_to_cover,
                            DECODER_MIN_COVERAGE_US, DECODER_MAX_COVERAGE_US)
max_frames_by_time  = ceil(target_coverage_us / frame_duration_us)
effective_cap = min(PREFETCH_CAP, max_frames_by_memory, max_frames_by_time)
```

- [ ] `PREFETCH_CAP` may be raised only as high as these three bounds allow — never unbounded.
- [ ] Decoder memory ceiling is independent of `gpu/src/resource_budget.rs` (256 MB).
- [ ] At 4K, memory bound dominates; at 720p, coverage bound dominates.
- [ ] Existing kill/respawn policy unchanged (this phase changes only how many frames are kept).
- [ ] New counters in existing perf ring: cap used, bytes held, coverage achieved, throughput estimate. No new logging.

### Test cases

- [ ] Effective cap never exceeds any of the three bounds.
- [ ] Decoder allocation peak ≤ `DECODER_FRAME_BUDGET_BYTES` at 1920×1080 and 3840×2160.
- [ ] Coverage_us stays within min/max under steady playback.
- [ ] Backpressure still parks the reader; no busy loop.
- [ ] Seek still drops obsolete frames; no stale frame served.
- [ ] Restart count does not increase versus baseline in the same workload.
- [ ] Targeted decoder tests → full decoder suite → audit of memory ownership.

**Commit boundary:** one buffering commit. **Gate:** Phase 1 cause evidence + Phase 0 release baseline.

---

## Phase 4 — Asynchronous, generation-safe still acquisition (conditional, highest risk)

**Correction applied (D):** all six invariants enforced and integrated with existing generation/revision/sequence mechanisms.

### Current defect

`FrameProvider::get_frame` is synchronous (`decoder/src/types.rs:428-441`); stills call it on the render thread (`renderer/src/timeline/clips.rs:119-121`, `gpu/executor/media.rs:217-219`). A cold still blocks 1.6–4.2 s (E1/E4).

### Design

Add a still-request object with explicit identity; keep the persistent provider (do **not** rebuild decoder lifecycle):

```rust
pub struct StillRequest {
    pub request_id: u64,       // monotonically increasing; newest wins
    pub generation: u64,       // existing preview generation
    pub revision: u64,         // existing content revision
    pub sequence: u64,         // existing transport sequence when applicable
    pub target_tick: SourceTick,
    pub quality: StillQuality, // Delivered | Inspect
    pub cancel: Arc<AtomicBool>, // request-scoped only
}
```

### Invariants (all must be tested)

- [ ] **Only the newest request can publish** — compare `request_id`, `generation`, `revision`, `sequence` before publication.
- [ ] **An obsolete request cannot overwrite a newer frame** — admission gate mirrors `preview-context.ts:166-174` (`evaluateFrame`) on the native side.
- [ ] **Cancellation must not terminate a shared decoder needed by playback** — cancel is request-scoped only; never call `kill_stream`/`kill_child_tree` (`process.rs:205-222`) from a still-request cancel.
- [ ] **A failed seek retains the last valid frame** — no clear; mirror `native-preview-scrub.ts:529-536`.
- [ ] **Replacing the media asset invalidates the old asset's presentation identity** — new provider key/generation; old in-flight results rejected.
- [ ] **Paused inspection can still request a high-quality frame** — `StillQuality::Inspect` uses the same async path with Full raster; it may take longer but must not block the render thread or clear the last frame.

### Integration points

- [ ] Existing generation: `preview_generation` / `state.preview_generation`.
- [ ] Existing revision: `preview_edit_trace.rs` content revision + `FIRST_FRAME_REV` deduplication (`:26`).
- [ ] Existing sequence: transport sequence in `playback_clock.rs` / `FrameIdentity`.
- [ ] Existing admission semantics: `preview-context.ts:166-174,195-200`.
- [ ] Existing cache limits: frame cache 32, GPU LRU 8 / 256 MB.
- [ ] No change to cache invalidation semantics (`set_revision` era bump stays).

### Test cases

- [ ] Two overlapping requests: older completes last → rejected, newer retained.
- [ ] Cancel of one still request while playback stream is live → stream unaffected.
- [ ] Failed/cancelled seek → last valid frame still displayed, no black screen.
- [ ] New media asset while a still request is in flight → old result rejected by identity.
- [ ] `Inspect` request returns Full raster without blocking the worker loop.
- [ ] Generation/revision/sequence comparisons use integers only.
- [ ] Fresh-process recovery after a cancelled request.
- [ ] Targeted concurrency tests → decoder + shell crate suites → **independent audit focused on "what silent frame loss is still possible?"**

**Commit boundary:** contract change commit, then caller migration commit (separate). **Gate:** Phases 0–3 complete; concurrency design reviewed before implementation.

---

## Phase 5 — Monitor presentation reliability + frame-deadline policy

**Corrections applied (E + metric contract):** deadline policy is conditional, not unconditional dropping; audio/clock/age/buffer all considered; queue cannot grow.

### 5a. Presentation state (make existing retention observable)

- [ ] Add `MonitorPresentationState { Empty, Waiting, Displaying { identity }, Failed }` and `last_valid_identity` to `webgpu-preview-state.ts`.
- [ ] Record state + identity in `PresentationSample` (`presentation-trace.ts:24-45`).
- [ ] Retain pixels on seek, resize, reconfigure — there is no `clearRect` today; preserve that.
- [ ] Distinguish "intentionally empty" (`texWidth === 0` early return in `preview-blit-renderers.ts:450`) from "frame lost".
- [ ] Explicit reset only on a new media asset (mirror `native-preview.ts:431-434`).

### 5b. Deadline policy (do not drop blindly)

Current deliberate behaviour (`preview_loop/render.rs:1090-1102`): late renders are still delivered, because "dropping a stale render into a vacuum starved delivery entirely (measured H1: 22 renders, 21 drops, zero publications … audio over a frozen frame)". That finding must not be reintroduced.

Proposed decision function (policy skeleton, not yet implemented):

```rust
enum PresentationDecision {
    Present,       // within deadline
    PresentLate,   // late but useful (audio master / low buffer)
    Drop,          // late and a newer frame is available
    HoldPrevious,  // no new frame: never present into a vacuum
}

fn decide(
    now_us: i64,
    frame_pts_us: i64,
    playback_clock_us: i64,
    audio_master: bool,
    drift_us: i64,
    buffer_frames: u32,
    buffer_coverage_us: i64,
    deadline_us: i64,
    grace_us: i64,
) -> PresentationDecision { /* policy */ }
```

Rules:

- [ ] `age <= deadline` → `Present`.
- [ ] `deadline < age <= grace` and (`audio_master` or low buffer coverage) → `PresentLate` (late presentation is better than a freeze).
- [ ] `age > grace` and a newer frame exists in buffer → `Drop`.
- [ ] No newer frame → `HoldPrevious`; never clear or enqueue into a vacuum.
- [ ] A late frame is never enqueued behind newer frames; newest-wins ring (`preview_pipeline/ring.rs:7-15`) remains the only queue.
- [ ] Late frames can never grow an unbounded playback queue.
- [ ] Audio continuity preserved; audio is never re-seeked for drift (`playback_clock.rs:389-405`).
- [ ] New counters: `deadline_present_late`, `deadline_dropped`, `held_previous`; no new logging.

### Test cases

- [ ] Within deadline → presented.
- [ ] Slightly late with audio playing → presented late, audio continuous.
- [ ] Far late with newer buffered frame → dropped, newer frame presented.
- [ ] Far late with empty buffer → hold previous, no black screen.
- [ ] Ring depth never grows without bound.
- [ ] Black-screen event: identity trace shows produced/delivered/displayed stage.
- [ ] Resize keeps last valid identity visible.
- [ ] Targeted shell + protocol tests → affected suites → independent audit.

**Commit boundary:** state-observability commit, then deadline-policy commit. **Gate:** Phases 0–4 complete.

---

## 6. Master verification checklist

### Per-commit checklist

- [ ] One logical change.
- [ ] No unrelated refactor, rename, reformat, or cleanup.
- [ ] No export, timeline, project-state, or VCS change.
- [ ] No new dependency.
- [ ] No per-frame logging.
- [ ] Files ≤320 lines; one responsibility per module.
- [ ] `cargo check` → targeted test binary → affected crate suite.
- [ ] Line-count check for touched Rust files.
- [ ] Commit message states what changed, why, and which evidence justifies it.

### Acceptance gate checklist (end of all phases)

- [ ] Full shell suite, frontend suite, frontend typecheck, protocol/decoder/playback suites at the recorded baseline counts.
- [ ] Full workspace suite only at acceptance boundary.
- [ ] Independent audit (different session) asks: "what silent frame loss is still possible?" and verifies production call paths, not just functions.
- [ ] All nine contract metrics reported with p50/p95/max/sample count.
- [ ] Export output verified unchanged.
- [ ] Documentation updated in the same commit as code.
- [ ] No push/PR/merge.

### Regression checklist

- [ ] No blocking still fetch on the render thread for ordinary pause/seek.
- [ ] No black screen on resize, seek, or failed request.
- [ ] No increase in decoder restarts without a recorded cause.
- [ ] No decoder memory pool overlap with GPU 256 MB budget.
- [ ] No audio re-seek for drift.
- [ ] No stale frame publication.
- [ ] No disposal of a shared decoder by a cancelled still request.

---

## 7. Error-resolution tracker

| ID | Resolution phase | Expected measurable result | Verified? |
|---|---|---|---|
| E1 | Phase 4 | Paused/still fetch no longer blocks render thread; first preview ≤ one decode latency | ☐ |
| E2 | Phases 1,3,4 | First play publication within buffer-coverage window | ☐ |
| E3 | Phases 1,3,5 | `held-underrun` count reduced; no multi-second black gaps | ☐ |
| E4 | Phases 2,4,5 | Seek keeps last frame; replacement arrives without clear | ☐ |
| E5 | Phases 0,3,5 | Presented FPS p50/p95 stable; dropped FPS reported | ☐ |
| E6 | Phase 0 attribution + Phase 5 | Long tasks attributed; resize keeps last valid identity | ☐ |
| E7 | Phase 5 diagnosis | Callback warnings correlated with delivery counts, not assumed causal | ☐ |
| E8 | Phase 2 | 4K still raster ≈ delivered size; `rgba_bytes` ~1.18 MB not 33 MB | ☐ |
| E9 | Phase 1 | Every restart has a deterministic cause; cancellation excluded | ☐ |
| E10 | Phase 5 | Deadline policy reports present/present-late/drop/hold counts | ☐ |

---

## 8. Risk register

| Risk | Mitigation |
|---|---|
| Phase 4 concurrency/lifecycle defects | Six invariants + adversarial tests + independent audit before merge |
| Deadline policy reintroduces measured H1 starvation | Keep `HoldPrevious`; never drop into a vacuum; verify against recorded H1 scenario |
| Decoder memory growth at 4K | Decoder-owned byte ceiling; min of three bounds; peak allocation test |
| Debug measurements misread as release truth | Phase 0 gate; quote profile on every number |
| Restart cause lost before spawn | Attach at decision point; carry through `ensure_live_shared` → `spawn_stream` |
| Floating-point/non-finite serialization | Integer ticks and microseconds only in new fields |
| Scope creep into rejected features | Explicit non-goals (§3); each commit checked against them |

---

## 9. Decision log

- **Sequencing inconsistency resolved:** Phase 1 may be implemented immediately (instrumentation only, no behavior change). No optimization (Phases 2–5) before the Phase 0 release baseline gate.
- **Correction A:** Phase 1 file scope now explicitly includes `streaming/process.rs`, `windows.rs`, `types.rs`, `tail.rs`, `provider.rs`.
- **Correction B:** integer ticks/microseconds; five distinct causes; cancellation not a failure.
- **Correction C:** decoder-owned memory ceiling; coverage from throughput/dimensions/FPS; GPU budget not reused.
- **Correction D:** six generation-safety invariants for async stills.
- **Correction E:** conditional deadline policy using clock, audio, age, buffer; queue cannot grow.
- **Metric contract:** nine required metrics; actual presentation measured, not native production count.
- **Rejected:** proxy media, frontend rewrite, decoder lifecycle redesign, GPU zero-copy, compositor pooling, governor hysteresis.
