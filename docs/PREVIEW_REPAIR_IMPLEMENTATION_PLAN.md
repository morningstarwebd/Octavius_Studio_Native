# Octavius Studio — Preview Repair Implementation Plan

**Status:** Architecture approved; implementation **not yet authorised**. Revised in place (v2) after the second review — five mandatory corrections applied, plus the additional corrections on serialization, identity, counters, and the smooth-playback acceptance contract.
**Baseline HEAD at revision:** `2c0572980` (working tree clean, branch `fix/preview-and-performance-issues`).
**Scope:** planning artifact only. No source code has been changed by this document.
**Supersedes:** proxy media, decoder-lifecycle rebuild, frontend transport rewrite, GPU zero-copy proposals.
**Companion evidence:** `PERFORMANCE_BASELINE_MEASURED_REPORT.md`, `RUNTIME_720P_PANEL_RESIZE_OBSERVATION.md`, `PACKAGING_BUILD_HANDOFF.md`.

### Revision log (v2)

| Correction | Section where resolved |
|---|---|
| 1. Phase 2 raster-scale contradiction (`MIN_RASTER_SCALE=0.4`) | Phase 2 → "Resolution of the 0.4 contradiction" |
| 2. Phase 3 capacity/memory model inconsistency | Phase 3 → "Four distinct capacity concepts" |
| 3. Phase 4 bounded executor + concurrency ownership undefined | Phase 4 → "Bounded still-acquisition executor — design prerequisite" |
| 4. Inspect quality not actually defined (1920 decode cap) | Phase 2 → "Three explicit quality levels" |
| 5. Phase 5 empty-monitor + deadline semantics | Phase 5 → "Four monitor states", "Deadline semantics" |
| SourceTick VFR/timebase, InitialCreation separation, serde defaults | Phase 1 |
| Export equivalence vs byte-identical, unique-identity FPS, separate counters, smooth-playback contract | §4, §4a, §4b |
| Don't merge Phases 2/3/4 into one commit | §5 |

---

## 0. How to read this document / evidence states

Every statement is labelled with one of the repository's eight evidence states:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

At the time of writing:

- All **runtime symptom numbers** are **measured** but from `profile=debug` with Stage A–D rings **disabled**.
- All **source conclusions** are **source-inspected** only.
- **No fix in Phases 1–5 is implemented, unit-tested, integration-tested, or audited.**
- The release artifact is **built** and smoke-launched; the packaged acceptance matrix has **not** been run with sampling enabled.

Sequencing rule (resolves the earlier inconsistency):

> **Phase 1 is instrumentation-only and may be implemented immediately because it changes no playback behavior. No performance optimization (Phases 2–5) may begin before the Phase 0 release baseline exists and passes its gate. Phase 4 additionally requires an approved concurrency design specification before coding.**

---

## 1. Correctness guardrails (non-negotiable)

1. Preserve the current working implementation. No speculative rewrites.
2. Preserve export independence. Export builds its own `AssetStore`/provider map from original media (`rust/export/crates/runtime/src/job.rs:428-452`, `provider_map.rs:1-26`); zero references to preview caches/scheduler/sink. No change in this plan may alter that.
3. Preserve architecture: one HTML canvas, ORPV v2 `FrameStream`, WebGPU primary/WebGL2 fallback, existing Rust compositor/effects/masks/transitions/export.
4. No per-frame synchronous hot-path logging. Reuse bounded rings/counters (`perf.rs`, `perf_import.rs`, `perf_decoder.rs`, `preview_diag.rs`, `preview_edit_trace.rs`, `presentation-trace.ts`). No parallel diagnostics architecture.
5. No behavior change from instrumentation. Phase 1 must leave restart counts, timing and delivery identical.
6. One logical change per commit. Tiered verification: `cargo check` → targeted test binary → affected crate suite → workspace at acceptance → independent audit.
7. Files ≤320 lines; one responsibility per module.
8. No push, PR, or merge without explicit approval. All commits stay local.
9. Never trade correctness for speed. Never clear the last valid frame to make a state transition "clean".

---

## 2. Confirmed evidence register — the errors we are having

All numbers verbatim from logs. **Dev shell / `profile=debug`** unless stated.

| ID | Symptom | Measured evidence | Source mechanism | Status |
|---|---|---|---|---|
| E1 | No preview 1–2 s after import | `fetch_us=2,833,497 / 4,206,679 / 2,239,168 µs`, tagged `PAUSED still (a blocking decode is expected here)` | `get_frame` is synchronous (`decoder/src/types.rs:428-441`); one-shot ffmpeg spawn per miss (`video_provider.rs:450-469,501-506`); synchronous poll (`ffmpeg.rs:75-92`) | Unresolved → Phases 1, 4 |
| E2 | First play stalls 4–7 s then low FPS | `play armed 16:42:03.84` → `fetch_us=4,206,679`; tick intervals 91–301 ms vs 40 ms budget | Cold still fetch on generation change; live path then underruns | Unresolved → Phases 1, 3, 4 |
| E3 | Play/pause repeat → 4–5 s nothing, black screen | Repeated `held-underrun`, `video.stream-stall-no-arrival silent_ms≈750` | `provider.rs:474-491`, `preview_loop/render.rs:880-913` | Unresolved → Phases 1, 3, 5 |
| E4 | Seek / ruler click → black screen | `fetch_us=1,899,483 / 1,760,500 µs`; `req=17 … superseded post-render` | Cold blocking still; supersession (`render.rs:1063-1088`) | Unresolved → Phases 1, 2, 4, 5 |
| E5 | Second 720×1280 clip jittery/laggy | Frames published `720x1280 age=509ms / 996ms`; `arrived=21 delivered=21`, no errors | Timing, not transport failure | Unresolved → Phases 0, 3, 5 |
| E6 | Panel expand + play/pause → lag increases, then no preview | Long tasks `count=18–25`, `totalMs=2916/4223/3322/2524`; `preview_config resize 252x449`; `workerState=waiting`, `workerMsSinceProgress=5518`, `ringDepth=1`, `streamSent=0` | **Frontend main thread** + possible worker park; throttling already exists (`live-playhead.ts:36-47,57-71`) | Unresolved → Phase 0 attribution + Phase 5 |
| E7 | 21× `Couldn't find callback id` warnings at play/pause and resize | Clustered at 00:21:30 and 00:21:49 | Documented Tauri `core.js` reload artifact; 60 s invoke bound + generation fencing exist (`native-invoke.ts:14-21,67-90`) | Symptom to correlate, not proven defect |
| E8 | 1920 cap does not reduce still cost | Decode `1920x1080 bytes=8,294,400`; raster `3840x2160 rgba_bytes=33,177,600` | Cap on decode edge only (`state/render.rs:236-241`); still raster hardwired Full (`state/core.rs:873-876`) | **Confirmed defect** → Phase 2 |
| E9 | Repeated decoder restarts | `restarts=2,3,4,6,7,9` in ~10 s | Single `AtomicU64` with no cause (`streaming/types.rs:231`, `process.rs:177-187`) | Unattributed → Phase 1 |
| E10 | Live frames published at render rate, not 40 ms cadence | `outcome="published"` at 170–300 ms intervals | No deadline drop by deliberate choice (`preview_loop/render.rs:1090-1102`) | Investigate → Phase 5 |
| — | `present_interval_ms` ~1000–1600 ms (one 66115 ms) | Log throttle, **not** a frame-presentation gap | Once-per-second presentation log | Already understood; never use as latency |

