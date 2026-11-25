# Session Context — Octavius Native Preview

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical snapshot. The audible preview authority is now the native `AudioSession` (`rust/engine/crates/octavius-playback/src/audio_session.rs`): render worker → 128-frame blocks → SPSC ring (default 2048 f ≈ 42.7 ms) → zero-DSP cpal callback. Web Audio is dev/test-only. Specifically:
> - **N27 remains OPEN** — the legacy `CpalSink` still performs a whole-project render on load and is still the drift-corrected legacy path (`playback_clock.rs:368-383`); its callback is not RT-safe (`audio_sink.rs:458, :511`). The 8328 ms figure in this document was re-verified as "still the only recorded buffer-load number" on 2026-11-09; **hardware unrecorded**.
> - No per-effect CPU cost tables, dropout counters, underrun telemetry, min-spec hardware, or bus/track-level FX exist anywhere in this repo; `batch_2b_stage_b_streaming_benchmark` output was never archived.
> - **A/V drift has never been measured**; the native session path has no drift correction.
> - Measured render-pipeline numbers in this document (N20, N23, N27, N33, N35, N39, N44, etc.) are single-capture point values with hardware unrecorded; they are not reproducible baselines and were not re-measured on 2026-11-09.

**Generated:** 20 Oct 2026
**Repo:** `D:\Octavius_Studio_Native` (Windows, PowerShell, Tauri + React + Rust)
**Baseline commit:** `534fd988`
**HEAD at this writing:** `681218af`
**Commits since baseline:** 179 · **Files changed since baseline:** 175
**Repo totals:** 3 967 commits · 2 172 tracked files

> This document is the durable handoff for the native-preview work. It records
> what was done, in which file, with which evidence, what is still open, and
> exactly how to re-run every gate. The live tracker of findings is
> `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` (1 037 lines). The
> authoritative spec is `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md`
> (56 236 bytes).

---

## 1. The task, in one paragraph

The desktop app's native preview **stutters**: frames miss the 33.3 ms budget
(30 fps). The user supplied a terminal log, a browser console log, and an
external analysis claiming the decoder-cursor pool blocks live playback. The
job was to diagnose from logs by reading the code, then fix — with the
constraint that the C14 manual acceptance pass (12 scenarios) is performed by
the **user**, not by an agent.

**The external analysis turned out to be roughly half right.** Its central
claim — that the decoder-cursor pool blocks live playback — is **wrong**. See
§7 (N15). The real cost centres are different, and two of them are now fixed.

---

## 2. Repository map (what lives where)

| Path | What it is |
|---|---|
| `apps/editor-ui/` | React/Next editor UI. `src/features/editor/{bridge,player,panels,engine,render,timeline,hooks}`; tests in `tests/` (232 `.test.ts` files). |
| `apps/desktop/src-tauri/` | Tauri shell, its own Cargo workspace (`octavius-tauri-shell`). `src/lib.rs` ~16 k lines, `src/media_providers.rs`, `src/preview_pipeline.rs`, `src/preview_sink.rs`. |
| `rust/engine/` | Workspace: `octavius-core` (model + reducer), `octavius-playback` (scene, frame cache, fast path), plus 4 more crates. |
| `rust/export/` | Workspace: `evaluation`, `renderer`, `render-graph`, `gpu`, `decoder`, `effects`, `runtime`, `preflight`, `audio`, + tests. 16 crates. |
| `verify/` | `bridge-wiring-gate.mjs` (the dispatch-facade gate), `capture-preview.mjs`, `capture-native.ps1`, `parity/`. |
| `docs/` | The spec, the live tracker, `PREVIEW_DIAGNOSTICS.md` (operator manual), `agent_CONTEXT_FOR_PREVIEW.md` (an earlier handoff), this file. |

---

## 3. The tracker and its clusters

`docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` is the single live
document. It has one section per cluster **C0–C14**, a findings table
**N1–N21**, and the C14 script.

| Cluster | State | What remains |
|---|---|---|
| C0 baseline + reconciliation | ✅ complete | — |
| C1 live decode outcome | ✅ complete | — |
| C2 frame identity | ◐ partial | the consolidation refactor (4 identity types → 1) is **NOT started** |
| C3 same-source provider identity | ✅ complete | one shared conflict rule (shell + export) |
| C4 failure gates + atomic insert | ✅ complete | — |
| C5 transition parameter contract | ✅ complete | — |
| C6 transition shape parity | ✅ complete | — |
| C7 effect controls / params / keyframes | ✅ complete | — |
| C8 colour grading | ✅ complete | desktop "Original" half now explicitly labelled unavailable |
| C9 GPU / resource bounds | ◐ partial | render-target reuse (9.2), topology-order caching (9.3), the decoder memo cache |
| C10 command facade | ✅ complete | 18 documented exemptions, each with an in-file reason |
| C11 timeline defects | ✅ complete | — |
| C12 asset / project scoping | ✅ complete | — |
| C13 cross-cutting verification | ✅ complete | — |
| C14 manual acceptance | ☐ **not started — needs the human + the built app** | the 12 scenarios (§10) |

---

## 4. What was actually built (per cluster)

### C0 — baseline + reconciliation
Five parallel audits were reconciled against the tree. Headline: the
`cargo test --workspace` gate was **stopping at the first failing target**, so
the export workspace had been hiding failures. Every Rust suite now runs with
`--no-fail-fast`.

### C1 — live decode outcome classification
A live `try_get_frame()` miss is now an **UNDERRUN**, never a `DecodeFailed`.
Byte-pattern frame validation (`all bytes == 16`) was deleted in 4 places and
replaced with metadata validation: `VideoFrame.synthetic: bool` (producer-set),
`FramePayloadProblem`, `frame_payload_problem()`, `is_valid_frame()`,
`is_usable_frame()`. Cancellation is not a decode failure; the worker checks
**hard failure → underrun → render error** in that order on both paths. No
blank placeholder is published on a miss.

