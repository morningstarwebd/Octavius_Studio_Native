# Native Preview Surface — Live Baseline-vs-Native A/B (2026-11-21)

**Status: measured, not estimated.** This report documents a controlled
performance validation of the preview-only native presentation experiment:
a Win32 child HWND with a wgpu swapchain replaces the WebView `<canvas>` as the
destination for live preview frames. The rest of the Tauri + React editor is
unchanged, and the feature flag (`OCTAVIUS_NATIVE_PREVIEW_SURFACE`) is **still
off by default**.

Primary artifacts (raw, unsummarised): `perf-runs/baseline-run1..5.json`,
`perf-runs/native-run1..5.json` and `perf-runs/report.json` produced under
`C:\Users\jishu\AppData\Local\Temp\opencode\`. The driver scripts (`cdp.mjs`,
`perf-experiment.mjs`, `report.mjs`, `static-server.mjs`) live in the same
temporary directory; no harness code was added to the repository.

---

## 1. Executive summary

Removing the GPU→CPU readback and the WebView/ORPV byte transfer from the live
preview path produced a measurable, repeatable improvement on the test machine:

| Headline | Baseline | Native | Change |
|---|---:|---:|---:|
| Readback per frame (p50 / p95) | 6,440 / 28,167 µs | **0 / 0 µs** | eliminated |
| Frame total (p50 / p95) | 52.9 / 102.2 ms | 31.3 / 53.4 ms | **−41% / −48%** |
| Achieved FPS (p50) | 5.61 | 7.77 | **+38%** |
| Frames published (p50) | 32 | 45 | +41% |
| ORPV bytes over IPC per run | ~7.1 MB | **0** | eliminated |
| `stream-sent` → `native-presented` | 31→0 | 0→45 | full hand-off |

Costs/regressions: working set +74 MB (~+42%), live underruns 5→17, GPU VRAM
use 2‰→4‰ of budget, shell CPU time +1.7%. Dropped frames stayed at 0.

The remaining bottleneck is **composite** (≈15 ms p50, ~48% of the frame
budget) on the Intel UHD integrated GPU. The transport problem is solved; the
renderer is now the limiter.

**This is not a zero-copy claim.** A GPU→GPU fullscreen blit still runs to move
the rendered texture into the swapchain. What is gone is the readback, the IPC
byte transfer and the WebView texture upload.

---

## 2. Controlled conditions

Every one of the ten runs used the same binary, machine, project, media,
resolution, duration and preview settings. Only one environment variable was
different.

| Item | Value |
|---|---|
| Machine | 8 logical processors, 8.42 GB RAM |
| GPU adapter | Intel(R) UHD Graphics (integrated), 4.34 GB shared budget |
| Binary | One freshly built `octavius-tauri-shell.exe` (debug profile) for all runs |
| Project | Created clean per run: one video sequence, 320×240, 25 fps, 2 s duration |
| Media | `verify/parity/media/clip.mp4` (2.000 s, 32,725 bytes, absolute path) |
| Playback | Playhead reset to 0, loop 0–2000 ms, 6 s wall-clock window |
| Perf collection | `OCTAVIUS_PREVIEW_PERF=1` in **both** conditions |
| Baseline env | `OCTAVIUS_NATIVE_PREVIEW_SURFACE` unset |
| Native env | `OCTAVIUS_NATIVE_PREVIEW_SURFACE=1` |
| Isolation | Fresh process per run; webview localStorage/sessionStorage cleared before setup; no Next dev server (static `apps/editor-ui/out` served by a ~0-CPU Node static server on :3000) |
| Runs | 5 baseline + 5 native, **all successful**; wall time 6002–6015 ms per run |

Two implementation bugs and one React activation bug were found and fixed
before the measured runs (§6); runs taken before those fixes are excluded.

### How the live app was driven

Tauri 2 was given a temporary `additionalBrowserArgs` entry with
`--remote-debugging-port=9222` so a CDP client could invoke
`window.__TAURI_INTERNALS__.invoke(...)` inside the real WebView. This made it
possible to prepare the project, reset perf, start playback and read the
commands from the same process that renders. The Tauri IPC layer rejects a
null origin, so the page had to be served from a real HTTP origin; the Next dev
server proved unsuitable (it spun at ~195% CPU and would have contaminated
every sample), hence the tiny static server. **The CDP debug argument was
removed from `tauri.conf.json` after the experiment** — the final repo diff
contains no harness configuration.

---

## 3. Verification of activation and absence of silent fallback

| Native run | `surface.active` at end | `render-loop.native-presented` | `render-loop.stream-sent` | Failure / fallback log lines |
|---|---|---:|---:|---:|
| 1 | true | 45 | 0 | 0 |
| 2 | true | 50 | 0 | 0 |
| 3 | true | 47 | 0 | 0 |
| 4 | true | 44 | 0 | 0 |
| 5 | true | 37 | 0 | 0 |

All five native runs stayed active for the whole measurement; no presentation
failure, device-loss, deactivation or fallback to the WebView path occurred.
`[NATIVE-PREVIEW][PRESENT] … stage=gpu-blit-submit` lines were emitted in every
native run. Baseline runs reported `active=false`, `stream-sent=30..38` and no
native presentation.

---

## 4. Raw measurements (one row per run)

`fps` is `preview.achieved_fps_milli / 1000`. Byte/CPU columns are per run.
`readbackMedian` / `compositeMedian` are `median_us` from that run's exported
perf report.

| Condition | Run | FPS | Published | Dropped | native-presented | stream-sent | Frames in report | Readback median µs | Readback p95 µs | Composite median µs | Shell CPU ms | Working set MB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | 1 | 5.42 | 31 | 0 | 0 | 31 | 26 | 7,347 | 47,204 | 16,046 | 27,218 | 167.6 |
| baseline | 2 | 5.76 | 33 | 0 | 0 | 33 | 29 | 9,096 | 29,682 | 19,569 | 29,717 | 166.8 |
| baseline | 3 | 5.36 | 31 | 0 | 0 | 31 | 25 | 5,917 | 26,540 | 17,951 | 29,859 | 166.8 |
| baseline | 4 | 6.60 | 38 | 0 | 0 | 38 | 32 | 5,805 | 25,921 | 18,215 | 28,499 | 172.0 |
| baseline | 5 | 5.61 | 32 | 1 | 0 | 30 | 30 | 4,954 | 22,929 | 13,827 | 28,828 | 169.0 |
| native | 1 | 7.77 | 45 | 0 | 45 | 0 | 46 | 0 | 0 | 14,780 | 30,984 | 238.1 |
| native | 2 | 8.63 | 50 | 0 | 50 | 0 | 51 | 0 | 0 | 15,809 | 30,484 | 236.4 |
| native | 3 | 8.09 | 47 | 0 | 47 | 0 | 48 | 0 | 0 | 14,056 | 28,765 | 240.1 |
| native | 4 | 7.61 | 44 | 0 | 44 | 0 | 45 | 0 | 0 | 15,528 | 28,061 | 240.7 |
| native | 5 | 6.42 | 37 | 0 | 37 | 0 | 38 | 0 | 0 | 16,025 | 29,249 | 240.6 |

`orpv_bytes_total` per run: baseline
6,140,328 / 6,958,392 / 7,902,888 / 8,899,584 / 5,856,960; native **0 in all
five runs**.

`diag.delivery_last_wait_us` per run: baseline 78,055 / 23,260 / 77,665 /
116,295 / 70,227; native 40,983 / 28,189 / 34,903 / 21,515 / 53,763.

---

## 5. Aggregate statistics

Per-frame timing metrics are pooled across every frame in the five runs of a
condition (baseline n=142 frames, native n=228 frames). Counters are p50/p95
across the five runs.

| Metric | Baseline p50 | Baseline p95 | Native p50 | Native p95 | Δ p50 |
|---|---:|---:|---:|---:|---:|
| Readback per frame | 6,440 µs | 28,167 µs | **0** | **0** | −100% |
| Frame total | 52,897 µs | 102,186 µs | 31,250 µs | 53,391 µs | −41% |
| Composite | 17,643 µs | 37,771 µs | 15,201 µs | 26,148 µs | −14% |
| Decode | 3,445 µs | 17,378 µs | 2,576 µs | 9,754 µs | −25% |
| Evaluation | 300 µs | 1,473 µs | 262 µs | 1,040 µs | −12% |
| Achieved FPS | 5,609 milli | 6,429 | 7,769 | 8,519 | +38% |
| Frames published | 32 | 37 | 45 | 49 | +41% |
| Frames dropped | 0 | 0.8 | 0 | 0 | 0 |
| Live underruns | 5 | 6.6 | 17 | 19 | **+240%** |
| Delivery wait (last) | 77,665 µs | ~110,000 | 34,903 µs | ~52,000 | −55% |
| Shell CPU time (6 s) | 28,824 ms | — | 29,308 ms | — | +1.7% |
| Shell working set | 175.7 MB | — | 249.7 MB | — | **+42%** |
| GPU VRAM used | 2‰ | — | 4‰ | — | ×2 |

Built-in verdict (`octavius_preview_perf_snapshot`): **`composite-bound` in all
ten runs**, with `composite` as the dominant stage.

---

## 6. Bugs found during validation and fixed before the measured runs

1. **Unconfigured swapchain.** `SurfacePresenter::new` built the configuration
   but never called `surface.configure()`. The first `get_current_texture()`
   panicked (`Surface was not configured?`) and killed the
   `preview-delivery-worker`, so no frame was ever presented. Fixed by
   configuring the surface before returning the presenter.
2. **Present mode.** `get_default_config` selected a mode the Vulkan backend
   could not translate (`Unrecognized present mode 1000361000`). Fixed by
   forcing `wgpu::PresentMode::Fifo`, the mode guaranteed by the spec.
3. **RGBA cache poisoning.** With zero readback, rendered frames carry pixels
   only in `texture` and have an empty `rgba`. Those frames were still inserted
   into the RGBA frame cache; cache hits then failed the ring's pixel-stride
   contract, producing a `render-error` storm and only 2 delivered frames.
   Fixed by skipping cache insertion when `rendered.rgba.is_empty()`.
4. **React activation deadlock.** The measured host `<div>` was rendered only
   *after* `nativeActive` became true, but activation requires measuring that
   rectangle first (`octavius_preview_surface_set_bounds`). Fixed by mounting
   the measurement rectangle unconditionally and gating only the WebGPU canvas.
5. **Stale project state.** The webview's persisted project reintroduced an old
   clip with a broken asset URL after native hydration. The driver clears
   localStorage before setup; this is a harness concern, not a product change.

These fixes are part of the implementation diff, not workarounds in the
measurement harness.

---

## 7. Analysis of the result

- **The transport round trip is genuinely gone.** Readback p50/p95 is zero,
  `orpv_bytes_total` is zero, `stream-sent` is zero, and `native-presented`
  accounts for every published frame. The small non-zero readback maxima
  (~2.3–4.5 ms in native runs) come from the paused/still context, which keeps
  readback enabled by design for scrub and stills; they are not live frames.
- **Total frame latency improved more than the readback removal alone.**
  Readback accounts for ~6.4 ms of the 52.9 ms p50 baseline frame; total p50
  fell by ~21.6 ms. The remainder comes from different raster/quality-governor
  states under the two conditions (more frames were served from cache in the
  native runs) and from normal run-to-run variance. It is **not** attributed to
  a specific change without further evidence.
- **The remaining bottleneck is composite**, ~15 ms p50 / 26 ms p95 and ~48%
  of the budget, on an integrated Intel UHD GPU. Decode is second at ~2.6 ms
  p50. No further optimisation is proposed in this report.
- **Underups increased (5→17)** because the faster renderer asks the decoder
  for more frames; the newest-wins ring absorbed them and no frames were
  dropped. This is a decoder-pressure signal, not a presentation regression.
- **Memory is the clear cost**: +74 MB working set and a doubling of VRAM use
  (still only 4% of budget) for the swapchain and blit pipeline. CPU time is
  effectively unchanged (+1.7%).
- **No silent fallback occurred**, verified per run by surface state, counters
  and log inspection.

---

## 8. Limitations — explicitly unmeasured

- **The GPU→GPU presentation blit has no p50/p95 instrumentation.** Only an
  internal EMA (`preview_sink_us_ema`) exists and it is not exported by
  `octavius_perf_snapshot`; the `delivery` perf stage is 0 in both conditions.
  The blit's CPU submit cost is small but was not quantified as a distribution.
- Debug build, integrated GPU, 320×240 fixture and a 2 s clip. Absolute numbers
  must not be generalised to release builds, discrete GPUs or real projects.
  The relative comparison is valid because every condition was identical.
- WebView paint and end-to-end first-present latency were not measured in the
  native condition (there is no WebView frame in that path); conversely the
  WebView upload cost is folded into the baseline's total.
- No visual parity check was performed: overlays are intentionally withheld
  while the native HWND is active (phase-one composition limitation).
- The 6 s playback window ends when the 2 s clip reaches its out point;
  steady-state long-form playback was not exercised.

---

## 9. Recommendation

**Do not change the default feature flag yet.** The experiment achieved its
stated goal: it removed the readback and IPC transfer without any silent
fallback, and delivered a repeatable ~41% frame-latency / ~38% FPS improvement
on the test machine.

Before considering default-on:

1. Repeat the same A/B on a discrete-GPU machine — composite cost is
   hardware-dependent and is now the limiter.
2. Add an exported per-present timing counter if the blit cost itself needs a
   distribution.
3. Decide whether +74 MB working set and higher decoder underrun pressure are
   acceptable for the target hardware.
4. Resolve the overlay composition limitation if the preview must keep mask,
   object-selection and guide overlays while native presentation is active.

Nothing in this experiment requires abandoning the Tauri/React editor or
adopting a different UI toolkit.

---

## 10. Reproduction

The raw JSON captures are self-contained; the driver was temporary. To repeat:

1. Build the shell with the native surface changes; temporarily add
   `--remote-debugging-port=9222 --remote-allow-origins=*` to the main window's
   `additionalBrowserArgs` in `apps/desktop/src-tauri/tauri.conf.json`.
2. Serve `apps/editor-ui/out` on `http://127.0.0.1:3000` from a plain static
   server (do not run the Next dev server during measurement).
3. Launch the shell once per run with `OCTAVIUS_PREVIEW_PERF=1` and, for native
   runs only, `OCTAVIUS_NATIVE_PREVIEW_SURFACE=1`.
4. Via CDP: clear webview storage, create a clean 320×240 / 25 fps / 2 s project
   with the clip fixture, enable preview, reset perf, seek to 0, enable loop,
   play for 6 s, then read `octavius_perf_snapshot`,
   `octavius_system_telemetry`, `octavius_preview_surface_status` and export
   `octavius_preview_perf_export`.
5. Remove the temporary CDP argument from `tauri.conf.json` afterwards.