### Retracted / resolved false leads (do not reopen)

| Item | Resolution |
|---|---|
| "240 ms time-mapping mismatch" | Retracted; time mapping correct. |
| "Copy/hash is the import bottleneck" | `DEFER`: 22,076 µs ≈1.8 % of 1.22 s cold import; ffprobe ≈98 %. |
| "Debug compositor `comp=118–167 ms` is release truth" | Retracted: release truth ≈4.2 ms; diag-on inflates to ≈21 ms. |
| "4K source absent" | Resolved: 3840×2160@25 fps, 43.8 s located and imported. |
| "Persistent decoder must be built" | Already exists (`streaming/process.rs:61-64,121-139,167-169`). |
| "Frame cache must be built" | Already exists (§3). |
| "Playback-quality UI must be built" | Exists as Perf/Balanced/Quality/Full caps (`preview-quality.ts:37-45`); still-raster effect is the gap. |
| "Frontend transport/React rewrite needed" | Refuted by source: ref-based playhead, 100 ms throttle, gated logging (§3). |

---

## 3. Verified existing infrastructure (do not duplicate)

| Capability | Evidence | Consequence |
|---|---|---|
| Persistent streaming decoder | `decoder/src/streaming/process.rs:61-64,121-139,167-169`; max 2 windows (`types.rs:321-324`) | Do not rebuild decoder lifecycle. |
| Bounded prefetch, 8 frames | `decoder/src/streaming/types.rs:11-13`; backpressure condvar `process.rs:297-305` | Tune by coverage/memory (Phase 3), not blind frame count. |
| Frame-index caches | one-shot `DEFAULT_CACHE_SIZE=32` (`video_provider.rs:22-23,67`); GPU last-good LRU 8 / 256 MB (`gpu/src/resource_budget.rs:26,32`) | Reuse; no new cache system. |
| Render caches (4 layers) | RGBA frame cache (`octavius-playback/src/frame_cache.rs:60-84,135,331-336`); snapshot cache stale-while-revalidate (`preview_pipeline/snapshot.rs:171-180,199-205,307-309`); segment cache with `dependency_hash` (`preview_render/worker.rs:236-266`); `FastPathCache` (`preview_loop/render.rs:224-234`) | Invalidation unchanged; no DAG rewrite. |
| Quality controls | `PreviewQuality` Full/Half/Quarter (`preview_pipeline/settings.rs:14-42`); UI caps 960/1280/1920/null (`preview-quality.ts:37-45`); governor ladder `[1.0,0.75,0.55,0.4]` (`governor.rs:9`) | Phase 2 makes these affect still raster. |
| Clock + pacing | 8 ms desired-frame publish (`playback_clock.rs:33-53,150-158,274`); audio-master 20 ms drift (`playback_clock.rs:389-405`); newest-wins ring cap 4/max 8 (`preview_pipeline/ring.rs:7-15`) | Phase 5 completes policy, not scheduler. |
| Frontend throttling/retention | 100 ms store throttle + `skipPlayhead` (`live-playhead.ts:36-47,57-71`, `store.ts:209-241,333-345`); gated logs (`preview-diag.ts:74-84,98-111`); last frame retained, resize redraws (`webgpu-preview-canvas.tsx:239-244`; `preview-blit-renderers.ts:446-454`) | No React rewrite; Phase 5 makes retention observable. |
| Instrumentation | `perf.rs` (4096-frame ring, 12 stages, verdict classifier), `perf_import.rs` (512), `perf_decoder.rs` (1024), `preview_diag.rs` (256 events), `preview_edit_trace.rs`, `presentation-trace.ts` (512, 5 events) | All new metrics added here. |
| Export independence | `runtime/src/job.rs:428-452`, `provider_map.rs:1-26`, `validate.rs:197-219` | Verify at every acceptance gate. |

**Non-goals:** proxy media engine (TS generator deleted as dead code: `DEAD_CODE_REMOVAL_REPORT.md:49`; no model fields: `PHASE_3_ITEM_12_IMPLEMENTATION_REPORT.md:16-17`); GPU-resident/zero-copy (documented infeasible on wgpu 0.19 safe API + WebView2: `PREVIEW_PHASE3_GPU_RESIDENT_REPORT.md:3-4,22-38,46-57,94`); frontend rewrite; decoder lifecycle redesign; compositor pooling/single-submit; governor hysteresis; any export/timeline/project/VCS change.

---

## 4. Playback-performance contract (required final metrics)

**Principle: measure actual presentation, not how many frames the native renderer produced.** A renderer can report 30 FPS internally while the Program Monitor visibly updates irregularly.

