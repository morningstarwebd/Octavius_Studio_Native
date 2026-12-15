# TXT-018 — Performance report (measurements only; no optimisation performed)

## TS lab microbenchmarks (campaign identity, node+tsx, this host)
Command: `node --import tsx perf_txt018.mts` (script in session temp; results
preserved `evidence/TXT-018-perf-ts-results.json`).
| Operation | n | Total | Per-op |
|---|---|---|---|
| calculateTextStyles (full effects) | 20000 | 76.7ms | 3.83µs |
| buildAnimPreviewTextStyle | 20000 | 219.2ms | 10.96µs |
| retokenizeCaptionText 5k words | 20 | 20.5ms | 1.02ms |
| retokenizeCaptionText 50k words | 20 | 240.7ms | 12.03ms |
Memory (harness process): RSS 250.2MB, heapUsed 95.3MB — node/tsx overhead,
not app footprint. Scaling 5k→50k words ≈ linear (×11.8 for ×10 words).

## Browser integrated load (headless Edge, prod build, 1600×1000)
120 caption clips seeded via storage (map + clipIds, evidence
TXT-018-project-shape.json shape): project loads; timeline viewport shows
23 clips (viewport-windowed; full 120 span 600s at 5s/clip vs 10s sequence —
rendered-count is viewport-bound, not a completeness measure).
JS heap after load: 38.3MB used / 52MB total. Navigation timing trivial
(SPA shell). Screenshot `TXT-018-perf-120clips.png`.
Verdict: PARTIAL — large-project load does not crash/OOM at 120 clips;
no latency-under-editing, scroll, or playback measurements taken.

## Rust/export timings observed incidentally (debug test builds)
- ner-evaluation lib suite: 381 tests in 0.07s (log TXT-018-rust-eval.log).
- Golden gate: 0.09s test time.
- phase0 exports (debug): with-caption 30 frames 6.29s; without 1.15s;
  config-mp4 3.96s; webm 2.02s; transition 60f 4.45s; native-h264 5.91s
  (TXT-018-export-phase.log [PHASE0] lines). Debug-build numbers only.
- typography_e2e: 1.37s wall (test result line). muxer formats: 6.26s (4 tests).
- Systematic benchmark (export_profile example 1080p/300f×5 runs): NOT RUN.
  Release-mode throughput: NOT TESTED.

## Not measured (explicit NOT TESTED)
Long-timeline (hours) behaviour; many-track compositing cost; GPU path
timings (no adapter assumed in headless); memory growth over session;
render latency at 4K; GC pressure in editor under sustained editing.
Host constraint noted: ~2GB free RAM historically; Next builds need
1536MB heap cap (campaign used prebuilt source-identical build, TXT-017).
