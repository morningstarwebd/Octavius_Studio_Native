# Implementation Evidence Package - 2026-12-19

Purpose: the remaining concrete facts needed before a master implementation prompt is written.
This is not another architecture audit; the renderer direction is already established in
`docs/RENDERER_FORENSIC_INVESTIGATION_2026-12-19.md` and the EO10.5 reports.

Evidence labels: **PROVEN**, **PARTIALLY PROVEN**, **UNPROVEN**, **CONTRADICTED**, **MISSING**.

## 1. Repository baseline

| Item | Value |
|---|---|
| Branch | `production-readiness` |
| HEAD | `55862c6bb97c53a12a995bbd117d3742565d9480` |
| Working tree | clean except untracked build artifacts / audit media (`.next.cold-build-audit/`, `docs/architecture-replacement-audit/execution-03/tepa-a/…`, `packaging/output.msi`) |
| Checkpoint relationship | `5bb509712` is an ancestor; 41 commits between (checked-in working tree + docs) |
| VCS in production shell | **disabled**: `VCS_ENABLED = false` unless `cfg(all(test, feature="vcs-test"))` (`state/core.rs:43-46`) **PROVEN** |
| Native preview default | `PreviewDefault::NativeOnly` with `PROOF_RECORDED = false` (`octavius-app/src/preview_default.rs:86,94`) **PROVEN** |

## 2. Phase-document reality (critical for the implementation prompt)

**No current scope or acceptance criteria exist for the seven areas.** The phase documents
for EO11-EO18 are placeholder stubs with `Status = NOT DEFINED` (`docs/engineering-control/phases/EO11.md`,
`EO17.md`, etc.; confirmed by direct read). The progress percentages quoted in planning
conversations (70%, 20%, 60%, 80%, 65%, 35%, 50%) are **not present in the repository** and
must not be treated as current completion evidence. What follows is the code that exists.

## 3. Area-by-area implementation evidence

### EO11 - Typography and text rendering

Code anchors (PROVEN to exist):
- Rust text stack in `rust/export/crates/evaluation/src/`:
  `text_renderer/` (skia_paint 38 KB, layout 31 KB, font_store 23 KB, word_run 24 KB,
  background 21 KB, blur_raster 12 KB, decorations, pipeline 28 KB),
  `typography_eval/` (builder 34 KB, layout 22 KB, words 16 KB, word_box 18 KB),
  `text_render_ir/` (builder 37 KB, parity 20 KB, consumption 17 KB),
  `word_resolve.rs` (52 KB), `word_animation.rs` (26 KB), `typography/animation/gallery.rs` (39 KB).
- GPU integration: `gpu/src/executor/text.rs` (18 KB) - CPU raster then upload.
- Frontend: `apps/editor-ui/src/features/editor/control-item/…` text controls; captions features.

Current contract / known gaps (from `EO11.md`, repo evidence):
- Skia CPU paint is the default backend; rustybuzz shapes; ttf-parser resolves variation axes;
  legacy `ab_glyph` path remains via `NER_TEXT_BACKEND=legacy` (`skia_paint.rs:1-4`).
- Supersampling available but **default 1.0** (`gpu/src/executor/core.rs:86-94`, `NER_RASTER_SCALE`).
- Text raster is an 8-bit CPU canvas (`evaluation/src/text_renderer/pipeline.rs:25-35`).
- Stub-listed gaps: font fallback, variable-weight caching, legacy-only features in the Skia
  path, test coverage of the production backend.
- Runtime evidence: font store 997 fonts, snapshot 1.78 s (16:29 session). No text render timing.

What must change (candidate, evidence-backed): raster precision at the profile, SSAA policy,
font-fallback contract, continuity between Skia and legacy paths. Acceptance needs a text
fidelity harness (cached vs direct, preview vs export).

### EO12 - Colour grading, colour management, scopes

Code anchors:
- `renderer/src/{color.rs, grading.rs, lumetri.rs}`; `gpu/src/shaders/grading.rs`;
  `evaluation/src/grading.rs`; `ner-color` (frame/source/spaces/transform).
- Scopes: `octavius-core/src/scopes.rs` (`compute_scopes:42`, `waveform_peak:126`) exposed by
  `commands/scopes.rs`.

