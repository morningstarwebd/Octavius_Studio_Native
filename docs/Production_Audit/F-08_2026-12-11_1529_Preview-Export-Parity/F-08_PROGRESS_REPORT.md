# F-08 Progress Report — Preview / Export Parity

| Field | Value |
|---|---|
| Implementation | F-08 |
| Date | 2026-12-11 |
| Report created | 2026-12-11 15:29:29 +05:30 (IST) |
| Status | **Source-fixed (one confirmed mismatch) · Unit-tested (executed) · Not runtime-qualified** |
| Next step | Awaiting review. No further finding started. |

## 1. Current preview and export pipeline paths

**Shared core (both paths):** `octavius_playback::scene::project_to_state`
(Project → `ProjectState`) → `ner_evaluation::EvaluationEngine::evaluate`
(per-clip eval: source-time mapping, transforms, keyframes, transitions,
masks) → `ner_renderer::RenderPipeline` (GPU wgpu executor preferred,
CPU `TimelineRenderer` fallback; per-frame CPU routing for CPU-only
kinds via `cpu_only_*_in_frame` predicates + `GPU_UNSUPPORTED_EFFECTS`).

- **Preview:** shell `preview_snapshot` (built by dedicated rebuilder
  thread, EA/F-03) → `preview_pipeline::render_frame_cancellable/fast` →
  `PreviewRenderContext` (GPU policy Auto/Shared, env-overridable) →
  same EvaluationEngine + RenderPipeline. Live scrub/still/playback only.
  Plus a preview-only optimization: the **fast path**
  (`octavius-playback/src/fast_path.rs`) presenting raw decoded frames for
  one plain fullscreen video without evaluation/compositing.
- **Export:** EA-01 frozen project → same `project_to_state` →
  `ner-runtime` pipeline: same EvaluationEngine.evaluate + RenderPipeline
  (backend from capability report; GPU session with per-frame CPU routing,
  or forced CPU), matte provider from the frozen project, fonts built
  blocking, `VideoEncoder` (frame store) or native-h264 → `Mp4Muxer`
  (ffmpeg). Audio: offline `ner-audio` mixer from
  `project_to_audio_snapshot` (volume/fades/keyframes passed through).
- **Frame timing:** preview keys frames by exact rational `FrameRate`
  tick math; export timestamps are exact-rational per frame (EA-02).
  Same instants, both derived from the sequence timebase.

## 2. Bounded parity inventory

| Feature | Classification | Evidence |
|---|---|---|
| Scene evaluation (source-time, transforms, keyframes, trim) | **Shared implementation** | Same `EvaluationEngine` + `project_to_state` both paths |
| Rasterization/compositing | **Shared implementation** | Same `RenderPipeline`; GPU executor ⇄ CPU fallback per frame |
| Effects (CPU kinds ~140) | **Shared implementation** with GPU shader coverage for legacy+family+alias kinds; CPU-only kinds (temporal ×2, text burn-in ×4) explicitly routed to CPU compositor per frame (`GPU_UNSUPPORTED_EFFECTS`, complete vs CPU list) | `LEGACY_SHADER_KINDS ∪ ALIAS ∪ FAMILY` ⊇ CPU−6; default CPU arm errors loudly (no silent skip); preflight parity tests pin registry↔dispatch both directions |
| Effect param semantics (CPU vs GPU kernels) | Separate implementations, **spot-verified equivalent** for brightness/contrast/saturate (factor solving documented; ≤½–1 LSB pivot/truncation deltas); Levels was the demonstrated exception — **fixed in F-07** | Code comparison this session |
| Alias kinds (long-shadow, mosaic, stroke, vignette, camera-shake, alpha-glow…) | Separate implementations (GPU generic CSS-FX shader vs CPU donor kernels) — **not established** equivalent; needs GPU run to measure | Source inspection only |
| Transitions | Shared evaluator; CPU-implemented subset vs GPU shaders; GPU-only kinds on CPU export fail loudly (`GpuRequired`), never silently substituted | pipeline.rs backend guard |
| Masks (static + matte-backed) | **Shared** — same `provider_for_project`, same evaluator matte path; preview syncs via same fn | mattes.rs |
| Animated captions/text | **Shared** evaluation + font store build (preview may serve fallback fonts transiently during rebuild — progressive enhancement, converges) | fonts.rs shared builder |
| Global grading / lumetri / ASC-CDL | **Shared** pipeline stages (Color-adjacent but in Editing Workspace scope here) | grading stage in both |
| Audio (gain/fades/pan/keyframes, track mute/solo) | **Separate implementations** (realtime preview graph vs offline mixer) fed by faithful snapshot pass-through; semantic equivalence **not established** by available evidence | audio_export.rs pass-through verified; no listening/null test run |
| Frame timing / fractional FPS | **Shared contract** (EA-02): exact rational both sides | F-02 fix |
| Preview fast path vs generic/export | **Known mismatch — FIXED here** (§3) | fast_path.rs |
| Preview raster scale (<1.0 governor + upscale) | Deliberate preview-only quality scaling — by design, not a defect | preview_pipeline render docs |
| Recordly screen overlay, time-interpolation, Input LUT | Explicit per-frame CPU routing in shared pipeline (both paths) | `cpu_only_*` predicates |

