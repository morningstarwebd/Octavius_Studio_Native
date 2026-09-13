# WebGL Effect Performance — Root Cause Analysis

**Date:** 2026-09-10  
**Severity:** P1 — System-wide hang/lag on high-spec hardware  
**Scope:** Effect Controls, Effect Panel, WebGL preview pipeline, first-visitor experience  
**Author:** Investigation via graft graph + source verification  
**Related audit:** `system_INFO/PREVIEW_PLAYBACK_ARCHITECTURE_AUDIT.md`

---

## 1. Symptom Reported

- Browser / entire laptop hangs or lags when **WebGL effects** are applied from the Effect Panel / Effect Controls.
- **CSS effects do NOT lag.**
- Hardware is well above minimum: **16 GB RAM, NVIDIA RTX 3050 (4 GB VRAM), Ryzen 7 4800H**. The same workload is smooth for repeat visitors but reproduces for **first-time visitors / first timers**.
- User hypothesis: "Does the browser download a model before doing something (WebGL canvas, etc.) for every new user?"

**Verdict:** The suspicion is directionally correct (something *is* built once per browser on first use), but it is **not a model download** — it is **GPU shader compilation + empty preview cache + dGPU wake-up**, detailed in §5.

---

## 2. Where Effect Controls / Effect Panel Live

| Concern | File | Key symbol |
|---|---|---|
| Effect Controls panel (sliders, color wheels, transform pads) | `video-editor/src/features/editor/panels/effect-controls-panel.tsx` | `EffectControlsPanel` :848-1646 |
| Effect reorder / drag list | `video-editor/src/features/editor/panels/components/effect-reorder-list.tsx` | `EffectReorderList`, `SimpleEffectList` |
| GPU effect capability registry | `video-editor/src/features/editor/data/video-effects.ts` | `isGpuCapable()` check :1640 |
| Clip item → GPU wrapper wiring | `video-editor/src/features/editor/player/items/video.tsx` | `useGpu` gate :1048, `GpuVideoWrapper` mounts :1148 / :1215 / :1273 |
| Image item → GPU wrapper | `video-editor/src/features/editor/player/items/image.tsx` | `GpuVideoWrapper` :147 |
| Effect param overrides (keyframe eval) | `video-editor/src/features/editor/player/items/video.tsx` | `effectOverridesRef` :1026, `useEffectParamOverrides` |

**CSS vs WebGL split:** `GpuVideoWrapper` is mounted **only** when `hasGpu` is true (lumetri, asc-cdl, brightness/contrast/saturation, gaussian-blur, etc. or global grading). CSS effects never mount this path — hence the WebGL-only lag.

---

## 3. The GPU Preview Pipeline Under Test

### 3.1 `GpuVideoWrapper` — per-clip WebGL preview

**File:** `video-editor/src/features/editor/render/gpu-video-wrapper.tsx` (3,852 lines)

```
RemotionVideo <video>  ──►  container.querySelector("video") per frame
                              │
                              ▼
                    gl.texImage2D(video)  (full frame upload, every RAF)
                              │
                              ▼
                    Mega FRAGMENT_SHADER (~2,370 lines, :198-2570)
                    (lumetri + curves + HSL + blur + vignette + masks …)
                              │
                              ▼
                    drawArrays → <canvas data-scope-source="gpu">
                    (preserveDrawingBuffer:true, :3236)
```

Key properties:

- **One canvas + one WebGL context + one `requestAnimationFrame` loop per clip that has GPU effects.** See `video.tsx:1148` (base layer), `:1215` (per masked-effect layer, up to 3 extra layers), `:1273` (non-masked path), `image.tsx:147`.
- `canvas.getContext("webgl", { preserveDrawingBuffer: true })` at `:3236`.
- `initWebGL` compiles vertex + fragment shaders synchronously (`:3250-3280`) with `getShaderParameter(COMPILE_STATUS)` / `getProgramParameter(LINK_STATUS)` — **blocking**.
- `render` loop at `:3321-3769` runs **unconditionally at display refresh (60 Hz)** even when paused; it `querySelector("video")` each frame (`:3337`), checks `readyState>=2` (`:3339`), uploads the frame (`:3356`), sets uniforms, draws, then `requestAnimationFrame(render)` (`:3769`). Only the uniform upload is dirty-gated (`uniformsDirtyRef`); texture upload + draw happen every frame.
- `initWebGL` `useLayoutEffect` deps `[hasGpu, initWebGL]` at `:3773-3785`; render loop `useEffect` deps `[webglReady, hasGpu]` at `:3787-3804`.

### 3.2 Supporting contexts (context multiplication)

