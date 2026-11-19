# WebGL Effects & First-Visitor Lag — System Analysis

**Date:** 2026-09-10  
**Location in repo:** `system_INFO/Issues/WEBGL_EFFECT_PERFORMANCE_ROOT_CAUSE_ANALYSIS.md` (canonical detailed report)  
**Summary document:** this file — system-level overview for architects and reviewers

---

## Scope

Effect Controls and Effect Panel as they apply **WebGL effects** (as distinct from CSS effects). The investigation covers why a high-spec laptop (16 GB RAM, RTX 3050, Ryzen 7 4800H) hangs when WebGL effects are applied, why CSS effects do not, and why the hang reproduces primarily for **first-time visitors**.

---

## System Map

```
Effect Panel / Effect Controls
  │  effect-controls-panel.tsx:848, effect-reorder-list.tsx
  ▼
isGpuCapable()  (video-effects.ts:1640)
  │  true → GpuVideoWrapper per clip
  ▼
GpuVideoWrapper  (gpu-video-wrapper.tsx:3194)
  ├─ one canvas + one WebGL context + one RAF loop per clip
  ├─ mounts at video.tsx:1148 / :1215 / :1273 and image.tsx:147
  └─ FRAGMENT_SHADER ~2,370 lines (:198-2570)
       ├─ applyGaussianBlur  961 taps  (:514)
       ├─ applyUnsharpMask  1089 taps  (:612)
       ├─ gHSLCleanedMask   2601 evals (:1558)
       └─ camera / directional / lighting …

Preview cache (OPFS + IndexedDB)
  render/preview-cache/idb.ts, opfs-storage.ts, use-segment-cache.ts
  └─ baked WebM segments reused on repeat visits → no live pipeline
```

Supporting WebGL contexts: `TransitionEngine` (`transition-engine.ts:96`), `ColorGradingEngine` (`color-grading-engine.ts:426`), `WebGLBackend` (`backends/webgl.ts:787`).

---

## Findings (condensed)

### A. WebGL preview is expensive by design (affects all users)

1. **Mega-shader** — single program with unrolled 31×31 / 51×51 loops → up to 961-2,601 texture fetches or full HSL evaluations **per pixel** at **full video resolution** (`canvas.width = videoWidth` at `gpu-video-wrapper.tsx:3347`).
2. **Full-rate upload** — `texImage2D(video)` every RAF at 60 Hz (`:3356`), 0.5-2 GB/s, with `texImage2D` reallocation instead of `texSubImage2D`.
3. **Unconditional RAF** — loop runs even when paused.
4. **`preserveDrawingBuffer:true`** — disables double-buffer fast path.
5. **Context multiplication** — one context per GPU clip plus up to 3 masked layers each duplicating the `<video>` element.

On an RTX 3050 Optimus laptop this saturates PCIe / cross-adapter copies and starves the compositor → system-wide hang. This is not a CPU/RAM deficiency.

### B. First-visitor lag (why repeat users are smooth)

| First visitor | Repeat visitor |
|---|---|
| **Shader compilation stall** — ANGLE translates the 2,370-line shader to HLSL and the D3D compiler optimizes tens of thousands of unrolled instructions **synchronously** (`:3250-3280`), pegging one core for seconds | **GPU shader disk cache hit** (`GrShaderCache`) → compiled binary loaded from disk, near-instant link |
| **Empty OPFS/IndexedDB preview cache** → every frame runs the live mega-shader | **Baked WebM segments** replayed → live pipeline never runs |
| **First WebGL context wakes dGPU** and creates the ANGLE D3D device | Already awake |

No ML model is downloaded for WebGL effects. Real downloads are feature-triggered and small: MediaInfo WASM (~2.5 MB, first import), FFmpeg.wasm (~32 MB, first export), MediaPipe WASM + tflite (~10 MB, rotoscope only). None fire on effect application — the one-time per-browser work is compilation + cache warm-up, which matches the reporter's intuition in spirit but not in mechanism.

---

## Canonical Report

The full root-cause analysis, evidence with `file:line` references, reproduction steps, fix-ordered remediation table, and download inventory is in:

> **`system_INFO/Issues/WEBGL_EFFECT_PERFORMANCE_ROOT_CAUSE_ANALYSIS.md`**

That file is the source of truth for this investigation and should be kept alongside `system_INFO/PREVIEW_PLAYBACK_ARCHITECTURE_AUDIT.md`.

---

## Recommended Fix Priority

1. Render at **preview resolution**, not source resolution.
2. **Separable** Gaussian/Unsharp blur (H+V passes).
3. **Pause RAF** when idle; use `texSubImage2D`.
4. Remove `preserveDrawingBuffer:true`.
5. **Share one WebGL context**.
6. **Pre-warm shader** at app idle / adopt `KHR_parallel_shader_compile`.

See the canonical report §7 for file-level details.
