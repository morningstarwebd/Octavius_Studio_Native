# Octavius Studio — Native Preview: Complete Session Handoff

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical document. The audible preview authority is now the native `AudioSession` (`rust/engine/crates/octavius-playback/src/audio_session.rs`): render worker → 128-frame blocks → SPSC ring (default 2048 f ≈ 42.7 ms @ 48 kHz) → zero-DSP cpal callback. The Web Audio / "preview-mixer" path this document describes is dev/test-only. Specifically:
> - **N27 remains OPEN.** The legacy render-once `CpalSink` — the path the 8328 ms / 710 ms logs came from — is still wired into `state.audio`, still drift-corrected by the playback clock (`playback_clock.rs:368-383`), and **its callback is not real-time safe** (per-callback `Vec` alloc + blocking `state` mutex, `audio_sink.rs:511, :458`). Fix direction is the AudioSession path.
> - The recorded audio numbers in this document (2.6 s whole-project mix of the 18.22 s fixture; "audio play issued 8328 ms after intent") are from that single fixture, **hardware unrecorded**; no newer audio cost measurement exists.
> - `batch_2b_stage_b_streaming_benchmark` (`audio_session.rs:5187-5317`) prints per-block µs / ring pressure / underruns but **its output was never archived anywhere**; the underrun counter (`StreamStats.underruns`) has never been persisted; A/V drift has never been measured on any hardware.
> - Anywhere this document says "Web Audio preview" or implies a threaded Web Audio graph, read "native AudioSession is live; TS mirror is dev/test-only".

**Written:** 21 Oct 2026
**Repo:** `D:\Octavius_Studio_Native` (Windows, PowerShell, Tauri + React/Next + Rust)
**Baseline commit:** `534fd988` → **HEAD `681218af`** → **179 commits** → **167 files**
**Uncommitted right now:** 18 modified + 8 new = **26 files**, +1 043 / −29

---

## 0. Read this first — the one-paragraph version

This session took the Octavius Studio desktop app from "the native preview
stutters and the plan is a 620-line spec" to "the native preview's correctness
defects are fixed and covered by tests, the stutter's causes are diagnosed with
evidence, and there is now an opt-in instrument that MEASURES the preview
pipeline instead of guessing at it." It happened in three phases:

1. **The implementation pass** — 179 commits executing clusters **C0–C13** of
   `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md`, fixing every
   *correctness* defect the spec named (live-decode classification, frame
   identity, provider/cursor ownership, failure gates, transition contracts and
   shape parity, effect controls, colour grading, GPU bounds, the dispatch
   authority, timeline defects, asset scoping) plus **21 new findings (N1–N21)**
   discovered while reconciling the spec against the actual tree.
2. **The stutter investigation** — reading the user's terminal + console logs
   against the code, which **corrected the external analysis** (its central
   claim was wrong), found the **audio-mix / main-thread / presentation**
   coupling, and added findings **N22–N28**.
3. **The measurement instrument (C15)** — a canonical performance schema in
   `ner-protocol`, per-frame samples from both the preview and export paths,
   resource-lifecycle counters, a deterministic verdict, a UI panel, and a JSON
   export, so the *next* round of optimisation is driven by numbers.

Everything is **uncommitted**. The full gates are green (§7).

---

## 1. Where everything lives