| Context owner | `getContext` call |
|---|---|
| `GpuVideoWrapper` (per clip) | `gpu-video-wrapper.tsx:3236` `webgl` `preserveDrawingBuffer:true` |
| `TransitionEngine` (transitions) | `transition-engine.ts:96` `webgl2` `preserveDrawingBuffer:true` |
| `ColorGradingEngine` (grading) | `color-grading-engine.ts:426` `webgl2` |
| `WebGLBackend` (export/preview backend) | `backends/webgl.ts:787` `webgl2` `preserveDrawingBuffer:true` |

Browser limit is ~8-16 live contexts. Extra masked-effect layers (`video.tsx:1215`, each duplicating the `<video>` element muted) multiply contexts further.

---

## 4. Root Cause — Why It Lags Even on RTX 3050

### 4.1 #1 — Monster mega-shader (primary)

Single fragment program runs **all** effects with brute-force nested loops at **full source resolution** (`canvas.width = video.videoWidth` at `:3347-3350`, then CSS-downscaled to preview):

| Effect helper | Location | Cost per pixel |
|---|---|---|
| `applyGaussianBlur` | `:514-560`, loop `-15..15 × -15..15` | **up to 961 texture taps** (single-pass 2D; correct is separable ~60 taps) |
| `applyUnsharpMask` | `:612-629`, loop `-16..16 × -16..16` | **1,089 taps** |
| `gHSLCleanedMask` (HSL secondary mask box-blur) | `:1558-1573`, loop `-25..25 × -25..25`, each iteration recomputes `gHSLKeyMask` | **2,601 full HSL evaluations** |
| `applyCameraBlur` | `:491-508`, `13×13` | 169 taps |
| `applyDirectionalBlur` | `:565-597`, 41 samples | 41 taps |
| Lighting / other helpers | `:623-629`, `:497-498`, etc. | additional |

At 1080p (2M pixels) × 961 taps ≈ **2 billion texture fetches per frame, per clip**. At 4K (8.3M pixels) the cost is 4×. The shader is ~2,370 lines; ANGLE must unroll these loops into HLSL and the D3D compiler must optimize tens of thousands of instructions — per program, per clip.

### 4.2 #2 — Full-resolution, full-rate texture upload

`gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, video)` at `:3356` every RAF:

- 1080p ≈ 8 MB/frame → **~0.5 GB/s** at 60 Hz
- 4K ≈ 33 MB/frame → **~2 GB/s**
- Uses `texImage2D` (reallocation) every frame instead of `texSubImage2D` after first allocation.

### 4.3 #3 — Unconditional RAF loop

`animationRef.current = requestAnimationFrame(render)` at `:3769` even when paused / offscreen / nothing changed. No visibility or dirty-frame check. `container.querySelector("video")` on every frame adds DOM cost.

### 4.4 #4 — `preserveDrawingBuffer:true`

Disables browser double-buffer fast path, forces a full-frame copy per frame, blocks compositing optimizations (`gpu-video-wrapper.tsx:3236`).

### 4.5 #5 — Per-clip context + duplicated `<video>` elements

Each GPU clip = one context. Masked-effect stacking (`video.tsx:1215`, comment "At most 3 masked effects per clip") duplicates `<video>` elements that decode simultaneously → extra decoder instances + GPU command queues. Over the context cap → context loss / restore churn.

### 4.6 #6 — Drag amplification (secondary)

Sliders dispatch via `dispatchEditRaf = useRafThrottle(dispatchEdit)` (effect-controls-panel.tsx). Each RAF tick triggers store update → ~220 subscribers → React re-render of clip items → new `gpuEffects` array → new `uniforms` memo in `GpuVideoWrapper` → `uniformsDirty` → ~150 `getUniformLocation` + uniform uploads that frame (lines `3410-3715`). Secondary to §4.1-4.5 but adds main-thread churn.

### 4.7 Why the *whole laptop* hangs (not just the tab)

RTX 3050 laptops are hybrid (Optimus): compositor/decode often on iGPU, WebGL contexts on dGPU. The `2 GB/s uploads + billion-tap shader + cross-adapter copies` saturates PCIe and the GPU scheduler; the compositor starves → every window stutters. The driver can hit TDR (GPU timeout recovery) → system-wide freeze. Raw FLOPS do not help; it is bandwidth and architecture.

---

## 5. First-Timer-Only Analysis — Is Something Downloaded / Built Per New User?

### 5.1 Answer: no model is downloaded for WebGL effects — but a one-time per-browser build does happen