| Metric | Existing source (reuse) | New work | Caveat |
|---|---|---|---|
| Unique presented FPS | `noteFramePresented` accepted identities; `PresentationSample` accepted samples; `PerfCounters.frames_presented`, `orpv_frames` (`perf.rs:273-331`) | Count **unique accepted frame identities** per second | rAF is a proxy only; `gpu_complete_us` stays 0 (`presentation-trace.ts:10-13`). Report rAF-derived FPS separately and label it. |
| Dropped FPS | `frame_dropped()`, `diag.sink_throttled`, `PreviewSinkOutcome::DroppedCongested` | Phase 5 `deadline_dropped` | Must not include supersession/cancellation/starvation (§4a) |
| Decoder buffer coverage | `DecodeSample.buffer_coverage_ms`, `buffer_earliest_ms`, `buffer_latest_ms`, `buffer_depth` (`perf_decoder.rs:24-69`) | None | Sampled, not yet a control |
| Decoder restarts + causes | `perf().decoder_restarted()`, `DecodeSample.restart_count` | Phase 1 `respawn_cause` | Initial creation is separate (Phase 1) |
| Render duration p50/p95 | `PerfReport.stages`, `StageStats.p95_us` (`perf.rs:210-236,441-479`), `classify()` | None | Cold vs warm separate |
| Presentation interval p50/p95 | `PresentationSample.canvas_raf_observed_us` deltas | Compute in report | **`present_interval_ms` in logs is a 1 s throttle, never a frame gap** |
| Stale-frame count | `diag.render_reject_stale_generation/revision`, `noteFrameRejectedStale` (`preview-context.ts:166-174`), `frames_superseded` | None | Keep separate from other drop classes |
| Main-thread long tasks | Long Tasks API + perf-probe span attribution (`render/diagnostics.ts:672-695`) | Chrome Performance recording | Attribute to handlers, don't just count |
| Audio/video drift | `playback_clock.rs:389-405` (20 ms threshold) | Add integer-microsecond drift sample | Audio never re-seeked for drift |

### §4a. Counter separation (mandatory)

These must be **distinct** counters in the final report; never summed into one "dropped" number:

- [ ] `frames_superseded` — generation/revision/supersession (ordinary newest-wins).
- [ ] `cancelled_requests` — request-scoped still cancellation (not a decoder failure).
- [ ] `decoder_starvation` — `held-underrun`, `silent stall`, `BufferStarved` respawns.
- [ ] `deadline_dropped` — late frame dropped because a newer frame was available.
- [ ] `deadline_present_late` — late frame presented deliberately.
- [ ] `held_previous` — no new frame; previous valid frame retained.
- [ ] `reject_invalid`, `ring_dropped_overflow` — admission/ring failures.

### §4b. Measurable definition of smooth playback (acceptance contract)

For a 25 FPS timeline: `T = 1000/25 = 40 ms`. For 30 FPS: `T ≈ 33.33 ms`. The selected playback-quality mode must meet its frame-pacing target, or the report must explicitly state that the hardware cannot sustain it. Do **not** require every 4K effect-heavy project to hold full resolution on every machine.

The acceptance report must measure:

- [ ] Unique presented frames per second (accepted identities, not native renders).
- [ ] Inter-presentation interval distribution (p50/p95/max).
- [ ] Frames presented late.
- [ ] Frames dropped because a newer frame was available.
- [ ] Repeated frames caused by decoder starvation.
- [ ] Longest continuous presentation gap.
- [ ] Audio/video drift.
- [ ] Playback recovery time after a seek.
- [ ] Time to first valid preview frame.

Report `p50, p95, max, sample count`, cold and warm separated, ≥5 runs per scenario. If a scenario cannot complete, record the exact blocker — never substitute a headless benchmark.

---

## 5. Execution sequence (authorised order)

1. Complete **Phase 0** release measurements (mandatory gate).
2. Implement **Phase 1** restart attribution without changing decoder behavior.
3. Correct **Phase 2** raster sizing and verify actual delivered dimensions.
4. Use Phase 1 evidence to decide whether **Phase 3** buffering changes are justified.
5. Design and review **Phase 4's** bounded asynchronous request executor before implementation.
6. Complete **Phase 5** presentation state and deadline policy, including empty-monitor case.
7. Run the complete packaged GUI acceptance matrix and independently audit the final implementation.

**Phase 2, 3 and 4 must be separate commits with independent regression boundaries.**

---

## Phase 0 — Release baseline

**Goal:** replace debug evidence with release-profile measurements and answer:

> When the Program Monitor goes black, is the correct frame **not produced**, **not delivered**, or **delivered but not displayed**?

### Steps

- [ ] Record git HEAD, working tree status, release profile + compiler config, GPU backend/adapter, diagnostic settings, HMR state, media properties, preview-panel dimensions.
- [ ] Use the same release binary and workload for every comparison.
- [ ] Launch with `OCTAVIUS_PREVIEW_PERF=1`.
- [ ] Enable in webview console: `localStorage.setItem("octavius.presentationTrace", "1")`.
- [ ] Dump after each scenario: `window.__octaviusPresentationTrace.dump()`.
- [ ] Export unified report with `octavius_preview_perf_export`.
- [ ] Chrome/Edge Performance recording for 720p play/pause + resize; identify longest tasks and call stacks.

Verified build commands (`docs/PACKAGING_BUILD_HANDOFF.md`):

```powershell
pnpm --dir apps/editor-ui build:tauri
$env:PATH = "C:\Users\jishu\.cargo\bin;" + $env:PATH; pnpm --dir apps/desktop tauri build
```

### Test matrix

**A. 720p (≥5 runs):** play 10 s → pause → resume → repeated play/pause; resize while paused; resize while playing (double-click expand); repeated ruler scrubbing.
**B. 4K (≥5 runs):** import → add to timeline → initial preview; play → pause → seek to several in-range positions; ruler scrubbing; resize Program Monitor.

### Correlation checklist per black-screen event

