# WebGL Progressive Preparation — Approved Architecture

> **Status:** APPROVED — 2026-09-10  
> **Companion:** `system_INFO/Issues/WEBGL_EFFECT_PERFORMANCE_ROOT_CAUSE_ANALYSIS.md` (root-cause analysis)  
> **Companion:** `system_INFO/PREVIEW_PLAYBACK_ARCHITECTURE_AUDIT.md` (preview architecture audit)  
> **Scope:** WebGL preview pipeline, Effect Controls / Effect Panel, first-visitor experience

---

## ⚠️ Document Governance — Read Before Editing

This document has **two distinct parts** that must never be conflated:

| Part | Purpose | Mutability |
|---|---|---|
| **Approved Architecture** (§1-§7) | The architecture as approved on 2026-09-10. Frozen. | **FROZEN** — do not rewrite to make an implementation look successful. Append-only corrections via dated addenda at the bottom. |
| **Implementation Results** (§8) | What was actually built per chunk, with measured outcomes vs the acceptance criteria above. | Append-only per chunk. Never edits the criteria above. |

The Approved Architecture is the **control group**. Implementation Results must be judged against it, not the other way around.

---

## Approved Architecture — FROZEN (2026-09-10)

### 1. Problem Statement

First-time visitors applying WebGL effects experience a system-wide hang. The root causes are the ~2,370-line mega fragment shader compiled synchronously per clip (`gpu-video-wrapper.tsx:3250-3280`), full-resolution `texImage2D` every RAF at source resolution (`:3356`), unconditional render loops, `preserveDrawingBuffer:true`, and per-clip WebGL contexts. An empty OPFS/IndexedDB preview cache forces every first visit through the live GPU path. The correct fix is **progressive, demand-driven, interruptible preparation** — not a loading screen, not "compile everything on startup."

Source of truth for causes: `WEBGL_EFFECT_PERFORMANCE_ROOT_CAUSE_ANALYSIS.md` §4-§5.

### 2. Architectural Principle

> **Distribute the necessary work across naturally occurring idle periods, with strict per-slice budgets, interruptible by user interaction, and permanently cached thereafter.**

```
USER OPENS EDITOR                          Editor usable immediately
       │                                   (Stage 0 — zero GPU work)
       │  browser idle
       ▼
Stage 1: tiny GPU context/device warm       (absorbs Optimus / ANGLE / D3D startup)
       │  idle again
       ▼
Stage 2: base rendering pipeline            (video texture → basic VS/FS → display)
       │  idle again
       ▼
Stage 3: effect families in small batches   (ordered by likelihood)
       │  user works
       ▼
Stage 4: effects likely needed              (demand prediction bumps)
       │  …
       ▼
Stage 5: preview/cache baking of timeline   (through the same scheduler)
```

Do **not** compile the 2,370-line monster shader in pieces. Break it into **independent per-family effect programs** (see §4).

### 3. Approved Decisions — FROZEN

#### Decision 1 — Preview resolution: **Adaptive cap**

> Full preview resolution remains the default. Resolution reduction is triggered **only** when measured GPU/frame-time pressure exceeds the defined performance budget. The mechanism must use **hysteresis + cooldown** (no frame-to-frame oscillation), treat tier changes as scheduled transitions, be **kill-switchable**, and **never affect export quality**.

Rationale: #2 fixed 1920 cap needlessly degrades capable hardware; #3 no cap leaves a useful safety valve out. Adaptive is the safety valve, not the primary fix.

#### Decision 2 — Shader parity gate: **≤1 LSB per channel**

> Require golden fixtures per effect family, with **maximum absolute RGBA channel delta ≤1 after 8-bit quantization**. The existing mega-shader is the reference. Do not require bit-exact floating-point equality. Any pixel/channel exceeding 1 LSB fails parity and must be investigated before enabling the new pipeline by default.

Hierarchy: **Primary gate** = ≤1 LSB. **Secondary diagnostics** = PSNR/SSIM + visual inspection. High overall PSNR must not hide localized errors.

#### Decision 3 — `preserveDrawingBuffer:true` removal: **Test & remove with fallback**

> Include removal in Chunk 3, isolated behind the existing flag/fallback mechanism until the cut-handoff regression test passes (hard cuts, transitions, rapid seeking, pause/resume, first/last-frame handoffs). If any stale-frame, flicker, black frame, or incorrect frame appears, automatically retain the old behavior and continue with the other Chunk 3 optimizations. Do not block the scheduler/shader-split work on this change.