### C3 — same-source transition provider identity (the big one)
The shell already had a conflict-based cursor pool. What was missing:
a **map-level** test (the old test only proved slot allocation — "correct key
does not prove the registry"), the conflict rule **shared** with the export
runtime, the export map carrying clip-specific keys, the fast path and the
warmer resolving the clip's own cursor, and an explicit capacity outcome.

- Capacity exhaustion is now a **typed deferral** (`CAPACITY_EXHAUSTED`,
  `rust/export/crates/decoder/src/streaming.rs:281`), not a silent eviction of
  a cursor whose owner the provider does not know.
- In-flight leases are **never** reassigned; the cursor token is derived from
  the deterministic conflict allocation, so slot identity is stable for the
  project's life.
- A capacity exhaustion can never publish a wrong-timestamp frame: `try_peek_frame`
  only serves a stream whose buffered range **covers** the requested timestamp,
  and the blocking path replaces its cursor rather than serving a stale frame.
- **N8** — the map-level test found a real bug the key-level test could not: a
  clip could keep a route to a **deleted** cursor when the conflict allocation
  changed, and would render **transparent with no failure recorded**. Fixed by
  pruning routes to live cursors and re-binding reused slots on every snapshot.
- New: `rust/export/crates/evaluation/src/cursor_slots.rs` (397 lines),
  `rust/export/crates/runtime/src/provider_map.rs` (242 lines).

### C4 — failure gates and atomic cache insert
The render-error path now applies the same gate order as the success path.
The prime path uses one atomic helper (`AppState::live_cache_insert`) instead of
check-then-lock-again. `last_good_media` is keyed by the clip's **stable
provider key** (the old graph-node id was positional — `__node_7` meant "the
7th visible clip in THIS frame") and is explicitly invalidated on
device/session change via `invalidate_held_media()`.

### C5 / C6 — transition contract + shape parity
`STRUCTURAL_TRANSITION_KEYS` (`duration, easing, alignment, reverse, placement`)
never become shader uniforms — filtered in **both** the Rust encoder
(`rust/engine/crates/octavius-core/src/transitions.rs`) and the TS encoder
(`apps/editor-ui/src/features/editor/transitions/params.ts`). Circle/iris got
**one** aspect-corrected max-radius law applied to the CPU renderer, the WGSL
kernel (with a new `aspect` uniform) and the GLSL reference. Softness is
normalised once (a 666× bug was found). `dipColor` moved to 0..1. Missing
BETWEEN partner used to `panic!` and kill the render worker — now typed.

### C7 — effect controls
`apps/editor-ui/src/features/editor/engine/effect-param-coalescer.ts` — rAF
coalescing keyed `(clipId, effectId, paramKey)` (not a single slot: two controls
changed in one frame must not overwrite each other), with a local draft so the
thumb still follows the pointer.

### C8 — colour grading
Curves pass order CPU == GPU == browser (verified). Nested dotted property
paths. A 49-float global-grading uniform with an order test. The HSL feather
was hard-coded to 2 % on the native side — now a real field. The orphan
`render/color-grading-engine.ts` was **labelled DEPRECATED — REFERENCE ONLY**
rather than implemented (implementing it would create a second source of
truth).

### C9 — GPU/resource bounds
- 9.1: `gpu/src/buffer_pool.rs`, `gpu/src/pipeline_cache.rs` and
  `gpu/src/texture.rs` were **dead** — no caller outside their own file.
  **Deleted**, along with the executor's dead `textures` field. Leaving them
  made it look like the renderer had a texture/pipeline cache when it had none.
- 9.4: the frame cache is **byte-budgeted** (`DEFAULT_FRAME_CACHE_BYTE_BUDGET`,
  128 MB) as well as count-bounded; PNG encodes count against it.
- 9.5: `last_good_media` is an LRU bounded by both entries (8) and bytes
  (256 MB), with a running byte total.
- 9.6: new `gpu/src/readback_ring.rs` — a bounded, reusable GPU-mappable pool.
  **No** synchronous `Maintain::Wait` + `recv`.
- 9.2 (render-target reuse) and 9.3 (topological order caching) are **not
  started** — performance items with no known defect behind them.

### C10 — command facade / native authority
`apps/editor-ui/tests/editor-dispatch-authority.test.ts` **scans the production
sources and fails** on any direct `engineStore.dispatch(` outside an explicit,
per-file, exact-count allow-list. It is verified to fail on an injected bypass
and names the file and the delta.

### C11 — timeline defects
Zoom Fit is now `W_px / (100 × D_s)` in one canonical place
(`engine/time-scale.ts::fitZoom`), shared by the header and the AI `set_zoom`
tool (the AI tool divided by milliseconds — 10× off). Locked-track enforcement
lives in the **reducer**, so AI tools and the clipboard are covered too.

### C12 — asset / project scoping
`resolve_clip_asset_in_project` resolves by asset **identity** (the record must
be registered in *this* project's `media_assets`) and otherwise requires the
path to be **contained** in this project's assets dir. Resolution happens
before any cursor is reused or opened.

### C13 — cross-cutting verification
See §9 (gates).

### README rewrite (separate from the cluster list)
`Readme.md` was rewritten **1 342 → 2 470 lines** with **34 mermaid blocks**,
all validated against mermaid v12.2.0. Committed as `b39f1d59` + `123c4dc2`.

---

## 5. The findings table (N1–N21)

Every row is in the tracker at
`docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md:87-108`.

### Fixed

| # | Finding | Fix | Where |
|---|---|---|---|
| N1 | `golden_dissolve_transition` failure was a **stale fixture**, not a renderer bug. | Golden regenerated from the current renderer through the harness's own bootstrap path; now loads with a snapshot-hash match, MSE 0.0000, GPU and CPU byte-identical (ssim 1.000000). | `rust/export/tests/fixtures/golden/golden-dissolve/frame_3.golden` |
| N2 | `cargo test --workspace` stops at the first failing target. | Every Rust suite now runs `--no-fail-fast`. | all Rust suites |
| N3 | `transition_between_ab_invariant` used a `colormatte` fixture; the evaluator refuses to route a non-visual clip into a transition, so the transition was SKIPPED and the invariant had **never been exercised for 68 of the 71 catalog kinds**. | Fixture now uses `video` clips with a `src` + a solid-colour provider. Passes for all 71 kinds. | `rust/export/tests/tests/transition_between_ab_invariant.rs` |
| N4 | The CPU renderer resolved the provider by bare `src`, so every clip of one file shared a decoder cursor. | CPU path resolves `provider_key` first, bare `src` as a logged fallback. | `rust/export/crates/renderer/src/lib.rs` |
| N5 | `transition_export_matrix` had the same fixture defect + an empty provider map — the whole 104-kind × 3-placement matrix was measuring a **hard cut**. | Same fixture fix; the matrix now genuinely renders every kind. | `rust/export/tests/tests/transition_export_matrix.rs` |
| N6 | Three GPU executor tests asserted the **retired** contract "a live miss is a recorded `DecodeFailed`". | They now assert the new contract: no fetch failure recorded, underrun counter moves correctly, the starved side's channel is still absent. | `rust/export/crates/gpu/tests/executor_test.rs` |
| N7 | `test_live_media_node_never_waits_on_a_stalled_decoder` failed intermittently at `-j 2` (553 ms, 601 ms vs a 500 ms bound), passed at `-j 1`. | **Cross-binary GPU contention**, not a blocked decoder. The deterministic assertion (`blocking_calls == 0`) is now first and strict; the wall-clock bound is a 5 s hang guard. | `rust/export/crates/gpu/tests/executor_test.rs` |
| N8 | The provider cache pruned routes on the key alone → a route could point at a just-dropped cursor → the clip rendered **transparent with no failure recorded**. | Prune routes to live cursors; re-bind reused slots on every snapshot. Test: `a_clip_that_stops_overlapping_shares_the_remaining_consumer_s_cursor`. | `apps/desktop/src-tauri/src/media_providers.rs` |
| N10 | The provider key was computed from **different `src` strings at different sites** (the shell trimmed, the evaluator did not) — a padded `src` silently fell back to the shared cursor. | Normalisation happens **once**, inside the canonical `provider_key_for`. Test: `a_padded_src_names_the_same_cursor_as_a_trimmed_one`. | `rust/export/crates/evaluation/src/types.rs` |
| N11 | The provider cache dropped a decoder — killing an ffmpeg child and joining a reader thread — **while holding the cache mutex**. | Handles moved out of the map and dropped **after** the lock is released (prune path and wrong-project path). | `apps/desktop/src-tauri/src/media_providers.rs` |
| N12 | **The media library could drift out of the project, and a drifted clip rendered BLACK.** A media row, a `MediaAsset` record and a clip's `src` are three separate records; nothing reconciled them. A restored row could name a file outside the project while the project already held identical content in its own content-addressed storage → the clip named an unregistered asset → blank frame + "clip not shown", while the audio companion played fine. | **Two halves.** (a) **Adopt**: a boot pass adopts every out-of-project row into project storage and re-points the clips. (b) **Repair**: a clip whose asset *record* was lost but whose *file* is inside the project now resolves through that file. Cross-project refusal untouched. | `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts` (new) · `media_providers.rs` |
| N13 | **The browser's project assets directory was stale for the whole session** — `octavius_assets_init` ran *before* the hydrate, so it named the pre-hydrate project. | The boot sequence asks for the assets dir **again** after the hydrate. | `apps/editor-ui/src/features/editor/editor.tsx` |
| N14 | **The per-frame diagnostic trace saturated the UI thread, and the presentation failure was downstream of it.** | `pvLogThrottled` carries the per-frame line at 1/s; the unguarded zoom log is behind the diag gate. | `preview-diag.ts` · `native-preview-scrub.ts` · `use-zoom.tsx` |
| N17 | The "clip media asset record missing" repair fired on **every** render request → 60–120 WARN lines/second. | Rate-limited to 1/minute per (project, clip, asset); and the adopted asset is registered under the **row's id** so the repair isn't needed at all. | `media_providers.rs` · `media-reconciliation.ts` |
| N18 | **The effect chain is complete — now proven, not assumed.** (see §6) | New end-to-end test. | `media_providers.rs` |

### Open / documented

| # | Finding | Status |
|---|---|---|
| N9 | The shell's unit-test binary sometimes exits `STATUS_HEAP_CORRUPTION` after every test passed. Windows event log names `nvoglv64.dll` (NVIDIA GL driver) being *unloaded* while a driver thread is still inside it. Vendor-driver teardown race. | **Pre-existing, documented, not fixed.** Measured: 3/10 runs crash with the new tests skipped, 6/10 with them, 1/12 with `OCTAVIUS_PREVIEW_BACKEND=cpu`. Test *results* green every time; only the exit code is flaky. |
| N15 | **The "decoder-cursor-capacity-exhausted" warning is the WARMER's, not the live path's.** The capacity check only fires when `allow_concurrent_windows` is true — only the primer (`streaming.rs:483`). The live path (`get_frame`, `streaming.rs:1323`) passes `false` and therefore never defers: it **kills and respawns** the child. The harm is the respawn cost (`restarts=7`, `prime_us=265166`, `fetch_us=652294`), not the deferral. | **OPEN — reclassified, not fixed.** Raising `MAX_LIVE_STREAMS` would not help and would spawn more ffmpeg children on an 8 GB host. |
| N16 | **The preview decodes at ~40× the pixels it displays.** Monitor shows 224×399 (0.09 MP); the decoder produces 720×1280 (0.92 MP) and the GPU uploads 3.7 MB/frame, which a Transform shader then downsamples. Decode+upload is 12–20 ms of a ~35 ms frame — the single largest cost, invisible in the stage table because it is labelled "media decoding". | **OPEN — the biggest available win.** |
| N19 | **The "effect makes it stutter" case is still unmeasured** — the captured session never applied an effect (see §6). | **OPEN — needs one capture with an effect actually applied.** |
| N20 | **The effect pass runs at preview resolution, not source resolution.** Builder order is `media → transform → effects`; the transform already writes the preview-sized target (`src_texture.size=720x1280 → target.size=245x436`). So an effect pass is ~0.1 ms. | **DOCUMENTED** — this is the evidence that N16 is the right next move and the effect is a red herring in the cost analysis. It also means an effect *does* force the transform to become a real pass (the builder elides an identity transform when the clip has no effects). |
| N21 | **A false lead, recorded so it is not chased again: GPU pipeline builds are NOT per-frame.** The log shows `composite_pipeline` compiled at `live_tick=0` *and* `live_tick=1`, which reads like a ~7 ms/frame pipeline rebuild. It is not: `RenderGraphExecutor` is created once per `RenderPipeline`, the shell keeps persistent contexts (`paused_preview_context` for stills, a live context for the worker), and the per-kind pipeline caches (`effect_pipelines`, `transform_pipelines`, …) are warm after frame one. The repeated `live_tick=0` is a **second context** coming up. | **DOCUMENTED** — the `comp` cost remains an OPEN profiling item. |

---

## 6. The EffectStack investigation (the last piece of work)

**The question:** does an applied video effect reach the native render graph?
The user's log showed `nodes=["Media","Transform","SolidColor","Composite","Output"]`
— **no `EffectStack`** — so the "effect makes it stutter" comparison might have
been measuring nothing at all.

**Every link was traced; none of them was the break:**

| Link | Evidence |
|---|---|
| `APPLY_EFFECT` crosses into Rust | `apps/editor-ui/src/features/editor/bridge/native-command-scope.ts:104` — `isNativelyRoutable` is an **exclusion** list, not an inclusion list, so effects are not excluded. |
| The UI dispatches through the facade | `panels/effects-tab.tsx:274` and `panels/effect-controls-panel.tsx:1303` both call `engineDispatch` = `useEngineDispatch()` (`engine/engine-provider.tsx:150`) → the dispatch facade → local TS store **and** native Rust. |
| The payload contract matches | TS `AppliedEffect` (`engine/engine-core.ts:444`) = `{id, kind, params, enabled}`; Rust `AppliedEffect` (`octavius-core/src/model.rs:84`) = the same four fields, `#[serde(default)]` on `params`/`enabled`, **no** `deny_unknown_fields`. |
| The reducer stores it | `octavius-core/src/reducer.rs:270` → `c.applied_effects.push(effect)`. |
| The scene carries it | `octavius-playback/src/scene.rs:604` → `snapshot_effects` (defined `:509`) reads `clip.applied_effects` with **no filtering** by kind or enabled. |
| The evaluation produces it | `scene.rs:870` `evaluate_scene` → `project_to_state` → `EvaluationEngine::evaluate` → `EvaluatedClip.effects`. |
| The builder emits the node | `render-graph/src/builder.rs:615` → `RenderNode::EffectStack` whenever `!clip.effects.is_empty()`; `map_effect` at `:378`. |
| The executor runs it | `gpu/src/executor.rs:6656` implements `"invert"` (`:6648` `"grayscale"`); the pipeline is cached **by kind** (`executor.rs:6453`), so a param change reuses it and does not recompile a shader. |

**Every link was already tested individually — but nothing proved they were
connected.** So the missing test was written:

```
apps/desktop/src-tauri/src/media_providers.rs:3105
an_applied_effect_reaches_the_graph_and_changes_the_pixels
```

It applies `invert` (amount 1.0) through the **real reducer**
(`octavius_core::reducer::reduce`), asserts the clip now carries one effect,
re-renders, and asserts the **mean red channel collapsed** (solid red 255 →
inverted red ≈ 0). It fails if the graph loses the `EffectStack`, if the
executor skips the effect, or if the reducer drops it. It is the user's stated
pass condition, automated. **It passes.**

**And the decisive corollary:** the captured 20 Oct session **never applied an
effect**. Its only graph-changing dispatch is `APPLY_TRANSITION`; every
`UPDATE_CLIP` in it is the media reconciliation re-pointing clips. So *"transition
+ effect is slower than transition alone"* is still an **anecdote** — and the new
test is what makes the next capture trustworthy, because a slow frame can no
longer be explained by a dropped effect.

---

## 7. The three real cost centres (and why the external analysis was wrong)

The external analysis claimed the decoder-cursor pool blocks live playback.
**It does not.** The capacity check only fires for the warmer; the live path
kills and respawns the child instead. The actual costs:

1. **N14 — dev-mode per-frame `console.log` flood.** In the dev build every
   `console.log` is intercepted by the Next.js dev overlay and forwarded to the
   browser. The **WebView2 UI thread is the same thread that must acknowledge
   the shared-buffer presentation post** (`SHARED_POST_TIMEOUT = 100 ms`,
   `apps/desktop/src-tauri/src/preview_sink.rs:46`). The trace made that ack
   miss its deadline → the sink latched the PNG fallback
   (`preview_sink.rs:833`) → every frame then paid a PNG encode it did not
   need. **The trace was the stutter it was meant to diagnose.** → **FIXED.**
2. **N16 — preview decodes at ~40× the displayed pixels.** 720×1280 (3.7 MB
   upload) to display 224×399. 12–20 ms of a ~35 ms frame. → **OPEN, biggest
   available win.**
3. **`comp` = 7–16 ms for two 180×320 layers.** Unexplained. Needs a GPU
   profile (not inference from layer dimensions). N21 removed the most
   attractive false lead. → **OPEN.**

**Also established and worth not re-deriving:**
- The `ws://127.0.0.1:9876` connection-refused is **benign** — port 9876 is the
  standalone `ner-runtime` export server (`rust/export/crates/runtime/src/main.rs:30`);
  the desktop shell exports via the Tauri adapter.
- `STAGE_READBACK` / `TEST_TEXTURE` are gated by `debug_first_frame` — a
  one-time cost, not per-frame.
- `adjusted=0` in `[EVAL_SUMMARY]` counts **adjustment layers**, not video
  effects (`rust/export/crates/evaluation/src/lib.rs:139`) — it does **not**
  prove an effect was ignored.

---

## 8. Every file touched, and what changed in it

### Committed (since baseline `534fd988`) — 175 files

**Rust — `rust/export/crates/` (36 files)**
- `evaluation/src/cursor_slots.rs` **(new, 397 lines)** — the shared conflict
  rule / cursor-slot allocator, used by both the shell and the export runtime.
- `evaluation/src/effect_eval.rs` (+1 032 / −?) — effect evaluation rewrite.
- `evaluation/src/transition_eval.rs` (+109), `clip_eval.rs` (+7),
  `types.rs` (+72) — `provider_key_for` canonical normalisation (N10).
- `renderer/src/lib.rs` (+579) — CPU path resolves `provider_key` first (N4);
  CPU/GPU transition parity (C6).
- `render-graph/src/builder.rs` (+51), `types.rs` (+48) — the `EffectStack`
  node, `map_effect`, the identity-transform elision (N20).
- `render-graph/tests/build_errors.rs` **(new)** — typed build errors
  (`RenderGraphBuildError`), replacing the `panic!` on a missing BETWEEN partner.
- `gpu/src/executor.rs` (+483) — the live-miss → underrun reclassification (C1),
  the `invert`/`grayscale` shaders, `invalidate_held_media()`.
- `gpu/src/readback_ring.rs` **(new, 205 lines)** — bounded GPU-mappable pool
  replacing the synchronous `Maintain::Wait` + `recv` (9.6).
- `gpu/src/resource_budget.rs` **(new)** — byte budgets for `last_good_media`.
- `gpu/src/buffer_pool.rs`, `gpu/src/pipeline_cache.rs`, `gpu/src/texture.rs` —
  **DELETED** (dead code, 9.1).
- `decoder/src/lib.rs` (+226), `streaming.rs` (+98) — the typed
  `CAPACITY_EXHAUSTED` deferral (C3), `MAX_LIVE_STREAMS = 2` (`:273`),
  `ensure_live_shared` (`:630`), `prime_for_stream` (`:772`).
- `runtime/src/provider_map.rs` **(new, 242 lines)** — the export runtime's map
  now carries the clip-specific keys.
- `runtime/src/{main,job,lib,pipeline,validate,bake_job,export_diag}.rs` — export
  plumbing for the shared map.
- `shaders.rs` (+59) — the `aspect` uniform and the WGSL transition/effect fixes.
- `lumetri.rs` (+22).
- `rust/export/tests/tests/*` (9 files) — the fixture fixes (N3, N5) and the
  contract updates (N6).

**Rust — `rust/engine/crates/` (10 files)**
- `octavius-core/src/{model,reducer,commands,transitions}.rs` — the model,
  reducer and the structural-key filter.
- `octavius-playback/src/{scene,frame_cache,fast_path,transition_chain}.rs` —
  `evaluate_scene` / `snapshot_effects` (scene.rs:509, :604, :870), the
  byte-budgeted frame cache, the fast path's `provider_key`.

**Rust — `apps/desktop/src-tauri/` (4 files)**
- `src/lib.rs` (+324) — the render worker's gate order, the shared GPU device
  (`AppState.shared_gpu_device`, `lib.rs:270`), `paused_preview_context`
  (`lib.rs:264`), the dispatch logging.
- `src/media_providers.rs` (+1 527) — the conflict-based cursor pool,
  `resolve_clip_asset_in_project`, `build_provider_map`, the N8 prune+re-bind.
- `src/preview_pipeline.rs` (+37), `src/mask_tracking.rs` (+4).

**TypeScript — `apps/editor-ui/src/` (92 files)** — the biggest area:
`bridge/` (dispatch facade, native command scope, native content driver,
media reconciliation), `engine/` (`engine-core.ts`, `commands.ts`,
`effect-param-coalescer.ts`, `property-registry.ts`, `time-scale.ts`,
`transition-context.ts`, `transition-overlap.ts`, `silence-apply.ts`,
`drag-engine.ts`, `lumetri-types.ts`, `legacy-state-adapter.ts`),
`panels/` (`effects-tab.tsx`, `effect-controls-panel.tsx`,
`transition-panel.tsx`, `color-workspace/*`, `video-scopes-panel.tsx`,
`auto-cut-silence-panel.tsx`), `player/` (`native-preview.ts`,
`native-preview-scrub.ts`, `native-preview-overlay.tsx`,
`native-preview-shared.ts`, `native-transport-driver.ts`,
`native-preview-revision.ts`, `live-playhead.ts`, `monitor-compare.tsx`,
`effect-param-override-context.tsx`), `render/` (`transition-engine.ts`,
`transition-executor.ts`, `transition-shaders.ts`, `color-grading-engine.ts`),
`transitions/` (`params.ts`, `easing.ts`, `uniform-names.ts`), `timeline/`,
`hooks/` (`use-zoom.tsx`, `use-raf-throttle.ts`, `useRippleDelete.ts`,
`use-tool-behavior.ts`, `use-effect-clipboard.ts`, `use-auto-caption.ts`),
`data/` (`effect-capability-manifest.ts`, `video-effects.ts`), `ai/tools/*`
(23 files — the AI tool surface now goes through the facade), `rotoscope/`,
`scene/`, `store/`, `editor.tsx` (the boot sequence).

**New TS test files (16)** — `apps/editor-ui/tests/`:
`color-grading-engine-deprecation-contract`, `compare-view-contract`,
`compare-view-native-capability`, `editor-dispatch-authority`,
`effect-capability-manifest`, `effect-nested-lumetri-path`,
`effect-param-coalescer`, `hsl-eyedropper-mount-contract`,
`hsl-feather-contract`, `locked-track-enforcement`,
`media-project-reconciliation`, `native-preview-correctness`,
`timeline-native-authority-contract`, `timeline-ruler-geometry`,
`transition-easing-parity`, `transition-placement-contract`.

**Docs** — `Readme.md` (1 342 → 2 470 lines, 34 mermaid blocks),
`docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md`,
`docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md`.

### Uncommitted right now — 22 files

| File | Change |
|---|---|
| `rust/export/crates/protocol/src/perf.rs` | **NEW** — the canonical diagnostics schema: `FrameSample`, `FrameSampleBuilder`, `PerfRing`, `PerfCounters`, `StageStats`, `PerfReport`, `nearest_rank`, `classify`, the opt-in switch and the producer claim. 7 tests. |
| `rust/export/crates/protocol/src/lib.rs` | +1 — `pub mod perf;` |
| `rust/export/crates/decoder/src/streaming.rs` | the decoder-lifecycle counters (opened / closed / restarted) into the shared registry |
| `rust/export/crates/audio/src/lib.rs` | the mix duration and buffer size into the shared registry |
| `rust/export/crates/gpu/src/executor.rs` | the per-frame pipeline-build and live-underrun counters |
| `rust/export/crates/renderer/src/pipeline.rs` | the EXPORT path's per-frame samples (the renderer claims the producer role when no shell has) |
| `apps/desktop/src-tauri/src/preview_perf.rs` | **NEW** — the shell's producer, the report/export/reset, and the Windows system telemetry (RAM, commit, this process, the heaviest processes, the GPU's VRAM via DXGI). 4 tests. |
| `apps/desktop/src-tauri/src/lib.rs` | the four new commands + their registration; the shell claims the sample-producer role; the live-loop and on-demand recordings; the async audio commands (N23) + its source-scan regression test |
| `apps/desktop/src-tauri/src/preview_pipeline.rs` | `PreviewTiming::perf_stage_times()` — ONE place that names the stages, so the report and the terminal line cannot disagree |
| `apps/desktop/src-tauri/src/preview_diag.rs` | the sink outcomes into the shared counters (presented / shared-post ok/err / PNG fallback) |
| `apps/editor-ui/src/features/editor/bridge/preview-perf-transport.ts` | **NEW** — the typed client over the four commands + the wire types |
| `apps/editor-ui/src/features/editor/bridge/preview-perf-summary.ts` | **NEW** — the pure, deterministic formatter (the panel and the console both read it) |
| `apps/editor-ui/src/features/editor/bridge/preview-perf-console.ts` | **NEW** — one `[PV]` line per summary row |
| `apps/editor-ui/src/features/editor/panels/preview-performance-panel.tsx` | **NEW** — the panel: verdict, per-stage table with budget bars, resource table, Refresh / Export / Reset |
| `apps/editor-ui/tests/preview-perf-contract.test.ts` | **NEW** — 13 contract tests |
| `verify/bridge-wiring-allowlist.json` | +4 additive entries for the new commands |
| `apps/desktop/src-tauri/src/media_providers.rs` | +173 — the rate-limited repair warning (`repair_reported_recently`, `:1002`) + **two new tests** (`:3055` rate limiter, `:3105` the end-to-end effect test) |
| `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts` | +15 — register the adopted asset under the **upload row's id** (`upload.id`) instead of the import's fresh uuid, so clips resolve through the normal registered path |
| `apps/editor-ui/src/features/editor/bridge/preview-diag.ts` | +55 — `pvLogThrottled` (`:103`), the per-key budget map, `__resetPreviewDiagThrottleForTests` (`:124`) |
| `apps/editor-ui/src/features/editor/hooks/use-zoom.tsx` | +12 — the unguarded render-path `console.log` is now behind `previewDiagEnabled()` |
| `apps/editor-ui/src/features/editor/player/native-preview-scrub.ts` | +28 — the per-frame transport trace → `pvLogThrottled(..., 1000, ...)`; the play-pending line stays per-event |
| `apps/editor-ui/tests/media-project-reconciliation.test.ts` | +18 — assert the adopted asset is registered under the row's id and that the import uuid does not become a second library row |
| `apps/editor-ui/tests/preview-diag-contract.test.ts` | +46 — three new tests: first-call-prints + holds the line; per-key budgets; honours the mute switch |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` | +8 (N14-N21), +7 more (N22-N28), + the **C15** section |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/SESSION_CONTEXT_NATIVE_PREVIEW.md` | **NEW** — this document |


---

## 9. The gates, and how to re-run them

### Last measured (this change set)

| Gate | Result |
|---|---|
| Rust — shell `cargo test --lib -j 1` | **989 passed, 0 failed** (988 baseline + 2 new, −1) |
| Rust — `rust/export` (serial, `--no-fail-fast`) | 76 binaries / **1 251 tests, 0 failed** |
| Rust — `rust/engine` (serial, `--no-fail-fast`) | 18 binaries / **578 tests, 0 failed** |
| TS — `npm test` | **3 312 tests, 3 299 pass, 0 fail, 13 skipped** |
| `npm run typecheck` | **93 errors in 14 files — byte-identical to baseline** (the `native-preview-scrub.ts:528` TS2554 is pre-existing, confirmed by compiling the HEAD copy) |
| `npm run lint` | **13 errors, all in untouched `browser-agent` files** |
| `biome check` | **0 new errors** in modified files; both new files clean |
| `rustfmt --check` (touched files vs their baseline versions) | **15 hunks, 0 touching new code** — the repo is not rustfmt-clean, so repo-wide `cargo fmt --all` is **forbidden** |
| `git diff --check` | clean |
| `node verify/bridge-wiring-gate.mjs` | **PASS** |

### Commands

```powershell
# Rust — shell
cd apps/desktop/src-tauri
$env:RUSTFLAGS="-Awarnings"
cargo test --lib -j 1                    # add $env:OCTAVIUS_PREVIEW_BACKEND="cpu" to stay off the GPU

# Rust — export / engine (ALWAYS --no-fail-fast, ALWAYS serial)
cd rust/export;  cargo test --workspace --no-fail-fast -j 1
cd rust/engine; cargo test --workspace --no-fail-fast -j 1

# TypeScript
cd apps/editor-ui
npm test
npm run typecheck
npm run lint

# The facade gate
node verify/bridge-wiring-gate.mjs
```

### Rules that must be respected

- **Do NOT run `cargo fmt --all`** — the repo is not rustfmt-clean; that would
  bury the change set in unrelated churn.
- **Do NOT run repo-wide `biome check --write`** — it reflows entire files.
  Hand-format to match the surrounding style.
- Editing Rust files *during* a `cargo test` run causes spurious doctest
  failures. Keep Rust line endings **LF**.
- README/TS edits must be done with **Node scripts** — PowerShell corrupts
  UTF-8 box-drawing characters.
- Always `--no-fail-fast` for Rust workspaces (N2).
- Run the Rust export/engine suites **serially** (`-j 1`) — two test binaries
  sharing the GPU adapter causes flaky readback timings (N7).

### Known-flaky items (pre-existing, documented — not regressions)

- `perception_parse_runs_in_background_and_measures` — a timing flake that
  fails only when the TS suite runs concurrently; passes in isolation and in
  the serial run.
- The shell unit-test binary's **exit code** is intermittently
  `STATUS_HEAP_CORRUPTION` in `nvoglv64.dll` (N9). The test *results* are green
  every time.
- `rust/engine` has one test taking ~881 s
  (`color_chain::creative_wheels_vignette_reach_pixels`).

---

## 10. C14 — the manual acceptance pass (the user does this)

Needs the **built desktop app** and a human clicking:

```
cd apps/desktop
npm run tauri dev        # or: cargo tauri dev
```

| # | Scenario | What must hold |
|---|---|---|
| 1 | Play a video | The Program Monitor shows motion, not a frozen first frame; no black frame on seek. |
| 2 | Drag a transition handle | One undo entry for the whole drag; the transition keeps its shape while dragging. |
| 3 | Apply a transition, then "Start" | The fade is a fade-IN at the HEAD of the selected clip. |
| 4 | Auto Cut Silence | The cuts appear in the Program Monitor, not only in the timeline. |
| 5 | Lock a track, then move/trim/paste/delete its clip | Every one is refused. |
| 6 | Scrub the timeline fast | The view pans/zooms smoothly; Fit shows the whole project. |
| 7 | Drag an effect slider | The value tracks the thumb, history gets ONE entry, no visible stutter. |
| 8 | Open Lumetri and use the HSL eyedropper | The click actually picks a colour. |
| 9 | Move the HSL feather slider | The native render changes. |
| 10 | Split-compare in the colour workspace | The divider moves and the two halves request different render inputs. **KNOWN GAP:** the desktop app still paints the same native raster on both halves. |
| 11 | Open a project, switch to another project, play a clip imported in the first | The audio and waveform belong to the project you are in. |
| 12 | Scrub through a transition boundary repeatedly | It must never crash the render worker. |

For anything that misbehaves, record: which scenario, what you saw, and the
`target: "native_preview"` log lines around it. The lines to read:
`[MEDIA_DECODE]`, `[RENDERER_TRANSITION]`, `[TRANSITION]`, `[RENDER_PIPELINE]`,
`[RENDER_GRAPH]`. The operator manual is `docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_DIAGNOSTICS.md`
(38 684 bytes).

---

## 11. The next moves, in order

1. **Commit the current change set** (9 files + this doc) — it is verified but
   uncommitted.
2. **Re-run the same timeline and check two things.** (a) Does
   `shared-buffer post failed; using PNG fallback … shared presentation post
   timed out` disappear? That is the **N23 fix** proving itself — the audio
   load no longer blocks the Tauri main thread, so `with_webview` is pumped.
   (b) How long is `audio play issued Nms after intent (buffer load)` now?
   That number is the remaining audio latency (N27) and it is the honest
   measure of how much of the 8.3 s was the main-thread block and how much was
   the mix render.
3. **Capture the Chrome Performance profile** — DevTools → Performance → Record
   → play → stop → save. This is the **only** cost in the capture that cannot
   be attributed to a stage (N24): the browser main thread was blocked ~70 % of
   playback by 200–275 ms long tasks, which is why 276 of 291 shared frames
   were coalesced away and only 15 presented. The app's own banner asks for
   this file.
4. **N27(a) — an audio-relevant buffer validity key.** Today a video-effect
   parameter change bumps the global project revision, which invalidates the
   audio buffer, which forces a **whole-project** mix re-render before the
   next play. The key must cover only what changes the mix (media, trim,
   volume, fades, audio-bearing transitions). Contained change, in
   `native-audio-driver.ts`. (N27(b) — mixing the device's window instead of
   the whole timeline — is a redesign of `CpalSink::load`.)
5. **N16 — decode at preview resolution.** The biggest per-frame win. Target:
   `rust/export/crates/decoder/src/streaming.rs`. Keep preview sizing separate
   from export sizing, respect source aspect ratio and display transforms, and
   invalidate cached frames when the requested preview dimensions change. If
   the codec cannot produce the target size cheaply, use decoder-native
   downscaling or a lower-resolution intermediate — **not** a costly CPU resize
   per frame.
6. **N25 — profile the `comp` 7–16 ms** for two 180×320 layers. Frame 300
   records `comp=33.8ms` on a graph with **no** `EffectStack`, so the effect is
   provably not the cause. Profile the actual GPU/CPU work around `Composite` —
   intermediate render targets, texture copies, synchronisation, readback. Do
   not optimise from the node name or the layer dimensions. Target:
   `rust/export/crates/gpu/src/executor.rs`.
7. **N26 / N15 — a stable cursor per source**, primed **before** the
   transition window, so the transition's two sides (two source times of ONE
   file) stop forcing a kill+respawn and the incoming side stops reporting
   `gpu.media-not-ready … local_ms=0.0`. Preserve correct source timestamps
   and safe ownership; **do not** raise `MAX_LIVE_STREAMS`.
8. **N28 — the second holder of the pre-hydrate assets directory** (the
   waveform reader). Costs the waveform, not the pixels, but it is the same
   class of defect as N13.
9. **C14** — the 12 scenarios above.

**Explicitly not to do:** raise `MAX_LIVE_STREAMS` (the live path never consults
that limit at all — it kills and respawns — and the host has 8 GB RAM, so extra
decoder processes increase memory pressure and CPU contention).

**Also settled, so it is not re-litigated:** the effect DOES reach the native
graph and the pixels (N18's test + the capture's own `EffectStack` /
`FX_STACK` / `effects=1` evidence). The effect is **not** the stutter cause:
its stage is 2–6 ms at preview resolution, and frame 300's 33.8 ms composite
happens on a graph with no effect at all.

---

## 12. Reference: the exact code locations cited in this document

| Claim | Location |
|---|---|
| Provider key canonicalisation | `rust/export/crates/evaluation/src/types.rs` — `provider_key_for` |
| Typed capacity outcome | `rust/export/crates/decoder/src/streaming.rs:281` — `CAPACITY_EXHAUSTED`; `:273` `MAX_LIVE_STREAMS = 2`; `:630` `ensure_live_shared`; `:691` the capacity check; `:772` `prime_for_stream`; `:483` the primer (the only `allow_concurrent_windows = true` site); `:1323` the live path |
| EffectStack node | `rust/export/crates/render-graph/src/builder.rs:615`; `map_effect` `:378`; identity-transform elision `:902` |
| Effect shaders | `rust/export/crates/gpu/src/executor.rs:6648` (grayscale), `:6656` (invert); effect pipeline cache `:6453`; first-use compile log `:1637` |
| The renderer's pipeline creation | `rust/export/crates/renderer/src/pipeline.rs:332`, `:397` — `RenderGraphExecutor::new` once per `RenderPipeline` |
| Scene → evaluation → effects | `rust/engine/crates/octavius-playback/src/scene.rs:509` `snapshot_effects`; `:604` the clip's effects; `:870` `evaluate_scene`; `:1221` `PreviewRenderContext`; `:1000` `render_preview_cancellable`; `:1076` `render_preview_cancellable_with_state` |
| The reducer | `rust/engine/crates/octavius-core/src/reducer.rs:80` `reduce`; `:270` `ApplyEffect` |
| The model | `rust/engine/crates/octavius-core/src/model.rs:84` `AppliedEffect`; `:112` `Clip`; `:142` `applied_effects` |
| The command enum | `rust/engine/crates/octavius-core/src/commands.rs:86` `EditorCommand`; `:189` `ApplyEffect` |
| The dispatch boundary | `apps/editor-ui/src/features/editor/bridge/native-command-scope.ts:104` `isNativelyRoutable`; `bridge/dispatch-facade.ts:168`; `bridge/native-content-driver.ts:184` `invoke("octavius_dispatch")` |
| The effect UI | `apps/editor-ui/src/features/editor/panels/effects-tab.tsx:274`; `panels/effect-controls-panel.tsx:1303`; `engine/engine-provider.tsx:150` `useEngineDispatch` |
| The diagnostics | `apps/editor-ui/src/features/editor/bridge/preview-diag.ts:68` `pvLog`, `:103` `pvLogThrottled`, `:124` the reset seam; `player/native-preview-scrub.ts:426` the throttled transport line |
| The presentation sink | `apps/desktop/src-tauri/src/preview_sink.rs:46` `SHARED_POST_TIMEOUT = 100 ms`; `:833` the PNG fallback latch |
| Asset resolution + the repair | `apps/desktop/src-tauri/src/media_providers.rs:869` `resolve_clip_asset_in_project`; `:1002` `repair_reported_recently`; `:1036` `project_owned_fallback_path`; `:3055` the rate-limiter test; `:3105` the effect test |
| The media reconciliation | `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts` (new, 294 lines) — `isInsideProjectAssets` `:79`, `reconcileProjectMedia` `:148`, the row-id registration `:234` |
| The boot sequence | `apps/editor-ui/src/features/editor/editor.tsx:1568+` — assets dir re-fetched **after** the hydrate, then reconciliation |
| The shared GPU device | `apps/desktop/src-tauri/src/lib.rs:270` `shared_gpu_device`; `:264` `paused_preview_context`; `:366` `new_paused_preview`; `:8277` `new_live_preview_shared` |
| `adjusted` counts adjustment layers | `rust/export/crates/evaluation/src/lib.rs:139` |
| The benign WS error | `rust/export/crates/runtime/src/main.rs:30` `DEFAULT_PORT = 9876` |

---

## 13. The 20 Oct 17:06 capture — what it proved, and the fix

A second capture (17:06–17:08) was analysed against the tree. It **corrected**
one earlier conclusion and produced one fix plus four new open findings.

### 13.1 N19 was wrong — the effect WAS applied

N19 said "the captured session never applied an effect". That was true of the
**earlier** capture (13:58–14:00) but **not** of this one:

- `GRAPH_BUILT nodes=["Media","Transform","EffectStack","Media","Transform","SolidColor","Composite","Output"]`
- `[FX_STACK] node=__node_3 i=0 kind=extract muted=false`
- `[EVAL_DATA] frame=0 total=3 visible=2 video=1 image=0 text=0 effects=1`

So the N18 end-to-end test and the capture agree: the effect reaches the graph
and the pixels. (Its params are `grayscale=0.0 brightness=1.0` — an identity
`extract`, so it is visually a no-op; the timing cost was what was under test.)

### 13.2 The fix — the audio load was blocking the presentation path (N23)

**The chain, each link verified against the tree and the dependency source:**

1. `octavius_audio_load` was a **synchronous** `#[tauri::command]`.
   Tauri v2 runs a synchronous command **on the main thread**; an `async fn`
   command is spawned onto the async runtime instead
   (`tauri-2.11.5/src/ipc/mod.rs` → `crate::async_runtime::spawn`).
2. It renders the **whole project's** audio mix into one PCM buffer and holds
   `state.audio` for the whole render (`octavius-playback/src/audio_sink.rs:145`
   → `mixer.render_audio(...)`). The captured project: **18.22 s = 1 748 944
   samples, ~2.6 s of CPU**.
3. The preview delivers pixels through `with_webview`
   (`apps/desktop/src-tauri/src/preview_sink.rs:553`). In **wry 0.55.1**
   (`src/webview2/mod.rs:1153`, `dispatch_handler`) that POSTs a message to the
   **host window** and runs the closure on **that window's thread** — the
   Tauri main thread. A busy main thread ⇒ the closure never runs ⇒ the sink's
   **100 ms `SHARED_POST_TIMEOUT`** (`preview_sink.rs:46`) expires ⇒ PNG
   fallback.
4. **The capture lands exactly on that window:** play armed `17:07:59.010`,
   `shared-buffer post failed; using PNG fallback … shared presentation post
   timed out` at `17:07:59.887`, mix completed `17:08:01.625`.

**The fix:** every audio command that takes `state.audio` is now `async fn` —
`load`, `play`, `pause`, `seek`, `playhead`, `is_active`, `set_volume`,
`set_fade`. The wire shape is unchanged (same command names, same arguments),
so the TS contract tests and the bridge-wiring gate are unaffected. Tauri v2
requires an async command with reference inputs to return a `Result`, so the
signatures became `-> Result<(), String>` / `-> Result<f64, String>` /
`-> Result<bool, String>`; the TS `invoke<T>` types are unchanged because
Tauri unwraps the `Ok` payload.

A source-scan test guards it:
`the_audio_commands_are_async_so_they_never_block_the_main_thread`
(`apps/desktop/src-tauri/src/lib.rs`).

### 13.3 What is still open, and why

| # | Finding | Why it is not fixed yet |
|---|---|---|
| **N24** | The browser main thread was blocked ~70 % of playback by 200–275 ms long tasks (14 of them at 112.400 s, 11 at 118.552 s); the consequence is `sharedReceived=291, sharedPresented=15, sharedCoalesced=276` — rAF starvation, not a bridge defect. | Needs the **Chrome Performance profile** the app itself asks for. This is the one cost in the capture that cannot be attributed to a stage from the logs alone. **The log also PROVES the N14 throttle was already active in this build:** the transport lines come from `preview-diag.ts:120` (the `console.log` inside `pvLogThrottled`) once a second, while every other `[PV]` line comes from `preview-diag.ts:70` (plain `pvLog`). So the flood was not the cause. |
| **N25** | The composite cost is independent of the effect: frame 300 records `comp=33.8ms` on a graph with **no** `EffectStack`. | A profiling item. Intermediate render targets, texture copies and synchronisation — not the node name, not the layer count. |
| **N26** | The transition's incoming side has no frame ready for several ticks (`gpu.media-not-ready … local_ms=0.0`, ticks 157–162) because its cursor is primed with a **respawn** each time (`restarts=2`, `restarts=1`). The transition itself evaluates fine (`rw_status=Renderable`). | The concrete form of N15: the incoming side needs a cursor primed **before** the transition window. |
| **N27** | A video-effect parameter change bumps the **global** project revision, which invalidates the audio buffer, which forces a **whole-project** mix re-render before the next play. Measured: `audio play issued 8328ms after intent (buffer load)`. | (a) The validity key must be **audio-relevant**, not the global revision — a video effect cannot change the mix. (b) The mix must not be rendered end-to-end before playback. (a) is contained; (b) is a redesign of `CpalSink::load`. |
| **N28** | The browser's assets directory is still stale for the **waveform reader**: the browser's `assetsInit()` returns `project-19fcfb55-…` while Rust's `sync_project_assets()` settles on `project-0b4858d5-…`, so the waveform refuses a file Rust can open. | N13 fixed the boot sequence; this is a **second holder** of the pre-hydrate value. Costs the waveform, not the pixels (the video resolves through the Rust repair path, `provider_found=true`). |

### 13.4 The gates for this change set

| Gate | Result |
|---|---|
| Rust — shell `cargo test --lib -j 1` | **990 passed, 0 failed** (989 + the new source-scan test); three consecutive clean runs |
| Rust — `rustfmt --check` on the touched files | `lib.rs` **787 → 787 hunks**, `media_providers.rs` **15 → 15** — **0 new hunks** |
| Rust — `cargo check --lib` | clean |
| TS — `npm test` | **3 312 tests, 3 299 pass, 0 fail, 13 skipped** |
| TS — `npm run typecheck` | **93 errors / 14 files — identical to baseline** |
| TS — `npm run lint` | **13 errors — identical to baseline** |
| `biome check` on the 6 touched TS files | baseline **9** → current **9** — 0 new |
| `node verify/bridge-wiring-gate.mjs` | **PASS** (136 commands registered, 129 UI callers, tripwire armed) |

**Two intermittent flakes, both pre-existing, both wall-clock bound:**
`perception_parse_runs_in_background_and_measures` (already documented) and
`transport_play_then_tick_re_anchors_for_continuous_readout` (a 10 ms tolerance
on a wall-clock read). Both pass in isolation and in three consecutive serial
runs; neither touches the audio commands.

---

## 14. Preview performance diagnostics — the measured baseline (C15)

The last piece of work: an **opt-in, measured** instrument, so the next
round of optimisation is driven by numbers instead of inference. The design
rule was *measure first, diagnose second, optimize third* — and, critically,
**nothing here changes the preview's behaviour**: the caches, the decoders,
the quality governor and the render path are untouched, so the numbers
describe the current behaviour rather than a doctored one.

### 14.1 One schema, in the crate every engine crate already depends on

`ner-protocol::perf` (`rust/export/crates/protocol/src/perf.rs`, new). It is
the crate that `ner-gpu`, `ner-renderer`, `ner-decoder`, `ner-audio` and
`ner-evaluation` **already depend on**, so one definition of "a frame sample"
is shared by the desktop shell, the playback engine and the export runtime —
no second diagnostics system, and no per-crate copy of the struct that can
drift.

| Piece | What it is |
|---|---|
| `FrameSample` | one frame's deterministic numbers: identity, raster/output sizes, **twelve stage timings in µs**, composition counts, outcome flags, transition state, resource state |
| `FrameSampleBuilder` | the ONE assembler; the shell (preview) and the renderer (export) both fill it |
| `PerfRing` | fixed-capacity (4 096), overwrite-oldest; never grows, never allocates after it is full |
| `PerfCounters` | decoder lifetime, cache hits/misses/evictions, render-target + texture allocations, pipeline builds, frames requested/rendered/presented/superseded/coalesced/dropped, live underruns, hard decode failures, shared-post ok/err, PNG fallbacks, audio mixes + cost |
| `StageStats` | per-stage median / p90 / p95 / max / mean + share of the 33.3 ms budget + share of the frame |
| `PerfReport` | the JSON contract, including `dominant_stage` and a deterministic `verdict` |
| `nearest_rank` | percentiles by **nearest rank** on a sorted copy — no interpolation, so two runs over the same samples always agree |

**The verdict** names a subsystem, never a guess: `frame-delivery-bound`,
`decode-bound`, `composite-bound`, `readback-bound`, `effect-bound`,
`png-fallback-bound`, `over-budget-spread`, `balanced`, `no frames`. The
dominant stage is the largest **median** among the render stages — a median,
not a max, so one spike cannot name the bottleneck. `balanced` is a real
answer: no single stage dominates.

### 14.2 Who produces what

| Producer | Contributes |
|---|---|
| `ner-decoder` (`streaming.rs`) | decoder opened / closed / **restarted** / frames delivered — so "the live path kills and respawns the child" is a number |
| `ner-audio` (`lib.rs`) | the mix duration and buffer size — the cost that decides whether "press play" can be instantaneous |
| `ner-gpu` (`executor.rs`) | pipeline builds and live underruns per frame |
| `ner-renderer` (`pipeline.rs`) | the **export** path's per-frame samples: the per-node spans and the graph-build cost |
| the shell (`preview_perf.rs`) | the **preview** path's per-frame samples: queue wait, snapshot, evaluation, PNG encode, delivery, publish outcome |

**One producer per process.** The shell claims the sample-producer role at
startup (it owns the queue and delivery stages the renderer cannot see), so
the renderer stays quiet in the preview process. The export runtime is a
different process with no shell, so the renderer claims the role there and
the bake is measured by the same schema. `Perf::claim_producer()` is a
compare-exchange — first caller wins.

### 14.3 The commands

| Command | Does |
|---|---|
| `octavius_preview_perf_snapshot` | the `PerfReport` as JSON |
| `octavius_preview_perf_export` | writes the report to a JSON file, returns the path |
| `octavius_preview_perf_reset` | clears the retained samples **and turns the collection on** — the panel calls it when it opens, so opening the panel is what starts a measurement |
| `octavius_system_telemetry` | the **whole-system** telemetry: physical RAM, commit, this process's own usage, the heaviest processes by working set, the GPU adapter and its VRAM |

The system telemetry is a **separate command on purpose**: application
counters cannot see the rest of the machine, and mixing system readings into
the application report would make "the preview is slow" and "the machine is
busy" indistinguishable.

### 14.4 The UI

`apps/editor-ui/src/features/editor/panels/preview-performance-panel.tsx` —
polls once a second; renders the verdict, the budget, the frame count, the
deadline-miss rate, a per-stage table (median / p90 / p95 / max + the share of
the budget as a proportional bar), the resource-lifecycle table, and
Refresh / Export JSON / Reset.

Both the panel and the console read `preview-perf-summary.ts` — a **pure,
deterministic** formatter (no `toLocaleString`, no Date rendering) — so the
panel and the console can never show different numbers for the same report.
`preview-perf-transport.ts` is the typed client (command literals inline, an
injectable `invoke`, and a REJECT rather than a fabricated `null` off-shell —
"no measurement" must not render as "0 % of budget").

### 14.5 Cost

The per-frame ring is **opt-in**: off until the panel opens, or the process
starts with `OCTAVIUS_PREVIEW_PERF=1`. Off, the hot path reads ONE relaxed
atomic and returns — the render thread is never blocked by a reader. The
resource counters are always on: atomic bumps at sites that already know the
fact.

### 14.6 How to use it — the five controlled runs

The panel's **Reset** button starts a fresh measurement window (it clears the
samples and keeps the collection on). Export writes
`<app-data>/perf-reports/octavius-preview-perf-<ms>.json`.

Keep the same video, resolution, preview quality and playback duration, and
vary ONE thing:

| Test | Timeline | Background workload |
|---|---|---|
| A | one clip, no effect | VS Code idle, no tests |
| B | one clip, one effect | VS Code idle, no tests |
| C | two clips, one transition | VS Code idle, no tests |
| D | the complex timeline | normal VS Code workload |
| E | the complex timeline | tests/build running |

**Do not disable or change the existing caches to make the numbers look
better.** Their current behaviour is part of what is being measured — the
report shows the cache hit rate, the eviction count and the decoder restarts.

What each report answers:

- *Where is the budget spent?* → the per-stage medians and their share of
  33.3 ms.
- *Which resources grow?* → the resource counters (decoder restarts,
  render-target allocations and bytes, cache evictions) across the run.
- *CPU, GPU, decoding, memory, or delivery?* → the `verdict`.
- *Which change buys the most?* → the stage ranked highest by median.

And `octavius_system_telemetry` (the same moment) answers the
"is the machine busy?" half: the heaviest processes by working set, so
VS Code / cargo / test-runner contention is a number rather than an
assumption.