- [ ] Native produced: `requested_pts_ms`, `returned_pts_ms`, `returned_bytes`, ORPV identity, `[PRESENT]` log.
- [ ] Native worker: running/parked state, ring depth, frames sent.
- [ ] Tauri delivery: callback id, send/receive counts, `diag.sink_shared_ok/err`.
- [ ] Frontend: `receive_us/parse_us/enqueue_us/canvas_raf_observed_us`, `evaluateFrame()` accept/reject, `webgpu-preview-state` status.
- [ ] Canvas: last valid identity before/after; whether it stays displayed.
- [ ] Raster: requested vs actual dimensions, readback bytes/duration.
- [ ] Long tasks with handler attribution.

### Phase 0 gate

- [ ] Release binary used; no debug-only number quoted as release truth.
- [ ] All nine contract metrics captured or blocker recorded.
- [ ] Four resize hypotheses distinguishable: reconfigure/reattach; expected park with missing still request; lost/invalid callback; main-thread blockage.
- [ ] Cold vs warm reported separately.

**Commit boundary:** none (measurement), or one evidence-doc commit.

---

## Phase 1 — Restart-cause attribution (instrumentation only)

**Corrections applied:** explicit decision/spawn file scope; integer source-time; initial creation separated from restart; serde compatibility.

### File scope (explicit)

- [ ] `rust/export/crates/protocol/src/perf_decoder.rs` — schema fields + serde defaults.
- [ ] `rust/export/crates/decoder/src/streaming/types.rs` — cause type, counters, `FORWARD_DISCARD_MAX_FRAMES` (`types.rs:17`), live-window data.
- [ ] `rust/export/crates/decoder/src/streaming/windows.rs` — `ensure_live_shared` (`:336-546`), spawn (`:523`), `shared_covers` (`:645-656`).
- [ ] **`rust/export/crates/decoder/src/streaming/process.rs`** — `spawn_stream` (`:61-64`), seek args (`:121-139`), child spawn (`:167-169`), **restart counter (`:177-187`)**, `kill_stream` (`:205-222`).
- [ ] `rust/export/crates/decoder/src/streaming/tail.rs` — `prime_for_consumer` (`:133-156`).
- [ ] `rust/export/crates/decoder/src/streaming/provider.rs` — stall/fallback decision (`:474-491,541-576`).

Cause must be attached at the decision point and carried into `spawn_stream`; recording after the child runs loses it.

### Source-time domain (no fps-derived rounding)

The old `SourceTick = round(ms × fps / 1000)` is rejected: it assumes CFR. Use the media timebase and integer microseconds:

```rust
/// Source-time identity in the media timebase. No fps-derived rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceTime {
    /// Exact timeline position in integer microseconds (existing `timestamp_us` domain).
    pub timeline_us: i64,
    /// Decoder PTS in its own timebase; opaque to the presenter.
    pub pts_ticks: i64,
    pub timebase_num: u32,
    pub timebase_den: u32,
    /// Opaque frame index when the source supplies one.
    pub frame_index: i64, // -1 = unknown (VFR sources)
}
```

- [ ] Preserve VFR: never derive position from `fps`; use `timeline_us` and decoder PTS timebase.
- [ ] Reuse existing `timestamp_us` (`preview_identity.rs:22`, media-timeline microseconds) and `VideoFrame.pts_ms` converted to integer microseconds at the boundary.