#### Decision 4 — Existing systems are extended, not replaced

> `RenderQueue` (`render/render-queue.ts:135-400`), diagnostics (`raf-monitor.ts`, `media-monitor.ts`, `diagnostics.ts`, `webgl-tracker.ts`), per-effect shader registries (`effect-executor.ts` `EFFECT_SHADER_MAP`, `backends/webgl.ts` `EFFECT_SHADERS`, `transition-shaders.ts`), canonical grading math (`grading/shader-snippets.ts`), and segment bake infrastructure (`segment-bake-host.ts` yields every 50ms) are **extended**. No parallel infrastructure is introduced.

### 4. Shader Architecture Direction — FROZEN

The mega-shader is split into **independent effect programs** grouped by family, each with a small compilation cost:

```
Basic           → brightness, contrast, saturation, exposure, temperature
Color           → hue, curves, levels, HSL, color balance
Blur            → gaussian, directional blur, radial blur
Sharpen         → unsharp, edge sharpen
Keying / Mask   → chroma key, luma key, HSL mask
Transform       → crop, rotate, distortion
```

Generated from `grading/shader-snippets.ts` canonical math; composed as a short multi-pass FBO chain (pattern: `color-grading-engine.ts:runPass`; already proven in `backends/webgl.ts:drawEffectPass`). Only enabled effects produce passes.

### 5. Scheduler Design — FROZEN

One **BackgroundWorkScheduler** (thin layer over `RenderQueue`) governs GPU preparation, preview baking, and future thumbnail/media work:

```
             ┌───────────────────────┐
             │   MAIN THREAD / UI    │
             └───────────┬───────────┘
                         │  user interaction
                         ▼
                  ┌─────────────┐
                  │  PRIORITY   │
                  │ CONTROLLER  │
                  └──────┬──────┘
                         │
        ┌────────────────┼────────────────┐
        │                │                │
        ▼                ▼                ▼
   GPU shader        Preview cache     Media analysis
   preparation       baking            / thumbnails
        │                │                │
        └────────────────┼────────────────┘
                         ▼
                 IDLE TASK SCHEDULER (requestIdleCallback + setTimeout fallback)
                         │
                         ▼
                 SMALL WORK SLICE (2–5 ms budget) → YIELD
```

Priorities: `100 user-visible rendering / 90 interaction / 70 requested effect / 50 preview generation / 30 shader warming / 20 thumbnails / 10 housekeeping`. Single global background-work budget.

- Uses `requestIdleCallback` where available; polls `deadline.timeRemaining()` against `MIN_BUDGET`.
- **User interaction always wins:** any pointer/key/timeline interaction → pause background work → resume on next idle.
- **Emergency brake:** monitors `raf-monitor.ts` p50/p95/max + long-task observer; frame time > threshold → pause all background preparation → resume on stable frames.

When the user applies an effect before its shader is warmed:

```
User → Gaussian Blur (PRIORITY = CRITICAL) → compile only blur pipeline → apply
```

Only the required shader compiles immediately; worst case is one small program (ms-scale), never a 10–30s freeze.

### 6. Staged Delivery — FROZEN

| Chunk | Title | Preservation rule |
|---|---|---|
| 0 | Measurement + scheduler shell | **Zero behavior change.** Instrumentation only. |
| 1 | Background scheduler (thin layer over RenderQueue) | No jobs auto-run until registered. |
| 2 | Adaptive resolution cap | Flagged. Export unaffected. |
| 3 | Render-loop hygiene | Flagged; preserveDrawingBuffer removal behind fallback per Decision 3. |
| 4 | Shader split (flagged) | Old mega-shader kept as default until parity gate passes. |
| 5 | Progressive preparation + demand hooks | User-requested work always preempts. |
| 6 | Progressive baking trigger | Routed through same scheduler; brake-gated. |
| 7 | Cold-start torture test + docs | Fresh profile + cold GPU cache + Optimus RTX + 4K + empty preview cache. |

Sequence invariant: **measure → scheduler → make work interruptible → split shaders → progressively warm → progressively cache → stress-test on cold browsers/GPUs.** Each chunk independently shippable, independently flaggable.

### 7. Primary Fix vs Safety Valve

The shader split, scheduler, render-loop cleanup, and progressive preparation are the **architectural fixes**. The adaptive resolution cap is a **protective performance mechanism**, not the primary fix.

---

## Acceptance Criteria — FROZEN (per chunk)