| Mechanism | First visitor | Repeat visitor | Evidence |
|---|---|---|---|
| **Shader compilation** | ANGLE + D3D compiler translate the ~2,370-line shader with unrolled loops (tens of thousands of HLSL instructions) **synchronously**; 1 core pegged for seconds to tens of seconds; first `drawArrays` also triggers driver pipeline build | **Shader disk cache hit** — Chrome's GPU shader cache (`GrShaderCache`/`GPUCache` in profile dir) serves the compiled D3D binary; link is near-instant | `gpu-video-wrapper.tsx:3250-3280` compiles synchronously; **no** `KHR_parallel_shader_compile` usage anywhere; no pre-warm at startup |
| **Preview segment cache** | Empty `OPFS`/`IndexedDB` → every frame runs the live mega-shader pipeline | Baked WebM segments reused → no live pipeline at all | `render/preview-cache/idb.ts`, `opfs-storage.ts`, `use-segment-cache.ts`; `video.tsx:1040-1048` fast path when `details.rendered === true` |
| **dGPU wake-up** | First WebGL context wakes discrete GPU, creates D3D device via ANGLE | Already awake | `gpu-video-wrapper.tsx:3236` first `getContext("webgl")` |
| **JS chunks / fonts** | Download on first load, then HTTP cache | Disk cache | `app/layout.tsx:1` `next/font/google` (Inter, Geist_Mono); service worker: none |

### 5.2 Inventory of real downloads (feature-triggered, not effect-triggered)

These answer "does the browser download anything before doing something":

| What | Size | Trigger | Source | Cached after |
|---|---|---|---|---|
| MediaInfo WASM | ~2.5 MB | first file import probe | `/mediainfo/MediaInfoModule.wasm` (`media/mediainfo-runtime.ts:12`, `media/probe/media-info-probe.ts:8-11` "lazy: fetched on first probe") | HTTP cache |
| FFmpeg.wasm core | ~32 MB | first export / mux | default `https://unpkg.com/@ffmpeg/core@0.12.9/dist/umd/ffmpeg-core.js` (`render/export/mp4-muxer.ts:34`); local copy in `public/ffmpeg/ffmpeg-core.js` | HTTP cache |
| MediaPipe `tasks-vision` WASM + `selfie_segmenter.tflite` | ~10 MB | **rotoscope auto-mask only** | `https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.18/wasm` + `https://storage.googleapis.com/mediapipe-models/.../selfie_segmenter.tflite` (`rotoscope/browser/worker-client.ts:26-28`) | HTTP cache |
| Whisper transcription | — | transcription | server-side Groq `whisper-large-v3` API (`power-word-detection/caption_engine/transcriber.py:14`) | — |
| Fonts | small | page load | self-hosted via `next/font` | HTTP cache |

**None of these fire when applying a WebGL effect.** So the Effect-panel first-timer lag is *not* a model download — it is the shader compilation + empty preview cache described above. The user's suspicion is therefore confirmed in spirit (one-time per-browser work) but corrected in mechanism.

### 5.3 Why shader cache matters so much here specifically

A normal shader compiles in milliseconds. This shader — because of the 31×31 and 51×51 unrolled loops plus heavy HSL math per iteration — produces an unusually large D3D bytecode with deep optimization passes. Chrome's disk cache hides this on repeat visits, which is exactly why testers who have visited before report "works fine" while new users report "hangs."

---

## 6. How to Reproduce / Verify

1. **First-visitor simulation:** open the app in a fresh Chrome profile (or clear `Chrome/GPUCache` in the profile dir), apply a Gaussian Blur effect, profile with DevTools → Performance → observe a long "Compile Shader" / "Link Program" task on the GPU process and a spike to 100% on one CPU core. Second load in the same profile shows no such task.
2. **Resolution test:** apply blur to a 4K clip vs a 720p proxy of the same clip — 4K should lag ~4× worse (confirms full-resolution rendering).
3. **Context count:** `chrome://gpu` → count active contexts; apply 3 masked effects to one clip → observe 4 `GpuVideoWrapper` contexts + transition/grading contexts.
4. **Preview cache:** clear `IndexedDB` + `OPFS` for the origin, reload — playback of the same timeline should stutter; after a background bake completes, the same timeline plays smoothly.

---

## 7. Approved Progressive Preparation Plan

The staged remediation for this issue is now governed by the frozen architecture in:

> **`system_INFO/Issues/WEBGL_PROGRESSIVE_PREPARATION_PLAN.md`** — Approved Architecture (2026-09-10)

That plan replaces the fix-order table below. **Do not treat the table as authoritative after 2026-09-10** — it is preserved here for historical context only.

### Approved decisions (frozen)