| Document | Lines | What it is |
|---|---|---|
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md` | 620 | The authoritative **plan** — clusters C0–C14 and §15 out-of-scope. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` | **1 147** | The live **tracker** — cluster-by-cluster state, the findings table **N1–N28**, the **C15** section, and the C14 acceptance script. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/SESSION_CONTEXT_NATIVE_PREVIEW.md` | 810 | The **narrative handoff** — what was done and why, the capture analysis, the next moves. |
| **`docs/30_PREVIEW_PERFORMANCE/preview-performance/NATIVE_PREVIEW_SESSION_HANDOFF.md`** | this file | The **master index**: every file, every finding, every gate, every rule. |
| `Readme.md` | 2 470 | Rewritten this session (1 342 → 2 470), 34 mermaid diagrams, all validated against mermaid v12.2.0. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_DIAGNOSTICS.md` | — | The operator manual: enable/mute, the line catalog, the 10-scenario playbook. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/agent_CONTEXT_FOR_PREVIEW.md` | — | An earlier handoff (the logging work this session built on). |

---

## 2. Phase 1 — the 179 commits (clusters C0–C13)

### 2.1 What the tracker says, cluster by cluster

| Cluster | State | The substance |
|---|---|---|
| **C0** baseline + reconciliation | ✅ | Five parallel audits reconciled against the tree. Every finding carries exactly one status (`ACTIVE` / `ALREADY FIXED` / `CHANGED/REPLACED` / `NOT PRESENT`). A spec claim that was **wrong about the tree** was corrected rather than implemented. |
| **C1** live decode outcome | ✅ | A live `try_get_frame()` miss is an **UNDERRUN**, never a `DecodeFailed`. The `all bytes == 16` pixel-pattern validation was deleted in 4 sites and replaced with metadata validation (`VideoFrame.synthetic: bool`, `frame_payload_problem()`, `is_valid_frame()`, `is_usable_frame()`). Cancellation is not a decode failure; the worker checks **hard failure → underrun → render error** in that order on both paths. |
| **C2** frame identity | ◐ partial | The pieces are correct and tested (generation/revision captured at request time; the cache key distinguishes full raster from reduced raster). The **consolidation refactor** — four identity types → one `PreviewFrameIdentity` — is **NOT started**. It is a refactor, not a defect. |
| **C3** same-source provider identity | ✅ | The big one. One **shared conflict rule** (shell + export), the export map now carries the clip-specific keys, the fast path and the warmer resolve the clip's own cursor, and capacity exhaustion is an explicit **typed deferral** (`CAPACITY_EXHAUSTED`) instead of a silent eviction. In-flight leases are never reassigned. A capacity exhaustion can never publish a wrong-timestamp frame. |
| **C4** failure gates + atomic insert | ✅ | The render-error path applies the same gate order as the success path. The prime path uses one atomic helper (`live_cache_insert`) instead of check-then-lock-again. `last_good_media` is keyed by the clip's **stable provider key** (the old graph-node id was positional — `__node_7` meant "the 7th visible clip in THIS frame") and is explicitly invalidated on device/session change. |
| **C5** transition parameter contract | ✅ | `STRUCTURAL_TRANSITION_KEYS` (`duration, easing, alignment, reverse, placement`) never become shader uniforms — filtered in **both** the Rust encoder (`octavius-core/src/transitions.rs`) and the TS encoder (`transitions/params.ts`). |
| **C6** transition shape parity | ✅ | One aspect-corrected max-radius law for circle/iris, applied to the CPU renderer, the WGSL kernel (new `aspect` uniform) and the GLSL reference. Softness normalised once. `dipColor` moved to 0..1. A missing BETWEEN partner used to `panic!` and kill the render worker — now a typed error. |
| **C7** effect controls | ✅ | rAF coalescing keyed `(clipId, effectId, paramKey)` — **not a single slot**, so two controls changed in one frame cannot overwrite each other — with a local draft so the thumb still follows the pointer. |
| **C8** colour grading | ✅ | Curves run at the canonical position on CPU and GPU. Nested dotted property paths. A 49-float global-grading uniform with an order test. The HSL feather was hard-coded to 2 % on the native side — now a real field. The orphan `render/color-grading-engine.ts` was **labelled DEPRECATED — REFERENCE ONLY** rather than implemented (implementing it would create a second source of truth). |
| **C9** GPU / resource bounds | ◐ partial | 9.1: `buffer_pool.rs`, `pipeline_cache.rs` and `texture.rs` were **dead** — no caller outside their own file — and **deleted** (leaving them made it look like the renderer had caches it did not have). 9.4: the frame cache is **byte-budgeted** (128 MB) as well as count-bounded. 9.5: `last_good_media` is an LRU bounded by entries *and* bytes. 9.6: a new bounded `readback_ring.rs` replaces the synchronous `Maintain::Wait` + `recv`. **9.2 (render-target reuse) and 9.3 (topology-order caching) are not started** — performance items with no known defect behind them. |
| **C10** command facade | ✅ | `tests/editor-dispatch-authority.test.ts` **scans the production sources and fails** on any direct `engineStore.dispatch(` outside an explicit, per-file, exact-count allow-list. Verified to fail on an injected bypass, naming the file and the delta. 18 documented exemptions remain, each with an in-file reason. |
| **C11** timeline defects | ✅ | Zoom Fit is one canonical formula (`engine/time-scale.ts::fitZoom`) shared by the header and the AI tool (which was 10× off). The hand tool moves the **real** scroll. Locked-track enforcement lives in the **reducer**, so the AI tools and the clipboard are covered too. |
| **C12** asset / project scoping | ✅ | Resolution by asset **identity** when the clip has one, otherwise by **containment** in this project's assets dir — and it happens *before* any cursor is reused or opened. |
| **C13** cross-cutting verification | ✅ | The gate set — see §7. |
| **C14** manual acceptance | ☐ | **Needs the human and the built app.** The 12 scenarios are written out in the tracker at §C14. |
| **C15** performance diagnostics | ✅ | **New this session.** See §4. |

### 2.2 The Rust engine files the 179 commits touched

**`rust/export/crates/`** — the export/playback engine (36 files):

```
decoder/src/lib.rs                  decoder/src/prefetch.rs
decoder/src/streaming.rs            decoder/tests/streaming_test.rs
evaluation/src/clip_eval.rs         evaluation/src/cursor_slots.rs   ← NEW
evaluation/src/effect_eval.rs       evaluation/src/lib.rs
evaluation/src/transition_eval.rs   evaluation/src/types.rs
evaluation/tests/torture_pipeline.rs
gpu/src/buffer_pool.rs              ← DELETED (dead)
gpu/src/executor.rs                 gpu/src/lib.rs
gpu/src/pipeline_cache.rs           ← DELETED (dead)
gpu/src/readback_ring.rs            ← NEW
gpu/src/resource_budget.rs          ← NEW
gpu/src/shaders.rs                  gpu/src/texture.rs ← DELETED (dead)
gpu/tests/executor_test.rs
renderer/src/lib.rs                 renderer/src/lumetri.rs
renderer/src/pipeline.rs
render-graph/src/builder.rs         render-graph/src/types.rs
render-graph/tests/build_errors.rs  ← NEW
render-graph/tests/builder_roundtrip.rs
render-graph/tests/golden_fixtures.rs
runtime/src/bake_job.rs             runtime/src/export_diag.rs
runtime/src/job.rs                  runtime/src/lib.rs
runtime/src/main.rs                 runtime/src/pipeline.rs
runtime/src/provider_map.rs         ← NEW
runtime/src/validate.rs
```

**`rust/engine/crates/`** — the playback engine (10 files):

```
octavius-app/src/transition_ops.rs
octavius-core/src/effects_registry.rs
octavius-core/src/lumetri_registry.rs
octavius-core/src/transitions.rs
octavius-playback/Cargo.toml
octavius-playback/src/fast_path.rs
octavius-playback/src/frame_cache.rs
octavius-playback/src/scene.rs
octavius-playback/src/transition_chain.rs
octavius-playback/tests/scene_parity.rs
```

**`apps/desktop/src-tauri/`** — the Tauri shell:

```
src/lib.rs              (+232 / −92)
src/media_providers.rs  (+1 371 / −156)  ← the biggest single file
src/preview_pipeline.rs
src/mask_tracking.rs
```

### 2.3 The TypeScript files the 179 commits touched

**87 source files** under `apps/editor-ui/src/features/editor/`:

| Area | Files | What changed |
|---|---|---|
| `ai/` | 24 | Every AI tool now goes through the dispatch facade instead of bypassing it. |
| `panels/` | 11 | `effect-controls-panel.tsx` (+224/−50), `effects-tab.tsx`, `transition-panel.tsx`, `color-workspace/*` (the compare view, the HSL secondary panel, the native-compare capability), `video-scopes-panel.tsx`, `hsl-eyedropper-context.tsx`, `components/lumetri-color-panel.tsx`, `components/gaussian-blur-panel.tsx`, `timeline-markers.tsx`. |
| `engine/` | 10 | `engine-core.ts`, `effect-param-coalescer.ts` (new), `property-registry.ts`, `time-scale.ts`, `transition-context.ts`, `transition-overlap.ts`, `silence-apply.ts`, `drag-engine.ts`, `lumetri-types.ts`, `legacy-state-adapter.ts`. |
| `player/` | 9 | `native-preview.ts`, `native-preview-shared.ts`, `native-preview-overlay.tsx`, `native-transport-driver.ts`, `live-playhead.ts`, `monitor-compare.tsx` (new), `effect-param-override-context.tsx`, `components/hsl-eyedropper-overlay.tsx`, `items/video.tsx`. |
| `store/` | 7 | The seven stores, re-pointed at the facade. |
| `timeline/` | 7 | `timeline.tsx`, `header.tsx`, `ruler.tsx`, `playhead.tsx`, `track-headers.tsx`, `auto-cut-silence-panel.tsx`, `timeline-constants.ts` (new). |
| `render/` | 6 | `transition-engine.ts`, `transition-executor.ts`, `transition-shaders.ts`, `color-grading-engine.ts` (deprecated-labelled), `gpu-video-wrapper.tsx`, `render-test.ts`. |
| `hooks/` | 5 | `use-raf-throttle.ts`, `useRippleDelete.ts`, `use-tool-behavior.ts`, `use-effect-clipboard.ts`, `use-auto-caption.ts`. |
| `transitions/` | 3 | `params.ts`, `easing.ts` (new), `uniform-names.ts` (new). |
| `data/` | 2 | `effect-capability-manifest.ts` (new, 475 lines), `video-effects.ts`. |
| others | 6 | `bridge/media-reconciliation.ts` (new), `curves/use-curve-staging.ts`, `rotoscope/integration.ts`, `scene/scene.tsx`, `editor.tsx`, `navbar.tsx`, `menu-bar.tsx`, `media-toolbar.tsx`. |

**18 new TypeScript test files** in `apps/editor-ui/tests/` — `editor-dispatch-authority`,
`effect-capability-manifest`, `effect-nested-lumetri-path`, `effect-param-coalescer`,
`locked-track-enforcement`, `hsl-feather-contract`, `hsl-eyedropper-mount-contract`,
`compare-view-contract`, `compare-view-native-capability`,
`color-grading-engine-deprecation-contract`, `media-project-reconciliation`,
`native-preview-correctness`, `timeline-native-authority-contract`,
`timeline-ruler-geometry`, `transition-easing-parity`, `transition-placement-contract`,
`text-native-dispatch-contract`.

---

## 3. Phase 2 — the stutter investigation

### 3.1 The external analysis was ~half right

It claimed the decoder-cursor pool blocks live playback. **That is wrong.** The
capacity check only fires when `allow_concurrent_windows` is true — which is
**only the primer** (`streaming.rs:483`). The live render path (`get_frame`,
`streaming.rs:1323`) passes `false`, never defers, and instead **kills and
respawns** the ffmpeg child. The message means "the warmer could not open a
second window"; the real harm is the respawn cost (`restarts=7`,
`prime_us=265166`, `fetch_us=652294`).

### 3.2 The three real cost centres

| # | Cost centre | State |
|---|---|---|
| **N14** | The dev-mode per-frame `console.log` flood saturated the WebView2 UI thread — **the same thread that must acknowledge the shared-buffer presentation post** (`SHARED_POST_TIMEOUT = 100 ms`). The trace made the ack miss its deadline, the sink latched the PNG fallback, and every frame then paid a PNG encode it did not need. **The trace was the stutter it was meant to diagnose.** | **FIXED** — `pvLogThrottled` (a per-key, per-interval budget; the first call always prints) carries the per-frame line at 1/s, and the unguarded `Zoom calculated` log is behind the diag gate. |
| **N16** | The preview decodes at ~**40×** the pixels it displays: the monitor shows 224×399 (0.09 MP), the decoder produces 720×1280 (0.92 MP) and the GPU uploads 3.7 MB/frame, which a Transform shader then downsamples. Decode+upload is 12–20 ms of a ~35 ms frame. | **OPEN — the biggest available win.** |
| — | `comp` = 7–16 ms for two 180×320 layers. | **OPEN — needs a GPU profile.** N21 removed the most attractive false lead. |

### 3.3 The 20 Oct 17:06 capture — what it proved, and the correction

**N22 CORRECTED N19.** N19 said "the captured session never applied an effect". That was true of the *earlier* capture (13:58–14:00) and **wrong** about this one: the graph is `Media → Transform → EffectStack → Media → Transform → SolidColor → Composite → Output`, the executor logs `[FX_STACK] … kind=extract muted=false`, and the evaluator reports `effects=1`. The N18 end-to-end test agrees. (Its params are `grayscale=0.0 brightness=1.0` — an identity `extract`, so visually a no-op; the *timing* was what was under test.)

**N23 — the audio load was starving the presentation path. FIXED.** The chain, each link verified against the tree and the dependency source:

1. `octavius_audio_load` was a **synchronous** `#[tauri::command]`. Tauri v2 runs a synchronous command **on the main thread**; an `async fn` command is spawned onto the async runtime (`tauri-2.11.5/src/ipc/mod.rs` → `crate::async_runtime::spawn`).
2. It renders the **whole project's** audio mix — 18.22 s = 1 748 944 samples, ~2.6 s of CPU — while holding `state.audio`.
3. The preview delivers pixels through `with_webview` (`preview_sink.rs:553`). In **wry 0.55.1** (`webview2/mod.rs:1153`, `dispatch_handler`) that POSTs to the **host window** and runs the closure on **that window's thread** — the Tauri main thread. A busy main thread ⇒ the closure never runs ⇒ the sink's **100 ms** deadline expires ⇒ PNG fallback.
4. The capture lands exactly in that window: play armed `17:07:59.010` → *"shared-buffer post failed; using PNG fallback … shared presentation post timed out"* at `17:07:59.887` → mix completed `17:08:01.625`.

**The fix:** every audio command that takes `state.audio` is now `async fn` —
`load`, `play`, `pause`, `seek`, `playhead`, `is_active`, `set_volume`,
`set_fade`. Tauri v2 requires an async command with reference inputs to return
a `Result`, so the signatures became `-> Result<(), String>` etc. — the TS
`invoke<T>` types are unchanged because Tauri unwraps the `Ok` payload, and
the command names/args are byte-identical. A **source-scan test**
(`the_audio_commands_are_async_so_they_never_block_the_main_thread`) makes the
fix impossible to silently revert.

**N24 — the browser main thread was blocked ~70 % of playback.** Bursts of 4–14
back-to-back long tasks of 200–275 ms; the consequence is
`sharedReceived=291, sharedPresented=15, sharedCoalesced=276` — rAF starvation,
not a bridge defect. **The log proves the N14 throttle was already active in
that build**: the transport lines come from `preview-diag.ts:120` (the
`console.log` inside `pvLogThrottled`) once a second, while every other `[PV]`
line comes from `preview-diag.ts:70` (plain `pvLog`). **OPEN — needs the Chrome
Performance profile the app itself asks for.** This is the one cost in the
capture that cannot be attributed to a stage from the logs alone.

**N25 — the composite cost is independent of the effect.** Frame 300 records
`comp=33.8ms` on a graph with **no** `EffectStack`. Optimising the effect alone
cannot fix the stutter. **OPEN — a profiling item.**

**N26 — the transition's incoming side has no frame ready.** `gpu.media-not-ready
with no held frame; layer left empty` for the incoming node at `local_ms=0.0`,
ticks 157–162, because its cursor is primed with a **respawn** each time
(`restarts=2`, `restarts=1`). The transition itself evaluates fine
(`rw_status=Renderable`). **OPEN** — the concrete form of N15.

**N27 — a video-effect parameter change invalidates the audio buffer.**
`ensureFreshBuffer` compares the **global** project revision, so an effect
change forces a **whole-project** mix re-render before the next play. The
measured symptom is `audio play issued 8328ms after intent (buffer load)`.
**OPEN** — (a) the validity key must be *audio-relevant*; (b) the mix must not
be rendered end-to-end before playback.

**N28 — the browser's assets directory is still stale for the waveform
reader.** The browser's `assetsInit()` returns `project-19fcfb55-…` while
Rust's `sync_project_assets()` settles on `project-0b4858d5-…`. The
reconciliation itself ran against the **correct** directory, so this is a
*second holder* of the pre-hydrate value. Costs the waveform, not the pixels.
**OPEN.**

### 3.4 Other fixed items in this phase

- **N12** — the media library could drift out of the project and a drifted clip
  rendered **black**. Two halves: **adopt** (a boot pass moves out-of-project
  rows into project storage and re-points the clips) and **repair** (a clip
  whose asset *record* was lost but whose *file* is inside the project now
  resolves through that file). The cross-project refusal is untouched.
- **N13** — the browser's project assets directory was stale for the whole
  session (`octavius_assets_init` ran before the hydrate). The boot sequence
  now asks again after the hydrate.
- **N17** — the repair warning flooded the terminal (60–120 WARN/s). Now
  rate-limited to 1/minute per (project, clip, asset); and the adopted asset is
  registered under the **upload row's id** — the id the clips already carry —
  so the repair stops being needed at all.
- **N18** — the effect chain, proven end to end by a new test
  (`an_applied_effect_reaches_the_graph_and_changes_the_pixels`) that applies
  an effect through the **real reducer** and asserts the **pixels change**.

---

## 4. Phase 3 — the measurement instrument (C15)

The point: stop guessing. Build an **opt-in, measured** instrument, so the
next round of optimisation is driven by numbers. The design rule was *measure
first, diagnose second, optimize third* — and, critically, **nothing here
changes the preview's behaviour**, so the numbers describe the current
behaviour rather than a doctored one.

### 4.1 One schema, in the crate every engine crate already depends on

`rust/export/crates/protocol/src/perf.rs` — **NEW**. `ner-protocol` is already a
dependency of `ner-gpu`, `ner-renderer`, `ner-decoder`, `ner-audio` and
`ner-evaluation`, so one definition of "a frame sample" is shared by the
desktop shell, the playback engine and the export runtime. No second
diagnostics system; no per-crate struct that can drift.

| Piece | What it is |
|---|---|
| `FrameSample` | one frame's deterministic numbers: identity (frame, transport sequence, generation, revision, media time), raster/output sizes, **twelve stage timings in µs**, composition counts, outcome flags, transition state, resource state |
| `FrameSampleBuilder` | the ONE assembler — the shell (preview) and the renderer (export) both fill it |
| `PerfRing` | fixed-capacity (4 096), overwrite-oldest; never grows, never allocates after it is full |
| `PerfCounters` | decoder opens/closes/restarts, cache hits/misses/evictions, render-target + texture allocations, pipeline builds, frames requested/rendered/presented/superseded/coalesced/dropped, live underruns, hard decode failures, shared-post ok/err, PNG fallbacks, audio mixes + cost |
| `StageStats` | per-stage median / p90 / p95 / max / mean + share of the 33.3 ms budget + share of the frame |
| `PerfReport` | the JSON contract, including `dominant_stage` and a deterministic `verdict` |
| `nearest_rank` | percentiles by **nearest rank** on a sorted copy — no interpolation, so two runs over the same samples always agree |
| `classify` | the verdict: `frame-delivery-bound`, `decode-bound`, `composite-bound`, `readback-bound`, `effect-bound`, `png-fallback-bound`, `over-budget-spread`, `balanced`, `no frames` |

The dominant stage is the largest **median** among the render stages — a median,
not a max, so one spike cannot name the bottleneck. `balanced` is a real answer:
no single stage dominates.

### 4.2 Who produces what — one producer per process

| Producer | Contributes |
|---|---|
| `ner-decoder` (`streaming.rs`) | decoder opened / closed / **restarted** / frames delivered |
| `ner-audio` (`lib.rs`) | the mix duration and buffer size |
| `ner-gpu` (`executor.rs`) | pipeline builds, live underruns |
| `ner-renderer` (`pipeline.rs`) | the **export** path's per-frame samples |
| the shell (`preview_perf.rs`) | the **preview** path's per-frame samples |

The shell claims the sample-producer role at startup (it owns the queue and
delivery stages the renderer cannot see), so the renderer stays quiet in the
preview process. The export runtime is a **different process** with no shell,
so the renderer claims the role there. `Perf::claim_producer()` is a
compare-exchange: first caller wins, so two samples for one frame cannot
corrupt the stats.

### 4.3 The commands

| Command | Does |
|---|---|
| `octavius_preview_perf_snapshot` | the `PerfReport` as JSON |
| `octavius_preview_perf_export` | writes the report to a JSON file, returns the path |
| `octavius_preview_perf_reset` | clears the retained samples **and turns the collection on** — the panel calls it when it opens, so opening the panel is what starts a measurement |
| `octavius_system_telemetry` | the **whole-system** telemetry: physical RAM, commit, this process's own usage, the heaviest processes by working set, the GPU adapter and its VRAM (DXGI) |

The system telemetry is a **separate command on purpose**: application counters
cannot see the rest of the machine, and mixing system readings into the
application report would make "the preview is slow" and "the machine is busy"
indistinguishable.

### 4.4 The UI

`apps/editor-ui/src/features/editor/panels/preview-performance-panel.tsx` —
polls once a second; renders the verdict, the budget, the frame count, the
deadline-miss rate, a per-stage table (median / p90 / p95 / max + the share of
the budget as a proportional bar), the resource-lifecycle table, and
Refresh / Export JSON / Reset. The console prints the same numbers through
`preview-perf-console.ts`. **Both read `preview-perf-summary.ts`** — a pure,
deterministic formatter — so the panel and the console can never show
different numbers for the same report. Off-shell the transport **rejects**
rather than resolving `null`: "no measurement" must not render as "0 % of
budget".

### 4.5 Cost

The per-frame ring is **opt-in**: off until the panel opens, or the process
starts with `OCTAVIUS_PREVIEW_PERF=1`. Off, the hot path reads **one relaxed
atomic** and returns — the render thread is never blocked by a reader. The
resource counters are always on: atomic bumps at sites that already know the
fact.

### 4.6 The five controlled runs

Keep the same video, resolution, preview quality and playback duration, and
vary ONE thing. **Do not disable or change the existing caches to make the
numbers look better** — their behaviour is part of what is being measured (the
report shows the cache hit rate, the eviction count and the decoder restarts).

| Test | Timeline | Background workload |
|---|---|---|
| A | one clip, no effect | VS Code idle, no tests |
| B | one clip, one effect | VS Code idle, no tests |
| C | two clips, one transition | VS Code idle, no tests |
| D | the complex timeline | normal VS Code workload |
| E | the complex timeline | tests/build running |

**Repeat each run** — one-off shader compilation or decoder initialisation
must not distort the comparison. The panel's **Reset** starts each measurement
window; Export writes `<app-data>/perf-reports/octavius-preview-perf-<ms>.json`.

---

## 5. The findings table (N1–N28) — quick reference

**Full text with evidence: `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md:87–118`.**

| # | Finding | State |
|---|---|---|
| N1 | `golden_dissolve_transition` failed on a **stale fixture**, not a renderer bug. | FIXED — regenerated; GPU and CPU byte-identical (mse 0.0000, ssim 1.000000). |
| N2 | `cargo test --workspace` stops at the first failing target, hiding failures. | FIXED — every suite runs `--no-fail-fast`. |
| N3 | `transition_between_ab_invariant` used a `colormatte` fixture the evaluator refuses to route into a transition — the invariant had **never** run for 68 of 71 kinds. | FIXED — passes for all 71. |
| N4 | The CPU renderer resolved the provider by bare `src`, sharing one decoder cursor across clips of the same file. | FIXED — resolves `provider_key` first, bare `src` as a logged fallback. |
| N5 | `transition_export_matrix` had the same fixture defect + an empty provider map — the whole 104-kind × 3-placement matrix measured a **hard cut**. | FIXED. |
| N6 | Three GPU executor tests asserted the **retired** "a live miss is a `DecodeFailed`" contract. | FIXED — they assert the new underrun contract. |
| N7 | `test_live_media_node_never_waits_on_a_stalled_decoder` failed at `-j 2` (553/601 ms vs a 500 ms bound), passed at `-j 1`. | FIXED — **cross-binary GPU contention**; the deterministic assertion (`blocking_calls == 0`) is now first and strict. |
| N8 | The provider cache pruned routes on the key alone → a route could point at a **deleted** cursor → the clip rendered **transparent with no failure recorded**. | FIXED — prune to live cursors; re-bind reused slots. Test: `a_clip_that_stops_overlapping_shares_the_remaining_consumer_s_cursor`. |
| N9 | The shell's unit-test binary intermittently exits `STATUS_HEAP_CORRUPTION` **after every test passed** — the Windows event log names `nvoglv64.dll` (vendor GL driver) being unloaded while a driver thread is still inside it. | **PRE-EXISTING, DOCUMENTED, not fixed.** 3/10 runs crash with the new tests skipped, 6/10 with them, 1/12 with `OCTAVIUS_PREVIEW_BACKEND=cpu`. The *results* are green every time; only the exit code is flaky. |
| N10 | The provider key was computed from **different `src` strings at different sites** (the shell trimmed, the evaluator did not) → a padded `src` silently fell back to the shared cursor. | FIXED — normalisation happens once, inside `provider_key_for`. |
| N11 | The provider cache dropped a decoder — killing an ffmpeg child and joining a reader thread — **while holding the cache mutex**. | FIXED — the handles are moved out and dropped after the lock is released. |
| N12 | The media library could drift out of the project; a drifted clip rendered **black**. | FIXED — adopt (a boot pass) + repair (a containment-checked project-owned path). |
| N13 | The browser's project assets directory was **stale for the whole session**. | FIXED — re-fetched after the hydrate. |
| N14 | The per-frame `console.log` flood saturated the WebView2 UI thread → the shared-buffer ack missed its 100 ms deadline → the PNG fallback latched. **The trace was the stutter it was meant to diagnose.** | FIXED — `pvLogThrottled`. |
| N15 | The "decoder-cursor-capacity-exhausted" warning is the **warmer's**, not the live path's. | **OPEN — reclassified.** The live path needs a stable cursor per source, not a bigger pool. |
| N16 | The preview decodes at ~**40×** the pixels it displays. | **OPEN — the biggest available win.** |
| N17 | The repair warning flooded the terminal. | FIXED — rate-limited; and the adopted asset is registered under the row's id. |
| N18 | The effect chain, proven end to end. | **PROVEN** — `an_applied_effect_reaches_the_graph_and_changes_the_pixels`. |
| N19 | "The captured session never applied an effect." | **SUPERSEDED by N22.** |
| N20 | The effect pass runs at **preview** resolution, not source resolution. | DOCUMENTED — the effect is a red herring in the cost analysis. |
| N21 | **A false lead, recorded so it is not chased again:** the GPU pipeline builds are NOT per-frame. | DOCUMENTED — the executor is created once per `RenderPipeline`; the shell keeps persistent contexts. |
| N22 | **N19 corrected** — the 20 Oct 17:06 capture DID apply an effect. | CORRECTED. |
| N23 | The audio load ran on the Tauri main thread and starved the presentation path. | **FIXED** — all audio commands are async; a source-scan test guards it. |
| N24 | The browser main thread was blocked ~70 % of playback → 276 of 291 frames never presented. | **OPEN — needs the Chrome Performance profile.** |
| N25 | The composite cost is independent of the effect (frame 300: 33.8 ms with no `EffectStack`). | **OPEN — a profiling item.** |
| N26 | The transition's incoming side has no frame ready for several ticks. | **OPEN.** |
| N27 | A video-effect change invalidates the audio buffer → a whole-project mix re-render before the next play. | **OPEN.** |
| N28 | The browser's assets directory is still stale for the waveform reader. | **OPEN.** |

---

## 6. Every uncommitted file, with its delta

**18 modified (+1 043 / −29) and 8 new.**

| File | Δ | What |
|---|---|---|
| `rust/export/crates/protocol/src/perf.rs` | **NEW** | The canonical schema — `FrameSample`, `FrameSampleBuilder`, `PerfRing`, `PerfCounters`, `StageStats`, `PerfReport`, `nearest_rank`, `classify`, the opt-in switch, the producer claim. 7 tests. |
| `rust/export/crates/protocol/src/lib.rs` | +1 | `pub mod perf;` |
| `rust/export/crates/decoder/src/streaming.rs` | +14 | Decoder opened / closed / **restarted** counters. |
| `rust/export/crates/audio/src/lib.rs` | +14 | The mix duration and buffer size. |
| `rust/export/crates/gpu/src/executor.rs` | +14 | Per-frame pipeline builds and live underruns. |
| `rust/export/crates/renderer/src/pipeline.rs` | +49 | The **export** path's per-frame samples; the producer claim in the three constructors. |
| `apps/desktop/src-tauri/src/preview_perf.rs` | **NEW** | The shell's producer, report/export/reset, and the Windows telemetry (RAM, commit, this process, the heaviest processes, the GPU's VRAM via DXGI). 4 tests. |
| `apps/desktop/src-tauri/src/lib.rs` | +244/−10 | The four commands + registration; the shell claims the producer role; the live-loop and on-demand recordings; **the async audio commands (N23)** + the source-scan regression test. |
| `apps/desktop/src-tauri/src/preview_pipeline.rs` | +46 | `PreviewTiming::perf_stage_times()` — ONE place that names the stages, so the report and the terminal line cannot disagree. |
| `apps/desktop/src-tauri/src/preview_diag.rs` | +20 | The sink outcomes into the shared counters (presented / shared-post ok/err / PNG fallback). |
| `apps/desktop/src-tauri/src/media_providers.rs` | +166/−7 | The rate-limited repair warning (`repair_reported_recently`, `:1002`) + **two new tests** (`:3055` the rate limiter, `:3105` the end-to-end effect test). |
| `apps/desktop/src-tauri/Cargo.toml` | ±1 | The `windows` features for the telemetry: `Win32_Graphics_Dxgi`, `Win32_System_Diagnostics_ToolHelp`, `Win32_System_ProcessStatus`, `Win32_System_SystemInformation`. |
| `apps/editor-ui/src/features/editor/bridge/preview-perf-transport.ts` | **NEW** | The typed client over the four commands + the wire types. |
| `apps/editor-ui/src/features/editor/bridge/preview-perf-summary.ts` | **NEW** | The pure, deterministic formatter. |
| `apps/editor-ui/src/features/editor/bridge/preview-perf-console.ts` | **NEW** | One `[PV]` line per summary row. |
| `apps/editor-ui/src/features/editor/panels/preview-performance-panel.tsx` | **NEW** | The panel. |
| `apps/editor-ui/tests/preview-perf-contract.test.ts` | **NEW** | 13 contract tests. |
| `apps/editor-ui/src/features/editor/bridge/preview-diag.ts` | +55 | `pvLogThrottled` (`:103`), the per-key budget map, `__resetPreviewDiagThrottleForTests` (`:124`). |
| `apps/editor-ui/src/features/editor/player/native-preview-scrub.ts` | +22/−6 | The per-frame transport trace → `pvLogThrottled(..., 1000, ...)`. |
| `apps/editor-ui/src/features/editor/hooks/use-zoom.tsx` | +10/−2 | The unguarded render-path log → behind `previewDiagEnabled()`. |
| `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts` | +12/−3 | Register the adopted asset under the **upload row's id**. |
| `apps/editor-ui/tests/preview-diag-contract.test.ts` | +46 | 3 new tests. |
| `apps/editor-ui/tests/media-project-reconciliation.test.ts` | +18 | 1 new assertion group. |
| `verify/bridge-wiring-allowlist.json` | +24 | 4 additive entries for the new commands. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` | +118 | N14–N28 and the **C15** section. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/SESSION_CONTEXT_NATIVE_PREVIEW.md` | **NEW** | The narrative handoff. |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/NATIVE_PREVIEW_SESSION_HANDOFF.md` | **NEW** | This file. |

---

## 7. The gates, and exactly how to re-run them

### 7.1 Last measured — everything green

| Gate | Result |
|---|---|
| Rust — shell `cargo test --lib -j 1` | **994 passed, 0 failed** (was 972 at baseline) |
| Rust — `rust/export` workspace, serial, `--no-fail-fast` | **76 binaries / 1 257 tests, 0 failed** |
| Rust — `rust/engine` workspace | **18 binaries / 578 tests, 0 failed** |
| TS — `npm test` | **3 325 tests, 3 312 pass, 0 fail, 13 skipped** (was 3 196 / 3 182 / **1 fail** / 13) |
| TS — `npm run typecheck` | **93 errors in 14 files — byte-identical to baseline** |
| TS — `npm run lint` | **13 errors — identical to baseline** (all in the untouched `browser-agent` files) |
| `biome check` (the 5 new TS files) | **clean**; and on the 6 touched files the baseline (9) equals the current (9) |
| `rustfmt --check` (the 10 touched Rust files) | **0 new hunks** — `lib.rs` 787 → 787, `media_providers.rs` 15 → 15, `pipeline.rs` 2 → 2, and both new files clean |
| `git diff --check` | clean |
| `node verify/bridge-wiring-gate.mjs` | **PASS** — 140 commands defined / 140 registered, 133 UI callers, the tripwire armed |

### 7.2 The commands

```powershell
# Rust — shell (the shell's own workspace)
cd apps\desktop\src-tauri
$env:RUSTFLAGS="-Awarnings"
$env:OCTAVIUS_PREVIEW_BACKEND="cpu"     # keeps the binary off the GPU
cargo test --lib -j 1

# Rust — export / engine (ALWAYS --no-fail-fast, ALWAYS serial)
cd rust\export;  cargo test --workspace --no-fail-fast -j 1
cd rust\engine; cargo test --workspace --no-fail-fast -j 1

# TypeScript
cd apps\editor-ui
npm test
npm run typecheck
npm run lint

# The dispatch-authority gate
node verify\bridge-wiring-gate.mjs
```

### 7.3 The rules that must be respected

- **Do NOT run `cargo fmt --all`** — the repo is **not** rustfmt-clean. The gate
  is `rustfmt --check` on the **touched files only**, compared against their
  baseline versions. Formatting pre-existing drift would bury the change set in
  unrelated churn.
- **Do NOT run repo-wide `biome check --write`** — it reflows entire files.
  Hand-format to match, or run biome on only your own files.
- **Always `--no-fail-fast`** for the Rust workspaces (N2).
- **Always run the Rust suites serially** (`-j 1`) — two test binaries sharing
  the GPU adapter cause flaky readback timings (N7).
- **Editing Rust files *during* a `cargo test` run** causes spurious doctest
  failures. Keep Rust line endings **LF**.
- **README/TS edits must go through Node scripts** — PowerShell corrupts
  UTF-8 box-drawing characters and silently flips line endings (this happened
  once to `verify/bridge-wiring-allowlist.json` this session and was caught and
  normalised back).
- **Do not commit unless asked.**

### 7.4 Known-flaky items (pre-existing, documented, NOT regressions)

| Item | Nature |
|---|---|
| `perception_parse_runs_in_background_and_measures` | A timing flake that fails only when the TS suite runs concurrently. Passes in isolation and in the serial run. |
| `transport_play_then_tick_re_anchors_for_continuous_readout` | A 10 ms tolerance on a wall-clock read. Passes in isolation and in three consecutive serial runs. |
| The shell binary's **exit code** | Intermittently `STATUS_HEAP_CORRUPTION` in `nvoglv64.dll` (N9). The *results* are green every time. |
| `rust/engine` `color_chain::creative_wheels_vignette_reach_pixels` | Takes ~881 s. |

---

## 8. The next moves, in order

1. **Commit the current change set** — 18 modified + 8 new files. Everything is
   verified green.
2. **Re-run the same timeline and check two things.** (a) Does
   `shared-buffer post failed … shared presentation post timed out` disappear?
   That is the **N23 fix** proving itself. (b) How long is
   `audio play issued Nms after intent (buffer load)` now? That number is the
   honest measure of how much of the 8.3 s was the main-thread block and how
   much was the mix render.
3. **Open the performance panel and run the five controlled runs (A–E).** This
   is the new instrument doing its job. Export one JSON per run.
4. **Capture the Chrome Performance profile** — DevTools → Performance → Record
   → play → stop → save. This is the **only** cost in the capture that cannot
   be attributed to a stage (N24), and the app's own banner asks for it.
5. **N16 — decode at preview resolution.** The biggest per-frame win. Target
   `rust/export/crates/decoder/src/streaming.rs`. Keep preview sizing separate
   from export sizing, respect source aspect ratio and display transforms, and
   invalidate cached frames when the requested preview dimensions change. If
   the codec cannot produce the target size cheaply, use decoder-native
   downscaling or a lower-resolution intermediate — **not** a costly CPU resize
   per frame.
6. **N25 — profile the `comp` 7–16 ms.** Frame 300 proves the effect is not
   the cause. Profile the intermediate render targets, the texture copies and
   the synchronisation — not the node name and not the layer dimensions.
7. **N27(a) — an audio-relevant buffer validity key.** Today a video-effect
   change bumps the global project revision, which invalidates the audio
   buffer, which forces a whole-project mix re-render before the next play.
   Contained change, in `native-audio-driver.ts`. (N27(b) — mixing the
   device's window instead of the whole timeline — is a redesign of
   `CpalSink::load`.)
8. **N26 / N15 — a stable cursor per source**, primed **before** the
   transition window, so the transition's two sides (two source times of ONE
   file) stop forcing a kill+respawn and the incoming side stops reporting
   `gpu.media-not-ready … local_ms=0.0`. **Do not raise `MAX_LIVE_STREAMS`.**
9. **N28 — the second holder of the pre-hydrate assets directory** (the
   waveform reader). Costs the waveform, not the pixels.
10. **C14** — the 12 manual acceptance scenarios (in the tracker, §C14).

**Explicitly not to do:** raise `MAX_LIVE_STREAMS`. The live path never consults
that limit — it kills and respawns — and the host has **8 GB RAM**, so extra
decoder processes increase memory pressure and CPU contention.

**Also settled, so it is not re-litigated:** the effect **does** reach the
native graph and the pixels (N18's test + the capture's own `EffectStack` /
`FX_STACK` / `effects=1` evidence). The effect is **not** the stutter cause:
its stage is 2–6 ms at preview resolution, and frame 300's 33.8 ms composite
happens on a graph with no effect at all.

---

## 9. The key code locations, indexed

| Concern | Location |
|---|---|
| The canonical perf schema | `rust/export/crates/protocol/src/perf.rs` |
| The shell's producer + Windows telemetry | `apps/desktop/src-tauri/src/preview_perf.rs` |
| The perf commands | `apps/desktop/src-tauri/src/lib.rs` — `octavius_preview_perf_snapshot` / `_export` / `_reset`, `octavius_system_telemetry` |
| The live-loop recording | `apps/desktop/src-tauri/src/lib.rs` — the publish arms of the render loop |
| The on-demand recording | `apps/desktop/src-tauri/src/lib.rs` — `render_frame_png` |
| The stage names (ONE place) | `apps/desktop/src-tauri/src/preview_pipeline.rs` — `PreviewTiming::perf_stage_times()` |
| The sink counters | `apps/desktop/src-tauri/src/preview_diag.rs` — `sink_outcome` |
| The TS transport | `apps/editor-ui/src/features/editor/bridge/preview-perf-transport.ts` |
| The deterministic formatter | `apps/editor-ui/src/features/editor/bridge/preview-perf-summary.ts` |
| The console summary | `apps/editor-ui/src/features/editor/bridge/preview-perf-console.ts` |
| The panel | `apps/editor-ui/src/features/editor/panels/preview-performance-panel.tsx` |
| The decoder counters | `rust/export/crates/decoder/src/streaming.rs` — `spawn_stream` / `kill_stream` |
| The audio mix counter | `rust/export/crates/audio/src/lib.rs` — `render_audio` |
| The GPU counters | `rust/export/crates/gpu/src/executor.rs` — after the readback |
| The export-path samples | `rust/export/crates/renderer/src/pipeline.rs` — the GPU arm of `render_frame_timed` |
| The provider key (canonical) | `rust/export/crates/evaluation/src/types.rs` — `provider_key_for` |
| The cursor slots | `rust/export/crates/evaluation/src/cursor_slots.rs` |
| The typed capacity outcome | `rust/export/crates/decoder/src/streaming.rs:281` — `CAPACITY_EXHAUSTED`; `:273` `MAX_LIVE_STREAMS`; `:630` `ensure_live_shared`; `:691` the capacity check; `:772` `prime_for_stream`; `:483` the primer; `:1323` the live path |
| The EffectStack node | `rust/export/crates/render-graph/src/builder.rs:615`; `map_effect` `:378`; the identity-transform elision `:902` |
| The effect shaders | `rust/export/crates/gpu/src/executor.rs:6648` (grayscale), `:6656` (invert); the effect pipeline cache `:6453`; the first-use compile log `:1637` |
| The presentation sink | `apps/desktop/src-tauri/src/preview_sink.rs:46` `SHARED_POST_TIMEOUT = 100 ms`; `:553` `post_shared_frame`; `:833` the PNG fallback latch |
| The media resolution + repair | `apps/desktop/src-tauri/src/media_providers.rs:869` `resolve_clip_asset_in_project`; `:1002` `repair_reported_recently`; `:1036` `project_owned_fallback_path` |
| The media reconciliation | `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts` — `isInsideProjectAssets` `:79`, `reconcileProjectMedia` `:148`, the row-id registration `:234` |
| The boot sequence | `apps/editor-ui/src/features/editor/editor.tsx` — the assets dir re-fetched **after** the hydrate, then the reconciliation |
| The dispatch boundary | `apps/editor-ui/src/features/editor/bridge/native-command-scope.ts:104` `isNativelyRoutable`; `bridge/dispatch-facade.ts:168`; `bridge/native-content-driver.ts:184` |
| The throttled diagnostics | `apps/editor-ui/src/features/editor/bridge/preview-diag.ts:68` `pvLog`, `:103` `pvLogThrottled`, `:124` the reset seam |
| The audio driver | `apps/editor-ui/src/features/editor/player/native-audio-driver.ts:115` `ensureFreshBuffer`; `:208` the play-issued log |
| The audio sink | `rust/engine/crates/octavius-playback/src/audio_sink.rs:145` `CpalSink::load` |
| The scene → evaluation | `rust/engine/crates/octavius-playback/src/scene.rs:509` `snapshot_effects`; `:604`; `:870` `evaluate_scene`; `:1221` `PreviewRenderContext` |
| The renderer | `rust/export/crates/renderer/src/pipeline.rs` — `render_frame_timed`; the GPU arm's `last_node_timings()` |
| `adjusted` counts adjustment layers | `rust/export/crates/evaluation/src/lib.rs:139` |
| The benign WS error | `rust/export/crates/runtime/src/main.rs:30` `DEFAULT_PORT = 9876` |
| The shared GPU device | `apps/desktop/src-tauri/src/lib.rs:270` `shared_gpu_device`; `:264` `paused_preview_context` |
| The shared-frame bridge (JS) | `apps/editor-ui/src/features/editor/player/native-preview-shared.ts` — `onSharedBuffer` `:557`, `flushPending` `:522` |

---

## 10. If you are starting a new session — read these, in this order

1. **This file**, §5 (the findings table) and §8 (the next moves).
2. `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` — the live tracker.
   §C15 describes the new instrument; §C14 has the 12 acceptance scenarios.
3. `docs/30_PREVIEW_PERFORMANCE/preview-performance/SESSION_CONTEXT_NATIVE_PREVIEW.md` — §13 is the 20 Oct capture
   analysis; §14 is the diagnostics system.
4. `git status` — **26 files are uncommitted**. They are verified green
   (§7). Commit them before starting anything new.

**The three questions this session leaves open**, in one line each:

- *Where is the time going?* → **open the performance panel and run A–E.**
  That is what it is for.
- *Why is the browser main thread blocked?* → **the Chrome Performance
  profile.** N24.
- *Why is the composite 7–16 ms?* → **a GPU profile.** N25.

---

## 11. Phase 4 — the transition's missing incoming frame (N29–N33)

A later capture (the 20 Oct 19:10 logs) showed the transition evaluator
progressing correctly (`progress 0.001 → 0.961` across the window,
`rw_status=Renderable`, both media branches in the graph) while the incoming
node reported `gpu.media-not-ready with no held frame; layer left empty` at
`local_ms = 0.0`, and the decoder reported
`decoder-cursor-capacity-exhausted: 2 live source windows are already open`.

**The root cause was neither the transition nor the memory.** It was the
decoder's COVERAGE TEST.

### 11.1 The chain

| # | Defect | Consequence |
|---|---|---|
| **N29** | `Shared::last_served_ms` starts at `seek − one frame`, so the coverage test claimed a child seeked to 33 ms **covered** a request for 0 ms. A child can never produce a frame before its seek point. | The warmer believed the child was positioned correctly and never repositioned it. The frame was never decoded. |
| **N30** | The warm policy asked for `local + 1…3 frames` — never the **current** frame. | The child was always opened one frame past the request. |
| **N31** | The incoming clip of a transition is INVISIBLE until the window opens, so "warm what is visible" never reached it. | At the window's first tick the decoder had no frame for the incoming side. |
| **N32** | A full window pool DEFERRED the request — and the live path only peeks, so a deferral was a **permanent** starvation. The pool had no owner either: one provider kept a window per clip forever. | The frame never arrived, for the rest of the session. |

N31 is the reason the incoming side's source time is stuck at `0.0 ms` for
the first half of the window: the evaluator pulls the incoming clip back to
the window start and FREEZES its source time at the in-point. The request was
therefore a constant `0 ms` — and the child sat at 33 ms, serving a position
the renderer never asked for.

### 11.2 What changed

| Area | Change |
|---|---|
| `ner-decoder` | `Shared::first_pts_ms` (the child's seek position) is now the lower bound of `shared_covers`. `ensure_live_shared`'s fast path uses that ONE test. |
| `ner-decoder` | A window is **owned** by the consumer that opened it (the clip's provider key). The consumer's own window is repositioned for it; another consumer's window is never moved. New trait legs: `try_get_frame_for`, `prime_for_consumer`, `stream_diagnostics`. |
| `ner-decoder` | A **quiet** window (nobody has read it since it was opened) may be recycled when the pool is full. A window that IS being read is never recycled — the typed deferral stays the honest answer. |
| `octavius-playback` | The warm policy is a PURE function (`decode_warm_targets`): the current position first, then the frames ahead, plus the **incoming side of a transition whose window is about to open**. |
| `ner-gpu` / `ner-renderer` | A not-ready media node now prints the provider's diagnostics (windows, deferrals, recycles, restarts, hits/misses, last miss reason). |
| `ner-protocol` | `decoder_capacity_deferrals`, `decoder_window_recycles`, `decoder_peak_windows` are in the perf report. |
| `editor-ui` | The perf panel's console line carries the decoder state (`[PV] perf decoder deferrals=… recycles=… peak=… underruns=…`), printed only when the numbers MOVE. |

### 11.3 The tests that pin it

| Test | Crate | What it holds |
|---|---|---|
| `a_child_seeked_ahead_does_not_cover_an_earlier_request` | `ner-decoder` (unit) | The coverage test's lower bound. |
| `a_frame_requested_at_the_current_position_is_served_after_the_current_position_is_primed` | `ner-decoder` (ffmpeg) | The exact transition symptom: a request the child cannot serve MISSES, and priming the current position makes it arrive. |
| `a_full_window_pool_is_rescued_by_recycling_a_window_nobody_read` | `ner-decoder` (ffmpeg) | A full pool is rescued, not starved. |
| `a_window_that_was_read_is_not_recycled` | `ner-decoder` (ffmpeg) | A live cursor is never taken; the deferral is typed and counted. |
| `the_warm_policy_covers_the_current_position_and_the_incoming_side` | `octavius-playback` | The warm policy: the current position AND the incoming clip's first frame. |
| `fast_path_feeds_the_decode_warmer_for_the_next_visible_source_frames` | the shell | The fast path asks for the current position too. |

### 11.4 What is STILL open

- **N16** — the preview still decodes at ~40× the pixels it displays.
- **N24** — the browser main thread's long tasks (needs the Chrome profile).
- **N25** — the composite cost (needs a GPU profile).
- **N27** — the audio buffer's validity key.
- **N28** — the second holder of the pre-hydrate assets directory.
- **C14** — the 12 manual acceptance scenarios (needs the human and the built app).

> **Do NOT raise `MAX_LIVE_STREAMS`.** The pool is now bounded by OWNERSHIP
> (one window per consumer) and rescued by RECYCLING (only quiet windows).
> A bigger pool would spawn more ffmpeg children on an 8 GB host without
> fixing anything.

---

## 12. Phase 5 — the 936 ms frame: the tail (N34–N37)

A later capture (the 20 Oct 21:43 logs) showed the transition evaluator
progressing correctly while ONE frame took **936 ms** — 28 frame budgets:

| Log line | Value |
|---|---|
| incoming media fetch | 341.7 ms (`live_mode=false`) |
| outgoing media fetch | 449.0 ms (`live_mode=false`) |
| `decode_us` | 824.3 ms |
| total render | 936.2 ms |

And the cause, in the same log: `out_local=9109.104 ms` on a ~9.1 s source, a
decode at **9076.63 ms returning zero bytes**, then a fallback to a held
frame.

### 12.1 What was actually wrong

| # | Defect | Consequence |
|---|---|---|
| **N34** | The container's duration is the max over the tracks — it is NOT the media's decoded frame range. The tail seek landed PAST the last packet, and ffmpeg's `-ss T` discards every frame before T, so the decode returned **zero bytes**. | The recovery ladder had to spend a SECOND spawn stepping back to a frame that exists. |
| **N35** | A tail request has no streaming answer (a child seeked past the end produces nothing and dies), so it fell through to the ladder **on the render thread**. | 341 ms + 449 ms in one frame. |
| **N36** | The decoder's log lines carried a WORKER tick counter; the shell's carried the TRANSPORT's frame index. Two numbers for the same frame. | "Not produced" and "produced but not presented" were indistinguishable. |
| **N37** | The slow-fetch warning did not say which path it was on. | A paused still's blocking decode read as a live-path contract violation. |

### 12.2 What changed

- **The decoder knows the media's real last frame.** The probe reads the last
  video packet's PTS (a bounded ffprobe `-read_intervals` call at open time),
  and every "how close to the end are we?" question — the clamp, the tail
  zone, the EOS floor, the seek position — is asked about the VIDEO, not the
  container. The tail seek lands ON the last frame: **one spawn**, and the
  last VALID frame.
- **The tail is resolved OFF the render thread.** A tail request that no live
  child covers is decoded by the warmer and memoized under the requested
  index; the render's request is then a CACHE HIT. The blocking path refuses
  to open a doomed child for a tail it cannot serve.
- **One correlation across the chain.** The transport frame index is fanned
  out to every provider, so a peek miss, a tail resolution and a prime name
  the same frame the shell's lines do. The shell prints one correlated line
  per second for the transport→render→publish leg (`[NATIVE-PREVIEW][TICK]`)
  and one for the presentation leg (`[NATIVE-PREVIEW][PRESENT]`, with the
  frame's age). Both are throttled to 1/s — a per-frame flood saturated the
  WebView2 UI thread (N14).
- **The path is named.** The slow-fetch line says `LIVE (…)` or
  `PAUSED still (…)`.

### 12.3 The tests

| Test | What it holds |
|---|---|
| `a_request_past_the_end_resolves_to_the_last_valid_frame` | The tail resolves to the media's REAL last frame in **ONE seek** (the dead-zone fixture: 2.0 s of picture inside a 2.09 s container — the production case). |
| `the_warmer_resolves_the_tail_so_the_render_never_spawns_for_it` | The render never spawns a decoder for a tail frame. |

---

## 13. Where the code is now (the decoder's tail path)

| Concern | Location |
|---|---|
| The media's real last frame (the probe) | `rust/export/crates/decoder/src/lib.rs` — `probe_last_video_pts` |
| The clamp / the tail zone / the seek position | `rust/export/crates/decoder/src/lib.rs` — `last_decodable_ms`, `effective_duration_ms`, `decode_frame_sync_with_timeout` |
| The tail resolved off the render thread | `rust/export/crates/decoder/src/streaming.rs` — `prime_tail_frame`, `resolve_tail_frame` |
| The consumer-owned window pool | `rust/export/crates/decoder/src/streaming.rs` — `ensure_live_shared` |
| The transport frame index | `rust/export/crates/decoder/src/lib.rs` — `note_frame_index` / `frame_context` |
| The correlated tick / present lines | `apps/desktop/src-tauri/src/lib.rs` — `report_tick_line`, the delivery worker's present line |

## 14. Phase 5b - the frozen live picture (N38)

**Symptom.** Audio advanced through a 17 s play; the picture never changed.
Pause repainted correctly. Browser console:
`workerState:"waiting"`, `workerLoops:0`, `workerDesiredSeen:0`,
`schedPublished:1997`, `sharedBridge:"installed"` but `sharedReceived:0`.
No shell `[TICK]`, `[RENDER]` or `[PRESENT]` line existed for the play.

**First broken stage.** Not the decoder, not the evaluator, not the sink. The
render worker never left its park: `PreviewRunState::from_parts(cfg.enabled,
transport.playing)` read `cfg.enabled=false`. Every render in the capture was an
on-demand pause command, which bypasses the worker.

**Why the shell was disabled.** `octavius_preview_config` writes all three
fields (`enabled`, `width`, `height`). The surface's first resize used the same
command and replayed `previewEnabled` — the last **confirmed** value, `false`
until the always-on enable's round-trip resolves. Two Tauri command threads ran
the enable (`true`) and that resize (`false`); the resize landed last, so the
shell held `enabled=false` while the UI held `true`.

**Why it is fixed structurally.** A non-toggle configure now replays the
**requested** state, armed synchronously before the IPC (initial value `true`,
matching Lock 6 `NativeOnly`, because React child effects run before parent
effects). Only the newest explicit call may update the confirmed belief, so an
out-of-order response cannot overwrite a newer decision. The always-on starter
re-asserts `true` with bounded backoff if the shell answers `false` — with no
off switch in the product, that answer is always a racing or rejected write.

**How to read the next capture.** One of these must appear during play:

- `[NATIVE-PREVIEW][TICK] worker RUNNING (live path open)` — the gate opened;
- `[NATIVE-PREVIEW][TICK] transport -> render -> publish ... outcome=published`
  (or `published-cache`) about once a second — frames are being produced;
- `[NATIVE-PREVIEW][PRESENT]` with a bounded `age_ms` — pixels are reaching the
  surface;
- browser console `[PV] ipc preview_config ... -> shell enabled=true`.

If the gate is closed while playing, the shell now prints a `WARN` naming
`cfg.enabled` and `transport.playing`; if it is open but starved, the
`outcome=held-fast` / `held-underrun` / `no-desired` line says which stage is
responsible. A silent play is no longer reachable while the worker runs.



## 15. Phase 6 - the presentation path: honest metrics, and a governor that answers to the right cost (N39-N41)

The live worker publishes frames; the page drew ~3/s while the shell posted
~23/s. Three things had to be true before that gap could be MEASURED rather
than guessed at, and all three are now in the tree.

### 15.1 The frame age was measuring app uptime, not latency (N39)

`[PRESENT] age_ms` was `monotonic_uptime - descriptor.timestamp_us()`. Media
time starts at the clip; monotonic time starts at process boot. The
difference reads as app uptime - it stayed nearly constant while both advanced
at 1x, so a healthy 30 fps preview looked like it was serving 57-second-old
frames.

**The age is now the interval between two monotonic stamps of the SAME frame.**

- `FrameDescriptor` carries `received_at: std::time::Instant`, stamped when the
  frame enters the presentation queue (ring publish). The stamp travels WITH
  the frame, so a coalesced frame keeps its own - a single shared timestamp
  could belong to a newer frame than the one presented.
- `SharedBufferReceipt` carries `received_at` plus `presented_at` (taken when
  the shared-buffer post completes). `receipt.age()` is their difference:
  one clock domain, one frame.

**Four quantities, kept apart.** A low presentation rate must never be read as
high per-frame latency, so the `[PRESENT]` line now reports them separately:

| Field | Meaning |
| --- | --- |
| `age_ms` | frame age: receipt -> presentation, THIS frame |
| `present_interval_ms` | presentation interval: time since the previous presented frame |
| `coalesced` | received frames superseded before presentation |
| (rate) | successfully presented frames per second - the JS `shared-preview` section |

Pinned by `the_receipt_stamp_is_a_monotonic_instant_taken_at_publish_time`,
`a_coalesced_frame_keeps_its_own_stamp`,
`the_receipt_age_is_the_interval_between_its_own_two_stamps` and
`a_receipt_age_never_depends_on_the_media_position`.

### 15.2 The governor was shrinking the resolution for a cost it could not recover (N40)

The governor answered to the TOTAL frame time, which includes fixed overhead.
A smaller raster makes none of that cheaper, so it traded image quality for
nothing: the capture shows `gov` walking `1 -> 0.75 -> 0.55 -> 0.4` (raster
180x320) while `[GPU_SLOW_FRAME] other_us` stayed at 30-68 ms - the dominant
cost was the part resolution does not touch.

Worse, the RECOVERY direction compared the total against 70% of budget, so
whenever fixed overhead alone consumed most of the budget the governor could
NEVER give the resolution back.

**One cost model, both directions.** `PreviewTiming::resolution_sensitive_us()`
sums only the per-pixel stages: `effects`, `composite`, `grading`,
`transition`, `readback`, `scale`. It EXCLUDES:

- `decode` - the GPU Media node span is `provider get_frame + decode + texture
  upload`, so it MIXES a source-bound component with a resolution-sensitive
  one. Ordinary compressed-video decoding does not become proportionally
  cheaper when the OUTPUT resolution drops, and the upload share is not
  separable with the timings available today. It is therefore treated as
  UNKNOWN: visible in telemetry, never a reason to change resolution.
- the evaluation/scheduling stages, and the `other_us` remainder (graph
  construction, per-node dispatch, loop overhead) - fixed per frame.

The pure `governor_decision()` then uses that ONE model in BOTH directions:

- step DOWN when the sensitive cost is persistently above 80% of budget;
- step UP when it is persistently below 50% of budget;
- HOLD when the measurement is inconclusive.

The existing hysteresis (`GOVERNOR_DOWN_STEPS = 3`, `GOVERNOR_UP_STEPS = 45`)
and the quality ladder are unchanged, and `other_us` stays visible in the
overrun telemetry without being able to trigger a reduction. The
`[RENDER] live overrun` line now carries `sensitive=` (the governor's actual
basis) and is emitted at most once per second instead of once per
over-budget frame.

### 15.3 The diagnostics layer re-introduced the N14 flood on a new channel (N41)

N14 fixed the per-frame transport trace. The perf probe added later brought
the same class of load back on a different channel: `emit("long-task")`
printed one console line per observed long task, while the 1-second
aggregation meant to replace it lived behind `mergePerfSection` - which is
PROBE-GATED. With the probe OFF (the default) the aggregation was invisible
and the per-event line was always on. The instrument was the load.

`emit()` no longer prints per-event `long-task` lines; the 1-second aggregate
prints one line carrying `count`, `totalMs`, `worstMs` and `worstMarks`. The
bounded ring buffer and the subscriber feed still receive EVERY event, so the
evidence is intact - only the flood is gone.

The frame-skip warn had the same shape and is throttled to at most one per
second, with a SEPARATE 1-second `FRAME SKIP SUMMARY` carrying
`framesSinceLast` and `worstDeltaMs`. The two gates are deliberately
independent: sharing one timestamp made them mutually exclusive, so the
summary never fired.

Pinned by `tests/diagnostics-rate-limit.test.ts` (5 tests).

### 15.4 The verification sequence - and what each run must record

Run these IN ORDER. Do not capture N19 before the baseline is stable: a
misleading frame-age metric or a governor answering to the wrong cost signal
makes every later reading worthless.

**Step 1 - instrumentation and governor tests (already green).**

```
cd apps/desktop/src-tauri
$env:RUSTFLAGS="-Awarnings"; $env:OCTAVIUS_PREVIEW_BACKEND="cpu"
cargo test --lib -j 1          # 1006 passed

cd ../../editor-ui
node --import tsx --test tests/native-preview-*.test.ts tests/preview-diag-contract.test.ts tests/render-loop-hygiene.test.ts tests/diagnostics-rate-limit.test.ts tests/perf-taps.test.ts
                                 # 201 passed
```

**Step 2 - baseline playback, NO effects.** Play the clip for >= 20 s.

**Step 3 - transition playback, NO additional effect.** Play across the
additive-dissolve window (8859.10-9359.10 ms, midpoint 9109 ms).

**Step 4 - effect during the transition.** This is the N19 capture, and only
after steps 2 and 3 are stable.

**Record these over comparable windows (one measurement window, all of them):**

| Signal | Where | What it tells you |
| --- | --- | --- |
| `age_ms` | `[PRESENT]` (terminal) | per-frame latency of the frame presented |
| `present_interval_ms` | `[PRESENT]` (terminal) | presentation cadence |
| `coalesced` | `[PRESENT]` (terminal) | frames superseded before presentation |
| `sharedReceived` / `sharedPresented` / `sharedCoalesced` | browser console | delivery-to-presentation gap |
| `arrivalsPerSec` / `uploadsPerSec` / `presentGapP50/P95/MaxMs` | browser console (`shared-preview` section) | producer cadence vs. display cadence |
| `long-tasks: count= totalMs= worstMs= worstMarks=` | browser console, 1/s | the aggregated long-task evidence - ONE line per second, not a flood |
| `FRAME SKIP SUMMARY: framesSinceLast= worstDeltaMs=` | browser console, 1/s | the RAF cadence |
| `sensitive=` and the stage breakdown | `[RENDER] live overrun` (terminal), 1/s | what the governor is reacting to |
| `gov=` | `[RENDER] live overrun` (terminal) | the resolution rung the governor chose, and whether it moves |

**READING THE RESULT.** Coalescing is not a failure: if the producer runs at
30-60 FPS and the display presents at a lower rate, some coalescing is
CORRECT. The target is responsive playback at the intended display cadence -
not presenting every produced frame. What must hold:

- `sharedPresented` tracks the display cadence, and the picture is smooth;
- `age_ms` is bounded by a frame or two (NOT tens of seconds);
- `present_interval_ms` is stable;
- the long-task line is ONE line per second, and `worstMarks` NAMES the span
  that blocked the thread;
- `gov` does NOT walk down the ladder while `sensitive` stays low - that was
  the N40 bug, and a repeat means the cost model is still wrong.

**A CAVEAT ON THE GOVERNOR.** Step 4 (an effect during a transition) adds
per-pixel work to `effects` and `transition`, which ARE resolution-sensitive,
so the governor may legitimately step down during that capture. Compare
`gov` against `sensitive`, not against the baseline: a step down with a high
`sensitive` is the governor working; a step down with a LOW `sensitive` is the
N40 regression.


## 16. Phase 7 - the congestion timeout was a dead bridge (N43)

### 16.1 The finding

The dev build stalled and froze the preview picture. The packaged build was
perfect. That difference is the whole clue: the *preview code* was correct,
and the dev build changed only the LOAD on the WebView2 UI thread.

The chain, end to end, with the code that made it possible:

1. **The UI thread does the pixels.** `preview_sink.rs` `copy_nonoverlapping`
   of the full frame runs inside the `with_webview` closure - on the WebView2
   UI thread, alongside React and Tauri IPC.

2. **The dev build loads that thread.** Every `console.log` is intercepted by
   the Next.js dev overlay and forwarded to the dev server. The repository
   already documented this at `bridge/preview-diag.ts`:

   > *"the WebView2 UI thread is the SAME thread that has to acknowledge the
   > shared-buffer presentation post. A saturated UI thread makes that ack
   > miss its 100 ms deadline, the sink latches the PNG fallback, and every
   > frame then pays a PNG encode it did not need - the trace becomes the
   > stutter it was meant to diagnose."*

3. **The delivery thread blocks.** `post_shared_frame` waits on
   `rx.recv_timeout(SHARED_POST_TIMEOUT)` - 100 ms.

4. **A timeout was treated as a dead bridge.** `BridgeTimeout` sat in the
   same `should_fallback()` set as `BridgeUnavailable` and
   `BridgePostFailed`, so `SinkStickiness::on_shared_failed()` counted it.

5. **Three timeouts latched the PNG fallback** (`STICKY_AFTER_FAILURES = 3`),
   for `PROBE_INTERVAL_FRAMES = 30` frames.

6. **The fallback is heavier and runs on the same thread.** PNG encode +
   base64 + IPC emit, at 15 fps, delivered through the congested UI thread.

7. **It fed back into the renderer.** `preview_sink_us_ema` was updated for
   ANY `Ok` outcome, so a congestion timeout inflated the render lead. A lead
   that overshoots asks for a frame the decoder has not produced - a
   guaranteed underrun - which collapses the lead, which **holds the last
   frame**.

Step 7 is why the symptom was a FROZEN PICTURE rather than a stutter, and
step 2 is why only the dev build showed it.

### 16.2 The fix

**Congestion is classified separately from structural failure.**

| Failure | Meaning | Fallback | Latches? |
| --- | --- | --- | --- |
| `BridgeTimeout` | the UI thread was busy | no - frame dropped | **no** |
| `BridgeUnavailable` | no reachable surface | yes | yes |
| `BridgePostFailed` | the COM post was rejected | yes | yes |
| `UnsupportedPixelSource` | the pixels are not RGBA | yes | yes |

`BridgePostFailed` is deliberately NOT treated as transient: a rejected post
can mean a destroyed webview or an invalid target, so it must not be assumed
recoverable.

- A congestion **drops the frame** (`PreviewSinkOutcome::DroppedCongested`).
  The ring is newest-wins, so the next frame replaces it and the drop is
  free. The PNG fallback is not an option: it is heavier than the shared
  path and reaches the page through the same busy thread.
- The latch is **never armed by congestion**. `on_shared_congested()` counts
  it as telemetry only. Only a successful shared post clears the structural
  streak.
- The render lead is now fed **only by frames that painted**
  (`PreviewSinkOutcome::painted()`). A dropped or held frame never put a
  pixel on screen, so its duration is not a pipeline delay that pixels
  experienced.

This is the smallest change that breaks the loop. The N39-N42 work is
untouched.

### 16.3 The development performance mode

`utils/perf-mode.ts` lets a developer silence the console flood while
benchmarking playback, because the dev build can otherwise poison the very
measurement it is taking.

```js
globalThis.__OCTAVIUS_PERF_MODE__ = true   // runtime, no reload
localStorage["octavius:perf-mode"] = "1"   // persists per origin
?perf=quiet                                 // URL parameter
```

With the mode on:

- `[PV]` lines and diagnostic events do not reach the console;
- they are **kept in a bounded ring** (`readSuppressed()`), not lost;
- the perf probe is disarmed (it brackets the per-frame upload);
- **error-class lines still print** - a failed frame must never be silent.

`perfModeEnabled()` is a single property read, because it is consulted from
the per-frame path.

### 16.4 Verification

```
cd apps/desktop/src-tauri
$env:RUSTFLAGS="-Awarnings"; $env:OCTAVIUS_PREVIEW_BACKEND="cpu"
cargo test --lib -j 6          # 1015 passed

cd ../../editor-ui
node --import tsx --test tests/native-preview-*.test.ts tests/preview-diag-contract.test.ts \
  tests/render-loop-hygiene.test.ts tests/diagnostics-rate-limit.test.ts \
  tests/perf-taps.test.ts tests/perf-mode.test.ts
                                 # 208 passed
```

### 16.5 What is still unmeasured

The amplifier is fixed by code path and proven by the packaged-build
comparison. The exact trigger in the dev build is still not isolated: console
forwarding is the documented suspect, and React's development build /
webpack's dev bundle are the alternatives. The performance mode above splits
them - if the dev build is smooth with the mode on and DevTools closed, the
diagnostic path was the trigger.

**The dev build still needs a playback run.** The packaged build being
perfect is evidence that the preview pipeline is sound; it is not evidence
that the dev build is now smooth.

## 17. Phase 8 - the donor transition family, ported end to end (N47-N57)

### 17.1 What was wrong

The Adopted Transitions catalogue promised donor-faithful kernels it did not
have, and nothing could see it: the only transition parity gate parsed the
MAIN Transitions tab, never the Adopted catalogue. Three rows were marked
`ready` with no vendored kernel, four notes described behaviour the code does
not have, and the catalogue was missing 33 of the donor's 112 transition ids.

Underneath that, three structural defects:

1. **The donor's transitions are IMAGE-LEVEL** - they paint a whole frame and
   resample A and B away from the current pixel (a mosaic samples at a block
   centre, a wipe samples along a scalar FIELD, a card flip samples a warped
   quad). Octavius's transition path was PER-PIXEL, so not one donor
   transition could be expressed in it.
2. **The Rust transition registry was generated from a frozen source that no
   longer exists** (`video-editor/...`, a tree that is not in this checkout),
   so it had drifted from the live panel. `encode_transition_params` only
   emits a control the registry DECLARES, and an undeclared control passes
   through only when it is already numeric - so every SELECT (a string) and
   every TOGGLE (a bool) was silently dropped. `splitDirection`,
   `dipColor`, `shadow` and `backContent` were dead controls.
3. **There was no tier for "a donor kernel with no WGSL shader yet."** A kind
   in that state either failed preflight or was rendered by the GPU with a
   DIFFERENT algorithm than the CPU.

### 17.2 The port

`rust/export/crates/renderer/src/vendor/transitions/` now holds the donor's
shared maths, the donor's `Image` and its three samplers
(`frame.rs`), and the seven donor modules:

| Vendored module | Donor source | Kinds |
|---|---|---|
| `wipe.rs` | `transitions/wipe.rs` | 16 (the field wipe engine) |
| `motion.rs` | `transitions/motion.rs` | 26 |
| `lights.rs` | `transitions/lights.rs` | 16 |
| `grunge.rs` | `transitions/grunge.rs` | 10 |
| `special.rs` | `transitions/special.rs` | 11 |
| `legacy.rs` | `transitions/legacy.rs` | 27 (including the `_legacy` aliases) |
| `cards.rs` | `transitions/cards.rs` | the 3D-quad building block |
| `dissolve.rs` | `transitions/dissolve.rs` | 6 (4 per-pixel + 2 image-level) |

The renderer's existing image-level path (`apply_transition_frame`) carries
them; the donor's maths is verbatim. The adaptations are the ones listed in
`docs/20_SUBSYSTEM_SPECS/integration/DONOR_TRANSITION_PORTING.md`: `Tx` became `Ctx` (a one-word change per
call site), the donor's `Image` became a vendored type, `paint` returns a
flat buffer, `rayon` became sequential loops, and the working scale is 1.

The donor's DEFINITION DEFAULTS are restored (`donor_default`), so an absent
parameter reads the donor's default and not 0 - without them `direction`
would read "From North" instead of "From West" and `motion_blur` would be 0.

The catalogue is now the COMPLETE 112-row donor inventory: every id the donor
registers has a row, and every row's status is provable by a test.

### 17.3 The CPU-only tier

A ported donor transition has a CPU kernel and (for now) no WGSL shader.
`CPU_ONLY_TRANSITION_KINDS` is the machine-checkable statement of that, and
a kind in it LEAVES `SUPPORTED_TRANSITION_KINDS` (the GPU-renderable list)
deliberately: the GPU would otherwise draw a DIFFERENT algorithm than the
CPU, and the preview would not match the export.

The export's backend selection routes such a project to the CPU backend, so
the result is the donor's. **The cost is real**: an export of a project that
uses one of these transitions runs on the CPU. `cross-dissolve` is the one
donor legacy kernel that IS the host's algorithm (a plain linear mix), so it
keeps its GPU shader.

### 17.4 The gates

`rust/export/tests/tests/transition_param_parity.rs` (8 tests) and
`apps/editor-ui/tests/adopted-transitions.test.ts` (8 tests) now prove:

- the Rust registry mirrors the live panel;
- every key the CPU renderer and the GPU executor read is DECLARED in the
  registry or is a documented retired spelling;
- every CPU-implemented kind is known, catalogued and in exactly one
  rendering tier, and the two tiers are disjoint;
- every Adopted row names a real donor transition;
- every `ready` row names a dispatched, verified kind, and every
  `pending-kernel` row does not.

### 17.5 Verification

```
cd rust/export; cargo test -p ner-preflight -p ner-renderer -p ner-evaluation -p ner-effects --lib
cd rust/export; cargo test -p integration-tests
cd apps/desktop/src-tauri; cargo test --lib -j 6
cd apps/editor-ui; node --import tsx --test tests/*.test.ts
```

The donor's own golden fingerprints are the reference: the motion port is
bit-identical to the donor for all 78 (kind, progress) combinations through
the same 8-bit sRGB round-trip Octavius's buffers force.