Facts:
- Grading is a faithful WGSL port of the browser reference, operating on **display (byte)
  values** (`grading.rs:1-9`) **PROVEN**.
- HDR tone mapping absent; HDR metadata not probed (`decoder/src/frame.rs:80`) **PROVEN**.
- Preview profile records `pixel_format="rgba8"`, `color_space="srgb"`
  (`octavius-preview-cache/src/profile.rs:188-189`) **PROVEN**.

What must change: HDR policy (EO12 decision), colour metadata in cache identity, linear-light
grading decision, scope accuracy tests against reference data.

### EO13 - Effects, transitions, masking

Code anchors:
- Effects: `renderer/src/effects/*` (9 modules ~120 KB), `gpu/src/executor/effects/*`
  (shader 60 KB, params, coverage), `evaluation/src/effect_eval/*`,
  `evaluation/src/types/effects/*` (from_browser 69 KB, defaults, params).
- Transitions: `renderer/src/transitions.rs` (57 KB), `renderer/src/vendor/transitions/*`
  (10 modules ~350 KB), `gpu/src/executor/transitions.rs` (83 KB),
  `gpu/src/shaders/{transitions,wipes,iris}.rs`.
- Masking: `mask-intel` crate (matte input fail-policy, provider_dir), mask pipeline in
  `gpu/src/executor/composite.rs`, matte textures `R8Unorm`/`R16Float`,
  `evaluation/src/types/{mask,mask_resolved}.rs`, `clip_eval/masks.rs`.

Facts: CPU fallback and GPU paths both exist; `transition_requires_cpu_renderer` splits them;
temporal footprint is conservatively frame-local (`preview_render/isolate.rs:38-47`)
**PROVEN**. Mask temporal consistency **UNPROVEN**.

What must change: temporal footprint registry, mask temporal tests, CPU/GPU parity per effect.

### EO15 - Timeline and project-state authority

Code anchors: `octavius-core` (model, time, scopes), `octavius-playback/src/scene/*`
(ProjectState + projection), `apps/editor-ui/src/features/editor/{timeline,store,history}`,
`octavius-vcs`.

Facts:
- Timing authority is `frame_index_at = floor(time_ms * fps)` and `time_at_frame`
  (`octavius-playback/src/scene/projection.rs:103-107`) **PROVEN**.
- Marks `project.ui.mark_in/out` are shared by preview render and export
  (`preview_render/commands.rs`, `commands/export.rs:640-641`) **PROVEN**.
- VCS is disabled in production by default **PROVEN** (above).

What must change: nothing proven; seek/scrub responsiveness is a performance item.

### EO14 - Audio processing, mixing, export

Code anchors: `octavius-playback/src/audio_session.rs` (session, windowed PCM prep, ring,
device), `audio_chain.rs` (`waveform_peaks:78`), `ner-audio` (mixer, analysis, waveform),
`rust/export/crates/audio/src/lib.rs` (`render_audio:1314`, `render_audio_streaming:1800`),
`rust/engine/crates/{octavius-audio-session,octavius-audio-transit,octavius-audio-lab-core}`,
`craft-audio`, `rnnoise`, master limiter (EO14-A uncommitted work is now committed).

Facts:
- Session create measured 2.38-3.53 s, dominated by priority-window PCM prep 2.37-3.50 s
  (instrumented session) **PROVEN**.
- A/V realigns -1880.6 / -1751.4 / -1349.2 ms; between corrections drift stays within ~±16 ms
  **PROVEN**.
- No underruns or dropped frames in the measured sessions **PROVEN**.
- Audio export path exists in source; **no runtime export evidence in this session**.

What must change: separate extraction from session prep (already measured), qualify audio
export, define A/V sync acceptance.

### EO17 - Performance qualification

Code anchors: `preview_loop/perf.rs`, `preview_diag.rs`, `resource_telemetry.rs`,
`resource_governor.rs`, `media_slot_metrics.rs`, `frame_stream.rs`.
TEPA-A export measurements live under `docs/architecture-replacement-audit/execution-03/tepa-a/`.