### Event model — initial creation is not a restart

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecoderOpenKind {
    /// First live window for this provider. Not a restart, not a failure.
    Initial,
    /// Replacement of a previous stream, with its reason.
    Respawn(RespawnCause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RespawnCause {
    RequestedSeek { from: SourceTime, to: SourceTime, generation: u64 },
    BufferStarved { silent_us: i64, underruns: u32, coverage_us: i64 },
    StaleWindow { coverage_us: i64, to: SourceTime, discarded_frames: u32 },
    DeadProcess { exit_code: Option<i32> },
}
```

- [ ] Cancellation/supersession is **not** a `RespawnCause`; recorded in `frames_superseded` / `cancelled_requests` (§4a).
- [ ] `Initial` increments `decoder_opened()` only; `Respawn(_)` increments `decoder_restarted()` only.

### Additive schema fields and compatibility

```rust
#[serde(default, skip_serializing_if = "Option::is_none")]
pub respawn_cause: Option<DecoderOpenKind>,
#[serde(default)]
pub target_timeline_us: i64,
```

- [ ] Bump `schema_version` in `PerfReport`.
- [ ] Older samples deserialize with `None` / `0`; no silent defaulting to a cause.
- [ ] Document: older readers ignore new fields; new readers treat missing cause as "unknown", never as a failure.

### Behavior-neutrality

- [ ] No change to spawn/kill decisions, `PREFETCH_CAP`, timeouts, or stream count.
- [ ] Restart counts identical before/after in the same workload.
- [ ] No new per-frame logging; only the existing 1024-ring and counters.

### Test cases

- [ ] Each cause forced and read back from ring; `Initial` never counted as restart.
- [ ] Integer fields round-trip through serde; no non-finite values; VFR source with gaps works.
- [ ] Older serialized sample without new fields deserializes.
- [ ] Cancellation produces no cause and no failure counter.
- [ ] Cause survives decision → `ensure_live_shared` → `spawn_stream` → counter.
- [ ] Targeted decoder binary → full decoder suite → independent source audit.

**Commit boundary:** one instrumentation commit. **Gate:** Phase 0 baseline before analysis is used to authorize Phase 3.

---

## Phase 2 — Still raster correction (highest-confidence fix)

**Corrections applied:** resolve the `MIN_RASTER_SCALE=0.4` contradiction; prove the quality cap is included; define Inspect honestly; use output equivalence for export verification.

### Resolution of the 0.4 contradiction (source-inspected)

| Fact | Evidence |
|---|---|
| `MIN_RASTER_SCALE = 0.4` | `preview_loop/types.rs:71` |
| It has **exactly one executable use** — the Full still branch | `state/core.rs:873-876`; only other references are a doc comment (`governor.rs:80`) and docs |
| Live and drag/attach use `DRAG_MIN_RASTER_SCALE = 0.25`, not 0.4 | `state/core.rs:870-872`; `preview_loop/render.rs:362-367`; constant at `types.rs:77` |
| The governor ladder is its own literal `[1.0,0.75,0.55,0.4]` | `governor.rs:9` |
| `out_w/out_h` **are** already quality-capped | UI caps via `applyPreviewQualityCap` (`native-preview-surface.tsx:297`) → `resizeNativePreview` (`native-preview-driver.ts:402-410`) → `octavius_preview_config` → `config.width/height`; Rust substitutes them when callers pass `0,0` (`state/render.rs:178-180`); scrub passes `0,0` (`native-preview-scrub.ts:521`) |

**Conclusion:** 0.4 is **not** a global quality floor; it is a stale floor on one still branch. With `need ≈ 0.189` for a 3840×2160 canvas delivered at 725×408, `need.clamp(0.4, 1.0)` yields 1536×864 — exactly the contradiction. The floor must be removed from the still path.

### Three explicit quality levels

| Level | Raster | Decode edge | Meaning (must be reported honestly) |
|---|---|---|---|
| `Delivered` (default) | capped delivered geometry | existing 1920 cap | Normal paused preview |
| `InspectRaster` | full canvas (3840×2160) | existing 1920 cap | "Full compositor raster over capped decode" — **upscaled, not full source fidelity** |
| `InspectSource` | full canvas | source-native (requires raising the clamp) | True full-fidelity inspection; new stream required because decoded stream dimensions are fixed once open (`decoder/src/types.rs:431-434`); slower |

- [ ] Keep the 1920 cap for normal playback and `Delivered`.
- [ ] Define `InspectRaster` now; defer `InspectSource` to a separate, measured requirement (no silent implication that Full raster = full source fidelity).
- [ ] No `"inspect"` reason exists today; reasons are `"drag"|"attach"` and a default branch covering `"transport"|"seek"|"revision"|"manual"|"snapshot"|"export"` (`native-preview-scrub.ts:81-82`, `state/render.rs:196-204`). Add an explicit typed quality parameter rather than overloading reason strings.

### Corrected policy

```rust
pub(crate) fn still_raster_scale(
    quality: StillQuality,          // Delivered | InspectRaster
    out_w: u32, out_h: u32,
    canvas_w: u32, canvas_h: u32,
) -> f64 {
    if quality == StillQuality::InspectRaster {
        return 1.0;                 // canvas-sized compositor raster
    }
    // `need` is already the quality-capped delivered geometry / canvas.
    let need = (out_w.max(1) as f64 / canvas_w.max(1) as f64)
        .max(out_h.max(1) as f64 / canvas_h.max(1) as f64)
        .min(1.0);
    need                            // NO MIN_RASTER_SCALE floor
}

// Provisional gestures also follow delivered geometry (capped at Half for speed):
// Some("drag") | Some("attach") => need.min(PreviewQuality::Half.scale()),
```

- [ ] Remove `MIN_RASTER_SCALE` from all executable use; leave the constant only if the governor doc needs it.
- [ ] Do **not** change decode edge (`state/render.rs:236-241`) or the signature of `raster_size`.
- [ ] `raster_size` preserves aspect ratio (`octavius-playback/src/scene/rendering.rs:167-174`); it clamps to ≥1 px.
- [ ] Verify the cap assumption: still requests must pass `0,0` so the capped config is authoritative. Add a `debug_assert` and a test for nonzero callers; if any caller passes explicit dimensions, apply the same cap in Rust before computing `need`.
- [ ] Effects, masks, transforms, colour, transitions unchanged — only raster dimensions differ.
- [ ] Export verification: compare decoded frames / rendered output equivalence, **not byte-identical files** (encoder metadata and nondeterminism make byte equality unreliable).

### Test cases

- [ ] 3840×2160 canvas, delivered 725×408 → raster ≈725×408 (≈1,183,200 bytes, not 33,177,600). Assert `raster_w <= out_w` and `raster_h <= out_h` within rounding.
- [ ] 720×1280 canvas, delivered 252×449 → raster ≈252×449.
- [ ] Gesture/drag and attach also never exceed delivered geometry.
- [ ] `InspectRaster` → 3840×2160 raster with 1920 decode; report explicitly as upscaled.
- [ ] Aspect ratio correct for portrait and landscape.
- [ ] Visual/frame equivalence against current Full raster at same delivered size.
- [ ] Export output equivalence check.
- [ ] Targeted tests → affected crate suite → independent audit of all raster call sites.

**Commit boundary:** one policy commit. **Gate:** Phase 0 baseline.

---

## Phase 3 — Coverage-driven bounded prefetch (conditional)

**Corrections applied:** four distinct capacity concepts; memory from actual allocation; throughput vs latency; constants provisional.

### Gate

Proceed only if Phase 1 release evidence shows `BufferStarved` respawns dominate and coverage is below the frame deadline.

### Four distinct capacity concepts (do not conflate)

| Concept | Meaning | Current value |
|---|---|---|
| Hard maximum frame count | Safety ceiling; never exceeded under any policy | `PREFETCH_CAP = 8` (`streaming/types.rs:13`) |
| Dynamic target frame count | Computed from coverage target; may be below hard max | not implemented |
| Memory-derived maximum | From **actual retained allocation sizes** | not implemented |
| Time-coverage target | Microseconds of source time to keep ahead | sampled only (`windows.rs:49-56`) |

- [ ] Raising the hard ceiling is a **separate** decision from computing the dynamic target; never write `min(PREFETCH_CAP, …)` and then also claim the cap is raised in the same policy without stating the new hard value.
- [ ] `effective_cap = min(hard_max_frames, memory_max_frames, target_frames)`.

### Actual memory accounting

`source_w * source_h * 4` is wrong: frames are retained at **scaled decode dimensions** (`preview_stream_dimensions_with`, max edge 1920; `process.rs:65,165,295-327`), so a 4K source yields ~1920×1080 = 8.3 MB/frame, not 33 MB. Use actual allocation hooks:

- [ ] `VideoFrame.data.len()` = `returned_bytes` (`perf_decoder.rs:54-58`; set at `windows.rs:46`, `fast_path.rs:97`).
- [ ] Sum all retained owners: `Shared.buf` (`streaming/types.rs:132`), `StreamingVideoProvider.cache` (`types.rs:221`), `PrefetchBuffer` deque (`decoder/src/prefetch.rs:14,33`), and in-flight `vec![0u8; frame_bytes]` per reader (`process.rs:306`).
- [ ] Decoder's own process/NVDEC surfaces are a separate resource pool — explicitly out of this budget and labelled as such.
- [ ] The 256 MB GPU cache budget (`gpu/src/resource_budget.rs:26,32`) is **not** the decoder budget.

### Throughput-derived target (not single-frame latency)

```rust
// Provisional — MUST be replaced by Phase 0 + Phase 1 measurements.
pub const DECODER_FRAME_BUDGET_BYTES: usize = 64 * 1024 * 1024;
pub const DECODER_MIN_COVERAGE_US: i64 = 120_000;
pub const DECODER_MAX_COVERAGE_US: i64 = 800_000;

throughput_fps  = produced_frames / measured_window_s;      // from DecodeSample timestamps
decode_jitter_us = p95(decode_us) - p50(decode_us);          // from perf ring
coverage_target_us = clamp(frame_duration_us + decode_jitter_us
                            + sink_slack_us,
                            DECODER_MIN_COVERAGE_US, DECODER_MAX_COVERAGE_US);
target_frames = ceil(coverage_target_us / frame_duration_us);
```

Inputs: sustained throughput (not one-frame latency), timeline FPS, buffer coverage µs, decode jitter, actual memory, playback position and seek direction (forward vs backward changes discard behaviour), and timeline-tail lead (`lead_frames_for`, `MAX_LEAD_FRAMES=4`, `PRESENT_SLACK_US=16_000`).

- [ ] Constants remain provisional until release measurements establish feasible values on supported hardware.
- [ ] Backpressure condvar preserved (`process.rs:297-305`); no busy loop.
- [ ] Kill/respawn policy unchanged; only retained depth changes.

### Test cases

- [ ] Effective cap never exceeds any of the four concepts.
- [ ] Peak retained bytes ≤ decoder budget at 1920×1080 and 3840×2160, counting all four owners.
- [ ] Coverage stays within min/max under steady playback.
- [ ] VFR source and backward seek handled.
- [ ] Seek still drops obsolete frames; no stale frame served.
- [ ] Restart count does not increase versus baseline.
- [ ] Targeted decoder tests → full decoder suite → memory-ownership audit.

**Commit boundary:** one buffering commit. **Gate:** Phase 1 evidence + Phase 0 baseline.

---

## Phase 4 — Asynchronous, generation-safe still acquisition (conditional, highest risk)

**Corrections applied:** bounded executor design prerequisite; precise sequence domain; provider/source-time admission; inspect guarantee defined in Phase 2.

### Gate — design before code

A small concurrency design specification must be written and reviewed before implementation. Do **not** solve this by spawning one blocking task per seek.

### Available concurrency primitives (source-inspected)

- Desktop `Cargo.toml:54`: `tokio = { features = ["time","fs","io-util"] }` — no `rt`, `sync`, `macros`; Tauri owns the runtime. `tokio-util = "0.7"` (`:110`).
- Blocking IPC work uses `tauri::async_runtime::spawn_blocking` (e.g. `commands/preview.rs:546`).
- No `rayon`, no `Semaphore`, no `ThreadPool`, no `tokio::spawn` in desktop/decoder source.
- Existing pattern: dedicated `std::thread::Builder` workers (render, delivery, warmer, snapshot rebuilder) plus bounded ring; warmer drains a request queue and parks 25 ms (`preview_loop/warmer_and_rebuilder.rs:24-85`).

### Bounded still-acquisition executor — design prerequisite

- [ ] Dedicated bounded queue, single consumer (existing-worker pattern), **not** per-seek task spawn.
- [ ] Maximum concurrent blocking still decodes: **1** initially; raise only with measured evidence.
- [ ] Newest-request-wins coalescing on enqueue; superseded pending requests replaced.
- [ ] Queue-full policy: drop the oldest superseded pending request; if all pending are newer than the incoming request, drop the incoming one and increment `cancelled_requests` — never block the render thread.
- [ ] Request-scoped cancellation via `Arc<AtomicBool>` only; **never** call `kill_stream` / `kill_child_tree` (`process.rs:205-222`) from a still cancel.
- [ ] Explicit ownership: request holds provider identity (`provider_key_for`, `evaluation/src/types/frame.rs:140-161`) and an `Arc` to the cached provider; frame buffers move into the result slot; executor does not invent new cache access.
- [ ] Priority separation: live playback always served first; still executor parks while live underrun is active (counter recorded).
- [ ] Result lifetime: owned by the publication gate, dropped on rejection.

### Request identity — which sequence, precisely

`sequence` in `FrameIdentity` is **monotonic per published frame for the whole attachment** (`preview-context.ts:44-54`, field comment at `:50-51`) and changes on transport ticks. Therefore:

- [ ] **Do not** use `sequence` to decide whether a paused still is obsolete — a valid still would be invalidated by an unrelated transport event.
- [ ] `sequence` is used **only** for publication ordering after admission (matching `evaluateFrame`, `preview-context.ts:166-174`).
- [ ] Obsolescence uses: `request_id` (newest-wins), `generation` + `revision` (stable epochs, `state/core.rs:142-150`), `provider_key` (media identity), and `SourceTime` (source-time identity).
- [ ] Admission verifies provider identity **and** source-time identity before publication; `generation` is bumped on transitions, never on 8 ms clock ticks.

```rust
pub struct StillRequest {
    pub request_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub provider_key: String,
    pub source_time: SourceTime,
    pub quality: StillQuality,       // Delivered | InspectRaster
    pub cancel: Arc<AtomicBool>,     // request-scoped only
    pub correlation: Correlation,    // preview_diag.rs:116
}
```

### Six invariants (all must be tested)

- [ ] Only the newest request can publish (by `request_id`, `generation`, `revision`).
- [ ] An obsolete request cannot overwrite a newer frame.
- [ ] Cancellation cannot terminate a shared decoder needed by playback.
- [ ] A failed seek retains the last valid frame (`native-preview-scrub.ts:529-536`).
- [ ] Replacing the media asset invalidates the old asset's presentation identity.
- [ ] Paused inspection can still request a high-quality frame (`InspectRaster`, no render-thread block).

### Test cases

- [ ] Overlapping requests: older completes last → rejected.
- [ ] Cancel during live playback → stream unaffected.
- [ ] Failed/cancelled seek → last valid frame displayed, no black screen.
- [ ] New media asset mid-flight → old result rejected by identity.
- [ ] `InspectRaster` returns canvas-sized raster without blocking worker; decode remains 1920-capped.
- [ ] Queue-full policy never blocks render thread; counters accurate.
- [ ] Fresh-process recovery after cancellation.
- [ ] Adversarial concurrency audit: "what silent frame loss is still possible?"

**Commit boundary:** contract commit, then caller-migration commit (separate). **Gate:** approved concurrency design spec + Phases 0–3.

---

## Phase 5 — Monitor presentation reliability + frame-deadline policy

**Corrections applied:** four monitor states including empty/pending; deadline relative to intended presentation time; audio master not blanket permission; H1 regression preserved; thresholds from measurement.

### 5a. Four monitor states (make existing retention observable)

Existing signals: `WebGPUPreviewStatus = "idle"|"waiting"|"live"|"failed"` (`webgpu-preview-state.ts:13-21`); `PreviewSurfaceState` uses `lastFrameAt` with 0 → `"waiting"` (`native-preview.ts:404-424`, comment at `:417-422`: "Presence of a past frame record is NOT proof of a working monitor"); `texWidth === 0` early return (`preview-blit-renderers.ts:443-450`); `evaluateFrame` returns false when `!observed` (`preview-context.ts:166-174`); `noteFramePresented` called only after upload (`:195-200`).

```rust
enum MonitorPresentation {
    NeverReceived,                      // no frame ever uploaded
    FirstFramePending { request_id: u64 },
    Displaying { identity: FrameIdentity },
    Obsolete    { identity: FrameIdentity }, // previous asset
    Failed      { reason: String },
}
```

- [ ] Add state + `last_valid_identity` to `webgpu-preview-state.ts` and to `PresentationSample` (`presentation-trace.ts:24-45`).
- [ ] Retain pixels on seek/resize/reconfigure — there is no `clearRect` today; preserve that.
- [ ] `NeverReceived` / `FirstFramePending`: a **usable late frame must be presented** rather than remaining blank.
- [ ] `Displaying`: late frame with no newer frame → hold previous.
- [ ] `Obsolete`: do not present as current; keep pixels, request replacement, reset only on explicit new-asset command (`native-preview.ts:431-434`).
- [ ] Distinguish "intentionally empty" from "frame lost"; never clear the canvas to signal a state change.

### 5b. Deadline semantics

- [ ] Deadline is measured against the **intended presentation time**, not wall clock minus source PTS. `timestamp_us` is media-timeline time; `ring.rs:85-92` explicitly warns against subtracting it from a wall clock.
- [ ] Use monotonic intended time from the clock's scheduled tick + lead: `next_tick = loop_t0 + budget` (`render.rs:381-383`), `frame_deadline_rate` / `deadline_exceeded_rate` (`settings.rs:189-209`), `lead_frames_for` / `leaded_target_index` with `PRESENT_SLACK_US = 16_000`, `MAX_LEAD_FRAMES = 4` (`settings.rs:229-269`, `types.rs:78-84`).
- [ ] `age_us = now_monotonic_us - intended_present_monotonic_us`.
- [ ] `audio_master` influences decisions only within the grace window; beyond grace, frame age and availability of a newer frame are decisive.
- [ ] Thresholds (`grace_us`, coverage floor) are **provisional until Phase 0 measurements define them**; do not hard-code arbitrary values.

```rust
enum PresentationDecision { Present, PresentLate, Drop, HoldPrevious }

fn decide(state: MonitorPresentation, age_us: i64, deadline_us: i64,
          grace_us: i64, audio_master: bool, drift_us: i64,
          newer_available: bool, coverage_us: i64) -> PresentationDecision;
```

Rules:

- [ ] `NeverReceived`/`FirstFramePending` + usable frame → `Present` or `PresentLate` (never blank).
- [ ] `age <= deadline` → `Present`.
- [ ] `deadline < age <= grace` and (`audio_master` or low coverage) → `PresentLate`.
- [ ] `age > grace` and `newer_available` → `Drop`.
- [ ] No newer frame → `HoldPrevious` (preserves measured H1 finding).
- [ ] Late frames never enqueue behind newer frames; newest-wins ring (`preview_pipeline/ring.rs:7-15`) remains the only queue; queue cannot grow.
- [ ] Audio continuity preserved; audio never re-seeked for drift (`playback_clock.rs:389-405`).
- [ ] New counters: `deadline_present_late`, `deadline_dropped`, `held_previous`, `first_frame_late_presented` (§4a).

### 5c. Mandatory H1 regression

- [ ] Historical failure: **22 renders, 21 drops, zero publications** while the clock advanced (audio over a frozen frame). The new policy must never recreate it; keep the exact scenario as a named regression test.

### Test cases

- [ ] Empty monitor with usable late frame → presented, not blank.
- [ ] Pending first frame + late frame → presented.
- [ ] Within deadline → presented.
- [ ] Slightly late with audio → presented late, audio continuous.
- [ ] Far late with newer buffered frame → dropped, newer presented.
- [ ] Far late with empty buffer → hold previous, no black screen.
- [ ] Obsolete asset frame → not presented as current; replacement requested.
- [ ] Ring depth bounded; H1 scenario produces publications.
- [ ] Resize keeps last valid identity visible.
- [ ] Targeted shell + protocol tests → affected suites → independent audit.

**Commit boundary:** state-observability commit, then deadline-policy commit. **Gate:** Phases 0–4 complete.

---

## 6. Master verification checklist

### Per-commit

- [ ] One logical change; no unrelated refactor/rename/reformat.
- [ ] No export, timeline, project-state, or VCS change.
- [ ] No new dependency; no per-frame logging.
- [ ] Files ≤320 lines; one responsibility per module.
- [ ] `cargo check` → targeted test binary → affected crate suite.
- [ ] Line-count check for touched Rust files.
- [ ] Commit message states what changed, why, and which evidence justifies it.

### Phase-specific gates

- [ ] Phase 0: release evidence complete before any optimization.
- [ ] Phase 1: behavior-neutral; restart counts identical.
- [ ] Phase 2: raster ≤ delivered geometry (except explicit Inspect); cap assumption proven.
- [ ] Phase 3: separate decision from Phase 2; actual allocation accounting; constants provisional.
- [ ] Phase 4: concurrency design spec reviewed **before** code; separate commits from Phases 2/3.
- [ ] Phase 5: empty-monitor case and H1 regression covered.

### Acceptance gate (end of all phases)

- [ ] Full shell suite, frontend suite, frontend typecheck, protocol/decoder/playback suites at recorded baseline counts.
- [ ] Workspace suite only at acceptance boundary.
- [ ] Independent audit (different session) asks "what silent frame loss is still possible?" and verifies production call paths.
- [ ] All contract metrics + §4b acceptance set reported with p50/p95/max/sample count.
- [ ] Export output equivalence verified.
- [ ] Documentation updated in same commit as code.
- [ ] No push/PR/merge.

### Regression checklist

- [ ] No blocking still fetch on render thread for ordinary pause/seek.
- [ ] No black screen on resize, seek, failed request, or empty monitor.
- [ ] No restart without a recorded cause; `Initial` never counted as restart.
- [ ] No overlap between decoder and GPU memory budgets.
- [ ] No audio re-seek for drift; no queue growth from late frames.
- [ ] No stale frame publication; no cancellation of a shared decoder.

---

## 7. Error-resolution tracker

| ID | Resolution phase | Expected measurable result | Verified? |
|---|---|---|---|
| E1 | Phase 4 | Still fetch no longer blocks render thread | ☐ |
| E2 | Phases 1,3,4 | First play publication within buffer window | ☐ |
| E3 | Phases 1,3,5 | `held-underrun` reduced; no multi-second black gaps | ☐ |
| E4 | Phases 2,4,5 | Seek keeps last frame; replacement without clear | ☐ |
| E5 | Phases 0,3,5 | Unique presented FPS stable; dropped FPS reported | ☐ |
| E6 | Phase 0 attribution + Phase 5 | Long tasks attributed; resize keeps identity | ☐ |
| E7 | Phase 5 diagnosis | Callback warnings correlated, not assumed causal | ☐ |
| E8 | Phase 2 | 4K still raster ≈ delivered; ~1.18 MB not 33 MB | ☐ |
| E9 | Phase 1 | Every restart has deterministic cause; cancel excluded | ☐ |
| E10 | Phase 5 | present/present-late/drop/hold counts reported | ☐ |

---

## 8. Risk register

| Risk | Mitigation |
|---|---|
| Phase 4 concurrency/lifecycle defects | Bounded executor spec, six invariants, adversarial tests, independent audit |
| Deadline policy recreates H1 starvation | `HoldPrevious`; never drop into vacuum; named H1 regression test |
| Decoder memory growth at 4K | Decoder-owned ceiling from actual allocations; min of four concepts; peak test |
| Debug measurements read as release truth | Phase 0 gate; quote profile with every number |
| Restart cause lost before spawn | Attach at decision point; carry through `ensure_live_shared` → `spawn_stream` |
| Non-finite/fps-derived time fields | Integer `SourceTime`, VFR support, serde defaults |
| Raster floor silently upscales delivered size | Remove 0.4 floor; assert `raster <= delivered` |
| "Full" raster mistaken for full source fidelity | Three explicit levels; `InspectSource` deferred and labelled |
| Supersession/starvation/drops conflated | §4a separate counters |
| Scope creep into rejected features | Explicit non-goals (§3); per-commit check |

---

## 9. Decision log

- **Sequencing:** Phase 1 instrumentation allowed immediately (behavior-neutral); no optimization before Phase 0 gate; Phase 4 needs a concurrency design review first.
- **Correction 1:** 0.4 is a single stale still-branch floor, not a global bound; delivered geometry is already quality-capped; floor removed, `raster <= delivered` asserted.
- **Correction 2:** four separate capacity concepts; memory from actual `VideoFrame.data.len()` across four owners; throughput/jitter/coverage/FPS/seek-direction inputs; constants provisional.
- **Correction 3:** bounded single-consumer executor, explicit ownership, queue-full policy, priority separation; `sequence` excluded from still obsolescence (generation/revision/provider/source-time used); no per-seek task spawn.
- **Correction 4:** three quality levels; 1920 decode cap retained for normal playback; `InspectRaster` is upscaled and labelled; `InspectSource` deferred.
- **Correction 5:** four monitor states including empty/pending; usable late frame presented when empty; audio master influences only within grace; deadline from intended presentation time; H1 regression preserved.
- **Additional:** VFR-safe `SourceTime`; `Initial` separated from `Respawn`; serde defaults + schema version; export output equivalence; unique-identity FPS; nine metrics plus §4b contract; separate counters (§4a).
- **Rejected:** proxy media, frontend rewrite, decoder lifecycle redesign, GPU zero-copy, compositor pooling, governor hysteresis.
- **Implementation status:** **Not authorized.** This document is the revised plan awaiting controlled execution after Phase 0.
