# 6. Performance and rendering strategy

## 6.1 Targets (to be measured, not assumed)

| Metric | Target | Status |
|---|---|---|
| UI input latency (click → visual change) | ≤ 16.7 ms p95 at 60 FPS | **[U]** unmeasured |
| Timeline scrub latency (pointer → playhead draw) | ≤ 1 frame at target rate | **[U]** unmeasured |
| Playhead update during playback | no full timeline rebuild | **[P]** design constraint |
| Workspace switch | ≤ 280 ms (React `--dur-3` equivalent) | **[U]** unmeasured |
| Panel resize | ≤ 16.7 ms per frame while dragging | **[U]** unmeasured |
| Memory under 200-clip timeline | bounded waveform cache | **[U]** unmeasured |
| Video presentation | no CPU readback in normal path | **[P]** design constraint |
| Sustained UI frame rate | 60 FPS stable; 120 FPS where display allows | **[U]** unmeasured |

**[D]** No performance claim is made from the fact that the code is Rust.
Baselines must be captured from the existing React/Tauri build with the same
harness before comparisons.

## 6.2 Invalidation strategy

- **[V]** GPUI 0.2.2 uses `Context::notify()` to request re-render of an entity.
- **[P]** Entity granularity follows the React `skipPlayhead` guard: the
  high-frequency transport entity is separate from project/timeline structure.
- **[P]** Panels subscribe to `changed` slices (`octavius_app::changed_slices`)
  and only notify when their slice changed. Playhead ticks do not notify the
  timeline track/clip entities.
- **[P]** Clip lists use stable element ids so GPUI can diff rather than
  rebuild. Waveform/scopes render from cached data with generation counters.
- **[P]** Drag previews update a local `DragSession` entity; one engine commit
  at gesture end (matches React behaviour exactly).

## 6.3 Rendering responsibilities

| Surface | Renderer | Trigger |
|---|---|---|
| Shell, panels, overlays | GPUI `Render` tree + `canvas` | GPUI invalidation (`notify`) |
| Video pixels | `SurfacePresenter` / wgpu child surface | engine frame-ready |
| Scopes / waveform | cached raster drawn via GPUI `canvas` or `paint_image` | data generation change |
| Export | existing `ner-runtime` pipeline | user export command |

**[D]** Never convert a wgpu video texture to a CPU image just to draw it in
GPUI. The child surface boundary exists to prevent that.

## 6.4 Threading and locking

- **[D]** UI thread: GPUI event loop, layout, paint, child-surface present call.
- **[D]** Engine threads: decode, evaluation, render, DSP, file I/O, VCS.
- **[D]** Locks: short-lived `Mutex<Store>` scopes only for dispatch and
  projection capture; never held across `await`, render, or paint.
- **[D]** High-rate updates use mailbox/ring patterns already present in
  `octavius-playback` (`param_mailbox`, `pcm_ring`), not per-frame locks.

## 6.5 Measurement plan

1. **[P]** Reuse `docs/30_PREVIEW_PERFORMANCE/bench/BENCHMARK_NOTES.md` conventions: n≥5, p50/p95,
   label debug vs release, label Defender state — never present a single shot
   as a table row.
2. **[P]** Reuse `verify/gui-ab/capture.ps1` and `verify/capture-native.ps1`
   with fresh processes for each run (the existing A/B discipline).
3. **[P]** Add GPUI-side instrumentation counters: frame time, invalidations
   per second, notified entity ids, bridge queue depth, present skips.
4. **[P]** Compare like-for-like: same window size 1600×900, same project,
   same workspace, same sequence of interactions, same machine.
5. **[P]** Profile before optimizing; record the bottleneck with evidence.

## 6.6 Existing measured reference (do not conflate)

**[V]** `docs/30_PREVIEW_PERFORMANCE/preview-performance/NATIVE_PREVIEW_SURFACE_AB_REPORT.md` reports a
6–46% gain for the native preview surface over the WebView path. That number
applies **only** to the preview monitor A/B, not to GPUI panels. It must not be
quoted as expected GPUI UI performance.

## 6.7 Verification gates

- Every optimization requires a before/after measurement on the same binary
  configuration and a stated p50/p95 with n≥5.
- A perf change that alters behaviour (e.g. coalescing a commit) must pass the
  same functional tests as the original behaviour.
- No "60 FPS achieved" claim without a captured trace.