Facts:
- No acceptance criteria exist (`EO17.md` NOT DEFINED) **PROVEN**.
- Measured this session: present p50 4.26 ms / p95 8.30 ms; GPU execute p50 14 ms;
  Media node p50 5003 ms; waveform 11.21 s; audio create 2.38-3.53 s **PROVEN (runtime)**.
- Warm-cache playback: **UNPROVEN** (no cache-served frames in the logged sessions).

What must change: define machine, workload, metric and threshold per the qualification plan
(companion EO10.5 report §9) before any performance work is accepted.

### EO18 - Reliability, recovery and end-to-end workflows

Code anchors: `resource_governor.rs` (pressure policy), `decoder/src/decoder_policy.rs`
(crash marker), `preview_render/service.rs` (store reconcile at boot),
`rust/export/crates/runtime/src/baseline_recovery_tests.rs`, `octavius-vcs`,
`shutdown_diag` in the shell.

Facts: the crash marker currently demotes hardware H.264 decode (observed in sessions)
**PROVEN**; the preview store reconciles at boot (index authoritative) **PROVEN by source**.
Fault-injection coverage for device loss/corrupt cache is **UNPROVEN**.

What must change: recovery acceptance tests (interrupted bake, corrupt artifact, device loss,
missing media) with observable outcomes.

## 4. Unresolved rendering-architecture points

| Question | Status | Evidence required |
|---|---|---|
| Does FP16 flow safely through every effect/transition/mask/text/composite pass? | **UNPROVEN** - production working format is `Rgba8UnormSrgb` (`gpu/src/canonical.rs:156`); f16 path exists (`:174`) but passes use 8-bit targets (`executor/passes.rs:69,317,433`) | Per-pass f16 pipeline + parity tests per effect |
| Are repeated GPU renders deterministic? | **UNPROVEN** - no frame-hash test | Repeated identical renders -> identical hashes |
| Do preview and export produce equivalent frames? | **UNPROVEN** - shared renderer, no comparison test | Fixed project, same frame, preview vs export pixel diff |
| Is temporal mask processing stable? | **UNPROVEN** | Animated feathered mask across frames, cache vs live |
| Is FP16 acceptable on GTX 1650 (time/memory)? | **UNPROVEN** | Measure f16 vs 8-bit on the target GPU |
| Does typography need better rasterization/supersampling beyond precision? | **PARTIALLY** - SSAA default 1.0; Skia default backend | Text fidelity harness at SSAA 1 vs 2, 8-bit vs f16 |

## 5. Pre-bake and playback qualification status

| Scenario | Status |
|---|---|
| Warm-cache playback | **UNVERIFIED** - no cached frame served in logged sessions; store has 644 ready segments from 12/11-12/18 |
| Rapid seeking with cache | **UNVERIFIED** |
| Eviction under storage pressure | **UNVERIFIED** (LRU code exists; 10 GiB policy) |
| Real In/Out rendering | **UNVERIFIED** (command/service source exists) |
| Cache miss during playback | **UNVERIFIED** |

## 6. Runtime evidence inventory

Available: `app-20261219-162935.log` (instrumented 2.4 min session - render/present/still/audio/
waveform/memory probes), `app-manual-checkpoint4.log` (07:05 session), earlier session logs in
`C:\Users\jishu\octavius-diag\` and the conversation record; on-disk preview store index.

Not available: warm-cache playback log, export run log, multilayer/effects workload log, RAW or
image-sequence import log, proxy workflow log.

## 7. Implementation-readiness summary

Ready to specify now (code + contracts + measured evidence):
- Precision profile plumbing (8-bit vs f16 working format), text raster precision.
- Still-acquisition observability (instrumented) and its 5 s deadline path.
- Preview cache scheduling producers (priority enum exists, unused).
- Export preview reuse with the lossless/full-res/key-matched gate.
- Cache manifest colour record.
- Empty-crate removal (`h264-backend`, `h264enc` contain no files).

Must be measured before specifying acceptance thresholds:
- FP16 cost on GTX 1650; determinism; preview/export equality; temporal masks;
  warm-cache sustained playback; In/Out end-to-end.

VERDICT: PASS - evidence package complete; remaining unknowns are explicitly measured-evidence gaps, not architectural disagreement.