1. **Adaptive preview-resolution cap** — full resolution is the default; reduction only on sustained measured pressure, with hysteresis + cooldown, kill-switchable, never affects export.
2. **Shader parity gate: ≤1 LSB/channel** — golden fixtures per effect family vs the mega-shader reference; PSNR/SSIM are secondary diagnostics.
3. **`preserveDrawingBuffer` removal: test & remove with fallback** — isolated behind a flag; full cut-handoff regression suite (hard cuts, transitions, seeking, pause/resume); auto-revert on any stale/flicker regression; never blocks the other work.
4. **Extend existing systems, never replace** — `RenderQueue` (`render-queue.ts`), diagnostics (`raf-monitor.ts` / `diagnostics.ts` / `webgl-tracker.ts`), per-effect registries (`effect-executor.ts` / `backends/webgl.ts`), canonical grading math (`grading/shader-snippets.ts`), and segment bake infrastructure.

### Chunk sequence (with frozen acceptance criteria in the plan)

| Chunk | Title | Preservation rule |
|---|---|---|
| 0 | Measurement baseline | Zero behavior change — instrumentation only |
| 1 | Background scheduler (thin layer over RenderQueue) | No jobs auto-run until registered |
| 2 | Adaptive resolution cap | Flagged; export unaffected |
| 3 | Render-loop hygiene | Flagged; buffer removal behind fallback per Decision 3 |
| 4 | Shader split (flagged) | Old mega-shader kept as default until parity gate passes |
| 5 | Progressive preparation + demand hooks | User-requested work always preempts |
| 6 | Progressive baking trigger | Routed through same scheduler; brake-gated |
| 7 | Cold-start torture test + docs | Fresh profile + cold GPU cache + Optimus RTX + 4K + empty caches |

Details, design rationale, and per-chunk acceptance criteria live in the plan. Implementation Results are appended there per chunk — the criteria are never rewritten to make results appear to pass.

<details>
<summary>Historical fix-order table (superseded — preserved for reference)</summary>

| # | Fix | File(s) | Effect |
|---|---|---|---|
| 1 | Render at preview resolution (display size × DPR, capped) | `gpu-video-wrapper.tsx:3347-3350` | 4-16× pixel reduction |
| 2 | Separable blur — split Gaussian/Unsharp into H + V passes | `gpu-video-wrapper.tsx:514-560`, `:612-629` | 961→~60 taps/pixel |
| 3 | Pause RAF when idle — skip texImage2D+draw when paused | `gpu-video-wrapper.tsx:3321-3769` | eliminate 60 Hz waste |
| 4 | Remove `preserveDrawingBuffer:true` | `:3236` | restore double-buffer fast path |
| 5 | Share one WebGL context; deduplicate `<video>` per masked layer | `video.tsx:1148/1215`, `gpu-video-wrapper.tsx:3236` | stay under context cap |
| 6 | Pre-warm shader at app idle / KHR_parallel_shader_compile | `gpu-video-wrapper.tsx:3250-3280` | hide first-visitor compile stall |
| 7 | Cache `getUniformLocation` at init | `:3410-3715` | reduce dirty-frame cost |
| 8 | Precompute HSL mask to a small texture | `:1558-1573` | eliminate worst-case mask path |

</details>

---

## 8. References — Exact Source Locations

- `video-editor/src/features/editor/render/gpu-video-wrapper.tsx:198` `FRAGMENT_SHADER` start; `:514` gaussian; `:612` unsharp; `:1558` `gHSLCleanedMask`; `:3236` `preserveDrawingBuffer`; `:3250` compile; `:3356` `texImage2D`; `:3769` `requestAnimationFrame`
- `video-editor/src/features/editor/player/items/video.tsx:1048` `useGpu` gate; `:1148` / `:1215` / `:1273` `GpuVideoWrapper` mounts
- `video-editor/src/features/editor/panels/effect-controls-panel.tsx:848` `EffectControlsPanel`; RAF-throttled dispatches
- `video-editor/src/features/editor/render/transition-engine.ts:96` `preserveDrawingBuffer:true` (transitions)
- `video-editor/src/features/editor/render/color-grading-engine.ts:426` `webgl2` context
- `video-editor/src/features/editor/render/backends/webgl.ts:787` `webgl2` `preserveDrawingBuffer:true`
- `video-editor/src/features/editor/render/preview-cache/idb.ts`, `opfs-storage.ts` — persistent segment cache
- `video-editor/src/features/editor/render/webgl-tracker.ts` — GL call tracking / `checkedTexImage2D`
- `video-editor/src/app/layout.tsx:1` — `next/font/google` fonts
- `video-editor/src/features/editor/rotoscope/browser/worker-client.ts:26-28` — MediaPipe CDN URLs
- `video-editor/src/features/editor/render/export/mp4-muxer.ts:34` — FFmpeg.wasm CDN default

---

*This file is the canonical record of the WebGL effect lag investigation. Keep it alongside `system_INFO/PREVIEW_PLAYBACK_ARCHITECTURE_AUDIT.md` and `system_INFO/Issues/WEBGL_PROGRESSIVE_PREPARATION_PLAN.md`.*