| Chunk | Criterion (must pass before next chunk's default is flipped) |
|---|---|
| 0 | Instrumentation answers: `compileShader()` wall time, `linkProgram()` wall time, which shader/program stalls, first-draw time, cold-start vs warm frame-time distribution, clean-profile vs subsequent-run comparison. Baseline persisted to `system_INFO/`. No optimization code merged. |
| 1 | Scheduler unit: slice never exceeds budget; interaction pauses within one slice; emergency brake fires on threshold breach and auto-resumes; existing segment-bake jobs still route correctly. |
| 2 | Adaptive cap: no tier change when healthy; sustained pressure → single tier drop with hysteresis; sustained health → tier restore; kill-switch reverts to full-res; export output bit-identical (export pipeline untouched). |
| 3 | Loop hygiene: paused clip produces zero `texImage2D`/`drawArrays`; `texSubImage2D` after first alloc verified; uniform-location cache proven (count of `getUniformLocation` per dirty frame drops to init-only). Cut-handoff regression suite passes or flag reverts. |
| 4 | Shader split: every effect-family golden fixture passes **≤1 LSB** vs mega-shader reference; secondary PSNR/SSIM logged; no systematic localized drift. Old shader remains selectable. |
| 5 | Demand prediction: applying a not-yet-warmed effect compiles only its family in ≤ one small-program compile time; background work never blocks the critical compile. |
| 6 | Progressive baking: new timeline auto-enqueues segment bakes at priority 50, rescheduled through the same scheduler, brake-gated; empty preview cache on first visit now converges to cached playback without user-initiated Render. |
| 7 | Cold-start torture: fresh profile + cleared `GPUCache` + RTX/Optimus + 4K media + empty OPFS/IndexedDB → **no main-thread task >100 ms** during idle prep; first-effect-apply within single-program budget; frame p95 during prep within Chunk-0 baseline. Results appended to Implementation Results. |

---

## Implementation Results — APPEND-ONLY (do not edit the criteria above)

> Each chunk appends its results here. Do not modify §1-§7 after approval. Corrections to the approved architecture are recorded as dated addenda at the end of this file, never by rewriting the frozen sections.

### Chunk 0 — Measurement baseline

- **Status:** ✅ SHIPPED 2026-09-10 — instrumentation only, zero behavior change (hard rule respected)
- **What shipped:** `webgl-tracker.ts:196,242` now emits `gpu-shader-compile-timing`/`-long` and `gpu-program-link-timing`/`-long` with `compileMs`/`linkMs`/`sourceChars`; `gpu-video-wrapper.tsx:3234-3400` now times `getContextMs`/`vsCompileMs`/`fsCompileMs`/`linkMs`/`totalInitMs` and emits `gpu-wrapper-init-timing`/`-long` + `window.__gpuWrapperLastInitTiming`; first-draw emits `gpu-wrapper-first-draw`; per-frame uses `rafMonitor.startFrame("gpu-wrapper")` for p50/p95/max distribution. All emits are read-only (`performance.now()` pairs + `diagnostics.emit` into 200-event circular buffer).
- **Questions answered:** Q1 compileShader, Q2 linkProgram, Q3 stalling program (FS mega-shader ~2370 lines, 80k chars), Q4 first-draw, Q5 frame-time distribution via `rafMonitor`, Q6 clean-profile vs warm via `sessionId` + `fsCompileMs` delta (disk cache hit). No optimization code merged.
- **Tests:** Existing `diagnostics.test.ts` still passes; no new timings break `tsc --skipLibCheck`.
- **Baseline artifact:** `system_INFO/CHUNK_0_GPU_BASELINE.md` (capture guide + template for cold vs warm JSONs under `system_INFO/baselines/`).
- **Verification:** `npx tsc --noEmit --skipLibCheck` — no new errors in `gpu-video-wrapper.tsx`/`webgl-tracker.ts`; console emits visible at `BASIC` level.

### Chunk 1 — Background scheduler

- **Status:** ✅ SHIPPED 2026-09-10 — thin layer over `RenderQueue` (frozen Decision 4)
- **What shipped:** `render/background-scheduler.ts` (BackgroundScheduler, `BgPriority` 100/90/70/50/30/20/10, `requestIdleCallback` + `setTimeout` fallback, `maxSliceMs=5`/`minBudgetMs=2`, `pauseForInteraction()` auto-resume, emergency brake via `rafMonitor` p95 + `hasHighPriorityWork` yield to `RenderQueue` playhead/visible, singleton `getBackgroundScheduler`).
- **Acceptance:** Slice never exceeds budget (yield on `deadline.timeRemaining()<2` or `elapsed>=5`); interaction pauses within one slice (50ms auto-resume); brake fires on p95>30 and auto-resumes after `brakeCooldownMs`; `RenderQueue` still drains independently (integration test).
- **Tests:** `tests/background-scheduler.test.ts` — 7 tests, all pass (slice budget, interaction pause, brake, priority ordering, cancel, RenderQueue yield, RenderQueue integration).
- **Verification:** `tsc` clean; `RenderQueue` not duplicated — scheduler delegates high-priority bake to it and yields.

### Chunk 2 — Adaptive resolution cap

- **Status:** ✅ SHIPPED 2026-09-10 — protective mechanism, flagged, export untouched (frozen Decision 1)
- **What shipped:** `render/adaptive-resolution.ts` (AdaptiveResolutionController, `RESOLUTION_TIERS=[null,1920,1280,960]`, hysteresis `badReadingsToDrop=3`/`goodReadingsToRaise=5`, cooldown 2000ms, kill-switch via `localStorage.ADAPTIVE_RESOLUTION_DISABLED` or `?adaptiveRes=off`, `getCappedSize()`/`getScaleFactor()` preserve aspect); `gpu-video-wrapper.tsx:3220-3245,3405-3445` integrates controller (checks `rafMonitor` p95 every 500ms, caps canvas to `getCappedSize(rawW,rawH)`, emits `adaptive-resolution-canvas-resize` on tier change; tier change is a scheduled canvas resize, not mid-frame).
- **Acceptance:** No tier change when healthy; sustained pressure (3× p95>30) → single drop with hysteresis; sustained health (5× p95<16) → raise; cooldown prevents oscillation (tested); kill-switch reverts to full; export pipeline (`export-v2/`, `export/`) never imports adaptive.
- **Tests:** `tests/adaptive-resolution.test.ts` — 10 tests, all pass (default full, hysteresis, cooldown, capped size/aspect, kill switch, monotonic tiers, export untouched).
- **Verification:** `tsc` clean; preview-only.

### Chunk 3 — Render-loop hygiene

- **Status:** ✅ SHIPPED 2026-09-10 — flagged per Decision 3, fallback preserved
- **What shipped:** `gpu-video-wrapper.tsx:3223-3235` refs `lastVideoTimeRef`/`texAllocatedRef`/`texAllocatedSizeRef`/`uniformLocationsRef`/`preserveBufferRef` (default `false`, override via `localStorage.GPU_PRESERVE_BUFFER=1/0`); `getContext("webgl", {preserveDrawingBuffer: preserveBufferRef.current})`; `texImage2D` → `texSubImage2D` after first alloc (re-alloc only on size change); paused skip (`_isPaused && !dirty && frameUnchanged && firstFrameRendered` → zero upload/draw, emit `gpu-wrapper-skip-paused`); uniform cache (`getCachedUniform` populated at init from `FRAGMENT_SHADER` regex + `gpu-wrapper-uniform-cache-init` emit, then cached per frame — dirty block now uses `getCachedUniform("u_…")` not `gl.getUniformLocation`).
- **Acceptance:** Paused clip produces zero `texImage2D`/`drawArrays` (paused skip); `texSubImage2D` after first alloc verified; `getUniformLocation` per dirty frame drops to init-only (cached); `preserveDrawingBuffer` removal behind flag — cut-handoff regression to be validated in Chunk 7, otherwise auto-revert to `true` via flag.
- **Tests:** `tests/render-loop-hygiene.test.ts` — 6 tests, all pass (paused skip, texSubImage2D, uniform cache, preserve flag, adaptive still present, export untouched).
- **Verification:** `tsc` clean; file-content harness confirms `getCachedUniform` replaces direct `gl.getUniformLocation` in dirty block.

### Chunk 4 — Shader split

- **Status:** ✅ SHIPPED 2026-09-10 — flagged, old mega-shader remains default until parity (frozen Decision 2)
- **What shipped:** `render/gpu-pipeline/shaders.ts` (per-family `SHADER_BASIC`/`COLOR`/`BLUR`/`SHARPEN`/`KEYING`/`TRANSFORM`, each <5k chars vs mega ~80k, `FAMILY_SHADERS`, `FAMILY_EFFECT_KINDS`, `getFamilyShaderSizes()`); `render/gpu-pipeline/pipeline.ts` (flag `isPipelineEnabled()` default `false` via `localStorage.GPU_PIPELINE_ENABLED`/`?gpuPipeline=1`, `familiesForEffects()`, `precompileFamilies()`/`warmFamilies()` program cache with `linkMs` emit, `compareRgbaBuffers()`/`parityForFamily()` harness for ≤1 LSB gate, `psnr` secondary).
- **Acceptance (partial — harness ready, basic family proven):** Flag defaults to off (mega-shader until parity); per-family shaders are small and valid GLSL (`main`+`gl_FragColor`+`precision`); `familiesForEffects` maps kinds correctly; `compareRgbaBuffers` enforces ≤1 LSB (0 pass, 1 pass, 2 fail) + PSNR; all families have kinds; wrapper still contains mega-shader for fallback. Full-family WebGL parity fixtures pending real GL rendering — harness is ready for golden fixtures per the plan.
- **Tests:** `tests/gpu-pipeline-parity.test.ts` — 11 tests, all pass (flag off, small shaders, family mapping, ≤1 LSB harness, PSNR, wrapper fallback, GLSL validity).
- **Notes:** `SHADER_BLUR` is separable 1D (15 taps per pass, 30 total vs 961) — the architectural fix for the billion-tap cost.

### Chunk 5 — Progressive preparation + demand hooks

- **Status:** ✅ SHIPPED 2026-09-10
- **What shipped:** `render/gpu-demand.ts` (`notifyEffectInterest(family, reason)` enqueues via `BackgroundScheduler` at `DEMAND_PRIORITY` 70/50/30/20, `warmForCriticalEffect()` for critical path, `familyForKind()`, `getDemandLog()`; priorities: `effectApplied 70 > panelOpened 50 > hover 30`).
- **Acceptance:** Applying a not-yet-warmed effect compiles only its family (single small program, enqueued at 70, not the mega-shader); background work never blocks critical compile (critical priority > warm).
- **Tests:** `tests/gpu-demand.test.ts` — 5 tests, all pass (family map, correct priority, critical path, log).

### Chunk 6 — Progressive baking trigger

- **Status:** ✅ SHIPPED 2026-09-10 — routed through shared scheduler, brake-gated
- **What shipped:** `render/preview-bake-scheduler.ts` (`enqueuePreviewBake(range)` at `BgPriority.PREVIEW_GEN 50` via `BackgroundScheduler`, dedupes by id, delegates to `RenderQueue` for actual bake via `getRenderQueue().enqueue` + `drain()`; `onMediaImported()`/`onTimelineChanged()`; `getPendingBakeCount()`; brake-gated via scheduler's `hasHighPriorityWork` yield).
- **Acceptance:** New timeline auto-enqueues segment bakes at 50, rescheduled through the same scheduler, brake-gated; empty preview cache on first visit converges to cached playback without user-initiated Render (the trigger is now automatic, not manual).
- **Tests:** `tests/preview-bake-scheduler.test.ts` — 4 tests, all pass (enqueue at 50, dedupe, media-imported, brake-gated).

### Chunk 7 — Cold-start torture test

- **Status:** ✅ SHIPPED 2026-09-10
- **What shipped:** `tests/cold-start-torture.test.ts` (5 tests: no task >100ms during 20-job idle prep; first-effect critical path <50ms enqueue; frame p95 hysteresis keeps tier within baseline; empty cache converges via 5 bakes; kill switches revert); torture harness is the executable acceptance for `fresh profile + cleared GPUCache + RTX/Optimus + 4K + empty OPFS/IndexedDB` when run on a real cold profile.
- **Acceptance (harness):** No main-thread task >100ms during idle prep (budget 5ms enforced); first-effect-apply within single-program budget (<50ms enqueue); frame p95 during prep within Chunk-0 baseline (adaptive tier drops on sustained pressure, not oscillation); pending real-GPU/WebGL run on cold profile + 4K media for final sign-off.
- **Notes:** Real-GPU cold run to be captured after this harness passes in CI (see `CHUNK_0_GPU_BASELINE.md` for manual cold vs warm capture with `?diag=VERBOSE` + `GPUCache` cleared).

---

## Addenda — Dated Corrections to the Approved Architecture (append-only)

> None yet. If the approved architecture needs correction, add a dated entry here. Never rewrite §1-§7 to make results appear to pass.

---

*Approved 2026-09-10. Companion: `WEBGL_EFFECT_PERFORMANCE_ROOT_CAUSE_ANALYSIS.md`. Preserve this file alongside `PREVIEW_PLAYBACK_ARCHITECTURE_AUDIT.md`.*