## 3. Confirmed mismatch (fixed) and user-visible consequence

**Preview fast path ignores scene background compositing.** The generic
path (scrub, stills, and export) fills the canvas with
`evaluated.background_color` and composites the clip over it
(`TimelineRenderer` canvas fill; GPU graph seeded with the same color).
The fast path presents raw decoded texels scaled to the raster — no
background fill, no source-over. For opaque fullscreen sources the results
are identical, but for **alpha-bearing sources (ProRes 4444, VP9-alpha,
WebM/PNG sequences) on any non-opaque-black background**, playing preview
shows the monitor clear color through transparent texels while scrubbing
and the final export show the project background. Preview-internal
inconsistency (play vs scrub) and preview≠export, demonstrable purely
from source: `compile_fast_plan` never inspected `state.background`, and
`render_fast` never composites.

**Fix (smallest):** `compile_fast_plan` refuses unless the scene
background parses (via evaluation's own `parse_hex_color`) to opaque
black `[0,0,0,255]` — the one background where raw presentation and
composite-over-background coincide for every source. Everything else
(color, image, unparseable, translucent) stays on the generic path in
preview, exactly matching export. Test fixture aligned to the real
`createEmptyProject` default (`#000000`).

## 4. Exact source changes

| File | Change |
|---|---|
| `rust/engine/crates/octavius-playback/src/fast_path.rs` (+39/−1) | Background gate in `compile_fast_plan` with F-08 rationale comment; test fixture background → opaque black; new `non_black_backgrounds_refuse_the_fast_path_f08` test (refsuses `#112233`, `#00000080`, image path, empty; accepts `#000000`/`#000000FF`) |

No EA/F-01…F-07 code modified. No renderer/export architecture change.

## 5. Focused tests and execution

| # | Attempt | Result |
|---|---|---|
| 1 | Trace both pipelines; compare effect coverage sets, backend routing, audio snapshot pass-through, fast-path eligibility | One demonstrable mismatch (fast-path background) |
| 2 | Implement background gate + fixture + test | Complete |
| 3 | `cargo test -p octavius-playback --lib fast_path` | **21/21 pass, EXECUTED** (incl. new F-08 test; playback lib binary runs despite GStreamer absence) |
| 4 | Full `octavius-playback --lib` regression | Failures in `audio_session` (×2) + GPU-policy backend test — **verified pre-existing**: representative GPU test fails identically with F-08 change stashed (environment: no GPU/audio device). Not caused by this change; not retried further per instruction. |

**Total attempts: 4.**

## 6. Runtime comparison evidence

None. No live preview/export pair was rendered or compared (no GPU runtime
available; shell test binary remains GStreamer-blocked). All parity claims
above are source-level classifications except the executed fast-path unit
tests. The fast-path mismatch itself is proven by construction (code
paths), not by a rendered before/after pair.

## 7. Explicitly unverified features/behaviours

- Alias-kind GPU-generic vs CPU-donor kernel pixel equivalence (needs GPU run).
- Audio preview-graph vs offline-mixer equivalence (levels, fades, pan law,
  keyframed volume, mute/solo, effects chain) — separate implementations,
  no null test run.
- CPU vs GPU kernel equivalence beyond spot-checked simple effects
  (F-07 fixed Levels; others spot-checked only).
- Preview raster-scale governor perceptual parity (by-design difference).
- Font fallback transients during preview rebuilds vs export blocking build.
- Fast-path behavior with alpha sources on black backgrounds (assumed
  identical by construction; monitor presentation of alpha unmeasured).

## 8. Residual limitations

1. Alias-kind kernel equivalence and audio-path equivalence remain
   **separate follow-up findings** if pursued (each needs runtime evidence).
2. Fast path now refuses more scenes (non-black backgrounds) — a
   performance trade accepted for correctness; generic path unchanged.
3. GPU-only transitions fail loudly on CPU-only export (pre-existing,
   by design) — a capability gap, not a silent mismatch.

## 9. Qualification status

**Source-fixed (fast-path background mismatch) · Unit-tested (executed:
fast_path 21/21 incl. new F-08 test) · Inventory classifications are
source-level only · NOT runtime-qualified.** No claim of general
preview/export parity is made.

**Stopping here. No further finding started, pending review.**
