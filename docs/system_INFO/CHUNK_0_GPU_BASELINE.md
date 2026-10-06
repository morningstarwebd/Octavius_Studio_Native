# Chunk 0 — GPU Cold-Start Baseline

> **Purpose:** Control group for every subsequent chunk.  
> **Rule:** Zero behavior change — instrumentation only.  
> **Companion:** `system_INFO/Issues/WEBGL_PROGRESSIVE_PREPARATION_PLAN.md` § Acceptance Criteria (Chunk 0)  
> **Source of stall:** `video-editor/src/features/editor/render/gpu-video-wrapper.tsx:198-2570` (~2,370-line fragment shader) and its synchronous compile/link path (`:3250-3280`).

---

## What Chunk 0 Instruments (zero behavior change)

| Question | Event type emitted | Where | How to read |
|---|---|---|
| How long does `compileShader()` take? | `gpu-shader-compile-timing` + `gpu-wrapper-init-timing.vsCompileMs` / `fsCompileMs` | `gpu-video-wrapper.tsx:3250-3265` (VS/FS timed), `webgl-tracker.ts:checkedCompileShader` (all contexts) | `diagnostics.getTimeline()` or console at `BASIC` level; also `window.__gpuWrapperLastInitTiming` |
| How long does `linkProgram()` take? | `gpu-program-link-timing` + `gpu-wrapper-init-timing.linkMs` | `gpu-video-wrapper.tsx:3270-3279`, `webgl-tracker.ts:checkedLinkProgram` | same |
| Which shader/program stalls? | `gpu-shader-compile-long` / `gpu-program-link-long` / `gpu-wrapper-init-long` (emitted when >50 ms) + `fsSourceChars` / `vsSourceChars` | same | filter timeline for `*-long` |
| What happens on the first draw? | `gpu-wrapper-first-draw` (first successful `drawArrays` after `webglReady`) | `gpu-video-wrapper.tsx:3797-3812` | `renderMs`, `timeSinceInitMs`, `canvasWidth/Height`, `effectCount` |
| Cold-start frame-time distribution? | `raf-monitor` loop `gpu-wrapper` (p50/p95/max, sliding window 120 frames) + `gpu-wrapper-slow-frame` (when `renderMs>16`) | `raf-monitor.ts` + `gpu-video-wrapper.tsx:3816-3830` | `diagnostics` snapshot `rafLoops.gpu-wrapper` or `rafMonitor.getAllMetrics()["gpu-wrapper"]`; periodic `raf-stats` at `VERBOSE` |
| Clean-profile vs subsequent? | Compare two sessions: fresh profile (cleared `GPUCache`) vs same profile second load | — | `sessionId` in timeline distinguishes sessions; `gpu-wrapper-init-timing` `fsCompileMs`/`linkMs` drops on second load if shader disk cache hit |

All emits are **read-only** — no branching, no early returns added, no resolution or scheduling changes. The only new runtime cost is `performance.now()` pairs and `diagnostics.emit` (circular buffer, 200 events).

---

## How to Capture the Baseline (manual steps)

### A. Cold (first-visitor) run

1. **Fresh profile:** Chrome → `⋮` → Settings → `People` → Add person, or launch with `--user-data-dir=/tmp/fresh-profile`. Alternatively clear `…/Chrome/User Data/Default/GPUCache` and `…/ShaderCache` (close Chrome first).
2. **Open the editor** with `?diag=VERBOSE` (or `FULL` for draw-call counts):
   ```
   http://localhost:3000/?diag=VERBOSE
   ```
   Keep DevTools → Performance tab ready, but do **not** start recording yet.
3. **Wait for UI to become usable** (Stage 0 per the plan) — do not apply an effect yet.
4. **Apply a WebGL effect** (e.g. Gaussian Blur) to a clip. This mounts `GpuVideoWrapper` and triggers `initWebGL`.
5. Immediately after the effect appears (or the hang subsides), open DevTools Console and run:
   ```js
   // Last init timing (most recent GpuVideoWrapper mount)
   copy(window.__gpuWrapperLastInitTiming)
   // Full timeline (filter for gpu-*)
   diagnostics.getTimeline().filter(e => e.type.startsWith("gpu-"))
   // RAF distribution
   // (import in console via the app's exposed rafMonitor if available, or read from diagnostics snapshot)
   diagnostics.getTimeline().filter(e => e.type === "raf-stats")
   ```
6. **Performance profile (optional but recommended for ms-level proof):**
   - DevTools → Performance → Record → re-apply the effect → Stop → Save `chunk0-cold.cpuprofile`.
   - Look for `compileShader` / `linkProgram` / `getShaderParameter` on the main/renderer thread and GPU process.

### B. Warm (repeat-visitor) run

1. **Same profile**, reload the page (do **not** clear `GPUCache`), re-apply the same effect.
2. Capture the same three artifacts (`__gpuWrapperLastInitTiming`, `gpu-*` timeline, `chunk0-warm.cpuprofile`).
3. **Delta:** `fsCompileMs` and `linkMs` should drop from seconds (cold) to low ms (warm) if the shader disk cache is hit — that delta is the first-visitor stall.

### C. Automated capture (CI / scripted)

```js
// After applying the effect, export the diagnostics report (downloads JSON)
diagnostics.exportReport() // → diagnostics-<sessionId>.json
// The JSON contains timeline (with all gpu-* events), snapshot, rafLoops, longTasks
```

Save the two JSONs as:

```
system_INFO/baselines/chunk0-cold-<date>-<gpu>.json
system_INFO/baselines/chunk0-warm-<date>-<gpu>.json
```

---

## Baseline Template — Fill After Capture

Copy this table into the session's baseline note and fill with measured values:

### Session metadata

| Field | Cold | Warm |
|---|---|---|
| Date |  |  |
| Chrome version |  |  |
| OS / GPU / driver |  |  |
| `diag` level | `VERBOSE` | `VERBOSE` |
| Media used (resolution, codec) |  |  |
| Effect applied | Gaussian Blur (or: ___) | same |
| `sessionId` |  |  |

### Init timing (`gpu-wrapper-init-timing`)

| Metric | Cold | Warm | Notes |
|---|---|---|---|
| `getContextMs` |  |  | `getContext("webgl", {preserveDrawingBuffer:true})` |
| `vsCompileMs` |  |  | vertex shader, `VERTEX_SHADER.length` chars |
| `fsCompileMs` |  |  | **fragment mega-shader**, `FRAGMENT_SHADER.length` chars (~2,370 lines) — the stall |
| `linkMs` |  |  | `linkProgram` |
| `totalInitMs` |  |  | wall time `initWebGL` entry → `setWebglReady` |
| `fsSourceChars` |  |  | should be identical both runs |
| `linkStatus` / `fsStatus` |  |  | `true` if compile/link succeeded |

### First draw (`gpu-wrapper-first-draw`)

| Metric | Cold | Warm |
|---|---|---|
| `renderMs` (first draw) |  |  |
| `timeSinceInitMs` |  |  |
| `canvasWidth × canvasHeight` |  |  |
| `effectCount` at first draw |  |  |

### Frame-time distribution (`rafMonitor` loop `gpu-wrapper`, window 120)

| Metric | Cold | Warm |
|---|---|---|
| p50 (ms) |  |  |
| p95 (ms) |  |  |
| max (ms) |  |  |
| `worstSpike` |  |  |
| `missedFrames / totalFrames` |  |  |

Also note: `gpu-wrapper-slow-frame` count (frames >16 ms) in the first 5s after effect apply.

### Cross-check (answers the 6th question)

| Comparison | Observation |
|---|---|
| `fsCompileMs` cold vs warm |  |
| `linkMs` cold vs warm |  |
| `totalInitMs` cold vs warm |  |
| p95 frame time cold vs warm |  |
| Long-task count (`long-task` events) cold vs warm |  |

If cold `fsCompileMs`/`linkMs` is orders of magnitude larger than warm, the shader disk cache is confirmed as the first-visitor mechanism.

---

## Where to Persist Results

- **Per-session JSONs:** `system_INFO/baselines/` (git-ignored `*.cpuprofile` may be stored alongside; keep JSONs for diffing).
- **Summary note:** Append a dated entry to `system_INFO/Issues/WEBGL_PROGRESSIVE_PREPARATION_PLAN.md` § Implementation Results → Chunk 0, and link to the JSONs from `CHUNK_0_GPU_BASELINE.md` addendum below.

---

## Addenda — Baselines Captured

> Append dated entries here. Do not edit the template above.

- _No baselines captured yet — fill after first cold/warm runs._

---

*Chunk 0 is instrumentation only. If this file is updated with numbers, the plan's frozen acceptance criteria in `WEBGL_PROGRESSIVE_PREPARATION_PLAN.md` must not be rewritten to match them.*
